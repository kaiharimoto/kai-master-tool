//! Replays (`DuelReplays.kt`): the library in `duel/replays/`, the replay open on the table and its edits, and a what-if
//! branched from one. While one is open the table shows it where it stands, a move made goes into it there, and the duel in
//! play waits behind it.
//!
//! A replay is written the moment it is edited, but one opened only to watch (a solved line) not before the person keeps it.
//! A file this version cannot read is left as it is, and the library says how many there are.

use std::collections::HashMap;
use std::rc::Rc;

use neue_core::companion::cards::saved_at;
use neue_core::duel::Thrown;
use neue_core::duel::action::DuelAction;
use neue_core::duel::folds::DuelFolds;
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::net::net_replay;
use neue_core::duel::replay::replays::{self, Mark, ReplayUnit};
use neue_core::duel::rules::{self, DuelRandom};
use neue_core::kotlin;

use super::duels::Duels;
use super::net::OTHERS;
use super::store::{Found, Kept, Store};
use super::{records, reviews};
use crate::shell::{App, Note, Waker};
use crate::work::{Asked, Came, Work};

/// Where they are kept, and what each file's name ends with.
const FOLDER: &str = "replays";
const ENDS: &str = ".json";
/// A step of playback at 1×, in milliseconds.
const STEP_MS: f32 = 700.0;
/// The speeds it plays at.
pub const SPEEDS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];
/// How far past its place in the log a move put into a replay is stamped from: its dice are its own (`insert`).
const STAMPS: i32 = 7_919;
/// A replay with no name.
pub const UNTITLED: &str = "Untitled duel";

/// `ReplayInfo`: a saved replay as the library lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayInfo {
    /// Its file's name without its end.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// When it was kept, in milliseconds.
    pub saved: i64,
    /// How many of its entries are somebody's.
    pub entries: usize,
    /// Every step of its log, the deal's own included: what a review counts.
    pub steps: usize,
    /// The print of those steps.
    pub print: String,
    /// The decks that met, or who sat.
    pub decks: String,
    /// It was played on from another replay.
    pub parent: Option<String>,
    /// The duel it is of, by its id.
    pub duel: String,
}

/// The replay a duel was kept as when it was left, as it was written then: where the same duel is left again, it is that one.
pub(super) struct Left {
    pub(super) duel: String,
    id: String,
    print: String,
    name: String,
}

/// What was to take the place of a duel that could not be kept, and is made once that is let go.
pub(super) enum InItsPlace {
    /// A duel dealt from this header, by Ai or not.
    Deal(Box<DuelHeader>, bool),
    /// The what if of this replay, called so, from a moment of it.
    WhatIf(String, Rc<DuelRecord>, usize),
    /// Something another device or the person begins again.
    Later,
}

/// Why the duel on the table was not put away, and what waits for it.
pub(super) struct HeldUp {
    /// The duel, by its id.
    of: String,
    why: Why,
    next: InItsPlace,
}

enum Why {
    /// The disk would not take it, and what it said.
    Refused(String),
    /// Two people are in the middle of it: whom it is with.
    Going(String),
}

impl Why {
    fn words(&self) -> String {
        match self {
            Self::Refused(why) => format!(
                "The duel on the table could not be kept: {why}. Nothing takes its place until it is, or until you let it go."
            ),
            Self::Going(with) => format!(
                "Your duel with {with} has not ended. Nothing takes its place until you let it go; it is among the replays then."
            ),
        }
    }

    /// The same for Ai, who asked for what was to take its place.
    fn told(&self) -> String {
        match self {
            Self::Refused(why) => {
                format!("the duel on the table could not be kept ({why}), and only the person may let it go")
            }
            Self::Going(with) => {
                format!("the person's duel with {with} has not ended, and only the person may let it go")
            }
        }
    }
}

/// How long it is said, in milliseconds: there is something to do about it.
const HELD_UP_MS: i64 = 30_000;

/// The duel on the table let go unkept, as the person said, and what waited put in its place.
fn lets_it_go(app: &mut App) {
    app.with(|duels: &mut Duels, app| {
        // Another duel may have come to the table since, and is nobody's to let go by a word on the last.
        let on = duels.game.as_ref().map(|g| (g.header.id.clone(), g.cursor));
        let Some(held) = duels.held_up.take_if(|held| on.as_ref().is_some_and(|(id, _)| *id == held.of)) else {
            return;
        };
        match held.why {
            Why::Refused(_) => duels.lets_go = on,
            Why::Going(_) => duels.broken_off = Some(held.of),
        }
        match held.next {
            InItsPlace::Deal(header, by_ai) => duels.deals(app, &header, by_ai),
            InItsPlace::WhatIf(id, record, at) => duels.what_if(app, id, record, at),
            InItsPlace::Later => {}
        }
    });
}

