//! The ladder (`Ladders.kt`, `TrustDialog.kt`'s `LadderSection`): the app's own players rated on the bench, no connection and
//! nothing spent. Its book is `duel/ladder.json` and the search's versions are `duel/search/value-<n>.json`, both the app's own
//! files, as they are in Kotlin.
//!
//! The games it owes are played on a thread of its own, one at a time, each kept as it ends, so a run stopped goes on where it
//! stood. A candidate's verdict is written into its file once all its deals are played, and the newest that passed is the
//! search in use, which everybody who plays with it reads from the files.

use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use neue_core::ai::eval::puzzle_table;
use neue_core::ai::eval::puzzles;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::ladder::{
    self as ladder_of, COUNT, FAST, GREEDY, LadderBook, LadderMatch, LadderQuestion, LadderRoster, V1_FAST, fast,
};
use neue_core::duel::search::ladder::ladder_ratings::{self, BASE, LadderRating, LadderReading, LadderVerdict};
use neue_core::duel::search::ladder::ladder_run::{self, Playing};
use neue_core::duel::search::ladder::ladder_words;
use neue_core::duel::search::search_version::{self, SearchVersion};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::scores;
use crate::library;
use crate::pages::duel::store::{Kept, Store};
use crate::shell::{App, Held};
use crate::work::{Asked, Came, Tell, Work};

const PLAY: &str = "ai:ladder:play";
const TUNE: &str = "ai:ladder:tune";
const STOP: &str = "ai:ladder:stop";

/// How many of the newest candidates are shown whole (`SHOWN_CANDIDATES`).
const NEWEST: usize = 3;
/// A book that is there and cannot be read is not an empty one: nothing is played until it can be.
const UNREAD: &str = "The ladder's games are there but could not be read just now, so nothing was played and they are as \
                      they were. Try again in a moment.";

/// The ladder read: its ratings and verdicts, and the players it was read for.
pub(crate) struct Look {
    pub reading: LadderReading,
    pub roster: LadderRoster,
}

/// What a run tells as it goes.
enum Told {
    /// So many games played in it, of so many, and the one that is next.
    Next(usize, usize, String),
    /// The ladder as it now stands.
    Reads(Box<Look>),
    /// Why it stopped before its end, or did not begin.
    Stopped(String),
}

/// What two threads may not do at once: play, and give a version its number.
#[derive(Default)]
struct Turns {
    plays: Mutex<()>,
    numbers: Mutex<()>,
}

fn held(turn: &Mutex<()>) -> MutexGuard<'_, ()> {
    turn.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A run under way (`progress`, `playing`, `tuning`).
struct Running {
    done: (usize, usize),
    playing: Option<String>,
    tuning: bool,
    work: Work<Told>,
}

/// The ladder, over the app's life (`Ladders`).
#[derive(Default)]
pub struct Ladders {
    look: Option<Look>,
    /// Being read, away from the window.
    reads: Option<Work<Told>>,
    running: Option<Running>,
    problem: Option<String>,
    turns: Arc<Turns>,
}

impl Held for Ladders {
    fn make(_: &App) -> Self {
        Ladders::default()
    }
}

impl Ladders {
    /// Whether it is being played.
    #[must_use]
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// `stop()`: the games kept so far stay, and the next run goes on from there.
    pub(super) fn stop(&mut self) {
        self.running = None;
    }

    fn read(&mut self, app: &App) {
        let runs = Runs { store: Store::new(app.folder.clone()), turns: Arc::clone(&self.turns), tuning: false };
        let work = Work::begin("the ladder", app.waker.clone(), move |_, tell| {
            if let Err(why) = runs.judges_what_was_left() {
                tell.say(Told::Stopped(why));
            }
            tell.say(Told::Reads(Box::new(kept(&runs.store))));
        });
        match work {
            Ok(work) => self.reads = Some(work),
            Err(why) => self.problem = Some(why),
        }
    }

