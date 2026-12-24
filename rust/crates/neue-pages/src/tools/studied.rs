//! A course study's own tools that work from what is kept (`CourseStudies.tool`): the contents recorded and said, a chapter
//! or a replay read, its notes taken and held to its sections, the cards it names, and the replays counted. They answer a
//! step of a study alone, of its own course. What opens a page, its pictures and its video comes with the study's browser.

use neue_core::ai::course::chapters::{self, part};
use neue_core::ai::course::course::{self as courses, Chapter, ChapterKind, ChapterState, Course};
use neue_core::ai::course::course_reading as reading;
use neue_core::ai::course::replay_stats::{self, Entry};
use neue_core::ai::course::{browse_guard, db_replay, study_queue};
use neue_core::ai::tool_spec::{bool, int, objects, string};
use neue_core::ai::web::untrusted;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::{Answer, Desk, Group, Reply, Study, away, files, units};
use crate::library::now;
use crate::shell::App;

/// The study's tools.
pub(super) struct Studied;

const TOOLS: [&str; 9] = [
    "course_state",
    "course_chapters",
    "course_read",
    "course_notes",
    "course_replays",
    "course_cards",
    "notes_coverage",
    "replay_read",
    "replay_notes",
];

/// `NOTES_CAP`: how long the notes on one chapter or replay may be, in UTF-16 units.
const NOTES_CAP: usize = 300_000;
const NOTES_FULL: &str =
    "The notes have reached their limit for this part: write what is left into the playbook instead.";

/// `CARDS_AT_ONCE`.
const CARDS_AT_ONCE: usize = 40;

/// How many names a count of replays lists.
const COUNTED: usize = 25;

/// A chapter or a replay of the course.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Chapter(i32),
    Replay(i32),
}

/// The sections a read is limited to, when it is.
type Only = Option<(i32, i32)>;

impl Group for Studied {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !TOOLS.contains(&name) {
            return None;
        }
        let Some(study) = &desk.caller.study else {
            return Some(Answer::fail(format!("{name} answers only while a course is studied.")).into());
        };
        let app = &*desk.app;
        let Some(course) = courses::read(files::read(app, &courses::course_path(&study.course)).as_deref()) else {
            return Some(Answer::fail("The course is gone.").into());
        };
        let chapter = Unit::Chapter(int(i, "chapter").unwrap_or(0));
        let replay = Unit::Replay(int(i, "replay").unwrap_or(0));
        let named = int(i, "chapter").map(Unit::Chapter).or_else(|| int(i, "replay").map(Unit::Replay));
        Some(match name {
            "course_state" => {
                Answer::ok(untrusted::wrap(course.label(), &state(&course)), "Read the course's contents").into()
            }
            "course_chapters" => record(app, &course, i).into(),
            "course_read" => read(app, &course, chapter, i).into(),
            "replay_read" => read(app, &course, replay, i).into(),
            "course_notes" => note(app, &course, study, chapter, i).into(),
            "replay_notes" => note(app, &course, study, replay, i).into(),
            "course_cards" => cards(app, &course, named, only(i)).into(),
            "notes_coverage" => coverage(app, &course, named, only(i)).into(),
            _ => {
                let (root, player) = (app.folder.clone(), string(i, "player").map(String::from));
                away(app, "replays", move || counted(root.as_ref(), &course, player.as_deref()))
            }
        })
    }
}

/// `sections(i)`: `section` to `through`.
fn only(i: &Object) -> Only {
    let first = int(i, "section")?;
    Some((first, int(i, "through").unwrap_or(first).max(first)))
}

/// ` §3–§5`, or nothing for the whole.
fn span(only: Only) -> String {
    only.map(|(first, last)| format!(" \u{a7}{first}\u{2013}\u{a7}{last}")).unwrap_or_default()
}

/// A text with its sections numbered, or only some of them.
fn shown(text: &str, only: Only) -> String {
    let Some((first, last)) = only else { return reading::numbered(text) };
    let some = reading::only(text, first, last);
    if kotlin::is_blank(&some) {
        let has = reading::sections(text).len();
        return format!("(No sections {first}\u{2013}{last}: the text has {has}.)");
    }
    some
}

