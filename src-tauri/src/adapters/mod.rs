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
mod macos_thumbnails;
#[cfg(target_os = "macos")]
mod macos_ui;
#[cfg(target_os = "macos")]
pub use macos::{SystemFrontmost, SystemPaster};
#[cfg(target_os = "macos")]
pub use macos_thumbnails::SystemThumbnailer;
#[cfg(target_os = "macos")]
pub use macos_ui::{SystemPlayer, round_corners};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{SystemFrontmost, SystemPaster, SystemPlayer};

/// Not implemented on this platform: files show their names only.
#[cfg(not(target_os = "macos"))]
pub struct SystemThumbnailer;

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
