//! Simulated series (`duel/Series.kt`, G2.md §5): two versions of the builder's deck played in best-of-three matches against the
//! field of its web, by the search in use at Fast, a few matches at a time on threads of their own, each kept in
//! `duel/series/` as it ends. The person starts one; stopped, what was played stays, read as far as it goes.
//!
//! The runs of other days are read only as Ai asks for them ([`Series::reader`]).

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use neue_core::ai::evidence::ledger;
use neue_core::duel::effects::goldfish::goldfish;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::mapper::compare::version_compare::DeckChange;
use neue_core::duel::matches::match_table::PAIRING;
use neue_core::duel::matches::series::match_series::{self, Rig, SeriesDeck};
use neue_core::duel::matches::series::series_compare::{
    self, FLOOR, Job, OpponentRun, SeriesCoverage, SeriesOpponent, SeriesRun,
};
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::seat_door::DoorPlayer;
use neue_core::duel::search::worlds::Prior;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{DeckSiding, SidePlan, Turn};

use crate::effects::{Effects, Recipe};
use crate::library::now;
use crate::pages::duel::reviews::version_in_use;
use crate::pages::duel::store::{Kept, Store};
use crate::shell::{App, Held};
use crate::webs::{self, Webs};
use crate::work::{self, Came, STACK, Tell, Work};

/// `MAX_WORKERS`: at most this many matches at once: the search is heavy, and the window must stay smooth.
const MAX_WORKERS: usize = 4;

/// The field a comparison plays (`Series.Field`).
#[derive(Debug, Clone)]
pub struct Field {
    /// The web it is.
    pub web: Option<String>,
    /// Its other decks, with their shares and both sides' plans.
    pub opponents: Vec<SeriesOpponent>,
    /// How much of each deck the engine plays: the two versions, then the opponents, then the decks of the web that are a name
    /// without cards, which none plays.
    pub coverage: Vec<SeriesCoverage>,
}

impl Field {
    /// What is said of its decks that are a name without cards.
    pub(crate) fn left_out(&self) -> Option<String> {
        let names: Vec<&str> =
            self.coverage.iter().skip(2).filter(|c| c.copies == 0).map(|c| c.name.as_str()).collect();
        series_compare::left_out(&names, false)
    }
}

/// A comparison to be opened filled in: with a change of the deck, or against another saved one, by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Asked {
    Change(DeckChange),
    Deck(String),
}

/// What a series' threads tell the window.
enum Told {
    Kept(Box<SeriesRun>),
    Problem(String),
}

/// The series (`Series`).
pub struct Series {
    store: Store,
    runs: Vec<SeriesRun>,
    playing: Option<(String, Work<Told>)>,
    stopping: bool,
    /// Why one stopped.
    pub problem: Option<String>,
}

impl Held for Series {
    fn make(app: &App) -> Self {
        let store = Store::new(app.folder.clone());
        Series { store, runs: Vec::new(), playing: None, stopping: false, problem: None }
    }
}

/// What a series is played with: its run so far, the two versions and the field.
struct Plays {
    run: SeriesRun,
    versions: [SeriesDeck; 2],
    opponents: Vec<SeriesOpponent>,
    recipe: Recipe,
    pool: Arc<CardIndex>,
    version: SearchVersion,
    store: Store,
}

fn both(siding: Option<&DeckSiding>, id: &str, name: &str) -> (SidePlan, SidePlan) {
    let of = siding.and_then(|siding| siding.against(Some(id), Some(name)));
    of.map(|m| (m.plan(Turn::First).clone(), m.plan(Turn::Second).clone())).unwrap_or_default()
}

/// `field(me, meName, a, b, bDeckId, kit)`: the other decks of the web the builder's deck is in. Version B sides as the deck
/// `other` does when it is one, else as the deck itself; against an opponent `plans` names, as they say.
pub fn field(
    app: &App,
    versions: [&SeriesDeck; 2],
    other: Option<&str>,
    kit: &GoldfishKit,
    plans: &[(String, (SidePlan, SidePlan))],
) -> Field {
    let me = versions[0];
    let coverage = |deck: &SeriesDeck| SeriesCoverage::of(&deck.id, &deck.name, &deck.deck, kit);
    let mut out = Field { web: None, opponents: Vec::new(), coverage: versions.map(coverage).into() };
    let Some(held) = app.held::<Webs>() else { return out };
    let web = held.library().web_of(Some(&me.id));
    let siding = |id: &str| held.deck(id).map(|stored| webs::siding_of(app, stored));
    let mine = siding(&me.id);
    let theirs = other.filter(|id| *id != me.id).and_then(siding);
    let entries = web.iter().flat_map(|web| &web.entries);
    let mut names = Vec::new();
    for e in entries.filter(|e| !e.mine && e.deck_id != me.id && Some(&*e.deck_id) != other) {
        let Some(stored) = held.deck(&e.deck_id) else { continue };
        let name = &stored.entry.name;
        if webs::deck_of(app, stored).main.is_empty() {
            names.push(SeriesCoverage { deck: e.deck_id.clone(), name: name.clone(), written: 0, copies: 0 });
            continue;
        }
        let (first, second) = both(Some(&webs::siding_of(app, stored)), &me.id, &me.name);
        let deck = webs::deck_of(app, stored).clone();
        let planned = plans.iter().find(|(id, _)| *id == e.deck_id).map(|(_, plans)| plans.clone());
        out.opponents.push(SeriesOpponent {
            deck: SeriesDeck { id: e.deck_id.clone(), name: name.clone(), deck, first, second },
            share: f64::from(e.share.unwrap_or(1)).max(0.0),
            plans: vec![
                both(mine.as_ref(), &e.deck_id, name),
                planned.unwrap_or_else(|| both(theirs.as_ref().or(mine.as_ref()), &e.deck_id, name)),
            ],
        });
    }
    out.coverage.extend(out.opponents.iter().map(|o| coverage(&o.deck)));
    out.coverage.extend(names);
    out.web = web.map(|web| web.name.clone());
    out
}

