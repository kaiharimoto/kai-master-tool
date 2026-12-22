//! `core/ai/report/book/GuideHome.kt`: a guide's home design, portable apart from its chapters, and what keeps its CSS
//! and its static elements from reaching the page that holds them. The cover's pulse is trusted because a design may
//! not define keyframes of its own (pull request 22): only `@media`, `@supports` and `@container` are let through.
//!
//! Parity lanes: `guide-home`, and `ai-catalogue` for the choices and limits `reader_guide`'s schema says.

use std::sync::LazyLock;

use crate::json::{self, Element, Object};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

/// `GuideHome.artworkChoices`.
pub const ARTWORK_CHOICES: &[&str] = &["cover", "custom", "none"];
/// `GuideHome.sizes`.
pub const SIZES: &[&str] = &["small", "medium", "large"];
/// `GuideHome.COMPONENT_LIMIT`, in bytes of UTF-8.
const COMPONENT_LIMIT: usize = 32 * 1024;
/// `GuideHome.FINISH_LIMIT`, in bytes of UTF-8.
const FINISH_LIMIT: usize = 8 * 1024;
/// `GuideHome.CSS_LIMIT`.
pub const CSS_LIMIT: i32 = 6000;
/// `GuideHome.ELEMENTS_LIMIT`.
pub const ELEMENTS_LIMIT: i32 = 3000;
/// `GuideHome.TAGS`.
pub const TAGS: &str = "div section aside p span strong em small h2 h3 h4 b i ul ol li dl dt dd br";

kotlinx_class! {
    /// `GuideHome`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GuideHome {
        /// Whether the guide has a home of its own.
        "enabled" => pub enabled: bool = false,
        /// The illustration: the deck's cover, a custom one, or none.
        "artwork" => pub artwork: String = "cover".to_string(),
        /// Its size on a desktop.
        "desktopSize" => pub desktop_size: String = "large".to_string(),
        /// Its size on a phone.
        "mobileSize" => pub mobile_size: String = "medium".to_string(),
        /// Local CSS.
        "css" => pub css: String = String::new(),
        /// Static HTML.
        "elements" => pub elements: String = String::new(),
        /// The component's own settings.
        "finish" => pub finish: Option<Object> = None,
        /// The SHA-256 of a separately imported asset pack.
        "assetId" => pub asset_id: String = String::new(),
        /// Full HTML, CSS and JS for the sandboxed artwork frame.
        "component" => pub component: String = String::new(),
    }
}

impl Default for GuideHome {
    fn default() -> Self {
        Self {
            enabled: false,
            artwork: "cover".to_string(),
            desktop_size: "large".to_string(),
            mobile_size: "medium".to_string(),
            css: String::new(),
            elements: String::new(),
            finish: None,
            asset_id: String::new(),
            component: String::new(),
        }
    }
}

/// `GuideHome.format`: every field written, and a field it does not know refused.
const FORMAT: Config = Config { encode_defaults: true, ..Config::DEFAULT };

/// `GuideHome.ranges`: the settings the desktop's renderer reads too.
const RANGES: &[(&str, i32, i32)] = &[
    ("reflectionStrength", 0, 200),
    ("roughness", 5, 95),
    ("lightingAngle", -180, 180),
    ("lightElevation", 10, 85),
    ("depth", 0, 160),
    ("response", 20, 240),
];

static DIGEST: LazyLock<Regex> = LazyLock::new(|| Regex::new("[0-9a-f]{64}", false));
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<([a-z][a-z0-9]*)(?:\s+class\s*=\s*(?:"[a-zA-Z0-9_ -]+"|'[a-zA-Z0-9_ -]+'))?\s*(/?)>"#, false)
});
static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</([a-z][a-z0-9]*)\s*>", false));
static RESOURCES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:url|src|image|image-set|paint|expression)\s*\(", true));
static GROUPS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@(?:media|supports|container)\b", true));

/// A text's length as Kotlin's `Int`.
fn length(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

impl GuideHome {
    /// `problem()`: why this home cannot be used, or none.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        if !ARTWORK_CHOICES.contains(&self.artwork.as_str()) {
            Some("Choose cover, custom or none for the guide artwork.".to_string())
        } else if !self.asset_id.is_empty() && !DIGEST.matches(&self.asset_id) {
            Some("Choose an imported asset pack or enter its lowercase SHA-256.".to_string())
        } else if self.artwork == "custom" && self.asset_id.is_empty() && kotlin::is_blank(&self.component) {
            Some("Add component code or choose an asset pack.".to_string())
        } else if self.component.len() > COMPONENT_LIMIT {
            Some("Keep the inline component to 32 KiB. Import a pack for larger files.".to_string())
        } else if !SIZES.contains(&self.desktop_size.as_str()) || !SIZES.contains(&self.mobile_size.as_str()) {
            Some("Choose small, medium or large for each artwork size.".to_string())
        } else if length(&self.css) > CSS_LIMIT {
            Some(format!("Keep the home CSS to {CSS_LIMIT} characters."))
        } else if length(&self.elements) > ELEMENTS_LIMIT {
            Some(format!("Keep the home elements to {ELEMENTS_LIMIT} characters."))
        } else if !safe_css(&self.css) {
            Some(
                "Use balanced CSS rules with local styles only. The allowed groups are @media, @supports and @container."
                    .to_string(),
            )
        } else if !safe_elements(&self.elements) {
            Some(format!("Use balanced text elements with only a quoted class attribute. Allowed tags are {TAGS}."))
        } else {
            self.finish_problem()
        }
    }

    fn finish_problem(&self) -> Option<String> {
        let settings = self.finish.as_ref()?;
        if json::to_text(&Element::Object(settings.clone())).len() > FINISH_LIMIT {
            return Some("Keep the component settings to 8 KiB.".to_string());
        }
        for (key, low, high) in RANGES {
            let Some(value) = settings.get(key) else { continue };
            let whole = match value {
                Element::Primitive { is_string: false, .. } => value.int_or_null(),
                _ => None,
            };
            if whole.is_none_or(|n| n < *low || n > *high) {
                return Some(format!("Use a whole number in {low}..{high} for {key}."));
            }
        }
        None
    }
}

