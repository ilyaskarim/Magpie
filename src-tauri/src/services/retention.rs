//! Trimming history to the configured age and count (AD-15).

use std::sync::Mutex;

use super::capture::lock;
use crate::domain::Settings;
use crate::domain::error::CoreResult;
use crate::domain::item::MAX_ALL_IMAGES_BYTES;
use crate::ports::Store;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Removes unpinned items that are too old or too many. Returns how many;
/// the caller tells the UI if any were.
pub fn run<S: Store + ?Sized>(
    store: &Mutex<S>,
    settings: &Settings,
    now: i64,
) -> CoreResult<usize> {
    let cutoff = now.saturating_sub(settings.max_age_days.saturating_mul(DAY_MS));
    let max_items = usize::try_from(settings.max_items).unwrap_or(usize::MAX);
    lock(store).prune(cutoff, max_items, MAX_ALL_IMAGES_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NewCapture;
    use crate::ports::store::fakes::MemoryStore;

    const NOW: i64 = 100 * DAY_MS;

    fn store(ages_in_days: &[i64]) -> (Mutex<MemoryStore>, Vec<String>) {
        let mut store = MemoryStore::default();
        let ids = ages_in_days
            .iter()
            .map(|age| {
                let c = NewCapture::text(format!("{age} days"), None, NOW - age * DAY_MS);
                store.record(&c).unwrap().id
            })
            .collect();
        (Mutex::new(store), ids)
    }

    fn limits(max_age_days: i64, max_items: i64) -> Settings {
        Settings {
            max_age_days,
            max_items,
            ..Settings::default()
        }
    }

    fn left(store: &Mutex<MemoryStore>) -> Vec<String> {
        let items = lock(store).list_recent(10).unwrap();
        items.into_iter().map(|i| i.preview).collect()
    }

    #[test]
    fn items_past_the_age_limit_go() {
        let (store, _) = store(&[1, 7, 8]);
        assert_eq!(run(&store, &limits(7, 100), NOW).unwrap(), 1);
        assert_eq!(left(&store), ["1 days", "7 days"]);
    }

    #[test]
    fn oldest_items_past_the_count_go() {
        let (store, _) = store(&[3, 1, 2]);
        assert_eq!(run(&store, &limits(90, 2), NOW).unwrap(), 1);
        assert_eq!(left(&store), ["1 days", "2 days"]);
    }

    #[test]
    fn pinned_items_stay_and_are_not_counted() {
        let (store, ids) = store(&[50, 1, 2]);
        lock(&store).set_pinned(&ids[0], true).unwrap();
        assert_eq!(run(&store, &limits(7, 2), NOW).unwrap(), 0);
        assert_eq!(left(&store).len(), 3);
    }
}