/// `refusal(field)`: why it cannot be played.
pub fn refusal(field: &Field) -> Option<String> {
    if field.opponents.is_empty() {
        let why = "Put the deck in a web with the decks you expect to face (Format), and it plays them.";
        return Some(field.left_out().map_or_else(|| why.to_string(), |left| format!("{left} {why}")));
    }
    let thin = field.coverage.iter().take(2).find(|c| c.share() < FLOOR)?;
    Some(format!("The engine plays less than half of {}: write its cards' effects first.", thin.name))
}

impl Series {
    /// A run by its id.
    pub fn run(&self, id: &str) -> Option<&SeriesRun> {
        self.runs.iter().find(|run| run.id == id)
    }

    /// The one playing.
    pub fn playing(&self) -> Option<&str> {
        self.playing.as_ref().map(|(id, _)| id.as_str())
    }

    /// Whether it was asked to stop and is not over yet.
    pub fn stopping(&self) -> bool {
        self.stopping
    }

    /// `put(r)`: one put beside the rest, in memory alone.
    pub fn put(&mut self, run: SeriesRun) {
        self.runs.retain(|r| r.id != run.id);
        self.runs.push(run);
    }

    /// `readAll()`: every comparison kept, to be read on whichever thread asks; one that does not read is passed over.
    pub(crate) fn reader(&self) -> impl FnOnce() -> Vec<SeriesRun> + Send + use<> {
        let store = self.store.clone();
        move || {
            let files = store.list(series_compare::FOLDER, ".json");
            let read = files.into_iter().filter_map(|f| {
                match store.read(&format!("{}/{}", series_compare::FOLDER, f.name), series_compare::decode) {
                    Kept::Read(run) => Some(run),
                    Kept::None | Kept::Unread => None,
                }
            });
            read.collect()
        }
    }

    /// Those `kept` with the ones played since the app opened, which are further on; the newest first.
    pub(crate) fn beside(&self, mut kept: Vec<SeriesRun>) -> Vec<SeriesRun> {
        kept.retain(|run| self.run(&run.id).is_none());
        kept.extend(self.runs.iter().cloned());
        kept.sort_by_key(|run| std::cmp::Reverse(run.at));
        kept
    }

    /// `stop()`: the matches kept stay.
    pub fn stop(&mut self) {
        if let Some((_, work)) = &self.playing {
            work.stop();
            self.stopping = true;
        }
    }

    /// `start(deckId, a, b, label, field, pairs, kit)`: its id, unless one is playing already or it cannot begin.
    pub fn start(
        &mut self,
        app: &mut App,
        versions: [SeriesDeck; 2],
        label: &str,
        field: &Field,
        pairs: i32,
    ) -> Option<String> {
        if self.playing.is_some() {
            return None;
        }
        (self.problem, self.stopping) = (None, false);
        let version = version_in_use(&self.store);
        let print = |deck: &Deck| ledger::fingerprint(deck, Some(&|id| app.builder.cards.by_id(id)));
        let [a, b] = &versions;
        let at = now();
        let opponent = |o: &SeriesOpponent| OpponentRun {
            id: o.deck.id.clone(),
            name: o.deck.name.clone(),
            share: o.share,
            a: Vec::new(),
            b: Vec::new(),
        };
        let run = SeriesRun {
            id: format!("s{at}"),
            deck: a.id.clone(),
            label: label.to_string(),
            name_a: a.name.clone(),
            name_b: b.name.clone(),
            print_a: print(&a.deck),
            print_b: print(&b.deck),
            pairs,
            version: version.name(),
            strength: Strength::Fast.label().to_string(),
            opponents: field.opponents.iter().map(opponent).collect(),
            coverage: field.coverage.clone(),
            at,
            complete: false,
            pairing: PAIRING,
        };
        let id = run.id.clone();
        self.put(run.clone());
        let plays = Plays {
            run,
            versions,
            opponents: field.opponents.clone(),
            recipe: app.with(|e: &mut Effects, app| e.recipe(app)),
            pool: app.builder.cards.clone(),
            version,
            store: self.store.clone(),
        };
        match Work::begin("simulated series", app.waker.clone(), move |asked, tell| play(&plays, asked, tell)) {
            Ok(work) => self.playing = Some((id.clone(), work)),
            Err(why) => self.problem = Some(format!("The series stopped: {why}")),
        }
        self.playing.is_some().then_some(id)
    }

