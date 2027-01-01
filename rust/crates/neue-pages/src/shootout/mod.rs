//! Shootout's holder (`shootout/Shootouts.kt`, Phase S): which deck and which target, the deck alone or an opponent of its web;
//! the hands kept for them in `shootout/<deck>/`; the session under way, the hand on screen and its progress; and the results.
//!
//! Every fit, every choice of a hand and every number is worked out on a thread of the deck's own ([`worker`]), which also
//! writes the log as each answer is given, so stopping at any moment loses nothing. What the page shows changes only here,
//! as the thread's answers are taken in ([`follow`]).
//!
//! What Ai is asked is [`asks`]': to read the deck, to sit its exam on a calibration set, and to judge a hand beside the person or
//! alone ([`judging`]). Whatever it answers is a trial of its own, never the person's.

mod ablation;
mod asks;
mod judging;
mod reading;
mod teach;
mod told;
pub mod versus;
mod worker;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use neue_core::ai::memory::ai_memory::MemoryWrite;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::model::deck::Deck;
use neue_core::model::deck::DeckSection;
use neue_core::search::card_index::CardIndex;
use neue_core::shootout::Thrown;
use neue_core::shootout::bench::deck_bench::{ALL_CARDS, Bench, Given};
use neue_core::shootout::bench::shootout_reasons::{self, FatigueKind, ReasonCounts, TrialMarks};
use neue_core::shootout::bench::shootout_results::{Behind, ShootoutResults};
use neue_core::shootout::bench::trial_draws::{self, Ordered, SeenDraws, Shown};
use neue_core::shootout::bench::{shootout_patterns, shootout_pin};
use neue_core::shootout::model::hand::Hand;
use neue_core::shootout::model::ratings::Estimate;
use neue_core::shootout::model::trial::Answer;
use neue_core::shootout::model::trial::Stratum;
use neue_core::shootout::select::proposal::Proposal;
use neue_core::shootout::select::stop_rule::Settled;
use neue_core::shootout::store::shootout_log::{self, LEFT, PERSON, RATE, ShootoutLog, StoredTrial, TrialNote};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::store::shootout_priors::ShootoutPriors;
use neue_core::shootout::teach::rubric;
use neue_core::shootout::teach::teach_steps::{self, Tally};
use neue_core::shootout::teach::trust::TrustState;
use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_store::decks::StoredDeck;

use crate::ai::review;
use crate::library::{self, now};
use crate::pages::duel::store::is_file_of_nothing;
use crate::saved_groups;
use crate::shell::{App, Held, Note};
use crate::tools::code::{Classes, Sorts};
use crate::webs::{self, Webs};

pub(crate) use judging::answer_of;
pub use teach::{Exam, Mode, NoteOn, Teach, judge_problem, read_problem};
pub(crate) use told::Told;
pub use versus::Versus;
pub use worker::Input;

use worker::{Job, Line, Table, Then};

/// `Shootouts.View`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// What is about to be judged.
    #[default]
    Setup,
    /// A hand.
    Trial,
    /// What the hands say.
    Results,
    /// A calibration set done.
    Exam,
    /// Card against card.
    Versus,
}

/// What a bench says that is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Stand {
    /// The situations that can be dealt.
    pub strata: Vec<Stratum>,
    /// Those that cannot yet, and why.
    pub waiting: Vec<(Stratum, String)>,
    /// The opponent, when there is one.
    pub opponent: Option<String>,
    /// The deck's cards as the hands number them, and each one's group.
    pub own: Vec<(i32, String)>,
    /// The groups.
    pub roles: Vec<String>,
    /// Whether they are Ai's, the deck having none.
    pub ai_roles: bool,
    /// The deck's print.
    pub print: String,
    /// An opening hand as a shuffle would deal it, the same each visit.
    pub sample: Vec<i32>,
}

impl Stand {
    fn of(bench: &Bench<'_>) -> Self {
        let own = bench.own.iter().map(|id| (*id, bench.role_of(*id).unwrap_or_default().to_string()));
        Stand {
            strata: bench.strata.clone(),
            waiting: bench.waiting.clone(),
            opponent: bench.opponent_name.clone(),
            own: own.collect(),
            roles: bench.role_names.clone(),
            ai_roles: bench.ai_roles,
            print: bench.deck_print.clone().unwrap_or_default(),
            sample: sample(bench).unwrap_or_default(),
        }
    }

    /// The deck on its own.
    pub fn alone(&self) -> bool {
        self.opponent.is_none()
    }

    /// Whether the deck has no groups, of its own or Ai's.
    pub fn ungrouped(&self) -> bool {
        self.roles.len() == 1 && self.roles[0] == ALL_CARDS
    }
}

/// A session as the core deals it.
type Run<'b, 'c> = neue_core::shootout::bench::shootout_run::ShootoutRun<'b, 'c>;

/// `sampleHand`: one deal of the first situation.
fn sample(bench: &Bench<'_>) -> Option<Vec<i32>> {
    let stratum = *bench.strata.first()?;
    let mut random = neue_core::kotlin::random::Random::new(PREVIEW_SEED);
    let hand = bench.decks.own(stratum).ok()?.draw(Hand::OPENING, &mut random).ok()?;
    Some(bench.ids(&hand))
}

/// The setup preview's hand (`PREVIEW_SEED`).
const PREVIEW_SEED: i64 = 41;

/// A hand as it is dealt: what is on show, and what is left of each deck for a card drawn by an effect.
#[derive(Debug, Clone)]
pub struct Dealt {
    /// What is asked about.
    pub proposal: Proposal,
    /// The kind of hand it is, by its key: Ai is trusted kind by kind.
    pub kind: String,
    /// Your hand, or a comparison's first.
    mine: Ordered,
    /// A comparison's second.
    other: Option<Ordered>,
    rest: Vec<i32>,
    theirs: Option<Ordered>,
    their_rest: Vec<i32>,
}

impl Dealt {
    fn of(bench: &Bench<'_>, p: &Proposal, substituted: bool) -> Result<Self, Thrown> {
        let (mine, other) = match p {
            Proposal::Rate(r) => (&r.hand, None),
            Proposal::Compare(c) => (&c.left, Some(&c.right)),
        };
        let seed = trial_draws::seed_for(p, trial_draws::THEIRS);
        Ok(Dealt {
            mine: bench.shown(mine),
            other: other.map(|hand| bench.shown(hand)),
            rest: if other.is_none() { bench.rest_ids(p.stratum(), mine, substituted)? } else { Vec::new() },
            theirs: p.opponent().map(|hand| bench.their_shown(hand, seed)),
            their_rest: bench.their_rest_ids(p.stratum(), p.opponent()),
            kind: bench.kind_of(p).key(),
            proposal: p.clone(),
        })
    }

    /// Whether it is one hand to rate, not two to choose between.
    pub fn rates(&self) -> bool {
        self.other.is_none()
    }

    /// Your hand after `drawn` cards drawn by effects.
    pub fn mine(&self, drawn: i32) -> Shown {
        trial_draws::shown(&self.mine, &self.rest, drawn, trial_draws::seed_for(&self.proposal, trial_draws::MY_DRAWS))
    }

    /// Theirs, likewise.
    pub fn theirs(&self, drawn: i32) -> Option<Shown> {
        let seed = trial_draws::seed_for(&self.proposal, trial_draws::THEIR_DRAWS);
        self.theirs.as_ref().map(|hand| trial_draws::shown(hand, &self.their_rest, drawn, seed))
    }

    /// A comparison's two hands.
    pub fn pair(&self) -> Option<(&Ordered, &Ordered)> {
        self.other.as_ref().map(|other| (&self.mine, other))
    }

    /// Whether a card is left of your deck to draw after `drawn`, and of theirs.
    fn more(&self, drawn: (i32, i32)) -> (bool, bool) {
        let left = |hand: &Ordered, rest: &[i32], n: i32| (n as usize) < trial_draws::deck_size(hand, rest);
        let theirs = self.theirs.as_ref().is_some_and(|hand| left(hand, &self.their_rest, drawn.1));
        (self.rates() && left(&self.mine, &self.rest, drawn.0), theirs)
    }

    /// What was shown beyond the hands, kept with the answer (`seen`).
    fn seen(&self, drawn: (i32, i32)) -> SeenDraws {
        let mine = self.rates().then(|| self.mine(drawn.0));
        let theirs = self.theirs(drawn.1);
        SeenDraws {
            turn_draw: mine.as_ref().and_then(|m| m.draw),
            their_turn_draw: theirs.as_ref().and_then(|t| t.draw),
            drew: mine.map(|m| m.drawn).unwrap_or_default(),
            they_drew: theirs.map(|t| t.drawn).unwrap_or_default(),
        }
    }
}

