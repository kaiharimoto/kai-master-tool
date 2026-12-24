//! The gate on the person's own deck (`ai/PlaybookSeries.kt`, `docs/phases/W.md` §9): the search in use against itself reading the
//! deck's checked playbook lines as a move order, on the same deals against the web's field. The person starts it, its plan
//! and its time said first; it is judged once, when every deal is played, and the verdict is kept on this device. The seat
//! that reads the lines plays at the table only after a pass, and then only on the person's own switch.

use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::playbook::line_hints;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::matches::series::match_series::{self, Rig, SeriesDeck};
use neue_core::duel::matches::series::playbook_series_record::{self as record, PlaybookSeriesRecord};
use neue_core::duel::matches::series::player_series::{self, Opponent, Plan, SEEDS, Seats, Verdict};
use neue_core::duel::search::playbook_order::LineHint;
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::seat_door::DoorPlayer;
use neue_core::duel::search::worlds::Prior;
use neue_core::model::card::Card;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{Matchup, SidePlan, Turn};
use neue_core::stored::generated::WebEntry;
use neue_profile::DataRoot;

use crate::effects;
use crate::library::now;
use crate::pages::duel::version_of;
use crate::shell::{App, Held};
use crate::tools;
use crate::webs::{self, Webs};
use crate::work::{Came, Work};

/// `GAMES_A_MATCH` and `SECONDS_A_GAME`: a best of three at the ladder's pace on Fast.
const GAMES_A_MATCH: f64 = 2.5;
const SECONDS_A_GAME: f64 = 7.0;

/// Everything a plan or a run is made from, read on the window.
struct Input {
    mine: SeriesDeck,
    field: Vec<Opponent>,
    book: Option<Playbook>,
    print: String,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
    version: SearchVersion,
}

enum Told {
    Planned(Result<Plan, String>),
    Dealt,
    Over(Option<Verdict>),
}

/// A run under way: whose deck, on which version, by which plan.
struct Running {
    work: Work<Told>,
    deck: String,
    print: String,
    plan: Option<Plan>,
    /// Heavy Swarm's declared run, and not the person's.
    declared: bool,
    stopping: bool,
}

/// What a declared run came to: its verdict, none when it stopped, and the deck's print as it ran.
pub type Declared = (Option<Verdict>, String);

/// `PlaybookSeries`, held by the app.
#[derive(Default)]
pub struct PlaybookSeries {
    /// What a run would play.
    pub plan: Option<Plan>,
    /// How many deals are played.
    pub played: usize,
    /// The last run's verdict.
    pub verdict: Option<Verdict>,
    /// Why there is no plan, or no verdict.
    pub problem: Option<String>,
    /// What Heavy Swarm's declared run came to, for it to take.
    pub declared: Option<Declared>,
    running: Option<Running>,
    /// Counted as a series that is played, by a test that asks what waits for one.
    pub as_if: bool,
    /// The deck [`Self::plan`] is of.
    planned: Option<String>,
}

impl std::fmt::Debug for PlaybookSeries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlaybookSeries").field("played", &self.played).finish_non_exhaustive()
    }
}