    /// `run()` and `tune()`: every game the ladder owes, and tuning on the next step from the search in use, one after
    /// another, until each was tried.
    pub(super) fn start(&mut self, app: &App, tuning: bool) {
        if self.running() {
            return;
        }
        self.problem = None;
        let runs = Runs { store: Store::new(app.folder.clone()), turns: Arc::clone(&self.turns), tuning };
        let work = Work::begin("the ladder's games", app.waker.clone(), move |asked, tell| {
            if let Err(why) = runs.plays(asked, tell) {
                tell.say(Told::Stopped(why));
            }
        });
        match work {
            Ok(work) => self.running = Some(Running { done: (0, 0), playing: None, tuning, work }),
            Err(why) => self.problem = Some(stopped(&why)),
        }
    }

    fn hears(&mut self) -> bool {
        let mut any = false;
        while let Some(came) = self.reads.as_ref().and_then(Work::next) {
            any = true;
            match came {
                // A run reads it after each game, and knows more.
                Came::Found(Told::Reads(look)) if self.running.is_none() || self.look.is_none() => {
                    self.look = Some(*look);
                }
                Came::Found(Told::Stopped(why)) => self.problem = Some(why),
                Came::Found(Told::Reads(_) | Told::Next(..)) => {}
                Came::Died(why) => self.problem = Some(format!("The ladder could not be read: {why}")),
                Came::Over => self.reads = None,
            }
        }
        while let Some(came) = self.running.as_ref().and_then(|running| running.work.next()) {
            any = true;
            match came {
                Came::Found(Told::Next(done, of, words)) => {
                    if let Some(running) = &mut self.running {
                        (running.done, running.playing) = ((done, of), Some(words));
                    }
                }
                Came::Found(Told::Reads(look)) => self.look = Some(*look),
                Came::Found(Told::Stopped(why)) => self.problem = Some(why),
                Came::Died(why) => self.problem = Some(stopped(&why)),
                Came::Over => self.running = None,
            }
        }
        any
    }
}

/// `load()`: read the first time it is shown.
pub(super) fn load(app: &mut App) {
    app.with(|ladders: &mut Ladders, app| {
        if ladders.look.is_none() && ladders.reads.is_none() {
            ladders.read(app);
        }
    });
}

/// `current()`: the ladder as its files say now; one that cannot be read has nothing in it.
pub(crate) fn kept(store: &Store) -> Look {
    let book = match store.read(ladder_of::FILE, ladder_of::read) {
        Kept::Read(book) => book,
        Kept::None | Kept::Unread => LadderBook::default(),
    };
    look(&book, versions(store))
}

/// `propose(v)`: a version Ai proposes, kept as a file of its own: judged against the search in use once its deals are played,
/// and in use only if it passes.
pub(crate) fn keep(app: &mut App, version: SearchVersion) -> Result<SearchVersion, String> {
    let kept = app.with(|ladders: &mut Ladders, app| {
        let store = Store::new(app.folder.clone());
        let _turn = held(&ladders.turns.numbers);
        let all = versions(&store);
        let parent = Some(search_version::in_use(&all).n);
        let made = SearchVersion { n: search_version::next(&all), parent, at: library::now(), ..version };
        numbered(&store, made)
    })?;
    read_again(app);
    Ok(kept)
}

/// What only attacking solves of Test scores' puzzles.
pub(crate) fn puzzles_by_greedy() -> usize {
    puzzles::ALL.iter().filter(|puzzle| puzzle_table::greedy(puzzle).is_ok_and(|graded| graded.pass)).count()
}

/// What the app's own search solves of them, worked out once: seconds, so never on a frame. None when it was stopped.
pub(crate) fn puzzles_searched(stopped: impl Fn() -> bool) -> Option<usize> {
    static SEARCHED: OnceLock<usize> = OnceLock::new();
    if let Some(solved) = SEARCHED.get() {
        return Some(*solved);
    }
    let mut solved = 0;
    for puzzle in &puzzles::ALL {
        if stopped() {
            return None;
        }
        solved += usize::from(puzzle_table::searched(puzzle).is_ok_and(|graded| graded.pass));
    }
    Some(*SEARCHED.get_or_init(|| solved))
}