/// `WhyAsk`: the surprise question, about an answer the model gave little chance.
#[derive(Debug, Clone, PartialEq)]
pub struct WhyAsk {
    /// The hand answered.
    pub trial: StoredTrial,
    /// What is asked.
    pub question: String,
    /// The reasons given so far.
    pub tags: Vec<String>,
    /// The card named as deciding.
    pub decisive: Option<i32>,
    /// The words.
    pub note: String,
}

/// A session, as the window keeps it.
#[derive(Debug, Clone, Default)]
struct Session {
    /// What its answers are kept under: a calibration set's own, or the session's.
    id: String,
    began: i64,
    shown_at: i64,
    /// Answers given.
    given: usize,
    /// The next hand, held while the surprise question waits.
    held: Option<Dealt>,
    /// Answers since the last one; none while none has been asked.
    since: Option<i32>,
    seen: Option<FatigueKind>,
}

/// What a number stands on, listed: which number, its hands and whether each was dealt under an older plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// The number.
    pub behind: Behind,
    /// Its words, for an opening pattern.
    pub pattern: Option<String>,
    /// The hands, the newest first; none until they are read.
    pub trials: Option<Vec<(StoredTrial, bool)>>,
}

/// What the person said of the hands they explained, counted (`ReasonCounts`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reasons {
    /// By situation.
    pub strata: Vec<shootout_reasons::Explained>,
    /// The cards whose hands bricked most, by situation: with and without each.
    pub bricks: Vec<(Stratum, i32, shootout_reasons::Bricks)>,
}

/// A card's bricked share is shown when it is at least this much over the hands without it (`BRICK_GAP`).
const BRICK_GAP: f64 = 0.1;

impl Reasons {
    fn of(bench: &Bench<'_>, trials: &[StoredTrial]) -> Self {
        let canon = |id: i32| bench.canonical(id);
        let counts = ReasonCounts::of(trials, &canon);
        let mut cards: Vec<i32> = Vec::new();
        for id in trials.iter().filter(|t| t.judge == PERSON).flat_map(|t| &t.hand).map(|id| canon(*id)) {
            if !cards.contains(&id) {
                cards.push(id);
            }
        }
        let mut bricks = Vec::new();
        for s in &counts.strata {
            let gap = |b: &shootout_reasons::Bricks| b.with_share() - b.without_share();
            let mut here: Vec<_> = cards
                .iter()
                .filter_map(|card| Some((s.stratum, *card, counts.bricks(*card, s.stratum)?)))
                .filter(|(.., b)| gap(b) >= BRICK_GAP)
                .collect();
            here.sort_by(|a, b| gap(&b.2).total_cmp(&gap(&a.2)));
            bricks.extend(here.into_iter().take(3));
        }
        Reasons { strata: counts.strata, bricks }
    }
}

/// Each situation's win rate, as the results read it.
pub type Rates = Vec<(Stratum, Estimate)>;

/// What a sync or a restore put in the place of what the page read, and is not read yet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Came {
    Nothing,
    /// The deck's files.
    Files,
    /// They were, while a session went on, which has the hands of them: the rest is read when it is over.
    Hands,
    /// The deck was, with its results on the page: those are next.
    Results,
}

/// A deck and whom it is judged against, whose rubric is written (`RubricTarget`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matchup {
    /// The deck, by its id.
    pub deck: String,
    /// What it is called.
    pub deck_name: String,
    /// The opponent, by its id; none is the deck alone.
    pub opponent: Option<String>,
    /// What it is called.
    pub opponent_name: Option<String>,
}

impl Matchup {
    /// Where its rubric is kept.
    pub fn path(&self) -> String {
        shootout_paths::rubric(&self.deck, self.opponent.as_deref())
    }
}

/// A thread the page has left with something going on there, and what its bench was built from.
struct Left {
    line: Line,
    of: (String, Option<String>),
    input: Input,
    dealt_from: Option<DealtFrom>,
}

/// `Shootouts`.
pub struct Shootouts {
    /// The time, in epoch milliseconds: what a session's seed, its id and every answer's stamp are.
    pub clock: fn() -> i64,
    /// What is on show.
    pub view: View,
    /// The deck chosen; none follows the builder's.
    pub deck_id: Option<String>,
    /// The opponent chosen; none is the deck alone.
    pub opponent_id: Option<String>,
    /// The session held to one situation; none lets the hands be chosen.
    pub pinned: Option<Stratum>,
    /// The decks that can be run, by id and name, and the opponents of the one chosen.
    pub decks: Vec<(String, String)>,
    /// The web's other decks, or those its plans are written against.
    pub opponents: Vec<(String, String)>,
    /// The deck's name.
    pub deck_name: String,
    /// The deck and target as they are dealt; none until they are read.
    pub stand: Option<Stand>,
    /// What they were read from.
    pub input: Option<Input>,
    /// The hands kept.
    pub log: Option<ShootoutLog>,
    /// Why nothing can be run.
    pub problem: Option<String>,
    /// Something is being worked out: further answers wait.
    pub thinking: bool,
    /// The hand on screen.
    pub dealt: Option<Dealt>,
    /// How much is known, by the stop rule.
    pub settled: Option<Settled>,
    /// The results.
    pub results: Option<ShootoutResults>,
    /// The deck's classifiers of Ai's own, and the one whose classes the opening patterns are also read by (`byCode`): a
    /// reading beside the fit, never a rating's input.
    pub classifiers: Vec<String>,
    /// The one chosen, or none.
    pub by_code: Option<String>,
    /// Its classes of the hands read (`codeClasses`).
    classes: Classes,
    /// What the person said of the hands the results read.
    pub reasons: Reasons,
    /// The hands behind a number, listed.
    pub behind: Option<Listed>,
    /// The card being read.
    pub reading: Option<i32>,
    /// The person's last answer, by its trial: what Ctrl Z opens to be changed.
    pub last: Option<String>,
    /// This session's answers, and how long it had gone when the last was given.
    pub answers: usize,
    /// In milliseconds.
    pub lasted: i64,
    /// What the person marked on the hand on screen before answering it.
    pub marks: TrialMarks,
    /// The surprise question.
    pub asking: Option<WhyAsk>,
    /// What the answers say of the session's pace.
    pub fatigue: Option<(FatigueKind, String)>,
    /// Cards turned up for draws by effects, off your deck and theirs.
    pub drawn: (i32, i32),
    /// Teaching Ai, as far as it needs no model.
    pub teach: Teach,
    /// `interviewing`: the matchup the last interview was begun about, with its conversation's id.
    pub interviewing: Option<(String, Matchup)>,
    /// Ai's reading of the deck, as it is kept.
    pub priors: Option<ShootoutPriors>,
    /// Card against card.
    pub versus: Versus,
    /// How many times results were read, the deck's or two cards': what a page chose on the last of them goes with it.
    pub reads: u32,
    /// The one situation a phone's results show; none for the first.
    pub one: Option<Stratum>,
    /// Card against card's results list every card held with the two.
    pub partners: bool,
    /// Each matchup's win rates as last read, by the deck and the opponent.
    rates: HashMap<(String, String), Rates>,
    session: Option<Session>,
    /// What Ai was asked and has not answered.
    asks: asks::Asks,
    /// The run of "Is it better?" under way.
    ablation: ablation::Ablation,
    /// Its part of the session.
    judging: judging::Judging,
    line: Option<Line>,
    /// The threads the page has left with Ai's exam or "Is it better?" still on them (B1150).
    left: Vec<Left>,
    /// The deck's other matchups: their hands, and whether any of them has a rubric.
    elsewhere: (Tally, bool),
    /// Where Siding finds the matchup on the page.
    siding_target: Option<String>,
    /// The builder's deck the page was last read for.
    follows: (Option<String>, Pool),
    /// It was to be read again while Ai sat its exam, and is once that is over.
    pub(crate) owes_look: bool,
    /// What the hands are dealt from, as it was read.
    dealt_from: Option<DealtFrom>,
    /// What of a sync or a restore is still to be read.
    came: Came,
}

impl Held for Shootouts {
    fn make(_: &App) -> Self {
        Shootouts {
            clock: now,
            view: View::Setup,
            deck_id: None,
            opponent_id: None,
            pinned: None,
            decks: Vec::new(),
            opponents: Vec::new(),
            deck_name: String::new(),
            stand: None,
            input: None,
            log: None,
            problem: None,
            thinking: false,
            dealt: None,
            settled: None,
            classifiers: Vec::new(),
            by_code: None,
            classes: Vec::new(),
            results: None,
            reasons: Reasons::default(),
            behind: None,
            reading: None,
            last: None,
            answers: 0,
            lasted: 0,
            marks: TrialMarks::default(),
            asking: None,
            fatigue: None,
            drawn: (0, 0),
            teach: Teach::default(),
            interviewing: None,
            priors: None,
            versus: Versus::default(),
            reads: 0,
            one: None,
            partners: false,
            rates: HashMap::new(),
            session: None,
            asks: asks::Asks::default(),
            ablation: ablation::Ablation::default(),
            judging: judging::Judging::default(),
            line: None,
            left: Vec::new(),
            elsewhere: (Tally::default(), false),
            siding_target: None,
            follows: Default::default(),
            owes_look: false,
            dealt_from: None,
            came: Came::Nothing,
        }
    }
}

