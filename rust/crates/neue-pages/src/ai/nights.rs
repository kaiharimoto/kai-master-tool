//! Whether a night made Ai play better ([`nights`], [`night_rest`]): while nobody uses the app and the computer has room, the
//! search in use plays a deck with the lines its playbook held before against those it holds now, on the same hands, away from
//! the window and with no model. One deck at a time, a round of all of them no oftener than an hour.
//!
//! - **A deal is kept as it is played**, so whatever ends the app or takes the computer costs one deal at most, and the run goes on
//!   from there.
//! - **It waits for the person**: it is begun after ten minutes without a hand on the app, never beside work of Ai's or the
//!   app's own, and stands still while another program is at something heavy. A hand on the app lets the game being played end, and
//!   no other is begun until ten such minutes are gone by again.
//! - **It is Ai's**: with Ai off none is begun, and one under way ends at its next step.
//! - A file of it that does not read is left as it is, and nothing is played for that deck.
//!
//! What it leaves is `ai/brain/<deck>/nights.json`, on this device alone; the morning's words and the games to learn from are
//! read there ([`Night`]).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::matches::series::match_series::{self, Rig, SeriesDeck, Stopped};
use neue_core::duel::matches::series::night_rest::{LOOK_MS, Rest};
use neue_core::duel::matches::series::nights::{self, Asks, Knowledge, Night, NightLine, Nights, Seats, Switch};
use neue_core::duel::search::playbook_order::LineHint;
use neue_core::duel::search::seat_door::DoorPlayer;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::sha1;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_profile::DataRoot;

use super::memory::{on_disk, place, to_disk};
use super::playbook_series::{Input, Sits, hints, sat, searcher};
use super::trust;
use crate::effects;
use crate::shell::{App, BookLock, Held, Loads};
use crate::webs::Webs;
use crate::work::{Asked, Came, Tell, Work};

const STOP: &str = "ai:nights:stop";
const SWITCH: &str = "ai:nights:on";
/// How long between two rounds of the decks.
const ROUND_MS: i64 = 60 * 60_000;
/// How often a night that rests looks whether the person has gone, or it was stopped.
const REST: Duration = Duration::from_millis(250);
/// Places it lost at that are named.
const NAMED: usize = 3;

const UNREAD: &str =
    "This deck's nights are there and could not be read, so they are left as they are and nothing is played.";
const NO_SWITCH: &str = "Whether to play here is kept in a file that could not be read, so nothing is played.";

/// What a run's thread tells.
enum Told {
    /// So many deals of so many are played.
    Dealt(usize, usize),
    /// It stands still for another program, or goes on.
    Waits(bool),
    /// It stands still for the person, or goes on.
    Rests(bool),
    Judged,
    Broke(String),
}

/// A run under way.
struct Running {
    deck: String,
    name: String,
    /// None until it has a deal to play: most decks have none.
    done: Option<(usize, usize)>,
    waits: bool,
    rests: bool,
    /// Somebody is at the app: no game is begun.
    there: Arc<AtomicBool>,
    work: Work<Told>,
}

/// What the section says of the deck on the builder.
struct Shown {
    deck: String,
    kept: Result<Option<Nights>, String>,
}

/// The nights, over the app's life.
#[derive(Default)]
pub struct NightRuns {
    /// The decks this round has still to look at.
    left: VecDeque<String>,
    /// When the round was begun.
    round: Option<i64>,
    runs: Option<Running>,
    shown: Option<Shown>,
    /// Whether the section is on show: what comes of a run is drawn there and nowhere else.
    seen: bool,
    /// Why the last run broke off, if it did.
    broke: Option<String>,
    /// The switch as it was last read; none where it does not read.
    on: Option<bool>,
}

impl Held for NightRuns {
    fn make(_: &App) -> Self {
        NightRuns { on: Some(true), ..NightRuns::default() }
    }
}

impl NightRuns {
    /// Whether a deck is being looked at, or played.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.runs.is_some()
    }

    /// When it last began to go round the decks, on the window's clock.
    #[must_use]
    pub fn round(&self) -> Option<i64> {
        self.round
    }
}

