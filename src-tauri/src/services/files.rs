//! Copied files are kept as references: a path, the system's own bookmark
//! and a small picture, never the contents.

use std::path::Path;
use std::sync::Mutex;

use super::capture::lock;
use crate::domain::error::CoreResult;
use crate::domain::file_ref::{FileRef, FileState, PICTURED_FILES, removable_root};
use crate::ports::{FileLocator, FileStore, Store, Thumbnailer};

/// The size of the kept pictures, in logical pixels.
const KEPT_POINTS: u32 = 160;

/// Looks at the newest files item nothing is kept about yet. Returns whether
/// there was one. The store is not locked meanwhile.
pub fn keep_once<S, L, T>(store: &Mutex<S>, locator: &L, thumbnailer: &T) -> CoreResult<bool>
where
    S: FileStore + ?Sized,
    L: FileLocator + ?Sized,
    T: Thumbnailer + ?Sized,
{
    let Some((id, files)) = lock(store).next_unkept_files()? else {
        return Ok(false);
    };
    let refs: Vec<FileRef> = files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let file = Path::new(file);
            let thumbnail = (index < PICTURED_FILES)
                .then(|| thumbnailer.thumbnail(file, KEPT_POINTS))
                .and_then(|made| {
                    made.unwrap_or_else(|e| {
                        eprintln!("could not keep a picture of a file: {e}");
                        None
                    })
                });
            FileRef {
                bookmark: locator.bookmark(file),
                thumbnail,
            }
        })
        .collect();
    lock(store).keep_files(&id, &refs)?;
    Ok(true)
}

/// A file that may not be looked at counts as there.
fn is_there(path: &Path) -> bool {
    path.try_exists().unwrap_or(true)
}

fn locate<L: FileLocator + ?Sized>(
    path: &str,
    bookmark: impl FnOnce() -> CoreResult<Option<Vec<u8>>>,
    locator: &L,
) -> CoreResult<FileState> {
    // The path first: many apps save by putting a new file in its place.
    if is_there(Path::new(path)) {
        return Ok(FileState::Found(path.into()));
    }
    if let Some(moved) = bookmark()?.and_then(|b| locator.resolve(&b))
        && is_there(&moved)
        && let Some(moved) = moved.to_str()
    {
        return Ok(FileState::Found(moved.into()));
    }
    Ok(match removable_root(path) {
        Some(root) if !is_there(Path::new(&root)) => FileState::Offline,
        _ => FileState::Deleted,
    })
}

/// Where each file of an item is now. Files that moved get their new path in
/// the history too. Empty if the item has no files.
pub fn follow<S, L>(store: &Mutex<S>, locator: &L, id: &str) -> CoreResult<Vec<FileState>>
where
    S: Store + FileStore + ?Sized,
    L: FileLocator + ?Sized,
{
    let files = lock(store).get_files(id)?;
    let states = files
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let bookmark = || Ok(lock(store).file_ref(id, index)?.and_then(|f| f.bookmark));
            locate(path, bookmark, locator)
        })
        .collect::<CoreResult<Vec<_>>>()?;
    let now: Vec<String> = files
        .iter()
        .zip(&states)
        .map(|(old, state)| match state {
            FileState::Found(path) => path.clone(),
            _ => old.clone(),
        })
        .collect();
    if now != files {
        lock(store).move_files(id, &now)?;
    }
    Ok(states)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::adapters::sqlite::SqliteStore;
    use crate::domain::{ClipboardContent, NewCapture, Thumbnail};

    /// Its bookmarks hold the path the file will have later.
    struct Fake(PathBuf);
    impl FileLocator for Fake {
        fn bookmark(&self, _file: &Path) -> Option<Vec<u8>> {
            Some(self.0.to_str()?.into())
        }
        fn resolve(&self, bookmark: &[u8]) -> Option<PathBuf> {
            Some(String::from_utf8(bookmark.into()).ok()?.into())
        }
    }
    impl Thumbnailer for Fake {
        fn thumbnail(&self, _file: &Path, _points: u32) -> CoreResult<Option<Thumbnail>> {
            Ok(Some(Thumbnail {
                png: vec![1],
                is_icon: false,
            }))
        }
    }

    fn copy_of(files: &[&Path]) -> NewCapture {
        let content = ClipboardContent {
            files: files.iter().map(|f| f.to_str().unwrap().into()).collect(),
            ..ClipboardContent::default()
        };
        NewCapture::from_clipboard(content, None, 1).unwrap()
    }

    #[test]
    fn files_are_followed_when_moved_and_known_when_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old.txt"), dir.path().join("new.txt"));
        std::fs::write(&old, "x").unwrap();
        let mut store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
        let id = store.record(&copy_of(&[&old])).unwrap().id;
        let store = Mutex::new(store);
        let fake = Fake(new.clone());
        assert!(keep_once(&store, &fake, &fake).unwrap());
        assert!(!keep_once(&store, &fake, &fake).unwrap());

        let found = |p: &Path| [FileState::Found(p.to_str().unwrap().into())];
        assert_eq!(follow(&store, &fake, &id).unwrap(), found(&old));

        std::fs::rename(&old, &new).unwrap();
        assert_eq!(follow(&store, &fake, &id).unwrap(), found(&new));
        // The history follows: its name, the search and the next copy.
        let items = lock(&store).search(Some("new"), false, 9).unwrap();
        assert_eq!(items[0].preview, "new.txt");
        assert!(!lock(&store).record(&copy_of(&[&new])).unwrap().inserted);

        std::fs::remove_file(&new).unwrap();
        assert_eq!(follow(&store, &fake, &id).unwrap(), [FileState::Deleted]);
        // Copied again above, so it is looked at again.
        assert!(keep_once(&store, &fake, &fake).unwrap());
        let kept = lock(&store).file_ref(&id, 0).unwrap().unwrap();
        assert_eq!(kept.thumbnail.unwrap().png, [1]);
    }

    #[test]
    fn a_disk_that_is_not_connected_is_not_a_deletion() {
        let nothing = || Ok(None);
        let fake = Fake(PathBuf::new());
        let gone = "/Volumes/no such disk 7c1/a.txt";
        let state = locate(gone, nothing, &fake).unwrap();
        assert_eq!(state, FileState::Offline);
    }
}