/// `Replay`: a replay open on the table, where it stands, and whether it is playing.
pub struct Replay {
    /// Its id in the library.
    pub id: String,
    /// The duel as it was kept.
    pub record: Rc<DuelRecord>,
    /// How many entries are played.
    pub at: usize,
    /// Forwards, 1, backwards, -1, or still, 0.
    pub playing: i32,
    /// How many times as fast.
    pub speed: f32,
    /// It is in the library.
    pub kept: bool,
    /// The print of its steps, by which a review knows them.
    pub print: String,
    /// Its turns, phases and notes.
    pub marks: Vec<Mark>,
    /// The entries that no longer fit the table after an edit.
    pub refused: Vec<i32>,
    /// The table where it stands.
    table: DuelGame,
    /// The next step of its playing, on the wall's clock.
    due: Option<i64>,
    folds: DuelFolds<()>,
}

/// Where a replay's own moves begin.
fn floor(entries: &[DuelEntry]) -> usize {
    entries.iter().position(|e| e.seat.is_some()).unwrap_or(entries.len())
}

fn table(record: &DuelRecord, folds: &DuelFolds<()>, at: usize) -> Result<DuelGame, Thrown> {
    Ok(DuelGame {
        header: record.header.clone(),
        entries: record.entries.clone(),
        cursor: at,
        state: folds.state_at(at)?,
        floor: floor(&record.entries).min(at),
    })
}

impl Replay {
    fn of(id: String, record: DuelRecord, at: Option<usize>, kept: bool) -> Result<Self, Thrown> {
        let mut folds = DuelFolds::new(&record.header, None);
        folds.sync(&record.entries)?;
        let at = at.unwrap_or_else(|| floor(&record.entries)).min(record.entries.len());
        Ok(Replay {
            id,
            at,
            playing: 0,
            speed: 1.0,
            kept,
            print: DuelCodec::print(&record),
            marks: replays::marks(&record.entries),
            refused: replays::refused(&record)?,
            table: table(&record, &folds, at)?,
            due: None,
            folds,
            record: Rc::new(record),
        })
    }

    /// The table as it stood after so many entries.
    pub fn game(&self) -> &DuelGame {
        &self.table
    }

    /// What it is called.
    pub fn name(&self) -> &str {
        if kotlin::is_blank(&self.record.name) { UNTITLED } else { &self.record.name }
    }

    fn stand(&mut self, at: usize) -> Result<(), Thrown> {
        let at = at.min(self.record.entries.len());
        if at != self.at {
            self.table = table(&self.record, &self.folds, at)?;
            self.at = at;
        }
        Ok(())
    }

    /// Another record in this one's place, standing still, at the speed it had. Read whole beside it first: one that does not play
    /// leaves this one as it was, and one of another deal is played from its own.
    fn become_of(&mut self, record: DuelRecord, at: usize) -> Result<(), Thrown> {
        let fresh = Replay::of(self.id.clone(), record, Some(at), self.kept)?;
        *self = Replay { speed: self.speed, ..fresh };
        Ok(())
    }

    /// A step of playback from now.
    fn wait(&mut self, now: i64) {
        self.due = (self.playing != 0).then(|| now + (STEP_MS / self.speed) as i64);
    }
}

/// The library as it was last read.
#[derive(Default)]
pub struct Library {
    /// The replays, newest first.
    pub replays: Vec<ReplayInfo>,
    /// How many files are there that this version cannot read.
    pub unread: usize,
    /// What was read of a file as long and as old as this.
    known: HashMap<String, Known>,
    /// The library under way to being read, away from the window.
    reading: Option<Work<Read>>,
    /// The files were changed by a sync since that began: what it read of the results and reviews is not what is there.
    overtaken: bool,
}

/// A file as long and as old as this, and what it was read as.
type Known = ((u64, i64), Option<ReplayInfo>);

/// More files than this are read away from the window: each takes a millisecond or more, and many times that from a slow disk.
const MANY: usize = 24;

/// The whole library, read by a thread.
struct Read {
    replays: Vec<(String, Known)>,
    results: records::Read,
    reviews: reviews::Read,
}