/// `Thrown`'s words (`e.message`).
fn why(thrown: &Thrown) -> &str {
    &thrown.message
}

/// What one of the app's own files says; none where it is not there, or is no text.
fn text(app: &App, path: &str) -> Option<String> {
    String::from_utf8(app.folder.as_ref()?.read(path).ok()?).ok()
}

/// The same for a file about to be written again: `Err` where there is one that cannot be read, which is then never taken for
/// none and written over.
fn to_change(app: &App, path: &str) -> Result<Option<String>, ()> {
    let Some(root) = &app.folder else { return Ok(None) };
    match text(app, path) {
        // A folder in its place holds no words to lose.
        None if !root.is_none(path) && !root.file_path(path).is_ok_and(|f| f.is_dir()) => Err(()),
        said => Ok(said),
    }
}

/// The two turns' plans of `of` against `against`, as they stand.
fn plans(app: &App, of: &StoredDeck, against: &StoredDeck) -> [Option<SidePlan>; 2] {
    let siding = webs::siding_of(app, of);
    let found = siding.against(Some(&against.entry.id), Some(&against.entry.name));
    Turn::ENTRIES.map(|turn| found.map(|m| m.plan(turn).clone()))
}

/// What a deck's hands are dealt from, by which a change to it is known (`DealtFrom`).
#[derive(Debug, Clone, PartialEq)]
struct DealtFrom {
    name: String,
    deck: Deck,
    groups: DeckGroups,
    /// The opponent's id, name and deck.
    opponent: Option<(String, String, Deck)>,
    mine: [Option<SidePlan>; 2],
    theirs: [Option<SidePlan>; 2],
    /// The opponents there are to choose.
    others: Vec<(String, String)>,
    /// Where Siding finds the matchup.
    target: Option<String>,
    /// The pool it was read with: by it an artwork is known for its card.
    pool: Pool,
}

/// Which reading of the card pool one is. It keeps none in memory.
#[derive(Debug, Clone, Default)]
struct Pool(Weak<CardIndex>);

impl Pool {
    fn of(app: &App) -> Self {
        Self(Arc::downgrade(&app.builder.cards))
    }
}

impl PartialEq for Pool {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

/// What `deck` against `opponent` is dealt from now; none when the library has no such deck.
fn dealt_from(app: &App, deck: &str, opponent: Option<&str>) -> Option<DealtFrom> {
    let webs = app.held::<Webs>()?;
    let me = webs.deck(deck)?;
    let web = webs.library().web_of(Some(deck));
    let siding = webs::siding_of(app, me);
    // The field: the web's other decks, or those the deck's own siding links to.
    let ids: Vec<&str> = match web {
        Some(web) => web.entries.iter().map(|e| &*e.deck_id).filter(|id| *id != deck).collect(),
        None => siding.matchups.iter().filter_map(|m| m.deck_id.as_deref()).collect(),
    };
    let mut others: Vec<&StoredDeck> = Vec::new();
    for found in ids.into_iter().filter_map(|id| webs.deck(id)) {
        if !others.iter().any(|o| o.entry.id == found.entry.id) {
            others.push(found);
        }
    }
    let them = opponent.and_then(|id| others.iter().find(|o| o.entry.id == id)).copied();
    let target = them.map(|them| {
        let matchup = siding.against(Some(&them.entry.id), Some(&them.entry.name)).filter(|_| web.is_none());
        matchup.map_or_else(|| them.entry.id.clone(), |m| format!("m:{}", m.id))
    });
    let state = &app.builder;
    let groups = if state.deck_id.as_deref() == Some(deck) {
        state.groups.groups.clone()
    } else {
        saved_groups::of(&state.cards, &me.entry.deck, me.extended.as_ref())
    };
    let none = [None, None];
    let (mine, theirs) = them.map_or((none.clone(), none), |them| (plans(app, me, them), plans(app, them, me)));
    Some(DealtFrom {
        name: me.entry.named(),
        deck: webs::deck_of(app, me).clone(),
        groups,
        opponent: them.map(|t| (t.entry.id.clone(), t.entry.named(), webs::deck_of(app, t).clone())),
        mine,
        theirs,
        others: others.iter().map(|o| (o.entry.id.clone(), o.entry.named())).collect(),
        target,
        pool: Pool::of(app),
    })
}

/// What a bench is built from: the deck as `from` has it, with the hands kept of it and Ai's reading.
fn input(app: &App, from: &DealtFrom, log: &ShootoutLog, priors: Option<ShootoutPriors>) -> Input {
    let DealtFrom { deck, groups, opponent, mine, theirs, .. } = from.clone();
    let both = [Some(&deck), opponent.as_ref().map(|(.., deck)| deck)];
    let decks = both.into_iter().flatten().flat_map(|d| d.main.iter().chain(&d.extra).chain(&d.side));
    let sided = mine.iter().chain(&theirs).flatten().flat_map(|p| p.out.iter().chain(&p.into));
    let read = priors.iter().flat_map(|p| {
        p.roles.iter().map(|r| r.card).chain(p.pairs.iter().flat_map(|pair| [pair.a, pair.b])).collect::<Vec<_>>()
    });
    let ids = decks.chain(sided).map(|id| id.0).chain(read).chain(worker::in_trials(&log.trials));
    let cards = Arc::new(worker::named(&app.builder.cards, ids));
    Input { deck, groups, cards, opponent, mine, theirs, priors, swap: None }
}

/// Why hands that are there are neither read nor written over.
const UNREAD: &str = "The hands kept for this deck are in a file this version cannot read. It is left as it is.";

/// The hands kept at `path`; the log begun when none are, and why not when the file is one that cannot be read, which is then
/// never written over.
fn kept(app: &App, path: &str) -> Result<Option<ShootoutLog>, String> {
    let Some(root) = &app.folder else { return Ok(None) };
    // Only a file that is not there is none: one the system will not hand over now is there, and is not written over.
    if root.is_none(path) {
        return Ok(None);
    }
    let text = root.read(path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    if text.as_deref().is_some_and(is_file_of_nothing) {
        return Ok(None);
    }
    let log = text.and_then(|text| shootout_log::decode(Some(&text)));
    log.map(Some).ok_or_else(|| UNREAD.to_string())
}

impl Shootouts {
    /// Whether a session is under way.
    pub fn running(&self) -> bool {
        self.view == View::Trial && self.session.is_some()
    }

    /// The hands the person has judged for the deck and target: what the page counts, never Ai's answers.
    pub fn judged(&self) -> usize {
        self.log.as_ref().map_or(0, |log| log.trials.iter().filter(|t| t.judge == PERSON).count())
    }

    /// The deck's hands over every matchup, and whether Ai was taught on any (`deckTally`).
    pub fn tally(&self) -> Tally {
        self.elsewhere.0.plus(self.log.as_ref().map(teach_steps::tally).unwrap_or_default())
    }

    /// Whether teaching Ai is offered (`teachShown`).
    pub fn teach_shown(&self) -> bool {
        let rubric = self.teach.rubric.as_deref().is_some_and(|text| !neue_core::kotlin::is_blank(text));
        teach_steps::shown(self.tally(), self.elsewhere.1 || rubric)
    }

    /// The deck the page is on: the one chosen, else the builder's.
    pub fn deck<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        self.deck_id.as_deref().or(app.builder.deck_id.as_deref())
    }

    /// The deck the bench, the kept hands and the results are of, chosen or the builder's when it was read (B127); none
    /// before one is.
    pub fn read_deck(&self) -> Option<&str> {
        self.log.as_ref().map(|log| &*log.deck)
    }

    /// `onSetup`: the next hands are chosen, and nothing on the page is of hands already dealt.
    pub fn on_setup(&self) -> bool {
        self.view == View::Setup || self.view == View::Versus && self.versus.phase == versus::Phase::Setup
    }

    /// `deckNamed`: the deck the page's button names, the one its hands and results are of till the page is back on its setup
    /// and Ai sits no exam (B1080).
    pub fn deck_named<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        self.read_deck().filter(|_| !self.on_setup() || self.is_sitting()).or_else(|| self.deck(app))
    }

    /// The deck and the opponent what is kept is kept for (`target`); none before the deck is read.
    fn target(&self) -> Option<(String, Option<String>)> {
        let stand = self.stand.as_ref()?;
        Some((self.read_deck()?.to_string(), self.opponent_id.clone().filter(|_| !stand.alone())))
    }

    /// A deck's win rates against `opponent` as last read (`rates`); none until its results were.
    pub fn rates(&self, deck: &str, opponent: &str) -> Option<&Rates> {
        self.rates.get(&(deck.to_string(), opponent.to_string()))
    }

