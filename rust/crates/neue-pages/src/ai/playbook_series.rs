//! Does the search play better reading the playbook (`PlaybookSeries.kt`, `TrustDialog.kt`'s `PlaybookSeriesSection`): the search
//! in use against itself reading the deck's checked lines as an order to try its moves in, on the same deals, against the
//! web's field. The person starts it, its plan and its time said first; it is judged once, when every deal is played, and
//! the verdict is this device's, in `ai/brain/<deck>/`.
//!
//! The seat at the table reads the lines only where a run passed on the deck as it is and the person then said so
//! ([`table_lines`]). A record that is there and cannot be read is left as it is, and nothing is played over it.
//!
//! Heavy Swarm plays one too, on deals it declared before ([`declared`]): its own plan for its own deck, never the person's
//! prepared one, and it ends with the switch.
//!
//! Not here: a run guessing their hands by a package of Ai's code, which no page of Kotlin's offers.

use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::evidence::ledger;
use neue_core::ai::playbook::line_hints;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::matches::series::match_series::{self, Rig, SeriesDeck, Stopped};
use neue_core::duel::matches::series::playbook_series_record::{self as record, PlaybookSeriesRecord};
use neue_core::duel::matches::series::player_series::{self, Opponent, Plan, SEEDS, Seats, Verdict};
use neue_core::duel::search::playbook_order::LineHint;
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::seat_door::DoorPlayer;
use neue_core::duel::search::worlds::Prior;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_profile::DataRoot;
use neue_store::decks;

use super::hands;
use super::memory::{on_disk, place, to_disk};
use crate::pages::duel::version_of;
use crate::shell::{App, Held, Note};
use crate::tools::learn;
use crate::webs::{self, Webs};
use crate::work::{Asked, Came, Tell, Work};
use crate::{effects, library};

const PREPARE: &str = "ai:series:prepare";
const START: &str = "ai:series:start";
const STOP: &str = "ai:series:stop";
const USE: &str = "ai:series:use";

/// `GAMES_A_MATCH` and `SECONDS_A_GAME`: by which its time is said.
const GAMES: f64 = 2.5;
const SECONDS: f64 = 7.0;
/// How long the note of a switch that went off stands, in milliseconds: there is a good deal to read.
const READ_IN: i64 = 20_000;
const UNREAD: &str =
    "This deck's last run is there and could not be read, so it is left as it is and nothing is played.";

const CHANGED: &str =
    "the deck, its web, its playbook or its last run changed since this was prepared. Prepare it again.";

/// What there is to say of the switch: whether it is offered, whether it is on, and why.
struct Offer {
    offered: bool,
    on: bool,
    why: String,
}

/// Seats a player as it is made, in the order they are.
pub(super) type Sits = dyn Fn(SearchPlayer) -> Box<dyn DoorPlayer>;

pub(super) fn sat(player: SearchPlayer) -> Box<dyn DoorPlayer> {
    Box::new(player)
}

/// What a thread of its own tells.
enum Told {
    Planned(Result<Plan, String>),
    /// One more deal played by both.
    Dealt,
    Over(Result<Option<(Verdict, String)>, String>),
    /// The decks whose switch a pass of earlier rules left on.
    Earlier(Vec<String>),
}

/// The series, over the app's life (`PlaybookSeries`).
#[derive(Default)]
pub struct PlaybookSeries {
    /// The deck all of this is of: another on the builder has a plan and a verdict of its own to make.
    deck: Option<String>,
    plan: Option<Plan>,
    /// Being planned, away from the window.
    plans: Option<Work<Told>>,
    /// Why there is no plan.
    said: Option<String>,
    played: usize,
    /// How many deals the run plays.
    deals: usize,
    /// The run is Heavy Swarm's.
    swarms: bool,
    runs: Option<Work<Told>>,
    verdict: Option<Verdict>,
    problem: Option<String>,
    offer: Option<Offer>,
    /// The records being looked through as the app opened.
    looks: Option<Work<Told>>,
    /// The decks whose switch goes off by the rules, until it is said.
    earlier: Vec<String>,
}

