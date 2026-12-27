use std::path::Path;

use crate::domain::Thumbnail;
use crate::domain::error::CoreResult;

/// Makes small pictures of files.
pub trait Thumbnailer {
    /// A picture of `file` that fits a square of `points` logical pixels.
    /// `None` if the file is gone or the system has no picture for it. May
    /// take seconds: never call it on the main thread or with the store lock.
    fn thumbnail(&self, file: &Path, points: u32) -> CoreResult<Option<Thumbnail>>;
}
