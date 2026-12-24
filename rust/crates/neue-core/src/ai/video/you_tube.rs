//! `YouTube` of `core/ai/video/Video.kt`.
//!
//! Parity lane: `ai-video`.

use std::sync::LazyLock;

use crate::ai::tool_spec::content_or_null;
use crate::json;
use crate::kotlin;
use crate::kotlin::regex::Regex;

static SHAPES: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        r"(?:youtube\.com|youtube-nocookie\.com)/(?:watch\?(?:[^#]*&)?v=|embed/|shorts/|live/|v/)([A-Za-z0-9_-]{11})",
        r"youtu\.be/([A-Za-z0-9_-]{11})",
    ]
    .map(|p| Regex::new(p, false))
});

/// `YouTube.id(link)`: the video's id in any of its addresses.
#[must_use]
pub fn id(link: &str) -> Option<String> {
    let link = kotlin::trim(link);
    SHAPES.iter().find_map(|r| r.find(link)).map(|m| m.group(1).to_string())
}

/// `YouTube.watch(id)`: where it is watched, the address Gemini is given.
#[must_use]
pub fn watch(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

/// `YouTube.thumbnail(id)`: its largest picture.
#[must_use]
pub fn thumbnail(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg")
}

/// `YouTube.oembed(id)`: where its title and channel are asked for.
#[must_use]
pub fn oembed(id: &str) -> String {
    format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{id}")
}

/// `YouTube.titleOf(json)`: the title and the channel of that answer.
#[must_use]
pub fn title_of(text: &str) -> Option<(String, Option<String>)> {
    let read = json::parse_strict(text).ok()?;
    let word = |key: &str| read.as_object()?.get(key).and_then(content_or_null).map(str::to_string);
    Some((word("title")?, word("author_name")))
}
