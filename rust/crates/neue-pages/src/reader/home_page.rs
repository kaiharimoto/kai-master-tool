//! `GuideHomePage.kt` and `GuideComponent.kt`: a custom home and the guide under it as one page for a browser. The book
//! supplies data and never a script; a component of the author's own runs in a sandbox that can read nothing but its pack.

use std::fmt::Write as _;

use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_facts;
use neue_core::ai::report::book::guide_home::GuideHome;
use neue_core::ai::report::book::guide_methodology_html;
use neue_core::ai::report::book::guide_reading_html::{self, Reading};
use neue_core::ai::report::book::key_tagline;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::ydk::deck_exports::base64;
use neue_kit::fonts::FILES;
use neue_store::guide_art::Files;

/// The page's own parts, as Kotlin's app carries them.
macro_rules! part {
    ($name:literal) => {
        include_str!(concat!("../../../../../app/neue/src/commonMain/composeResources/files/guide/", $name))
    };
}
/// A card's own style and script, on the standard page too.
pub const CARD_CSS: &str = part!("cards.css");
/// The same.
pub const CARD_JS: &str = part!("cards.js");
const TEMPLATE: &str = part!("home.html");
const COMPONENT: &str = part!("component.js");
const POSTERS: [&str; 4] = ["poster.webp", "poster.png", "poster.jpg", "poster.jpeg"];

/// What a home's page is made with, beside the reading under it.
pub struct Home<'a> {
    /// The reading.
    pub reading: Reading<'a>,
    /// The files of its pack.
    pub pack: &'a Files,
    /// The cover's picture, an address.
    pub cover: Option<String>,
    /// Whether it is opened here, beside a tuner of its own.
    pub preview: bool,
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn data(kind: &str, bytes: &[u8]) -> String {
    format!("data:{kind};base64,{}", base64(bytes))
}

fn hidden(hide: bool) -> String {
    if hide { "hidden" } else { "" }.to_string()
}

/// The slots of the page's own template filled in one pass, so words that look like a slot stay words.
fn filled(values: &[(&str, String)]) -> Option<String> {
    let mut out = String::with_capacity(TEMPLATE.len());
    let mut rest = TEMPLATE;
    while let Some(at) = rest.find("__") {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let inside = &from[2..];
        let end = inside
            .find("__")
            .filter(|end| *end > 0 && inside[..*end].bytes().all(|b| b.is_ascii_uppercase() || b == b'_'));
        let Some(end) = end else {
            out.push('_');
            rest = &from[1..];
            continue;
        };
        out.push_str(&values.iter().find(|(name, _)| *name == &inside[..end])?.1);
        rest = &inside[end + 2..];
    }
    out.push_str(rest);
    Some(out)
}