    /// The results on the page, when they are of `deck` against `opponent`.
    pub fn results_of(&self, deck: &str, opponent: &str) -> Option<&ShootoutResults> {
        let on = self.read_deck() == Some(deck) && self.opponent_id.as_deref() == Some(opponent);
        self.results.as_ref().filter(|_| on)
    }

    /// A card's own passcode, whichever printing it is.
    pub fn canonical(&self, passcode: i32) -> i32 {
        self.input.as_ref().map_or(passcode, |input| input.canonical(passcode))
    }

    /// `grouped`: whether the deck has groups, of its own or Ai's: the bench gives one that has none a single role, which says
    /// nothing (B1151).
    pub fn grouped(&self) -> bool {
        self.stand.as_ref().is_some_and(|stand| !stand.ungrouped())
    }

    /// The group a card is in (`roleOf`); none in a deck with no groups.
    pub fn role_of(&self, passcode: i32) -> Option<&str> {
        let own = self.canonical(passcode);
        self.stand
            .as_ref()
            .filter(|stand| !stand.ungrouped())?
            .own
            .iter()
            .find(|(id, _)| *id == own)
            .map(|(_, role)| role.as_str())
    }

    // ---- the deck and its target ---------------------------------------------------------------------------------

    /// The page is turned to, or the builder's deck changed under it (`follow`): the deck, the builder's or one chosen by hand,
    /// is read afresh when it is another, or its cards, its groups, its plans or the pool are no longer the ones read (B128). When
    /// nothing has changed nothing is put away, the results on the page least of all (B129). Never under a session's feet, nor under
    /// Ai's exam: the page asks again once it is over and the page on its setup (B1080).
    pub fn look(&mut self, app: &mut App) {
        self.owes_look = self.is_sitting();
        if self.running() || self.compares() || self.owes_look {
            return;
        }
        let deck = self.deck(app).filter(|deck| self.read_deck() == Some(*deck)).map(String::from);
        if let (Some(deck), true) = (deck, self.stand.is_some() || self.problem.is_some()) {
            if self.busy() {
                return;
            }
            app.with(|webs: &mut Webs, app| webs.reread(app));
            if dealt_from(app, &deck, self.opponent_id.as_deref()) == self.dealt_from {
                return;
            }
        }
        self.prepare_again(app);
    }

    /// Whether a session goes on, or something of one is being worked out: nothing is then read afresh.
    pub(crate) fn busy(&self) -> bool {
        self.session.is_some()
            || self.compares()
            || self.thinking
            || self.versus.thinking
            || self.is_sitting()
            || self.owes_answers()
    }

    /// Whether the builder's deck is another than the page was read for, or the pool is; it is then read.
    pub fn follow_builder(&mut self, app: &mut App) -> bool {
        let now = (app.builder.deck_id.clone(), Pool::of(app));
        if self.follows == now {
            return false;
        }
        self.follows = now;
        self.look(app);
        true
    }

    /// What came by a sync or a restore read (`reload`), never under a session's feet: the session takes in the hands that came
    /// and goes on (B681), and the rest is read as soon as it is over, where Kotlin lets it be. Whether anything was.
    fn read_what_came(&mut self, app: &mut App) -> bool {
        if self.came == Came::Results && self.stand.is_some() && !self.thinking {
            self.came = Came::Nothing;
            self.show_results();
            return true;
        }
        if self.came == Came::Files && self.session.is_some() {
            self.came = Came::Hands;
            self.amend("The hands that came by sync could not be read", |_| ());
        }
        if !matches!(self.came, Came::Files | Came::Hands) || self.busy() {
            return false;
        }
        self.came = Came::Nothing;
        let was_read = self.stand.is_some() || self.input.is_some() || self.problem.is_some();
        if was_read {
            self.prepare_again(app);
        }
        was_read
    }

    /// The same deck and target read afresh, and its results after them when those are what is on the page.
    fn prepare_again(&mut self, app: &mut App) {
        if self.view == View::Results {
            self.came = Came::Results;
        }
        self.prepare(app, self.deck_id.clone(), self.opponent_id.clone());
    }

    /// Another deck: its own hands, the deck alone first.
    pub fn choose_deck(&mut self, app: &mut App, id: Option<String>) {
        self.prepare(app, id, None);
    }

    /// Another target of the same deck.
    pub fn choose_opponent(&mut self, app: &mut App, id: Option<String>) {
        self.prepare(app, self.deck_id.clone(), id);
    }

    /// `prepare`: the deck and target read afresh, and its kept hands.
    pub fn prepare(&mut self, app: &mut App, deck: Option<String>, opponent: Option<String>) {
        if self.session.is_some() {
            self.end();
        }
        self.follows = (app.builder.deck_id.clone(), Pool::of(app));
        self.leaves_line();
        self.judging_forgets();
        self.ablation.leaves();
        self.thinking = false;
        // Another deck or target: the classes were of the hands read before.
        if (&deck, &opponent) != (&self.deck_id, &self.opponent_id) {
            (self.by_code, self.classes) = (None, Vec::new());
        }
        (self.deck_id, self.opponent_id) = (deck, opponent);
        // Of the deck read before: where none is read now, the page is of none.
        self.deck_name.clear();
        self.opponents.clear();
        app.with(|webs: &mut Webs, app| webs.reread(app));
        self.decks = app
            .held::<Webs>()
            .map(|webs| webs.saved().iter().map(|d| (d.entry.id.clone(), d.entry.name.clone())).collect())
            .unwrap_or_default();
        let Some(chosen) = self.deck(app).map(String::from) else {
            (self.stand, self.input, self.log) = (None, None, None);
            self.problem = Some("Save this deck to run a Shootout: its trials are kept with it.".to_string());
            return;
        };
        if let Err(why) = self.load(app, &chosen) {
            (self.stand, self.input, self.log, self.results) = (None, None, None, None);
            self.problem = Some(why);
        }
    }

