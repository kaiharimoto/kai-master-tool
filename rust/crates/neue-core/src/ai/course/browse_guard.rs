//! `core/ai/course/BrowseGuard.kt`: what the study may do in the person's logged-in browser, decided before it is done.
//! It stays on the course's hosts over https (and the `DuelingBook` replay pages its chapters link to), reads and follows
//! links, never types, and presses only what is known to show more of the course: whatever says anything else, in any language, or
//! nothing, is left alone. Before any of that, what could buy, pay, post, message, follow, change or end something is refused, by
//! its words and by its address, and an address the study opens by itself is judged as one it is to press. A link is opened by its
//! address and never pressed.
//!
//! Parity lane: `course-guard`.

use std::sync::LazyLock;

use super::course::Course;
use super::{after, after_or_empty, before, chapters, db_replay, no_www, starts_ignoring_case};
use crate::ai::{take, text_of, units};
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
        /// What it is called beside its words (`aria-label`, `title`).
        "label" => pub label: String = String::new(),
        /// A link that is a button for all that: one with a script of its own, one that leads to the page it stands on, or one
        /// whose address is no page's.
        "acts" => pub acts: bool = false,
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
    if login_page(u, false) {
        return Some("That address asks for a login: the study never logs in.".to_string());
    }
    doing(u, course).map(|what| {
        let what = take(&what, 60);
        format!("\u{201c}{what}\u{201d} in that address could buy, post, change or end something: the study only opens pages to read.")
    })
}

/// `ACTS`: what an address does something by, wherever it stands in it.
const ACTS: [&str; 65] = [
    "buy",
    "purchase",
    "checkout",
    "pay",
    "payment",
    "payments",
    "subscribe",
    "subscription",
    "subscriptions",
    "upgrade",
    "unlock",
    "tip",
    "donate",
    "donation",
    "gift",
    "cart",
    "basket",
    "bag",
    "order",
    "orders",
    "follow",
    "unfollow",
    "like",
    "unlike",
    "upvote",
    "downvote",
    "share",
    "invite",
    "delete",
    "remove",
    "destroy",
    "cancel",
    "unsubscribe",
    "refund",
    "logout",
    "logoff",
    "signout",
    "signoff",
    "settings",
    "account",
    "accounts",
    "billing",
    "edit",
    "submit",
    "claim",
    "redeem",
    "enroll",
    "enrol",
    "join",
    "send",
    "publish",
    "upload",
    "confirm",
    "renew",
    "trial",
    "wishlist",
    "purchases",
    "carts",
    "checkouts",
    "bookings",
    "deactivate",
    "revoke",
    "accept",
    "leave",
    "disconnect",
];
/// `ENDS`: what is a thing to read as well: it does something only at the end of a path, or as what a query asks for.
const ENDS: [&str; 15] = [
    "post", "reply", "comment", "message", "chat", "review", "rate", "rating", "report", "flag", "book", "schedule",
    "vote", "block", "update",
];
/// `BY`: what stands beside either in the name of what is done, and in no page's title alone.
const BY: [&str; 35] = [
    "add", "to", "now", "my", "your", "the", "a", "an", "item", "new", "all", "place", "confirm", "complete", "one",
    "click", "this", "it", "me", "from", "in", "out", "up", "user", "process", "create", "do", "go", "button",
    "action", "request", "form", "ajax", "wc", "api",
];
/// `DONE_BY`: those of [`BY`] that say so below the course's own start too, where "tip-3" and "follow-up" are chapters.
const DONE_BY: [&str; 17] = [
    "add", "to", "now", "place", "confirm", "complete", "item", "click", "process", "create", "button", "action",
    "request", "form", "ajax", "wc", "api",
];
/// `CAME_FROM`: the keys of a query that say where somebody came from, and ask for nothing.
const CAME_FROM: [&str; 4] = ["ref", "source", "src", "via"];

/// `plain(raw)`: `raw` with its ASCII characters written as numbers read, as often as they were written so.
fn plain(raw: &str) -> String {
    let mut out = raw.to_string();
    for _ in 0..4 {
        let next = decoded(&out);
        if next == out {
            break;
        }
        out = next;
    }
    out
}