/// The chapters: on the cover, and beside the page with their sections.
fn navigation(book: &GuideBook) -> (String, String) {
    let (mut cover, mut links) = (String::new(), String::new());
    let mut before: Option<&str> = None;
    for (i, chapter) in book.chapters.iter().enumerate() {
        let (n, title) = (i + 1, esc(&chapter.title));
        let _ = write!(
            cover,
            r##"<li><a href="#chapter-{n}"><span class="cover-ordinal">{n:02}</span><span>{title}</span></a></li>"##
        );
        let part = esc(&chapter.part);
        let _ = write!(links, r#"<li class="nav-chapter" data-part="{part}">"#);
        if !kotlin::is_blank(&chapter.part) && before != Some(chapter.part.as_str()) {
            let _ = write!(links, r#"<div class="guide-part">{part}</div>"#);
        }
        before = Some(&chapter.part);
        let _ = write!(
            links,
            r##"<a href="#chapter-{n}"><span class="nav-ordinal">{n:02}</span><span>{title}</span></a>"##
        );
        if !chapter.sections.is_empty() {
            links.push_str(r#"<ol class="nav-sections">"#);
            for section in &chapter.sections {
                let _ = write!(links, r##"<li><a href="#d-{}">{}</a></li>"##, esc(&section.id), esc(&section.title));
            }
            links.push_str("</ol>");
        }
        links.push_str("</li>");
    }
    (cover, links)
}

/// `GuideHomePage.render`: the page, of the chapters that are shared.
///
/// # Errors
///
/// The design is not one, or something in the guide cannot be written: in the words said to the person.
pub fn render(source: &GuideBook, with: &Home<'_>) -> Result<String, String> {
    let book = guide_book::for_export(source, guide_book::kept).with_ids();
    let home = &book.home;
    if !home.enabled || home.problem().is_some() {
        return Err("Check the guide design before rendering.".to_string());
    }
    let [regular, medium] = FILES.map(|(_, bytes)| data("font/ttf", bytes));
    let (mut script, mut tuner) = (String::new(), String::new());
    let image = match (home.artwork.as_str(), &with.cover) {
        ("custom", _) => {
            script = component(home, with.pack, false)?;
            if with.preview && with.pack.contains_key("tuner.html") {
                tuner =
                    r#"<div class="dialog-foot"><a id="tune-art" href="tuner.html">Fine-tune artwork</a></div>"#.into();
            }
            r#"<figure class="illustration"><iframe class="guide-art" id="guide-component" sandbox="allow-scripts" referrerpolicy="no-referrer" title="Guide artwork"></iframe></figure>"#.to_string()
        }
        ("cover", Some(cover)) => {
            format!(r#"<figure class="illustration"><img class="cover-image" src="{}" alt=""></figure>"#, esc(cover))
        }
        _ => String::new(),
    };
    let links = with.reading.links;
    let words = |text: &str| links.map_or_else(|| esc(text), |links| links.words(text, false));
    let facts = guide_facts::of(&book.roles, with.reading.decks.main, &[], guide_facts::SEED);
    let tagline = book.key_tagline.resolve(&facts);
    let of_tag = |part: fn(&key_tagline::Display) -> &String| tagline.as_ref().map(part).cloned().unwrap_or_default();
    let (cover, rail) = navigation(&book);
    let contents = if book.chapters.is_empty() {
        String::new()
    } else {
        format!(
            r#"<nav class="cover-contents" id="cover-contents" aria-label="Chapter contents"><h2>Contents</h2><ol style="--contents-rows:{}">{cover}</ol>{}</nav>"#,
            book.chapters.len().div_ceil(2),
            guide_methodology_html::link(&book, "")
        )
    };
    let extras = if kotlin::is_blank(&home.elements) {
        String::new()
    } else {
        format!(r#"<div class="home-extras">{}</div>"#, home.elements)
    };
    let own = |css: &str| if links.is_some() { css.to_string() } else { String::new() };
    let idea = if kotlin::is_blank(&book.big_idea) { &book.subtitle } else { &book.big_idea };
    // The cover's own mentions are the first the index counts, in the order Kotlin asks for them.
    let line =
        |text: &str| guide_reading_html::line(&book, text, &with.reading).map_err(|_| "The guide could not be opened.");
    let (idea, title, tag) = (line(idea)?, words(&book.title), line(&of_tag(|t| &t.text))?);
    let guide = guide_reading_html::render(&book, &with.reading).map_err(|_| "The guide could not be opened.")?;
    let art = if image.is_empty() { "no-art".to_string() } else { format!("art-{}", home.artwork) };
    let sized = facts.deck_size == 0 || book.key_tagline.template == key_tagline::DECK_SIZE;
    let page = filled(&[
        ("TITLE", esc(&book.title)),
        ("FONT_REGULAR", regular),
        ("FONT_MEDIUM", medium),
        ("ART_SCRIPT", script),
        ("TUNER_LINK", tuner),
        ("ILLUSTRATION", image),
        ("ART_CLASS", art),
        ("DESKTOP_SIZE", home.desktop_size.clone()),
        ("MOBILE_SIZE", home.mobile_size.clone()),
        ("HOME_CSS", home.css.clone()),
        ("EXTRAS", extras),
        ("IDEA", idea),
        ("COVER_TITLE", title),
        ("MAIN_DECK_COUNT", facts.deck_size.to_string()),
        ("DECK_HIDDEN", hidden(sized)),
        ("TAG_HIDDEN", hidden(tagline.is_none())),
        ("VALUE_HIDDEN", hidden(kotlin::is_blank(&of_tag(|t| &t.value)))),
        ("TAGLINE_VALUE", esc(&of_tag(|t| &t.value))),
        ("TAGLINE_TEXT", tag),
        ("CARD_CSS", own(CARD_CSS)),
        ("CARD_JS", own(CARD_JS)),
        ("NAV_CSS", part!("navigation.css").to_string()),
        ("NAV_JS", part!("navigation.js").to_string()),
        ("LAYOUTS_CSS", part!("layouts.css").to_string()),
        ("COVER_CONTENTS_CSS", part!("contents.css").to_string()),
        ("GUIDE_READER_CSS", part!("reader.css").to_string()),
        ("COVER_CONTENTS", contents),
        ("CHAPTER_LINKS", rail.clone()),
        (
            "GUIDE_RAIL",
            format!(r#"<nav class="guide-rail" aria-label="Guide contents" tabindex="0"><ol>{rail}</ol></nav>"#),
        ),
        ("CONTINUOUS_GUIDE", guide),
    ]);
    page.ok_or_else(|| "The guide could not be opened.".to_string())
}

/// The artwork's own tuner on a page of its own (`GuideComponent.fullPage`), in the same frame as the artwork.
///
/// # Errors
///
/// The design is not one, or its pack has no tuner: in the words said to the person.
pub fn tuner(home: &GuideHome, pack: &Files) -> Result<String, String> {
    if !home.enabled || home.problem().is_some() {
        return Err("Check the guide design before rendering.".to_string());
    }
    if !pack.contains_key("tuner.html") {
        return Err("No tuner in this design.".to_string());
    }
    Ok(FULL.replace("__SCRIPT__", &component(home, pack, true)?))
}

const FULL: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; frame-src 'self' about:; img-src data: blob:; connect-src data: blob:; media-src data: blob:; worker-src blob:; font-src data:; style-src 'unsafe-inline' data:; script-src 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'">
<title>Guide artwork</title><style>*{margin:0;border:0}iframe{display:block;width:100%;height:100dvh}</style></head>
<body><iframe class="guide-art" id="guide-component" sandbox="allow-scripts" referrerpolicy="no-referrer" title="Artwork settings"></iframe><script>__SCRIPT__</script></body></html>"#;

/// What a file of a pack is served as.
fn kind(path: &str) -> String {
    let small = kotlin::lowercase(path);
    let ext = small.rsplit_once('.').map_or(small.as_str(), |(_, ext)| ext);
    match ext {
        "png" | "gif" | "webp" | "avif" => format!("image/{ext}"),
        "jpg" | "jpeg" => "image/jpeg".into(),
        "svg" => "image/svg+xml".into(),
        "js" | "mjs" => "text/javascript".into(),
        "json" => "application/json".into(),
        "txt" | "glsl" | "vert" | "frag" => "text/plain".into(),
        "css" | "html" => format!("text/{ext}"),
        "woff" | "woff2" | "ttf" | "otf" => format!("font/{ext}"),
        "mp4" | "webm" => format!("video/{ext}"),
        "mp3" => "audio/mpeg".into(),
        "wav" | "ogg" => format!("audio/{ext}"),
        "wasm" => "application/wasm".into(),
        _ => "application/octet-stream".into(),
    }
}

fn markup(home: &GuideHome, files: &Files) -> Result<String, String> {
    if !kotlin::is_blank(&home.component) {
        return Ok(home.component.clone());
    }
    if let Some(page) = files.get("index.html") {
        return Ok(String::from_utf8_lossy(page).into_owned());
    }
    let picture = |name: &&String| kind(name).starts_with("image/") && name.as_str() != "depth.png";
    let poster = POSTERS.into_iter().find(|name| files.contains_key(*name)).map(ToString::to_string);
    let image = poster
        .or_else(|| files.keys().find(picture).cloned())
        .ok_or("Choose a picture, add component code, or include index.html in the ZIP.")?;
    let name = image.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    Ok(format!(r#"<img src="{name}" style="width:100%;height:100%;object-fit:contain" alt="">"#))
}

/// The author's component as data for the page's own script: none of its words are ever part of a script here, and a
/// closing tag among them stays inside the data.
fn component(home: &GuideHome, files: &Files, tuner: bool) -> Result<String, String> {
    let mut packed = Object::default();
    for (path, bytes) in files.iter().filter(|(path, _)| !["index.html", "tuner.html"].contains(&path.as_str())) {
        packed.put(path.clone(), Element::string(data(&kind(path), bytes)));
    }
    let mut payload = Object::default();
    payload.put(
        "html",
        Element::string(match files.get("tuner.html").filter(|_| tuner) {
            Some(page) => String::from_utf8_lossy(page).into_owned(),
            None => markup(home, files)?,
        }),
    );
    payload.put("tuner", Element::literal(tuner.to_string()));
    payload.put("finish", Element::Object(home.finish.clone().unwrap_or_default()));
    payload.put("files", Element::Object(packed));
    let quoted = json::to_text(&Element::string(json::to_text(&Element::Object(payload)))).replace('<', "\\u003c");
    Ok(format!("({COMPONENT})(JSON.parse({quoted}));"))
}