/// The switch as it is kept.
fn switched(app: &App) -> Option<bool> {
    let Some(root) = &app.folder else { return Some(false) };
    let text = on_disk(root, nights::SWITCH).ok()?;
    Switch::read(text.as_deref()).map(|switch| switch.on)
}

/// A deck's nights as they are kept; why they are not to be written over.
fn kept(root: &DataRoot, deck: &str) -> Result<Option<Nights>, String> {
    let text = on_disk(root, &nights::path(deck)).map_err(|_| UNREAD.to_string())?;
    text.map(|text| nights::read(&text).ok_or_else(|| UNREAD.to_string())).transpose()
}

/// A minute gone by: `idle` while nobody has used the app for some time, `busy` while something of the app's own is at work, or
/// of Ai's. A run begins, or the next deck's, or one steps aside.
pub fn minute(app: &mut App, idle: bool, busy: bool, now: i64) {
    let Some(loads) = app.load.clone().filter(|_| !app.guest) else { return };
    let on = app.settings().ai.enabled;
    if let Some(runs) = app.held::<NightRuns>().and_then(|n| n.runs.as_ref()) {
        runs.there.store(!idle, Ordering::Relaxed);
        // What is played beside may be the very night that is to be weighed.
        if busy || !on {
            steps_aside(app);
        }
        return;
    }
    if !on || !idle || busy || app.folder.is_none() || switched(app) != Some(true) {
        return;
    }
    if let Some(deck) = next(app, now) {
        begins(app, &deck, loads);
    }
}

/// A hand on the app, or somebody back at it: the game being played ends, and no other is begun until [`minute`] says that nobody is
/// there.
pub fn somebody(app: &App) {
    if let Some(runs) = app.held::<NightRuns>().and_then(|n| n.runs.as_ref()) {
        runs.there.store(true, Ordering::Relaxed);
    }
}

/// Whether a night is being played: a look at a deck that has nothing new is over at once, and is none.
pub(super) fn plays(app: &App) -> bool {
    app.held::<NightRuns>().and_then(|n| n.runs.as_ref()).is_some_and(|runs| runs.done.is_some())
}

/// Ai was turned off: the night ends with it, and goes on from the deals it kept once Ai is on again.
pub(super) fn off(app: &mut App) {
    if app.held::<NightRuns>().is_some() {
        steps_aside(app);
    }
}

/// What is under way stopped, its deck the first the next time.
fn steps_aside(app: &mut App) {
    app.with(|n: &mut NightRuns, app| {
        let Some(runs) = n.runs.take() else { return };
        app.books.with(|| runs.work.stop());
        n.left.push_front(runs.deck);
    });
}

/// The next deck to look at: one with a playbook, in a web. None once a round has looked at each, until the hour is up.
fn next(app: &mut App, now: i64) -> Option<String> {
    let round = app.held::<NightRuns>().and_then(|n| n.round);
    if round.is_none_or(|at| now - at >= ROUND_MS) && app.held::<NightRuns>().is_none_or(|n| n.left.is_empty()) {
        let root = app.folder.clone()?;
        let decks = app.with(|webs: &mut Webs, app| {
            webs.follow(app);
            let all = webs.saved().iter().map(|d| d.entry.id.clone()).filter(|id| webs.library().holds(id));
            all.filter(|id| !root.is_none(&place(&playbook::path(id)))).collect::<VecDeque<_>>()
        });
        app.with(|n: &mut NightRuns, _| (n.left, n.round) = (decks, Some(now)));
    }
    app.with(|n: &mut NightRuns, _| n.left.pop_front())
}