    fn load(&mut self, app: &mut App, deck: &str) -> Result<(), String> {
        self.dealt_from = dealt_from(app, deck, self.opponent_id.as_deref());
        let Some(from) = self.dealt_from.clone() else {
            return Err("That deck is no longer in the library.".to_string());
        };
        self.deck_name.clone_from(&from.name);
        self.opponents.clone_from(&from.others);
        self.siding_target.clone_from(&from.target);
        self.opponent_id = from.opponent.as_ref().map(|(id, ..)| id.clone());
        let against = self.opponent_id.clone();
        let against = against.as_deref();
        let path = shootout_paths::file(deck, against);
        let begun = ShootoutLog { opponent: against.map(String::from), ..ShootoutLog::new(deck) };
        let log = kept(app, &path)?.unwrap_or(begun);
        let log = ShootoutLog { opponent_name: from.opponent.as_ref().map(|(_, name, _)| name.clone()), ..log };
        self.priors = reading::read(app, deck, against);
        let mut input = input(app, &from, &log, self.priors.clone());
        let back = self.comes_back(deck, against);
        self.problem = input.read(&log.trials, Bench::problem);
        if let Some(back) = &back {
            // Changed meanwhile, it is read again once the exam is over, as it is where the page never left.
            (self.owes_look, self.problem) = (true, None);
            (self.dealt_from, input) = (back.dealt_from.clone(), back.input.clone());
        }
        self.teach.rubric = text(app, &shootout_paths::rubric(deck, against));
        self.elsewhere = elsewhere(app, deck, &path);
        self.results = None;
        (self.input, self.log, self.stand) = (Some(input.clone()), Some(log.clone()), None);
        self.versus.forget(app, self.view == View::Versus, self.input.as_ref(), deck, against);
        self.teach.forget();
        let Some(root) = app.folder.clone().filter(|_| self.problem.is_none()) else { return Ok(()) };
        let pinned = self.pinned;
        self.line = match back {
            Some(back) => Some(back.line),
            None => Line::open((root, app.waker.clone()), input, (log, path), pinned),
        };
        let name = app.assistant().to_string();
        self.ask(Box::new(move |t| {
            let stand = Stand::of(t.bench);
            t.pinned = pinned;
            let (progress, log) = (teach_steps::of(t.bench, t.kept(), &name), t.kept().clone());
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.log = Some(log);
                // A pin the new bench cannot deal keeps its turn where it can, and says so.
                let (pin, said) = shootout_pin::carry(s.pinned, &stand.strata, &stand.waiting);
                s.pinned = pin;
                if let Some(said) = said {
                    app.note(said);
                }
                s.stand = Some(stand);
                s.teach.progress = Some(progress);
            })
        }));
        Ok(())
    }

    /// What a deck says that no bench could be made of.
    fn no_bench(&mut self, why: &str) {
        self.stand = None;
        self.thinking = false;
        self.problem = Some(format!("The deck could not be read: {why}"));
    }

    /// The page's thread.
    fn line_now(&self) -> Option<u64> {
        self.line.as_ref().map(|line| line.id)
    }

    /// Asked of the thread `line`, wherever the page is now.
    fn ask_on(&mut self, line: u64, job: Job) {
        let left = self.left.iter_mut().map(|left| &mut left.line);
        if let Some(line) = self.line.iter_mut().chain(left).find(|one| one.id == line) {
            line.ask_kept(job);
        }
    }

    /// The page goes to another deck or opponent. What goes on goes on, on the thread it began on.
    fn leaves_line(&mut self) {
        if let (Some(mut line), Some(of), Some(input)) = (self.line.take(), self.page_of(), self.input.clone()) {
            line.leaves();
            self.left.push(Left { line, of, input, dealt_from: self.dealt_from.clone() });
        }
        self.left_lines();
    }

    /// The thread Ai's exam is on, when the page comes back to its deck and opponent: with a second one, each would write the hands
    /// the other had changed. "Is it better?" writes none, and the page has a thread of its own beside it.
    fn comes_back(&mut self, deck: &str, opponent: Option<&str>) -> Option<Left> {
        let exam = self.exam_line()?;
        let same = |left: &Left| left.line.id == exam && (&*left.of.0, left.of.1.as_deref()) == (deck, opponent);
        let at = self.left.iter().position(same)?;
        Some(self.left.remove(at))
    }

    /// The threads left are let go of once nothing goes on there.
    fn left_lines(&mut self) {
        let on = [self.exam_line(), self.comparing_line()];
        self.left.retain(|left| on.contains(&Some(left.line.id)));
    }

    fn ask(&mut self, job: Job) -> bool {
        self.line.as_mut().is_some_and(|line| line.ask(job))
    }

    // ---- a session -----------------------------------------------------------------------------------------------

    /// `start`: a session begun on the deck and target chosen, or the one under way carried on.
    pub fn start(&mut self) {
        if self.running() || self.teach.exam_running() || self.stand.is_none() || self.thinking {
            return;
        }
        let now = (self.clock)();
        let (pin, calibrates) = (self.pinned, self.teach.mode == Mode::Calibration);
        let stamp = library::base36(u64::try_from(now).unwrap_or(0));
        let id = format!("{}{stamp}", if calibrates { "cal" } else { "s" });
        self.thinking = self.ask(Box::new(move |t| {
            let begun = begin(t, pin, now, calibrates);
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.thinking = false;
                match begun {
                    Ok(Begun { next, set, state }) => {
                        s.session = Some(Session { id, began: now, ..Session::default() });
                        (s.answers, s.lasted, s.reading, s.asking, s.fatigue) = (0, 0, None, None, None);
                        s.marks = TrialMarks::default();
                        s.teach.begin(set);
                        s.view = View::Trial;
                        s.judging_begins(state, now);
                        s.offer(app, next, judging::Arrival::First);
                    }
                    Err(thrown) => app.failed(format!("The session could not begin: {}", why(&thrown))),
                }
            })
        }));
    }

    fn show(&mut self, dealt: Dealt) {
        self.drawn = (0, 0);
        self.beside(&dealt.proposal);
        self.dealt = Some(dealt);
        let now = (self.clock)();
        if let Some(session) = &mut self.session {
            session.shown_at = now;
        }
    }

    /// One more card off your deck for an effect that draws, or off theirs.
    pub fn draw(&mut self, theirs: bool) {
        let Some(dealt) = self.dealt.as_ref().filter(|_| self.asking.is_none()) else { return };
        let more = dealt.more(self.drawn);
        if theirs && more.1 {
            self.drawn.1 += 1;
        } else if !theirs && more.0 {
            self.drawn.0 += 1;
        }
    }

    /// The hand on screen answered on the five-point scale.
    pub fn answer(&mut self, answer: Answer) {
        self.commit(true, move |t, p, given| match (p, &mut t.run) {
            (Proposal::Rate(p), Some(run)) => run.answer(p, answer, given).map(Some),
            _ => Ok(None),
        });
    }

    /// One of the two hands on screen chosen.
    pub fn prefer(&mut self, left: bool) {
        self.commit(false, move |t, p, given| match (p, &mut t.run) {
            (Proposal::Compare(p), Some(run)) => run.prefer(p, left, given).map(Some),
            _ => Ok(None),
        });
    }

    fn commit(
        &mut self,
        rates: bool,
        record: impl for<'b, 'c> FnOnce(&mut Table<'b, 'c>, &Proposal, &Given<'_>) -> Result<Option<StoredTrial>, Thrown>
        + Send
        + 'static,
    ) {
        let (Some(dealt), Some(session)) = (&self.dealt, &self.session) else { return };
        if self.asking.is_some() || self.thinking || dealt.rates() != rates {
            return;
        }
        let now = (self.clock)();
        let (p, draws) = (dealt.proposal.clone(), dealt.seen(self.drawn));
        let marks = if rates { self.marks.clone() } else { TrialMarks::default() };
        let (of, id, ms) = (session.id.clone(), format!("{}-{}", session.id, session.given), now - session.shown_at);
        let (mode, set, saw_ai) = (self.mode_word(), self.teach.after(), self.saw_ai());
        self.thinking = self.ask(Box::new(move |t| {
            let given = Given { id: &id, at: now, ms: Some(ms), session: Some(&of), saw_ai, mode, draws, marks };
            let kept = match record(t, &p, &given) {
                Ok(Some(kept)) => kept,
                Ok(None) => return Box::new(|s, _| s.thinking = false),
                Err(thrown) => return Box::new(move |s, app| s.failed(app, "The answer could not be fitted", &thrown)),
            };
            let failed = t.save();
            let log = t.kept().clone();
            // A calibration set done has nothing more to show.
            let next = match set {
                teach::After::Done => Ok(None),
                teach::After::Chosen => next(t, None).map(Some),
                teach::After::Set(p) => next(t, Some(*p)).map(Some),
            };
            let mine = || log.trials.iter().filter(|t| t.session.as_deref() == Some(&*of) && t.judge == PERSON);
            let pace: Vec<Option<i64>> = mine().map(|t| t.ms).collect();
            let surprised: Vec<bool> = mine().map(|t| t.surprised.is_some()).collect();
            let fatigue = shootout_reasons::fatigue(&pace, &surprised);
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.log = Some(log);
                if let Some(why) = failed {
                    app.failed(format!("The answer could not be written: {why}"));
                }
                s.answered(app, kept, next, fatigue);
            })
        }));
    }

    fn failed(&mut self, app: &mut App, what: &str, thrown: &Thrown) {
        self.thinking = false;
        app.failed(format!("{what}: {}", why(thrown)));
    }

    /// The hand answered as `kept`, and what comes after it.
    fn answered(
        &mut self,
        app: &mut App,
        kept: StoredTrial,
        next: Result<Option<(Dealt, Settled)>, Thrown>,
        fatigue: Option<(FatigueKind, String)>,
    ) {
        self.thinking = false;
        self.last = Some(kept.id.clone());
        self.teach.answered(&kept);
        self.judged_by_hand(&kept);
        let Some(session) = &mut self.session else { return };
        session.given += 1;
        match next {
            Err(thrown) => self.failed(app, "The answer could not be fitted", &thrown),
            Ok(None) => self.set_done(app),
            Ok(Some(next)) => self.offer(app, next, judging::Arrival::After(Box::new(kept), fatigue)),
        }
    }

    /// The hand chosen comes up: a session's first, or after an answer.
    fn arrives(&mut self, _: &mut App, (next, settled): (Dealt, Settled), after: judging::Arrival) {
        self.settled = Some(settled);
        let judging::Arrival::After(kept, fatigue) = after else { return self.show(next) };
        let (kept, clock) = (*kept, (self.clock)());
        let Some(session) = &mut self.session else { return };
        self.marks = TrialMarks::default();
        self.fatigue = fatigue.filter(|(kind, _)| Some(*kind) != session.seen);
        self.answers += 1;
        self.lasted = clock - session.began;
        self.reading = None;
        // An answer the model did not expect: one short "why?" before the next hand, at most once in five.
        if let Some(chance) = kept.surprised.filter(|_| shootout_reasons::may_ask(session.since)) {
            session.since = Some(0);
            session.held = Some(next);
            self.asking = Some(WhyAsk {
                question: shootout_reasons::surprise_words(chance),
                tags: kept.tags.clone(),
                decisive: kept.decisive,
                note: String::new(),
                trial: kept,
            });
        } else {
            session.since = session.since.map(|n| n + 1);
            self.show(next);
        }
    }

    // ---- why, in the person's words ------------------------------------------------------------------------------

    /// Whether a hand to rate is on screen, or the surprise question is about one.
    fn explains(&self) -> bool {
        match &self.asking {
            Some(asking) => asking.trial.kind == RATE,
            None => self.running() && self.dealt.as_ref().is_some_and(Dealt::rates),
        }
    }

    /// A reason put on the hand on screen, or taken off; on the answered one while the surprise question waits.
    pub fn toggle_tag(&mut self, tag: &str) {
        if !self.explains() {
            return;
        }
        let tags = self.asking.as_mut().map_or(&mut self.marks.tags, |asking| &mut asking.tags);
        *tags = shootout_reasons::toggled(tags, tag);
    }

    /// `card` marked as the one that decided the hand, or no longer.
    pub fn mark_deciding(&mut self, card: i32) {
        if !self.explains() {
            return;
        }
        let deciding = self.asking.as_mut().map_or(&mut self.marks.decisive, |asking| &mut asking.decisive);
        *deciding = (*deciding != Some(card)).then_some(card);
    }

    /// The keys' way to it: the next card of the hand, each once however many copies it holds, then none.
    pub fn cycle_deciding(&mut self) {
        let held = match (&self.asking, &self.dealt) {
            (Some(asking), _) if asking.trial.kind == RATE => asking.trial.hand.clone(),
            (None, Some(dealt)) if dealt.rates() => {
                let shown = dealt.mine(self.drawn.0);
                shown.opening.into_iter().chain(shown.draw).collect()
            }
            _ => return,
        };
        let mut hand: Vec<i32> = Vec::new();
        for card in held {
            if !hand.contains(&card) {
                hand.push(card);
            }
        }
        let deciding = self.asking.as_mut().map_or(&mut self.marks.decisive, |asking| &mut asking.decisive);
        *deciding = match *deciding {
            None => hand.first().copied(),
            Some(card) => hand.iter().position(|c| *c == card).and_then(|at| hand.get(at + 1)).copied(),
        };
    }

    /// The surprise question closed: with `keep` what was said goes on the hand and beside it; either way the next comes up.
    pub fn close_why(&mut self, keep: bool) {
        let Some(asking) = self.asking.take() else { return };
        let next = self.session.as_mut().and_then(|session| session.held.take());
        let said = neue_core::kotlin::trim(&asking.note).to_string();
        let reasons = !asking.tags.is_empty() || asking.decisive.is_some();
        if keep && (reasons || !said.is_empty()) {
            let at = (self.clock)();
            let WhyAsk { trial, question, tags, decisive, .. } = asking;
            self.amend("The answer could not be written", move |t| {
                let card = decisive.map(|card| t.bench.canonical(card));
                let Some(run) = &mut t.run else { return };
                if reasons {
                    run.mark(&trial.id, &tags, card);
                }
                if !said.is_empty() {
                    let note = TrialNote { trial: trial.id, text: said, at, question: Some(question) };
                    run.amend(|mut log| {
                        log.notes.push(note);
                        log
                    });
                }
            });
        }
        if let Some(next) = next {
            self.show(next);
        }
    }

    /// The surprise question's few words.
    pub fn why_note(&mut self, words: &str) {
        if let Some(asking) = &mut self.asking {
            asking.note = first(words, shootout_reasons::NOTE_MAX as usize);
        }
    }

    /// The fatigue line put away until the answers say something else.
    pub fn carry_on(&mut self) {
        if let (Some(session), Some((kind, _))) = (&mut self.session, self.fatigue.take()) {
            session.seen = Some(kind);
        }
    }

    // ---- the log -------------------------------------------------------------------------------------------------

    /// The log changed in what is not an answer, and written: what `failed` says when it could not be.
    fn amend(&mut self, failed: &'static str, change: impl for<'b, 'c> FnOnce(&mut Table<'b, 'c>) + Send + 'static) {
        self.ask(Box::new(move |t| {
            change(t);
            let why = t.save();
            let log = t.kept().clone();
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.log = Some(log);
                if let Some(why) = why {
                    app.failed(format!("{failed}: {why}"));
                }
            })
        }));
    }

    /// The same where no hand is changed, whichever has the log (`Shootouts.amend`).
    pub(super) fn amend_log(&mut self, change: impl FnOnce(&mut ShootoutLog) + Send + 'static) {
        self.amend("The note could not be written", move |t| {
            let changed = |mut log: ShootoutLog| {
                change(&mut log);
                log
            };
            match &mut t.run {
                Some(run) => run.amend(changed),
                None => t.log = changed(t.log.clone()),
            }
        });
    }

    /// The answer to `t` made `to`, and the ratings read again from every hand.
    pub fn adjust(&mut self, t: &StoredTrial, to: &str) {
        let (id, to, at) = (t.id.clone(), to.to_string(), (self.clock)());
        self.rewrite("The answer could not be changed", move |log| (log.adjusted(&id, &to, at), None));
    }

    /// `t` erased, with Ai's answers to it and its notes, and the ratings read again; the note that says so puts it back.
    pub fn erase(&mut self, t: &StoredTrial) {
        let id = t.id.clone();
        self.rewrite("The hand could not be erased", move |log| {
            let gone = log.erased(&[&id]);
            (Some(gone.log.clone()), Some(gone))
        });
    }

    fn rewrite(
        &mut self,
        failed: &'static str,
        change: impl FnOnce(&ShootoutLog) -> (Option<ShootoutLog>, Option<shootout_log::Erasure>) + Send + 'static,
    ) {
        let shows = self.view == View::Results && self.session.is_none();
        self.ask(Box::new(move |t| {
            let (Some(next), gone) = change(t.kept()) else { return Box::new(|_, _| ()) };
            let changed = if let Some(run) = &mut t.run {
                run.rewrite(|_| next)
            } else {
                t.log = next;
                Ok(())
            };
            let why_not = t.save();
            let read = changed.and_then(|()| match &t.run {
                Some(run) => run.settled().map(|settled| (Some(settled), None)),
                None if shows => results(t, &[]).map(|read| (None, Some(read))),
                None => Ok((None, None)),
            });
            let log = t.kept().clone();
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.log = Some(log);
                match (read, why_not) {
                    (Err(thrown), _) => app.failed(format!("{failed}: {}", why(&thrown))),
                    (_, Some(why)) => app.failed(format!("{failed}: {why}")),
                    (Ok((settled, read)), None) => {
                        s.settled = settled.or(s.settled);
                        if let Some((results, reasons)) = read {
                            s.reads += 1;
                            (s.results, s.reasons) = (Some(results), reasons);
                        }
                        if let Some(gone) = gone {
                            app.notes.say(erased(gone));
                        }
                    }
                }
                s.read_progress(app);
                if let Some(listed) = s.behind.take() {
                    s.list(listed.behind);
                }
            })
        }));
    }

    /// The hands behind a number, listed once they are read.
    pub fn list(&mut self, behind: Behind) {
        self.behind = Some(Listed { behind: behind.clone(), pattern: None, trials: None });
        let classes = self.classes.clone();
        self.ask(Box::new(move |t| {
            let bench = t.bench;
            let trials: Vec<(StoredTrial, bool)> = bench
                .behind(&t.kept().trials, &behind, &classes)
                .into_iter()
                .map(|trial| {
                    let older = bench.under_older_plan(&trial);
                    (trial, older)
                })
                .collect();
            let pattern = match &behind {
                Behind::Pattern(key, _) => {
                    shootout_patterns::PatternSorter::new(bench, &[]).pattern(key).map(|p| p.words)
                }
                _ => None,
            };
            Box::new(move |s: &mut Shootouts, _: &mut App| {
                if let Some(listed) = s.behind.as_mut().filter(|listed| listed.behind == behind) {
                    (listed.trials, listed.pattern) = (Some(trials), pattern);
                }
            })
        }));
    }

    // ---- the results ---------------------------------------------------------------------------------------------

    /// The session ended, every answer kept, and its results shown.
    pub fn stop(&mut self) {
        // While Ai judges alone the person waits on nothing: they may stop, and what it was asked is let go of.
        if self.teach.routing {
            self.judging_ends();
        }
        if self.session.is_some() && !self.thinking {
            self.show_results();
        }
    }

    /// The results of the deck and target chosen, read from every hand kept.
    pub fn show_results(&mut self) {
        if self.stand.is_none() || self.thinking {
            return;
        }
        let pin = self.pinned;
        self.end();
        self.view = View::Results;
        let (classes, deck) = (self.classes.clone(), self.read_deck().map(String::from));
        self.thinking = self.ask(Box::new(move |t| {
            if t.run.is_none() {
                t.pinned = pin;
            }
            let read = results(t, &classes);
            let classifiers = deck.map(|deck| t.classifiers(&deck)).unwrap_or_default();
            t.end();
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.thinking = false;
                s.classifiers = classifiers;
                match read {
                    Ok((results, reasons)) => {
                        if let Some(deck) = s.read_deck().map(String::from) {
                            let opponent = s.opponent_id.clone().unwrap_or_default();
                            s.rates.insert((deck, opponent), results.win_rates.clone());
                        }
                        s.reads += 1;
                        (s.results, s.reasons) = (Some(results), reasons);
                    }
                    Err(thrown) => app.failed(format!("The results could not be read: {}", why(&thrown))),
                }
                s.read_progress(app);
            })
        }));
    }

    /// `groupByCode(name)`: the opening patterns read again with a classifier's classes, or without any. Said in a note when
    /// it cannot.
    pub fn group_by_code(&mut self, app: &mut App, name: Option<String>) {
        let Some(deck) = self.read_deck().filter(|_| self.stand.is_some() && !self.thinking).map(String::from) else {
            return;
        };
        let sorts = match name.is_some().then(|| Sorts::of(app)).transpose() {
            Ok(sorts) => sorts,
            Err(why) => return app.failed(format!("Ai's code did not sort the hands: {why}")),
        };
        self.thinking = self.ask(Box::new(move |t| {
            let sorted = match (&name, &sorts) {
                (Some(name), Some(sorts)) => t
                    .read(|run| shootout_patterns::hands_to_classify(run, &t.kept().trials))
                    .map_err(|thrown| why(&thrown).to_string())
                    .and_then(|hands| sorts.classify(&deck, name, &hands)),
                _ => Ok(Vec::new()),
            };
            let read = sorted.map(|classes| (t.read(|run| run.results(&classes)), classes));
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                s.thinking = false;
                match read {
                    Err(why) => app.failed(format!("Ai's code did not sort the hands: {why}")),
                    Ok((read, classes)) => {
                        (s.by_code, s.classes) = (name, classes);
                        match read {
                            Ok(results) => s.results = Some(results),
                            Err(thrown) => app.failed(format!("The results could not be read: {}", why(&thrown))),
                        }
                    }
                }
            })
        }));
    }

    /// The results, or back from them.
    pub fn toggle_results(&mut self) {
        if self.view == View::Results { self.view = View::Setup } else { self.show_results() }
    }

    fn end(&mut self) {
        self.session = None;
        (self.dealt, self.reading, self.asking, self.fatigue) = (None, None, None, None);
        self.marks = TrialMarks::default();
        self.judging_ends();
        if self.view == View::Trial {
            self.view = View::Setup;
        }
    }

    // ---- the rubric ----------------------------------------------------------------------------------------------

    /// The opponent's name, as the rubric's title says it.
    pub fn opponent_name(&self) -> Option<&str> {
        self.stand.as_ref()?.opponent.as_deref()
    }

    /// A rule put in the rubric, or taken out of it (`changeRubric`).
    pub fn rule(&mut self, app: &mut App, entry: &str, add: bool) {
        let Some((deck, opponent)) = self.target() else { return };
        let path = shootout_paths::rubric(&deck, opponent.as_deref());
        // As it is on the disk now, whoever wrote in it since the page read it (B1345).
        let Ok(now) = to_change(app, &path) else {
            return app.failed("The rubric could not be read, so nothing is written over it.");
        };
        let doc = rubric::read(now.as_deref(), &self.deck_name, self.opponent_name());
        let next = if add {
            match rubric::add(&doc, entry) {
                MemoryWrite::Done(doc, _) => doc,
                MemoryWrite::Refused(why) => return app.note(why),
            }
        } else {
            let mut doc = doc;
            doc.entries.retain(|e| e != entry);
            doc
        };
        let text = next.render();
        if let Some(why) = app.folder.as_ref().and_then(|root| worker::write(root, &path, &text)) {
            return app.failed(format!("The rubric could not be written: {why}"));
        }
        // The person's own, whatever an interview that is under way wrote beside it: its review never takes this back.
        review::by_hand(app, &format!("../{path}"), now.as_deref(), &text);
        self.teach.rubric = Some(text);
    }

    /// `rubricChanged()`: the page's rubric read again.
    pub(crate) fn rubric_changed(&mut self, app: &App) {
        let Some((deck, opponent)) = self.target() else { return };
        self.teach.rubric = text(app, &shootout_paths::rubric(&deck, opponent.as_deref()));
    }

    /// The rubric at `path` made `text`, and the page's with it when it is that one: an interview may be about another matchup.
    pub(crate) fn keep_rubric(&mut self, app: &mut App, path: &str, text: &str) -> Result<(), String> {
        let Some(root) = &app.folder else { return Err("there is no folder to keep it in".into()) };
        worker::write(root, path, text).map_or(Ok(()), Err)?;
        self.rubric_changed(app);
        Ok(())
    }

    // ---- from a card to the builder and Siding ---------------------------------------------------------------------

    /// "Try −1" and "Try +1": the builder on this deck, the card's copy picked out.
    pub fn try_in_builder(&self, app: &mut App, passcode: i32) {
        let Some(deck) = self.read_deck().map(String::from) else { return };
        library::open_kept(app, &deck);
        if app.builder.deck_id.as_ref() != Some(&deck) {
            return;
        }
        let state = &app.builder;
        let own = |id: &neue_core::model::card::CardId| state.cards.by_id(*id).map_or(id.0, |card| card.id.0);
        if let Some(at) = state.deck.main.iter().position(|id| own(id) == passcode) {
            let held = state.deck.main[at];
            app.builder.selection = Some(crate::builder::Selection::InDeck(held, DeckSection::Main, at));
        }
    }

    /// Whether "Side it out" can open.
    pub fn can_side(&self) -> bool {
        self.read_deck().is_some() && self.opponent_id.is_some() && self.siding_target.is_some()
    }

    /// "Side it out": Siding on this matchup, one copy of the card marked out for the turn it was called in.
    pub fn side_out(&self, app: &mut App, passcode: i32, first: bool) {
        let (Some(deck), Some(target), Some(input)) = (self.read_deck(), &self.siding_target, &self.input) else {
            return;
        };
        let held = input.deck.main.iter().copied().find(|id| input.canonical(id.0) == passcode);
        let card = held.unwrap_or(neue_core::model::card::CardId(passcode));
        let turn = if first { Turn::First } else { Turn::Second };
        app.with(|webs: &mut Webs, app| {
            webs.siding_out = Some((turn, card));
            webs.side(app, deck, Some(target));
        });
    }

    // ---- what the threads say ------------------------------------------------------------------------------------

    /// What has come back taken in. Whether anything had.
    fn take(&mut self, app: &mut App) -> bool {
        let mut any = false;
        while let Some(then) = self.line.as_mut().and_then(Line::take) {
            then(self, app);
            any = true;
        }
        while let Some(then) = self.versus.line.as_mut().and_then(Line::take) {
            then(self, app);
            any = true;
        }
        self.left_lines();
        while let Some(then) = self.left.iter_mut().find_map(|left| left.line.take()) {
            then(self, app);
            any = true;
        }
        any
    }

    /// The page shown with hands answered already, by what `plays` does with a session made with `seed` (`demo`): a picture's
    /// way in, and never the app's own. Nothing of it is written.
    pub fn stage(
        &mut self,
        seed: i64,
        show: View,
        plays: impl for<'b, 'c> FnOnce(
            Run<'b, 'c>,
            &dyn Fn(ShootoutLog) -> Result<Run<'b, 'c>, Thrown>,
        ) -> Result<Run<'b, 'c>, Thrown>
        + Send
        + 'static,
    ) {
        self.ask(Box::new(move |t| {
            let bench = t.bench;
            let again = |log: ShootoutLog| Run::new(bench, log, None, seed, true);
            let staged = again(t.log.clone()).and_then(|run| plays(run, &again)).and_then(|run| {
                t.run = Some(run);
                match show {
                    View::Trial => next(t, None).map(|(dealt, settled)| (Some((dealt, settled)), None)),
                    View::Results => {
                        let read = results(t, &[]);
                        t.end();
                        read.map(|read| (None, Some(read)))
                    }
                    _ => {
                        t.end();
                        Ok((None, None))
                    }
                }
            });
            let log = t.kept().clone();
            Box::new(move |s: &mut Shootouts, app: &mut App| {
                (s.log, s.view) = (Some(log), show);
                match staged {
                    Ok((dealt, read)) => {
                        if let Some((dealt, settled)) = dealt {
                            s.session = Some(Session { id: "staged".to_string(), ..Session::default() });
                            s.settled = Some(settled);
                            s.show(dealt);
                        }
                        if let Some((results, reasons)) = read {
                            s.reads += 1;
                            (s.results, s.reasons) = (Some(results), reasons);
                        }
                    }
                    Err(thrown) => app.failed(why(&thrown)),
                }
                s.read_progress(app);
            })
        }));
    }

    /// Everything asked for waited for and taken in: what a picture and a test have in place of a window to be woken.
    pub fn settle(&mut self, app: &mut App) {
        loop {
            let own =
                self.line.as_mut().and_then(Line::wait).or_else(|| self.versus.line.as_mut().and_then(Line::wait));
            let then = own.or_else(|| self.left.iter_mut().find_map(|left| left.line.wait()));
            let Some(then) = then else { return };
            then(self, app);
        }
    }

    /// A deck deleted: its hands go with it.
    pub fn forget_deck(&mut self, app: &App, id: &str) {
        self.forget_exam(id);
        self.forget_comparing(id);
        if self.deck(app) == Some(id) || self.read_deck() == Some(id) {
            // What Ai does on another deck's hands goes on, on the page's own thread too: it may follow the builder to the deck that
            // is gone, and have read nothing of it yet under the exam.
            self.leaves_line();
            let (asks, ablation) = (std::mem::take(&mut self.asks).goes_on(), std::mem::take(&mut self.ablation));
            let exam = self.teach.exam.take().filter(|exam| exam.running);
            let (rates, left) = (std::mem::take(&mut self.rates), std::mem::take(&mut self.left));
            *self = Shootouts { clock: self.clock, rates, asks, ablation, left, ..Shootouts::make(app) };
            self.teach.exam = exam;
        }
    }
}