fn state(c: &Course) -> String {
    let by = if kotlin::is_blank(&c.author) { String::new() } else { format!(" by {}", c.author) };
    let mut out = vec![
        format!("Course: {}{by}", c.label()),
        format!("For the deck: {}", c.deck_name),
        format!("Now: {}", study_queue::line(c, &study_queue::next(c, false))),
    ];
    let of = |state: ChapterState| kotlin::lowercase(state.serial_name());
    for ch in &c.chapters {
        let kind = match ch.kind {
            ChapterKind::Unknown => String::new(),
            kind => format!(", {}", kotlin::lowercase(kind.serial_name())),
        };
        let words = if ch.words > 0 { format!(", {} words", ch.words) } else { String::new() };
        out.push(format!("{}. {} \u{2014} {}{kind}{words}", ch.n, ch.title, of(ch.state)));
    }
    if !c.listed {
        out.push("(The contents are not read yet.)".into());
    }
    if !c.replays.is_empty() {
        out.extend([String::new(), "DuelingBook replays the chapters link to:".into()]);
    }
    for r in &c.replays {
        let head = format!("Replay {} (ch. {})", r.n, r.chapter);
        if r.exam {
            out.push(format!("{head} \u{2014} held out for the exam: never read in the study"));
            continue;
        }
        let players = if kotlin::is_blank(&r.players) { String::new() } else { format!(", {}", r.players) };
        let games = match r.games {
            n if n <= 0 => String::new(),
            1 => ", 1 game".into(),
            n => format!(", {n} games"),
        };
        out.push(format!("{head} \u{2014} {}{players}{games}", of(r.state)));
    }
    kotlin::trim(&out.join("\n")).to_string()
}

/// `chapters(course, i)`: the contents recorded, once: what has a title and an address on the course's own site.
fn record(app: &App, c: &Course, i: &Object) -> Result<Answer, String> {
    if c.listed {
        return Ok(Answer::fail("The contents are recorded already."));
    }
    let mut list: Vec<Chapter> = Vec::new();
    for o in objects(i, "chapters") {
        let [title, url] = ["title", "url"].map(|key| kotlin::trim(string(o, key).unwrap_or_default()));
        let refused = browse_guard::open_refusal(url, c).is_some() || db_replay::is_replay(url);
        if title.is_empty() || refused || list.iter().any(|known| known.url == url) {
            continue;
        }
        let n = i32::try_from(list.len()).unwrap_or(i32::MAX).saturating_add(1);
        list.push(Chapter::new(n, &units(title, chapters::TITLE), url));
    }
    if list.is_empty() {
        return Ok(Answer::fail("No chapter had a title and an address on the course's site."));
    }
    let many = list.len();
    let or = |key: &str, most: usize, was: &str| string(i, key).map_or_else(|| was.to_string(), |s| units(s, most));
    let kept = Course {
        chapters: list,
        listed: true,
        title: or("title", chapters::TITLE, &c.title),
        author: or("author", 80, &c.author),
        updated_at: now(),
        ..c.clone()
    };
    files::write(app, &courses::course_path(&c.id), &courses::write(&kept).map_err(|why| why.what)?)?;
    Ok(Answer::ok(format!("Recorded {many} chapters."), format!("Read the course's contents: {many} chapters")))
}

fn text_path(c: &Course, unit: Unit) -> String {
    match unit {
        Unit::Chapter(n) => courses::page_path(&c.id, n),
        Unit::Replay(n) => courses::replay_text_path(&c.id, n),
    }
}

fn notes_path(c: &Course, unit: Unit) -> String {
    match unit {
        Unit::Chapter(n) => courses::notes_path(&c.id, n),
        Unit::Replay(n) => courses::replay_notes_path(&c.id, n),
    }
}