impl Held for PlaybookSeries {
    fn make(_: &App) -> Self {
        PlaybookSeries::default()
    }
}

/// What a run is made from, taken from the app.
#[derive(Clone)]
pub(super) struct Input {
    pub(super) deck: String,
    pub(super) mine: SeriesDeck,
    pub(super) field: Vec<Opponent>,
    pub(super) book: Option<Playbook>,
    pub(super) cards: Arc<CardIndex>,
    pub(super) root: Option<DataRoot>,
    pub(super) version: SearchVersion,
    pub(super) clock: fn() -> i64,
}

impl Input {
    /// `inputs(deck)` with `Series.field`: the deck as it stands and its web's other decks, each with its plans against it.
    pub(super) fn of(app: &mut App, deck: &str) -> Result<Input, String> {
        let taken = app.with(|webs: &mut Webs, app| {
            let stored = webs.deck(deck)?;
            let name = stored.entry.name.clone();
            let entries = webs.library().web_of(Some(deck)).map(|web| web.entries.clone()).unwrap_or_default();
            let field = entries.iter().filter(|e| !e.mine && e.deck_id != deck).filter_map(|e| {
                let theirs = webs.deck(&e.deck_id)?;
                let siding = webs::siding_of(app, theirs);
                let against = siding.against(Some(deck), Some(&name));
                let plan = |turn| against.map(|m| m.plan(turn).clone()).unwrap_or_default();
                let them = SeriesDeck {
                    id: e.deck_id.clone(),
                    name: theirs.entry.name.clone(),
                    deck: webs::deck_of(app, theirs).clone(),
                    first: plan(Turn::First),
                    second: plan(Turn::Second),
                };
                Some(Opponent { deck: them, share: f64::from(e.share.unwrap_or(1)).max(0.0) })
            });
            let none = SidePlan::default();
            let own = webs::deck_of(app, stored).clone();
            let mine =
                SeriesDeck { id: deck.to_string(), name: name.clone(), deck: own, first: none.clone(), second: none };
            Some((mine, field.collect()))
        });
        let (mine, field) = taken.ok_or("Open a saved deck in a web.")?;
        Ok(Input {
            deck: deck.to_string(),
            mine,
            field,
            book: learn::view(app, deck),
            cards: Arc::clone(&app.builder.cards),
            root: app.folder.clone(),
            version: version_of(app),
            clock: library::now,
        })
    }

    pub(super) fn print(&self, pool: &CardIndex) -> String {
        ledger::fingerprint(&self.mine.deck, Some(&|c| pool.by_id(c)))
    }

    fn lines(&self, kit: &GoldfishKit, pool: &CardIndex) -> Vec<LineHint> {
        self.book.as_ref().map(|book| hints(book, kit, pool)).unwrap_or_default()
    }

    /// `prepare(deck)`: what a run would play, or why there is none.
    fn planned(self) -> Result<Plan, String> {
        if self.field.is_empty() {
            return Err("The deck is in no web with other decks: the series plays against the web's field.".to_string());
        }
        let was = kept(self.root.as_ref(), &self.deck)?;
        let (kit, pool) = (effects::kit(self.root.as_ref(), &self.cards), Arc::clone(&self.cards));
        let lines = self.lines(&kit, &pool).len();
        if lines == 0 {
            return Err(
                "No line of this deck's playbook is checked yet: there is nothing to order the search by.".to_string()
            );
        }
        // The attempt this would be on the deck as it stands: the test's share is split among every run tried on it.
        let attempt = record::next(was.as_ref(), Some(&self.print(&pool)));
        let candidate = format!("the same search reading the deck's {lines} checked lines");
        player_series::plan(&self.field, SEEDS, attempt, &candidate).map_err(str::to_string)
    }

