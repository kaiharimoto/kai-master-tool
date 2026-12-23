//! Seminars read by Ai (`ai/AiSeminarTools.kt`): `seminar_search` over every line of the seminars kept, `seminar_read` one a
//! part at a time or a stretch of it by its moments. Both only read, and read the files away from the window.

use std::task::Poll;

use neue_core::ai::seminar::seminar::{self, DONE, PARTIAL, Seminar};
use neue_core::ai::seminar::{seminar_codec, seminar_recovery, seminar_search, seminar_timeline};
use neue_core::ai::{seminar_tools, tool_spec};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::{Answer, Desk, Group, Reply, learning_deck, units};
use crate::library;
use crate::work::{Came, Work};

/// The tools for seminars.
pub(super) struct Seminars;

impl Group for Seminars {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !seminar_tools::names().iter().any(|n| n == name) {
            return None;
        }
        let own = learning_deck(desk);
        let (root, zone, i) = (desk.app.folder.clone(), desk.app.zone, i.clone());
        let looks = name == "seminar_search";
        let begun = Work::begin("seminars", desk.app.waker.clone(), move |_, tell| {
            let all = root.as_ref().map(all).unwrap_or_default();
            tell.say(if looks { search(&all, &i, own.as_deref(), zone) } else { read(&all, &i) });
        });
        let work = match begun {
            Ok(work) => work,
            Err(why) => return Some(Reply::Threw(why)),
        };
        Some(Reply::Waits(Box::new(move |_| match work.next() {
            None => Poll::Pending,
            Some(Came::Found(answer)) => Poll::Ready(answer.into()),
            Some(Came::Died(why)) => Poll::Ready(Reply::Threw(why)),
            Some(Came::Over) => Poll::Ready(Reply::Threw("it ended without a word".into())),
        })))
    }
}

/// `Seminars.readAll()`: every seminar kept here, the newest first. A file that does not read is passed by, and so is a
/// working copy.
fn all(root: &DataRoot) -> Vec<Seminar> {
    let folder = format!("ai/{}", seminar::FOLDER);
    // Each stands in its deck's folder, and nothing deeper is one.
    let own = |path: &&String| {
        let inside = path.strip_prefix(&folder).unwrap_or_default();
        inside.matches('/').count() == 2 && inside.strip_suffix(".json").is_some()
    };
    let text = |path: &String| root.read(path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    let files = root.files(&folder).unwrap_or_default();
    let mut out: Vec<Seminar> =
        files.iter().filter(own).filter_map(|path| seminar_codec::read(text(path).as_deref())).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.started_at));
    out
}

