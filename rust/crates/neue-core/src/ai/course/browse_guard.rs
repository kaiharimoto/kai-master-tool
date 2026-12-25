//! `core/ai/course/BrowseGuard.kt`: what the study may do in the person's logged-in browser, decided before it is done.
//! It stays on the course's hosts over https (and the `DuelingBook` replay pages its chapters link to), reads and follows
//! links, never types, and presses only what is known to show more of the course: whatever says anything else, in any language, or
//! nothing, is left alone.
//!
//! Parity lane: `course-guard`.

use std::sync::LazyLock;

use super::course::Course;
use super::{after, after_or_empty, before, chapters, db_replay, no_www, starts_ignoring_case};
use crate::ai::take;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx_class;

kotlinx_class! {
    /// `PageElement`: one thing on a page the study could press, as the browser reports it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PageElement {
        /// The browser's handle for it.
        "ref" => pub handle: i32,
        /// Its tag.
        "tag" => pub tag: String,
        /// What it says.
        "text" => pub text: String = String::new(),
        /// Where it leads.
        "href" => pub href: String = String::new(),
        /// An input's or a button's type.
        "type" => pub kind: String = String::new(),
        /// Its role.
        "role" => pub role: String = String::new(),
        /// Inside a form: pressing it may send the form.
        "inForm" => pub in_form: bool = false,
        /// A link that downloads a file.
        "download" => pub download: bool = false,
        /// Its autocomplete, name and aria words, lowercase.
        "hints" => pub hints: String = String::new(),
        /// It says of itself that it opens and shuts a part of the page (`aria-expanded`).
        "opens" => pub opens: bool = false,
    }
}

/// `BrowseGuard.hosts(course)`: its own list, and always the start's host, each once in order.
#[must_use]
pub fn hosts(course: &Course) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in course.hosts.iter().cloned().chain([host(&course.start)]) {
        let lower = kotlin::lowercase(&h);
        let h = no_www(&lower).to_string();
        if !kotlin::is_blank(&h) && !out.contains(&h) {
            out.push(h);
        }
    }
    out
}

/// `BrowseGuard.host(url)`: the host, lowercase, port aside; empty when the address could lead the browser somewhere
/// else than it seems to: a host with anything in it but letters, digits, dots, hyphens and underscores, which alone every
/// reader of an address reads as they stand, or a port that is no number.
#[must_use]
pub fn host(url: &str) -> String {
    let u = kotlin::trim(url);
    let Some(at) = u.find("://").filter(|at| *at > 0) else { return String::new() };
    if !u[..at].bytes().all(|b| b.is_ascii_alphabetic()) {
        return String::new();
    }
    let rest = &u[at + 3..];
    let authority = rest.find(['/', '?', '#']).map_or(rest, |i| &rest[..i]);
    let host = before(authority, ":");
    if !host.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b)) {
        return String::new();
    }
    if !after_or_empty(authority, ":").bytes().all(|b| b.is_ascii_digit()) {
        return String::new();
    }
    host.to_ascii_lowercase()
}

fn on_site(h: &str, allowed: &[String]) -> bool {
    allowed.iter().any(|a| h == a || h.ends_with(&format!(".{a}")))
}

/// `BrowseGuard.openRefusal(url, course)`: why `url` may not be opened, or none when it may.
#[must_use]
pub fn open_refusal(url: &str, course: &Course) -> Option<String> {
    let u = kotlin::trim(url);
    if !starts_ignoring_case(u, "https://") {
        return Some(format!("Only https pages are opened: {u}"));
    }
    let full = host(u);
    let h = no_www(&full);
    if kotlin::is_blank(h) {
        return Some(format!("Not an address: {u}"));
    }
    if db_replay::is_replay(u) {
        return None;
    }
    let allowed = hosts(course);
    if !on_site(h, &allowed) {
        return Some(format!(
            "{h} is not one of this course's sites ({}). The study stays on the course.",
            allowed.join(", ")
        ));
    }
    None
}