    /// Every deal played by both, and the verdict kept, with the version of the deck it is of; none for a run that was stopped.
    fn played(
        self,
        plan: &Plan,
        asked: &Asked,
        tell: &Tell<Told>,
        sits: &Sits,
    ) -> Result<Option<(Verdict, String)>, String> {
        let was = kept(self.root.as_ref(), &self.deck)?;
        let (kit, pool) = (effects::kit(self.root.as_ref(), &self.cards), Arc::clone(&self.cards));
        let lines = self.lines(&kit, &pool);
        let is_extra = |c: CardId| pool.by_id(c).is_some_and(Card::is_extra_deck);
        let rig = Rig { kit: &kit, is_extra: &is_extra, turns: match_series::TURNS };
        let stop = asked.clone();
        let stopped: Stopped = Rc::new(move || stop.stopped());
        let player = |against: &Deck| searcher(against, &self.version, &stopped);
        let as_it_is = |against: &Deck| -> Box<dyn DoorPlayer> { sits(player(against)) };
        let reads = |against: &Deck| -> Box<dyn DoorPlayer> { sits(player(against).reading_lines()) };
        let seats = Seats { base: &as_it_is, candidate: &reads, field: &as_it_is };
        let mut watch = |dealt: Option<&_>| {
            // A deal that was being played as it was stopped counts for nothing, as the run does.
            if dealt.is_some() && !asked.stopped() {
                tell.say(Told::Dealt);
            }
            asked.stopped()
        };
        let ran = player_series::run(plan, &self.mine, &self.field, &rig, &seats, &lines, &mut watch);
        let (_, verdict) = ran.map_err(|thrown| thrown.what.to_string())?;
        let Some(v) = verdict.filter(|_| !asked.stopped()) else { return Ok(None) };
        let print = self.print(&pool);
        let after = record::after(was.as_ref(), &self.deck, &print, v.pass, &v.words, (self.clock)());
        if let Some(root) = &self.root {
            to_disk(root, &record::path(&self.deck), &record::write(&after))?;
            let beside = record::path(&self.deck).replace(".json", ".txt");
            to_disk(root, &beside, &format!("{}\n{}\n", v.words, plan.words))?;
        }
        Ok(Some((v, print)))
    }
}

/// The app's own search across from `against`, whose list it knows, at the ladder's pace.
pub(super) fn searcher(against: &Deck, version: &SearchVersion, stopped: &Stopped) -> SearchPlayer {
    let main: Vec<i32> = against.main.iter().map(|c| c.0).collect();
    let prior = Rc::new(move |_: &_| Prior::Decklist { main: main.clone(), extra: Vec::new() });
    SearchPlayer::new(prior, Strength::Fast, Rc::clone(stopped), version.clone(), Box::new(|_, _| {}))
}

/// The checked lines of a playbook as the search reads them.
pub(super) fn hints(book: &Playbook, kit: &GoldfishKit, pool: &CardIndex) -> Vec<LineHint> {
    line_hints::of(book, &|name| pool.by_name(name).map(|c| c.id.0), &|c| kit.canonical(c), true)
}

/// `record(deck)`: the last run on this device, if there is one.
fn kept(root: Option<&DataRoot>, deck: &str) -> Result<Option<PlaybookSeriesRecord>, String> {
    let Some(root) = root else { return Ok(None) };
    let text = on_disk(root, &record::path(deck)).map_err(|_| UNREAD.to_string())?;
    text.map(|text| record::read(Some(&text)).ok_or_else(|| UNREAD.to_string())).transpose()
}

/// `printNow(deck)`: the version of the deck as it stands.
fn print_now(app: &App, deck: &str) -> Option<String> {
    let print = |deck: &Deck| ledger::fingerprint(deck, Some(&|c| app.builder.cards.by_id(c)));
    if app.builder.deck_id.as_deref() == Some(deck) {
        return Some(print(&app.builder.deck));
    }
    let kept = decks::by_id(app.library.as_deref()?, deck).ok()??;
    Some(print(&kept.entry.deck))
}

/// `atTable(deck)`: whether the table's search reads the lines now. A switch left on past its offer is turned off here; why.
fn at_table(app: &App, deck: &str) -> (bool, Option<String>) {
    let Ok(Some(r)) = kept(app.folder.as_ref(), deck) else { return (false, None) };
    let now = print_now(app, deck);
    let Some((off, why)) = r.withdrawn(now.as_deref()) else { return (r.used(now.as_deref()), None) };
    if let Some(root) = &app.folder {
        // Left on where it could not be written, it is as much out of use: the deck is another.
        let _ = to_disk(root, &record::path(deck), &record::write(&off));
    }
    (false, Some(why))
}