/// The first `most` of `words`, counted as Kotlin counts them (`take`), a letter of two never halved.
fn first(words: &str, most: usize) -> String {
    let mut units = 0;
    let fits = |c: &char| {
        units += c.len_utf16();
        units <= most
    };
    words.chars().take_while(fits).collect()
}

/// What was erased of hands the page is on no more put back among them, where they are kept. Why it could not be, in words.
fn back_in_its_file(app: &App, gone: &shootout_log::Erasure) -> Option<String> {
    let path = shootout_paths::file(&gone.log.deck, gone.log.opponent.as_deref());
    let there = match kept(app, &path) {
        Ok(there) => there?,
        Err(why) => return Some(why),
    };
    match shootout_log::encode(&there.restored(gone)) {
        Ok(text) => worker::write(app.folder.as_ref()?, &path, &text),
        Err(why) => Some(format!("{why}")),
    }
}

/// The note that a hand was erased, and the way to have it back.
fn erased(gone: shootout_log::Erasure) -> Note {
    let gone = Arc::new(gone);
    Note::new("Hand erased.")
        .with("Undo", move |app| {
            let failed = "The hand could not be put back";
            // A deck that can be dealt no more leaves its hands on the page and nobody to ask.
            let its = |s: &Shootouts| {
                s.line.is_some()
                    && s.log
                        .as_ref()
                        .is_some_and(|log| (&log.deck, &log.opponent) == (&gone.log.deck, &gone.log.opponent))
            };
            let back = Arc::clone(&gone);
            let here = app.with(|s: &mut Shootouts, _| {
                let here = its(s);
                if here {
                    s.rewrite(failed, move |log| (Some(log.restored(&back)), None));
                }
                here
            });
            // The page is on another deck's hands by now, or another opponent's: it goes among those it was of (B1316).
            if let Some(why) = (!here).then(|| back_in_its_file(app, &gone)).flatten() {
                app.failed(format!("{failed}: {why}"));
            }
        })
        .lasting(10_000)
}

