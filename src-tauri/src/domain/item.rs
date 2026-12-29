//! Clipboard history items (AD-3, AD-4, AD-13, AD-16).

use sha2::{Digest, Sha256};

use super::file_ref::FileRef;
use super::flavor::Flavor;
use super::html;
use super::secret::is_secret;

/// Maximum number of characters in a list preview (AD-16).
pub const PREVIEW_CHARS: usize = 200;

/// A larger picture (as PNG) is not kept.
pub const MAX_IMAGE_BYTES: usize = 50 * 1024 * 1024;

/// All pictures together; beyond this the oldest go. Pinned items and those
/// in lists are not counted.
pub const MAX_ALL_IMAGES_BYTES: i64 = 1024 * 1024 * 1024;

/// What an item holds. Stored as a lowercase string in the DB and the DTOs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Text,
    Html,
    Image,
    Files,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Text => "text",
            ItemKind::Html => "html",
            ItemKind::Image => "image",
            ItemKind::Files => "files",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "text" => Some(ItemKind::Text),
            "html" => Some(ItemKind::Html),
            "image" => Some(ItemKind::Image),
            "files" => Some(ItemKind::Files),
            _ => None,
        }
    }
}

/// The one dedupe key (AD-3): lowercase hex SHA-256 over the kind, a NUL
/// separator, then the canonical payload bytes.
pub fn dedupe_key(kind: ItemKind, payload: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(kind.as_str().as_bytes());
    h.update([0u8]);
    h.update(payload);
    hex::encode(h.finalize())
}

/// The size is part of the key: 100×200 and 200×100 pictures of one colour
/// have the same pixels.
fn image_key(image: &ClipboardImage) -> String {
    let size = format!("{}x{}\0", image.image.width, image.image.height);
    dedupe_key(
        ItemKind::Image,
        &[size.as_bytes(), image.rgba.as_slice()].concat(),
    )
}

/// A plain-text preview of at most [`PREVIEW_CHARS`] characters, with leading
/// whitespace removed.
pub fn preview(text: &str) -> String {
    text.trim_start().chars().take(PREVIEW_CHARS).collect()
}

/// Whether a copied text is worth keeping: whitespace-only copies are not.
pub fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// An image as stored: PNG bytes and its size in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Everything about a deleted item, so that the deletion can be undone. Kept
/// in memory only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedItem {
    pub id: String,
    pub kind: ItemKind,
    pub content_hash: String,
    pub content: ItemContent,
    /// The user's own name for it.
    pub name: Option<String>,
    /// The ids of the lists it was in.
    pub lists: Vec<String>,
    pub file_refs: Vec<FileRef>,
    /// See [`crate::ports::Store::set_image_text`].
    pub image_text: Option<String>,
    pub flavor: Option<Flavor>,
    pub source_app: Option<String>,
    pub created_at: i64,
    pub last_copied_at: i64,
    pub pinned: bool,
    /// See [`NewCapture::expires_at`].
    pub expires_at: Option<i64>,
}

impl DeletedItem {
    /// Its time ran out after it was deleted.
    pub fn is_overdue(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|at| at <= now)
    }
}

/// A small picture of a copied file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    pub png: Vec<u8>,
    /// Only the icon of the file's type, not a picture of its contents.
    pub is_icon: bool,
}

/// An image as read from the clipboard. The decoded pixels identify it (the
/// same picture can arrive in different encodings).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardImage {
    pub image: ImageData,
    pub rgba: Vec<u8>,
}

/// Every representation read from one clipboard state (AD-13).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardContent {
    pub text: Option<String>,
    pub html: Option<String>,
    pub image: Option<ClipboardImage>,
    /// Absolute paths; empty if none.
    pub files: Vec<String>,
}

/// Every stored representation of an item, written back together (AD-13).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemContent {
    pub text: Option<String>,
    pub html: Option<String>,
    pub image: Option<ImageData>,
    pub files: Vec<String>,
}

impl ItemContent {
    /// Text without its formatting. Images and files are not text and stay
    /// as they are.
    pub fn into_plain(mut self) -> Self {
        if self.text.is_some() && self.image.is_none() && self.files.is_empty() {
            self.html = None;
        }
        self
    }

