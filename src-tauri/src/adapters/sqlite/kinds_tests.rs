//! Store tests for images, HTML, files, retention, settings and migration.

use rusqlite::Connection;

use super::*;
use crate::domain::{ClipboardContent, ClipboardImage, Settings};

fn temp_store() -> (tempfile::TempDir, SqliteStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
    (dir, store)
}

fn image(pixel: u8, at: i64) -> NewCapture {
    let content = ClipboardContent {
        html: Some("<img src=x>".into()),
        image: Some(ClipboardImage {
            image: ImageData {
                png: vec![pixel; 8],
                width: 3,
                height: 2,
            },
            rgba: vec![pixel; 24],
        }),
        ..ClipboardContent::default()
    };
    NewCapture::from_clipboard(content, Some("Preview".into()), at).unwrap()
}

fn text(t: &str, at: i64) -> NewCapture {
    NewCapture::text(t.into(), None, at)
}

fn image_files(dir: &tempfile::TempDir) -> usize {
    std::fs::read_dir(dir.path().join("images"))
        .unwrap()
        .count()
}

#[test]
fn image_is_a_file_named_after_the_item() {
    let (dir, mut s) = temp_store();
    let r = s.record(&image(1, 5)).unwrap();
    let path = dir.path().join("images").join(format!("{}.png", r.id));
    assert_eq!(std::fs::read(&path).unwrap(), vec![1; 8]);

    let item = s.list_recent(1).unwrap().remove(0);
    assert_eq!(item.kind, ItemKind::Image);
    assert_eq!(item.preview, "Image, 3 × 2");
    assert_eq!(
        item.image.unwrap().path,
        format!("images/{}.png", r.id),
        "stored relative to the root"
    );
    let content = s.get_content(&r.id).unwrap();
    assert_eq!(content.image.unwrap().png, vec![1; 8]);
    assert_eq!(content.html.as_deref(), Some("<img src=x>"));
}

#[test]
fn same_image_again_keeps_one_row_one_file_and_the_pin() {
    let (dir, mut s) = temp_store();
    let first = s.record(&image(1, 5)).unwrap();
    s.set_pinned(&first.id, true).unwrap();
    s.record(&image(2, 6)).unwrap();
    let again = s.record(&image(1, 7)).unwrap();
    assert!(!again.inserted);
    assert_eq!(again.id, first.id);
    let items = s.list_recent(10).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, first.id);
    assert!(items[0].pinned);
    assert_eq!(image_files(&dir), 2);
}

#[test]
fn missing_image_file_is_restored_by_a_new_copy() {
    let (dir, mut s) = temp_store();
    let r = s.record(&image(1, 5)).unwrap();
    let path = dir.path().join(format!("images/{}.png", r.id));
    std::fs::remove_file(&path).unwrap();
    // The HTML can still be pasted.
    assert!(s.get_content(&r.id).unwrap().image.is_none());
    s.record(&image(1, 6)).unwrap();
    assert!(path.is_file());
}

#[test]
fn image_only_item_without_its_file_is_a_readable_error() {
    let (dir, mut s) = temp_store();
    let mut c = image(1, 5);
    c.html = None;
    let r = s.record(&c).unwrap();
    std::fs::remove_file(dir.path().join(format!("images/{}.png", r.id))).unwrap();
    let err = s.get_content(&r.id).unwrap_err().to_string();
    assert!(err.contains("image file"), "{err}");
}

#[test]
fn failed_insert_leaves_no_file() {
    let (dir, mut s) = temp_store();
    s.conn().execute_batch("DROP TABLE items_fts").unwrap();
    assert!(s.record(&image(1, 5)).is_err());
    assert_eq!(image_files(&dir), 0);
}

#[test]
fn html_and_files_round_trip_and_are_searchable() {
    let (_d, mut s) = temp_store();
    let html = ClipboardContent {
        html: Some("<p>Opening <b>hours</b></p>".into()),
        ..ClipboardContent::default()
    };
    let html = s
        .record(&NewCapture::from_clipboard(html, None, 1).unwrap())
        .unwrap();
    let paths = vec!["/tmp/budget.xlsx".to_string(), "/tmp/notes.docx".into()];
    let files = ClipboardContent {
        files: paths.clone(),
        ..ClipboardContent::default()
    };
    let files = s
        .record(&NewCapture::from_clipboard(files, None, 2).unwrap())
        .unwrap();

    let found = s.search(Some("open hou"), false, 10).unwrap();
    assert_eq!(found[0].id, html.id);
    assert_eq!(found[0].kind, ItemKind::Html);
    let found = s.search(Some("notes"), false, 10).unwrap();
    assert_eq!(found[0].id, files.id);
    assert_eq!(found[0].preview, "budget.xlsx and 1 more file");
    assert_eq!(s.get_content(&files.id).unwrap().files, paths);
    assert_eq!(s.get_html(&html.id, 7).unwrap().as_deref(), Some("<p>Open"));
    assert_eq!(s.get_html(&files.id, 7).unwrap(), None);
    assert!(matches!(s.get_html("gone", 7), Err(CoreError::NotFound)));
}