impl Held for PlaybookSeries {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// `record(deck)`: the deck's last series on this device.
pub fn record_of(app: &App, deck: &str) -> Option<PlaybookSeriesRecord> {
    record::read(tools::read_file(app, &record::path(deck)).as_deref())
}

/// `printNow(deck)`.
fn print_now(app: &mut App, deck: &str) -> Option<String> {
    tools::follow(app);
    app.with(|webs: &mut Webs, app| {
        let stored = webs.deck(deck)?;
        Some(tools::print(&app.builder.cards, webs::deck_of(app, stored)))
    })
}

fn keep(app: &App, deck: &str, r: &PlaybookSeriesRecord) -> Result<(), String> {
    tools::write_file(app, &record::path(deck), &record::write(r))
}

/// `setUse(deck, on)`: the person's "Use it at the table", set only where it is offered.
///
/// # Errors
///
/// Why it is not.
pub fn set_use(app: &mut App, deck: &str, on: bool) -> Result<(), String> {
    let r = record_of(app, deck).ok_or("No run has been judged for this deck.")?;
    let (ok, why) = r.offer(print_now(app, deck).as_deref());
    if on && !ok {
        return Err(why.into());
    }
    keep(app, deck, &PlaybookSeriesRecord { in_use: on, ..r })
}

/// `tableLines(deck)`: the playbook whose checked lines the table's search seat reads for `deck`; none when it reads none. A
/// switch left on past its offer is turned off, and the person told why.
pub(crate) fn at_table(app: &mut App, deck: &str) -> Option<Playbook> {
    let r = record_of(app, deck)?;
    let print = print_now(app, deck);
    if let Some((off, why)) = r.withdrawn(print.as_deref()) {
        // One that cannot be written is read as off all the same, the next time too.
        let _ = keep(app, deck, &off);
        app.note(why);
        return None;
    }
    let none = || Playbook { deck_id: deck.into(), ..neue_core::kotlinx::constant("{}") };
    r.used(print.as_deref()).then(|| tools::learn::view(app, deck).unwrap_or_else(none))
}

/// `cost(p)`: how long both arms of a plan take on this desk.
pub fn cost(p: &Plan) -> String {
    let deals = p.deals.len();
    let whole = f64::from(u32::try_from(deals).unwrap_or(u32::MAX));
    let minutes = (whole * 2.0 * GAMES_A_MATCH * SECONDS_A_GAME / 60.0).ceil();
    format!(
        "About {minutes:.0} minutes on this desk ({deals} deals by both arms, about {GAMES_A_MATCH} games a match at the ladder's pace on Fast). No model is called and nothing is spent."
    )
}

/// `inputs(deck)`: the deck, and the field its web plays it against, each with the plans the two side by.
fn inputs(app: &mut App, deck: &str) -> Result<Input, String> {
    tools::follow(app);
    let version = version_of(app);
    app.with(|webs: &mut Webs, app| {
        let stored = webs.deck(deck).ok_or("Open a saved deck in a web.")?;
        let (own, name) = (webs::deck_of(app, stored).clone(), stored.entry.name.clone());
        let entries = webs.library().web_of(Some(deck)).map(|w| w.entries.clone()).unwrap_or_default();
        let plans = |of: Option<&Matchup>| {
            let plan = |turn| of.map(|m| m.plan(turn).clone()).unwrap_or_default();
            (plan(Turn::First), plan(Turn::Second))
        };
        let one = |e: &WebEntry| {
            let theirs = webs.deck(&e.deck_id)?;
            let (first, second) = plans(webs::siding_of(app, theirs).against(Some(deck), Some(&name)));
            let (id, name) = (e.deck_id.clone(), theirs.entry.name.clone());
            let deck = SeriesDeck { id, name, deck: webs::deck_of(app, theirs).clone(), first, second };
            Some(Opponent { deck, share: f64::from(e.share.unwrap_or(1)).max(0.0) })
        };
        let field: Vec<Opponent> = entries.iter().filter(|e| !e.mine && e.deck_id != deck).filter_map(one).collect();
        // The person's own plans are of the series that compares two decks: here neither arm sides, as in Kotlin.
        let none = SidePlan::default;
        let mine = SeriesDeck { id: deck.into(), name, deck: own.clone(), first: none(), second: none() };
        Ok(Input {
            mine,
            field,
            book: tools::learn::view(app, deck),
            print: tools::print(&app.builder.cards, &own),
            cards: app.builder.cards.clone(),
            root: app.folder.clone(),
            version,
        })
    })
}

/// The deck's checked lines, as the search reads them.
fn hints(input: &Input, kit: &GoldfishKit, pool: &CardIndex) -> Vec<LineHint> {
    let by_name = |name: &str| pool.by_name(name).map(|c| c.id.0);
    input.book.as_ref().map(|b| line_hints::of(b, &by_name, &|c| kit.canonical(c), true)).unwrap_or_default()
}

/// What a run of `input` would play, on its thread.
fn planned(input: &Input, attempt: i32) -> Result<Plan, String> {
    let (kit, pool) = (effects::kit(input.root.as_ref(), &input.cards), &input.cards);
    let lines = hints(input, &kit, pool).len();
    if lines == 0 {
        return Err("No line of this deck's playbook is checked yet: there is nothing to order the search by.".into());
    }
    let candidate = format!("the same search reading the deck's {lines} checked lines");
    player_series::plan(&input.field, SEEDS, attempt, &candidate).map_err(str::to_string)
}

/// Every deal played, on its thread: the verdict, none when it was stopped.
fn plays(
    input: &Input,
    plan: &Plan,
    stopped: &Rc<dyn Fn() -> bool>,
    dealt: &dyn Fn(),
) -> Result<Option<Verdict>, String> {
    let (kit, pool) = (effects::kit(input.root.as_ref(), &input.cards), &input.cards);
    let lines = hints(input, &kit, pool);
    let seat = |reads: bool| {
        move |against: &Deck| -> Box<dyn DoorPlayer> {
            let main: Vec<i32> = against.main.iter().map(|c| c.0).collect();
            let prior = Rc::new(move |_: &_| Prior::Decklist { main: main.clone(), extra: Vec::new() });
            let player = SearchPlayer::new(
                prior,
                Strength::Fast,
                Rc::clone(stopped),
                input.version.clone(),
                Box::new(|_, _| {}),
            );
            Box::new(if reads { player.reading_lines() } else { player })
        }
    };
    let (base, candidate, field) = (seat(false), seat(true), seat(false));
    let seats = Seats { base: &base, candidate: &candidate, field: &field };
    let is_extra = |c| pool.by_id(c).is_some_and(Card::is_extra_deck);
    let rig = Rig { kit: &kit, is_extra: &is_extra, turns: match_series::TURNS };
    let mut watch = |paired: Option<&_>| {
        if paired.is_some() {
            dealt();
        }
        stopped()
    };
    let ran = player_series::run(plan, &input.mine, &input.field, &rig, &seats, &lines, &mut watch);
    let (_, verdict) = ran.map_err(|why| why.what.to_string())?;
    Ok(verdict)
}

impl PlaybookSeries {
    /// `running`.
    #[must_use]
    pub fn runs(&self) -> bool {
        self.as_if || self.running.as_ref().is_some_and(|r| r.plan.is_some())
    }

