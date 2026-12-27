//! Store tests for named lists, names, edits and the picture limit.

use super::*;
use crate::domain::file_ref::FileRef;
use crate::domain::organize::NamedList;
use crate::domain::{ClipboardContent, ClipboardImage, Thumbnail};
use crate::ports::FileStore;

fn temp_store() -> (tempfile::TempDir, SqliteStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
    (dir, store)
}

fn add(s: &mut SqliteStore, text: &str, at: i64) -> String {
    let copy = NewCapture::text(text.into(), Some("Mail".into()), at);
    s.record(&copy).unwrap().id
}

fn list(s: &mut SqliteStore, id: &str, name: &str) {
    let list = NamedList {
        id: id.into(),
        name: name.into(),
    };
    s.create_list(&list).unwrap();
}

fn in_list(s: &SqliteStore, list: &str) -> Vec<String> {
    let filter = Filter {
        list: Some(list.into()),
        ..Filter::default()
    };
    let items = s.find(None, &filter, 10).unwrap();
    items.into_iter().map(|i| i.preview).collect()
}

#[test]
fn lists_hold_items_and_keep_them() {
    let (_dir, mut s) = temp_store();
    let (a, b, c) = (
        add(&mut s, "a", 1),
        add(&mut s, "b", 2),
        add(&mut s, "c", 3),
    );
    list(&mut s, "r", "Replies");
    list(&mut s, "x", "Addresses");
    let again = NamedList {
        id: "y".into(),
        name: "replies".into(),
    };
    let error = s.create_list(&again).unwrap_err().to_string();
    assert_eq!(error, "You already have a list with this name.");

    s.set_in_list("r", &[a.clone(), b.clone(), "gone".into()], true)
        .unwrap();
    s.set_in_list("x", std::slice::from_ref(&a), true).unwrap();
    assert_eq!(in_list(&s, "r"), ["b", "a"]);
    assert_eq!(s.lists_with(&[a.clone(), b.clone()]).unwrap(), ["r"]);
    assert_eq!(s.lists_with(&[a.clone(), c]).unwrap(), [""; 0]);

    // Like pinned items, they are neither trimmed nor cleared.
    assert_eq!(s.prune(i64::MAX, 0, 0).unwrap(), 1);
    // Undo brings an item back to its lists.
    let deleted = s.delete(std::slice::from_ref(&a)).unwrap();
    assert_eq!(in_list(&s, "r"), ["b"]);
    s.restore(&deleted).unwrap();
    assert_eq!(s.lists_with(&[a]).unwrap(), ["r", "x"]);

    s.set_in_list("r", &[b], false).unwrap();
    s.rename_list("r", "Answers").unwrap();
    s.delete_list("x").unwrap();
    assert_eq!(s.lists().unwrap()[0].name, "Answers");
    assert_eq!(s.list_recent(10).unwrap().len(), 2, "the items stay");
}

#[test]
fn names_are_found_and_kept_when_copied_again() {
    let (_dir, mut s) = temp_store();
    let id = add(&mut s, "14 Alder Row", 1);
    s.rename_item(&id, Some("Office address")).unwrap();
    assert_eq!(s.search(Some("office"), false, 9).unwrap().len(), 1);
    add(&mut s, "14 Alder Row", 2);
    let item = s.summary(&id).unwrap();
    assert_eq!(item.name.as_deref(), Some("Office address"));
    s.rename_item(&id, None).unwrap();
    assert!(s.search(Some("office"), false, 9).unwrap().is_empty());
    assert!(s.rename_item("gone", None).is_err());
}

