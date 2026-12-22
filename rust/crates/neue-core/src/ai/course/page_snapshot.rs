//! `core/ai/course/PageSnapshot.kt`: a chapter's page as the study read it, kept whole as `pages/<n>.page.json`: its
//! links, its pictures and whether it held a video.
//!
//! Parity lane: `course-kept`.

use std::sync::LazyLock;

use super::before;
use crate::ai::take;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `SavedLink`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SavedLink {
        /// What it says.
        "text" => pub text: String,
        /// Where it leads.
        "href" => pub href: String,
    }
}

kotlinx_class! {
    /// `SavedPicture`: a picture of the page, kept.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SavedPicture {
        /// Its number in the chapter's words.
        "n" => pub n: i32,
        /// Its name under the chapter's pictures folder.
        "file" => pub file: String,
        /// What the page said of it.
        "alt" => pub alt: String = String::new(),
        /// Where it came from.
        "src" => pub src: String = String::new(),
        /// The words just before it.
        "near" => pub near: String = String::new(),
        /// Its width.
        "w" => pub w: i32 = 0,
        /// Its height.
        "h" => pub h: i32 = 0,
    }
}

kotlinx_class! {
    /// `PageSnapshot`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PageSnapshot {
        /// The page.
        "url" => pub url: String,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// When it was kept.
        "at" => pub at: i64 = 0,
        /// Its links.
        "links" => pub links: Vec<SavedLink> = Vec::new(),
        /// Its pictures.
        "pictures" => pub pictures: Vec<SavedPicture> = Vec::new(),
        /// It carried a video player.
        "video" => pub video: bool = false,
    }
}

kotlinx_class! {
    /// `PageImage`: a picture the page shows, as the browser lists it before it is kept.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PageImage {
        /// Its number, from 1, in the page's order.
        "n" => pub n: i32,
        /// Where it comes from.
        "src" => pub src: String,
        /// What the page says of it.
        "alt" => pub alt: String = String::new(),
        /// The words just before it.
        "near" => pub near: String = String::new(),
        /// Its width.
        "w" => pub w: i32 = 0,
        /// Its height.
        "h" => pub h: i32 = 0,
    }
}

/// `PageSnapshots.MIN_SIDE`: smaller, either side, is an icon.
pub const MIN_SIDE: i32 = 120;
/// `PageSnapshots.MAX_PICTURES`.
pub const MAX_PICTURES: usize = 60;
/// `PageSnapshots.MAX_BYTES`.
pub const MAX_BYTES: i32 = 8 * 1024 * 1024;

/// `PageSnapshots.worth(images)`: the pictures worth keeping, each once by where it came from, in the page's order.
#[must_use]
pub fn worth(images: &[PageImage]) -> Vec<&PageImage> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for i in images {
        if kotlin::is_blank(&i.src) || i.src.starts_with("data:") || i.w < MIN_SIDE || i.h < MIN_SIDE {
            continue;
        }
        let from = before(&i.src, "#");
        if !seen.contains(&from) {
            seen.push(from);
            out.push(i);
        }
    }
    out.truncate(MAX_PICTURES);
    out
}

/// `PageSnapshots.extension(bytes)`: the file extension for a picture's bytes, read from its first ones.
#[must_use]
pub fn extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if bytes.len() >= 8 && bytes.starts_with(b"\x89PNG") {
        Some("png")
    } else if bytes.len() >= 6 && bytes.starts_with(b"GIF") {
        Some("gif")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RI") && bytes[8..].starts_with(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// `PageSnapshots.mediaType(file)`.
#[must_use]
pub fn media_type(file: &str) -> &'static str {
    match kotlin::lowercase(super::after_last(file, ".")).as_str() {
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/jpeg",
    }
}

/// `PageSnapshots.marker(n, alt)`: how a picture is marked in the chapter's words.
#[must_use]
pub fn marker(n: i32, alt: &str) -> String {
    let alt = kotlin::trim(alt);
    let said = if alt.is_empty() { String::new() } else { format!(": {}", take(alt, 120)) };
    format!("[Picture {n}{said}]")
}

static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[Picture (\d{1,3})\b", false));

/// `PageSnapshots.marked(text)`: the numbers of the pictures `text` marks, each once.
#[must_use]
pub fn marked(text: &str) -> Vec<i32> {
    let mut out = Vec::new();
    for n in MARK.find_all(text).iter().filter_map(|m| kotlin::to_int_or_null(m.group(1))) {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// `PageSnapshots.json`.
const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

/// `PageSnapshots.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<PageSnapshot> {
    kotlinx::decode(text.filter(|t| !kotlin::is_blank(t))?, &JSON).ok()
}

/// `PageSnapshots.write(s)`.
///
/// # Errors
///
/// None that a page can hold: it has no floats.
pub fn write(s: &PageSnapshot) -> Result<String, Failure> {
    kotlinx::encode(s, &JSON)
}