fn begins(app: &mut App, deck: &str, loads: Loads) {
    // Gone since the round began, or out of its web.
    let Ok(input) = Input::of(app, deck) else { return };
    let (waker, books, version) = (app.waker.clone(), app.books.clone(), app.version.clone());
    let name = input.mine.name.clone();
    let there = Arc::new(AtomicBool::new(false));
    let sits_there = Arc::clone(&there);
    let work = Work::begin("a deck's night", waker, move |asked, tell| {
        let every = Duration::from_millis(LOOK_MS.unsigned_abs());
        let room = Desk { loads, books, version, there: sits_there, every };
        if let Err(why) = played(&input, asked, tell, &room, &sat) {
            tell.say(Told::Broke(why));
        }
    });
    let runs = work.ok().map(|work| Running {
        deck: deck.to_string(),
        name,
        done: None,
        waits: false,
        rests: false,
        there,
        work,
    });
    app.with(|n: &mut NightRuns, _| (n.runs, n.broke) = (runs, None));
}

/// What a run has of the computer it is played on.
struct Desk {
    loads: Loads,
    books: BookLock,
    /// The app's version: another may search otherwise under the same name, and no run is half of each.
    version: String,
    /// Whether somebody is at the app.
    there: Arc<AtomicBool>,
    /// How often the computer is looked at.
    every: Duration,
}

/// Looks at the computer while a deal is played, and stops the deal where another program needs it.
struct Breaks {
    asked: Asked,
    loads: Loads,
    there: Arc<AtomicBool>,
    every: Duration,
    next: Cell<Instant>,
    rest: RefCell<Rest>,
    /// The deal being played is cut: it stays so, whatever the computer does until the deal is let go of.
    cut: Cell<bool>,
}

impl Breaks {
    /// A look, where one is due. Whether it waits.
    fn waits(&self) -> bool {
        let now = Instant::now();
        if now < self.next.get() {
            return self.rest.borrow().waits();
        }
        self.next.set(now + self.every);
        let load = (self.loads)();
        let mut rest = self.rest.borrow_mut();
        // What cannot be read is taken for heavy: it is the person's computer.
        match load {
            Some(load) => rest.looks(load),
            None => rest.unread(),
        }
    }

    fn cuts(&self) -> bool {
        if self.asked.stopped() || self.waits() {
            self.cut.set(true);
        }
        self.cut.get()
    }

    /// Before a game is begun: waits as long as somebody is at the app, with the games of its deal that were played.
    fn rests(&self, tell: &Tell<Told>) {
        let there = || self.there.load(Ordering::Relaxed) && !self.asked.stopped();
        if !there() {
            return;
        }
        tell.say(Told::Rests(true));
        while there() {
            std::thread::sleep(self.every.min(REST));
        }
        tell.say(Told::Rests(false));
    }

    /// Waits until the computer has room. Whether it has, and nobody stopped it.
    fn has_room(&self, tell: &Tell<Told>) -> bool {
        self.cut.set(false);
        if !self.waits() {
            return !self.asked.stopped();
        }
        tell.say(Told::Waits(true));
        while self.waits() && !self.asked.stopped() {
            std::thread::sleep(self.every);
        }
        tell.say(Told::Waits(false));
        !self.asked.stopped()
    }
}

/// What the search can read of the playbook as it stands.
fn known(input: &Input, kit: &GoldfishKit, pool: &CardIndex) -> Knowledge {
    let entries = input.book.iter().flat_map(|book| &book.entries);
    let lines = entries.flat_map(|e| {
        let one = Playbook { entries: vec![e.clone()], ..Playbook::new(&input.deck) };
        let line = |h: LineHint| NightLine { id: e.id.clone(), title: e.title.clone(), needs: h.needs, cards: h.cards };
        hints(&one, kit, pool).into_iter().map(line).collect::<Vec<_>>()
    });
    Knowledge { print: input.print(pool), at: (input.clock)(), lines: lines.collect() }
}

/// A deck of the field told from another version of it: its cards by copy, and what it sides against this deck.
fn print_of(deck: &SeriesDeck) -> String {
    let of = [&deck.deck.main, &deck.deck.extra, &deck.deck.side];
    let sided = [&deck.first, &deck.second].into_iter().flat_map(|plan| [&plan.out, &plan.into]);
    let words = |ids: &Vec<CardId>| ids.iter().map(|c| c.0.to_string()).collect::<Vec<_>>().join(",");
    sha1::of(of.into_iter().chain(sided).map(words).collect::<Vec<_>>().join("|").into_bytes())
}

