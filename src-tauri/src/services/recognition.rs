//! Reads the text in stored pictures, so that the search finds them. One at
//! a time in the background: a copy never waits for it.

use std::sync::Mutex;

use super::capture::lock;
use crate::domain::error::CoreResult;
use crate::ports::{Store, TextRecognizer};

/// Reads the newest picture that has not been read yet. Returns whether there
/// was one. The store is not locked while the picture is being read.
pub fn run_once<S, T>(store: &Mutex<S>, recognizer: &T) -> CoreResult<bool>
where
    S: Store + ?Sized,
    T: TextRecognizer + ?Sized,
{
    let Some((id, png)) = lock(store).next_unread_image()? else {
        return Ok(false);
    };
    // A picture that cannot be read counts as one without text; trying it
    // again and again would not help.
    let text = match png.map(|png| recognizer.recognize(&png)) {
        Some(Ok(text)) => text,
        Some(Err(e)) => {
            eprintln!("could not read the text in a picture: {e}");
            String::new()
        }
        None => String::new(),
    };
    lock(store).set_image_text(&id, &text)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::sqlite::SqliteStore;
    use crate::domain::{ClipboardContent, ClipboardImage, CoreError, ImageData, NewCapture};

    struct Fake;
    impl TextRecognizer for Fake {
        fn recognize(&self, png: &[u8]) -> CoreResult<String> {
            match png {
                [0] => Err(CoreError::Clipboard("unreadable".into())),
                _ => Ok("hello".into()),
            }
        }
    }

    #[test]
    fn every_picture_is_read_once_even_if_it_fails() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = SqliteStore::open(&dir.path().join("magpie.db")).unwrap();
        for n in [0, 1] {
            let image = ClipboardImage {
                image: ImageData {
                    png: vec![n],
                    width: 1,
                    height: 1,
                },
                rgba: vec![n; 4],
            };
            let content = ClipboardContent {
                image: Some(image),
                ..ClipboardContent::default()
            };
            store
                .record(&NewCapture::from_clipboard(content, None, n.into()).unwrap())
                .unwrap();
        }
        let store = Mutex::new(store);
        assert!(run_once(&store, &Fake).unwrap());
        assert!(run_once(&store, &Fake).unwrap());
        assert!(!run_once(&store, &Fake).unwrap());
        assert_eq!(
            lock(&store).search(Some("hello"), false, 9).unwrap().len(),
            1
        );
    }
}