fn decoded(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let written = rest.get(at + 1..at + 3).filter(|two| two.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(b) = written.and_then(|two| u8::from_str_radix(two, 16).ok()).filter(u8::is_ascii) {
            out.push(char::from(b));
            rest = &rest[at + 3..];
        } else {
            out.push('%');
            rest = &rest[at + 1..];
        }
    }
    out + rest
}

/// `parts(path)`: the parts of a path as a server may read them, what follows a `;` left off.
fn parts(path: &str) -> Vec<String> {
    let read = plain(path);
    read.split(['/', '\\']).map(|p| before(p, ";").to_string()).filter(|p| !p.is_empty()).collect()
}

/// `withoutEnding(part)`: a page's ending left off.
fn without_ending(part: &str) -> String {
    let all = units(part);
    let ends = |end: &&str| {
        let from = all.len().checked_sub(end.len());
        from.is_some_and(|from| kotlin::equals_ignore_case(&text_of(&all[from..]), end))
    };
    let end = PAGE_ENDS.iter().copied().find(ends).map_or(0, str::len);
    text_of(&all[..all.len() - end])
}

/// The words of `of`, lowercase, whatever joins them.
fn words(of: &str) -> Vec<String> {
    of.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect()
}

fn number(w: &str) -> bool {
    w.bytes().all(|b| b.is_ascii_digit())
}

/// `does(part, last, within)`: whether a part of an address says that it does something; `last`, at the end of its path or as
/// what a query asks for; `within`, below the course's own start, where a chapter's name is likelier.
fn does(part: &str, last: bool, within: bool) -> bool {
    let mut humps = String::new();
    let mut was = ' ';
    for c in without_ending(kotlin::trim(part)).chars() {
        if c.is_ascii_uppercase() && (was.is_ascii_lowercase() || was.is_ascii_digit()) {
            humps.push('-');
        }
        humps.push(c);
        was = c;
    }
    let said = words(&humps);
    if said.is_empty() {
        return false;
    }
    if ACTS.contains(&said.concat().as_str()) {
        return true;
    }
    let ends = |w: &str| ENDS.contains(&w);
    let acts = |w: &str| ACTS.contains(&w) || (last && ends(w));
    let beside = |w: &str| if within { DONE_BY.contains(&w) } else { BY.contains(&w) || number(w) };
    said.iter().any(|w| acts(w)) && said.iter().all(|w| acts(w) || ends(w) || beside(w))
}

/// What follows the site in an address.
fn tail_of(url: &str) -> &str {
    let rest = after(url, "://");
    rest.find(['/', '?', '#']).map_or("", |at| &rest[at..])
}

/// Where a page that turns by itself says that it is, behind the fragment's mark.
fn turned(tail: &str) -> &str {
    let at = after_or_empty(tail, "#");
    let at = at.strip_prefix('!').unwrap_or(at);
    if at.starts_with('/') { at } else { "" }
}

