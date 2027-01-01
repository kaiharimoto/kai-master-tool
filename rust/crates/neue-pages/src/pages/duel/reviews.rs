//! Reviews of replays (`Reviews.kt`, `DuelPage.kt`'s `reviewView`): every decision of a replay weighed by the search in use, from
//! the view of the seat that made it, on a thread of its own a decision at a time. Kept as `duel/coach/<replay>.json`: what
//! the bar's timeline marks, and what the library's chart of misplays counts.
//!
//! The search in use is the newest that passed its gate, of those built in and those in `duel/search/` (`Ladders.kt`'s
//! `inUse`), which Test scores' ladder keeps ([`ladder`]).
//!
//! A decision is said in full only to eyes that see the seat it was made from: what it played, what was better and the line name
//! what that seat held.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::duel::coach::ai_beside_you;
use neue_core::duel::coach::decisions;
use neue_core::duel::coach::judge::{self, Judge};
use neue_core::duel::coach::misplay_lessons::{self, Against, Lesson};
use neue_core::duel::coach::misplay_rate::{self, Month};
use neue_core::duel::coach::prior_print;
use neue_core::duel::coach::review::{self, Judged, Mark, ReviewBook};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelRecord};
use neue_core::duel::matches::match_table;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::search::regret;
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::search::search_version::{self, SearchVersion};
use neue_core::duel::search::search_words;
use neue_core::duel::search::turn_line;
use neue_core::duel::search::worlds::Prior;
use neue_core::duel::view::DuelSight;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use super::duels::Duels;
use super::replays::Replay;
use super::store::{Kept, Store};
use crate::ai::ladder;
use crate::field::Field;
use crate::library::civil;
use crate::shell::App;
use crate::work::{Asked, Came, Tell, Work};
use crate::{effects, playbooks};

/// `Review.FOLDER`.
const FOLDER: &str = "coach";
/// The better line, at most this many steps in words.
const MAX_LINE: usize = 8;
/// `SearchPlayer.DECK`: the cards of a Main Deck, by which a card's copies are its chance.
const DECK: f64 = 40.0;

/// A review under way.
struct Running {
    /// The replay's id.
    of: String,
    /// How many decisions are judged, of how many.
    done: (usize, usize),
    work: Work<Told>,
}

/// What it tells as it goes.
enum Told {
    /// So many judged, of so many.
    Judged(usize, usize),
    /// Why it stopped before its end.
    Stopped(String),
    /// The review, as far as it went, as it is written.
    Kept(Box<ReviewBook>, Result<(), String>),
}

/// What lessons were worked out from: the replay, its steps' print, when it was reviewed, the eyes looking and the pool.
type Of = (String, String, i64, Vec<i32>, usize);

/// The reviews kept, and the one under way (`Reviews`).
#[derive(Default)]
pub struct Reviews {
    /// Every review, by its replay.
    pub books: Vec<ReviewBook>,
    unread: Vec<String>,
    read: bool,
    running: Option<Running>,
    lessons: RefCell<Option<(Of, Vec<Lesson>)>>,
}

/// The reviews kept, and the ids of those that cannot be read.
pub(super) type Read = (Vec<ReviewBook>, Vec<String>);

/// Every one read.
pub(super) fn read(store: &Store) -> Read {
    let (mut books, mut unread) = (Vec::new(), Vec::new());
    for found in store.list(FOLDER, ".json") {
        match store.read(&format!("{FOLDER}/{}", found.name), review::decode) {
            Kept::Read(book) => books.push(book),
            Kept::Unread => unread.push(found.name.strip_suffix(".json").unwrap_or(&found.name).to_string()),
            Kept::None => {}
        }
    }
    (books, unread)
}

/// What a review is made from, handed to its thread.
struct Input {
    id: String,
    record: String,
    created: i64,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
    version: SearchVersion,
    /// The field's interaction, each card with its chance, and the day it was read.
    field: Option<(Vec<(i32, f64)>, String)>,
    clock: fn() -> i64,
}

/// `searchPrior(read)`: what a seat's unseen cards are guessed from: the field's hand traps as last read; none before.
pub(crate) fn field_of(app: &App) -> Option<(Vec<(i32, f64)>, String)> {
    let read = app.held::<Field>()?.read()?;
    let cards = read.profile.interaction();
    let chances = cards.iter().map(|c| (c.card.0, (c.share * c.mean / DECK).clamp(0.0, 1.0)));
    Some((chances.collect(), read.snapshot.day()))
}

/// The same as the search takes it.
pub(crate) fn prior_of(cards: Vec<(i32, f64)>) -> Prior {
    if cards.is_empty() { Prior::Blank } else { Prior::Interaction(cards) }
}