/// `BrowseGuard.landedRefusal(landed, course, replay)`: why the browser may not stay where it ended up, or none.
#[must_use]
pub fn landed_refusal(landed: &str, course: &Course, replay: bool) -> Option<String> {
    let u = kotlin::trim(landed);
    let full = host(u);
    let h = no_www(&full);
    let allowed = hosts(course);
    let https = starts_ignoring_case(u, "https://");
    if https && !kotlin::is_blank(h) && on_site(h, &allowed) {
        return None;
    }
    if https && replay && db_replay::is_replay(u) {
        return None;
    }
    let shown = if kotlin::is_blank(h) { take(u, 80) } else { h.to_string() };
    let place = if kotlin::is_blank(&shown) { "nowhere" } else { &shown };
    Some(format!(
        "The page ended up at {place}, not on this course's sites ({}{}). The study stays on the course.",
        allowed.join(", "),
        if replay { ", or a DuelingBook replay" } else { "" }
    ))
}

const LOGIN_WORDS: [&str; 23] = [
    "login",
    "log-in",
    "log_in",
    "logon",
    "log-on",
    "signin",
    "sign-in",
    "sign_in",
    "signon",
    "sign-on",
    "signup",
    "sign-up",
    "sign_up",
    "register",
    "auth",
    "oauth",
    "oauth2",
    "authorize",
    "authenticate",
    "authentication",
    "sso",
    "session",
    "sessions",
];
/// The endings of a page a server makes, which a segment is read without.
const PAGE_ENDS: [&str; 7] = [".html", ".htm", ".php", ".aspx", ".asp", ".jsp", ".do"];
const RETURN_KEYS: [&str; 9] = [
    "redirect",
    "redirect_to",
    "redirect_uri",
    "redirect_url",
    "return_to",
    "returnto",
    "return_url",
    "returnurl",
    "next",
];

/// `BrowseGuard.loginPage(url, hasPassword)`: whether the page asks for a login: a password field, a path segment that
/// is a login word, or a query sending the person back afterwards beside a segment that begins with one.
#[must_use]
pub fn login_page(url: &str, has_password: bool) -> bool {
    if has_password {
        return true;
    }
    let rest = after(kotlin::trim(url), "://");
    let tail = rest.find(['/', '\\', '?', '#']).map_or("", |at| &rest[at..]);
    let own = host(url);
    let is_word = |s: &str| LOGIN_WORDS.contains(&s);
    if own.contains('.') && is_word(before(&own, ".")) {
        return true;
    }
    let turned = after_or_empty(tail, "#");
    let turned = turned.strip_prefix('!').unwrap_or(turned);
    let turned = if turned.starts_with('/') { before(turned, "?") } else { "" };
    let path = before(before(tail, "?"), "#");
    let query = before(after_or_empty(tail, "?"), "#");
    let parts = path.split(['/', '\\']).chain(turned.split(['/', '\\']));
    let segments: Vec<String> = parts.map(segment).filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| is_word(s)) {
        return true;
    }
    let pairs: Vec<(String, String)> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| (kotlin::lowercase(before(p, "=")), kotlin::lowercase(after_or_empty(p, "="))))
        .collect();
    if !pairs.iter().any(|(k, _)| RETURN_KEYS.contains(&k.as_str())) {
        return false;
    }
    let in_values = pairs.iter().any(|(_, v)| v.replace("%2f", "/").split(['/', '?', '&', '=']).any(is_word));
    segments.iter().any(|s| LOGIN_WORDS.iter().any(|w| s.starts_with(w))) || in_values
}

/// `raw` with each ASCII letter, hyphen and dot written as its number read.
fn letters(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let written = rest.get(at + 1..at + 3).filter(|two| two.bytes().all(|b| b.is_ascii_hexdigit()));
        let read = written.and_then(|two| u8::from_str_radix(two, 16).ok()).map(char::from);
        if let Some(c) = read.filter(|c| c.is_ascii_alphabetic() || matches!(c, '-' | '.')) {
            out.push(c);
            rest = &rest[at + 3..];
        } else {
            out.push('%');
            rest = &rest[at + 1..];
        }
    }
    out + rest
}