/// `nights` written, unless the run was let go of: a deck deleted meanwhile lets go of it first, under the same lock, and nothing of it is
/// begun again.
fn keeps(root: &DataRoot, nights: &Nights, asked: &Asked, books: &BookLock) -> Result<(), String> {
    books.with(|| {
        if asked.stopped() {
            return Ok(());
        }
        to_disk(root, &nights::path(&nights.deck), &nights::write(nights))
    })
}

/// How a run is played, by which one put aside is told from another: the search, the app's version, and the effects of every card in
/// it as they are written now.
fn played_by(input: &Input, version: &str, kit: &GoldfishKit) -> String {
    let decks = std::iter::once(&input.mine).chain(input.field.iter().map(|o| &o.deck));
    let cards: Vec<i32> =
        decks.flat_map(|d| [&d.deck.main, &d.deck.extra, &d.deck.side].into_iter().flatten()).map(|c| c.0).collect();
    format!("{} {version} {}", input.version.name(), kit.library(&cards))
}

/// The deck's night: what is known now taken in, and where that is something new to the search, every deal that is left played, and
/// judged after the last.
fn played(input: &Input, asked: &Asked, tell: &Tell<Told>, desk: &Desk, sits: &Sits) -> Result<(), String> {
    let root = input.root.as_ref().ok_or("There is no folder to keep it in.")?;
    let was = kept(root, &input.deck)?;
    let (kit, pool) = (effects::kit(Some(root), &input.cards), Arc::clone(&input.cards));
    let now = known(input, &kit, &pool);
    let mut nights = was.clone().unwrap_or_else(|| Nights { deck: input.deck.clone(), ..Nights::default() });
    let writes = |nights: &Nights| keeps(root, nights, asked, &desk.books);
    if nights.takes(&now) != Asks::Night {
        return if was.as_ref() == Some(&nights) { Ok(()) } else { writes(&nights) };
    }
    let prints: Vec<String> = input.field.iter().map(|o| print_of(&o.deck)).collect();
    let search = played_by(input, &desk.version, &kit);
    if nights.declares(&now, &search, &input.field, &prints).is_none() {
        return Ok(());
    }
    writes(&nights)?;
    let is_extra = |c: CardId| pool.by_id(c).is_some_and(Card::is_extra_deck);
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: match_series::TURNS };
    let breaks = Rc::new(Breaks {
        asked: asked.clone(),
        loads: Arc::clone(&desk.loads),
        there: Arc::clone(&desk.there),
        every: desk.every,
        next: Cell::new(Instant::now()),
        rest: RefCell::default(),
        cut: Cell::new(false),
    });
    let stopped: Stopped = {
        let breaks = Rc::clone(&breaks);
        Rc::new(move || breaks.cuts())
    };
    // The deck's own player sits down first at every game.
    let own = |against: &Deck| -> Box<dyn DoorPlayer> {
        breaks.rests(tell);
        sits(searcher(against, &input.version, &stopped).reading_lines())
    };
    let field = |against: &Deck| -> Box<dyn DoorPlayer> { sits(searcher(against, &input.version, &stopped)) };
    let seats = Seats { own: &own, field: &field };
    loop {
        let Some(run) = nights.running.as_mut() else { return Ok(()) };
        let (done, of) = run.done();
        tell.say(Told::Dealt(done, of));
        if done == of {
            break;
        }
        if !breaks.has_room(tell) {
            return Ok(());
        }
        let dealt = nights::plays(run, &input.mine, &input.field, &rig, &seats, &stopped);
        if dealt.map_err(|thrown| thrown.what.to_string())? {
            writes(&nights)?;
        }
    }
    if nights.judges((input.clock)()).is_some() {
        writes(&nights)?;
        tell.say(Told::Judged);
    }
    Ok(())
}