    fn is_text(&self) -> bool {
        self.text.is_some() && self.image.is_none() && self.files.is_empty()
    }

    /// Joins neighbours that fit into one paste: texts, one per line and
    /// without formatting, and files. Everything else stays separate.
    pub fn merge(contents: Vec<Self>) -> Vec<Self> {
        let mut merged: Vec<Self> = Vec::new();
        for next in contents {
            match merged.last_mut() {
                Some(last) if last.is_text() && next.is_text() => {
                    let text = last.text.get_or_insert_default();
                    text.push('\n');
                    text.push_str(next.text.as_deref().unwrap_or_default());
                    last.html = None;
                }
                Some(last) if !last.files.is_empty() && !next.files.is_empty() => {
                    last.files.extend(next.files);
                    // They describe one of the items only.
                    last.text = None;
                    last.html = None;
                    last.image = None;
                }
                _ => merged.push(next),
            }
        }
        merged
    }
}

/// A capture about to be recorded. `id` is used only if no row with the same
/// `content_hash` exists yet; otherwise the existing row is bumped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCapture {
    pub id: String,
    pub kind: ItemKind,
    pub content_hash: String,
    /// The plain-text form, used for search too; empty if there is none.
    pub plain_text: String,
    pub html: Option<String>,
    pub image: Option<ImageData>,
    pub files: Vec<String>,
    pub source_app: Option<String>,
    /// Unix milliseconds UTC (AD-4).
    pub at: i64,
    /// When it is deleted by itself, for a likely secret; `None` if never.
    pub expires_at: Option<i64>,
}

impl NewCapture {
    /// Classifies what was copied (files > image > html > text, AD-13) and
    /// computes its key. `None` if there is nothing worth keeping.
    pub fn from_clipboard(
        content: ClipboardContent,
        source_app: Option<String>,
        at: i64,
    ) -> Option<Self> {
        let html = content.html.filter(|h| !is_blank(h));
        // Prefer the app's own plain text; otherwise derive it so the item
        // can still be found and named.
        let plain_text = content
            .text
            .filter(|t| !is_blank(t))
            .or_else(|| html.as_deref().map(html::to_text))
            .unwrap_or_default();
        let plain_text = if plain_text.is_empty() && !content.files.is_empty() {
            file_names(&content.files)
        } else {
            plain_text
        };

        let (kind, content_hash) = if !content.files.is_empty() {
            (
                ItemKind::Files,
                dedupe_key(ItemKind::Files, files_key(&content.files).as_bytes()),
            )
        } else if let Some(image) = &content.image {
            (ItemKind::Image, image_key(image))
        } else if let Some(html) = html.as_deref().filter(|h| {
            // Markup around nothing visible is as blank as white space.
            !plain_text.is_empty() || h.to_ascii_lowercase().contains("<img")
        }) {
            let payload = format!("{plain_text}\0{html}");
            (
                ItemKind::Html,
                dedupe_key(ItemKind::Html, payload.as_bytes()),
            )
        } else if !is_blank(&plain_text) {
            (
                ItemKind::Text,
                dedupe_key(ItemKind::Text, plain_text.as_bytes()),
            )
        } else {
            return None;
        };
        Some(Self {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            content_hash,
            plain_text,
            html,
            // The Finder adds only a picture of the file's icon.
            image: content
                .image
                .map(|i| i.image)
                .filter(|_| kind != ItemKind::Files || source_app.as_deref() != Some("Finder")),
            files: content.files,
            source_app,
            at,
            expires_at: None,
        })
    }

    /// Whether it is likely a password, key or card number. Pictures and
    /// files are not looked at.
    pub fn is_secret(&self) -> bool {
        matches!(self.kind, ItemKind::Text | ItemKind::Html) && is_secret(&self.plain_text)
    }

    /// Whether it is a link or a colour, for text and HTML.
    pub fn flavor(&self) -> Option<Flavor> {
        matches!(self.kind, ItemKind::Text | ItemKind::Html)
            .then(|| Flavor::of(&self.plain_text))
            .flatten()
    }

