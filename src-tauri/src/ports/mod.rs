//! Traits the services depend on; adapters implement them (AD-1).

pub mod clipboard;
pub mod frontmost;
pub mod paster;
pub mod sound;
pub mod store;
pub mod thumbnailer;

pub use clipboard::{ClipboardReader, ClipboardSequence, ClipboardWatch, ClipboardWriter};
pub use frontmost::Frontmost;
pub use paster::Paster;
pub use sound::SoundPlayer;
pub use store::Store;
pub use thumbnailer::Thumbnailer;