/// A deck deleted: its run is let go of before anything of it goes, and writes nothing after.
pub(crate) fn deck_gone(app: &mut App, id: &str) {
    if app.held::<NightRuns>().is_none() {
        return;
    }
    app.with(|n: &mut NightRuns, app| {
        n.left.retain(|deck| deck != id);
        if let Some(runs) = n.runs.take_if(|r| r.deck == id) {
            app.books.with(|| runs.work.stop());
        }
        if n.shown.as_ref().is_some_and(|s| s.deck == id) {
            n.shown = None;
        }
    });
}

/// Everything forgotten: nothing more is written, whichever deck it is of. What the switch said, to be said again once Ai's
/// folders are empty: that was no memory of Ai's.
pub(super) fn forgotten(app: &mut App) -> Option<Switch> {
    app.with(|n: &mut NightRuns, app| {
        if let Some(runs) = &n.runs {
            app.books.with(|| runs.work.stop());
        }
        *n = NightRuns { on: n.on, seen: n.seen, ..NightRuns::default() };
    });
    // One that does not read said something too, and most likely this.
    (switched(app) != Some(true)).then_some(Switch { on: false })
}

/// The section opened on the deck in the builder.
pub(super) fn load(app: &mut App) {
    let shown = app.builder.deck_id.clone().zip(app.folder.clone()).map(|(deck, root)| {
        let kept = kept(&root, &deck);
        Shown { deck, kept }
    });
    let on = switched(app);
    app.with(|n: &mut NightRuns, _| (n.shown, n.on, n.seen) = (shown, on, true));
}

/// The section put away.
pub(super) fn leaves(app: &mut App) {
    app.with(|n: &mut NightRuns, _| (n.shown, n.seen) = (None, false));
}

/// What came of it since the last tick. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    if app.held::<NightRuns>().is_none_or(|n| n.runs.is_none()) {
        return false;
    }
    let (any, judged, seen) = app.with(|n: &mut NightRuns, _| {
        let (mut any, mut judged) = (false, false);
        while let Some(came) = n.runs.as_ref().and_then(|r| r.work.next()) {
            let Some(runs) = n.runs.as_mut() else { break };
            match came {
                Came::Found(Told::Dealt(done, of)) => runs.done = Some((done, of)),
                Came::Found(Told::Waits(waits)) => runs.waits = waits,
                Came::Found(Told::Rests(rests)) => runs.rests = rests,
                Came::Found(Told::Judged) => judged = true,
                Came::Found(Told::Broke(why)) | Came::Died(why) => {
                    n.broke = Some(format!("The last one, of {}, stopped: {why}", runs.name));
                }
                Came::Over => n.runs = None,
            }
            any = true;
        }
        (any, judged, n.seen)
    });
    if judged && seen {
        load(app);
    }
    // Most of a night nobody looks: the window draws nothing for it then.
    any && seen
}

/// The switch turned over, and a run ended where it now says no.
fn switches(app: &mut App) {
    let on = switched(app) != Some(true);
    let set = app.folder.as_ref().map(|root| to_disk(root, nights::SWITCH, &Switch { on }.write()));
    if let Some(Err(why)) = set {
        app.note(format!("That could not be kept: {why}"));
    } else if !on {
        steps_aside(app);
    }
    load(app);
}

/// What a press of the section's does; whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        // What it was at goes on another day, or as the next round comes to it.
        STOP => {
            steps_aside(app);
            app.with(|n: &mut NightRuns, _| n.left.clear());
        }
        SWITCH => switches(app),
        _ => return false,
    }
    true
}