    fn take(&mut self) -> bool {
        let mut changed = false;
        while let Some(came) = self.playing.as_ref().and_then(|(_, work)| work.next()) {
            changed = true;
            match came {
                Came::Found(Told::Kept(run)) => self.put(*run),
                Came::Found(Told::Problem(why)) | Came::Died(why) => {
                    self.problem = Some(format!("The series stopped: {why}"));
                }
                Came::Over => (self.playing, self.stopping) = (None, false),
            }
        }
        changed
    }
}

/// What the series' threads told, taken in. Whether anything drawn changed.
pub(super) fn follow(app: &mut App) -> bool {
    app.held::<Series>().is_some() && app.with(|series: &mut Series, _| series.take())
}

/// What a run owes, shared between a few threads, each match written and told as it ends. The first that fails ends it.
fn play(p: &Plays, asked: &work::Asked, tell: &Tell<Told>) {
    let owed = Mutex::new(VecDeque::from(series_compare::owed(&p.run)));
    let kept = Mutex::new(p.run.clone());
    let failed = AtomicBool::new(false);
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let work = || {
        let kit = p.recipe.kit();
        while !asked.stopped() && !failed.load(Ordering::Relaxed) {
            let next = owed.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
            let Some(job) = next else { return Ok(()) };
            let Some(played) = one(p, &job, &kit, asked)? else { return Ok(()) };
            let mut run = kept.lock().unwrap_or_else(PoisonError::into_inner);
            *run = series_compare::with(&run, &job, played);
            let path = format!("{}/{}.json", series_compare::FOLDER, run.id);
            p.store.insist(&path, &series_compare::encode(&run)?)?;
            tell.say(Told::Kept(Box::new(run.clone())));
        }
        Ok::<(), String>(())
    };
    let guarded = || {
        let ran = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|why| {
            let words = why.downcast_ref::<&str>().map(ToString::to_string);
            Err(words.or_else(|| why.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a match died".into()))
        });
        if let Err(why) = ran
            && !failed.swap(true, Ordering::Relaxed)
        {
            tell.say(Told::Problem(why));
        }
    };
    thread::scope(|scope| {
        for _ in 0..goldfish::workers(cores).min(MAX_WORKERS) {
            let named = thread::Builder::new().name("a simulated match".to_string()).stack_size(STACK);
            if let Err(why) = named.spawn_scoped(scope, guarded)
                && !failed.swap(true, Ordering::Relaxed)
            {
                tell.say(Told::Problem(format!("no thread could be started: {why}")));
            }
        }
    });
}

/// The players of a match. Each seat guesses the other's hidden cards from what it is told is known of their deck, their lists
/// as registered, never the list they sided into: no deck is in reach here.
fn seats<'a>(version: &'a SearchVersion, asked: &'a work::Asked) -> impl FnMut(i32, &Deck) -> Box<dyn DoorPlayer> + 'a {
    move |_, known| {
        let list: Vec<i32> = known.main.iter().map(|id| id.0).collect();
        let asked = asked.clone();
        Box::new(SearchPlayer::new(
            Rc::new(move |_| Prior::Decklist { main: list.clone(), extra: Vec::new() }),
            Strength::Fast,
            Rc::new(move || asked.stopped()),
            version.clone(),
            Box::new(|_, _| {}),
        ))
    }
}

/// One match played whole; none when it was stopped in the middle.
fn one(
    p: &Plays,
    job: &Job,
    kit: &GoldfishKit,
    asked: &work::Asked,
) -> Result<Option<match_series::SeriesMatch>, String> {
    let is_extra = |id: CardId| p.pool.by_id(id).is_some_and(neue_core::model::card::Card::is_extra_deck);
    let rig = Rig { kit, is_extra: &is_extra, turns: match_series::TURNS };
    let against = &p.opponents[job.opponent];
    let mine = against.versus(job.version, &p.versions[job.version]);
    let mut players = seats(&p.version, asked);
    let stop = asked.clone();
    let stopped: match_series::Stopped = Rc::new(move || stop.stopped());
    let decks = [&mine, &against.deck];
    match_series::play_until(decks, (job.seed, job.opener), &rig, &mut players, None, &stopped)
        .map_err(|thrown| thrown.what.to_string())
}
