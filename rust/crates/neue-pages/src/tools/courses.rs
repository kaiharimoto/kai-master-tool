//! A course's own record, as the step of its study reads and writes it (`CourseStudies.tool`): its contents, chapters and replays
//! kept as text, and the notes taken on each. What needs the browser it is read in comes with that (R6.7e).

use neue_core::ai::course::chapters;
use neue_core::ai::course::course::{self, Chapter, ChapterKind, ChapterState, Course};
use neue_core::ai::course::course_reading::{self, Section};
use neue_core::ai::course::replay_stats::{self, Entry};
use neue_core::ai::course::{browse_guard, db_replay, study_queue};
use neue_core::ai::tool_spec;
use neue_core::ai::web::untrusted;
use neue_core::json::Object;
use neue_core::kotlin;

use super::{Answer, Desk, Group, Reply, Study, files, units};
use crate::library::now;
use crate::shell::App;

/// The course's tools that read no page.
pub(super) struct Courses;

type Said = Result<Answer, String>;

/// `CourseStudies.NOTES_CAP`, in UTF-16 units.
const NOTES_CAP: usize = 300_000;
const NOTES_FULL: &str =
    "The notes have reached their limit for this part: write what is left into the playbook instead.";
/// `CourseStudies.CARDS_AT_ONCE`.
const CARDS_AT_ONCE: usize = 40;
/// `ReplayStats.of`'s own `top`.
const TOP: usize = 25;

const MINE: [&str; 9] = [
    "course_state",
    "course_chapters",
    "course_read",
    "course_notes",
    "replay_read",
    "replay_notes",
    "course_cards",
    "notes_coverage",
    "course_replays",
];

impl Group for Courses {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !MINE.contains(&name) {
            return None;
        }
        let Some(run) = desk.caller.study.clone() else {
            return Some(Answer::fail(format!("{name} answers only while a course is studied.")).into());
        };
        let app = &*desk.app;
        let Some(c) = course::read(files::read(app, &course::course_path(&run.course)).as_deref()) else {
            return Some(Answer::fail("The course is gone.").into());
        };
        let n = |key: &str| tool_spec::int(i, key).unwrap_or(0);
        let notes = tool_spec::string(i, "notes").unwrap_or_default();
        let append = tool_spec::bool(i, "append") == Some(true);
        let on = Unit::of(i);
        Some(match name {
            "course_state" => {
                let said = untrusted::wrap(c.label(), kotlin::trim(&state(&c)));
                Answer::ok(said, "Read the course's contents").into()
            }
            "course_chapters" => contents(app, &c, i).into(),
            "course_read" => read(app, &c, Unit::Chapter(n("chapter")), i).into(),
            "replay_read" => read(app, &c, Unit::Replay(n("replay")), i).into(),
            "course_notes" => write(app, &c, &run, Unit::Chapter(n("chapter")), notes, append).into(),
            "replay_notes" => write(app, &c, &run, Unit::Replay(n("replay")), notes, append).into(),
            "course_cards" => cards(app, &c, on, i).into(),
            "notes_coverage" => coverage(app, &c, on, i).into(),
            _ => replays(app, &c, tool_spec::string(i, "player")).into(),
        })
    }
}

/// A chapter or a replay of the course, by its number.
#[derive(Clone, Copy)]
enum Unit {
    Chapter(i32),
    Replay(i32),
}

impl Unit {
    /// The one a call names: a chapter before a replay.
    fn of(i: &Object) -> Option<Self> {
        let chapter = tool_spec::int(i, "chapter").map(Self::Chapter);
        chapter.or_else(|| tool_spec::int(i, "replay").map(Self::Replay))
    }

    /// As its notes cite it, and as a step is given it.
    fn cited(self) -> String {
        match self {
            Self::Chapter(n) => format!("ch. {n}"),
            Self::Replay(n) => format!("replay {n}"),
        }
    }

    fn name(self) -> String {
        match self {
            Self::Chapter(n) => format!("chapter {n}"),
            Self::Replay(n) => format!("replay {n}"),
        }
    }

    fn text(self, id: &str) -> String {
        match self {
            Self::Chapter(n) => course::page_path(id, n),
            Self::Replay(n) => course::replay_text_path(id, n),
        }
    }

