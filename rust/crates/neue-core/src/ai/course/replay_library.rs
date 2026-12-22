//! `core/ai/course/ReplayLibrary.kt`: every replay kept on this computer in one place, the courses' and the person's own
//! ([`entries`], [`search`], [`add`]), and a replay laid out to be read ([`reading`], `ReplayReading`). One held out for a
//! course's exam is there for the person, marked.
//!
//! Parity lanes: `course-kept` (the index), `course-replays`.

use super::course::{ChapterState, Course};
use super::db_replay::{self, DbReplay, or};
use super::replay_stats::{distinct, tally};
use super::spaced;
use crate::ai::memory::ai_memory;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `ReplayLibrary.DIR`.
pub const DIR: &str = "replays";

/// `ReplayLibrary.index()`.
#[must_use]
pub fn index() -> String {
    format!("{DIR}/library.json")
}

/// `ReplayLibrary.raw(id)`.
#[must_use]
pub fn raw(id: &str) -> String {
    format!("{DIR}/{}.json", ai_memory::safe_id(id))
}

/// `ReplayLibrary.text(id)`.
#[must_use]
pub fn text(id: &str) -> String {
    format!("{DIR}/{}.md", ai_memory::safe_id(id))
}

/// `ReplayLibrary.Entry`: one replay in the library, wherever it was kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// `DuelingBook`'s id for it.
    pub id: String,
    /// Its page.
    pub url: String,
    /// Its players.
    pub players: String,
    /// Its games.
    pub games: i32,
    /// The course it was kept by; empty for one the person added.
    pub course: String,
    /// That course's name.
    pub course_label: String,
    /// Its number in the course.
    pub n: i32,
    /// The chapter that links to it.
    pub chapter: i32,
    /// The study's state with it, or `added`.
    pub state: String,
    /// Held out for a course's exam: Ai never reads it through the library.
    pub held_out: bool,
    /// When it was added.
    pub added_at: i64,
    /// The person's note.
    pub note: String,
}

impl Entry {
    /// `added`.
    #[must_use]
    pub fn added(&self) -> bool {
        kotlin::is_blank(&self.course)
    }

    /// `label`.
    #[must_use]
    pub fn label(&self) -> String {
        if kotlin::is_blank(&self.players) { format!("Replay {}", self.id) } else { self.players.clone() }
    }
}

kotlinx_class! {
    /// `ReplayLibrary.Added`: a replay the person added by its address.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Added {
        /// Its id.
        "id" => pub id: String,
        /// Its page.
        "url" => pub url: String,
        /// Its players.
        "players" => pub players: String = String::new(),
        /// Its games.
        "games" => pub games: i32 = 0,
        /// When.
        "addedAt" => pub added_at: i64 = 0,
        /// The person's note.
        "note" => pub note: String = String::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

/// `ReplayLibrary.readIndex(text)`: a bare list; empty for nothing, blank or a file that does not read.
#[must_use]
pub fn read_index(text: Option<&str>) -> Vec<Added> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// `ReplayLibrary.writeIndex(added)`.
///
/// # Errors
///
/// None that it can hold: it has no floats.
pub fn write_index(added: &[Added]) -> Result<String, Failure> {
    kotlinx::encode(&added.to_vec(), &JSON)
}

/// `ReplayLibrary.entries(courses, added)`: one entry a duel, a course's first; one any course holds out is held out.
#[must_use]
pub fn entries(courses: &[Course], added: &[Added]) -> Vec<Entry> {
    let held: Vec<String> =
        courses.iter().flat_map(|c| &c.replays).filter(|r| r.exam).filter_map(|r| db_replay::id(&r.url)).collect();
    let mut out: Vec<Entry> = Vec::new();
    let mut newest: Vec<&Course> = courses.iter().collect();
    newest.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
    for c in newest {
        let mut read: Vec<_> =
            c.replays.iter().filter(|r| matches!(r.state, ChapterState::Read | ChapterState::Noted)).collect();
        read.sort_by_key(|r| r.n);
        for r in read {
            let Some(id) = db_replay::id(&r.url) else { continue };
            if out.iter().any(|e| e.id == id) {
                continue;
            }
            out.push(Entry {
                url: r.url.clone(),
                players: r.players.clone(),
                games: r.games,
                course: c.id.clone(),
                course_label: c.label().to_string(),
                n: r.n,
                chapter: r.chapter,
                state: kotlin::lowercase(r.state.serial_name()),
                held_out: held.contains(&id),
                added_at: 0,
                note: String::new(),
                id,
            });
        }
    }
    let mut latest: Vec<&Added> = added.iter().collect();
    latest.sort_by_key(|a| std::cmp::Reverse(a.added_at));
    for a in latest {
        if out.iter().any(|e| e.id == a.id) {
            continue;
        }
        out.push(Entry {
            id: a.id.clone(),
            url: a.url.clone(),
            players: a.players.clone(),
            games: a.games,
            course: String::new(),
            course_label: String::new(),
            n: 0,
            chapter: 0,
            state: "added".to_string(),
            held_out: held.contains(&a.id),
            added_at: a.added_at,
            note: a.note.clone(),
        });
    }
    out
}

fn pieces(text: &str) -> Vec<String> {
    kotlin::split(&spaced(text), ' ').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// `ReplayLibrary.search(entries, query, cards)`: each word of the query begins a word of the entry's; one of digits
/// alone also finds the replay by its id, whole or its start.
#[must_use]
pub fn search(entries: &[Entry], query: &str, cards: &dyn Fn(&Entry) -> Vec<String>) -> Vec<Entry> {
    let words = pieces(query);
    let digits = |w: &str| w.encode_utf16().all(kotlin::is_digit);
    entries
        .iter()
        .filter(|e| {
            if words.is_empty() {
                return true;
            }
            let chapter = if e.chapter > 0 { format!("ch {}", e.chapter) } else { String::new() };
            let hay = pieces(&format!("{} {} {} {chapter} {}", e.players, e.course_label, e.note, cards(e).join(" ")));
            words.iter().all(|w| {
                if digits(w) {
                    e.id.starts_with(w.as_str()) || e.id.split('-').any(|p| p == w) || hay.contains(w)
                } else {
                    hay.iter().any(|h| h.starts_with(w.as_str()))
                }
            })
        })
        .cloned()
        .collect()
}

/// `ReplayLibrary.add(added, url, replay, now, note)`: already there, it is the same entry.
#[must_use]
pub fn add(added: &[Added], url: &str, replay: Option<&DbReplay>, now: i64, note: &str) -> Vec<Added> {
    let Some(id) = db_replay::id(url) else { return added.to_vec() };
    let mut out = remove(added, &id);
    out.push(Added {
        id,
        url: db_replay::normal(url).unwrap_or_else(|| url.to_string()),
        players: replay.map_or(String::new(), |r| r.players.join(" vs ")),
        games: replay.map_or(0, |r| i32::try_from(r.games.len()).unwrap_or(i32::MAX)),
        added_at: now,
        note: note.to_string(),
    });
    out
}

/// `ReplayLibrary.remove(added, id)`.
#[must_use]
pub fn remove(added: &[Added], id: &str) -> Vec<Added> {
    added.iter().filter(|a| a.id != id).cloned().collect()
}

/// `ReplayReading.Line`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Who.
    pub who: String,
    /// What was done or said.
    pub text: String,
    /// Said.
    pub chat: bool,
    /// A phase entered.
    pub phase: bool,
}

/// `ReplayReading.Turn`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// Its number.
    pub n: i32,
    /// Whose.
    pub player: String,
    /// Its lines.
    pub lines: Vec<Line>,
}