/// `courseRead` and `replayRead`.
fn read(app: &App, c: &Course, unit: Unit, i: &Object) -> Answer {
    let notes = string(i, "what") == Some("notes");
    let (called, label, title, unread) = match unit {
        Unit::Chapter(n) => {
            let Some(ch) = c.chapter(n) else {
                return Answer::fail(format!("No chapter {n}: course_state lists them."));
            };
            let label = format!("ch. {n} \u{201c}{}\u{201d}", ch.title);
            (format!("chapter {n}"), label, ch.title.clone(), format!("Chapter {n}'s text is not kept yet."))
        }
        Unit::Replay(n) => {
            let Some(r) = c.replay(n) else {
                return Answer::fail(format!("No replay {n}: course_state lists them."));
            };
            if r.exam {
                return Answer::fail(format!("Replay {n} is held out: it is the exam, never read in the study."));
            }
            let players = if kotlin::is_blank(&r.players) { "a duel".to_string() } else { r.players.clone() };
            let label = format!("replay {n} ({})", r.url);
            (format!("replay {n}"), label, players, format!("Replay {n} is not read yet."))
        }
    };
    let path = if notes { notes_path(c, unit) } else { text_path(c, unit) };
    let Some(text) = files::read(app, &path) else {
        return Answer::fail(if notes { format!("No notes on {called} yet.") } else { unread });
    };
    let only = only(i);
    let from = format!("{}, {label}{}", c.label(), if notes { " (notes)" } else { "" });
    let text = if notes { text } else { shown(&text, only) };
    let text = part(&text, int(i, "from").unwrap_or(0), chapters::PART);
    let summary =
        if notes { format!("Read the notes on {called}") } else { format!("Read {called}: {title}{}", span(only)) };
    Answer::ok(untrusted::wrap(&from, &text), summary)
}

/// `courseNotes` and `replayNotesWrite`. A step that notes one unit writes that one's alone, and a part's notes add to those
/// of the parts before it, whatever it asks.
fn note(app: &App, c: &Course, study: &Study, unit: Unit, i: &Object) -> Result<Answer, String> {
    let (unit_is, called) = match unit {
        Unit::Chapter(n) => (format!("ch. {n}"), format!("chapter {n}")),
        Unit::Replay(n) => (format!("replay {n}"), format!("replay {n}")),
    };
    if let Some(own) = study.unit.as_ref().filter(|own| **own != unit_is) {
        return Ok(Answer::fail(format!(
            "This step takes notes on {own} alone; {unit_is}'s notes are not this step's to write."
        )));
    }
    let mark = match unit {
        Unit::Chapter(n) => c.chapter(n).map(|ch| ch.notes_mark),
        Unit::Replay(n) => match c.replay(n) {
            Some(r) if r.exam => return Ok(Answer::fail(format!("Replay {n} is held out: it is the exam."))),
            r => r.map(|r| r.notes_mark),
        },
    };
    let Some(mark) = mark else { return Ok(Answer::fail(format!("No {called}."))) };
    let notes = string(i, "notes").unwrap_or_default();
    if kotlin::is_blank(notes) {
        return Ok(Answer::fail("The notes are empty."));
    }
    let path = notes_path(c, unit);
    let before = if bool(i, "append") == Some(true) || mark >= 0 {
        format!("{}\n\n", kotlin::trim_end(&files::read(app, &path).unwrap_or_default()))
    } else {
        String::new()
    };
    let all = format!("{before}{}", kotlin::trim(notes));
    if kotlin::length(&all) > NOTES_CAP {
        return Ok(Answer::fail(NOTES_FULL));
    }
    files::write(app, &path, &format!("{}\n", kotlin::trim(&all)))?;
    let text = files::read(app, &text_path(c, unit)).unwrap_or_default();
    let (cited, of) = reading::coverage(&text, &all, Some(&unit_is));
    let rest = if matches!(unit, Unit::Chapter(_)) { " notes_coverage lists the rest." } else { "" };
    let words = chapters::words(&all);
    Ok(Answer::ok(
        format!("Notes on {called} kept ({words} words); they cite {cited} of its {of} sections.{rest}"),
        format!("Took notes on {called}"),
    ))
}

/// `unit(course, chapter, replay)`: its kept text and what it is called; a replay of the exam is never shown.
fn kept(app: &App, c: &Course, unit: Unit) -> (String, String) {
    let text = || files::read(app, &text_path(c, unit)).unwrap_or_default();
    match unit {
        Unit::Chapter(n) => (text(), format!("chapter {n}")),
        Unit::Replay(n) if c.replay(n).is_some_and(|r| r.exam) => (String::new(), format!("replay {n} (held out)")),
        Unit::Replay(n) => (text(), format!("replay {n}")),
    }
}