    fn notes(self, id: &str) -> String {
        match self {
            Self::Chapter(n) => course::notes_path(id, n),
            Self::Replay(n) => course::replay_notes_path(id, n),
        }
    }

    /// Whether it is held out for the exam, and never shown.
    fn held(self, c: &Course) -> bool {
        matches!(self, Self::Replay(n) if c.replay(n).is_some_and(|r| r.exam))
    }
}

/// The sections a read is limited to (`section`, `through`); none for the whole.
fn sections(i: &Object) -> Option<(i32, i32)> {
    let first = tool_spec::int(i, "section")?;
    Some((first, tool_spec::int(i, "through").map_or(first, |last| last.max(first))))
}

fn within(only: Option<(i32, i32)>) -> String {
    only.map(|(first, last)| format!(" \u{a7}{first}\u{2013}\u{a7}{last}")).unwrap_or_default()
}

fn state(c: &Course) -> String {
    let some = |said: bool, words: String| if said { words } else { String::new() };
    let by = some(!kotlin::is_blank(&c.author), format!(" by {}", c.author));
    let step = study_queue::next(c, false);
    let mut out =
        format!("Course: {}{by}\nFor the deck: {}\nNow: {}\n", c.label(), c.deck_name, study_queue::line(c, &step));
    for ch in &c.chapters {
        let kind = some(ch.kind != ChapterKind::Unknown, format!(", {}", kotlin::lowercase(ch.kind.serial_name())));
        let words = some(ch.words > 0, format!(", {} words", ch.words));
        let state = kotlin::lowercase(ch.state.serial_name());
        out += &format!("{}. {} \u{2014} {state}{kind}{words}\n", ch.n, ch.title);
    }
    if !c.listed {
        out += "(The contents are not read yet.)\n";
    }
    if !c.replays.is_empty() {
        out += "\nDuelingBook replays the chapters link to:\n";
    }
    for r in &c.replays {
        out += &format!("Replay {} (ch. {}) \u{2014} ", r.n, r.chapter);
        if r.exam {
            out += "held out for the exam: never read in the study\n";
            continue;
        }
        let players = some(!kotlin::is_blank(&r.players), format!(", {}", r.players));
        let s = if r.games == 1 { "" } else { "s" };
        let games = some(r.games > 0, format!(", {} game{s}", r.games));
        out += &format!("{}{players}{games}\n", kotlin::lowercase(r.state.serial_name()));
    }
    out
}

/// `chapters(course, i)`: the guide's whole list, recorded once.
fn contents(app: &App, c: &Course, i: &Object) -> Said {
    if c.listed {
        return Ok(Answer::fail("The contents are recorded already."));
    }
    let word = |o: &Object, key: &str| kotlin::trim(tool_spec::string(o, key).unwrap_or_default()).to_string();
    let mut list: Vec<Chapter> = Vec::new();
    for o in tool_spec::objects(i, "chapters") {
        let (title, url) = (word(o, "title"), word(o, "url"));
        let on_the_course = browse_guard::open_refusal(&url, c).is_none() && !db_replay::is_replay(&url);
        if !title.is_empty() && on_the_course && list.iter().all(|had| had.url != url) {
            let n = i32::try_from(list.len() + 1).unwrap_or(i32::MAX);
            list.push(Chapter::new(n, &units(&title, 160), &url));
        }
    }
    if list.is_empty() {
        return Ok(Answer::fail("No chapter had a title and an address on the course's site."));
    }
    let of = list.len();
    let said = |key: &str, most: usize, had: &str| {
        tool_spec::string(i, key).map_or_else(|| had.to_string(), |words| units(words, most))
    };
    let next = Course {
        chapters: list,
        listed: true,
        title: said("title", 160, &c.title),
        author: said("author", 80, &c.author),
        updated_at: now(),
        ..c.clone()
    };
    files::write(app, &course::course_path(&c.id), &course::write(&next).map_err(|why| why.what)?)?;
    Ok(Answer::ok(format!("Recorded {of} chapters."), format!("Read the course's contents: {of} chapters")))
}