/// `Ladders.inUse`: the search that plays and judges, of the built-in versions and the files.
pub(crate) fn version_in_use(store: &Store) -> SearchVersion {
    search_version::in_use(&ladder::versions(store))
}

/// The same, of the app's own folder.
pub(crate) fn version_of(app: &App) -> SearchVersion {
    version_in_use(&Store::new(app.folder.clone()))
}

/// The review made, a decision at a time, until it is done or asked to stop; it is written here, so a window gone since loses
/// none of it.
fn review(input: Input, asked: &Asked, tell: &Tell<Told>) {
    let record = DuelCodec::decode(&input.record).unwrap_or_else(|| panic!("the replay does not read"));
    let n = record.entries.len();
    let of = |thrown: neue_core::duel::Thrown| -> DuelGame { panic!("{}", thrown.what) };
    let whole = DuelRecord { cursor: i32::try_from(n).unwrap_or(i32::MAX), ..record.clone() };
    let mut game = DuelGame::of(&whole).unwrap_or_else(of);
    game.floor = record.entries.iter().position(|e| e.seat.is_some()).unwrap_or(n);
    let pool = input.cards;
    let kit = effects::kit(input.root.as_ref(), &pool);
    let (chances, day) = input.field.map_or((Vec::new(), None), |(cards, day)| (cards, Some(day)));
    let prior = prior_of(chances);
    let decisions = decisions::of(&game);
    tell.say(Told::Judged(0, decisions.len()));
    let name = |code: i32| pool.by_id(CardId(code)).map_or_else(|| "a card".to_string(), |c| c.name.clone());
    let mut judged: Vec<Judged> = Vec::new();
    for d in &decisions {
        if asked.stopped() {
            break;
        }
        let stop = asked.clone();
        let line_words = |r: &regret::Decision| {
            let root = r.choice.as_ref().map(|c| &c.root);
            let line = root.and_then(|root| r.lines.iter().find(|(_, option)| option.root == *root));
            let Some((_, line)) = line else { return Vec::new() };
            let Ok(s) = game.state_at(d.at) else { return Vec::new() };
            let on = |uid: i32| {
                let seen = s.card(uid).filter(|c| c.token || DuelSight::sees(&s, uid, Some(d.seat)));
                seen.map_or_else(|| "a card".to_string(), |c| name(c.code))
            };
            let mut words = turn_line::words(&line.steps, d.seat, &name, &on, false);
            words.truncate(MAX_LINE);
            words
        };
        let with = Judge {
            kit: &kit,
            prior: &prior,
            version: &input.version,
            strength: Strength::Fast,
            words: &|root, s, seat| search_words::root(root, s, seat, &kit.catalog, Some(&kit), record.header.seed),
            line_words: &line_words,
            cancelled: Rc::new(move || stop.stopped()),
        };
        // One decision that cannot be weighed ends the review there, with what it has.
        let one = catch_unwind(AssertUnwindSafe(|| judge::judge(&game, d, &with)));
        let why = match one {
            // What was cut short as it was asked to stop is no judgement.
            Ok(Ok(_)) if asked.stopped() => break,
            Ok(Ok(one)) => {
                judged.push(one);
                tell.say(Told::Judged(judged.len(), decisions.len()));
                continue;
            }
            Ok(Err(thrown)) => thrown.what.to_string(),
            Err(_) => "the search failed at one of its decisions".to_string(),
        };
        tell.say(Told::Stopped(format!("The review stopped: {why}")));
        break;
    }
    let book = ReviewBook {
        replay: input.id,
        duel: record.header.id.clone(),
        version: input.version.name(),
        strength: Strength::Fast.label().to_string(),
        at: (input.clock)(),
        played: input.created,
        complete: judged.len() == decisions.len(),
        decisions: judged,
        steps: i32::try_from(n).unwrap_or(i32::MAX),
        print: DuelCodec::print(&record),
        prior: String::new(),
        prior_print: String::new(),
        prior_day: None,
        pairing: match_table::PAIRING,
    };
    let book = prior_print::under(&book, &prior, day.as_deref());
    let text = review::encode(&book).map_err(String::from);
    let written = text.and_then(|text| Store::new(input.root).write(&file(&book.replay), &text));
    tell.say(Told::Kept(Box::new(book), written));
}

/// Of a review's decisions, the person's own.
fn persons(_: &ReviewBook, j: &Judged) -> bool {
    j.by.as_deref() == Some(Provenance::PERSON)
}

fn file(id: &str) -> String {
    format!("{FOLDER}/{id}.json")
}

