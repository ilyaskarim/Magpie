use std::path::{Path, PathBuf};

use crate::domain::error::CoreResult;
use crate::domain::file_ref::FileRef;

/// What the history keeps about copied files. Never their contents.
pub trait FileStore {
    /// The newest files item nothing is kept about yet, with its paths.
    fn next_unkept_files(&self) -> CoreResult<Option<(String, Vec<String>)>>;

    /// Stores one entry per file, in order. Does nothing if the item is gone.
    fn keep_files(&mut self, id: &str, refs: &[FileRef]) -> CoreResult<()>;

    /// What is kept about one file.
    fn file_ref(&self, id: &str, index: usize) -> CoreResult<Option<FileRef>>;

    /// Stores the paths the item's files have now.
    fn move_files(&mut self, id: &str, files: &[String]) -> CoreResult<()>;
}

/// The system's references to files.
pub trait FileLocator {
    fn bookmark(&self, file: &Path) -> Option<Vec<u8>>;

    /// Where the file is now. Never connects to a disk or server for it.
    fn resolve(&self, bookmark: &[u8]) -> Option<PathBuf>;
}