    #[cfg(test)]
    pub fn text(text: String, source_app: Option<String>, at: i64) -> Self {
        let content = ClipboardContent {
            text: Some(text),
            ..ClipboardContent::default()
        };
        Self::from_clipboard(content, source_app, at).expect("test text is not blank")
    }
}

/// What identifies a files item.
pub fn files_key(files: &[String]) -> String {
    files.join("\n")
}

/// The names of files, one per line: their plain-text form.
pub fn file_names(files: &[String]) -> String {
    let names: Vec<&str> = files.iter().map(|f| file_name(f)).collect();
    names.join("\n")
}

/// The last component of a path, whichever separator it uses.
pub fn file_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['/', '\\']);
    trimmed.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The one-line label of an item in lists: text for text and HTML, the size
/// of an image, the first file's name and how many more there are.
pub fn label(kind: ItemKind, text: &str, image: Option<&ImageRef>, files: &[String]) -> String {
    match (kind, image, files) {
        (ItemKind::Image, Some(i), _) => format!("Image, {} × {}", i.width, i.height),
        (ItemKind::Image, None, _) => "Image".into(),
        (ItemKind::Files, _, [only]) => file_name(only).into(),
        (ItemKind::Files, _, [first, rest @ ..]) => {
            let files = if rest.len() == 1 { "file" } else { "files" };
            format!("{} and {} more {files}", file_name(first), rest.len())
        }
        (ItemKind::Html, _, _) if is_blank(text) => "Formatted text".into(),
        _ => preview(text),
    }
}

/// The result of recording a capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The stable id of the row, new or existing.
    pub id: String,
    /// `true` if a new row was created, `false` if an existing one was bumped.
    pub inserted: bool,
}

/// A stored image: its path relative to the data root (AD-5) and its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageRef {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

