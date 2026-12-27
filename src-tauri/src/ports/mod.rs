//! Traits the services depend on; adapters implement them (AD-1).

pub mod clipboard;
mod file_store;
pub mod frontmost;
mod organizer;
pub mod paster;
pub mod sound;
pub mod store;
mod text_recognizer;
pub mod thumbnailer;

pub use clipboard::{ClipboardReader, ClipboardSequence, ClipboardWatch, ClipboardWriter};
pub use file_store::{FileLocator, FileStore};
pub use frontmost::Frontmost;
pub use organizer::Organizer;
pub use paster::Paster;
pub use sound::SoundPlayer;
pub use store::Store;
pub use text_recognizer::TextRecognizer;
pub use thumbnailer::Thumbnailer;