fn stamp_of(file: &Found) -> (u64, i64) {
    (file.length, file.modified)
}

/// What the library says of a file; none for one this version cannot read.
fn read_one(store: &Store, file: &Found) -> Option<ReplayInfo> {
    let id = file.name.strip_suffix(ENDS).unwrap_or(&file.name).to_string();
    let Kept::Read(record) = store.read(&format!("{FOLDER}/{}", file.name), DuelCodec::decode) else { return None };
    Some(info(id, &record, file.modified))
}

impl Library {
    /// `loadReplays()`: names and sizes, newest first. A file read once is not read again until it changes.
    fn read(&mut self, store: &Store) {
        let files = store.list(FOLDER, ENDS);
        self.known.retain(|name, _| files.iter().any(|f| f.name == *name));
        self.unread = 0;
        let mut found = Vec::new();
        for file in files {
            if self.knows(&file).is_none() {
                self.known.insert(file.name.clone(), (stamp_of(&file), read_one(store, &file)));
            }
            let info = self.known.get(&file.name).and_then(|(_, info)| info.clone());
            match info {
                Some(info) => found.push(info),
                None => self.unread += 1,
            }
        }
        found.sort_by_key(|r| std::cmp::Reverse(r.saved));
        self.replays = found;
    }

    /// What was read of `file` as it is now; none where it was not.
    fn knows(&self, file: &Found) -> Option<&Known> {
        self.known.get(&file.name).filter(|(was, _)| *was == stamp_of(file))
    }

    /// Whether it is being read, away from the window.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// A sync has put other files there: what is being read is of those before.
    pub(super) fn files_came(&mut self) {
        self.overtaken = self.is_reading();
    }

    /// Begins to read it away from the window, where it is long enough to be waited for. Whether it did.
    fn begins(&mut self, store: &Store, waker: &Waker) -> bool {
        let new: Vec<Found> = store.list(FOLDER, ENDS).into_iter().filter(|file| self.knows(file).is_none()).collect();
        let others = store.list(neue_core::duel::record::duel_results::FOLDER, ENDS).len();
        if new.len().max(others) <= MANY {
            return false;
        }
        let store = store.clone();
        let reads = move |asked: &Asked, tell: &crate::work::Tell<Read>| {
            let going = |_: &Found| !asked.stopped();
            let one = |file: Found| (file.name.clone(), (stamp_of(&file), read_one(&store, &file)));
            let replays = new.into_iter().take_while(going).map(one).collect();
            tell.say(Read { replays, results: records::read(&store), reviews: reviews::read(&store) });
        };
        self.overtaken = false;
        self.reading = Work::begin("the replays", waker.clone(), reads).ok();
        self.reading.is_some()
    }
}

fn info(id: String, r: &DuelRecord, modified: i64) -> ReplayInfo {
    let joined = |words: Vec<&str>| words.join(" v ");
    let seats = &r.header.seats;
    let named = joined(seats.iter().map(|s| s.deck_name.as_str()).filter(|n| !kotlin::is_blank(n)).collect());
    ReplayInfo {
        id,
        name: if kotlin::is_blank(&r.name) { UNTITLED.to_string() } else { r.name.clone() },
        saved: if r.saved > 0 { r.saved } else { modified },
        entries: r.entries.iter().filter(|e| e.seat.is_some()).count(),
        steps: r.entries.len(),
        print: DuelCodec::print(r),
        decks: if kotlin::is_blank(&named) { joined(seats.iter().map(|s| s.name.as_str()).collect()) } else { named },
        parent: r.parent.clone(),
        duel: r.header.id.clone(),
    }
}

/// A moment as a replay's default name has it (`duelStamp`): `7 Oct, 14:05`, in the person's own zone.
pub(super) fn stamp(app: &App, at: i64) -> String {
    let whole = saved_at(at, (app.zone)(at));
    let (day, time) = whole.split_once(" \u{b7} ").unwrap_or((&whole, ""));
    let day = day.rsplit_once(' ').map_or(day, |(day, _)| day);
    format!("{day}, {time}")
}

/// The same with its year, as the library's rows say it.
pub(crate) fn dated(app: &App, at: i64) -> String {
    saved_at(at, (app.zone)(at)).replacen(" \u{b7} ", ", ", 1)
}

impl Duels {
    /// The library read again.
    pub fn load_replays(&mut self) {
        self.library.read(&self.store);
    }

