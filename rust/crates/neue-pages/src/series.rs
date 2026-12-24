//! Simulated series (`duel/Series.kt`; `docs/phases/G2.md`): two versions of a deck played in best-of-three matches against the
//! field of its web, by the app's own search at Fast, a few matches at a time on threads of their own, each kept as it ends in
//! `<data>/duel/series/<id>.json`. A run stopped keeps what it played. Nothing of them is ever one of the person's own games.

use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::sync::{Mutex, PoisonError};
use std::thread;

use neue_core::ai::evidence::ledger;
use neue_core::duel::effects::goldfish::goldfish;
use neue_core::duel::mapper::compare::compare_words;
use neue_core::duel::mapper::compare::version_compare::{self, DeckChange};
use neue_core::duel::matches::match_table;
use neue_core::duel::matches::series::match_series::{self, Rig, SeriesDeck, SeriesMatch, TURNS};
use neue_core::duel::matches::series::series_compare::{
    self, FLOOR, FOLDER, Job, OpponentRun, SeriesCoverage, SeriesOpponent, SeriesRun,
};
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version::SearchVersion;
use neue_core::duel::search::worlds::Prior;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{Matchup, SidePlan, Turn};
use neue_core::stored::generated::WebEntry;
use neue_profile::DataRoot;

use crate::effects;
use crate::library::now;
use crate::pages::duel::reviews::version_in_use;
use crate::pages::duel::store::{Kept, Store};
use crate::shell::{App, Held};
use crate::webs::{self, Webs};
use crate::work::{Asked, Came, Tell, Work};

/// At most this many matches at once: the search is heavy, and the window must stay smooth.
const MOST: usize = 4;
/// A search goes deep.
const STACK: usize = 64 << 20;

/// What a deck is played against.
#[derive(Debug, Clone)]
pub enum Against {
    /// The deck with a change made to it, called this.
    Change(DeckChange, String),
    /// Another deck, as it plays, its own plans in place of the first's.
    Deck(Box<SeriesDeck>),
}

/// `Series.Field`: whom a comparison plays, and what the engine plays of every deck.
#[derive(Debug, Clone)]
pub struct Field {
    /// The web they are of.
    pub web: Option<String>,
    /// The decks, their shares and both sides' plans.
    pub opponents: Vec<SeriesOpponent>,
    /// The two versions' first, then each opponent's.
    pub coverage: Vec<SeriesCoverage>,
    /// The other version; none where the change cannot be made.
    pub other: Option<SeriesDeck>,
    /// Why the change itself cannot be played fairly.
    pub unwritten: Option<String>,
}

impl Field {
    /// `refusal(field)`: why it cannot be played: no opponent, or a version the engine plays too little of.
    pub fn refusal(&self) -> Option<String> {
        if self.opponents.is_empty() {
            let words = "Put the deck in a web with the decks you expect to face (Format), and it plays them.";
            return Some(words.into());
        }
        let thin = self.coverage.iter().take(2).find(|c| c.share() < FLOOR)?;
        Some(format!("The engine plays less than half of {}: write its cards' effects first.", thin.name))
    }
}

/// What a run tells the window.
enum Told {
    /// The run with one match more.
    Kept(Box<SeriesRun>),
    /// It could not go on, or could not be written.
    Problem(String),
}

/// `Series`: every comparison kept, and the one that plays.
pub struct Series {
    store: Store,
    /// Every comparison, the newest first.
    pub runs: Vec<SeriesRun>,
    /// Files that are there and cannot be read.
    pub unread: usize,
    /// The one playing now.
    pub running: Option<String>,
    /// What went wrong with the last.
    pub problem: Option<String>,
    work: Option<Work<Told>>,
    /// The field being read, and as it was read.
    reading: Option<Work<Field>>,
    /// The field last read.
    pub field: Option<Field>,
}

impl Held for Series {
    fn make(app: &App) -> Self {
        let store = Store::new(app.folder.clone());
        let mut series = Series {
            store,
            runs: Vec::new(),
            unread: 0,
            running: None,
            problem: None,
            work: None,
            reading: None,
            field: None,
        };
        series.reload();
        series
    }
}

