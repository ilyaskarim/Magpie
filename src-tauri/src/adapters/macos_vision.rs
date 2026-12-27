//! Text recognition with Apple's Vision framework, which works on this Mac
//! and sends nothing anywhere.

use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread, sel};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};

use crate::domain::CoreError;
use crate::domain::error::CoreResult;
use crate::ports::TextRecognizer;

pub struct SystemTextRecognizer;

impl TextRecognizer for SystemTextRecognizer {
    fn recognize(&self, png: &[u8]) -> CoreResult<String> {
        // Runs on a worker thread, which has no autorelease pool.
        autoreleasepool(|_| recognize(png))
    }
}

fn recognize(png: &[u8]) -> CoreResult<String> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request.setUsesLanguageCorrection(true);
    // Since macOS 13; before that it reads English.
    if request.respondsToSelector(sel!(setAutomaticallyDetectsLanguage:)) {
        request.setAutomaticallyDetectsLanguage(true);
    }
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &NSData::with_bytes(png),
        &NSDictionary::<NSString, AnyObject>::new(),
    );
    let requests = NSArray::from_slice(&[AsRef::<VNRequest>::as_ref(&*request)]);
    handler
        .performRequests_error(&requests)
        .map_err(|e| CoreError::Clipboard(format!("text recognition failed: {e}")))?;
    let lines: Vec<String> = request
        .results()
        .map(|found| {
            found
                .iter()
                .filter_map(|line| line.topCandidates(1).firstObject())
                .map(|best| best.string().to_string())
                .collect()
        })
        .unwrap_or_default();
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_words_in_a_picture() {
        let text = SystemTextRecognizer
            .recognize(include_bytes!("../../tests/words.png"))
            .unwrap();
        assert!(text.contains("Invoice total"), "{text}");
        assert!(SystemTextRecognizer.recognize(b"not a picture").is_err());
    }
}