    /// The library, the results and the reviews read for the page of them, which is drawn meanwhile where they are many.
    pub(super) fn open_library(&mut self, waker: &Waker) {
        if !self.library.is_reading() && !self.library.begins(&self.store, waker) {
            self.load_replays();
            self.load_results();
            self.load_reviews();
        }
    }

    /// What was read away from the window, taken in. Whether there was any.
    pub(super) fn hear_the_library(&mut self) -> bool {
        let mut heard = false;
        while let Some(came) = self.library.reading.as_ref().and_then(Work::next) {
            heard = true;
            if let Came::Found(read) = came {
                self.library.known.extend(read.replays);
                if !self.library.overtaken {
                    self.take_results(read.results);
                    self.take_reviews(read.reviews);
                }
                continue;
            }
            // Whatever was not read, or was changed meanwhile, is read here.
            self.library.reading = None;
            self.load_replays();
            self.load_results();
            self.load_reviews();
        }
        heard
    }

    /// `saveReplay(name)`: the duel in play kept as a replay.
    pub fn save_replay(&mut self, app: &App, name: &str) -> bool {
        if let Some(why) = self.keep_refusal().filter(|_| self.game.is_some()) {
            self.problem = Some(why.to_string());
            return false;
        }
        let Some(g) = &self.game else { return false };
        let now = self.now();
        let name = if kotlin::is_blank(name) { format!("Duel of {}", stamp(app, now)) } else { name.to_string() };
        let origin = self.origin.as_ref();
        let record = g.record(&name, origin.map(|(id, _)| id.as_str()), origin.map(|(_, at)| *at), now);
        let kept = self.write_replay(&self.free_id(now), &record);
        self.load_replays();
        kept
    }

    /// Whether the duel in play may go for `next`. One somebody played and that could not be kept stays on the table: the next
    /// would be written over it too, and it was lost (B1810). Said with its reason, and the person may let it go.
    pub(super) fn makes_way(&mut self, app: &App, next: InItsPlace) -> bool {
        let on = self.game.as_ref().map(|g| (g.header.id.clone(), g.cursor));
        let broken_off =
            self.broken_off.is_some() && self.broken_off == self.game.as_ref().map(|g| g.header.id.clone());
        let why = match self.unfinished_with() {
            Some(with) if self.a_guest_sits_in_it() && !broken_off => Some(Why::Going(with)),
            _ => self.puts_away(app).err().map(Why::Refused),
        };
        match why.zip(on) {
            Some((why, on)) if matches!(why, Why::Going(_)) || self.lets_go.as_ref() != Some(&on) => {
                self.held_up = Some(HeldUp { of: on.0, why, next });
                self.says_held_up = true;
                false
            }
            _ => {
                self.held_up = None;
                true
            }
        }
    }

    /// The duel on the table among the replays, where somebody played it. One of two devices that has not ended is over by now, by the
    /// person's own word or because they left that table. Never before: its record holds the other player's hand, which the host would
    /// then have read in the middle of it.
    pub(super) fn puts_away(&mut self, app: &App) -> Result<(), String> {
        match self.game.clone().filter(|_| self.unfinished_with().is_some()) {
            Some(g) => self.keep_it(app, &g, 0),
            None => self.keep_left(app),
        }
    }

    /// Whom the duel on the table is with, where it is one of two devices that was played and has not ended (B1884).
    fn unfinished_with(&self) -> Option<String> {
        let g = self.game.as_ref().filter(|g| g.begun(0) && net_replay::networked(g))?;
        net_replay::keep_refusal(true, Some(&g.state))?;
        let other = g.header.seats.get(1).map(|s| s.name.clone()).filter(|name| !kotlin::is_blank(name));
        Some(other.unwrap_or_else(|| "another player".into()))
    }

    /// Why `header` was not dealt, for Ai who asked for it: the duel on the table could not be kept. It is the person's to let go.
    pub(crate) fn why_not_dealt(&self, header: &DuelHeader) -> Option<String> {
        let held = self.held_up.as_ref()?;
        let waits = matches!(&held.next, InItsPlace::Deal(waits, _) if waits.id == header.id);
        waits.then(|| format!("Nothing was dealt: {}.", held.why.told()))
    }