/// `reload()`: read again, where it was read, once a sync may have brought another device's games.
pub(crate) fn read_again(app: &mut App) {
    // Being read for the first time, it is read anew: that reading may have begun before they came.
    let wanted = |ladders: &Ladders| (ladders.look.is_some() || ladders.reads.is_some()) && !ladders.running();
    if app.held::<Ladders>().is_some_and(wanted) {
        app.with(|ladders: &mut Ladders, app| ladders.read(app));
    }
}

/// What came of it since the last tick. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    let waits = app.held::<Ladders>().is_some_and(|ladders| ladders.reads.is_some() || ladders.running());
    waits && app.with(|ladders: &mut Ladders, _| ladders.hears())
}

fn stopped(why: &str) -> String {
    format!("The ladder stopped: {why}")
}

fn look(book: &LadderBook, versions: Vec<SearchVersion>) -> Look {
    let roster = LadderRoster::new(versions);
    Look { reading: ladder_ratings::reading(book, &roster, &bench::print(&bench::kit())), roster }
}

fn file(n: i32) -> String {
    format!("{}/{}", search_version::FOLDER, search_version::file(n))
}

/// `readVersions()`: those built in, and the files that read.
pub(crate) fn versions(store: &Store) -> Vec<SearchVersion> {
    let files = store.list(search_version::FOLDER, ".json").into_iter().filter(|f| f.name.starts_with("value-"));
    let read = files.filter_map(|f| {
        match store.read(&format!("{}/{}", search_version::FOLDER, f.name), search_version::decode) {
            Kept::Read(version) => Some(version),
            Kept::None | Kept::Unread => None,
        }
    });
    search_version::all(&read.collect::<Vec<_>>())
}

/// A version kept under the first number no file has: one that could not be read is not on the list, and keeps its own.
fn numbered(store: &Store, version: SearchVersion) -> Result<SearchVersion, String> {
    let files = store.list(search_version::FOLDER, ".json");
    let mut n = version.n;
    while files.iter().any(|f| f.name == search_version::file(n)) {
        n += 1;
    }
    let version = SearchVersion { n, ..version };
    store.write(&file(n), &search_version::encode(&version)?)?;
    Ok(version)
}

/// A run, on its thread.
struct Runs {
    store: Store,
    turns: Arc<Turns>,
    tuning: bool,
}

impl Runs {
    /// The versions as they stand, with what `next` makes of them kept among them, if anything.
    fn with(&self, next: impl FnOnce(&[SearchVersion]) -> Option<SearchVersion>) -> Result<bool, String> {
        let _turn = held(&self.turns.numbers);
        let Some(made) = next(&versions(&self.store)) else { return Ok(false) };
        numbered(&self.store, made).map(|_| true).map_err(|why| stopped(&why))
    }

    fn plays(&self, asked: &Asked, tell: &Tell<Told>) -> Result<(), String> {
        // A run just stopped may still be at its last game.
        let _turn = held(&self.turns.plays);
        let mut book = match self.store.read(ladder_of::FILE, ladder_of::read) {
            Kept::Read(book) => book,
            Kept::None => LadderBook::default(),
            Kept::Unread => return Err(UNREAD.to_string()),
        };
        // The search in use with ties told apart by a key: judged like any candidate, once the person runs the ladder.
        self.with(|all| {
            let known = all.iter().any(|v| v.ties == search_version::CANONICAL);
            let next = search_version::next(all);
            (!known).then(|| search_version::canonical_ties(&search_version::in_use(all), next, library::now()))
        })?;
        let kit = bench::kit();
        let print = bench::print(&kit);
        self.judges(&book, &print)?;
        let stop = asked.clone();
        let stop: Rc<dyn Fn() -> bool> = Rc::new(move || stop.stopped());
        let mut played = 0;
        while !asked.stopped() {
            let owed = ladder_of::owed(&book, &LadderRoster::new(versions(&self.store)), &print);
            if owed.is_empty() {
                if self.tuning && self.with(|all| search_version::tuning_next(all, library::now()))? {
                    continue;
                }
                return Ok(());
            }
            let of = played + owed.len();
            for m in &owed {
                let roster = LadderRoster::new(versions(&self.store));
                tell.say(Told::Next(played, of, words(m, &roster)));
                let with = Playing { roster: &roster, kit: &kit, now: Rc::new(library::now), stop: stop.clone() };
                let game = ladder_run::play(m, &with).map_err(|thrown| stopped(thrown.what))?;
                let Some(game) = game.filter(|_| !asked.stopped()) else { return Ok(()) };
                book = book.with(game);
                self.store.insist(ladder_of::FILE, &ladder_of::encode(&book)).map_err(|why| stopped(&why))?;
                self.judges(&book, &print)?;
                played += 1;
                tell.say(Told::Reads(Box::new(look(&book, versions(&self.store)))));
            }
        }
        Ok(())
    }

