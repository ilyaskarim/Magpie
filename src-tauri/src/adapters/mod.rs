//! Concrete implementations of the ports. All `#[cfg(target_os)]` code lives
//! here.

pub mod clipboard;
pub mod sqlite;

/// For naming shortcuts (`⌘` or `Ctrl`) and other per-platform conventions
/// outside the adapters.
pub const IS_MACOS: bool = cfg!(target_os = "macos");

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod macos_files;
#[cfg(target_os = "macos")]
mod macos_keyboard;
#[cfg(target_os = "macos")]
mod macos_login;
#[cfg(target_os = "macos")]
mod macos_paste_watch;
#[cfg(target_os = "macos")]
mod macos_thumbnails;
#[cfg(target_os = "macos")]
mod macos_ui;
#[cfg(target_os = "macos")]
mod macos_vision;
#[cfg(target_os = "macos")]
pub use macos::{SystemFrontmost, SystemPaster};
#[cfg(target_os = "macos")]
pub use macos_files::SystemFileLocator;
#[cfg(target_os = "macos")]
pub use macos_paste_watch::{start_paste_watch, stop_paste_watch};
#[cfg(target_os = "macos")]
pub use macos_thumbnails::SystemThumbnailer;
#[cfg(target_os = "macos")]
pub use macos_ui::{SystemPlayer, keep_videos_inside, round_corners};

#[cfg(target_os = "macos")]
pub use macos_login::login_item_blocked;
#[cfg(target_os = "macos")]
pub use macos_vision::SystemTextRecognizer;

/// Only macOS lets the user veto a login item in its own settings in a way
/// Magpie would not notice otherwise.
#[cfg(not(target_os = "macos"))]
pub fn login_item_blocked(_app_name: &str) -> bool {
    false
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{SystemFrontmost, SystemPaster, SystemPlayer};

/// Not implemented on this platform: files show their names only.
#[cfg(not(target_os = "macos"))]
pub struct SystemThumbnailer;

/// Not implemented on this platform: a moved file counts as deleted.
#[cfg(not(target_os = "macos"))]
pub struct SystemFileLocator;

#[cfg(not(target_os = "macos"))]
impl crate::ports::FileLocator for SystemFileLocator {
    fn bookmark(&self, _file: &std::path::Path) -> Option<Vec<u8>> {
        None
    }

    fn resolve(&self, _bookmark: &[u8]) -> Option<std::path::PathBuf> {
        None
    }
}

/// Whether Magpie can notice pasting in other apps, which the Paste Stack
/// needs.
pub const WATCHES_PASTE: bool = cfg!(target_os = "macos");

#[cfg(not(target_os = "macos"))]
pub fn start_paste_watch(_pasted: impl Fn() + Send + 'static) {}

#[cfg(not(target_os = "macos"))]
pub fn stop_paste_watch() {}

/// Whether bookmarks and pictures of copied files are kept.
pub const KEEPS_FILES: bool = cfg!(target_os = "macos");

/// Not implemented on this platform: no text is found in pictures.
#[cfg(not(target_os = "macos"))]
pub struct SystemTextRecognizer;

#[cfg(not(target_os = "macos"))]
impl crate::ports::TextRecognizer for SystemTextRecognizer {
    fn recognize(&self, _png: &[u8]) -> crate::domain::error::CoreResult<String> {
        Ok(String::new())
    }
}

/// Whether pictures are searched for text. Where they are not, they must not
/// be marked as searched either.
pub const RECOGNIZES_TEXT: bool = cfg!(target_os = "macos");

#[cfg(not(target_os = "macos"))]
impl crate::ports::Thumbnailer for SystemThumbnailer {
    fn thumbnail(
        &self,
        _file: &std::path::Path,
        _points: u32,
    ) -> crate::domain::error::CoreResult<Option<crate::domain::Thumbnail>> {
        Ok(None)
    }
}

/// Windows rounds the corners of borderless windows itself.
#[cfg(not(target_os = "macos"))]
pub fn round_corners<R: tauri::Runtime>(_window: &tauri::WebviewWindow<R>, _radius: f64) {}

/// The page does it by itself here.
#[cfg(not(target_os = "macos"))]
pub fn keep_videos_inside<R: tauri::Runtime>(_window: &tauri::WebviewWindow<R>) {}

#[cfg(not(any(target_os = "macos", windows)))]
mod other {
    use crate::domain::error::CoreResult;
    use crate::domain::{CoreError, TargetApp};
    use crate::ports::{Frontmost, Paster, SoundPlayer};

    /// Frontmost-app lookup is not implemented on this platform.
    pub struct SystemFrontmost;

    impl Frontmost for SystemFrontmost {
        fn app_name(&self) -> Option<String> {
            None
        }

        fn app(&self) -> Option<TargetApp> {
            None
        }
    }

    /// Synthetic paste is not implemented on this platform.
    pub struct SystemPaster;

    impl Paster for SystemPaster {
        fn trust_applies(&self) -> bool {
            false
        }

        fn is_trusted(&self) -> bool {
            false
        }

        fn request_trust(&self) -> bool {
            false
        }

        fn open_trust_settings(&self) -> CoreResult<()> {
            Err(CoreError::Paste("not available on this platform".into()))
        }

        fn activate(&self, _target: &TargetApp) -> bool {
            false
        }

        fn send_paste(&self) -> CoreResult<()> {
            Err(CoreError::Paste("not available on this platform".into()))
        }
    }

    /// Sounds are not implemented on this platform.
    pub struct SystemPlayer;

    impl SoundPlayer for SystemPlayer {
        fn play(&self, _wav: Vec<u8>) -> CoreResult<()> {
            Ok(())
        }
    }
}
#[cfg(not(any(target_os = "macos", windows)))]
pub use other::{SystemFrontmost, SystemPaster, SystemPlayer};
