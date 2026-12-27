//! The system clipboard through `clipboard-rs`. On macOS the watcher polls
//! `NSPasteboard.changeCount` every 500 ms (the crate's default); on Windows
//! it listens for `WM_CLIPBOARDUPDATE`.

use clipboard_rs::common::RustImage;
use clipboard_rs::{
    Clipboard, ClipboardContent as Format, ClipboardContext, ClipboardHandler, ClipboardWatcher,
    ClipboardWatcherContext, ContentFormat,
};

use crate::domain::error::CoreResult;
use crate::domain::privacy::{CAN_INCLUDE_IN_HISTORY, Markers};
use crate::domain::{ClipboardImage, CoreError, ImageData, ItemContent};
use crate::ports::{ClipboardReader, ClipboardSequence, ClipboardWatch, ClipboardWriter};

fn clip_err(context: &str, e: impl std::fmt::Display) -> CoreError {
    CoreError::Clipboard(format!("{context}: {e}"))
}

pub struct SystemClipboard {
    ctx: ClipboardContext,
}

impl SystemClipboard {
    pub fn new() -> CoreResult<Self> {
        let ctx =
            ClipboardContext::new().map_err(|e| clip_err("could not open the clipboard", e))?;
        Ok(Self { ctx })
    }
}

impl ClipboardReader for SystemClipboard {
    fn formats(&self) -> CoreResult<Vec<String>> {
        self.ctx
            .available_formats()
            .map_err(|e| clip_err("could not list formats", e))
    }

    fn text(&self) -> CoreResult<Option<String>> {
        if !self.ctx.has(ContentFormat::Text) {
            return Ok(None);
        }
        self.ctx
            .get_text()
            .map(Some)
            .map_err(|e| clip_err("could not read text", e))
    }

    fn markers(&self, formats: &[String]) -> Markers {
        let can_include_in_history = formats
            .iter()
            .any(|f| f == CAN_INCLUDE_IN_HISTORY)
            .then(|| self.ctx.get_buffer(CAN_INCLUDE_IN_HISTORY).ok())
            .flatten()
            .and_then(|b| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?)));
        Markers {
            can_include_in_history,
        }
    }

    fn html(&self) -> CoreResult<Option<String>> {
        if !self.ctx.has(ContentFormat::Html) {
            return Ok(None);
        }
        self.ctx
            .get_html()
            .map(Some)
            .map_err(|e| clip_err("could not read HTML", e))
    }

    fn image(&self) -> CoreResult<Option<ClipboardImage>> {
        if !self.ctx.has(ContentFormat::Image) {
            return Ok(None);
        }
        let err = |e| clip_err("could not read the image", e);
        let image = self.ctx.get_image().map_err(err)?;
        let (width, height) = image.get_size();
        Ok(Some(ClipboardImage {
            image: ImageData {
                png: image.to_png().map_err(err)?.get_bytes().to_vec(),
                width,
                height,
            },
            rgba: image.to_rgba8().map_err(err)?.into_raw(),
        }))
    }

    fn files(&self) -> CoreResult<Vec<String>> {
        if !self.ctx.has(ContentFormat::Files) {
            return Ok(Vec::new());
        }
        self.ctx
            .get_files()
            .map_err(|e| clip_err("could not read the file list", e))
    }
}

impl ClipboardSequence for SystemClipboard {
    #[cfg(target_os = "macos")]
    fn sequence(&self) -> CoreResult<Option<i64>> {
        use objc2::rc::autoreleasepool;
        use objc2_app_kit::NSPasteboard;
        // Also called from the watcher thread, which has no autorelease pool.
        let count = autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount());
        // Out of range is impossible in practice; unknown is the safe answer
        // (it is never treated as an own write).
        Ok(i64::try_from(count).ok())
    }

    #[cfg(windows)]
    fn sequence(&self) -> CoreResult<Option<i64>> {
        // SAFETY: no arguments; returns 0 when the window station has no
        // clipboard access, which we treat as unknown.
        let n = unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        Ok((n != 0).then_some(i64::from(n)))
    }

    #[cfg(not(any(target_os = "macos", windows)))]
    fn sequence(&self) -> CoreResult<Option<i64>> {
        Ok(None)
    }
}