    /// The app may have ended between a pair's last game and its verdict: no game is owed then, so no run would come to it.
    fn judges_what_was_left(&self) -> Result<(), String> {
        // A run just stopped may still be at its last game, and judges by itself.
        let Ok(_turn) = self.turns.plays.try_lock() else { return Ok(()) };
        match self.store.read(ladder_of::FILE, ladder_of::read) {
            Kept::Read(book) => self.judges(&book, &bench::print(&bench::kit())),
            Kept::None | Kept::Unread => Ok(()),
        }
    }

    /// Every candidate whose deals are all played and that has no verdict yet: judged, and the verdict kept in its file.
    fn judges(&self, book: &LadderBook, print: &str) -> Result<(), String> {
        for v in ladder_words::judge(book, &versions(&self.store), print, library::now()) {
            let text = search_version::encode(&v).map_err(String::from);
            text.and_then(|text| self.store.insist(&file(v.n), &text)).map_err(|why| stopped(&why))?;
        }
        // A verdict may have taken a version's place from it, and then what beat that one is asked anew.
        self.with(|all| search_version::asked_anew(all, library::now())).map(|_| ())
    }
}

fn words(m: &LadderMatch, roster: &LadderRoster) -> String {
    let name = |id: &String| roster.of(id).map_or_else(|| id.clone(), |p| p.name);
    format!("Seed {}: {} against {}", m.seed.n, name(&m.players[0]), name(&m.players[1]))
}

// ---- its section of Test scores ------------------------------------------------------------------------------------------

/// `1,042`.
fn elo(x: f64) -> String {
    let n = kotlin::round_to_long(x).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
    if n.abs() >= 1000 { format!("{},{:03}", n / 1000, n.abs() % 1000) } else { n.to_string() }
}

