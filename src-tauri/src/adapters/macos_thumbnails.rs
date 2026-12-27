//! File thumbnails from Quick Look: the pictures the Finder shows for photos,
//! videos, PDFs and other documents.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSDictionary, NSError, NSString, NSURL};
use objc2_quick_look_thumbnailing::{
    QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes,
    QLThumbnailGenerator, QLThumbnailRepresentation, QLThumbnailRepresentationType,
};

use crate::domain::Thumbnail;
use crate::domain::error::CoreResult;
use crate::ports::Thumbnailer;

/// A large video on a slow disk may take a while; after this the name alone
/// is shown.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Pixels per point, enough for Retina screens.
const SCALE: f64 = 2.0;

pub struct SystemThumbnailer;

impl Thumbnailer for SystemThumbnailer {
    fn thumbnail(&self, file: &Path, points: u32) -> CoreResult<Option<Thumbnail>> {
        // Runs on a worker thread, which has no autorelease pool.
        Ok(autoreleasepool(|_| generate(file, f64::from(points))))
    }
}

/// `None` if Quick Look has nothing for the file.
fn generate(file: &Path, points: f64) -> Option<Thumbnail> {
    if !file.exists() {
        return None;
    }
    let url = NSURL::fileURLWithPath(&NSString::from_str(file.to_str()?));
    // SAFETY: a plain initialiser with a file URL, and the shared generator,
    // which may be used from any thread.
    let (request, generator) = unsafe {
        (
            QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
                QLThumbnailGenerationRequest::alloc(),
                &url,
                CGSize::new(points, points),
                SCALE,
                QLThumbnailGenerationRequestRepresentationTypes::All,
            ),
            QLThumbnailGenerator::sharedGenerator(),
        )
    };
    let (send, receive) = mpsc::channel();
    let done = RcBlock::new(
        move |found: *mut QLThumbnailRepresentation, _error: *mut NSError| {
            // SAFETY: Quick Look passes a valid object or null.
            let thumbnail = unsafe { found.as_ref() }.and_then(encode);
            // The receiver is gone after a timeout.
            let _ = send.send(thumbnail);
        },
    );
    // SAFETY: the block owns what it captures and may run on any thread.
    unsafe { generator.generateBestRepresentationForRequest_completionHandler(&request, &done) };
    receive.recv_timeout(TIMEOUT).unwrap_or_else(|_| {
        // SAFETY: the request was given to this generator above.
        unsafe { generator.cancelRequest(&request) };
        None
    })
}

fn encode(found: &QLThumbnailRepresentation) -> Option<Thumbnail> {
    // SAFETY: reads properties of a valid representation; the dictionary of
    // PNG options is empty.
    let (kind, png) = unsafe {
        let image = found.CGImage();
        let bitmap: Retained<NSBitmapImageRep> =
            NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
        let png = bitmap
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())?;
        (found.r#type(), png)
    };
    Some(Thumbnail {
        png: png.to_vec(),
        is_icon: kind == QLThumbnailRepresentationType::Icon,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_gets_a_thumbnail_and_a_missing_file_none() {
        let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/icon.png");
        let found = SystemThumbnailer.thumbnail(&icon, 64).unwrap().unwrap();
        assert!(!found.is_icon);
        assert!(found.png.starts_with(b"\x89PNG"));

        let missing = Path::new("/nonexistent/picture.png");
        assert_eq!(SystemThumbnailer.thumbnail(missing, 64).unwrap(), None);
    }
}
