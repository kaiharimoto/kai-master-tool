//! `GeminiVideo` of `core/ai/video/Video.kt`.
//!
//! Parity lane: `ai-video`. The headings asked for are Kotlin's own words.

use std::sync::LazyLock;

use crate::ai::chat::Usage;
use crate::ai::take;
use crate::ai::tool_spec::content_or_null;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `GeminiVideo.BASE`.
pub const BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
/// `GeminiVideo.FALLBACK_MODEL`.
pub const FALLBACK_MODEL: &str = "gemini-2.5-flash";

const ASKED: &[&str] = &[
    "Report, in plain text with these headings:",
    "DECKLIST: every card shown on screen, section by section (Main, Extra, Side), one line each as \"count x exact card name\". Read the names off the cards and any list shown; mark a name you are unsure of with (?). Say at what time the list is shown.",
    "ABOUT: the player, the event, the placement and the format or banlist, if said or shown.",
    "PLAN: what the deck is trying to do, in the player's own reasoning.",
    "LINES: each combo or line they walk through, step by step with card names, and its timestamp (mm:ss).",
    "CHOICES: each tech, ratio or cut they explain, and why, with timestamps.",
    "SIDING: what they side in and out against each matchup, going first and second.",
    "TIPS: anything else a player of the deck should know (choke points, mistakes to avoid).",
];

/// `GeminiVideo.brief(title, focus)`: what it is asked of a deck profile, with what the person especially wants.
#[must_use]
pub fn brief(title: Option<&str>, focus: Option<&str>) -> String {
    let titled = title.map(|t| format!(" titled \"{t}\"")).unwrap_or_default();
    let mut out = format!(
        "You are watching a Yu-Gi-Oh! video{titled} \u{2014} most likely a deck profile \u{2014} for someone who will play the deck.\n"
    );
    for line in ASKED {
        out += line;
        out.push('\n');
    }
    out += "Quote the player where it matters. Do not invent what the video does not show or say; write \"not covered\" under a heading instead.";
    if let Some(focus) = focus.map(kotlin::trim).filter(|f| !f.is_empty()) {
        out += &format!("\nThey especially want to know: {focus}");
    }
    out
}

fn obj(key: &str, value: Element) -> Element {
    let mut o = Object::default();
    o.push(key, value);
    Element::Object(o)
}

/// `GeminiVideo.request(videoUrl, brief)`: the video, then the brief.
#[must_use]
pub fn request(video_url: &str, brief: &str) -> String {
    let video = obj("file_data", obj("file_uri", Element::string(video_url)));
    let mut turn = Object::default();
    turn.push("role", Element::string("user"));
    turn.push("parts", Element::Array(vec![video, obj("text", Element::string(brief))]));
    json::to_text(&obj("contents", Element::Array(vec![Element::Object(turn)])))
}

fn word<'a>(o: Option<&'a Object>, key: &str) -> Option<&'a str> {
    o?.get(key).and_then(content_or_null)
}

/// What the watching used, where the answer says: what it read of the video, and what it thought and wrote.
#[must_use]
pub fn used(answer: &str) -> Option<Usage> {
    let root = json::parse_strict(answer).ok()?;
    let used = root.as_object()?.get("usageMetadata")?.as_object()?;
    let count = |key: &str| used.get(key).and_then(Element::long_or_null).unwrap_or(0);
    let kept = count("cachedContentTokenCount");
    let output = count("candidatesTokenCount").saturating_add(count("thoughtsTokenCount"));
    let input = count("promptTokenCount").saturating_sub(kept);
    Some(Usage { input, output, cache_read: kept, ..Usage::default() })
}

