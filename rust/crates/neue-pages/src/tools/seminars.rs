//! The seminars kept, searched and read (`AiSeminarTools`): what the person said and did while they taught a deck.

use neue_core::ai::seminar::seminar::{self, Seminar};
use neue_core::ai::seminar::seminar_timeline::{self, CHUNK, moment};
use neue_core::ai::seminar::{seminar_codec, seminar_recovery, seminar_search};
use neue_core::ai::{seminar_tools, tool_spec};
use neue_core::json::Object;
use neue_core::kotlin;

use super::{Answer, Desk, Group, Reply, files, learn, units};
use crate::library::day;
use crate::shell::App;

/// The seminars' two tools.
pub(super) struct Seminars;

impl Group for Seminars {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !seminar_tools::names().iter().any(|tool| tool == name) {
            return None;
        }
        if name == "seminar_read" {
            return Some(read(&kept(desk.app), i).into());
        }
        let study = desk.caller.study.as_ref().map(|s| s.deck.clone());
        let of = study.or_else(|| learn::in_view(desk));
        Some(search(desk.app, &kept(desk.app), i, of.as_deref()).into())
    }
}

/// `Seminars.readAll()`, without their sound: the newest first.
fn kept(app: &App) -> Vec<Seminar> {
    let Some(root) = &app.folder else { return Vec::new() };
    let folder = format!("ai/{}", seminar::FOLDER);
    let listed = |dir: &str| {
        let mut names = root.list(dir).unwrap_or_default();
        names.sort();
        names
    };
    let mut all: Vec<Seminar> = Vec::new();
    for deck in listed(&folder) {
        for name in listed(&format!("{folder}/{deck}"))
            .iter()
            .filter(|n| n.strip_suffix(".json").is_some() && !n.starts_with('.'))
        {
            let text = files::read(app, &format!("{}/{deck}/{name}", seminar::FOLDER));
            all.extend(seminar_codec::read(text.as_deref()));
        }
    }
    all.sort_by_key(|s| std::cmp::Reverse(s.started_at));
    all
}

/// `Seminars.clock(ms)`.
fn clock(ms: i64) -> String {
    let s = ms / 1000;
    let (minutes, seconds) = (s / 60, s % 60);
    if s >= 3600 { format!("{}:{:02}:{seconds:02}", s / 3600, minutes % 60) } else { format!("{minutes}:{seconds:02}") }
}

/// `Seminars.state(s, sound = false)`.
fn state(s: &Seminar) -> String {
    let written = match s.transcription.state.as_str() {
        seminar::DONE => format!("written out, {} lines", s.speech.len()),
        seminar::PARTIAL => format!("written out to {}", clock(s.transcription.up_to_ms)),
        _ => "not written out".to_string(),
    };
    let cut = if seminar_recovery::interrupted(s) { " \u{b7} the app closed during it" } else { "" };
    format!("{} things done \u{b7} {written} \u{b7} no sound here{cut}", s.events.len())
}

fn deck_of(s: &Seminar) -> &str {
    if kotlin::is_blank(&s.deck_name) { &s.deck } else { &s.deck_name }
}

fn search(app: &App, all: &[Seminar], i: &Object, in_view: Option<&str>) -> Answer {
    let asked = tool_spec::string(i, "deck_id").filter(|id| !kotlin::is_blank(id));
    let of = if asked == Some("all") { None } else { asked.or(in_view) };
    let mine: Vec<Seminar> = all.iter().filter(|s| of.is_none_or(|deck| s.deck == deck)).cloned().collect();
    let query = tool_spec::string(i, "query").unwrap_or_default();
    if kotlin::is_blank(query) {
        if mine.is_empty() {
            return Answer::ok("No seminars are kept for this deck.", "No seminars");
        }
        let one = |s: &Seminar| {
            let on = if s.started_at <= 0 { String::new() } else { day(s.started_at + (app.zone)(s.started_at)) };
            format!("- {} \u{b7} {} \u{b7} {on} \u{b7} {} \u{b7} {}", s.id, deck_of(s), clock(s.duration_ms), state(s))
        };
        let list = mine.iter().map(one).collect::<Vec<_>>().join("\n");
        return Answer::ok(format!("Seminars kept (newest first):\n{list}"), format!("{} seminars", mine.len()));
    }
    let most = i32::try_from(seminar_search::MOST).unwrap_or(i32::MAX);
    let limit = tool_spec::int(i, "limit").unwrap_or(20).clamp(1, most);
    let hits = seminar_search::search(&mine, query, usize::try_from(limit).unwrap_or(1));
    if hits.is_empty() {
        return Answer::ok(format!("Nothing in the seminars matches \u{201c}{query}\u{201d}."), "No hits");
    }
    let lines: Vec<String> = hits.iter().map(|hit| format!("{} \u{2014} {}", hit.source(), hit.text)).collect();
    Answer::ok(lines.join("\n"), format!("{} hits", hits.len()))
}

fn read(all: &[Seminar], i: &Object) -> Answer {
    let id = tool_spec::string(i, "id").unwrap_or_default();
    let Some(s) = all.iter().find(|s| s.id == id) else {
        return Answer::fail(format!("No seminar {id} is kept here; seminar_search lists them."));
    };
    // "mm:ss" or "h:mm:ss", as ms.
    let at = |key: &str| {
        let Some(said) = tool_spec::string(i, key) else { return Ok(None) };
        let source = format!("{}x@{}", seminar_search::PREFIX, kotlin::trim(said));
        seminar_search::parse(&source).map(|(_, ms)| Some(ms)).ok_or(format!("{key} is mm:ss or h:mm:ss"))
    };
    let (from, to) = match (at("from"), at("to")) {
        (Ok(from), Ok(to)) => (from, to),
        (Err(why), _) | (_, Err(why)) => return Answer::fail(why),
    };
    let head = format!("Seminar {} \u{b7} {} \u{b7} {} \u{b7} {}", s.id, deck_of(s), clock(s.duration_ms), state(s));
    if from.is_some() || to.is_some() {
        let from = from.unwrap_or(0);
        let mut text = seminar_timeline::render(s, from, to.unwrap_or(i64::MAX));
        if text.encode_utf16().count() > CHUNK {
            text = units(&text, CHUNK) + "\n\u{2026} (cut: read on from a later moment)";
        }
        let said = if kotlin::is_blank(&text) { "(nothing in that stretch)" } else { &text };
        return Answer::ok(format!("{head}\n\n{said}"), format!("Read {} from {}", s.id, moment(from)));
    }
    let parts = seminar_timeline::chunks(s, CHUNK);
    let of = parts.len();
    if parts.is_empty() {
        return Answer::ok(format!("{head}\n\n(nothing was said or done in it)"), "Empty");
    }
    let n = usize::try_from(tool_spec::int(i, "part").unwrap_or(1)).unwrap_or(1).clamp(1, of);
    let p = &parts[n - 1];
    let more =
        if n < of { format!("write what this part taught, then read part {}", n + 1) } else { "the end".to_string() };
    let cite = seminar_search::source(&s.id, p.from);
    let said = format!(
        "{head}\nPart {n} of {of}, {}\u{2013}{}; cite as {cite} and so on.\n\n{}\n\n(part {n} of {of}: {more})",
        moment(p.from),
        moment(p.to),
        p.text
    );
    Answer::ok(said, format!("Part {n} of {of}"))
}