/// `tableLines(deck)`: the playbook the table's search seat for `deck` reads its checked lines from, none where it reads none;
/// and why the switch was just turned off, if it was.
pub(crate) fn table_lines(app: &App, deck: &str) -> (Option<Playbook>, Option<String>) {
    let (reads, why) = at_table(app, deck);
    (if reads { learn::view(app, deck) } else { None }, why)
}

/// The lines a table hands its search, of what [`table_lines`] gave.
pub(crate) fn read_by(book: &Playbook, kit: &GoldfishKit, pool: &CardIndex) -> Vec<LineHint> {
    hints(book, kit, pool)
}

impl PlaybookSeries {
    /// `running`.
    #[must_use]
    pub fn running(&self) -> bool {
        self.runs.is_some()
    }

    fn begins(&mut self, deals: usize) {
        (self.played, self.deals, self.verdict, self.problem) = (0, deals, None, None);
    }

    /// `stop()`: it is over once its last deal is let go of, and says so.
    fn stop(&self) {
        if let Some(runs) = &self.runs {
            runs.stop();
        }
    }

    fn hears(&mut self) -> bool {
        let mut any = false;
        while let Some(came) = self.plans.as_ref().and_then(Work::next) {
            any = true;
            // Its plan is all it says, and *Start* is there from then on: a press of it must not wait for the thread's end.
            self.plans = None;
            match came {
                Came::Found(Told::Planned(Ok(plan))) => self.plan = Some(plan),
                Came::Found(Told::Planned(Err(why))) | Came::Died(why) => self.said = Some(why),
                Came::Found(_) | Came::Over => {}
            }
        }
        while let Some(came) = self.looks.as_ref().and_then(Work::next) {
            match came {
                Came::Found(Told::Earlier(decks)) => self.earlier = decks,
                Came::Found(_) => {}
                // What was not found now is at the next start, and at the table before it.
                Came::Died(_) | Came::Over => self.looks = None,
            }
        }
        while let Some(came) = self.runs.as_ref().and_then(Work::next) {
            any = true;
            match came {
                Came::Found(Told::Dealt) => self.played += 1,
                Came::Found(Told::Over(Ok(Some((verdict, _))))) => self.verdict = Some(verdict),
                Came::Found(Told::Over(Ok(None))) => {
                    let words =
                        "Stopped before every deal was played: no verdict, and none is ever made from part of a run.";
                    self.problem = Some(words.to_string());
                }
                Came::Found(Told::Over(Err(why))) | Came::Died(why) => {
                    self.problem = Some(format!("The series stopped: {why}"));
                }
                Came::Found(Told::Planned(_) | Told::Earlier(_)) => {}
                Came::Over => (self.runs, self.swarms) = (None, false),
            }
        }
        any
    }
}

/// As the app opens: whether a pass of earlier rules left the switch of any deck on ([`says_what_went_off`]).
pub fn opened(app: &mut App) {
    let Some(root) = app.folder.clone() else { return };
    let work = Work::begin("the playbooks' runs", app.waker.clone(), move |_, tell| {
        let decks = root.list(&place("brain")).unwrap_or_default();
        let on = |deck: &String| matches!(kept(Some(&root), deck), Ok(Some(r)) if r.off_by_the_rules().is_some());
        tell.say(Told::Earlier(decks.into_iter().filter(on).collect()));
    });
    app.with(|series: &mut PlaybookSeries, _| series.looks = work.ok());
}