/// `doing(url, course)`: what in the address does something, or none: read off its site's first name, its path and its query.
fn doing(url: &str, course: &Course) -> Option<String> {
    let (tail, home) = (tail_of(url), tail_of(kotlin::trim(&course.start)));
    let (at, start) = (host(url), host(&course.start));
    let own = no_www(&at) == no_www(&start);
    if !own && at.contains('.') && does(before(&at, "."), false, false) {
        return Some(at);
    }
    let way = |of: &str| parts(before(before(of, "?"), "#"));
    let path = way(tail);
    if let Some(up) = path.iter().find(|p| p.starts_with("..")) {
        return Some(up.clone());
    }
    // Where the person said that the course is stands for itself.
    let start = way(home);
    let given = if own { path.iter().zip(&start).take_while(|(a, b)| a == b).count() } else { 0 };
    let turned = turned(tail);
    let below = path.len() - given;
    let within = own && !start.is_empty() && given == start.len();
    let ways: Vec<String> = path.into_iter().skip(given).chain(way(turned)).collect();
    let acts = |i: usize, part: &str| {
        if within && i < below { does(part, false, true) } else { does(part, i + 1 == ways.len(), false) }
    };
    if let Some((_, part)) = ways.iter().enumerate().find(|(i, part)| acts(*i, part)) {
        return Some(part.clone());
    }
    let asked = [before(tail, "#"), turned];
    for pair in asked.iter().flat_map(|of| after_or_empty(of, "?").split(['&', ';'])) {
        let key = plain(before(pair, "="));
        let lower = kotlin::lowercase(&key);
        if lower.starts_with("utm_") || CAME_FROM.contains(&lower.as_str()) {
            continue;
        }
        if does(&key, false, false) {
            return Some(key);
        }
        let value = plain(after_or_empty(pair, "="));
        if let Some(part) = value.split(['/', '?', '&', '=', ',', ':', ' ']).find(|v| does(v, true, false)) {
            return Some(part.to_string());
        }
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
    let turned = before(turned(tail), "?");
    let path = before(before(tail, "?"), "#");
    let query = before(after_or_empty(tail, "?"), "#");
    let ways = parts(path).into_iter().chain(parts(turned));
    let segments: Vec<String> = ways.map(|p| kotlin::lowercase(&without_ending(&p))).collect();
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

/// `BrowseGuard.inGuide(href, course)`: whether `href` leads deeper into the course's own guide. Where its start is a whole
/// site's root, its guide is the pages its list of chapters names, and no other.
#[must_use]
pub fn in_guide(href: &str, course: &Course) -> bool {
    let Some(url) = chapters::absolute(href, &course.start) else { return false };
    if kotlin::is_blank(&host(&url)) || !starts_ignoring_case(&url, "https://") {
        return false;
    }
    let start = place(&course.start);
    if !parts(after_or_empty(&start, "/")).is_empty() {
        return place(&url).starts_with(&format!("{start}/"));
    }
    let page = |u: &str| (place(u), after_or_empty(before(u, "#"), "?").to_string());
    course.chapters.iter().any(|c| page(&c.url) == page(&url))
}

/// `place(u)`: where a page is: its host and its path, lowercase.
fn place(u: &str) -> String {
    let lower = kotlin::lowercase(after(kotlin::trim(u), "://"));
    before(before(no_www(&lower), "?"), "#").trim_end_matches('/').to_string()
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
const READS: [&str; 58] = [
    "show",
    "read",
    "see",
    "view",
    "load",
    "expand",
    "collapse",
    "hide",
    "open",
    "next",
    "previous",
    "prev",
    "back",
    "forward",
    "more",
    "less",
    "play",
    "replay",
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
    "answers",
    "solutions",
    "decklist",
    "decklists",
    "sidebar",
];
/// `BESIDE`: and beside it numbers and these alone.
const BESIDE: [&str; 26] = [
    "the", "of", "to", "a", "an", "and", "in", "on", "at", "all", "full", "whole", "this", "table", "list", "deck",
    "continue", "go", "skip", "from", "here", "up", "down", "pause", "resume", "close",
];
/// `MARKS`: the marks that say nothing: those of a sentence, and the arrows of a page that opens or turns.
const MARKS: &str = ".,:;!?'\"()[]<>/|&+-\u{2010}\u{2013}\u{2014}\u{2026}\u{b7}\u{2022}\u{2018}\u{2019}\u{201c}\u{201d}\u{ab}\u{bb}\u{2039}\u{203a}\u{2190}\u{2191}\u{2192}\u{2193}\u{25b2}\u{25b4}\u{25b6}\u{25b8}\u{25ba}\u{25bc}\u{25be}\u{25c0}\u{25c2}\u{25c4}\u{d7}\u{2715}";
/// `SIGNS`: what a button with no words of its own names itself by, where it plays, turns or opens.
const SIGNS: [&str; 9] = ["play", "pause", "next", "previous", "prev", "expand", "collapse", "transcript", "captions"];

/// `PLAYER`: what says that a button is a player's.
const PLAYER: [&str; 5] = ["play", "pause", "player", "video", "audio"];

/// `known(text)`: whether every word of `text` is one the study knows, and nothing else stands in it.
fn known(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || MARKS.contains(c) || kotlin::is_whitespace_char(c);
    let word = |w: &String| READS.contains(&w.as_str()) || BESIDE.contains(&w.as_str()) || number(w);
    text.chars().all(plain) && words(text).iter().all(word)
}

/// `reads(e)`: whether `e` says, in words known to the study, that it shows more of the course, and is called nothing else beside
/// them.
fn reads(e: &PageElement) -> bool {
    if !known(&e.text) || !known(&e.label) {
        return false;
    }
    let of = |list: &[&str], w: &String| list.contains(&w.as_str());
    let text = words(&e.text);
    let said = if text.is_empty() { words(&e.label) } else { text };
    let named = words(&e.hints);
    if said.is_empty() {
        return named.iter().any(|w| of(&SIGNS, w));
    }
    said.iter().any(|w| of(&READS, w))
        || (said.iter().any(|w| w == "pause" || w == "resume") && named.iter().any(|w| of(&PLAYER, w)))
}

/// `BrowseGuard.isLink(e)`: whether `e` is a link to another page, which the study opens by its address and never presses.
#[must_use]
pub fn is_link(e: &PageElement) -> bool {
    kotlin::equals_ignore_case(&e.tag, "a")
        && !e.acts
        && (starts_ignoring_case(&e.href, "https://") || e.href.starts_with('/'))
}

const PRESSED_TAGS: [&str; 4] = ["a", "button", "summary", "input"];
const PRESSED_ROLES: [&str; 3] = ["button", "link", "tab"];

/// `BrowseGuard.clickRefusal(e, course, heard)`: why `e` may not be pressed, or none when it may. `heard`: it is not what is
/// pressed but what that stands in, and hears the press too; a plain box that says nothing of itself is then judged by its
/// names alone.
#[must_use]
pub fn click_refusal(e: &PageElement, course: &Course, heard: bool) -> Option<String> {
    let leads = !kotlin::is_blank(&e.href) && !e.href.starts_with('#') && !starts_ignoring_case(&e.href, "javascript:");
    let link = !heard && is_link(e);
    let role = kotlin::lowercase(&e.role);
    let joined = format!("{} {}", e.text, e.hints);
    let words = kotlin::trim(&joined);
    let tag = kotlin::lowercase(&e.tag);
    let kind = kotlin::lowercase(&e.kind);
    let to = || chapters::absolute(&e.href, &course.start).unwrap_or_else(|| e.href.clone());
    if tag == "input" && kind != "button" {
        Some("Fields are never typed in or pressed: the study only reads and follows links.".to_string())
    } else if tag == "textarea" || tag == "select" {
        Some("Fields are never typed in or pressed.".to_string())
    } else if tag != "a" && SECRET_FIELD.contains_match_in(&e.hints) {
        Some("That is a login or payment field: never touched.".to_string())
    } else if e.download {
        Some("Downloads are never started.".to_string())
    } else if kind == "submit" || (e.in_form && tag != "a") {
        Some("Forms are never sent.".to_string())
    } else if FORBIDDEN.contains_match_in(words) {
        // That its address may be opened is said, since "Review" names a chapter too.
        let opened = link && in_guide(&e.href, course) && open_refusal(&to(), course).is_none();
        let address = if opened { " Its address may be opened with browser_open." } else { "" };
        let said = take(words, 60);
        Some(format!(
            "\u{201c}{said}\u{201d} could buy, post, change or end something: the study never presses it.{address}"
        ))
    } else if let Some(why) = leads.then(|| open_refusal(&to(), course)).flatten() {
        Some(why)
    } else {
        // Reading, whatever its title says, since it is opened and not pressed.
        let reading = link && (db_replay::is_replay(&e.href) || in_guide(&e.href, course));
        let opens = role == "tab" || e.opens;
        let button = tag != "a" || (!link && !heard);
        let plain = !PRESSED_TAGS.contains(&tag.as_str()) && !PRESSED_ROLES.contains(&role.as_str());
        let shows = reading
            || tag == "summary"
            || (tag != "input" && button && opens)
            || (heard && plain && kotlin::is_blank(&e.text) && known(&e.label))
            || reads(e);
        (!shows).then(|| {
            let said = take(words, 60);
            format!("\u{201c}{said}\u{201d} is not known to only show more of the course: the study leaves it alone.")
        })
    }
}