/// What the section says.
pub(super) fn draw(kit: &Kit, app: &App) -> Vec<Node> {
    let said = |words: &str| kit.words(words, false, false);
    let quiet = |words: &str| kit.words(words, false, true);
    let name = app.assistant();
    let mut parts = Vec::new();
    let Some(n) = app.held::<NightRuns>() else { return parts };
    // While it rests it plays nothing, and the words under it say why.
    if let Some(runs) = n.runs.as_ref().filter(|runs| !runs.rests)
        && let Some((done, of)) = runs.done
    {
        parts.push(kit.working("Playing", Some(&format!("{}, {done} of {of} deals", runs.name))));
        if runs.waits {
            parts.push(quiet("Another program needs the computer: it goes on once that is over."));
        } else if runs.there.load(Ordering::Relaxed) {
            parts.push(quiet("It ends the game it is at, and begins no other while you are here."));
        }
        parts.push(kit.action("Stop", ActionStyle::default()).pressing(Press::new(STOP)));
    }
    parts.extend(n.broke.as_deref().map(said));
    match &n.shown {
        None => parts.push(quiet("Open a saved deck in the builder.")),
        Some(Shown { kept: Err(why), .. }) => parts.push(said(why)),
        Some(Shown { kept: Ok(kept), .. }) => match kept.as_ref().and_then(Nights::last) {
            Some(night) => {
                parts.push(said(&format!("{}. {}", trust::day(app, night.at), night.words(&|at| trust::day(app, at)))));
                parts.extend(lost(night).map(|words| quiet(&words)));
            }
            None => parts.push(quiet(&format!(
                "Nothing is weighed for this deck on this computer yet. It is once a night brings its playbook a line that a run proved, and the \
                 deck is in a web to play against. Until then {name} has shown no gain."
            ))),
        },
    }
    match n.on {
        None => parts.push(said(NO_SWITCH)),
        Some(on) => {
            let press = Press::labelled(SWITCH, "Play nights on this computer");
            let toggle = kit.toggle(on, "Play nights on this computer", false).pressing(press);
            let words =
                said("Play nights on this computer: no model is asked and nothing is spent.").weighted(1.0, true);
            parts.push(Node::row(kit.px(8.0), Bias::CENTER, vec![toggle, words]).with(Modifier::FillMaxWidth));
        }
    }
    parts.push(quiet(
        "While nobody uses the app, its own search plays the deck with the lines its playbook held before and with those it \
         holds now, on the same hands. It stands still while another program needs the computer. These games are never counted \
         as yours.",
    ));
    parts
}