fn read(app: &App, c: &Course, unit: Unit, i: &Object) -> Answer {
    let name = unit.name();
    let (source, called) = match unit {
        Unit::Chapter(n) => match c.chapter(n) {
            None => return Answer::fail(format!("No chapter {n}: course_state lists them.")),
            Some(ch) => (format!("ch. {n} \u{201c}{}\u{201d}", ch.title), ch.title.as_str()),
        },
        Unit::Replay(n) => match c.replay(n) {
            None => return Answer::fail(format!("No replay {n}: course_state lists them.")),
            Some(r) if r.exam => {
                return Answer::fail(format!("Replay {n} is held out: it is the exam, never read in the study."));
            }
            Some(r) => {
                let players = if kotlin::is_blank(&r.players) { "a duel" } else { &r.players };
                (format!("replay {n} ({})", r.url), players)
            }
        },
    };
    let notes = tool_spec::string(i, "what") == Some("notes");
    let path = if notes { unit.notes(&c.id) } else { unit.text(&c.id) };
    let Some(text) = files::read(app, &path) else {
        return Answer::fail(match unit {
            _ if notes => format!("No notes on {name} yet."),
            Unit::Chapter(n) => format!("Chapter {n}'s text is not kept yet."),
            Unit::Replay(n) => format!("Replay {n} is not read yet."),
        });
    };
    let only = sections(i);
    let shown = match only {
        _ if notes => text,
        None => course_reading::numbered(&text),
        Some((first, last)) => {
            let some = course_reading::only(&text, first, last);
            if kotlin::is_blank(&some) {
                let of = course_reading::sections(&text).len();
                format!("(No sections {first}\u{2013}{last}: the text has {of}.)")
            } else {
                some
            }
        }
    };
    let part = chapters::part(&shown, tool_spec::int(i, "from").unwrap_or(0), chapters::PART);
    let source = format!("{}, {source}{}", c.label(), if notes { " (notes)" } else { "" });
    let did =
        if notes { format!("Read the notes on {name}") } else { format!("Read {name}: {called}{}", within(only)) };
    Answer::ok(untrusted::wrap(&source, &part), did)
}

/// `courseNotes` and `replayNotesWrite`: a step noting one chapter or replay writes that one's alone.
fn write(app: &App, c: &Course, run: &Study, unit: Unit, notes: &str, append: bool) -> Said {
    let no = |why: String| Ok(Answer::fail(why));
    let cited = unit.cited();
    if let Some(it) = run.unit.as_ref().filter(|it| **it != cited) {
        return no(format!("This step takes notes on {it} alone; {cited}'s notes are not this step's to write."));
    }
    let name = unit.name();
    let mark = match unit {
        Unit::Chapter(n) => c.chapter(n).map(|ch| ch.notes_mark),
        Unit::Replay(n) => c.replay(n).map(|r| r.notes_mark),
    };
    let Some(mark) = mark else { return no(format!("No {name}.")) };
    if let (Unit::Replay(n), true) = (unit, unit.held(c)) {
        return no(format!("Replay {n} is held out: it is the exam."));
    }
    if kotlin::is_blank(notes) {
        return no("The notes are empty.".into());
    }
    // A part going: its notes add to the parts before, whatever it asks.
    let path = unit.notes(&c.id);
    let had = if append || mark >= 0 {
        format!("{}\n\n", kotlin::trim_end(&files::known(app, &path)?.unwrap_or_default()))
    } else {
        String::new()
    };
    let all = had + kotlin::trim(notes);
    if all.encode_utf16().count() > NOTES_CAP {
        return no(NOTES_FULL.into());
    }
    let whole = format!("{}\n", kotlin::trim(&all));
    if append || mark >= 0 {
        files::write(app, &path, &whole)?;
    } else {
        files::overwrite(app, &path, &whole)?;
    }
    let text = files::read(app, &unit.text(&c.id)).unwrap_or_default();
    let (named, of) = course_reading::coverage(&text, &all, Some(&cited));
    let words = chapters::words(&all);
    let rest = if matches!(unit, Unit::Chapter(_)) { " notes_coverage lists the rest." } else { "" };
    let said = format!("Notes on {name} kept ({words} words); they cite {named} of its {of} sections.{rest}");
    Ok(Answer::ok(said, format!("Took notes on {name}")))
}