    /// The note of it, once: with the way to go on.
    pub(super) fn tells_what_held_up(&mut self, app: &mut App) {
        let Some(held) = &self.held_up else {
            // What it said is so no more, and neither is its way to go on.
            if let Some(words) = self.held_note.take() {
                app.notes.over(&words);
            }
            return;
        };
        if !std::mem::take(&mut self.says_held_up) {
            return;
        }
        let words = held.why.words();
        self.held_note = Some(words.clone());
        app.notes.beside(Note::new(words).with("Let it go", lets_it_go).lasting(HELD_UP_MS));
    }

    /// `keepLeft()`: the duel in play kept as a replay as another takes its place. One nobody played, and one that is a replay
    /// already, is left.
    ///
    /// # Errors
    ///
    /// Why it could not be kept.
    pub(super) fn keep_left(&mut self, app: &App) -> Result<(), String> {
        // A game of a match that is not over waits for its end, and so does the last of one that is, to be kept with them.
        if self.deals_the_next() {
            return Ok(());
        }
        let from = self.origin.as_ref().map_or(0, |(_, at)| usize::try_from(*at).unwrap_or(0));
        self.game.clone().map_or(Ok(()), |game| self.keep_one_left(app, &game, from))
    }

    /// `game`, played from entry `from` on, kept as a replay, unless nobody played it or it is one already.
    ///
    /// # Errors
    ///
    /// Why it could not be kept.
    pub(super) fn keep_one_left(&mut self, app: &App, g: &DuelGame, from: usize) -> Result<(), String> {
        if net_replay::keeps_left(g, from) { self.keep_it(app, g, from) } else { Ok(()) }
    }

    /// The same of one that is to be kept whoever played it.
    fn keep_it(&mut self, app: &App, g: &DuelGame, from: usize) -> Result<(), String> {
        let origin = self.origin.as_ref().filter(|_| from > 0);
        let now = self.now();
        let name = format!("Duel of {}", stamp(app, now));
        let record = g.record(&name, origin.map(|(id, _)| id.as_str()), origin.map(|(_, at)| *at), now);
        self.load_replays();
        let print = DuelCodec::print(&record);
        if !self.library.replays.iter().any(|r| r.print == print) {
            // A test hand gone back to and left again is the replay it was, unless the person has done something with that.
            let duel = &record.header.id;
            let was = self.left.iter().find(|left| from == 0 && left.duel == *duel).filter(|left| {
                self.library.replays.iter().any(|r| (&r.id, &r.print, &r.name) == (&left.id, &left.print, &left.name))
            });
            let id = was.map_or_else(|| self.free_id(now), |left| left.id.clone());
            let text = DuelCodec::encode(&record).map_err(|_| "its log does not write".to_string())?;
            self.writes_the_replay(&id, &text)?;
            self.load_replays();
            if from == 0 {
                self.left.retain(|left| left.duel != *duel);
                self.left.push(Left { duel: duel.clone(), id, print, name: record.name.clone() });
            }
        }
        Ok(())
    }

    /// The id a replay kept now has, which no file there has.
    pub(super) fn free_id(&self, now: i64) -> String {
        let free = |at: &i64| self.store.is_none(&format!("{FOLDER}/r{at}{ENDS}"));
        // Of so many one is free, but where the folder will not say so of any: the write is refused too, and says why.
        let at = (now..now + 100).find(free).unwrap_or(now + 100);
        format!("r{at}")
    }

    /// `keepReplay(name, g)`: a duel kept that was never this table's.
    pub(crate) fn keep_replay(&mut self, name: &str, game: &DuelGame) {
        let now = self.now();
        let mut id = now;
        while self.library.replays.iter().any(|r| r.id == format!("r{id}")) {
            id += 1;
        }
        self.write_replay(&format!("r{id}"), &game.record(name, None, None, now));
        self.load_replays();
    }

    /// `openReplay(id, at)`: a kept replay on the table, where its own moves begin or at a step. Whether it could be read.
    pub fn open_replay(&mut self, id: &str, at: Option<usize>) -> bool {
        self.attacking = None;
        self.writes_the_rest();
        // Its last edit may be in no file yet.
        let held = self.unwritten.iter().find(|(of, _)| of == id).map(|(_, record)| Kept::Read(record.clone()));
        let read = held.unwrap_or_else(|| self.store.read(&format!("{FOLDER}/{id}{ENDS}"), DuelCodec::decode));
        let opened = match read {
            Kept::Read(record) => Replay::of(id.to_string(), record, at, true).ok(),
            Kept::None | Kept::Unread => None,
        };
        let Some(replay) = opened else {
            self.problem = Some("That replay could not be read".into());
            return false;
        };
        self.on_the_table(replay);
        true
    }