/// The misplay finder's place in a replay (`ReviewView`).
pub(super) struct ReviewView {
    /// Its marks, by the step each is over.
    pub marks: Vec<(i32, Mark)>,
    /// The decision just played.
    pub here: Option<Judged>,
    /// The eyes looking see the seat it was made from.
    pub sees: bool,
    /// The review under way: how many are judged, of how many.
    pub progress: Option<(usize, usize)>,
    /// There is one kept.
    pub reviewed: bool,
    /// And the replay was edited since, so its marks would stand over other steps.
    pub stale: bool,
    /// How many of Ai's own misplays it found that its playbook does not hold.
    pub lessons: usize,
}

impl Duels {
    /// `load()`: the reviews kept, read once.
    pub fn load_reviews(&mut self) {
        if !self.reviews.read {
            self.take_reviews(read(&self.store));
        }
    }

    /// The reviews as they were read, unless they are known already: those were kept up to date since.
    pub(super) fn take_reviews(&mut self, (books, unread): Read) {
        if !std::mem::replace(&mut self.reviews.read, true) {
            (self.reviews.books, self.reviews.unread) = (books, unread);
        }
    }

    /// `reload()`: read again, where they were read. One under way is written beside them as it ends.
    pub(super) fn read_reviews_again(&mut self) {
        if std::mem::take(&mut self.reviews.read) {
            self.load_reviews();
        }
    }

    /// A replay's review.
    pub fn review_of(&self, id: &str) -> Option<&ReviewBook> {
        self.reviews.books.iter().find(|b| b.replay == id)
    }

    /// Whether a review is under way.
    pub fn reviewing(&self) -> bool {
        self.reviews.running.is_some()
    }

    /// `start(id, record)`: the replay on the table reviewed, by the search in use.
    pub(super) fn review(&mut self, app: &App) {
        if crate::GUESTS_ALONE {
            return;
        }
        if self.reviewing() {
            return;
        }
        self.load_reviews();
        let Some(r) = &self.replay else { return };
        if self.reviews.unread.contains(&r.id) {
            self.problem = Some(format!(
                "This replay's review cannot be read by this version, and is left as it is, in duel/{}.",
                file(&r.id)
            ));
            return;
        }
        if let Some(why) = self.review_refusal(&r.record.header) {
            self.problem = Some(why.to_string());
            return;
        }
        let input = Input {
            id: r.id.clone(),
            record: DuelCodec::encode(&r.record).unwrap_or_default(),
            created: r.record.header.created,
            cards: app.builder.cards.clone(),
            root: app.folder.clone(),
            version: version_in_use(&self.store),
            field: field_of(app),
            clock: self.clock,
        };
        let of = r.id.clone();
        match Work::begin("a review", app.waker.clone(), |asked, tell| review(input, asked, tell)) {
            Ok(work) => self.reviews.running = Some(Running { of, done: (0, 0), work }),
            Err(why) => self.problem = Some(format!("The review stopped: {why}")),
        }
    }

    /// `stop()`: the review is kept as far as it went.
    pub(super) fn stop_review(&self) {
        if let Some(running) = &self.reviews.running {
            running.work.stop();
        }
    }

    /// What the review has told since it was last asked. Whether it told anything.
    pub(super) fn hear_the_review(&mut self) -> bool {
        if crate::GUESTS_ALONE {
            return false;
        }
        let mut heard = false;
        while let Some(came) = self.reviews.running.as_ref().and_then(|r| r.work.next()) {
            heard = true;
            match came {
                Came::Found(Told::Judged(done, of)) => {
                    if let Some(running) = &mut self.reviews.running {
                        running.done = (done, of);
                    }
                }
                Came::Found(Told::Stopped(why)) => self.unsaid.push(why),
                Came::Found(Told::Kept(book, written)) => {
                    if let Err(why) = written {
                        self.unsaid.push(format!("The review could not be kept: {why}"));
                    }
                    self.reviews.books.retain(|b| b.replay != book.replay);
                    self.reviews.books.push(*book);
                }
                Came::Died(why) => self.unsaid.push(format!("The review stopped: {why}")),
                Came::Over => self.reviews.running = None,
            }
        }
        heard
    }

    /// `months()`: the person's misplays by month, over every review kept; only months with a decision judged.
    pub fn misplays(&self, app: &App) -> Vec<Month> {
        self.months(app).into_iter().filter(|m| m.decisions > 0).collect()
    }

    /// The same, a month of nothing judged too.
    pub(crate) fn months(&self, app: &App) -> Vec<Month> {
        let month = |at: i64| {
            let (year, month, _) = civil((at + (app.zone)(at)).div_euclid(86_400_000));
            format!("{year:04}-{month:02}")
        };
        misplay_rate::by_month(&self.reviews.books, &persons, &month)
    }