/// `unit(course, chapter, replay)`: what is kept of it, and what it is called; one of the exam is never shown.
fn unit_text(app: &App, c: &Course, unit: Unit) -> (String, String) {
    if unit.held(c) {
        return (String::new(), format!("{} (held out)", unit.name()));
    }
    (files::read(app, &unit.text(&c.id)).unwrap_or_default(), unit.name())
}

fn cards(app: &App, c: &Course, unit: Option<Unit>, i: &Object) -> Answer {
    let Some(unit) = unit else { return Answer::fail("Name a chapter or a replay.") };
    let (mut text, name) = unit_text(app, c, unit);
    let only = sections(i);
    if let Some((first, last)) = only {
        text = course_reading::only(&text, first, last);
    }
    let label = name + &within(only);
    if kotlin::is_blank(&text) {
        return Answer::fail(format!("Nothing is kept of {label} yet."));
    }
    let pool = &app.builder.cards;
    let names: Vec<String> = pool.cards().iter().map(|card| card.name.clone()).collect();
    let names = course_reading::mentions(&text, &names);
    if names.is_empty() {
        return Answer::ok(format!("{label} names no card the pool knows."), format!("Found no cards in {label}"));
    }
    let one = |name: &String| match pool.by_name(name) {
        Some(card) => format!("{name} \u{2014} {}\n{}", card.type_name, card.description),
        None => name.clone(),
    };
    let body = names.iter().take(CARDS_AT_ONCE).map(one).collect::<Vec<_>>().join("\n\n");
    let of = names.len();
    let more = if of > CARDS_AT_ONCE {
        let rest = names[CARDS_AT_ONCE..].join(", ");
        format!("\n\n({} more: {rest} \u{2014} card_info reads them.)", of - CARDS_AT_ONCE)
    } else {
        String::new()
    };
    Answer::ok(format!("{label} names {of} cards:\n\n{body}{more}"), format!("Read the {of} cards {label} names"))
}

fn coverage(app: &App, c: &Course, unit: Option<Unit>, i: &Object) -> Answer {
    let Some(unit) = unit else { return Answer::fail("Name a chapter or a replay.") };
    let (text, name) = unit_text(app, c, unit);
    let notes = files::read(app, &unit.notes(&c.id)).unwrap_or_default();
    let only = sections(i);
    let asked = |s: &Section| only.is_none_or(|(first, last)| (first..=last).contains(&s.n));
    let worth = |s: &&Section| s.words() >= course_reading::MIN_WORDS && asked(s);
    let of = course_reading::sections(&text).iter().filter(worth).count();
    let mut left = course_reading::uncovered(&text, &notes, Some(&unit.cited()));
    left.retain(asked);
    let cites = of - left.len();
    let label = name + &within(only);
    let rest = if left.is_empty() {
        " Every section is covered.".to_string()
    } else {
        let each = |s: &Section| format!("\u{a7}{} {} ({} words)", s.n, s.title, s.words());
        let each = left.iter().map(each).collect::<Vec<_>>().join("\n");
        format!(" Not yet:\n{}", untrusted::wrap(&format!("{label}'s section headings"), &each))
    };
    let did = format!("Checked the notes on {label}: {cites} of {of} sections");
    Answer::ok(format!("{label}: the notes cite {cites} of {of} sections.{rest}"), did)
}

/// `courseReplays(course, player)`: its replays counted, the exam's never among them.
fn replays(app: &App, c: &Course, player: Option<&str>) -> Answer {
    let done = [ChapterState::Read, ChapterState::Noted];
    let read = c.replays.iter().filter(|r| !r.exam && done.contains(&r.state)).filter_map(|r| {
        let replay = db_replay::parse(&files::read(app, &course::replay_raw_path(&c.id, r.n))?)?;
        Some(Entry { n: r.n, chapter: r.chapter, replay })
    });
    let entries: Vec<Entry> = read.collect();
    if entries.is_empty() {
        return Answer::fail("No replay of this course has been read.");
    }
    let player = player.map(kotlin::trim).filter(|who| !who.is_empty());
    let summary = replay_stats::of(&entries, player, TOP);
    let words = replay_stats::words(&summary, &entries);
    let source = format!("{}, its replays counted", c.label());
    Answer::ok(untrusted::wrap(&source, &words), format!("Counted {} replays", entries.len()))
}
