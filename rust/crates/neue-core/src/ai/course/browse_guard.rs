//! `core/ai/course/BrowseGuard.kt`: what the study may do in the person's logged-in browser, decided before it is done.
//! It stays on the course's hosts over https (and the `DuelingBook` replay pages its chapters link to), reads and follows
//! links, never types, and never presses what buys, posts, changes or ends something.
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
/// else than it seems to.
#[must_use]
pub fn host(url: &str) -> String {
    let u = kotlin::trim(url);
    let Some(at) = u.find("://").filter(|at| *at > 0) else { return String::new() };
    if !u[..at].bytes().all(|b| b.is_ascii_alphabetic()) {
        return String::new();
    }
    let rest = &u[at + 3..];
    // Read both ways, `\` a separator (as Chrome reads it) or not, and refused where they could disagree.
    let up_to = |stops: &[char]| rest.find(stops).map_or(rest, |i| &rest[..i]);
    let authority = up_to(&['/', '\\', '?', '#']);
    let loose = up_to(&['/', '?', '#']);
    let odd = |c: char| c == '@' || c == '\\' || kotlin::is_whitespace_char(c) || c.is_control();
    if authority.chars().chain(loose.chars()).any(odd) {
        return String::new();
    }
    kotlin::lowercase(before(authority, ":"))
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

const LOGIN_WORDS: [&str; 12] = [
    "login", "log-in", "signin", "sign-in", "sign_in", "signup", "sign-up", "register", "auth", "sso", "session",
    "sessions",
];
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
    let path = before(before(tail, "?"), "#");
    let query = before(after_or_empty(tail, "?"), "#");
    let segments: Vec<String> = path.split(['/', '\\']).map(kotlin::lowercase).filter(|s| !s.is_empty()).collect();
    let is_word = |s: &str| LOGIN_WORDS.contains(&s);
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

/// `BrowseGuard.inGuide(href, course)`: whether `href` leads deeper into the course's own guide.
#[must_use]
pub fn in_guide(href: &str, course: &Course) -> bool {
    let Some(url) = chapters::absolute(href, &course.start) else { return false };
    if kotlin::is_blank(&host(&url)) {
        return false;
    }
    starts_ignoring_case(&url, "https://") && under(&url, &course.start)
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

/// `BrowseGuard.clickRefusal(e, course)`: why `e` may not be pressed, or none when it may.
#[must_use]
pub fn click_refusal(e: &PageElement, course: &Course) -> Option<String> {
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
    } else if !kotlin::is_blank(&e.href) && !e.href.starts_with('#') && !starts_ignoring_case(&e.href, "javascript:") {
        open_refusal(&e.href, course)
    } else {
        None
    }
}