/// `id` as a version played at Fast.
fn is_version(id: &str) -> bool {
    let digits = id.strip_prefix("search-v").and_then(|rest| rest.strip_suffix("/field/fast"));
    digits.is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// What heads the section beside its title: Stop, Play, or Tune once nothing is owed.
pub(super) fn way(kit: &Kit, app: &App) -> Option<Node> {
    let ladders = app.held::<Ladders>()?;
    let (words, name) = match &ladders.look {
        _ if ladders.running() => ("Stop".to_string(), STOP),
        None => return None,
        Some(look) if look.reading.owed == 0 => ("Tune".to_string(), TUNE),
        Some(look) if look.reading.games == 0 => (format!("Play {} games", look.reading.owed), PLAY),
        Some(look) => (format!("Play {} more", look.reading.owed), PLAY),
    };
    Some(kit.action(&words, ActionStyle::default()).pressing(Press::new(name)))
}

/// What the section says: `greedy` and `searched` are what each solves of the `puzzles`.
pub(super) fn draw(kit: &Kit, app: &App, puzzles: usize, greedy: usize, searched: Option<usize>) -> Vec<Node> {
    let quiet = |words: &str| kit.words(words, false, true);
    let plain = |words: &str| kit.words(words, false, false);
    let ladders = app.held::<Ladders>();
    let look = ladders.and_then(|ladders| ladders.look.as_ref());
    let used = look.map_or(0, |look| look.roster.in_use_version().n);
    let mut parts = vec![
        plain(&format!(
            "No connection, nothing spent: every player plays the same {COUNT} deals from both seats, on three bench decks whose \
             every card is written. Each rating is an Elo against Greedy at 1,000 with its 95 % range; a game is counted effort, \
             never time, so it comes out the same on every device."
        )),
        plain(&format!(
            "The search in use is v{used}, at your table and in Ai vs Ai. A new version replaces it only when it beats it here: \
             Tune tries one weight at a time, up and down, each step a version the gate judges \u{2014} hours on the desk, and \
             stopped and taken up again as you like."
        )),
    ];
    if let Some(running) = ladders.and_then(|ladders| ladders.running.as_ref()) {
        let (done, of) = running.done;
        let playing = running.playing.as_ref().map(|words| format!(" \u{b7} {words}")).unwrap_or_default();
        let words = if running.tuning { "Tuning \u{b7} Playing" } else { "Playing" };
        parts.push(kit.working(words, Some(&format!("{} of {of}{playing}", done + 1))));
    }
    parts.extend(ladders.and_then(|ladders| ladders.problem.as_deref()).map(plain));
    match look {
        None => parts.push(quiet("Reading the ladder\u{2026}")),
        Some(look) if look.reading.ratings.is_empty() && look.reading.older > 0 => parts.push(quiet(&format!(
            "{} kept from before the rules or the bench were changed, and no longer counted: what the ladder asks is asked \
             again. A run stopped goes on where it stood.",
            counted(look.reading.older)
        ))),
        Some(look) if look.reading.ratings.is_empty() => parts.push(quiet(
            "Nothing played yet. A game takes seconds on the desk, longer on a phone; a run stopped goes on where it stood.",
        )),
        Some(look) => parts.extend(standings(kit, look, app.builder.form.phone())),
    }
    let searched = searched.map(|n| format!(" and the search {n}")).unwrap_or_default();
    parts.push(quiet(&format!(
        "A second number, never in the Elo: on the {puzzles} puzzles, Greedy (only attacking) solves {greedy}{searched}."
    )));
    parts
}

fn counted(games: i32) -> String {
    if games == 1 { "1 game is".to_string() } else { format!("{games} games are") }
}

/// The players, the verdicts and what they were counted from. Tuning makes many versions: the players that never change, the
/// one in use and the newest few are shown, and the rest are counted.
fn standings(kit: &Kit, look: &Look, phone: bool) -> Vec<Node> {
    let (r, roster) = (&look.reading, &look.roster);
    let made: Vec<String> = roster.candidates().iter().filter(|v| v.n >= 2).map(|v| fast(v.n)).collect();
    let newest = &made[made.len().saturating_sub(NEWEST)..];
    let used = roster.in_use();
    let keep = |id: &String| !is_version(id) || id == FAST || id == V1_FAST || *id == used || newest.contains(id);
    let (shown, hidden): (Vec<_>, Vec<_>) = r.ratings.iter().partition(|rating| keep(&rating.player));
    let mut parts = vec![rows(kit, &shown, roster, phone)];
    // They stand by their Elo, the best first.
    if let Some(best) = hidden.first() {
        parts.push(kit.words(
            &format!(
                "{} more versions tried; the best of them, {}, at {} ({}\u{2013}{}).",
                hidden.len(),
                named(roster, &best.player),
                elo(best.elo),
                elo(best.low),
                elo(best.high)
            ),
            false,
            true,
        ));
    }
    let (said, more): (Vec<_>, Vec<_>) = r.verdicts.iter().partition(|(q, _)| !q.gate || keep(&q.candidate));
    parts.extend(said.iter().map(|(q, v)| verdict(kit, q, v, roster)));
    if !more.is_empty() {
        let passed = more.iter().filter(|(_, v)| v.pass).count();
        parts.push(kit.words(&format!("{} more candidates judged: {passed} passed.", more.len()), false, true));
    }
    let older = if r.older > 0 { format!(" \u{b7} {} kept, not counted", r.older) } else { String::new() };
    let counted = format!(
        "{} games counted \u{b7} {} owed \u{b7} cards written {} %{older}",
        r.games,
        r.owed,
        (r.coverage * 100.0) as i32
    );
    parts.push(kit.label(&counted, true));
    parts
}

fn named(roster: &LadderRoster, id: &str) -> String {
    roster.of(id).map_or_else(|| id.to_string(), |p| p.name)
}

/// Each player's name, Elo, range and games, and its range on one line they all share (`LadderRows`).
fn rows(kit: &Kit, ratings: &[&LadderRating], roster: &LadderRoster, phone: bool) -> Node {
    let low = ratings.iter().map(|r| r.low).fold(BASE, f64::min) - 25.0;
    let high = ratings.iter().map(|r| r.high).fold(BASE, f64::max) + 25.0;
    let row = |r: &&LadderRating| {
        let bar = scores::range(kit, r, (low, high), (!phone).then_some(220.0));
        let mut head = vec![kit.words(&named(roster, &r.player), false, false).weighted(1.0, true)];
        let (beside, below) = if phone { (None, Some(bar)) } else { (Some(bar), None) };
        head.extend(beside);
        head.push(kit.words(&elo(r.elo), true, false));
        let about = if r.player == GREEDY {
            format!("the anchor \u{b7} {} games", r.games)
        } else {
            let share = kotlin::round_to_long(r.score * 100.0);
            format!("{}\u{2013}{} \u{b7} {} games \u{b7} {share} % of the points", elo(r.low), elo(r.high), r.games)
        };
        let head = Node::row(kit.px(12.0), Bias::CENTER, head).with(Modifier::FillMaxWidth);
        let parts = [Some(head), Some(kit.label(&about, true)), below].into_iter().flatten().collect();
        Node::column(kit.px(3.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    };
    Node::column(kit.px(10.0), Bias::START, ratings.iter().map(row).collect()).with(Modifier::FillMaxWidth)
}

/// One question answered in a line, and for a gate's own what it decides (`Verdict`).
fn verdict(kit: &Kit, q: &LadderQuestion, v: &LadderVerdict, roster: &LadderRoster) -> Node {
    let parent = named(roster, &q.parent);
    let parent = parent.split(" \u{b7}").next().unwrap_or_default();
    let decides = match (q.gate, v.pass) {
        (true, false) if roster.won_under_earlier_rules(&q.candidate) => ladder_words::EARLIER_RULES.to_string(),
        (false, _) => String::new(),
        (true, true) if roster.beat_one_that_fell(&q.candidate) => ladder_words::WHAT_IT_BEAT_FELL.to_string(),
        (true, true) => format!(" It replaces {parent}."),
        (true, false) => format!(" {parent} stays the search in use."),
    };
    let words = match v.words() {
        "clearly ahead" => "Clearly ahead",
        "not clear yet" => "Not clear yet",
        _ => "Too few deals",
    };
    let said = kit.words(&format!("{}: {}.{decides}", q.label, v.why), false, false);
    let row = Node::row(kit.px(10.0), Bias::CENTER, vec![kit.label(words, v.pass), said.weighted(1.0, true)]);
    row.with(Modifier::FillMaxWidth)
}

/// What a press of the section's does; whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        PLAY | TUNE => app.with(|ladders: &mut Ladders, app| ladders.start(app, name == TUNE)),
        STOP => app.with(|ladders: &mut Ladders, _| ladders.stop()),
        _ => return false,
    }
    true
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

    /// A version another device made, put here by a sync while the ladder is first read, is on it.
    #[test]
    fn what_a_sync_brings_while_the_ladder_is_first_read_is_on_it() {
        let dir = tempfile::tempdir().expect("a folder");
        let mut app = App::new(
            BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15"),
            Faces::new(),
        );
        app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        app.with(|ladders: &mut Ladders, app| ladders.read(app));
        let begun = Instant::now();
        while !app.waker.take() {
            assert!(begun.elapsed() < Duration::from_mins(1), "it is read");
            std::thread::yield_now();
        }
        let store = Store::new(app.folder.clone());
        let theirs = SearchVersion { n: 7, ..versions(&store).remove(0) };
        store.write(&file(7), &search_version::encode(&theirs).expect("written")).expect("written");
        read_again(&mut app);
        while app.held::<Ladders>().is_some_and(|ladders| ladders.reads.is_some()) {
            hear(&mut app);
        }
        let on = |ladders: &Ladders| ladders.look.as_ref().expect("read").roster.versions.iter().any(|v| v.n == 7);
        assert!(app.held::<Ladders>().is_some_and(on), "the version that came");
    }
}