/// One row of the history list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSummary {
    pub id: String,
    pub kind: ItemKind,
    /// The user's own name for it.
    pub name: Option<String>,
    pub preview: String,
    /// For text and HTML.
    pub flavor: Option<Flavor>,
    pub image: Option<ImageRef>,
    /// Absolute paths, for a files item.
    pub files: Vec<String>,
    pub source_app: Option<String>,
    pub created_at: i64,
    pub last_copied_at: i64,
    pub pinned: bool,
    /// Has a picture that was not searched for text yet.
    pub unread_image: bool,
    /// See [`NewCapture::expires_at`].
    pub expires_at: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupe_key_is_stable_sha256_hex() {
        let a = dedupe_key(ItemKind::Text, b"hello");
        assert_eq!(a, dedupe_key(ItemKind::Text, b"hello"));
        assert_eq!(a.len(), 64);
        assert!(
            a.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }

    #[test]
    fn dedupe_key_depends_on_kind_and_payload() {
        let text = dedupe_key(ItemKind::Text, b"hello");
        assert_ne!(text, dedupe_key(ItemKind::Html, b"hello"));
        assert_ne!(text, dedupe_key(ItemKind::Text, b"hello "));
    }

    #[test]
    fn kind_round_trips() {
        for k in [
            ItemKind::Text,
            ItemKind::Html,
            ItemKind::Image,
            ItemKind::Files,
        ] {
            assert_eq!(ItemKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(ItemKind::parse("TEXT"), None);
    }

    #[test]
    fn preview_is_capped_in_chars_not_bytes() {
        let long = "é".repeat(1000);
        let p = preview(&long);
        assert_eq!(p.chars().count(), PREVIEW_CHARS);
        assert_eq!(preview("  \n hi"), "hi");
    }

    #[test]
    fn blank_detection() {
        assert!(is_blank("   \n\t"));
        assert!(is_blank(""));
        assert!(!is_blank(" a "));
    }

    #[test]
    fn new_text_capture_gets_uuid_and_key() {
        let c = NewCapture::text("hello".into(), Some("Notes".into()), 42);
        assert!(uuid::Uuid::parse_str(&c.id).is_ok());
        assert_eq!(c.content_hash, dedupe_key(ItemKind::Text, b"hello"));
        assert_eq!(c.kind, ItemKind::Text);
        assert_ne!(c.id, NewCapture::text("hello".into(), None, 42).id);
    }

    fn image(rgba: &[u8]) -> ClipboardImage {
        ClipboardImage {
            image: ImageData {
                png: b"png".to_vec(),
                width: 2,
                height: 1,
            },
            rgba: rgba.to_vec(),
        }
    }

    #[test]
    fn image_key_depends_on_pixels_and_size() {
        let wide = image(&[7; 8]);
        let mut tall = wide.clone();
        (tall.image.width, tall.image.height) = (1, 2);
        assert_eq!(image_key(&wide), image_key(&wide.clone()));
        assert_ne!(image_key(&wide), image_key(&tall));
        assert_ne!(image_key(&wide), image_key(&image(&[8; 8])));
    }

    fn capture(content: ClipboardContent) -> Option<NewCapture> {
        NewCapture::from_clipboard(content, None, 1)
    }

    #[test]
    fn kind_is_the_first_present_and_everything_is_kept() {
        let mut content = ClipboardContent {
            text: Some("t".into()),
            html: Some("<b>t</b>".into()),
            image: Some(image(&[1, 2, 3, 4])),
            files: vec!["/a/b.txt".into(), "/a/c.txt".into()],
        };
        let c = capture(content.clone()).unwrap();
        assert_eq!(c.kind, ItemKind::Files);
        assert_eq!(
            c.content_hash,
            dedupe_key(ItemKind::Files, b"/a/b.txt\n/a/c.txt")
        );
        assert_eq!(c.plain_text, "t");
        assert!(c.html.is_some() && c.image.is_some());

        content.files.clear();
        let c = capture(content.clone()).unwrap();
        assert_eq!(c.kind, ItemKind::Image);
        assert_eq!(c.content_hash, image_key(&image(&[1, 2, 3, 4])));

        content.image = None;
        let c = capture(content.clone()).unwrap();
        assert_eq!(c.kind, ItemKind::Html);
        content.html = None;
        assert_eq!(capture(content).unwrap().kind, ItemKind::Text);
    }

    #[test]
    fn missing_plain_text_is_derived() {
        let c = capture(ClipboardContent {
            html: Some("<p>Opening <i>hours</i></p>".into()),
            ..ClipboardContent::default()
        })
        .unwrap();
        assert_eq!(c.plain_text, "Opening hours");
        let c = capture(ClipboardContent {
            files: vec!["/a/b.txt".into(), "C:\\d\\e.doc".into()],
            ..ClipboardContent::default()
        })
        .unwrap();
        assert_eq!(c.plain_text, "b.txt\ne.doc");
    }

    #[test]
    fn blank_content_is_not_kept() {
        assert!(capture(ClipboardContent::default()).is_none());
        let blank = ClipboardContent {
            text: Some(" \n".into()),
            html: Some("<meta charset=utf-8><p> </p>".into()),
            ..ClipboardContent::default()
        };
        assert!(capture(blank).is_none());
        let picture = ClipboardContent {
            html: Some("<img src=x>".into()),
            ..ClipboardContent::default()
        };
        assert_eq!(capture(picture).unwrap().kind, ItemKind::Html);
    }

    #[test]
    fn labels_describe_each_kind() {
        let files = |n: usize| vec!["/tmp/budget.xlsx".to_string(); n];
        let l = |n| label(ItemKind::Files, "", None, &files(n));
        assert_eq!(l(1), "budget.xlsx");
        assert_eq!(l(2), "budget.xlsx and 1 more file");
        assert_eq!(l(3), "budget.xlsx and 2 more files");
        let image = ImageRef {
            path: "images/x.png".into(),
            width: 1440,
            height: 900,
        };
        assert_eq!(
            label(ItemKind::Image, "x", Some(&image), &[]),
            "Image, 1440 × 900"
        );
        assert_eq!(label(ItemKind::Html, "", None, &[]), "Formatted text");
        assert_eq!(label(ItemKind::Text, " hi", None, &[]), "hi");
        assert_eq!(file_name("/Users/me/Folder/"), "Folder");
    }
}