/// The folder a run needs, handed to threads.
struct Input {
    run: SeriesRun,
    versions: [SeriesDeck; 2],
    opponents: Vec<SeriesOpponent>,
    cards: Vec<Card>,
    root: Option<DataRoot>,
    version: SearchVersion,
    workers: usize,
}

impl Series {
    /// `reload()`: read again, unless one plays.
    pub fn reload(&mut self) {
        if self.running.is_some() {
            return;
        }
        (self.runs, self.unread) = (Vec::new(), 0);
        for file in self.store.list(FOLDER, ".json") {
            match self.store.read(&format!("{FOLDER}/{}", file.name), series_compare::decode) {
                Kept::Read(run) => self.runs.push(run),
                Kept::Unread => self.unread += 1,
                Kept::None => {}
            }
        }
        self.runs.sort_by_key(|r| std::cmp::Reverse(r.at));
    }

    /// A comparison by its id.
    pub fn run(&self, id: &str) -> Option<&SeriesRun> {
        self.runs.iter().find(|r| r.id == id)
    }

    /// The field is being read.
    pub fn reads(&self) -> bool {
        self.reading.is_some()
    }

    /// `field(…)`: whom `a` and what it is played against would meet, read off the frame's thread.
    pub fn read_field(&mut self, app: &App, a: &SeriesDeck, against: Against) {
        self.field = None;
        let other = if let Against::Deck(b) = &against { Some(b.id.as_str()) } else { None };
        let (web, opponents) = opponents(app, a, other);
        let (a, cards, root) = (a.clone(), app.builder.cards.cards().to_vec(), app.folder.clone());
        let begun = Work::begin("the field read", app.waker.clone(), move |_, tell| {
            tell.say(covered((web, opponents), &a, against, root.as_ref(), cards));
        });
        match begun {
            Ok(work) => self.reading = Some(work),
            Err(why) => self.problem = Some(why),
        }
    }

    /// The setup is put away: what was being read for it is not wanted.
    pub fn forget_field(&mut self) {
        (self.reading, self.field) = (None, None);
    }

    /// `start(…)`: the comparison begun, by its id; none when one plays already, or it cannot be.
    pub fn start(&mut self, app: &App, a: &SeriesDeck, label: &str, pairs: i32) -> Option<String> {
        if self.running.is_some() {
            return None;
        }
        let field = self.field.clone()?;
        let b = field.other.clone()?;
        self.problem = None;
        let version = version_in_use(&self.store);
        let find = |id: CardId| app.builder.cards.by_id(id);
        let print = |deck: &Deck| ledger::fingerprint(deck, Some(&find));
        let mut at = now();
        while self.run(&format!("s{at}")).is_some() {
            at += 1;
        }
        let met = |o: &SeriesOpponent| OpponentRun {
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
            opponents: field.opponents.iter().map(met).collect(),
            coverage: field.coverage.clone(),
            at,
            complete: false,
            pairing: match_table::PAIRING,
        };
        let input = Input {
            run: run.clone(),
            versions: [a.clone(), b],
            opponents: field.opponents,
            cards: app.builder.cards.cards().to_vec(),
            root: app.folder.clone(),
            version,
            workers: goldfish::workers(thread::available_parallelism().map_or(1, usize::from)).min(MOST),
        };
        let store = self.store.clone();
        match Work::begin("a simulated series", app.waker.clone(), move |asked, tell| play(&input, &store, asked, tell))
        {
            Ok(work) => self.work = Some(work),
            Err(why) => {
                self.problem = Some(why);
                return None;
            }
        }
        let id = run.id.clone();
        self.running = Some(id.clone());
        self.runs.insert(0, run);
        Some(id)
    }

    /// `stop()`: it ends where it stands; the matches kept stay.
    pub fn stop(&mut self) {
        if let Some(work) = &self.work {
            work.stop();
        }
    }