/// The registered name of the PNG clipboard format.
const PNG_FORMAT: &str = if cfg!(windows) { "PNG" } else { "public.png" };

/// The copied files that still exist; an error if all of them are gone.
fn existing_files(copied: &[String]) -> CoreResult<Vec<String>> {
    let files: Vec<String> = copied
        .iter()
        .filter(|f| std::path::Path::new(f).exists())
        .cloned()
        .collect();
    if files.is_empty() && !copied.is_empty() {
        return Err(CoreError::Clipboard(
            "the copied files have been moved or deleted".into(),
        ));
    }
    Ok(files)
}

impl ClipboardWriter for SystemClipboard {
    fn write(&self, content: &ItemContent) -> CoreResult<()> {
        // Checked before the clipboard is cleared: pasting files that are
        // gone would silently leave it empty.
        let files = match existing_files(&content.files) {
            // The picture that was copied with the files stands in for them.
            Err(_) if content.image.is_some() => {
                let picture = ItemContent {
                    image: content.image.clone(),
                    ..ItemContent::default()
                };
                return self.write(&picture);
            }
            files => files?,
        };

        #[cfg(windows)]
        if let (Some(image), true) = (&content.image, files.is_empty()) {
            return self.write_image(image, content);
        }

        let mut formats = Vec::new();
        if !files.is_empty() {
            formats.push(Format::Files(files));
        }
        if let Some(text) = &content.text {
            formats.push(Format::Text(text.clone()));
        }
        if let Some(html) = &content.html {
            formats.push(Format::Html(html.clone()));
        }
        if let Some(image) = &content.image {
            formats.push(Format::Other(PNG_FORMAT.into(), image.png.clone()));
        }
        self.ctx
            .set(formats)
            .map_err(|e| clip_err("could not write to the clipboard", e))
    }
}

#[cfg(windows)]
impl SystemClipboard {
    /// `clipboard-rs` clears the clipboard whenever it writes an image (as
    /// PNG and bitmap), so the other representations are added afterwards.
    fn write_image(&self, image: &ImageData, content: &ItemContent) -> CoreResult<()> {
        let err = |e| clip_err("could not write the image", e);
        let decoded = clipboard_rs::RustImageData::from_bytes(&image.png).map_err(err)?;
        self.ctx.set_image(decoded).map_err(err)?;
        // The image is on the clipboard; missing extras are not a failure.
        if let Err(e) =
            super::windows::add_to_clipboard(content.text.as_deref(), content.html.as_deref())
        {
            eprintln!("could not add text to the copied image: {e}");
        }
        Ok(())
    }
}

/// Watches the system clipboard for changes.
#[derive(Default)]
pub struct SystemWatcher;

struct Handler<'a>(&'a mut dyn FnMut());

impl ClipboardHandler for Handler<'_> {
    fn on_clipboard_change(&mut self) {
        // The watcher thread has no autorelease pool, and AppKit hands out
        // autoreleased copies of what is read; images are large.
        #[cfg(target_os = "macos")]
        objc2::rc::autoreleasepool(|_| (self.0)());
        #[cfg(not(target_os = "macos"))]
        (self.0)();
    }
}

impl ClipboardWatch for SystemWatcher {
    fn watch(&mut self, on_change: &mut dyn FnMut()) -> CoreResult<()> {
        let mut ctx = ClipboardWatcherContext::new()
            .map_err(|e| clip_err("could not start the clipboard watcher", e))?;
        ctx.add_handler(Handler(on_change));
        ctx.start_watch();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::existing_files;

    #[test]
    fn missing_files_are_left_out_and_none_left_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
        let (here, gone) = (path("here"), path("gone"));
        std::fs::write(&here, b"x").unwrap();

        assert_eq!(
            existing_files(&[gone.clone(), here.clone()]).unwrap(),
            [here]
        );
        let err = existing_files(&[gone]).unwrap_err().to_string();
        assert!(err.contains("moved or deleted"), "{err}");
        // An item without files is fine.
        assert!(existing_files(&[]).unwrap().is_empty());
    }
}