/// The switches a pass of earlier rules left on turned off, and said once, for somebody who never looks at the section: once no other
/// note stands, which may be of something that could not be saved.
fn says_what_went_off(app: &mut App) -> bool {
    let waits = app.held::<PlaybookSeries>().is_some_and(|series| !series.earlier.is_empty());
    if !waits || app.notes.said().is_some() || !app.notes.is_seen() {
        return false;
    }
    let decks = app.with(|series: &mut PlaybookSeries, _| std::mem::take(&mut series.earlier));
    let off = |deck: &String| {
        let root = app.folder.as_ref()?;
        let off = kept(Some(root), deck).ok()??.off_by_the_rules()?;
        to_disk(root, &record::path(deck), &record::write(&off)).ok()?;
        Some(decks::by_id(app.library.as_deref()?, deck).ok()??.entry.name)
    };
    let names: Vec<String> = decks.iter().filter_map(off).collect();
    let Some(words) = went_off(&names) else { return false };
    let mut note = Note::new(words).lasting(READ_IN);
    if app.settings().ai.enabled {
        note = note.with("Test scores", hands::open_scores);
    }
    app.notes.beside(note);
    offers(app);
    true
}

/// How many decks the note names.
const NAMED: usize = 3;

fn went_off(names: &[String]) -> Option<String> {
    let quoted: Vec<String> = names.iter().take(NAMED).map(|name| format!("\u{201c}{name}\u{201d}")).collect();
    let (of, run, deck) = match names.len() {
        0 => return None,
        1 => (quoted.join(""), "Its run was", "the deck"),
        n if n > NAMED => (format!("{} and {} more", quoted.join(", "), n - NAMED), "Their runs were", "each deck"),
        _ => (quoted.join(" and "), "Their runs were", "each deck"),
    };
    Some(format!(
        "\u{201c}Use it at the table\u{201d} is off for {of}. {run} judged by rules that were mended since, so it is asked \
         again: open {deck}, and prepare a run under Test scores."
    ))
}

/// A deck deleted: a run of it is let go of, and its verdict never written.
pub(crate) fn deck_gone(app: &mut App, id: &str) {
    if app.held::<PlaybookSeries>().is_some_and(|series| series.deck.as_deref() == Some(id)) {
        app.with(|series: &mut PlaybookSeries, _| *series = PlaybookSeries::default());
    }
}

/// The section opened on the deck in the builder: what was said of another goes, unless a run of it is still playing.
pub(super) fn load(app: &mut App) {
    let deck = app.builder.deck_id.clone();
    app.with(|series: &mut PlaybookSeries, _| {
        if series.deck != deck && !series.running() {
            *series = PlaybookSeries { deck, ..PlaybookSeries::default() };
        }
    });
    offers(app);
}

/// What the switch says now.
fn offers(app: &mut App) {
    let Some(deck) = app.builder.deck_id.clone() else { return };
    let offer = match kept(app.folder.as_ref(), &deck) {
        Err(why) => Some(Offer { offered: false, on: false, why }),
        // One that only counts another candidate's runs holds no verdict on the lines.
        Ok(r) => r.filter(PlaybookSeriesRecord::has_verdict).map(|r| {
            if let (_, Some(why)) = at_table(app, &deck) {
                return Offer { offered: false, on: false, why };
            }
            let (offered, why) = r.offer(print_now(app, &deck).as_deref());
            Offer { offered, on: r.in_use, why: why.to_string() }
        }),
    };
    app.with(|series: &mut PlaybookSeries, _| series.offer = offer);
}

/// What came of it since the last tick. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    let waits = |series: &PlaybookSeries| series.plans.is_some() || series.looks.is_some() || series.running();
    if !app.held::<PlaybookSeries>().is_some_and(waits) {
        return says_what_went_off(app);
    }
    let (any, ended) = app.with(|series: &mut PlaybookSeries, _| {
        let ran = series.running();
        (series.hears(), ran && !series.running())
    });
    if ended {
        // One of Heavy Swarm's may have been of another deck than the one on the builder.
        load(app);
    }
    any
}

