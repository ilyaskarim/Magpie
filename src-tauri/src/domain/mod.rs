//! Pure domain types and rules. No Tauri, OS or SQLite types (AD-1).

pub mod error;
pub mod file_ref;
pub mod filter;
pub mod flavor;
pub mod html;
pub mod item;
pub mod organize;
pub mod privacy;
pub mod search;
pub mod secret;
pub mod settings;
pub mod shortcut;
pub mod sound;
pub mod target;

pub use error::CoreError;
pub use item::{
    ClipboardContent, ClipboardImage, DeletedItem, ImageData, ImageRef, ItemContent, ItemKind,
    ItemSummary, NewCapture, Recorded, Thumbnail,
};
pub use settings::Settings;
pub use target::TargetApp;