    /// `openGame(name, game)`: a game opened to watch and not written: it stands at the deal, its line ahead of it, and is
    /// put in the library when the person keeps it.
    pub fn open_game(&mut self, name: &str, game: &DuelGame) -> bool {
        self.attacking = None;
        let now = self.now();
        match Replay::of(format!("g{now}"), game.record(name, None, None, now), None, false) {
            Ok(replay) => self.on_the_table(replay),
            Err(thrown) => {
                self.problem = Some(thrown.what.into());
                return false;
            }
        }
        true
    }

    /// `keepReplay(name, game)`: a game that was never the person's kept in the library.
    pub(super) fn keep_game(&mut self, name: &str, game: &DuelGame) {
        let now = self.now();
        self.write_replay(&self.free_id(now), &game.record(name, None, None, now));
        self.load_replays();
    }

    fn on_the_table(&mut self, replay: Replay) {
        self.load_reviews();
        // A line half typed, or a question half answered, was for the duel in play.
        self.close_spotlight();
        self.close_choice();
        self.replay = Some(replay);
        self.forget_answers(false);
        self.turned();
        self.clear_selection();
        self.strip = None;
        self.placed = None;
    }

    /// `keepOpen()`: the replay on the table put in the library as it stands.
    pub fn keep_open(&mut self) {
        let now = self.now();
        let Some(r) = self.replay.as_mut().filter(|r| !r.kept) else { return };
        r.kept = true;
        let (id, record) = (r.id.clone(), DuelRecord { saved: now, ..(*r.record).clone() });
        self.write_open(&id, &record);
        self.load_replays();
    }

    /// `deleteReplay(id)`: out of the library, and off the table when it is the one open.
    pub fn delete_replay(&mut self, id: &str) {
        if let Err(why) = self.store.remove(&format!("{FOLDER}/{id}{ENDS}")) {
            self.unsaid.push(format!("That replay could not be deleted: {why}"));
        } else {
            self.unwritten.retain(|(of, _)| of != id);
            if self.replay.as_ref().is_some_and(|r| r.id == id) {
                self.close_replay();
            }
        }
        self.load_replays();
    }

    /// `closeReplay()`: the duel in play comes back.
    pub fn close_replay(&mut self) {
        self.writes_the_rest();
        if self.replay.take().is_some() {
            // What lay open was the replay's, never the table's behind it.
            self.strip = None;
            self.turned();
        }
    }

    /// `seek(at)`: the replay moved within its log.
    pub fn seek(&mut self, at: usize) {
        self.stand(|_| at);
    }

    /// `step(unit, dir)`: a gesture, a phase or a turn on, or back. It stops playing.
    pub fn step(&mut self, unit: ReplayUnit, on: bool) {
        self.stand(|r| Self::stop(r, unit, on));
        if let Some(r) = &mut self.replay {
            (r.playing, r.due) = (0, None);
        }
    }

    fn stop(r: &Replay, unit: ReplayUnit, on: bool) -> usize {
        let e = &r.record.entries;
        if on { replays::next(e, r.at, unit) } else { replays::previous(e, r.at, unit) }
    }

    fn stand(&mut self, to: impl FnOnce(&Replay) -> usize) {
        let Some(r) = &mut self.replay else { return };
        let was = r.at;
        if let Err(thrown) = r.stand(to(r)) {
            self.problem = Some(thrown.what.into());
        } else if r.at != was {
            self.turned();
        }
    }

    /// `play(direction)`: it plays, a step at a time, or stops.
    pub fn play(&mut self, direction: i32) {
        let now = self.now();
        if let Some(r) = &mut self.replay {
            r.playing = if r.playing == direction { 0 } else { direction };
            r.wait(now);
        }
    }

    /// `speed(s)`.
    pub fn speed(&mut self, speed: f32) {
        let now = self.now();
        if let Some(r) = &mut self.replay {
            r.speed = speed;
            r.wait(now);
        }
    }

    /// The page opened on a replay left playing: its next step is a whole one from now.
    pub(super) fn plays_on(&mut self) {
        let now = self.now();
        if let Some(r) = &mut self.replay {
            r.wait(now);
        }
    }

    /// When the replay's next step is, on the wall's clock.
    pub(super) fn replay_due(&self) -> Option<i64> {
        self.replay.as_ref()?.due
    }