/// `ReplayReading.Game`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// Its number.
    pub n: i32,
    /// Who went first.
    pub first: Option<String>,
    /// Who lost.
    pub loser: Option<String>,
    /// Its turns.
    pub turns: Vec<Turn>,
}

/// `ReplayReading.Reading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// Its players.
    pub players: Vec<String>,
    /// Its format.
    pub format: String,
    /// Its games.
    pub games: Vec<Game>,
    /// The cards each player played, most first.
    pub cards: Vec<(String, Vec<(String, usize)>)>,
}

/// `ReplayReading.of(r, private)`: the replay laid out to be read, the private words or the public ones.
#[must_use]
pub fn reading(r: &DbReplay, private: bool) -> Reading {
    let line = |a: &db_replay::Action| {
        let words = or(if private { &a.words } else { &a.public }, &a.play).replace('\n', " ");
        let text = kotlin::trim(&words);
        (!text.is_empty()).then(|| Line {
            who: a.player.clone(),
            text: text.to_string(),
            chat: a.chat,
            phase: !a.phase.is_empty(),
        })
    };
    let games = r
        .games
        .iter()
        .map(|g| Game {
            n: g.n,
            first: g.first.clone(),
            loser: g.loser.clone(),
            turns: g
                .turns
                .iter()
                .map(|t| Turn { n: t.n, player: t.player.clone(), lines: t.actions.iter().filter_map(line).collect() })
                .collect(),
        })
        .collect();
    let cards = distinct(r.players.iter().map(String::as_str))
        .into_iter()
        .map(|p| {
            let played = r
                .games
                .iter()
                .flat_map(db_replay::Game::all)
                .filter(|a| a.player == p && !a.chat)
                .filter_map(|a| a.cards.first().map(String::as_str));
            let mut counts = tally(played);
            counts.sort_by_key(|(_, k)| std::cmp::Reverse(*k));
            (p.to_string(), counts)
        })
        .collect();
    Reading { players: r.players.clone(), format: r.format.clone(), games, cards }
}

/// `ReplayReading.cards(r)`: every card the replay names, each once.
#[must_use]
pub fn cards(r: &DbReplay) -> Vec<&str> {
    distinct(r.games.iter().flat_map(db_replay::Game::all).flat_map(|a| &a.cards).map(String::as_str))
}

/// `ReplayReading.results(reading)`: who won each game, in words.
#[must_use]
pub fn results(reading: &Reading) -> Vec<String> {
    reading
        .games
        .iter()
        .map(|g| {
            let winner = g.loser.as_ref().and_then(|l| reading.players.iter().find(|p| *p != l));
            let result = winner.map_or("result not recorded".to_string(), |w| format!("{w} won"));
            let first = g.first.as_ref().map_or(String::new(), |f| format!(" ({f} went first)"));
            format!("Game {}: {result}{first}", g.n)
        })
        .collect()
}