    /// `delete(id)`: a comparison let go, unless it plays. An id read from a file is put in a path only when it is plain.
    pub fn delete(&mut self, id: &str) {
        if self.running.as_deref() == Some(id) || !series_compare::safe_id(id) {
            return;
        }
        match self.store.remove(&path(id)) {
            Ok(()) => self.runs.retain(|r| r.id != id),
            Err(why) => self.problem = Some(format!("The comparison could not be deleted: {why}")),
        }
    }

    fn hear(&mut self) -> bool {
        let mut heard = false;
        while let Some(came) = self.reading.as_ref().and_then(Work::next) {
            heard = true;
            match came {
                Came::Found(field) => self.field = Some(field),
                Came::Died(why) => self.problem = Some(format!("The field could not be read: {why}")),
                Came::Over => self.reading = None,
            }
        }
        while let Some(came) = self.work.as_ref().and_then(Work::next) {
            heard = true;
            match came {
                Came::Found(Told::Kept(run)) => {
                    if let Some(at) = self.runs.iter().position(|r| r.id == run.id) {
                        self.runs[at] = *run;
                    }
                }
                Came::Found(Told::Problem(why)) | Came::Died(why) => {
                    self.problem = Some(format!("The series stopped: {why}"));
                }
                Came::Over => (self.work, self.running) = (None, None),
            }
        }
        heard
    }
}

/// What a series, or the field read for one, told, whatever is on show. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if app.held::<Series>().is_none_or(|s| s.work.is_none() && s.reading.is_none()) {
        return false;
    }
    app.with(|series: &mut Series, _| series.hear())
}

fn path(id: &str) -> String {
    format!("{FOLDER}/{id}.json")
}

/// The other decks of the web `me` is of, their shares, their plans against it, and each version's against them: the other
/// deck's own where it is one, else the first's.
fn opponents(app: &App, me: &SeriesDeck, other: Option<&str>) -> (Option<String>, Vec<SeriesOpponent>) {
    let Some(webs) = app.held::<Webs>() else { return (None, Vec::new()) };
    let Some(web) = webs.library().web_of(Some(&me.id)) else { return (None, Vec::new()) };
    let siding = |id: &str| webs.deck(id).map(|stored| webs::siding_of(app, stored));
    let mine = siding(&me.id);
    let others = other.filter(|id| *id != me.id).and_then(siding);
    let plans = |m: Option<&Matchup>| {
        let of = |turn| m.map_or_else(SidePlan::default, |m| m.plan(turn).clone());
        (of(Turn::First), of(Turn::Second))
    };
    let met = |e: &WebEntry| {
        let skip = e.mine || e.deck_id == me.id || Some(e.deck_id.as_str()) == other;
        let stored = webs.deck(&e.deck_id).filter(|_| !skip)?;
        let (id, name) = (Some(e.deck_id.as_str()), Some(stored.entry.name.as_str()));
        let theirs = webs::siding_of(app, stored);
        let (first, second) = plans(theirs.against(Some(&me.id), Some(&me.name)));
        let deck = SeriesDeck {
            id: e.deck_id.clone(),
            name: stored.entry.name.clone(),
            deck: webs::deck_of(app, stored).clone(),
            first,
            second,
        };
        let one = plans(mine.as_ref().and_then(|s| s.against(id, name)));
        let two = plans(others.as_ref().or(mine.as_ref()).and_then(|s| s.against(id, name)));
        Some(SeriesOpponent { deck, share: f64::from(e.share.unwrap_or(1)).max(0.0), plans: vec![one, two] })
    };
    (Some(web.name.clone()), web.entries.iter().filter_map(met).collect())
}