fn begun(app: &mut App, runs: bool) {
    let Some(deck) = app.builder.deck_id.clone() else { return };
    let input = Input::of(app, &deck);
    app.with(|series: &mut PlaybookSeries, app| {
        if series.running() || series.plans.is_some() || series.deck.as_ref() != Some(&deck) {
            return;
        }
        let input = match input {
            Ok(input) => input,
            Err(why) if runs => return series.problem = Some(format!("The series stopped: {why}")),
            Err(why) => return series.said = Some(why),
        };
        let waker = app.waker.clone();
        if !runs {
            (series.said, series.problem) = (None, None);
            match Work::begin("a series planned", waker, move |_, tell| tell.say(Told::Planned(input.planned()))) {
                Ok(work) => series.plans = Some(work),
                Err(why) => series.said = Some(why),
            }
            return;
        }
        // A plan is of one attempt: its bar is spent as it is played, and the next is prepared again.
        let Some(plan) = series.plan.take() else { return };
        series.begins(plan.deals.len());
        let work = Work::begin("the playbook's series", waker, move |asked, tell| {
            let same = input.clone().planned().and_then(|now| if now == plan { Ok(()) } else { Err(CHANGED.into()) });
            tell.say(Told::Over(same.and_then(|()| input.played(&plan, asked, tell, &sat))));
        });
        match work {
            Ok(work) => series.runs = Some(work),
            Err(why) => series.problem = Some(format!("The series stopped: {why}")),
        }
    });
}

/// What a run Heavy Swarm declared came to, told once from the run's own thread: its verdict and the version of the deck it is
/// of, or none when it broke off.
pub type Hears = Box<dyn FnOnce(Option<(Verdict, String)>) + Send>;

/// Whoever waits for the end is told of it however the run ends.
struct Waits(Option<Hears>);

impl Waits {
    fn hears(&mut self, what: Option<(Verdict, String)>) {
        if let Some(hears) = self.0.take() {
            hears(what);
        }
    }
}

impl Drop for Waits {
    fn drop(&mut self) {
        self.hears(None);
    }
}

/// A run of a deck to be planned away from the window.
pub struct ToPlan(Input);

impl ToPlan {
    /// The deals a run of it would play now, by their seeds; none where there is nothing to play.
    #[must_use]
    pub fn seeds(self) -> Option<Vec<i64>> {
        Some(seeds(&self.0.planned().ok()?))
    }
}

fn seeds(plan: &Plan) -> Vec<i64> {
    plan.deals.iter().map(|deal| deal.seed).collect()
}

/// `planFor(deck)`: `deck` taken to be planned for Heavy Swarm; nothing on the page is touched.
pub fn to_plan(app: &mut App, deck: &str) -> Option<ToPlan> {
    Input::of(app, deck).ok().map(ToPlan)
}

/// `printNow(deck)`, for whoever declares a run.
#[must_use]
pub fn print_of(app: &App, deck: &str) -> Option<String> {
    print_now(app, deck)
}

/// Whether a run is playing, whoever began it.
#[must_use]
pub fn plays(app: &App) -> bool {
    app.held::<PlaybookSeries>().is_some_and(PlaybookSeries::running)
}

/// `startDeclared(deck, plan, done)`: exactly the deals of `declared` played, `hears` told what came of it. Why it did not
/// begin, or none. Where the deck, its web or its playbook give other deals by now, none is played.
pub fn declared(app: &mut App, deck: &str, declared: Vec<i64>, hears: Hears) -> Option<String> {
    let mut waits = Waits(Some(hears));
    if plays(app) {
        return Some("a series is already playing on this desk".to_string());
    }
    let input = match Input::of(app, deck) {
        Ok(input) => input,
        Err(why) => return Some(why),
    };
    app.with(|series: &mut PlaybookSeries, app| {
        if series.deck.as_deref() != Some(deck) {
            *series = PlaybookSeries { deck: Some(deck.to_string()), ..PlaybookSeries::default() };
        }
        series.begins(declared.len());
        let work = Work::begin("the playbook's series", app.waker.clone(), move |asked, tell| {
            let planned = input.clone().planned().and_then(|plan| {
                let same = seeds(&plan) == declared;
                same.then_some(plan).ok_or("the deals declared are not the ones there are now.".to_string())
            });
            let over = planned.and_then(|plan| input.played(&plan, asked, tell, &sat));
            waits.hears(over.as_ref().ok().cloned().flatten());
            tell.say(Told::Over(over));
        });
        match work {
            Ok(work) => {
                (series.runs, series.swarms) = (Some(work), true);
                None
            }
            Err(why) => Some(why),
        }
    })
}

