//! The capture loop (CAP-1): on every clipboard change, read everything that
//! was copied and record it. Runs on its own thread under a supervisor (AD-11, AD-18).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::domain::error::CoreResult;
use crate::domain::item::MAX_IMAGE_BYTES;
use crate::domain::privacy::should_capture;
use crate::domain::settings::Secrets;
use crate::domain::{ClipboardContent, CoreError, NewCapture, Recorded, Settings};
use crate::ports::{ClipboardReader, ClipboardSequence, ClipboardWatch, Frontmost, Store};
use crate::services::paste::OwnWrites;

/// Locks the store, recovering from poisoning: a panic elsewhere must not
/// stop capture forever, and SQLite keeps its own consistency.
pub fn lock<S: ?Sized>(store: &Mutex<S>) -> MutexGuard<'_, S> {
    store.lock().unwrap_or_else(|e| e.into_inner())
}

/// How often one change is read again because the clipboard kept changing.
const MAX_ATTEMPTS: usize = 3;

/// Handles one clipboard change. Returns what was recorded, or `None` if the
/// change was skipped (Magpie's own write, private, a likely secret that is
/// not to be saved, nothing worth keeping, or never still long enough to read).
pub fn capture_once<C, F, S>(
    reader: &C,
    frontmost: &F,
    store: &Mutex<S>,
    own: &OwnWrites,
    settings: &Settings,
    now: i64,
) -> CoreResult<Option<Recorded>>
where
    C: ClipboardReader + ClipboardSequence + ?Sized,
    F: Frontmost + ?Sized,
    S: Store + ?Sized,
{
    for _ in 0..MAX_ATTEMPTS {
        // Magpie's own paste-back writes are not captures (AD-7).
        let sequence = reader.sequence()?;
        if own.is_own(sequence) {
            return Ok(None);
        }
        let source_app = frontmost.app_name();
        // The privacy filter decides before any content is read (AD-6).
        if !allowed(reader, settings, source_app.as_deref())? {
            return Ok(None);
        }
        let content = read_all(reader);
        // Something else was copied while reading: what was read may mix two
        // copies or be private. Drop it and judge the new state afresh.
        if reader.sequence()? != sequence {
            continue;
        }
        let Some(mut capture) = NewCapture::from_clipboard(content, source_app, now) else {
            return Ok(None);
        };
        if capture.is_secret() {
            if settings.secrets == Secrets::Never {
                return Ok(None);
            }
            let lifetime = settings.secrets.lifetime_ms();
            capture.expires_at = lifetime.map(|ms| now.saturating_add(ms));
        }
        return lock(store).record(&capture).map(Some);
    }
    Ok(None)
}

/// Whether the current clipboard state may be read. An empty clipboard has
/// nothing to keep.
fn allowed<C: ClipboardReader + ?Sized>(
    reader: &C,
    settings: &Settings,
    source_app: Option<&str>,
) -> CoreResult<bool> {
    let formats = reader.formats()?;
    Ok(!formats.is_empty()
        && should_capture(
            &formats,
            reader.markers(&formats),
            source_app,
            settings.paused,
            &settings.ignored_apps,
        ))
}

/// Reads every representation; one that fails is left out.
fn read_all<C: ClipboardReader + ?Sized>(reader: &C) -> ClipboardContent {
    fn or_skip<T: Default>(result: CoreResult<T>) -> T {
        result.unwrap_or_else(|e| {
            eprintln!("capture: skipped one format: {e}");
            T::default()
        })
    }
    ClipboardContent {
        text: or_skip(reader.text()),
        html: or_skip(reader.html()),
        image: or_skip(reader.image()).filter(|i| {
            let fits = i.image.png.len() <= MAX_IMAGE_BYTES;
            if !fits {
                eprintln!("capture: skipped a picture that is too large");
            }
            fits
        }),
        files: or_skip(reader.files()),
    }
}