/// The other version made, and what the engine plays of each deck, on a thread.
fn covered(
    (web, opponents): (Option<String>, Vec<SeriesOpponent>),
    a: &SeriesDeck,
    against: Against,
    root: Option<&DataRoot>,
    cards: Vec<Card>,
) -> Field {
    let (kit, pool) = effects::kit(root, cards);
    let is_extra = |id: CardId| pool.by_id(id).is_some_and(Card::is_extra_deck);
    let other = match against {
        Against::Deck(b) => Some(*b),
        Against::Change(change, name) => {
            match_series::changed(&a.deck, &change, &is_extra, &|c| kit.canonical(c)).map(|deck| SeriesDeck {
                id: format!("{}+", a.id),
                name,
                deck,
                first: SidePlan::default(),
                second: SidePlan::default(),
            })
        }
    };
    let codes = |cards: &[CardId]| cards.iter().map(|c| kit.canonical(c.0)).collect::<Vec<i32>>();
    let gold = |d: &Deck| neue_core::duel::effects::goldfish::deck::GoldfishDeck::new(codes(&d.main), codes(&d.extra));
    let unwritten = other.as_ref().and_then(|b| {
        let check = version_compare::check(&gold(&a.deck), &gold(&b.deck), &kit);
        (!check.unwritten.is_empty()).then(|| compare_words::refused(&check, &|c| kit.name(c)))
    });
    let of = |d: &SeriesDeck| SeriesCoverage::of(&d.id, &d.name, &d.deck, &kit);
    let coverage = std::iter::once(a).chain(&other).map(of).collect::<Vec<_>>();
    let coverage = coverage.into_iter().chain(opponents.iter().map(|o| of(&o.deck))).collect();
    Field { web, opponents, coverage, other, unwritten }
}

/// What a run owes played, a few matches at a time, each kept as it ends; Stop leaves what is kept.
fn play(input: &Input, store: &Store, asked: &Asked, tell: &Tell<Told>) {
    let jobs = Mutex::new(series_compare::owed(&input.run).into_iter().collect::<VecDeque<Job>>());
    let (done, played) = channel::<(Job, Result<SeriesMatch, String>)>();
    thread::scope(|scope| {
        for k in 0..input.workers.max(1) {
            let (done, jobs) = (done.clone(), &jobs);
            let worker = move || {
                let (kit, pool) = effects::kit(input.root.as_ref(), input.cards.clone());
                let is_extra = move |id: CardId| pool.by_id(id).is_some_and(Card::is_extra_deck);
                let rig = Rig { kit: &kit, is_extra: &is_extra, turns: TURNS };
                while !asked.stopped() {
                    let Some(job) = jobs.lock().unwrap_or_else(PoisonError::into_inner).pop_front() else { return };
                    let o = &input.opponents[job.opponent];
                    let mine = o.versus(job.version, &input.versions[job.version]);
                    // Each seat guesses the other's hidden cards from the list it registered, never the one it sided into.
                    let mut players = |_: i32, against: &Deck| {
                        let list: Vec<i32> = against.main.iter().map(|c| c.0).collect();
                        let prior = Rc::new(move |_: &_| Prior::Decklist { main: list.clone(), extra: Vec::new() });
                        let stop = asked.clone();
                        let stopped = Rc::new(move || stop.stopped());
                        let version = input.version.clone();
                        Box::new(SearchPlayer::new(prior, Strength::Fast, stopped, version, Box::new(|_, _| {})))
                            as Box<_>
                    };
                    let m = match_series::play([&mine, &o.deck], (job.seed, job.opener), &rig, &mut players, None);
                    // One cut short is no match.
                    if asked.stopped() || done.send((job, m.map_err(|thrown| thrown.what.to_string()))).is_err() {
                        return;
                    }
                }
            };
            let begun =
                thread::Builder::new().name(format!("series {k}")).stack_size(STACK).spawn_scoped(scope, worker);
            if let Err(why) = begun
                && k == 0
            {
                tell.say(Told::Problem(why.to_string()));
            }
        }
        drop(done);
        let mut run = input.run.clone();
        for (job, m) in played {
            match m {
                Ok(m) => {
                    run = series_compare::with(&run, &job, m);
                    if let Err(why) = store.write(&path(&run.id), &series_compare::encode(&run)) {
                        tell.say(Told::Problem(format!("it could not be kept: {why}")));
                        return;
                    }
                    tell.say(Told::Kept(Box::new(run.clone())));
                }
                Err(why) => {
                    tell.say(Told::Problem(why));
                    return;
                }
            }
        }
    });
}