    /// `tick()`: the step that is due. Whether anything changed.
    pub(super) fn replay_tick(&mut self, now: i64) -> bool {
        let Some(r) = self.replay.as_ref().filter(|r| r.due.is_some_and(|due| due <= now)) else { return false };
        let (was, on) = (r.at, r.playing > 0);
        self.stand(|r| Self::stop(r, ReplayUnit::Group, on));
        if let Some(r) = &mut self.replay {
            // At the end it is playing toward, it stops.
            if r.at == was {
                r.playing = 0;
            }
            r.wait(now);
        }
        true
    }

    /// `cameElsewhere(id, text)`: the replay `id` as another device saved it, about to be put in its file: on the table from now on where
    /// it is open there, so that the next step or note goes into it. False while the table holds an edit the disk refused, and where
    /// what came does not play here.
    pub(crate) fn replay_came(&mut self, id: &str, text: &str) -> bool {
        // One whose last edit is in no file yet: what came waits beside it.
        if self.unwritten.iter().any(|(of, _)| of == id) {
            return false;
        }
        let Some(r) = self.replay.as_mut().filter(|r| r.kept && r.id == id) else { return true };
        let Some(fresh) = DuelCodec::decode(text) else { return false };
        let at = r.at;
        if r.become_of(fresh, at).is_err() {
            return false;
        }
        self.turned();
        true
    }

    /// `edit(record, at)`: the replay is another now, written at once when it is in the library.
    fn edit(&mut self, record: DuelRecord, at: usize) -> bool {
        let Some(r) = &mut self.replay else { return false };
        if let Err(thrown) = r.become_of(record, at) {
            self.problem = Some(thrown.what.into());
            return false;
        }
        let (kept, id, record) = (r.kept, r.id.clone(), r.record.clone());
        self.turned();
        if kept {
            self.write_open(&id, &record);
        }
        true
    }

    /// `insert(actions, seat)`: a move made with a replay open goes into it where it stands.
    pub(super) fn insert(&mut self, app: &App, actions: &[DuelAction], seat: Option<i32>) -> bool {
        let Some(r) = &self.replay else { return false };
        let at = i32::try_from(r.at).unwrap_or(i32::MAX);
        let stamped: Vec<DuelAction> = (at..)
            .zip(actions)
            .map(|(k, a)| {
                DuelRandom::stamp(a, &mut DuelRandom::for_entry(r.record.header.seed, k.wrapping_add(STAMPS)))
            })
            .collect();
        let put = || -> Result<Result<DuelRecord, String>, Thrown> {
            if let Err(why) = rules::apply_all(&r.table.state, &stamped, seat)? {
                return Ok(Err(why));
            }
            replays::insert(&r.record, at, &stamped, seat, self.now(), Some(&self.provenance(app))).map(Ok)
        };
        match put() {
            Ok(Ok(record)) => {
                let to = r.at + stamped.len();
                self.edit(record, to)
            }
            Ok(Err(why)) => {
                self.problem = Some(why);
                false
            }
            Err(thrown) => {
                self.problem = Some(thrown.what.into());
                false
            }
        }
    }

    /// `deleteStep()`: the step just played, taken out.
    pub fn delete_step(&mut self) {
        let Some(r) = self.replay.as_ref().filter(|r| r.at > 0) else { return };
        let start = replays::previous(&r.record.entries, r.at, ReplayUnit::Group);
        self.edited(replays::delete_group(&r.record, r.at - 1), start);
    }

    /// `note(text)`: words written at this moment.
    pub fn annotate(&mut self, text: &str) {
        let Some(r) = self.replay.as_ref().filter(|_| !kotlin::is_blank(text)) else { return };
        let at = i32::try_from(r.at).unwrap_or(i32::MAX);
        self.edited(replays::annotate(&r.record, at, kotlin::trim(text), Some(self.bottom)), r.at + 1);
    }

    fn edited(&mut self, record: Result<DuelRecord, Thrown>, at: usize) {
        match record {
            Ok(record) => {
                self.edit(record, at);
            }
            Err(thrown) => self.problem = Some(thrown.what.into()),
        }
    }

    /// `branch()`: "what if": the duel as it stood here is the duel in play, to play on from.
    pub fn branch(&mut self, app: &App) {
        let Some(r) = &self.replay else { return };
        if self.net.guest() {
            self.problem = Some(OTHERS.into());
            return;
        }
        let (id, record, at) = (r.id.clone(), r.record.clone(), r.at);
        self.what_if(app, id, record, at);
    }

