//! Deleting likely secrets once their time is up (CAP-7).

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use super::capture::lock;
use crate::domain::error::CoreResult;
use crate::ports::Store;

/// The longest sleep while something waits, and the pause before trying again
/// what failed. A thread's sleep stands still
/// while the computer sleeps, so this is also how late a deletion can be after
/// waking up; it has to stay under 15 seconds.
const MAX_SLEEP: Duration = Duration::from_secs(10);

/// Deletes what is due, calls `removed` if that was anything, and returns
/// when the next item is due and whether the journal is free of deleted
/// content.
fn run<S: Store + ?Sized>(
    store: &Mutex<S>,
    now: i64,
    removed: &dyn Fn(),
) -> CoreResult<(Option<i64>, bool)> {
    let count = lock(store).remove_expired(now)?;
    if count > 0 {
        removed();
    }
    let is_clean = lock(store).clean_journal();
    Ok((lock(store).next_expiry()?, is_clean))
}

/// How long to sleep until `next`, looking at the clock in between.
fn sleep_until(next: i64, now: i64, longest: Duration) -> Duration {
    let left = u64::try_from(next.saturating_sub(now)).unwrap_or(0);
    Duration::from_millis(left).min(longest)
}

/// Deletes items as they become due and calls `removed` each time, until the
/// other end of `woken` is gone. Does not wake up while nothing waits.
pub fn watch<S: Store + ?Sized>(
    store: &Mutex<S>,
    woken: &Receiver<()>,
    now: &dyn Fn() -> i64,
    removed: &dyn Fn(),
) {
    watch_within(MAX_SLEEP, store, woken, now, removed);
}