    /// `prepare(deck)`: what a run would play for `deck` and its cost, worked out away from the window: [`Self::plan`], or
    /// [`Self::problem`] why there is none.
    pub fn prepare(&mut self, app: &mut App, deck: &str) {
        if self.runs() {
            return;
        }
        (self.plan, self.planned, self.problem, self.running) = (None, None, None, None);
        let input = match inputs(app, deck) {
            Ok(input) if input.field.is_empty() => {
                Err("The deck is in no web with other decks: the series plays against the web's field.".to_string())
            }
            other => other,
        };
        let input = match input {
            Ok(input) => input,
            Err(why) => {
                self.problem = Some(why);
                return;
            }
        };
        // The attempt this would be on the deck as it stands: the bar is split among every run tried on this version.
        let attempt = record::next(record_of(app, deck).as_ref(), Some(&input.print));
        let (deck, print) = (deck.to_string(), input.print.clone());
        let work = Work::begin("a playbook's series", app.waker.clone(), move |_, tell| {
            tell.say(Told::Planned(planned(&input, attempt)));
        });
        match work {
            Ok(work) => {
                self.running = Some(Running { work, deck, print, plan: None, declared: false, stopping: false });
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// `start(deck)`: the run of `deck` as [`Self::plan`] says: the person's press only.
    pub fn start(&mut self, app: &mut App, deck: &str) {
        let Some(plan) = self.plan.clone().filter(|_| !self.runs()) else { return };
        // The plan's own deck and field, as they were when it was made: another deck's plan is no plan of this one.
        if self.planned.as_deref() != Some(deck) {
            self.problem = Some("Prepare this deck's run first.".into());
            return;
        }
        self.launch(app, deck, plan, false);
    }

    /// `startDeclared(deck, declared)`: Heavy Swarm's run of exactly the plan it declared; what it comes to is left in
    /// [`Self::declared`].
    ///
    /// # Errors
    ///
    /// Another run plays.
    pub fn start_declared(&mut self, app: &mut App, deck: &str, plan: Plan) -> Result<(), String> {
        if self.runs() {
            return Err("a series is already playing on this desk".into());
        }
        self.launch(app, deck, plan, true);
        Ok(())
    }

    fn launch(&mut self, app: &mut App, deck: &str, plan: Plan, declared: bool) {
        (self.played, self.verdict, self.problem, self.declared) = (0, None, None, None);
        let Ok(input) = inputs(app, deck) else {
            self.problem = Some("The series stopped: The deck is gone.".into());
            return;
        };
        if plan.deals.iter().any(|d| d.opponent >= input.field.len()) {
            self.problem = Some("The series stopped: the web's field is not the one it was planned on.".into());
            return;
        }
        let (deck, print, its) = (deck.to_string(), input.print.clone(), plan.clone());
        let work = Work::begin("a playbook's series", app.waker.clone(), move |asked, tell| {
            let stop = asked.clone();
            let stopped: Rc<dyn Fn() -> bool> = Rc::new(move || stop.stopped());
            match plays(&input, &its, &stopped, &|| tell.say(Told::Dealt)) {
                Ok(verdict) => tell.say(Told::Over(verdict)),
                Err(why) => panic!("{why}"),
            }
        });
        match work {
            Ok(work) => {
                self.running = Some(Running { work, deck, print, plan: Some(plan), declared, stopping: false });
            }
            Err(why) => self.problem = Some(format!("The series stopped: {why}")),
        }
    }

    /// `stop()`: no verdict is ever made from part of a run.
    pub fn stop(&mut self) {
        if let Some(run) = self.running.as_mut().filter(|r| r.plan.is_some()) {
            run.stopping = true;
            run.work.stop();
        }
    }

    /// `stopDeclared()`: Heavy Swarm turned off: its run stops, and the person's own goes on.
    pub fn stop_declared(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.declared) {
            self.stop();
        }
    }

    fn hear(&mut self, app: &mut App) -> bool {
        let mut any = false;
        while let Some(came) = self.running.as_ref().and_then(|r| r.work.next()) {
            any = true;
            match came {
                Came::Found(Told::Planned(Ok(plan))) => {
                    (self.plan, self.planned) = (Some(plan), self.running.as_ref().map(|r| r.deck.clone()));
                }
                Came::Found(Told::Planned(Err(why))) => self.problem = Some(why),
                Came::Found(Told::Dealt) => self.played += 1,
                Came::Found(Told::Over(verdict)) => self.over(app, verdict),
                Came::Died(why) => {
                    self.problem = Some(format!("The series stopped: {why}"));
                    if let Some(run) = self.running.take().filter(|r| r.declared) {
                        self.declared = Some((None, run.print));
                    }
                }
                Came::Over => self.running = None,
            }
        }
        any
    }

    /// The run came to its end: judged once, and kept with the deck's print, so that a pass is of that version alone.
    fn over(&mut self, app: &mut App, verdict: Option<Verdict>) {
        let Some(run) = self.running.take() else { return };
        let Running { deck, print, plan, declared, stopping, .. } = run;
        self.verdict.clone_from(&verdict);
        if declared {
            self.declared = Some((verdict.clone(), print.clone()));
            // A declared run that was stopped writes nothing of its own either.
            if stopping {
                return;
            }
        }
        let Some(v) = verdict else {
            let why = "Stopped before every deal was played: no verdict, and none is ever made from part of a run.";
            self.problem = Some(why.into());
            return;
        };
        let was = record_of(app, &deck);
        let kept = keep(app, &deck, &record::after(was.as_ref(), &deck, &print, v.pass, &v.words, now()));
        let words = format!("{}\n{}\n", v.words, plan.map(|p| p.words).unwrap_or_default());
        let text = format!("brain/{deck}/playbook-series.txt");
        if let Err(why) = kept.and_then(|()| tools::write_file(app, &text, &words)) {
            self.problem = Some(format!("The series stopped: {why}"));
        }
    }
}

/// The window's tick. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.held::<PlaybookSeries>().is_some_and(|s| s.running.is_some())
        && app.with(|series: &mut PlaybookSeries, app| series.hear(app))
}