/// `segment(raw)`: a part of a path as the server reads it, lowercase, what follows a `;` and a page's ending left off.
fn segment(raw: &str) -> String {
    let plain = kotlin::lowercase(&letters(raw));
    let plain = before(&plain, ";");
    PAGE_ENDS.iter().find_map(|end| plain.strip_suffix(end)).unwrap_or(plain).to_string()
}

/// Whether a step back up stands in the path of `url`.
fn climbs(url: &str) -> bool {
    before(before(url, "?"), "#").split(['/', '\\']).any(|part| letters(part) == "..")
}

/// `BrowseGuard.inGuide(href, course)`: whether `href` leads deeper into the course's own guide, with no step back up in it.
#[must_use]
pub fn in_guide(href: &str, course: &Course) -> bool {
    let Some(url) = chapters::absolute(href, &course.start) else { return false };
    if kotlin::is_blank(&host(&url)) {
        return false;
    }
    starts_ignoring_case(&url, "https://") && under(&url, &course.start) && !climbs(&url)
}

fn under(url: &str, start: &str) -> bool {
    let place = |u: &str| {
        let lower = kotlin::lowercase(after(u, "://"));
        before(before(no_www(&lower), "?"), "#").trim_end_matches('/').to_string()
    };
    place(url).starts_with(&format!("{}/", place(start)))
}

static FORBIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        concat!(
            r"\b(buy|purchase|checkout|check\s*out|pay|payment|subscribe|subscription|upgrade|unlock|tip|donate|gift|cart|order|",
            r"post|reply|comment|message|send|chat|review|rate|rating|report|flag|follow|unfollow|like|share|invite|",
            r"delete|remove|cancel|unsubscribe|refund|log\s*out|logout|sign\s*out|signout|settings|account|billing|",
            r"edit|save\s+changes|submit|book|schedule|claim|redeem)\b"
        ),
        true,
    )
});

static SECRET_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(password|passwd|cc-|card|cvc|cvv|iban|otp|one-time|2fa|email|login|username)", true)
});

/// `READS`: what shows more of a course says one of these,
const READS: [&str; 63] = [
    "show",
    "read",
    "see",
    "view",
    "load",
    "expand",
    "collapse",
    "hide",
    "open",
    "close",
    "next",
    "previous",
    "prev",
    "back",
    "forward",
    "more",
    "less",
    "play",
    "pause",
    "replay",
    "resume",
    "mute",
    "unmute",
    "chapter",
    "chapters",
    "lesson",
    "lessons",
    "section",
    "sections",
    "part",
    "parts",
    "page",
    "pages",
    "module",
    "modules",
    "video",
    "videos",
    "transcript",
    "transcripts",
    "caption",
    "captions",
    "subtitles",
    "contents",
    "overview",
    "introduction",
    "summary",
    "notes",
    "text",
    "picture",
    "pictures",
    "image",
    "images",
    "guide",
    "guides",
    "reading",
    "details",
    "answer",
    "answers",
    "solution",
    "solutions",
    "decklist",
    "decklists",
    "sidebar",
];
/// `BESIDE`: and beside it numbers and these alone.
const BESIDE: [&str; 23] = [
    "the", "of", "to", "a", "an", "and", "in", "on", "at", "all", "full", "whole", "this", "table", "list", "deck",
    "continue", "go", "skip", "from", "here", "up", "down",
];
/// `MARKS`: the marks that say nothing: those of a sentence, and the arrows of a page that opens or turns.
const MARKS: &str = ".,:;!?'\"()[]<>/|&+-\u{2010}\u{2013}\u{2014}\u{2026}\u{b7}\u{2022}\u{2018}\u{2019}\u{201c}\u{201d}\u{ab}\u{bb}\u{2039}\u{203a}\u{2190}\u{2191}\u{2192}\u{2193}\u{25b2}\u{25b4}\u{25b6}\u{25b8}\u{25ba}\u{25bc}\u{25be}\u{25c0}\u{25c2}\u{25c4}\u{d7}\u{2715}";
/// `SIGNS`: what a button with no words of its own names itself by, where it plays, turns or opens.
const SIGNS: [&str; 9] = ["play", "pause", "next", "previous", "prev", "expand", "collapse", "transcript", "captions"];