    /// The replays whose review counts in them and was judged before the search was mended, where others were judged since.
    pub(super) fn judged_before(&self) -> Vec<&str> {
        misplay_rate::from_before(&self.reviews.books, &persons).into_iter().map(|b| b.replay.as_str()).collect()
    }

    /// The deck Ai played in a review, the seat it played and the deck across, when it played any of it.
    fn ais_deck<'a>(replay: &'a Replay, book: &ReviewBook) -> Option<(i32, &'a str, Against<'a>)> {
        let seat = book.decisions.iter().find(|j| ai_beside_you::ais_own(j))?.seat;
        let at = |seat: i32| usize::try_from(seat).ok().and_then(|i| replay.record.header.seats.get(i));
        let deck = at(seat)?.deck_id.as_deref()?;
        let other = at(1 - seat);
        let against = Against {
            name: other.map_or("", |s| &s.deck_name),
            id: other.and_then(|s| s.deck_id.as_deref()).unwrap_or_default(),
        };
        Some((seat, deck, against))
    }

    /// `MisplayLessons.of`: Ai's own misplays in the replay on the table, as decisions for the playbook of the deck it played;
    /// those it holds are not offered again.
    pub(super) fn lessons(&self, app: &App) -> Vec<Lesson> {
        let replay = self.replay.as_ref().filter(|r| r.kept && app.settings().ai.enabled);
        let found = replay.and_then(|r| {
            let book = self.review_of(&r.id).filter(|b| b.fits(steps(r), &r.print))?;
            Some((r, book, Self::ais_deck(r, book)?))
        });
        let Some((replay, book, (seat, deck, against))) = found else { return Vec::new() };
        let eyes = self.viewers(app);
        if !eyes.contains(&seat) {
            return Vec::new();
        }
        let cards = app.builder.cards.cards().as_ptr() as usize;
        let of = (replay.id.clone(), replay.print.clone(), book.at, eyes, cards);
        if let Some((was, lessons)) = &*self.reviews.lessons.borrow()
            && *was == of
        {
            return lessons.clone();
        }
        let mut names: Vec<String> = Vec::new();
        for code in replay.record.header.seats.iter().flat_map(|s| s.main.iter().chain(&s.extra)) {
            let name = app.builder.cards.by_id(CardId(*code)).map(|c| c.name.clone());
            names.extend(name.filter(|n| !names.contains(n)));
        }
        let lessons = misplay_lessons::of(book, &names, against, &playbooks::refs(app, deck));
        *self.reviews.lessons.borrow_mut() = Some((of, lessons.clone()));
        lessons
    }

    /// `keep(chosen)`: lessons the person keeps, in the playbook of the deck Ai played; what came of it in words.
    pub(super) fn teach(&self, app: &App, chosen: &[Lesson]) -> String {
        let deck = self.replay.as_ref().and_then(|r| Some(Self::ais_deck(r, self.review_of(&r.id)?)?.1));
        let drafts: Vec<_> = chosen.iter().map(|l| l.draft.clone()).collect();
        let said = deck.map(|deck| playbooks::keep(app, deck, &drafts, None)).unwrap_or_default();
        // The playbook holds them now: what is left is worked out again.
        *self.reviews.lessons.borrow_mut() = None;
        said
    }

    /// `reviewView`: a kept replay's review; none for one opened only to watch.
    pub(super) fn review_view(&self, app: &App) -> Option<ReviewView> {
        let replay = self.replay.as_ref().filter(|r| r.kept)?;
        let all = self.review_of(&replay.id);
        let book = all.filter(|b| b.fits(steps(replay), &replay.print));
        let judged = book.map(|b| b.decisions.as_slice()).unwrap_or_default();
        let at = i32::try_from(replay.at).unwrap_or(i32::MAX);
        let here = judged.iter().rev().find(|j| j.at < at).cloned();
        let running = self.reviews.running.as_ref().filter(|r| r.of == replay.id);
        Some(ReviewView {
            marks: judged.iter().filter_map(|j| Some((j.at, mark_of(j)?))).collect(),
            sees: here.as_ref().is_some_and(|j| self.viewers(app).contains(&j.seat)),
            here,
            progress: running.map(|r| r.done),
            reviewed: all.is_some(),
            stale: all.is_some() && book.is_none(),
            lessons: self.lessons(app).len(),
        })
    }
}

fn steps(replay: &Replay) -> i32 {
    i32::try_from(replay.record.entries.len()).unwrap_or(i32::MAX)
}

/// The mark of a decision, by its kept word.
pub(super) fn mark_of(j: &Judged) -> Option<Mark> {
    match j.mark.as_deref()? {
        "BLUNDER" => Some(Mark::Blunder),
        "MISTAKE" => Some(Mark::Mistake),
        "INACCURACY" => Some(Mark::Inaccuracy),
        _ => None,
    }
}