#[test]
fn prune_removes_old_and_surplus_items_but_never_pinned_ones() {
    let (dir, mut s) = temp_store();
    let pinned = s.record(&image(1, 1)).unwrap();
    s.set_pinned(&pinned.id, true).unwrap();
    s.record(&image(2, 2)).unwrap(); // too old
    for at in 10..15 {
        s.record(&text(&format!("t{at}"), at)).unwrap();
    }
    assert_eq!(s.prune(10, 3, i64::MAX).unwrap(), 3);
    let left: Vec<_> = s
        .list_recent(10)
        .unwrap()
        .into_iter()
        .map(|i| i.preview)
        .collect();
    assert_eq!(left, ["t14", "t13", "t12", "Image, 3 × 2"]);
    assert_eq!(image_files(&dir), 1, "the pinned image stays");
    assert!(s.search(Some("t10"), false, 10).unwrap().is_empty());
    assert_eq!(s.prune(10, 3, i64::MAX).unwrap(), 0);
}

#[test]
fn prune_ignores_a_missing_image_file() {
    let (dir, mut s) = temp_store();
    let r = s.record(&image(1, 1)).unwrap();
    std::fs::remove_file(dir.path().join(format!("images/{}.png", r.id))).unwrap();
    assert_eq!(s.prune(5, 10, i64::MAX).unwrap(), 1);
}

#[test]
fn sweep_deletes_only_files_without_a_row() {
    let (dir, mut s) = temp_store();
    s.record(&image(1, 1)).unwrap();
    std::fs::write(dir.path().join("images/orphan.png"), b"x").unwrap();
    assert_eq!(s.sweep_orphans().unwrap(), 1);
    assert_eq!(image_files(&dir), 1);
}

#[test]
fn settings_are_one_row_that_survives_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("magpie.db");
    let mut s = SqliteStore::open(&path).unwrap();
    assert_eq!(s.load_settings().unwrap(), None);
    s.save_settings("{}").unwrap();
    let json = Settings::default().to_json().unwrap();
    s.save_settings(&json).unwrap();
    drop(s);
    let s = SqliteStore::open(&path).unwrap();
    assert_eq!(s.load_settings().unwrap(), Some(json));
}

#[test]
fn v1_database_migrates_and_keeps_every_item() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("magpie.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch(migrations::V1_FOR_TESTS).unwrap();
        c.execute_batch(
            "INSERT INTO items (id, kind, content_hash, plain_text, created_at, last_copied_at, pinned)
             VALUES ('a', 'text', 'h1', 'first', 1, 1, 1), ('b', 'text', 'h2', 'second', 2, 2, 0);
             PRAGMA user_version = 1;",
        )
        .unwrap();
    }
    let s = SqliteStore::open(&path).unwrap();
    let items = s.list_recent(10).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!((items[0].id.as_str(), items[1].pinned), ("b", true));
    assert_eq!(s.search(Some("fir"), false, 10).unwrap().len(), 1);
    assert_eq!(s.load_settings().unwrap(), None, "defaults apply");
}

#[test]
fn deleted_items_come_back_as_they_were() {
    let (dir, mut s) = temp_store();
    let picture = s.record(&image(1, 5)).unwrap().id;
    let words = s.record(&text("findable words", 6)).unwrap().id;
    s.set_pinned(&picture, true).unwrap();
    let before = s.list_recent(10).unwrap();

    let deleted = s
        .delete(&[picture.clone(), "unknown".into(), words])
        .unwrap();
    assert_eq!(deleted.len(), 2);
    assert!(s.list_recent(10).unwrap().is_empty(), "also the pinned one");
    assert!(s.search(Some("findable"), false, 10).unwrap().is_empty());
    assert_eq!(image_files(&dir), 0);

    s.restore(&deleted).unwrap();
    assert_eq!(s.list_recent(10).unwrap(), before);
    assert_eq!(s.search(Some("findable"), false, 10).unwrap().len(), 1);
    let content = s.get_content(&picture).unwrap();
    assert_eq!(content.image.unwrap().png, vec![1; 8]);
}

#[test]
fn restoring_leaves_a_newer_copy_alone() {
    let (dir, mut s) = temp_store();
    let old = s.record(&image(1, 5)).unwrap().id;
    let deleted = s.delete(&[old]).unwrap();
    let new = s.record(&image(1, 9)).unwrap().id;
    s.restore(&deleted).unwrap();
    let items = s.list_recent(10).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, new);
    assert_eq!(image_files(&dir), 1);
}

