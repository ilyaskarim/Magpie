//! Bookmarks: macOS's references to files, which survive renaming, moving
//! and the Bin.

use std::path::{Path, PathBuf};

use objc2::rc::autoreleasepool;
use objc2::runtime::Bool;
use objc2_foundation::{
    NSData, NSString, NSURL, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
};

use crate::ports::FileLocator;

pub struct SystemFileLocator;

impl FileLocator for SystemFileLocator {
    fn bookmark(&self, file: &Path) -> Option<Vec<u8>> {
        autoreleasepool(|_| {
            let url = NSURL::fileURLWithPath(&NSString::from_str(file.to_str()?));
            url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                NSURLBookmarkCreationOptions(0),
                None,
                None,
            )
            .ok()
            .map(|data| data.to_vec())
        })
    }

    fn resolve(&self, bookmark: &[u8]) -> Option<PathBuf> {
        autoreleasepool(|_| {
            let mut stale = Bool::NO;
            // SAFETY: `stale` outlives the call.
            let url = unsafe {
                NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                    &NSData::with_bytes(bookmark),
                    NSURLBookmarkResolutionOptions::WithoutUI
                        | NSURLBookmarkResolutionOptions::WithoutMounting,
                    None,
                    &mut stale,
                )
            }
            .ok()?;
            Some(PathBuf::from(url.path()?.to_string()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_file_is_found_and_a_deleted_one_is_not() {
        let dir = tempfile::tempdir().unwrap();
        // The system names the real folder, not a link to it.
        let dir = dir.path().canonicalize().unwrap();
        let (old, new) = (dir.join("old.txt"), dir.join("new.txt"));
        std::fs::write(&old, "x").unwrap();
        let bookmark = SystemFileLocator.bookmark(&old).unwrap();
        std::fs::rename(&old, &new).unwrap();
        assert_eq!(SystemFileLocator.resolve(&bookmark).unwrap(), new);
        std::fs::remove_file(&new).unwrap();
        assert_eq!(SystemFileLocator.resolve(&bookmark), None);
        assert_eq!(SystemFileLocator.bookmark(&new), None);
    }
}
