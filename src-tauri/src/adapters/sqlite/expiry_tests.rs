//! Store tests for items with a time limit.

use rusqlite::Connection;

use super::*;
use crate::domain::organize::NamedList;

const SECRET: &str = "Tr0ub4dor&3";

fn temp_store() -> (tempfile::TempDir, SqliteStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
    (dir, store)
}

fn copy(s: &mut SqliteStore, text: &str, at: i64, expires_at: Option<i64>) -> String {
    let mut copy = NewCapture::text(text.into(), None, at);
    copy.expires_at = expires_at;
    s.record(&copy).unwrap().id
}

fn limit(s: &SqliteStore, id: &str) -> Option<i64> {
    s.summary(id).unwrap().expires_at
}

fn is_on_disk(dir: &tempfile::TempDir, text: &str) -> bool {
    std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .any(|p| {
            let bytes = std::fs::read(p).unwrap();
            bytes.windows(text.len()).any(|w| w == text.as_bytes())
        })
}

#[test]
fn an_overdue_item_is_gone_from_list_search_and_disk() {
    let (dir, mut s) = temp_store();
    copy(&mut s, "kept", 1, None);
    copy(&mut s, SECRET, 2, Some(10));
    copy(&mut s, "later", 3, Some(20));
    assert_eq!(s.next_expiry().unwrap(), Some(10));
    assert_eq!(s.remove_expired(9).unwrap(), 0);
    assert!(is_on_disk(&dir, SECRET));

    assert_eq!(s.remove_expired(10).unwrap(), 1);
    assert!(s.clean_journal());
    assert_eq!(s.list_recent(9).unwrap().len(), 2);
    assert!(s.search(Some("Tr0ub4dor"), false, 9).unwrap().is_empty());
    assert!(!is_on_disk(&dir, SECRET));
    assert_eq!(s.next_expiry().unwrap(), Some(20));
    assert_eq!(s.remove_expired(i64::MAX).unwrap(), 1);
    assert_eq!(s.next_expiry().unwrap(), None);
}

#[test]
fn a_journal_in_use_is_emptied_later_without_waiting() {
    let (dir, mut s) = temp_store();
    copy(&mut s, SECRET, 1, Some(10));
    let reader = Connection::open(dir.path().join("magpie.db")).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM items;")
        .unwrap();
    assert_eq!(s.remove_expired(10).unwrap(), 1);
    let started = std::time::Instant::now();
    assert!(!s.clean_journal());
    assert!(!s.clean_journal(), "still to be done");
    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(is_on_disk(&dir, SECRET));

    reader.execute_batch("COMMIT").unwrap();
    assert!(s.clean_journal());
    assert!(!is_on_disk(&dir, SECRET));
    // Others are waited for again.
    let timeout: i64 = s
        .conn()
        .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap();
    assert_eq!(timeout, 5_000);
}

#[test]
fn copying_again_starts_the_time_again_but_never_adds_a_limit() {
    let (_dir, mut s) = temp_store();
    let id = copy(&mut s, SECRET, 1, Some(10));
    assert_eq!(copy(&mut s, SECRET, 5, Some(15)), id);
    assert_eq!(limit(&s, &id), Some(15));
    // Pasting it is not copying it.
    s.touch(&id, 6).unwrap();
    assert_eq!(limit(&s, &id), Some(15));

    let kept = copy(&mut s, "stored before", 1, None);
    copy(&mut s, "stored before", 5, Some(15));
    assert_eq!(limit(&s, &kept), None);
}

#[test]
fn pinning_or_listing_keeps_an_item_for_good() {
    let (_dir, mut s) = temp_store();
    let pinned = copy(&mut s, SECRET, 1, Some(10));
    let listed = copy(&mut s, "listed", 1, Some(10));
    let list = NamedList {
        id: "l".into(),
        name: "Logins".into(),
    };
    s.create_list(&list).unwrap();
    // Neither of these keeps it.
    s.set_pinned(&pinned, false).unwrap();
    s.set_in_list("gone", std::slice::from_ref(&listed), true)
        .unwrap();
    assert_eq!(
        (limit(&s, &pinned), limit(&s, &listed)),
        (Some(10), Some(10))
    );

    for on in [true, false] {
        s.set_pinned(&pinned, on).unwrap();
        s.set_in_list("l", std::slice::from_ref(&listed), on)
            .unwrap();
        // Copied again while kept, and after.
        copy(&mut s, SECRET, 2, Some(12));
        assert_eq!(s.remove_expired(i64::MAX).unwrap(), 0);
    }
}

#[test]
fn edits_keep_the_time_limit() {
    let (_dir, mut s) = temp_store();
    let id = copy(&mut s, SECRET, 1, Some(10));
    s.rename_item(&id, Some("Router")).unwrap();
    s.edit_item(&id, None, "Tr0ub4dor&4").unwrap();
    s.add_edited(&id, "new", None, "Tr0ub4dor&5", 2).unwrap();
    assert_eq!((limit(&s, &id), limit(&s, "new")), (Some(10), Some(10)));
}

#[test]
fn undo_brings_the_time_limit_back() {
    let (_dir, mut s) = temp_store();
    let id = copy(&mut s, SECRET, 1, Some(10));
    let deleted = s.delete(std::slice::from_ref(&id)).unwrap();
    assert_eq!(s.next_expiry().unwrap(), None);
    s.restore(&deleted).unwrap();
    assert_eq!(limit(&s, &id), Some(10));
}

#[test]
fn a_history_from_0_3_keeps_every_item_without_a_limit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("magpie.db");
    {
        let c = Connection::open(&path).unwrap();
        for step in migrations::V4_FOR_TESTS {
            c.execute_batch(step).unwrap();
        }
        c.execute_batch(
            "INSERT INTO items (id, kind, content_hash, plain_text, created_at, last_copied_at)
             VALUES ('a', 'text', 'a', 'words', 1, 1), ('b', 'text', 'b', 'Tr0ub4dor&3', 2, 2);
             PRAGMA user_version = 4;",
        )
        .unwrap();
    }
    let mut s = SqliteStore::open(&path).unwrap();
    assert_eq!(s.next_expiry().unwrap(), None);
    assert_eq!(s.remove_expired(i64::MAX).unwrap(), 0);
    assert_eq!(s.list_recent(9).unwrap().len(), 2);
}