/// `Seminars.clock(ms)`.
fn clock(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// `Seminars.day(at)`: the day it began, where the device is.
fn day(at: i64, zone: fn(i64) -> i64) -> String {
    if at <= 0 { String::new() } else { library::day(at + zone(at)) }
}

/// `Seminars.state(s, sound = false)`: where a seminar stands, in words.
fn state(s: &Seminar) -> String {
    let written = match s.transcription.state.as_str() {
        DONE => format!("written out, {} lines", s.speech.len()),
        PARTIAL => format!("written out to {}", clock(s.transcription.up_to_ms)),
        _ => "not written out".into(),
    };
    let cut = if seminar_recovery::interrupted(s) { " \u{b7} the app closed during it" } else { "" };
    format!("{} things done \u{b7} {written} \u{b7} no sound here{cut}", s.events.len())
}

/// What its deck is called.
fn deck_of(s: &Seminar) -> &str {
    if kotlin::is_blank(&s.deck_name) { &s.deck } else { &s.deck_name }
}

fn search(all: &[Seminar], i: &Object, deck: Option<&str>, zone: fn(i64) -> i64) -> Answer {
    let of = |deck: &str| all.iter().filter(|s| s.deck == deck).cloned().collect::<Vec<_>>();
    let mine = match tool_spec::string(i, "deck_id").filter(|d| !kotlin::is_blank(d)) {
        Some("all") => all.to_vec(),
        Some(asked) => of(asked),
        None => deck.map_or_else(|| all.to_vec(), of),
    };
    let query = tool_spec::string(i, "query").unwrap_or_default();
    if kotlin::is_blank(query) {
        if mine.is_empty() {
            return Answer::ok("No seminars are kept for this deck.", "No seminars");
        }
        let line = |s: &Seminar| {
            let (began, ran) = (day(s.started_at, zone), clock(s.duration_ms));
            format!("- {} \u{b7} {} \u{b7} {began} \u{b7} {ran} \u{b7} {}", s.id, deck_of(s), state(s))
        };
        let list = mine.iter().map(line).collect::<Vec<_>>().join("\n");
        return Answer::ok(format!("Seminars kept (newest first):\n{list}"), format!("{} seminars", mine.len()));
    }
    let most = usize::try_from(tool_spec::int(i, "limit").unwrap_or(20)).unwrap_or(1).clamp(1, seminar_search::MOST);
    let hits = seminar_search::search(&mine, query, most);
    if hits.is_empty() {
        return Answer::ok(format!("Nothing in the seminars matches \u{201c}{query}\u{201d}."), "No hits");
    }
    let lines: Vec<String> = hits.iter().map(|h| format!("{} \u{2014} {}", h.source(), h.text)).collect();
    Answer::ok(lines.join("\n"), format!("{} hits", hits.len()))
}

fn read(all: &[Seminar], i: &Object) -> Answer {
    let id = tool_spec::string(i, "id").unwrap_or_default();
    let Some(s) = all.iter().find(|s| s.id == id) else {
        return Answer::fail(format!("No seminar {id} is kept here; seminar_search lists them."));
    };
    let (mut from, mut to) = (None, None);
    for (key, at) in [("from", &mut from), ("to", &mut to)] {
        let Some(said) = tool_spec::string(i, key) else { continue };
        *at = moment(said);
        if at.is_none() {
            return Answer::fail(format!("{key} is mm:ss or h:mm:ss"));
        }
    }
    let head = format!("Seminar {} \u{b7} {} \u{b7} {} \u{b7} {}", s.id, deck_of(s), clock(s.duration_ms), state(s));
    if from.is_some() || to.is_some() {
        let whole = seminar_timeline::render(s, from.unwrap_or(0), to.unwrap_or(i64::MAX));
        let text = if kotlin::length(&whole) > seminar_timeline::CHUNK {
            format!("{}\n\u{2026} (cut: read on from a later moment)", units(&whole, seminar_timeline::CHUNK))
        } else {
            whole
        };
        let text = if kotlin::is_blank(&text) { "(nothing in that stretch)" } else { &text };
        let began = seminar_timeline::moment(from.unwrap_or(0));
        return Answer::ok(format!("{head}\n\n{text}"), format!("Read {} from {began}", s.id));
    }
    let parts = seminar_timeline::chunks(s, seminar_timeline::CHUNK);
    if parts.is_empty() {
        return Answer::ok(format!("{head}\n\n(nothing was said or done in it)"), "Empty");
    }
    let (n, of) =
        (usize::try_from(tool_spec::int(i, "part").unwrap_or(1)).unwrap_or(1).clamp(1, parts.len()), parts.len());
    let part = &parts[n - 1];
    let more = if n < of {
        format!("(part {n} of {of}: write what this part taught, then read part {})", n + 1)
    } else {
        format!("(part {n} of {of}: the end)")
    };
    let (began, ended) = (seminar_timeline::moment(part.from), seminar_timeline::moment(part.to));
    let cite = seminar_search::source(&s.id, part.from);
    Answer::ok(
        format!(
            "{head}\nPart {n} of {of}, {began}\u{2013}{ended}; cite as {cite} and so on.\n\n{}\n\n{more}",
            part.text
        ),
        format!("Part {n} of {of}"),
    )
}

/// `mm:ss` or `h:mm:ss` in milliseconds.
fn moment(text: &str) -> Option<i64> {
    let source = format!("{}x@{}", seminar_search::PREFIX, kotlin::trim(text));
    seminar_search::parse(&source).map(|(_, at)| at)
}