/// `GeminiVideo.read(status, body)`: what it said, from its answer and the status it came with.
///
/// # Errors
///
/// Why it said nothing, in words for the person.
pub fn read(status: i32, body: &str) -> Result<String, String> {
    let root = json::parse_strict(body).ok();
    let root = root.as_ref().and_then(Element::as_object);
    let error = root.and_then(|r| r.get("error")).and_then(Element::as_object);
    if !(200..=299).contains(&status) || error.is_some() {
        let message = word(error, "message").unwrap_or_default();
        let code = error.and_then(|e| e.get("code")).and_then(Element::int_or_null).unwrap_or(status);
        let low = kotlin::lowercase(message);
        return Err(if message.contains("API key") || code == 401 {
            format!("The Gemini key was refused: {message}")
        } else if code == 403 && (low.contains("private") || low.contains("permission")) {
            format!("Gemini could not open the video: it may be private or age-restricted. ({message})")
        } else if code == 429 {
            "Gemini's limit for this key is reached for now (free keys allow a few hours of video a day). Try again later.".to_string()
        } else if code == 404 {
            format!("Gemini does not know that model. ({message})")
        } else {
            let said = if message.is_empty() { take(body, 200) } else { message.to_string() };
            format!("Gemini answered {code}: {said}")
        });
    }
    let first = match root.and_then(|r| r.get("candidates")) {
        Some(Element::Array(all)) => all.first().and_then(Element::as_object),
        _ => None,
    };
    let first = first.ok_or("Gemini sent no answer.")?;
    let parts = match first.get("content").and_then(Element::as_object).and_then(|c| c.get("parts")) {
        Some(Element::Array(parts)) => parts.as_slice(),
        _ => &[],
    };
    let said: String = parts.iter().filter_map(|p| word(p.as_object(), "text")).collect();
    let text = kotlin::trim(&said);
    let why = word(Some(first), "finishReason");
    if text.is_empty() {
        let why = why.map(|w| format!(" ({w})")).unwrap_or_default();
        return Err(format!("Gemini watched it and said nothing{why}."));
    }
    // A report stopped short is never handed on as whole: said, at its end.
    Ok(match why.filter(|w| *w != "STOP") {
        Some(why) => format!("{text}\n\n{}", cut_note(why)),
        None => text.to_string(),
    })
}

/// `GeminiVideo.cutNote(finishReason)`: the words under a report it did not finish.
#[must_use]
pub fn cut_note(finish_reason: &str) -> String {
    if finish_reason == "MAX_TOKENS" {
        "[Cut off: Gemini reached its length limit here, so the rest of the report is missing. Do not treat the decklist or plan above as complete.]".to_string()
    } else {
        format!(
            "[Cut off: Gemini stopped early ({finish_reason}), so the report may be incomplete. Do not treat it as complete.]"
        )
    }
}

static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"gemini-(\d+(?:\.\d+)?)", false));

/// The models of a key's list that write text; none when the list does not read.
fn names(list: &str) -> Vec<String> {
    let read = json::parse_strict(list).ok();
    let Some(Element::Array(models)) = read.as_ref().and_then(Element::as_object).and_then(|r| r.get("models")) else {
        return Vec::new();
    };
    let name = |m: &Element| {
        let o = m.as_object()?;
        let methods: Vec<&str> = match o.get("supportedGenerationMethods") {
            Some(Element::Array(all)) => all.iter().filter_map(content_or_null).collect(),
            _ => Vec::new(),
        };
        let name = word(Some(o), "name")?;
        let name = name.strip_prefix("models/").unwrap_or(name);
        (methods.is_empty() || methods.contains(&"generateContent")).then(|| name.to_string())
    };
    models.iter().filter_map(name).collect()
}

/// `GeminiVideo.pick(listJson)`: which of the key's models watches: the newest Flash that writes text, else the newest.
#[must_use]
pub fn pick(list: &str) -> String {
    const OTHERS: [&str; 8] = ["tts", "image", "live", "embedding", "audio", "lite", "robotics", "computer"];
    let mut usable = names(list);
    usable.retain(|n| n.starts_with("gemini-") && !OTHERS.iter().any(|o| n.contains(o)));
    let version = |n: &str| VERSION.find(n).and_then(|m| kotlin::to_double_or_null(m.group(1))).unwrap_or(0.0);
    let early = |n: &str| n.contains("preview") || n.contains("exp");
    usable.sort_by(|a, b| {
        let newer = version(b).total_cmp(&version(a));
        newer.then(early(a).cmp(&early(b))).then(kotlin::length(a).cmp(&kotlin::length(b)))
    });
    let flash = usable.iter().find(|n| n.contains("flash"));
    flash.or(usable.first()).map_or(FALLBACK_MODEL, String::as_str).to_string()
}