fn cards(app: &App, c: &Course, unit: Option<Unit>, only: Only) -> Answer {
    let Some(unit) = unit else { return Answer::fail("Name a chapter or a replay.") };
    let (whole, called) = kept(app, c, unit);
    let text = only.map_or_else(|| whole.clone(), |(first, last)| reading::only(&whole, first, last));
    let label = format!("{called}{}", span(only));
    if kotlin::is_blank(&text) {
        return Answer::fail(format!("Nothing is kept of {label} yet."));
    }
    let pool = &app.builder.cards;
    let every: Vec<String> = pool.cards().iter().map(|card| card.name.clone()).collect();
    let names = reading::mentions(&text, &every);
    if names.is_empty() {
        let none = format!("{label} names no card the pool knows.");
        return Answer::ok(none, format!("Found no cards in {label}"));
    }
    let one = |name: &String| {
        let card = pool.by_name(name);
        card.map_or_else(|| name.clone(), |card| format!("{name} \u{2014} {}\n{}", card.type_name, card.description))
    };
    let body = names.iter().take(CARDS_AT_ONCE).map(one).collect::<Vec<_>>().join("\n\n");
    let rest: Vec<&str> = names.iter().skip(CARDS_AT_ONCE).map(String::as_str).collect();
    let more = if rest.is_empty() {
        String::new()
    } else {
        format!("\n\n({} more: {} \u{2014} card_info reads them.)", rest.len(), rest.join(", "))
    };
    let many = names.len();
    Answer::ok(format!("{label} names {many} cards:\n\n{body}{more}"), format!("Read the {many} cards {label} names"))
}

fn coverage(app: &App, c: &Course, unit: Option<Unit>, only: Only) -> Answer {
    let Some(unit) = unit else { return Answer::fail("Name a chapter or a replay.") };
    let (text, named) = kept(app, c, unit);
    let notes = files::read(app, &notes_path(c, unit)).unwrap_or_default();
    let within = |s: &reading::Section| only.is_none_or(|(first, last)| (first..=last).contains(&s.n));
    let all = reading::sections(&text);
    let of = all.iter().filter(|s| s.words() >= reading::MIN_WORDS && within(s)).count();
    let own = match unit {
        Unit::Chapter(n) => format!("ch. {n}"),
        Unit::Replay(n) => format!("replay {n}"),
    };
    let mut left = reading::uncovered(&text, &notes, Some(&own));
    left.retain(within);
    let cited = of.saturating_sub(left.len());
    let label = format!("{named}{}", span(only));
    let rest = if left.is_empty() {
        " Every section is covered.".to_string()
    } else {
        let lines: Vec<String> =
            left.iter().map(|s| format!("\u{a7}{} {} ({} words)", s.n, s.title, s.words())).collect();
        format!(" Not yet:\n{}", untrusted::wrap(&format!("{label}'s section headings"), &lines.join("\n")))
    };
    Answer::ok(
        format!("{label}: the notes cite {cited} of {of} sections.{rest}"),
        format!("Checked the notes on {label}: {cited} of {of} sections"),
    )
}

/// `courseReplays`: the replays read, counted; the exam's never are, for their openers would teach what it asks.
fn counted(root: Option<&DataRoot>, c: &Course, player: Option<&str>) -> Answer {
    let read = c.replays.iter().filter(|r| !r.exam && matches!(r.state, ChapterState::Read | ChapterState::Noted));
    let entries: Vec<Entry> = read
        .filter_map(|r| {
            let raw = root?.read(&format!("ai/{}", courses::replay_raw_path(&c.id, r.n))).ok()?;
            let replay = db_replay::parse(&String::from_utf8(raw).ok()?)?;
            Some(Entry { n: r.n, chapter: r.chapter, replay })
        })
        .collect();
    if entries.is_empty() {
        return Answer::fail("No replay of this course has been read.");
    }
    let who = player.map(kotlin::trim).filter(|who| !who.is_empty());
    let summary = replay_stats::of(&entries, who, COUNTED);
    let from = format!("{}, its replays counted", c.label());
    let content = untrusted::wrap(&from, &replay_stats::words(&summary, &entries));
    Answer::ok(content, format!("Counted {} replays", entries.len()))
}