/// `GuideHome.parse(raw)`: decoded strictly, so an edit this build does not support is never silently dropped.
#[must_use]
pub fn parse(raw: &str) -> Option<GuideHome> {
    kotlinx::decode(raw, &FORMAT).ok()
}

/// `GuideHome.write(home)`.
///
/// # Errors
///
/// A setting that is a number and not finite.
pub fn write(home: &GuideHome) -> Result<String, Failure> {
    kotlinx::encode(home, &FORMAT)
}

/// `GuideHome.patch(home, fields)`: `home` with `fields` set, or none when one does not read.
///
/// # Errors
///
/// As [`write`].
pub fn patch(home: &GuideHome, fields: &Object) -> Result<Option<GuideHome>, Failure> {
    // The settings as kotlinx writes them into its tree: a number read again (`1.50` is `1.5`), as `write` does.
    let written = json::write(&home.write(&FORMAT)?).map_err(|e| Failure::new(e.to_string()))?;
    let Ok(Element::Object(mut current)) = json::parse_strict(&written) else {
        return Err(Failure::new("a home that is no object"));
    };
    for (key, value) in fields.entries() {
        current.put(key, value.clone());
    }
    Ok(parse(&json::to_text(&Element::Object(current))))
}

/// `safeElements(html)`: complete tags with ordinary text between, each closed in order, nothing that loads a
/// resource, names an id or installs an event.
fn safe_elements(html: &str) -> bool {
    let mut open: Vec<String> = Vec::new();
    let mut from = html.find('<');
    while let Some(i) = from {
        let Some(j) = html[i..].find('>').map(|k| i + k) else { return false };
        let token = &html[i..=j];
        if token.starts_with("</") {
            let Some(found) = END.match_entire(token) else { return false };
            if open.pop().as_deref() != Some(found.group(1)) {
                return false;
            }
        } else {
            let Some(found) = TAG.match_entire(token) else { return false };
            let name = found.group(1);
            if !TAGS.split(' ').any(|t| t == name) {
                return false;
            }
            if name != "br" {
                if !found.group(2).is_empty() || open.len() >= 32 {
                    return false;
                }
                open.push(name.to_string());
            }
        }
        from = html[j + 1..].find('<').map(|k| j + 1 + k);
    }
    open.is_empty() && !html.contains('\0')
}

/// `safeCss(css)`: balanced rules outside strings and comments, no escape, no source, and no at-rule but the three
/// grouping ones, so `@keyframes`, `@import` and `@font-face` stay out.
fn safe_css(css: &str) -> bool {
    if css.contains("</") || css.contains('\\') || css.contains('\0') || RESOURCES.contains_match_in(css) {
        return false;
    }
    let text: Vec<char> = css.chars().collect();
    let next = |c: char, from: usize| (from..text.len()).find(|k| text[*k] == c);
    let mut expected: Vec<char> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            '/' if text.get(i + 1) == Some(&'*') => {
                let Some(j) = (i + 2..text.len()).find(|k| text[*k] == '*' && text.get(k + 1) == Some(&'/')) else {
                    return false;
                };
                i = j + 1;
            }
            c @ ('"' | '\'') => {
                let Some(j) = next(c, i + 1) else { return false };
                if text[i + 1..j].iter().any(|x| matches!(x, '\n' | '\r' | '\u{c}')) {
                    return false;
                }
                i = j;
            }
            '@' if !GROUPS.matches_at(&text, i) => return false,
            '{' => expected.push('}'),
            '(' => expected.push(')'),
            '[' => expected.push(']'),
            c @ ('}' | ')' | ']') if expected.pop() != Some(c) => return false,
            _ => {}
        }
        i += 1;
    }
    expected.is_empty()
}
