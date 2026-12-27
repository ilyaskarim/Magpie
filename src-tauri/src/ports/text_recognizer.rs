use crate::domain::error::CoreResult;

/// Reads the text in a picture, on this computer.
pub trait TextRecognizer {
    /// The text in a PNG, one line per line; empty if there is none.
    fn recognize(&self, png: &[u8]) -> CoreResult<String>;
}