#[test]
fn deleted_text_is_gone_from_the_disk() {
    let (dir, mut s) = temp_store();
    let secret = "hunter2correcthorse";
    let id = s.record(&text(secret, 1)).unwrap().id;
    s.record(&text("something else", 2)).unwrap();
    let on_disk = || {
        std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_file())
            .any(|p| {
                let bytes = std::fs::read(p).unwrap();
                bytes.windows(secret.len()).any(|w| w == secret.as_bytes())
            })
    };
    assert!(on_disk());
    s.delete(&[id]).unwrap();
    assert!(!on_disk());
}

#[test]
fn filters_narrow_the_list_down() {
    let (_dir, mut s) = temp_store();
    let copy = |s: &mut SqliteStore, t: &str, app: &str, at| {
        s.record(&NewCapture::text(t.into(), Some(app.into()), at))
            .unwrap()
            .id
    };
    copy(&mut s, "plain words", "Notes", 10);
    copy(&mut s, "https://example.com", "Safari", 20);
    copy(&mut s, "#F5B942", "Figma", 30);
    s.record(&image(1, 40)).unwrap();
    let found = |filter: Filter| -> Vec<String> {
        let items = s.find(None, &filter, 10).unwrap();
        items.into_iter().map(|i| i.preview).collect()
    };
    let of = |kind| Filter {
        kind: Some(kind),
        ..Filter::default()
    };
    assert_eq!(found(of(TypeFilter::Text)), ["plain words"]);
    assert_eq!(found(of(TypeFilter::Link)), ["https://example.com"]);
    assert_eq!(found(of(TypeFilter::Color)), ["#F5B942"]);
    assert_eq!(found(of(TypeFilter::Image)), ["Image, 3 × 2"]);
    assert!(found(of(TypeFilter::File)).is_empty());
    let both = Filter {
        app: Some("Safari".into()),
        since: Some(20),
        ..Filter::default()
    };
    assert_eq!(found(both.clone()), ["https://example.com"]);
    let later = Filter {
        since: Some(21),
        ..both
    };
    assert!(found(later).is_empty());
    let words = s.find(Some("exam"), &of(TypeFilter::Link), 10).unwrap();
    assert_eq!(words[0].flavor, Some(Flavor::Link));
    assert_eq!(
        s.source_apps().unwrap(),
        ["Figma", "Notes", "Preview", "Safari"]
    );
}

#[test]
fn text_in_pictures_is_found_until_the_picture_goes() {
    let (_dir, mut s) = temp_store();
    let id = s.record(&image(1, 5)).unwrap().id;
    let (next, png) = s.next_unread_image().unwrap().unwrap();
    assert_eq!((next.as_str(), png), (id.as_str(), Some(vec![1; 8])));
    assert!(s.summary(&id).unwrap().unread_image);
    s.set_image_text(&id, "Invoice total").unwrap();
    assert!(s.next_unread_image().unwrap().is_none());
    assert!(!s.summary(&id).unwrap().unread_image);
    let hits = |s: &SqliteStore| s.search(Some("invo"), false, 10).unwrap().len();
    assert_eq!(hits(&s), 1);

    let deleted = s.delete(std::slice::from_ref(&id)).unwrap();
    assert_eq!(hits(&s), 0);
    s.restore(&deleted).unwrap();
    assert_eq!(hits(&s), 1);
    // Copying it again does not lose the text either.
    s.record(&image(1, 9)).unwrap();
    assert_eq!(hits(&s), 1);
    s.set_image_text("gone", "x").unwrap();
}

#[test]
fn a_picture_that_cannot_be_opened_does_not_hold_up_the_rest() {
    let (dir, mut s) = temp_store();
    let id = s.record(&image(1, 5)).unwrap().id;
    let path = dir.path().join(format!("images/{id}.png"));
    std::fs::remove_file(&path).unwrap();
    // A folder in its place is there, but cannot be read.
    std::fs::create_dir(&path).unwrap();
    assert_eq!(s.next_unread_image().unwrap(), Some((id, None)));
}

#[test]
fn older_databases_get_flavors_and_the_new_index() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("magpie.db");
    {
        let c = Connection::open(&path).unwrap();
        c.execute_batch(migrations::V1_FOR_TESTS).unwrap();
        c.execute_batch(
            "INSERT INTO items (id, kind, content_hash, plain_text, created_at, last_copied_at)
             VALUES ('a', 'text', 'a', 'https://example.com', 1, 1),
                    ('b', 'text', 'b', 'words', 2, 2);
             PRAGMA user_version = 1;",
        )
        .unwrap();
    }
    let s = SqliteStore::open(&path).unwrap();
    let items = s.list_recent(10).unwrap();
    assert_eq!(
        (items[0].flavor, items[1].flavor),
        (None, Some(Flavor::Link))
    );
    assert_eq!(s.search(Some("example"), false, 10).unwrap().len(), 1);
}