/// `stopDeclared()`: Heavy Swarm was switched off. Its run stops and nothing of it is written; the person's own goes on.
pub fn stop_declared(app: &mut App) {
    if app.held::<PlaybookSeries>().is_some_and(|series| series.swarms) {
        app.with(|series: &mut PlaybookSeries, _| series.stop());
    }
}

/// `setUse(deck, on)`: set only where it is offered.
fn switch(app: &mut App) {
    let Some(deck) = app.builder.deck_id.clone() else { return };
    let now = print_now(app, &deck);
    let set = kept(app.folder.as_ref(), &deck).and_then(|r| {
        let r = r.ok_or("No run has been judged for this deck.")?;
        let on = !r.in_use;
        let (offered, why) = r.offer(now.as_deref());
        if on && !offered {
            return Err(why.to_string());
        }
        let root = app.folder.as_ref().ok_or("There is no folder to keep it in.")?;
        to_disk(root, &record::path(&deck), &record::write(&PlaybookSeriesRecord { in_use: on, ..r }))
    });
    app.with(|series: &mut PlaybookSeries, _| series.problem = set.err());
    offers(app);
}

/// The plan's time on this desk (`cost`).
fn time(plan: &Plan) -> String {
    let deals = plan.deals.len();
    let minutes = (deals as f64 * 2.0 * GAMES * SECONDS / 60.0).ceil();
    format!(
        "About {minutes} minutes on this desk ({deals} deals by both arms, about {GAMES} games a match at the ladder's pace on \
         Fast). No model is called and nothing is spent."
    )
}

/// What the section says.
pub(super) fn draw(kit: &Kit, app: &App) -> Vec<Node> {
    let said = |words: &str| kit.words(words, false, false);
    let quiet = |words: &str| kit.words(words, false, true);
    let way = |words: &str, name: &str| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
    let deck = app.builder.deck_id.as_ref();
    let series = app.held::<PlaybookSeries>();
    let mut parts = Vec::new();
    let of = series.and_then(|series| series.plan.as_ref());
    match (deck, series) {
        (_, Some(series)) if series.running() => {
            let done = format!("{} of {} deals", series.played, series.deals);
            parts.push(kit.working("Playing", Some(&done)));
            parts.push(way("Stop", STOP));
        }
        (None, _) | (_, None) => parts.push(quiet("Open a saved deck in the builder.")),
        (Some(_), Some(series)) => match of {
            Some(plan) => parts.extend([said(&plan.words), said(&time(plan)), way("Start", START)]),
            None if series.plans.is_some() => parts.push(quiet("Reading the deck, its web and its playbook\u{2026}")),
            None => {
                parts.extend(series.said.as_deref().map(said));
                parts.push(way("Prepare a run", PREPARE));
            }
        },
    }
    if let Some(series) = series {
        if let Some(verdict) = &series.verdict {
            let lead = if verdict.pass { "Passed" } else { "Not passed" };
            parts.push(said(&format!("{lead}: {}", verdict.words)));
        }
        parts.extend(series.problem.as_deref().map(said));
        match &series.offer {
            Some(offer) if deck.is_some() && !series.running() && offer.offered => {
                let press = Press::labelled(USE, "Use it at the table");
                let words =
                    format!("Use it at the table: Ai's search seat reads this deck's checked lines. {}", offer.why);
                let toggle = kit.toggle(offer.on, "Use it at the table", false).pressing(press);
                let row = Node::row(kit.px(8.0), Bias::CENTER, vec![toggle, said(&words).weighted(1.0, true)]);
                parts.push(row.with(Modifier::FillMaxWidth));
            }
            Some(offer) if deck.is_some() && !series.running() => parts.push(quiet(&offer.why)),
            _ => {}
        }
    }
    parts.push(quiet(
        "The only gate for the search reading your playbook: your deck, the web's field, the same deals both ways. Until a run \
         passes, and you say so, the seat at the table plays as it does now.",
    ));
    parts
}