/// `reads(e)`: whether `e` says, in words known to the study, that it shows more of the course.
fn reads(e: &PageElement) -> bool {
    if e.text.chars().any(|c| !c.is_ascii_alphanumeric() && !MARKS.contains(c) && !kotlin::is_whitespace_char(c)) {
        return false;
    }
    let words = |of: &str| -> Vec<String> {
        let parts = of.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
        parts.map(str::to_ascii_lowercase).collect()
    };
    let said = words(&e.text);
    if said.is_empty() {
        return words(&e.hints).iter().any(|w| SIGNS.contains(&w.as_str()));
    }
    let shows = |w: &String| READS.contains(&w.as_str());
    let beside = |w: &String| BESIDE.contains(&w.as_str()) || w.bytes().all(|b| b.is_ascii_digit());
    said.iter().any(shows) && said.iter().all(|w| shows(w) || beside(w))
}

/// `BrowseGuard.clickRefusal(e, course, heard)`: why `e` may not be pressed, or none when it may. `heard`: it is not what is
/// pressed but what that stands in, and hears the press too; a plain box that says nothing of itself is then judged by its
/// names alone.
#[must_use]
pub fn click_refusal(e: &PageElement, course: &Course, heard: bool) -> Option<String> {
    let leads = !kotlin::is_blank(&e.href) && !e.href.starts_with('#') && !starts_ignoring_case(&e.href, "javascript:");
    let role = kotlin::lowercase(&e.role);
    let joined = format!("{} {}", e.text, e.hints);
    let words = kotlin::trim(&joined);
    let tag = kotlin::lowercase(&e.tag);
    let kind = kotlin::lowercase(&e.kind);
    if tag == "input" && !["checkbox", "radio", "button"].contains(&kind.as_str()) {
        Some("Fields are never typed in or pressed: the study only reads and follows links.".to_string())
    } else if tag == "textarea" || tag == "select" {
        Some("Fields are never typed in or pressed.".to_string())
    } else if tag != "a" && SECRET_FIELD.contains_match_in(&e.hints) {
        Some("That is a login or payment field: never touched.".to_string())
    } else if e.download {
        Some("Downloads are never started.".to_string())
    } else if tag == "a" && in_guide(&e.href, course) {
        // A link deeper into the guide itself is reading, whatever its title says.
        None
    } else if kind == "submit" || (e.in_form && tag != "a") {
        Some("Forms are never sent.".to_string())
    } else if FORBIDDEN.contains_match_in(words) {
        Some(format!(
            "\u{201c}{}\u{201d} could buy, post, change or end something: the study never presses it.",
            take(words, 60)
        ))
    } else if let Some(why) = leads.then(|| open_refusal(&e.href, course)).flatten() {
        Some(why)
    } else {
        let opens = tag == "summary" || (tag != "input" && (role == "tab" || e.opens));
        let plain = !["a", "button", "summary", "input"].contains(&tag.as_str())
            && !["button", "link", "tab"].contains(&role.as_str());
        let shows = (leads && db_replay::is_replay(&e.href))
            || opens
            || (heard && plain && kotlin::is_blank(&e.text))
            || reads(e);
        (!shows).then(|| {
            let said = take(words, 60);
            format!("\u{201c}{said}\u{201d} is not known to only show more of the course: the study leaves it alone.")
        })
    }
}
