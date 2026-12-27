//! Paste-back (CAP-5): put a past item on the clipboard and paste it into the
//! app the user was working in (AD-7, AD-12, AD-13).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

use super::capture::lock;
use crate::domain::error::CoreResult;
use crate::domain::{CoreError, ItemContent, TargetApp};
use crate::ports::{ClipboardWriter, Paster, Store};

/// Magpie's own clipboard writes (AD-7), shared by the paste command and the
/// watcher thread. While a write is in flight every change counts as own;
/// afterwards, changes at or just below the recorded sequence number do.
#[derive(Debug)]
pub struct OwnWrites {
    pending: AtomicBool,
    last: AtomicI64,
}

/// "No own write yet".
const NONE: i64 = i64::MIN;

/// How far below the recorded sequence number a change still counts as own.
/// Anything further is a sequence reset or wrap, not one of our writes, and
/// must not silence capture.
const OWN_WINDOW: i64 = 64;

impl Default for OwnWrites {
    fn default() -> Self {
        Self {
            pending: AtomicBool::new(false),
            last: AtomicI64::new(NONE),
        }
    }
}

impl OwnWrites {
    /// Call right before writing the clipboard: until [`record`] or
    /// [`cancel`], the watcher treats every change as Magpie's own.
    ///
    /// [`record`]: Self::record
    /// [`cancel`]: Self::cancel
    pub fn begin(&self) {
        self.pending.store(true, Ordering::SeqCst);
    }

    /// Records the sequence number read right after the write and ends the
    /// pending state.
    pub fn record(&self, seq: Option<i64>) {
        if let Some(seq) = seq {
            self.last.store(seq, Ordering::SeqCst);
        }
        self.pending.store(false, Ordering::SeqCst);
    }

    /// Ends the pending state without recording (the write failed, or its
    /// sequence number could not be read).
    pub fn cancel(&self) {
        self.pending.store(false, Ordering::SeqCst);
    }

    /// Whether a clipboard state with this sequence number was written by
    /// Magpie. Outside a pending write, an unknown sequence number is never
    /// an own write.
    pub fn is_own(&self, seq: Option<i64>) -> bool {
        if self.pending.load(Ordering::SeqCst) {
            return true;
        }
        let last = self.last.load(Ordering::SeqCst);
        matches!(seq, Some(s) if last != NONE && s <= last && last - s < OWN_WINDOW)
    }
}

/// Why the item was only copied, not pasted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiedOnlyReason {
    /// Synthetic input is not allowed (macOS Accessibility not granted, or
    /// not implemented on this platform yet). The window was not hidden.
    NotTrusted,
    /// No app was recorded when the window opened. The window was not hidden.
    NoTarget,
    /// The saved app quit, or did not come to the front in time. Never paste
    /// into whatever else is frontmost. The window was hidden.
    TargetUnavailable,
    /// The keystroke could not be sent. The window was hidden.
    PasteFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteOutcome {
    Pasted,
    CopiedOnly(CopiedOnlyReason),
}

/// Between two pastes in a row: the target app reads the clipboard only when
/// it handles the keystroke, so the next write must wait for that.
const NEXT_PASTE_DELAY: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 300 });

/// Writes `content`, marking the write as Magpie's own (AD-7).
pub fn write_own<C: ClipboardWriter + ?Sized>(
    clipboard: &C,
    content: &ItemContent,
    own_seq: &OwnWrites,
) -> CoreResult<()> {
    own_seq.begin();
    if let Err(e) = clipboard.write(content) {
        own_seq.cancel();
        return Err(e);
    }
    match clipboard.sequence() {
        Ok(seq) => own_seq.record(seq),
        Err(e) => {
            // The copy itself worked; at worst the watcher bumps the item.
            own_seq.cancel();
            eprintln!("paste: could not read the clipboard sequence: {e}");
        }
    }
    Ok(())
}