/// The results, and what the person said of the hands they read.
fn results(t: &Table<'_, '_>, classes: &[(String, String)]) -> Result<(ShootoutResults, Reasons), Thrown> {
    let read = t.read(|run| run.results(classes))?;
    Ok((read, Reasons::of(t.bench, &t.kept().trials)))
}

/// The hand after the one answered: a set's own, or the one that would teach the most; and how much is known now.
fn next(t: &mut Table<'_, '_>, of_set: Option<Proposal>) -> Result<(Dealt, Settled), Thrown> {
    let bench = t.bench;
    let run = t.run.as_mut().ok_or_else(|| Thrown { class: "IllegalStateException", message: "no session".into() })?;
    let p = match of_set {
        Some(p) => p,
        None => run.next_proposal()?,
    };
    Ok((Dealt::of(bench, &p, false)?, run.settled()?))
}

/// A session begun: its first hand, the set it goes through when it calibrates, and how far Ai is trusted.
struct Begun {
    next: (Dealt, Settled),
    set: Option<Vec<Proposal>>,
    state: TrustState,
}

fn begin(t: &mut Table<'_, '_>, pin: Option<Stratum>, now: i64, calibrates: bool) -> Result<Begun, Thrown> {
    let run = Run::new(t.bench, t.log.clone(), pin, now, true)?;
    let set = if calibrates { Some(teach::set(&run, now)?) } else { None };
    let state = judging::trusted(&run);
    t.run = Some(run);
    let first = set.as_ref().and_then(|set| set.first().cloned());
    Ok(Begun { next: next(t, first)?, set, state })
}