    /// The what if of `record`, the replay called `id`, from moment `from` of it.
    fn what_if(&mut self, app: &App, id: String, record: Rc<DuelRecord>, from: usize) {
        let at = i32::try_from(from).unwrap_or(i32::MAX);
        match replays::branch(&record, at) {
            Ok(mut game) => {
                if !self.makes_way(app, InItsPlace::WhatIf(id.clone(), record, from)) {
                    return;
                }
                // When it was made, which tells it from another what if of the same moment, and from its deal.
                let dealt = game.entries.first().map_or(game.header.created, |e| e.at);
                game.header.created = self.now().max(dealt.saturating_add(1));
                // Whoever plays on from a replay is by themselves.
                game.header.shared = false;
                self.attacking = None;
                self.origin = Some((id, at));
                self.replay = None;
                // Another duel than the one Ai was reading: its side of the log begins again, and reads this one whole.
                self.other_duel(false);
                self.new_topic();
                self.changed(game);
                self.dealt();
                self.clear_selection();
                self.warn_unkept();
                self.save();
            }
            Err(thrown) => self.problem = Some(thrown.what.into()),
        }
    }

    /// The replay on the table written. One the disk refused is held until it can be (B1811).
    fn write_open(&mut self, id: &str, record: &DuelRecord) {
        self.unwritten.retain(|(of, _)| of != id);
        if !self.write_replay(id, record) {
            self.unwritten.push((id.to_string(), record.clone()));
        }
        self.writes_the_rest();
    }

    /// Every edit of a kept replay that was refused, tried again, and nobody told where it still is. Whether all are written.
    pub(super) fn writes_the_rest(&mut self) -> bool {
        let owed = std::mem::take(&mut self.unwritten);
        let refused = |(id, record): &(String, DuelRecord)| {
            DuelCodec::encode(record).is_ok_and(|text| self.writes_the_replay(id, &text).is_err())
        };
        let left: Vec<_> = owed.into_iter().filter(refused).collect();
        self.unwritten = left;
        self.unwritten.is_empty()
    }

    pub(super) fn write_replay(&mut self, id: &str, record: &DuelRecord) -> bool {
        let text = DuelCodec::encode(record).map_err(|_| "its log does not write".to_string());
        let written = text.and_then(|text| self.writes_the_replay(id, &text));
        if let Err(why) = &written {
            self.unsaid.push(format!("The replay could not be kept: {why}"));
        }
        written.is_ok()
    }

    /// The replay `id` written as it is, and nobody told where it was not.
    pub(super) fn writes_the_replay(&self, id: &str, text: &str) -> Result<(), String> {
        self.store.write(&format!("{FOLDER}/{id}{ENDS}"), text)
    }

    /// The replay `id` as its file has it.
    pub(super) fn replay_s_text(&self, id: &str) -> Kept<String> {
        self.store.read(&format!("{FOLDER}/{id}{ENDS}"), |text| Some(text.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_profile::DataRoot;
    use std::time::{Duration, Instant};

    /// Another device's result that a sync puts here while the library is read, after its folder was looked at, is in it.
    #[test]
    fn what_a_sync_brings_while_the_library_is_read_is_in_it() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.create_dir("duel/records").expect("made");
        let write = |id: &str| {
            let one = format!(
                r#"{{"id":"{id}","duel":"{id}","ended":1,"seats":[{{"name":"Nia","player":"person"}},{{"name":"Rival"}}],"winner":0}}"#
            );
            root.write(&format!("duel/records/{id}.json"), one.as_bytes()).expect("written");
        };
        (0..=MANY).for_each(|n| write(&format!("own{n}")));
        let mut app = App::new(
            BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15"),
            Faces::new(),
        );
        app.folder = Some(root.clone());
        app.with(|duels: &mut Duels, app| {
            duels.open_library(&app.waker);
            assert!(duels.library.is_reading());
            let begun = Instant::now();
            while !app.waker.take() {
                assert!(begun.elapsed() < Duration::from_mins(1), "it is read");
                std::thread::yield_now();
            }
            write("theirs");
            duels.read_again(app);
            while duels.library.is_reading() {
                duels.hear_the_library();
            }
            let theirs = duels.results_read().iter().any(|r| r.id == "theirs");
            assert!(theirs, "{} results, and not that one", duels.results_read().len());
        });
    }
}