/// Pastes the items `ids`, in that order, into `target`; `plain` leaves out
/// the formatting of text. Texts, and files, are joined into one paste; a mix
/// is pasted one after another.
///
/// 1. read the items (a missing item is an error, nothing else happens and
///    the window stays open);
/// 2. write every stored representation, marking the write as Magpie's own (AD-7);
/// 3. only after a successful write, move the items to the top
///    (`last_copied_at = now`, `source_app` unchanged);
/// 4. without a target or without the permission, stop here with the window
///    still open, so the UI can say "copied, press paste yourself";
/// 5. otherwise `hide` the window, reactivate the saved app, wait until it
///    is frontmost and send Cmd/Ctrl+V (AD-12).
///
/// Every outcome after step 2 leaves the item on the clipboard. A mix cannot
/// be copied at once, so without target or permission it is an error.
#[allow(clippy::too_many_arguments)]
pub fn paste<S, C, P>(
    ids: &[String],
    plain: bool,
    target: Option<&TargetApp>,
    store: &Mutex<S>,
    clipboard: &C,
    paster: &P,
    own_seq: &OwnWrites,
    now: i64,
    hide: &dyn Fn(),
) -> CoreResult<PasteOutcome>
where
    S: Store + ?Sized,
    C: ClipboardWriter + ?Sized,
    P: Paster + ?Sized,
{
    let mut contents = Vec::with_capacity(ids.len());
    for id in ids {
        // One store operation per lock (AD-11).
        let content = lock(store).get_content(id)?;
        contents.push(if plain { content.into_plain() } else { content });
    }
    let mut parts = ItemContent::merge(contents).into_iter();
    let first = parts.next().ok_or(CoreError::NotFound)?;
    let blocked = match target {
        None => Some(CopiedOnlyReason::NoTarget),
        Some(_) if !paster.is_trusted() => Some(CopiedOnlyReason::NotTrusted),
        Some(_) => None,
    };
    if blocked.is_some() && parts.len() > 0 {
        return Err(CoreError::Paste(
            "these items cannot be copied together; select only text or only files".into(),
        ));
    }

    write_own(clipboard, &first, own_seq)?;

    // The first of several ends up on top, so they keep their order.
    for (id, at) in ids.iter().zip((0..=now).rev()) {
        lock(store).touch(id, at)?;
    }

    let target = match (target, blocked) {
        (Some(target), None) => target,
        (_, reason) => {
            return Ok(PasteOutcome::CopiedOnly(
                reason.unwrap_or(CopiedOnlyReason::NoTarget),
            ));
        }
    };

    hide();
    let mut part = Some(first);
    while part.is_some() {
        // Checked before every keystroke, in case the user switched apps.
        if !paster.activate(target) {
            return Ok(PasteOutcome::CopiedOnly(
                CopiedOnlyReason::TargetUnavailable,
            ));
        }
        if let Err(e) = paster.send_paste() {
            eprintln!("paste: {e}");
            return Ok(PasteOutcome::CopiedOnly(CopiedOnlyReason::PasteFailed));
        }
        part = parts.next();
        if let Some(next) = &part {
            std::thread::sleep(NEXT_PASTE_DELAY);
            // The window is gone, so an error would not be seen.
            if let Err(e) = write_own(clipboard, next, own_seq) {
                eprintln!("paste: {e}");
                return Ok(PasteOutcome::CopiedOnly(CopiedOnlyReason::PasteFailed));
            }
        }
    }
    Ok(PasteOutcome::Pasted)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::domain::{ClipboardContent, NewCapture, Settings};
    use crate::ports::clipboard::fakes::FakeClipboard;
    use crate::ports::frontmost::fakes::FakeFrontmost;
    use crate::ports::paster::fakes::FakePaster;
    use crate::ports::store::fakes::MemoryStore;
    use crate::services::capture::capture_once;

    struct Fixture {
        store: Mutex<MemoryStore>,
        old_id: String,
        clip: FakeClipboard,
        own: OwnWrites,
        hidden: Cell<usize>,
    }

    /// "old text" copied from Notes at t=1, then "new text" from Safari at
    /// t=2, so "old text" is second in the list.
    fn fixture() -> Fixture {
        let mut store = MemoryStore::default();
        let old_id = store
            .record(&NewCapture::text(
                "old text".into(),
                Some("Notes".into()),
                1,
            ))
            .unwrap()
            .id;
        store
            .record(&NewCapture::text(
                "new text".into(),
                Some("Safari".into()),
                2,
            ))
            .unwrap();
        Fixture {
            store: Mutex::new(store),
            old_id,
            clip: FakeClipboard::with_text("new text"),
            own: OwnWrites::default(),
            hidden: Cell::new(0),
        }
    }

    fn textedit() -> TargetApp {
        TargetApp {
            pid: 7,
            name: Some("TextEdit".into()),
            bundle_id: Some("com.apple.TextEdit".into()),
        }
    }

    impl Fixture {
        fn run(&self, target: Option<&TargetApp>, paster: &FakePaster) -> CoreResult<PasteOutcome> {
            paste(
                std::slice::from_ref(&self.old_id),
                false,
                target,
                &self.store,
                &self.clip,
                paster,
                &self.own,
                10,
                &|| self.hidden.set(self.hidden.get() + 1),
            )
        }

        /// Copied, moved to the top with no new row, and hidden `hidden`
        /// times.
        fn assert_copied_and_bumped(&self, hidden: usize) {
            assert_eq!(self.clip.written_texts(), ["old text"]);
            assert_eq!(self.hidden.get(), hidden);
            let items = lock(&self.store).list_recent(10).unwrap();
            assert_eq!(items.len(), 2, "no new row");
            assert_eq!(items[0].id, self.old_id);
            assert_eq!(items[0].last_copied_at, 10);
            assert_eq!(items[0].source_app.as_deref(), Some("Notes"));
            assert!(self.own.is_own(Some(self.clip.seq.get())));
        }
    }

    #[test]
    fn granted_pastes_into_saved_app() {
        let f = fixture();
        let paster = FakePaster::granted();
        assert_eq!(
            f.run(Some(&textedit()), &paster).unwrap(),
            PasteOutcome::Pasted
        );
        f.assert_copied_and_bumped(1);
        assert_eq!(*paster.activated.borrow(), [7]);
        assert_eq!(paster.pastes.get(), 1);
    }

    #[test]
    fn permission_missing_copies_only_and_keeps_window_open() {
        let f = fixture();
        let paster = FakePaster {
            activates: true,
            ..FakePaster::default()
        };
        assert_eq!(
            f.run(Some(&textedit()), &paster).unwrap(),
            PasteOutcome::CopiedOnly(CopiedOnlyReason::NotTrusted)
        );
        // The UI shows the notice, then returns focus itself.
        f.assert_copied_and_bumped(0);
        assert!(paster.activated.borrow().is_empty(), "no activation yet");
        assert_eq!(paster.pastes.get(), 0);
    }

    #[test]
    fn previous_app_gone_copies_only() {
        // A quit app (or a reused pid) cannot be activated.
        let f = fixture();
        let paster = FakePaster {
            trusted: true,
            activates: false,
            ..FakePaster::default()
        };
        assert_eq!(
            f.run(Some(&textedit()), &paster).unwrap(),
            PasteOutcome::CopiedOnly(CopiedOnlyReason::TargetUnavailable)
        );
        f.assert_copied_and_bumped(1);
        assert_eq!(paster.pastes.get(), 0, "never paste into the wrong app");
    }

    #[test]
    fn activation_timeout_sends_no_keystroke() {
        let f = fixture();
        let paster = FakePaster {
            trusted: true,
            activates: false,
            ..FakePaster::default()
        };
        assert_eq!(
            f.run(Some(&textedit()), &paster).unwrap(),
            PasteOutcome::CopiedOnly(CopiedOnlyReason::TargetUnavailable)
        );
        assert_eq!(*paster.activated.borrow(), [7], "activation was tried");
        assert_eq!(paster.pastes.get(), 0, "no keystroke after a timeout");
        assert_eq!(f.hidden.get(), 1);
    }

    #[test]
    fn no_saved_app_copies_only_and_keeps_window_open() {
        let f = fixture();
        let paster = FakePaster::granted();
        assert_eq!(
            f.run(None, &paster).unwrap(),
            PasteOutcome::CopiedOnly(CopiedOnlyReason::NoTarget)
        );
        f.assert_copied_and_bumped(0);
        assert!(paster.activated.borrow().is_empty());
        assert_eq!(paster.pastes.get(), 0);
    }

    #[test]
    fn failed_keystroke_copies_only() {
        let f = fixture();
        let paster = FakePaster {
            paste_fails: true,
            ..FakePaster::granted()
        };
        assert_eq!(
            f.run(Some(&textedit()), &paster).unwrap(),
            PasteOutcome::CopiedOnly(CopiedOnlyReason::PasteFailed)
        );
        f.assert_copied_and_bumped(1);
    }

    /// Pastes `ids` with everything granted; returns what was written.
    fn paste_all(
        f: &Fixture,
        ids: &[String],
        plain: bool,
        paster: &FakePaster,
    ) -> Vec<ItemContent> {
        let out = paste(
            ids,
            plain,
            Some(&textedit()),
            &f.store,
            &f.clip,
            paster,
            &f.own,
            10,
            &|| {},
        );
        assert_eq!(out.unwrap(), PasteOutcome::Pasted);
        f.clip.written.borrow().clone()
    }

    fn record(f: &Fixture, content: ClipboardContent, at: i64) -> String {
        let capture = NewCapture::from_clipboard(content, None, at).unwrap();
        lock(&f.store).record(&capture).unwrap().id
    }

    #[test]
    fn several_texts_are_one_paste_and_keep_their_order() {
        let f = fixture();
        let ids: Vec<_> = lock(&f.store)
            .list_recent(10)
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        let paster = FakePaster::granted();
        let written = paste_all(&f, &ids, false, &paster);
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].text.as_deref(), Some("new text\nold text"));
        assert_eq!(paster.pastes.get(), 1);
        let after = lock(&f.store).list_recent(10).unwrap();
        assert!(after.iter().map(|i| &i.id).eq(&ids));
    }

    #[test]
    fn a_mix_is_pasted_one_after_another_but_never_half_copied() {
        let f = fixture();
        let files = ClipboardContent {
            files: vec!["/tmp/a.txt".into()],
            ..ClipboardContent::default()
        };
        let ids = [f.old_id.clone(), record(&f, files, 3)];
        let blocked = paste(
            &ids,
            false,
            None,
            &f.store,
            &f.clip,
            &FakePaster::granted(),
            &f.own,
            10,
            &|| {},
        );
        assert!(matches!(blocked, Err(CoreError::Paste(_))));
        assert!(f.clip.written.borrow().is_empty());

        let paster = FakePaster::granted();
        let written = paste_all(&f, &ids, false, &paster);
        assert_eq!(written.len(), 2);
        assert_eq!(written[1].files, ["/tmp/a.txt"]);
        assert_eq!(paster.pastes.get(), 2);
        assert!(f.own.is_own(Some(f.clip.seq.get())));
    }

    #[test]
    fn plain_leaves_out_the_formatting() {
        let f = fixture();
        let html = ClipboardContent {
            text: Some("a".into()),
            html: Some("<b>a</b>".into()),
            ..ClipboardContent::default()
        };
        let id = record(&f, html, 3);
        let written = paste_all(&f, &[id], true, &FakePaster::granted());
        assert_eq!(written[0].text.as_deref(), Some("a"));
        assert_eq!(written[0].html, None);
    }

    #[test]
    fn vanished_item_is_an_error_and_changes_nothing() {
        let f = fixture();
        let paster = FakePaster::granted();
        let err = paste(
            &["missing".into()],
            false,
            Some(&textedit()),
            &f.store,
            &f.clip,
            &paster,
            &f.own,
            10,
            &|| f.hidden.set(1),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::NotFound));
        assert!(f.clip.written.borrow().is_empty());
        assert_eq!(f.hidden.get(), 0, "window stays open");
        assert!(paster.activated.borrow().is_empty());
        assert_eq!(lock(&f.store).list_recent(1).unwrap()[0].last_copied_at, 2);
    }

    #[test]
    fn clipboard_write_failure_is_an_error_and_bumps_nothing() {
        let mut f = fixture();
        f.clip.fail = true;
        let err = f
            .run(Some(&textedit()), &FakePaster::granted())
            .unwrap_err();
        assert!(matches!(err, CoreError::Clipboard(_)));
        assert_eq!(f.hidden.get(), 0);
        let items = lock(&f.store).list_recent(10).unwrap();
        let old = items.iter().find(|i| i.id == f.old_id).unwrap();
        assert_eq!(old.last_copied_at, 1, "not moved to the top");
        assert!(!f.own.is_own(Some(f.clip.seq.get() + 1)), "pending cleared");
    }

    #[test]
    fn own_write_is_not_captured() {
        let f = fixture();
        f.run(Some(&textedit()), &FakePaster::granted()).unwrap();
        // The watcher now sees the change Magpie made, with the pasted text
        // on the clipboard, while another app is frontmost.
        let clip = FakeClipboard::with_text("old text");
        clip.seq.set(f.clip.seq.get());
        let r = capture_once(
            &clip,
            &FakeFrontmost(Some("Terminal".into())),
            &f.store,
            &f.own,
            &Settings::default(),
            20,
        )
        .unwrap();
        assert!(r.is_none());
        let items = lock(&f.store).list_recent(10).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, f.old_id);
        assert_eq!(items[0].last_copied_at, 10);
        assert_eq!(items[0].source_app.as_deref(), Some("Notes"));

        // A real copy after it is captured as usual.
        clip.external_change();
        let r = capture_once(
            &clip,
            &FakeFrontmost(Some("Terminal".into())),
            &f.store,
            &f.own,
            &Settings::default(),
            30,
        )
        .unwrap();
        assert!(r.is_some());
        assert_eq!(
            lock(&f.store).list_recent(1).unwrap()[0]
                .source_app
                .as_deref(),
            Some("Terminal")
        );
    }

    #[test]
    fn own_writes_compare_at_or_just_below() {
        let own = OwnWrites::default();
        assert!(!own.is_own(Some(i64::MIN + 1)), "nothing written yet");
        own.record(Some(500));
        assert!(own.is_own(Some(500)));
        assert!(own.is_own(Some(499)));
        assert!(!own.is_own(Some(501)));
        assert!(!own.is_own(None));
        // A reset or wrap far below is not ours.
        assert!(!own.is_own(Some(1)));
        own.record(None);
        assert!(own.is_own(Some(500)), "unknown sequence keeps the last one");
    }

    #[test]
    fn pending_write_is_own_for_every_sequence() {
        let own = OwnWrites::default();
        own.begin();
        assert!(own.is_own(Some(1)));
        assert!(own.is_own(Some(i64::MAX)));
        assert!(own.is_own(None));
        own.record(Some(10));
        assert!(!own.is_own(Some(11)), "record ends the pending state");
        own.begin();
        own.cancel();
        assert!(!own.is_own(Some(11)), "cancel ends the pending state");
        assert!(own.is_own(Some(10)));
    }

    #[test]
    fn all_representations_are_written_together() {
        let f = fixture();
        let copied = ClipboardContent {
            text: Some("a.txt".into()),
            html: Some("<b>a</b>".into()),
            image: FakeClipboard::with_image([1; 4]).image,
            files: vec!["/tmp/a.txt".into()],
        };
        let capture = NewCapture::from_clipboard(copied.clone(), None, 3).unwrap();
        let id = lock(&f.store).record(&capture).unwrap().id;
        paste(
            std::slice::from_ref(&id),
            false,
            None,
            &f.store,
            &f.clip,
            &FakePaster::granted(),
            &f.own,
            10,
            &|| {},
        )
        .unwrap();
        let expected = ItemContent {
            text: copied.text,
            html: copied.html,
            image: copied.image.map(|i| i.image),
            files: copied.files,
        };
        assert_eq!(*f.clip.written.borrow(), [expected]);
    }
}
