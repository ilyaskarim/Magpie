use crate::domain::error::CoreResult;
use crate::domain::privacy::Markers;
use crate::domain::{ClipboardImage, ItemContent};

/// Read access to the system clipboard.
pub trait ClipboardReader {
    /// The raw names of the formats currently on the clipboard. This is read
    /// before any content, so the privacy filter (AD-6) can run on it.
    fn formats(&self) -> CoreResult<Vec<String>>;

    /// The values of the marker formats among `formats`; not content.
    fn markers(&self, formats: &[String]) -> Markers;

    /// The plain-text representation, or `None` if the clipboard has none.
    fn text(&self) -> CoreResult<Option<String>>;

    /// The HTML representation, or `None`.
    fn html(&self) -> CoreResult<Option<String>>;

    /// The image representation, decoded and as PNG, or `None`.
    fn image(&self) -> CoreResult<Option<ClipboardImage>>;

    /// Absolute paths of copied files; empty if there are none.
    fn files(&self) -> CoreResult<Vec<String>>;
}

/// The OS clipboard sequence number (AD-7): macOS `NSPasteboard.changeCount`,
/// Windows `GetClipboardSequenceNumber`. It grows with every clipboard change.
pub trait ClipboardSequence {
    /// The current sequence number, or `None` where the platform has none
    /// (then no change is ever treated as Magpie's own write).
    fn sequence(&self) -> CoreResult<Option<i64>>;
}

/// Write access to the system clipboard, for paste-back (CAP-5).
pub trait ClipboardWriter: ClipboardSequence {
    /// Replaces the clipboard contents with every representation in
    /// `content` together (AD-13).
    fn write(&self, content: &ItemContent) -> CoreResult<()>;
}

/// A source of clipboard-change notifications.
pub trait ClipboardWatch {
    /// Blocks, calling `on_change` after every clipboard change, until the
    /// watcher stops. Content already on the clipboard when watching starts
    /// does not count as a change (AD-18).
    fn watch(&mut self, on_change: &mut dyn FnMut()) -> CoreResult<()>;
}

#[cfg(test)]
pub mod fakes {
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::domain::{CoreError, ImageData};

    /// An in-memory clipboard. Every write bumps `seq` by one, like the OS.
    #[derive(Default)]
    pub struct FakeClipboard {
        pub formats: Vec<String>,
        pub markers: Markers,
        pub text: Option<String>,
        pub html: Option<String>,
        pub image: Option<ClipboardImage>,
        pub files: Vec<String>,
        /// Every operation fails.
        pub fail: bool,
        /// Only reading the image fails.
        pub image_fails: bool,
        pub seq: Cell<i64>,
        /// How many representations were read.
        pub content_reads: Cell<usize>,
        /// Everything written, in order.
        pub written: RefCell<Vec<ItemContent>>,
    }

    impl FakeClipboard {
        pub fn with_text(text: &str) -> Self {
            Self {
                formats: vec!["public.utf8-plain-text".into()],
                text: Some(text.into()),
                ..Self::default()
            }
        }

        /// A 1×1 picture whose pixels are `rgba`.
        pub fn with_image(rgba: [u8; 4]) -> Self {
            Self {
                formats: vec!["public.png".into()],
                image: Some(ClipboardImage {
                    image: ImageData {
                        png: b"fake png".to_vec(),
                        width: 1,
                        height: 1,
                    },
                    rgba: rgba.to_vec(),
                }),
                ..Self::default()
            }
        }

        /// The plain text of everything written, in order.
        pub fn written_texts(&self) -> Vec<String> {
            let written = self.written.borrow();
            written.iter().filter_map(|c| c.text.clone()).collect()
        }

        fn read<T>(&self, value: &T) -> CoreResult<T>
        where
            T: Clone,
        {
            self.check()?;
            self.content_reads.set(self.content_reads.get() + 1);
            Ok(value.clone())
        }

        fn check(&self) -> CoreResult<()> {
            if self.fail {
                return Err(CoreError::Clipboard("fake failure".into()));
            }
            Ok(())
        }

        /// Simulates a copy made by another app.
        pub fn external_change(&self) {
            self.seq.set(self.seq.get() + 1);
        }
    }

    impl ClipboardReader for FakeClipboard {
        fn formats(&self) -> CoreResult<Vec<String>> {
            self.check()?;
            Ok(self.formats.clone())
        }

        fn markers(&self, _formats: &[String]) -> Markers {
            self.markers
        }

        fn text(&self) -> CoreResult<Option<String>> {
            self.read(&self.text)
        }

        fn html(&self) -> CoreResult<Option<String>> {
            self.read(&self.html)
        }

        fn image(&self) -> CoreResult<Option<ClipboardImage>> {
            if self.image_fails {
                return Err(CoreError::Clipboard("fake bad image".into()));
            }
            self.read(&self.image)
        }

        fn files(&self) -> CoreResult<Vec<String>> {
            self.read(&self.files)
        }
    }

    impl ClipboardSequence for FakeClipboard {
        fn sequence(&self) -> CoreResult<Option<i64>> {
            Ok(Some(self.seq.get()))
        }
    }

    impl ClipboardWriter for FakeClipboard {
        fn write(&self, content: &ItemContent) -> CoreResult<()> {
            self.check()?;
            self.written.borrow_mut().push(content.clone());
            self.seq.set(self.seq.get() + 1);
            Ok(())
        }
    }

    /// Fires `changes` notifications, then returns.
    pub struct FakeWatch {
        pub changes: usize,
    }

    impl ClipboardWatch for FakeWatch {
        fn watch(&mut self, on_change: &mut dyn FnMut()) -> CoreResult<()> {
            for _ in 0..self.changes {
                on_change();
            }
            Ok(())
        }
    }
}