#[test]
fn edits_replace_the_text_everywhere() {
    let (_dir, mut s) = temp_store();
    let content = ClipboardContent {
        text: Some("before".into()),
        html: Some("<b>before</b>".into()),
        ..ClipboardContent::default()
    };
    let copy = NewCapture::from_clipboard(content, Some("Mail".into()), 1).unwrap();
    let id = s.record(&copy).unwrap().id;
    let other = add(&mut s, "other", 2);

    s.edit_item(&id, Some("Link"), "https://example.com")
        .unwrap();
    let item = s.summary(&id).unwrap();
    assert_eq!((item.kind, item.last_copied_at), (ItemKind::Text, 1));
    assert_eq!(item.flavor, Some(Flavor::Link));
    assert_eq!(s.get_content(&id).unwrap().html, None);
    assert!(s.search(Some("before"), false, 9).unwrap().is_empty());
    // Copying the new text finds the edited item.
    assert_eq!(add(&mut s, "https://example.com", 3), id);

    let error = s.edit_item(&other, None, "https://example.com");
    assert_eq!(
        error.unwrap_err().to_string(),
        "Another item already has exactly this text."
    );
    s.add_edited(&other, "new", None, "other, better", 9)
        .unwrap();
    let newest = s.list_recent(1).unwrap().remove(0);
    assert_eq!(
        (newest.id.as_str(), newest.source_app.as_deref()),
        ("new", Some("Mail"))
    );
    assert!(s.add_edited("gone", "n", None, "x", 9).is_err());
}

fn picture(size: usize, at: i64) -> NewCapture {
    let content = ClipboardContent {
        image: Some(ClipboardImage {
            image: ImageData {
                png: vec![0; size],
                width: 1,
                height: 1,
            },
            rgba: at.to_le_bytes().into(),
        }),
        ..ClipboardContent::default()
    };
    NewCapture::from_clipboard(content, None, at).unwrap()
}

#[test]
fn the_oldest_pictures_go_beyond_the_limit() {
    let (_dir, mut s) = temp_store();
    add(&mut s, "text takes no room", 1);
    let pinned = s.record(&picture(100, 2)).unwrap().id;
    s.set_pinned(&pinned, true).unwrap();
    for at in 3..6 {
        s.record(&picture(10, at)).unwrap();
    }
    assert_eq!(s.prune(0, 10, 20).unwrap(), 1);
    let left: Vec<i64> = s
        .list_recent(9)
        .unwrap()
        .iter()
        .map(|i| i.last_copied_at)
        .collect();
    assert_eq!(left, [5, 4, 2, 1]);
}

#[test]
fn what_is_kept_about_files_goes_and_comes_back_with_them() {
    let (_dir, mut s) = temp_store();
    let content = ClipboardContent {
        files: vec!["/a.txt".into()],
        ..ClipboardContent::default()
    };
    let copy = NewCapture::from_clipboard(content, None, 1).unwrap();
    let id = s.record(&copy).unwrap().id;
    let kept = FileRef {
        bookmark: Some(vec![1]),
        thumbnail: Some(Thumbnail {
            png: vec![2],
            is_icon: true,
        }),
    };
    s.keep_files(&id, std::slice::from_ref(&kept)).unwrap();
    s.keep_files("gone", std::slice::from_ref(&kept)).unwrap();
    let deleted = s.delete(std::slice::from_ref(&id)).unwrap();
    assert_eq!(s.file_ref(&id, 0).unwrap(), None);
    s.restore(&deleted).unwrap();
    assert_eq!(s.file_ref(&id, 0).unwrap(), Some(kept));
}

#[test]
fn finder_icons_are_not_kept() {
    let content = |files: Vec<String>| ClipboardContent {
        files,
        image: Some(ClipboardImage {
            image: ImageData {
                png: vec![1],
                width: 1,
                height: 1,
            },
            rgba: vec![1; 4],
        }),
        ..ClipboardContent::default()
    };
    let copy = |app: &str| {
        let files = vec!["/a.png".into()];
        NewCapture::from_clipboard(content(files), Some(app.into()), 1).unwrap()
    };
    assert!(copy("Finder").image.is_none());
    assert!(copy("CleanShot X").image.is_some());
}
