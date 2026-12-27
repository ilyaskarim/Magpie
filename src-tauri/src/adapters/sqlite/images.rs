//! Image files owned by the store (AD-5): `<root>/images/<id>.png`.

use std::collections::HashSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::domain::CoreError;
use crate::domain::error::CoreResult;

const DIR: &str = "images";

pub struct ImageFiles {
    root: PathBuf,
}

impl ImageFiles {
    /// Image files under `root`, creating the folder if needed.
    pub fn open(root: &Path) -> CoreResult<Self> {
        let files = Self { root: root.into() };
        std::fs::create_dir_all(files.root.join(DIR))
            .map_err(|e| CoreError::Storage(format!("could not create the images folder: {e}")))?;
        Ok(files)
    }

    /// The path stored in an item's row, relative to the root.
    pub fn relative_path(id: &str) -> String {
        format!("{DIR}/{id}.png")
    }

    pub fn exists(&self, relative: &str) -> bool {
        self.root.join(relative).is_file()
    }

    /// Its size in bytes; 0 if it is gone.
    pub fn size(&self, relative: &str) -> i64 {
        std::fs::metadata(self.root.join(relative))
            .map_or(0, |m| i64::try_from(m.len()).unwrap_or(i64::MAX))
    }

    /// Writes under a temporary name first, so an interrupted write never
    /// leaves a truncated file at `relative`; the sweep clears leftovers.
    pub fn write(&self, relative: &str, png: &[u8]) -> CoreResult<()> {
        let temporary = self.root.join(format!("{relative}.tmp"));
        std::fs::File::create(&temporary)
            .and_then(|mut file| {
                file.write_all(png)?;
                file.sync_all()
            })
            .and_then(|()| std::fs::rename(&temporary, self.root.join(relative)))
            .map_err(|e| {
                let _ = std::fs::remove_file(&temporary);
                CoreError::Storage(format!("could not save the image: {e}"))
            })
    }

    /// `None` if the file is gone.
    pub fn read(&self, relative: &str) -> CoreResult<Option<Vec<u8>>> {
        match std::fs::read(self.root.join(relative)) {
            Ok(png) => Ok(Some(png)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(CoreError::Storage(format!("could not read the image: {e}"))),
        }
    }

    /// Deletes a file whose row is gone. A missing file is fine; any other
    /// failure is logged, and the next startup sweep tries again.
    pub fn delete(&self, relative: &str) {
        if let Err(e) = std::fs::remove_file(self.root.join(relative))
            && e.kind() != ErrorKind::NotFound
        {
            eprintln!("could not delete an image file: {e}");
        }
    }

    /// Deletes every file in the images folder that is not in `known`.
    pub fn sweep(&self, known: &HashSet<String>) -> CoreResult<usize> {
        let read_err = |e| CoreError::Storage(format!("could not list the images folder: {e}"));
        let mut removed = 0;
        for entry in std::fs::read_dir(self.root.join(DIR)).map_err(read_err)? {
            let entry = entry.map_err(read_err)?;
            let relative = format!("{DIR}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|t| t.is_file()) && !known.contains(&relative) {
                self.delete(&relative);
                removed += 1;
            }
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_leave_only_the_finished_file() {
        let dir = tempfile::tempdir().unwrap();
        let files = ImageFiles::open(dir.path()).unwrap();
        files.write("images/a.png", b"png").unwrap();
        assert_eq!(files.read("images/a.png").unwrap().unwrap(), b"png");
        assert!(!files.exists("images/a.png.tmp"));

        // A folder in the way makes the final step fail.
        std::fs::create_dir(dir.path().join("images/b.png")).unwrap();
        assert!(files.write("images/b.png", b"png").is_err());
        assert!(!files.exists("images/b.png.tmp"));
    }

    #[test]
    fn sweep_clears_an_interrupted_write() {
        let dir = tempfile::tempdir().unwrap();
        let files = ImageFiles::open(dir.path()).unwrap();
        files.write("images/a.png", b"png").unwrap();
        std::fs::write(dir.path().join("images/a.png.tmp"), b"p").unwrap();
        let known = HashSet::from(["images/a.png".to_string()]);
        assert_eq!(files.sweep(&known).unwrap(), 1);
        assert!(files.exists("images/a.png"));
        assert!(!files.exists("images/a.png.tmp"));
    }
}