/// Watches the clipboard until the watcher returns, capturing each change
/// with the `settings` of that moment and calling `notify` after every
/// recorded one (AD-2).
#[allow(clippy::too_many_arguments)]
pub fn watch<W, C, F, S>(
    watcher: &mut W,
    reader: &C,
    frontmost: &F,
    store: &Mutex<S>,
    own: &OwnWrites,
    settings: &dyn Fn() -> Settings,
    now: &dyn Fn() -> i64,
    notify: &dyn Fn(&Recorded),
) -> CoreResult<()>
where
    W: ClipboardWatch + ?Sized,
    C: ClipboardReader + ClipboardSequence + ?Sized,
    F: Frontmost + ?Sized,
    S: Store + ?Sized,
{
    watcher.watch(
        &mut || match capture_once(reader, frontmost, store, own, &settings(), now()) {
            Ok(Some(recorded)) => notify(&recorded),
            Ok(None) => {}
            // Errors never contain clipboard contents.
            Err(e) => eprintln!("capture: {e}"),
        },
    )
}

/// Wakes the threads that look at new items.
pub fn tell_all(listeners: &[Sender<()>]) {
    for listener in listeners {
        // Fails only where nothing listens.
        let _ = listener.send(());
    }
}

/// How one supervised run ended.
#[derive(Debug)]
pub enum RunEnd {
    Returned,
    Failed(CoreError),
    Panicked,
}

/// Runs `run` once, turning a panic into [`RunEnd::Panicked`].
pub fn run_guarded(run: &mut dyn FnMut() -> CoreResult<()>) -> RunEnd {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(())) => RunEnd::Returned,
        Ok(Err(e)) => RunEnd::Failed(e),
        Err(_) => RunEnd::Panicked,
    }
}

pub const MIN_BACKOFF: Duration = Duration::from_secs(1);
pub const MAX_BACKOFF: Duration = Duration::from_secs(60);
/// A run that lasted this long counts as healthy and resets the backoff.
pub const HEALTHY_RUN: Duration = Duration::from_secs(120);

/// The wait before the next restart.
pub fn next_backoff(previous: Duration, ran_for: Duration) -> Duration {
    if ran_for >= HEALTHY_RUN {
        MIN_BACKOFF
    } else {
        (previous * 2).clamp(MIN_BACKOFF, MAX_BACKOFF)
    }
}