/// Where a night lost most, in a line.
fn lost(night: &Night) -> Option<String> {
    let one = |l: &nights::NightLoss| {
        let turn = if l.first { "first" } else { "second" };
        format!("{} of {} going {turn} against {}", l.lost, l.of, l.name)
    };
    let all: Vec<String> = night.losses.iter().take(NAMED).map(one).collect();
    (!all.is_empty()).then(|| format!("Games it lost most: {}.", all.join(", ")))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use neue_core::duel::matches::series::night_rest::Load;
    use neue_core::duel::matches::series::player_series::Opponent;
    use neue_core::duel::search::search_player::SearchPlayer;

    use super::*;
    use crate::shell::Waker;

    fn card(n: i32) -> Card {
        Card {
            id: CardId(900_000_000 + n),
            name: format!("Made-up {n}"),
            type_name: "Normal Monster".into(),
            frame_type: "normal".into(),
            level: Some(4),
            atk: Some(1_000 + 100 * n),
            def: Some(1_000),
            ..Card::default()
        }
    }

    fn deck(id: &str, from: i32) -> SeriesDeck {
        let main = (0..40).map(|i| CardId(900_000_000 + from + i / 3)).collect();
        SeriesDeck { id: id.into(), name: id.into(), deck: Deck { main, ..Deck::default() }, ..SeriesDeck::default() }
    }

    fn input(root: &DataRoot, lines: &[i32]) -> Input {
        let line = |n: &i32| {
            format!(
                r#"{{"id":"p{n}","kind":"LINE","title":"Line {n}","needs":["Made-up {n}"],"steps":[{{"card":"Made-up {n}","action":"Normal Summon"}}],"check":{{"tool":"playbook_check","at":1}}}}"#
            )
        };
        let book = format!(r#"{{"deckId":"d","entries":[{}]}}"#, lines.iter().map(line).collect::<Vec<_>>().join(","));
        Input {
            deck: "d".into(),
            mine: deck("d", 1),
            field: vec![Opponent { deck: deck("o", 3), share: 1.0 }],
            names: Vec::new(),
            book: playbook::read(Some(&book), "d"),
            cards: Arc::new(CardIndex::build((1..=20).map(card).collect())),
            root: Some(root.clone()),
            version: neue_core::duel::search::search_version::v0(),
            clock: || 77,
        }
    }

    /// A run of `input` on a computer whose other programs take what `load` says, looked at every millisecond.
    /// `reads` is told of each player seated whether it reads the lines, and as the first game's two are, another program begins.
    fn runs(input: Input, load: &Arc<Mutex<f64>>, reads: &Arc<Mutex<Vec<bool>>>) -> Work<Told> {
        let heavy = Arc::clone(load);
        runs_until(input, load, reads, &Arc::default(), move |game| {
            if game == 1 {
                *heavy.lock().expect("a load") = 6.0;
            }
        })
    }

    /// The same, `begins` told which game it is as its two are seated, and nobody at the app but while `there`.
    fn runs_until(
        input: Input,
        load: &Arc<Mutex<f64>>,
        reads: &Arc<Mutex<Vec<bool>>>,
        there: &Arc<AtomicBool>,
        begins: impl Fn(usize) + Clone + Send + 'static,
    ) -> Work<Told> {
        let there = Arc::clone(there);
        let (load, reads) = (Arc::clone(load), Arc::clone(reads));
        let loads: Loads = Arc::new(move || Some(Load { others: *load.lock().expect("a load"), cores: 8 }));
        let work = Work::begin("a test", Waker::default(), move |asked, tell| {
            let every = Duration::from_millis(1);
            let room = Desk { loads, books: BookLock::default(), version: "1.0".into(), there, every };
            let sits = move |player: SearchPlayer| {
                let mut reads = reads.lock().expect("seated");
                reads.push(player.lines);
                if reads.len() % 2 == 0 {
                    begins(reads.len() / 2);
                }
                sat(player)
            };
            played(&input, asked, tell, &room, &sits).expect("played");
        });
        work.expect("begun")
    }

    /// The next that is no word of a deal played.
    fn beside(work: &Work<Told>, dealt: &mut usize) -> Came<Told> {
        loop {
            match work.wait() {
                Came::Found(Told::Dealt(done, _)) => *dealt = done,
                other => return other,
            }
        }
    }

    /// The one thing between a deal that has just ended and the folder of a deck deleted that moment.
    #[test]
    fn a_run_let_go_of_writes_nothing() {
        let folder = neue_profile::DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let nights = Nights { deck: "d".into(), ..Nights::default() };
        for stopped in [true, false] {
            let (root, nights) = (root.clone(), nights.clone());
            let work = Work::begin("a test", Waker::default(), move |asked, tell: &Tell<()>| {
                while stopped && !asked.stopped() {
                    std::thread::yield_now();
                }
                keeps(&root, &nights, asked, &BookLock::default()).expect("kept, or let be");
                tell.say(());
            });
            let work = work.expect("begun");
            if stopped {
                work.stop();
            }
            assert!(matches!(work.wait(), Came::Found(())));
            assert_eq!(kept(folder.root(), "d").expect("read").is_none(), stopped);
        }
    }

    /// Another version of the app, or an effect written or taken back meanwhile, plays otherwise.
    #[test]
    fn a_run_is_told_by_the_effects_it_is_played_with() {
        use neue_core::duel::effects::fx_ref;
        let folder = neue_profile::DataRoot::scratch().expect("a folder");
        let input = input(folder.root(), &[1]);
        let mine = neue_core::duel::search::ladder::bench::decks().remove(0);
        let main = mine.main.iter().map(|c| CardId(*c)).collect();
        let deck = Deck { main, ..Deck::default() };
        let input = Input { mine: SeriesDeck { deck, ..input.mine.clone() }, ..input };
        let cards = fx_ref::cards();
        let scripts: Vec<_> = cards.iter().filter_map(|c| fx_ref::script_of(c.id.0)).collect();
        let held = |s: &&neue_core::duel::effects::card_script::CardScript| s.card != mine.main[0];
        let fewer: Vec<_> = scripts.iter().filter(held).cloned().collect();
        let [all, less] = [&scripts, &fewer].map(|of| GoldfishKit::of(of, &cards));
        assert_ne!(played_by(&input, "1.0", &all), played_by(&input, "1.0", &less));
        assert_ne!(played_by(&input, "1.0", &all), played_by(&input, "1.1", &all));
    }

    /// While another program is at something heavy no deal is played, and the one it came in the middle of counts for nothing;
    /// the run goes on by itself once it is over.
    #[test]
    fn a_night_stands_still_while_another_program_needs_the_computer() {
        let folder = neue_profile::DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let (load, reads) = (Arc::new(Mutex::new(0.0)), Arc::default());
        let mut dealt = 0;
        assert!(matches!(beside(&runs(input(&root, &[1]), &load, &reads), &mut dealt), Came::Over), "the first look");

        let work = runs(input(&root, &[1, 2]), &load, &reads);
        assert!(matches!(beside(&work, &mut dealt), Came::Found(Told::Waits(true))));
        let done = || kept(&root, "d").expect("read").expect("kept").running.expect("a run").done().0;
        assert_eq!(
            (dealt, done(), reads.lock().expect("seated").len()),
            (0, 0, 2),
            "the deal it came in the middle of"
        );
        assert!(work.within(Duration::from_millis(300)).is_none(), "it plays on");
        assert_eq!(done(), 0);
        *load.lock().expect("a load") = 0.0;
        assert!(matches!(beside(&work, &mut dealt), Came::Found(Told::Waits(false))));
        while dealt == 0 {
            assert!(matches!(work.wait(), Came::Found(Told::Dealt(n, _)) if { dealt = n; true }));
        }
        assert!(done() > 0);
        // The deck's own seat reads its lines in both, and the field's never does.
        work.stop();
        while !matches!(work.wait(), Came::Over) {}
        let reads = reads.lock().expect("seated");
        assert!(reads.len() > 3 && reads.chunks(2).all(|two| two == [true, false]), "{reads:?}");
    }

    /// Somebody at the app in the middle of a game: it is played to its end and no other is begun as long as they are there, and nothing
    /// that was played is played again.
    #[test]
    fn a_night_lets_a_game_end_and_begins_no_other_while_somebody_is_there() {
        let folder = neue_profile::DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let (load, reads, there) = (Arc::default(), Arc::default(), Arc::new(AtomicBool::new(false)));
        let mut dealt = 0;
        assert!(matches!(beside(&runs(input(&root, &[1]), &load, &reads), &mut dealt), Came::Over), "the first look");

        // Somebody comes in the middle of every game.
        let comes = Arc::clone(&there);
        let work =
            runs_until(input(&root, &[1, 2]), &load, &reads, &there, move |_| comes.store(true, Ordering::Relaxed));
        let begun = || reads.lock().expect("seated").len() / 2;
        let mut games = 0;
        while { matches!(beside(&work, &mut dealt), Came::Found(Told::Rests(true))) && dealt == 0 } {
            games += 1;
            assert_eq!(begun(), games, "a game was played, and one alone");
            if games == 1 {
                assert!(work.within(Duration::from_millis(300)).is_none(), "it plays on");
            }
            there.store(false, Ordering::Relaxed);
            assert!(matches!(beside(&work, &mut dealt), Came::Found(Told::Rests(false))));
        }
        let nights = kept(&root, "d").expect("read").expect("kept");
        let deal = nights.running.expect("a run").deals.remove(0);
        assert_eq!((dealt, begun()), (1, deal.before.len() + deal.after.len()), "none of them is played again");
        // Stopped, it ends though they are there still.
        work.stop();
        while !matches!(work.wait(), Came::Over) {}
    }
}