fn watch_within<S: Store + ?Sized>(
    longest: Duration,
    store: &Mutex<S>,
    woken: &Receiver<()>,
    now: &dyn Fn() -> i64,
    removed: &dyn Fn(),
) {
    loop {
        let sleep = match run(store, now(), removed) {
            Ok((next, is_clean)) => {
                let until_next = next.map(|next| sleep_until(next, now(), longest));
                if is_clean {
                    until_next
                } else {
                    Some(until_next.unwrap_or(longest))
                }
            }
            Err(e) => {
                // Errors never contain clipboard contents.
                eprintln!("could not delete by time limit, trying again: {e}");
                Some(longest)
            }
        };
        let result = match sleep {
            None => woken.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(sleep) => woken.recv_timeout(sleep),
        };
        if result == Err(RecvTimeoutError::Disconnected) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    use super::*;
    use crate::adapters::sqlite::SqliteStore;
    use crate::domain::NewCapture;
    use crate::domain::Settings;
    use crate::ports::clipboard::fakes::{FakeClipboard, FakeWatch};
    use crate::ports::frontmost::fakes::FakeFrontmost;
    use crate::ports::store::fakes::MemoryStore;
    use crate::services::capture::{self, tell_all};
    use crate::services::now_ms;
    use crate::services::paste::OwnWrites;

    fn add(store: &Mutex<MemoryStore>, text: &str, expires_at: Option<i64>) {
        let mut copy = NewCapture::text(text.into(), None, 1);
        copy.expires_at = expires_at;
        lock(store).record(&copy).unwrap();
    }

    #[test]
    fn only_what_is_due_goes() {
        let store = Mutex::new(MemoryStore::default());
        add(&store, "kept", None);
        let removals = Cell::new(0);
        let run = |now| run(&store, now, &|| removals.set(removals.get() + 1));
        assert_eq!(run(i64::MAX).unwrap(), (None, true));
        add(&store, "soon", Some(10));
        add(&store, "later", Some(20));
        assert_eq!((run(9).unwrap().0, removals.get()), (Some(10), 0));
        assert_eq!((run(10).unwrap().0, removals.get()), (Some(20), 1));
        assert_eq!((run(99).unwrap().0, removals.get()), (None, 2));
        assert_eq!(lock(&store).list_recent(9).unwrap()[0].preview, "kept");
        lock(&store).remove_failures = 1;
        assert!(run(99).is_err());
    }

    #[test]
    fn sleeps_are_short_enough_to_notice_a_computer_waking_up() {
        assert!(MAX_SLEEP < Duration::from_secs(15));
        assert_eq!(
            sleep_until(1_500, 1_000, MAX_SLEEP),
            Duration::from_millis(500)
        );
        assert_eq!(sleep_until(1_000, 1_000, MAX_SLEEP), Duration::ZERO);
        assert_eq!(sleep_until(1_000, 2_000, MAX_SLEEP), Duration::ZERO);
        assert_eq!(sleep_until(i64::MAX, 0, MAX_SLEEP), MAX_SLEEP);
    }

    #[test]
    fn overdue_items_go_first_and_a_new_one_wakes_the_thread() {
        let store = Arc::new(Mutex::new(MemoryStore::default()));
        add(&store, "overdue", Some(1));
        let (wake, woken) = channel();
        let (tell, told) = channel();
        let shared = store.clone();
        let thread = std::thread::spawn(move || {
            watch(&*shared, &woken, &now_ms, &|| tell.send(()).unwrap());
        });
        told.recv_timeout(PATIENCE).unwrap();
        assert_eq!(lock(&store).next_expiry().unwrap(), None);

        add(&store, "new", Some(now_ms() + 50));
        wake.send(()).unwrap();
        told.recv_timeout(PATIENCE).unwrap();
        assert!(lock(&store).list_recent(9).unwrap().is_empty());
        drop(wake);
        thread.join().unwrap();
    }

    const PATIENCE: Duration = Duration::from_secs(5);

    #[test]
    fn a_failed_deletion_is_tried_again_without_being_woken() {
        let store = Arc::new(Mutex::new(MemoryStore::default()));
        add(&store, "overdue", Some(1));
        lock(&store).remove_failures = 2;
        let (wake, woken) = channel();
        let (tell, told) = channel();
        let shared = store.clone();
        let thread = std::thread::spawn(move || {
            let pause = Duration::from_millis(10);
            watch_within(pause, &*shared, &woken, &now_ms, &|| tell.send(()).unwrap());
        });
        told.recv_timeout(PATIENCE).unwrap();
        assert!(lock(&store).list_recent(9).unwrap().is_empty());
        drop(wake);
        thread.join().unwrap();
    }

    #[test]
    fn the_journal_is_emptied_once_nothing_reads_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("magpie.db");
        let mut store = SqliteStore::open(&path).unwrap();
        let mut copy = NewCapture::text("Tr0ub4dor&3".into(), None, 1);
        copy.expires_at = Some(1);
        store.record(&copy).unwrap();
        let reader = rusqlite::Connection::open(&path).unwrap();
        reader
            .execute_batch("BEGIN; SELECT count(*) FROM items;")
            .unwrap();
        let journal = || {
            std::fs::metadata(dir.path().join("magpie.db-wal"))
                .unwrap()
                .len()
        };

        let store = Arc::new(Mutex::new(store));
        let (wake, woken) = channel();
        let (tell, told) = channel();
        let shared = store.clone();
        let thread = std::thread::spawn(move || {
            let pause = Duration::from_millis(10);
            watch_within(pause, &*shared, &woken, &now_ms, &|| tell.send(()).unwrap());
        });
        // Told although the journal is still in use.
        told.recv_timeout(PATIENCE).unwrap();
        assert!(journal() > 0);
        reader.execute_batch("COMMIT").unwrap();
        let started = std::time::Instant::now();
        while journal() > 0 {
            assert!(started.elapsed() < PATIENCE, "never emptied");
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(wake);
        thread.join().unwrap();
    }

    #[test]
    fn a_copied_secret_wakes_the_sleeping_thread_and_goes() {
        let store = Arc::new(Mutex::new(MemoryStore::default()));
        add(&store, "overdue", Some(1));
        let (wake, woken) = channel();
        let (tell, told) = channel();
        let shared = store.clone();
        let thread = std::thread::spawn(move || {
            watch(&*shared, &woken, &now_ms, &|| tell.send(()).unwrap());
        });
        told.recv_timeout(PATIENCE).unwrap();
        // By then it sleeps, with nothing waiting.
        std::thread::sleep(Duration::from_millis(50));

        // One that no longer listens does not keep the others from hearing.
        let (gone, _) = channel();
        let listeners = [gone, wake];
        capture::watch(
            &mut FakeWatch { changes: 1 },
            &FakeClipboard::with_text("Tr0ub4dor&3"),
            &FakeFrontmost(None),
            &*store,
            &OwnWrites::default(),
            &Settings::default,
            // Copied almost a minute ago.
            &|| now_ms() - 59_900,
            &|_| tell_all(&listeners),
        )
        .unwrap();
        told.recv_timeout(PATIENCE).unwrap();
        assert!(lock(&store).list_recent(9).unwrap().is_empty());
        drop(listeners);
        thread.join().unwrap();
    }

    #[test]
    fn nothing_waiting_means_no_waking_up() {
        let store = Mutex::new(MemoryStore::default());
        add(&store, "kept", None);
        let (wake, woken) = channel();
        // The clock is read once per round.
        let rounds = Cell::new(0);
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                drop(wake);
            });
            let now = || {
                rounds.set(rounds.get() + 1);
                1
            };
            watch(&store, &woken, &now, &|| panic!("nothing to remove"));
        });
        assert_eq!(rounds.get(), 1);
    }
}