/// Runs `run` forever, restarting it with exponential backoff whenever it
/// panics, fails or returns (AD-18). Meant for a dedicated thread.
pub fn supervise(mut run: impl FnMut() -> CoreResult<()>) -> ! {
    let mut backoff = Duration::ZERO;
    loop {
        let started = Instant::now();
        match run_guarded(&mut run) {
            RunEnd::Returned => eprintln!("capture watcher stopped; restarting"),
            RunEnd::Failed(e) => eprintln!("capture watcher failed: {e}; restarting"),
            RunEnd::Panicked => eprintln!("capture watcher panicked; restarting"),
        }
        backoff = next_backoff(backoff, started.elapsed());
        std::thread::sleep(backoff);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::domain::privacy::{CAN_INCLUDE_IN_HISTORY, Markers};
    use crate::domain::{ClipboardImage, ItemContent, ItemKind, TargetApp};
    use crate::ports::clipboard::fakes::{FakeClipboard, FakeWatch};
    use crate::ports::frontmost::fakes::FakeFrontmost;
    use crate::ports::store::fakes::MemoryStore;

    fn notes() -> FakeFrontmost {
        FakeFrontmost(Some("Notes".into()))
    }

    #[test]
    fn new_text_is_recorded_with_source_app() {
        let store = Mutex::new(MemoryStore::default());
        let r = capture_once(
            &FakeClipboard::with_text("hello"),
            &notes(),
            &store,
            &OwnWrites::default(),
            &Settings::default(),
            10,
        )
        .unwrap()
        .unwrap();
        assert!(r.inserted);
        let items = lock(&store).list_recent(10).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].preview, "hello");
        assert_eq!(items[0].source_app.as_deref(), Some("Notes"));
        assert_eq!(items[0].created_at, 10);
        assert_eq!(items[0].last_copied_at, 10);
    }

    #[test]
    fn recopy_bumps_existing_item() {
        let store = Mutex::new(MemoryStore::default());
        let clip = FakeClipboard::with_text("hello");
        let first = capture_once(
            &clip,
            &notes(),
            &store,
            &OwnWrites::default(),
            &Settings::default(),
            10,
        )
        .unwrap()
        .unwrap();
        capture_once(
            &FakeClipboard::with_text("other"),
            &notes(),
            &store,
            &OwnWrites::default(),
            &Settings::default(),
            20,
        )
        .unwrap();
        let second = capture_once(
            &clip,
            &FakeFrontmost(None),
            &store,
            &OwnWrites::default(),
            &Settings::default(),
            30,
        )
        .unwrap()
        .unwrap();
        assert!(!second.inserted);
        assert_eq!(second.id, first.id);
        let items = lock(&store).list_recent(10).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, first.id);
        assert_eq!(items[0].last_copied_at, 30);
        // An unknown source on the bump keeps the known one.
        assert_eq!(items[0].source_app.as_deref(), Some("Notes"));
    }

    #[test]
    fn whitespace_only_is_skipped() {
        let store = Mutex::new(MemoryStore::default());
        let r = capture_once(
            &FakeClipboard::with_text("   \n"),
            &notes(),
            &store,
            &OwnWrites::default(),
            &Settings::default(),
            1,
        )
        .unwrap();
        assert!(r.is_none());
        assert!(lock(&store).list_recent(10).unwrap().is_empty());
    }

    fn capture_with(
        clip: &FakeClipboard,
        store: &Mutex<MemoryStore>,
        settings: &Settings,
        now: i64,
    ) -> Option<Recorded> {
        capture_once(clip, &notes(), store, &OwnWrites::default(), settings, now).unwrap()
    }

    #[test]
    fn empty_clipboard_is_skipped() {
        let store = Mutex::new(MemoryStore::default());
        let clip = FakeClipboard::default();
        assert!(capture_with(&clip, &store, &Settings::default(), 1).is_none());
        assert!(lock(&store).list_recent(10).unwrap().is_empty());
    }

    #[test]
    fn every_representation_is_stored() {
        let store = Mutex::new(MemoryStore::default());
        let clip = FakeClipboard {
            text: Some("chart".into()),
            html: Some("<img src=x>".into()),
            ..FakeClipboard::with_image([1, 2, 3, 4])
        };
        let r = capture_with(&clip, &store, &Settings::default(), 1).unwrap();
        let item = lock(&store).list_recent(1).unwrap().remove(0);
        assert_eq!(item.kind, ItemKind::Image);
        let content = lock(&store).get_content(&r.id).unwrap();
        assert_eq!(content.text.as_deref(), Some("chart"));
        assert_eq!(content.html.as_deref(), Some("<img src=x>"));
        assert!(content.image.is_some());
    }

    #[test]
    fn same_image_html_or_files_again_is_one_pinned_item() {
        let html = FakeClipboard {
            html: Some("<b>x</b>".into()),
            ..FakeClipboard::with_text("x")
        };
        let files = FakeClipboard {
            files: vec!["/tmp/a".into()],
            ..FakeClipboard::with_text("a")
        };
        for clip in [FakeClipboard::with_image([9; 4]), html, files] {
            let store = Mutex::new(MemoryStore::default());
            let settings = Settings::default();
            let first = capture_with(&clip, &store, &settings, 1).unwrap();
            lock(&store).set_pinned(&first.id, true).unwrap();
            capture_with(&FakeClipboard::with_text("between"), &store, &settings, 2);
            let again = capture_with(&clip, &store, &settings, 3).unwrap();
            assert!(!again.inserted);
            let items = lock(&store).list_recent(10).unwrap();
            assert_eq!(items.len(), 2);
            assert_eq!(items[0].id, first.id);
            assert!(items[0].pinned);
        }
    }

    #[test]
    fn likely_secrets_get_a_time_limit_or_are_not_saved() {
        let store = Mutex::new(MemoryStore::default());
        let with = |secrets| Settings {
            secrets,
            ..Settings::default()
        };
        let copy = |text: &str, secrets, at| {
            capture_with(&FakeClipboard::with_text(text), &store, &with(secrets), at)
        };
        let limit = |r: &Recorded| lock(&store).summary(&r.id).unwrap().expires_at;

        let plain = copy("just words", Secrets::After1Min, 1).unwrap();
        assert_eq!(limit(&plain), None);
        assert!(copy("Tr0ub4dor&3", Secrets::Never, 1).is_none());
        assert_eq!(lock(&store).list_recent(9).unwrap().len(), 1);

        let first = copy("Tr0ub4dor&3", Secrets::After1Min, 1).unwrap();
        assert_eq!(limit(&first), Some(60_001));
        // Copied again: one item, and the time starts again.
        let again = copy("Tr0ub4dor&3", Secrets::After5Min, 1_000).unwrap();
        assert_eq!((again.id.as_str(), again.inserted), (&*first.id, false));
        assert_eq!(limit(&again), Some(301_000));
        // Kept from now on, whatever the setting is later.
        copy("Tr0ub4dor&3", Secrets::Keep, 2_000).unwrap();
        copy("Tr0ub4dor&3", Secrets::After1Min, 3_000).unwrap();
        assert_eq!(limit(&first), None);
    }

    #[test]
    fn formatted_secrets_count_but_files_and_pictures_do_not() {
        let settings = Settings {
            secrets: Secrets::Never,
            ..Settings::default()
        };
        let store = Mutex::new(MemoryStore::default());
        let text = || FakeClipboard::with_text("Tr0ub4dor&3");
        let html = FakeClipboard {
            html: Some("<b>Tr0ub4dor&amp;3</b>".into()),
            ..text()
        };
        assert!(capture_with(&html, &store, &settings, 1).is_none());
        let files = FakeClipboard {
            files: vec!["/tmp/Tr0ub4dor&3".into()],
            ..text()
        };
        let picture = FakeClipboard {
            text: Some("Tr0ub4dor&3".into()),
            ..FakeClipboard::with_image([1; 4])
        };
        for clip in [files, picture] {
            assert!(capture_with(&clip, &store, &settings, 1).is_some());
        }
    }

    #[test]
    fn unreadable_representation_is_skipped() {
        let store = Mutex::new(MemoryStore::default());
        let mut clip = FakeClipboard {
            text: Some("still here".into()),
            image_fails: true,
            ..FakeClipboard::with_image([1; 4])
        };
        capture_with(&clip, &store, &Settings::default(), 1).unwrap();
        let item = lock(&store).list_recent(1).unwrap().remove(0);
        assert_eq!(item.kind, ItemKind::Text);
        // Nothing readable: nothing recorded.
        clip.text = None;
        assert!(capture_with(&clip, &store, &Settings::default(), 2).is_none());
    }

    #[test]
    fn private_copies_are_never_read_or_stored() {
        let store = Mutex::new(MemoryStore::default());
        let plain = Settings::default();
        let paused = Settings {
            paused: true,
            ..Settings::default()
        };
        let ignoring = Settings {
            ignored_apps: vec!["NOTES".into()],
            ..Settings::default()
        };
        let mut concealed = FakeClipboard::with_text("secret");
        concealed
            .formats
            .push("org.nspasteboard.ConcealedType".into());
        let mut excluded = FakeClipboard::with_text("secret");
        excluded.formats.push(CAN_INCLUDE_IN_HISTORY.into());
        excluded.markers.can_include_in_history = Some(0);
        for (clip, settings) in [
            (concealed, &plain),
            (excluded, &plain),
            (FakeClipboard::with_text("secret"), &paused),
            (FakeClipboard::with_text("secret"), &ignoring),
        ] {
            assert!(capture_with(&clip, &store, settings, 1).is_none());
            assert_eq!(clip.content_reads.get(), 0, "content was read");
        }
        assert!(lock(&store).list_recent(10).unwrap().is_empty());
    }

    #[test]
    fn clipboard_errors_propagate() {
        let store = Mutex::new(MemoryStore::default());
        let clip = FakeClipboard {
            fail: true,
            ..FakeClipboard::with_text("x")
        };
        assert!(
            capture_once(
                &clip,
                &notes(),
                &store,
                &OwnWrites::default(),
                &Settings::default(),
                1
            )
            .is_err()
        );
    }

    #[test]
    fn watch_notifies_once_per_recorded_change() {
        let store = Mutex::new(MemoryStore::default());
        let notified = Cell::new(0);
        watch(
            &mut FakeWatch { changes: 3 },
            &FakeClipboard::with_text("hello"),
            &notes(),
            &store,
            &OwnWrites::default(),
            &Settings::default,
            &|| 5,
            &|_| notified.set(notified.get() + 1),
        )
        .unwrap();
        // Three changes of the same text: one row, bumped, each one notifies.
        assert_eq!(notified.get(), 3);
        assert_eq!(lock(&store).list_recent(10).unwrap().len(), 1);

        let skipped = Cell::new(0);
        watch(
            &mut FakeWatch { changes: 2 },
            &FakeClipboard::with_text(" "),
            &notes(),
            &store,
            &OwnWrites::default(),
            &Settings::default,
            &|| 6,
            &|_| skipped.set(skipped.get() + 1),
        )
        .unwrap();
        assert_eq!(skipped.get(), 0);
    }

    #[test]
    fn own_writes_at_or_below_are_skipped() {
        let store = Mutex::new(MemoryStore::default());
        let own = OwnWrites::default();
        own.record(Some(3));
        let clip = FakeClipboard::with_text("pasted");
        for seq in [2, 3] {
            clip.seq.set(seq);
            assert!(
                capture_once(&clip, &notes(), &store, &own, &Settings::default(), 1)
                    .unwrap()
                    .is_none()
            );
        }
        assert!(lock(&store).list_recent(10).unwrap().is_empty());
        clip.seq.set(4);
        assert!(
            capture_once(&clip, &notes(), &store, &own, &Settings::default(), 2)
                .unwrap()
                .is_some()
        );
    }

    /// A paste-back write that lands between the first sequence check and
    /// reading the text is caught by the second check.
    #[test]
    fn own_write_during_read_is_skipped() {
        struct Racy {
            inner: FakeClipboard,
            own: std::sync::Arc<OwnWrites>,
        }
        impl ClipboardReader for Racy {
            fn formats(&self) -> CoreResult<Vec<String>> {
                self.inner.formats()
            }
            fn markers(&self, formats: &[String]) -> Markers {
                self.inner.markers(formats)
            }
            fn html(&self) -> CoreResult<Option<String>> {
                self.inner.html()
            }
            fn image(&self) -> CoreResult<Option<ClipboardImage>> {
                self.inner.image()
            }
            fn files(&self) -> CoreResult<Vec<String>> {
                self.inner.files()
            }
            fn text(&self) -> CoreResult<Option<String>> {
                // Magpie writes now.
                self.inner.external_change();
                self.own.record(self.inner.sequence()?);
                self.inner.text()
            }
        }
        impl ClipboardSequence for Racy {
            fn sequence(&self) -> CoreResult<Option<i64>> {
                self.inner.sequence()
            }
        }
        let own = std::sync::Arc::new(OwnWrites::default());
        let racy = Racy {
            inner: FakeClipboard::with_text("pasted"),
            own: own.clone(),
        };
        let store = Mutex::new(MemoryStore::default());
        assert!(
            capture_once(&racy, &notes(), &store, &own, &Settings::default(), 1)
                .unwrap()
                .is_none()
        );
        assert!(lock(&store).list_recent(10).unwrap().is_empty());
    }

    /// Each time its text has been read, the next `(app, clipboard)` is
    /// copied, before the other representations are read.
    struct Changing {
        states: RefCell<Vec<(&'static str, FakeClipboard)>>,
        seq: Cell<i64>,
    }

    impl Changing {
        fn new(states: Vec<(&'static str, FakeClipboard)>) -> Self {
            Self {
                states: RefCell::new(states),
                seq: Cell::new(1),
            }
        }

        fn with<T>(&self, f: impl FnOnce(&FakeClipboard) -> T) -> T {
            f(&self.states.borrow()[0].1)
        }

        fn capture(&self, settings: &Settings) -> Vec<ItemContent> {
            let store = Mutex::new(MemoryStore::default());
            capture_once(self, self, &store, &OwnWrites::default(), settings, 1).unwrap();
            let store = lock(&store);
            let items = store.list_recent(10).unwrap();
            items
                .iter()
                .map(|i| store.get_content(&i.id).unwrap())
                .collect()
        }
    }

    impl ClipboardReader for Changing {
        fn formats(&self) -> CoreResult<Vec<String>> {
            self.with(|c| c.formats())
        }
        fn markers(&self, formats: &[String]) -> Markers {
            self.with(|c| c.markers(formats))
        }
        fn text(&self) -> CoreResult<Option<String>> {
            let text = self.with(|c| c.text());
            if self.states.borrow().len() > 1 {
                self.states.borrow_mut().remove(0);
                self.seq.set(self.seq.get() + 1);
            }
            text
        }
        fn html(&self) -> CoreResult<Option<String>> {
            self.with(|c| c.html())
        }
        fn image(&self) -> CoreResult<Option<ClipboardImage>> {
            self.with(|c| c.image())
        }
        fn files(&self) -> CoreResult<Vec<String>> {
            self.with(|c| c.files())
        }
    }

    impl ClipboardSequence for Changing {
        fn sequence(&self) -> CoreResult<Option<i64>> {
            Ok(Some(self.seq.get()))
        }
    }

    impl Frontmost for Changing {
        fn app_name(&self) -> Option<String> {
            Some(self.states.borrow()[0].0.into())
        }
        fn app(&self) -> Option<TargetApp> {
            None
        }
    }

    #[test]
    fn private_copy_during_read_stores_nothing() {
        let mut concealed = FakeClipboard::with_text("secret");
        concealed
            .formats
            .push("org.nspasteboard.ConcealedType".into());
        let clip = Changing::new(vec![
            ("Notes", FakeClipboard::with_text("old")),
            ("Notes", concealed),
        ]);
        assert!(clip.capture(&Settings::default()).is_empty());

        let ignoring = Settings {
            ignored_apps: vec!["Vault".into()],
            ..Settings::default()
        };
        let clip = Changing::new(vec![
            ("Notes", FakeClipboard::with_text("old")),
            ("Vault", FakeClipboard::with_text("secret")),
        ]);
        assert!(clip.capture(&ignoring).is_empty());
    }

    #[test]
    fn ordinary_copy_during_read_is_stored_alone() {
        let new = FakeClipboard {
            html: Some("<b>new</b>".into()),
            ..FakeClipboard::with_text("new")
        };
        let clip = Changing::new(vec![
            ("Notes", FakeClipboard::with_text("old")),
            ("Mail", new),
        ]);
        let stored = clip.capture(&Settings::default());
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].text.as_deref(), Some("new"));
        assert_eq!(stored[0].html.as_deref(), Some("<b>new</b>"));
    }

    #[test]
    fn clipboard_that_never_settles_stores_nothing() {
        let states = |n: usize| {
            let copy = |i: usize| ("Notes", FakeClipboard::with_text(&format!("copy {i}")));
            Changing::new((0..n).map(copy).collect())
        };
        let settings = Settings::default();
        assert_eq!(states(MAX_ATTEMPTS).capture(&settings).len(), 1);
        assert!(states(MAX_ATTEMPTS + 1).capture(&settings).is_empty());
    }

    #[test]
    fn panics_are_contained() {
        let mut calls = 0;
        let end = run_guarded(&mut || {
            calls += 1;
            panic!("adapter blew up");
        });
        assert!(matches!(end, RunEnd::Panicked));
        assert_eq!(calls, 1);
        assert!(matches!(
            run_guarded(&mut || Err(CoreError::Clipboard("x".into()))),
            RunEnd::Failed(_)
        ));
        assert!(matches!(run_guarded(&mut || Ok(())), RunEnd::Returned));
    }

    #[test]
    fn store_survives_a_poisoned_lock() {
        let store = std::sync::Arc::new(Mutex::new(MemoryStore::default()));
        let s2 = store.clone();
        let _ = std::thread::spawn(move || {
            let _g = s2.lock().unwrap();
            panic!("poison");
        })
        .join();
        assert!(store.is_poisoned());
        let r = capture_once(
            &FakeClipboard::with_text("ok"),
            &notes(),
            &*store,
            &OwnWrites::default(),
            &Settings::default(),
            1,
        )
        .unwrap();
        assert!(r.is_some());
    }

    #[test]
    fn backoff_doubles_caps_and_resets() {
        let quick = Duration::from_millis(10);
        assert_eq!(next_backoff(Duration::ZERO, quick), MIN_BACKOFF);
        assert_eq!(next_backoff(MIN_BACKOFF, quick), Duration::from_secs(2));
        assert_eq!(next_backoff(MAX_BACKOFF, quick), MAX_BACKOFF);
        assert_eq!(next_backoff(MAX_BACKOFF, HEALTHY_RUN), MIN_BACKOFF);
    }
}
