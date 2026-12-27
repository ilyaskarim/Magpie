//! What is kept about a copied file besides its path, so that it is still
//! found after a move and recognised after it was deleted.

use super::Thumbnail;

/// Files of one item that get a kept picture; the lists show no more.
pub const PICTURED_FILES: usize = 3;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileRef {
    /// The system's own reference to the file, which survives renaming and
    /// moving. `None` where there is none (Windows, or the file was gone).
    pub bookmark: Option<Vec<u8>>,
    /// A small picture, for when the file itself is gone.
    pub thumbnail: Option<Thumbnail>,
}

/// Where a copied file is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    /// At this path, which may not be the one it was copied from.
    Found(String),
    Deleted,
    /// On a disk or server that is not connected.
    Offline,
}

/// Whether the file's name says it is a video a web view may be able to play.
pub fn is_video(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            ["mp4", "m4v", "mov", "webm"]
                .iter()
                .any(|known| e.eq_ignore_ascii_case(known))
        })
}

/// The folder that is there only while the file's disk or server is
/// connected, or `None` for the startup disk.
pub fn removable_root(path: &str) -> Option<String> {
    if let Some(rest) = path.strip_prefix("/Volumes/") {
        let name = rest.split('/').next().filter(|n| !n.is_empty())?;
        return Some(format!("/Volumes/{name}"));
    }
    if let Some(rest) = path.strip_prefix(r"\\") {
        let mut parts = rest.split('\\');
        let (server, share) = (parts.next()?, parts.next()?);
        return Some(format!(r"\\{server}\{share}\"));
    }
    let mut start = path.chars();
    match (start.next(), start.next(), start.next()) {
        (Some(drive), Some(':'), Some('\\')) if drive.is_ascii_alphabetic() => {
            Some(format!(r"{drive}:\"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_are_known_by_name() {
        assert!(is_video("/Users/me/a.b.mp4") && is_video("/a.MOV"));
        assert!(!is_video("/a.mp4.txt") && !is_video("/mp4") && !is_video("/a.avi"));
    }

    #[test]
    fn removable_roots() {
        let root = |path| removable_root(path);
        assert_eq!(root("/Users/me/a.txt"), None);
        assert_eq!(root("/Volumes/USB/b/a.txt").unwrap(), "/Volumes/USB");
        assert_eq!(root(r"E:\b\a.txt").unwrap(), r"E:\");
        assert_eq!(root(r"\\nas\share\a.txt").unwrap(), r"\\nas\share\");
    }
}