/// The deck's other files of hands, counted, and whether any of its matchups has a rubric (`deckElsewhere`); `mine` is the
/// file on the page.
fn elsewhere(app: &App, deck: &str, mine: &str) -> (Tally, bool) {
    let folder = shootout_paths::folder(deck);
    let Some(root) = &app.folder else { return (Tally::default(), false) };
    let files = root.files(&folder).unwrap_or_default();
    // Its own files alone, not card against card's below them.
    let here: Vec<&String> = files
        .iter()
        .filter(|f| f.strip_prefix(&*folder).is_some_and(|n| !n.trim_start_matches('/').contains('/')))
        .collect();
    let mut tally = Tally::default();
    for file in here.iter().filter(|f| **f != mine && shootout_paths::is_log(f.rsplit('/').next().unwrap_or(f))) {
        if let Some(log) = shootout_log::decode(text(app, file).as_deref()) {
            tally = tally.plus(teach_steps::tally(&log));
        }
    }
    let ruled = |f: &&&String| f.ends_with(shootout_paths::RUBRIC) && root.read(f).is_ok_and(|bytes| !bytes.is_empty());
    (tally, here.iter().any(|f| ruled(&f)))
}

/// What Shootout's threads found taken in, when a page has asked for it. Whether anything drawn changed.
pub(crate) fn follow(app: &mut App) -> bool {
    if app.held::<Shootouts>().is_none() {
        return false;
    }
    let took = app.with(|s: &mut Shootouts, app| {
        let took = s.take(app);
        let heard = s.hear(app);
        s.read_what_came(app) || took || heard
    });
    beside(app) || took
}

/// The results of the builder's deck, for the card read beside it (`CardWorth`).
pub(crate) struct Judged {
    pub opponent: Option<String>,
    pub results: Rc<ShootoutResults>,
    /// Which reading they are.
    read: u32,
}

/// The builder's card column told of the results on the page while they are its deck's. Whether that changed.
fn beside(app: &mut App) -> bool {
    let deck = app.builder.deck_id.as_deref();
    let s = app.held::<Shootouts>().filter(|s| deck.is_some() && s.read_deck() == deck);
    let now = s.and_then(|s| Some((s, s.results.as_ref()?)));
    if now.map(|(s, _)| s.reads) == app.builder.judged.as_ref().map(|j| j.read) {
        return false;
    }
    let judged = now.map(|(s, r)| Judged {
        opponent: s.opponent_name().map(String::from),
        results: Rc::new(r.clone()),
        read: s.reads,
    });
    app.builder.judged = judged;
    true
}

/// What a comparison's kept choice says (`StoredTrial.LEFT`).
pub fn chose_left(t: &StoredTrial) -> bool {
    t.prefer.as_deref() == Some(LEFT)
}

/// A deck's hands copied with it (`carryMeasurements`), each log saying whose it is now; nothing where the copy has some.
/// The first the folder would not take is said; the rest are written all the same.
pub(crate) fn carry(root: &neue_profile::DataRoot, from: &str, to: &str) -> Result<(), String> {
    let mut all_kept = Ok(());
    let (from, into) = (shootout_paths::folder(from), shootout_paths::folder(to));
    if !root.files(&into).unwrap_or_default().is_empty() {
        return all_kept;
    }
    for file in root.files(&from).unwrap_or_default() {
        let Some(name) = file.strip_prefix(&*from).map(|n| n.trim_start_matches('/')) else { continue };
        if name.contains('/') || name.strip_suffix(".json").is_none() {
            continue;
        }
        let Some(log) = root.read(&file).ok().and_then(|bytes| String::from_utf8(bytes).ok()) else { continue };
        let Some(log) = shootout_log::decode(Some(&log)) else { continue };
        if let Ok(text) = shootout_log::encode(&ShootoutLog { deck: to.to_string(), ..log }) {
            all_kept = all_kept.and(worker::write(root, &format!("{into}/{name}"), &text).map_or(Ok(()), Err));
        }
    }
    all_kept
}

/// Other files may be in the place of those the page read: they are read again.
pub fn read_again(app: &mut App) {
    if app.held::<Shootouts>().is_some() {
        app.with(|s: &mut Shootouts, _| s.came = Came::Files);
        follow(app);
    }
}

/// A deck deleted: everything kept of its hands goes.
pub(crate) fn forget(app: &mut App, id: &str) {
    if let Some(root) = &app.folder {
        for file in root.files_and_halves(&shootout_paths::folder(id)).unwrap_or_default() {
            let _ = root.remove_file(&file);
        }
    }
    if app.held::<Shootouts>().is_some() {
        app.with(|s: &mut Shootouts, app| s.forget_deck(app, id));
    }
}

/// What a note is kept with, for the parts.
fn then(does: impl FnOnce(&mut Shootouts, &mut App) + Send + 'static) -> Then {
    Box::new(does)
}