/// What a press of the section's does; whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        PREPARE => begun(app, false),
        START => begun(app, true),
        STOP => app.with(|series: &mut PlaybookSeries, _| series.stop()),
        USE => switch(app),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use neue_core::ai::playbook::playbook;
    use neue_core::model::card::{Card, CardId};
    use neue_core::model::deck::Deck;

    use super::{
        Arc, Came, CardIndex, Input, Opponent, Plan, PlaybookSeries, SearchPlayer, SeriesDeck, Told, Work, kept,
        player_series, record, sat,
    };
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

    /// *Start* is there as soon as a plan is, so nothing is under way any more by then, whether its thread has ended or not.
    #[test]
    fn a_plan_that_has_come_can_be_played_at_once() {
        let (go, held) = std::sync::mpsc::channel::<()>();
        let plan = Plan { deals: Vec::new(), bar: 0.0, words: "a plan".into() };
        let work = Work::begin("a test", Waker::default(), move |_, tell| {
            tell.say(Told::Planned(Ok(plan)));
            // It lingers after its last word.
            let _ = held.recv();
        });
        let mut series = PlaybookSeries { plans: Some(work.expect("begun")), ..PlaybookSeries::default() };
        let since = std::time::Instant::now();
        while series.plan.is_none() {
            assert!(since.elapsed().as_secs() < 20, "it was never told");
            series.hears();
            std::thread::yield_now();
        }
        assert!(series.plans.is_none(), "a press of Start would be let fall");
        drop(go);
    }

    #[test]
    fn a_run_to_its_last_deal_is_judged_and_kept_with_the_deck_it_was_of() {
        let folder = neue_profile::DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let line = r#"{"id":"p1","kind":"LINE","title":"One","needs":["Made-up 1"],"steps":[{"card":"Made-up 1","action":"Normal Summon"}],"check":{"tool":"playbook_check","at":1}}"#;
        let book = format!(r#"{{"deckId":"d","entries":[{line}]}}"#);
        let input = || Input {
            deck: "d".into(),
            mine: deck("d", 1),
            field: vec![Opponent { deck: deck("o", 3), share: 1.0 }],
            book: playbook::read(Some(&book), "d"),
            cards: Arc::new(CardIndex::build((1..=20).map(card).collect())),
            root: Some(root.clone()),
            version: neue_core::duel::search::search_version::v0(),
            clock: || 77,
        };
        let pool = input().cards;
        let kit = crate::effects::kit(Some(&root), &pool);
        assert_eq!(input().lines(&kit, &pool).len(), 1, "the candidate has a line to read");
        for tries in 1..=2 {
            // One seed of the field in place of all of them.
            let plan = player_series::plan(&input().field, 1, tries, "itself").expect("a plan");
            let input = input();
            let of = plan.clone();
            let read = Arc::new(Mutex::new(Vec::new()));
            let sees = Arc::clone(&read);
            let work = Work::begin("a test", Waker::default(), move |asked, tell| {
                let sits = move |player: SearchPlayer| {
                    sees.lock().expect("seen").push(player.lines);
                    sat(player)
                };
                tell.say(Told::Over(input.played(&of, asked, tell, &sits)));
            });
            let work = work.expect("begun");
            let mut dealt = 0;
            let (verdict, print) = loop {
                match work.wait() {
                    Came::Found(Told::Dealt) => dealt += 1,
                    Came::Found(Told::Over(over)) => break over.expect("played").expect("a verdict"),
                    _ => panic!("it ended without a word"),
                }
            };
            assert_eq!((dealt, verdict.ahead + verdict.behind + verdict.even), (2, 2));
            // The one that plays as it is goes first; then the other reads the lines, and its opponent never does.
            let read = read.lock().expect("seen");
            assert!(!read[0] && !read[1] && read.contains(&true), "{read:?}");
            assert!(read.chunks(2).all(|two| two != [true, true]), "{read:?}");
            let r = kept(Some(&root), "d").expect("read").expect("kept");
            assert_eq!((r.at, r.pass, r.in_use, &r.words), (77, verdict.pass, false, &verdict.words));
            assert_eq!(r.print, print);
            assert_eq!(record::next(Some(&r), Some(&r.print)), tries + 1, "each run counts as one more try");
            let said = root.read("ai/brain/d/playbook-series.txt").expect("said");
            assert_eq!(String::from_utf8(said).expect("words"), format!("{}\n{}\n", verdict.words, plan.words));
        }
    }
}
