//! The seminar being recorded on this computer (`seminar/Seminars.kt`, `SeminarBar`). It has the microphone while it records: Ai's
//! voice and the table's push-to-talk step aside. Its sound is written as the microphone gives it and made small once it
//! stops, and what the person does is stamped on its own clock, which a pause stops: the pages, the deck's edits, the cards opened
//! and picked out, the groups, and at the table the deals, the hands, the moves and the notes.
//!
//! While it goes on it is written every twenty seconds to a working copy beside the sound, and to the text that travels only at
//! a pause, at its end and as the app closes, so that syncing stays quiet. A desk alone records.
//!
//! Where it is not Kotlin's: a microphone that stops part-way is said on the bar, where Kotlin says only one that never opened.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::ai::evidence::ledger;
use neue_core::ai::seminar::seminar::{
    self as paths, CARD, CARD_OPENED, CARD_SELECTED, DECK_OPENED, GROUPS, Seminar, WHERE,
};
use neue_core::ai::seminar::seminar_duel_watch::{Said, SeminarDuelWatch};
use neue_core::ai::seminar::seminar_recorder::SeminarRecorder;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::DuelGame;
use neue_core::duel::text::words;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::present::record::take_clock::TakeClock;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_sound::mic::{Hold, Owner, Turn};
use neue_takes::microphone::Microphone;

use super::kept::Kept;
use super::writing::{self, Writing};
use super::{clock, start};
use crate::builder::Selection;
use crate::pages::duel::duels::Duels;
use crate::present::takes::Takes;
use crate::shell::{App, Held, PageId, keys};
use crate::sound::Sound;
use crate::work::{Came, Work};

/// `SAVE_MS`: how often the working copy is written.
const SAVE_MS: i64 = 20_000;
/// `MIC_TRIES`, and the wait between them.
const TRIES: usize = 2;
const RETRY: Duration = Duration::from_millis(600);
/// How long a microphone may take to open.
const OPENS: Duration = Duration::from_secs(3);

/// What is pressed on its bar.
const BAR: &str = "seminar:";
const PAUSE: &str = "seminar:pause";
const MARK: &str = "seminar:mark";
const STOP: &str = "seminar:stop";
const STOP_WRITING: &str = "seminar:stop-writing";

/// Milliseconds since 1970, by a clock that never goes back.
pub type Now = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The microphone and its turn at it, let go of in this order.
struct Ear {
    microphone: Microphone,
    _turn: Turn,
}

/// The one being recorded.
struct On {
    recorder: SeminarRecorder<'static>,
    now: Now,
    /// The sound's clock, which stands still as the seminar's does.
    clock: Arc<Mutex<TakeClock>>,
    /// The microphone is its own for as long as this is kept.
    hold: Option<Hold>,
    opening: Option<Work<Result<Ear, String>>>,
    ear: Option<Ear>,
    /// The microphone's trouble, in words: it goes on without its sound.
    trouble: Option<String>,
    deck: String,
    id: String,
    seen: Seen,
    watch: SeminarDuelWatch,
    adopted: bool,
    /// The duel it watches, as last seen: kept when another is dealt, and as it stops.
    watched: Option<DuelGame>,
    saving: Option<Work<()>>,
    /// When the working copy was last written, on the window's clock; none before the first look.
    saved: Option<i64>,
}

/// What of the app was last seen.
struct Seen {
    page: PageId,
    deck: (Option<String>, Deck),
    viewing: Option<CardId>,
    selected: Option<CardId>,
    groups: DeckGroups,
}

impl Seen {
    fn of(app: &App, page: PageId) -> Self {
        Seen {
            page,
            deck: (app.builder.deck_id.clone(), app.builder.deck.clone()),
            viewing: app.desk.viewing,
            selected: selected(app),
            groups: app.builder.groups.groups.clone(),
        }
    }
}

fn selected(app: &App) -> Option<CardId> {
    app.builder.selection.as_ref().map(|selection| match selection {
        Selection::InDeck(id, ..) | Selection::InPool(id, _) => *id,
    })
}

/// A seminar stopped: its sound closed and made small.
struct Ended {
    seminar: Seminar,
    /// Whether its text was written.
    saved: bool,
    work: Work<()>,
}

/// `Seminars`: the one recorded, the one written out, and what is still being done for others.
#[derive(Default)]
pub struct Recorder {
    kept: Option<Arc<Kept>>,
    on: Option<On>,
    ending: Vec<Ended>,
    pub(super) writing: Option<Writing>,
    /// What was found left by a start before this one.
    recovering: Option<Work<()>>,
    /// Counted on each time the ones kept are no longer as they were read.
    pub(super) changed: u64,
    /// The clock a test gives.
    timed: Option<Now>,
    /// The page on show, as it was last told.
    page: Option<PageId>,
}

impl Held for Recorder {
    fn make(app: &App) -> Self {
        let kept = app.folder.clone().filter(|_| !app.android).map(|root| Arc::new(Kept::new(root)));
        Recorder { kept, ..Recorder::default() }
    }
}

/// The app opened: a seminar it ended on is kept whole, and sounds of none are swept away, away from the window.
pub fn opened(app: &mut App) {
    app.with(|own: &mut Recorder, app| {
        let Some(kept) = own.kept.clone() else { return };
        let does = move |_: &_, _: &_| {
            kept.recover();
            kept.sweep();
        };
        own.recovering = Work::begin("ai-seminars", app.waker.clone(), does).ok();
    });
}

/// A test's clock, for the next one recorded.
pub fn timed_by(app: &mut App, now: Now) {
    app.with(|own: &mut Recorder, _| own.timed = Some(now));
}

impl Recorder {
    /// Whether the seminar's sound is still being closed or made small.
    pub(super) fn prepares(&self, deck: &str, id: &str) -> bool {
        self.ending.iter().any(|ended| ended.seminar.id == id)
            || self.kept.as_ref().is_some_and(|kept| kept.converting(deck, id))
    }

    pub(super) fn kept_here(&self) -> Option<Arc<Kept>> {
        self.kept.clone()
    }
}

/// Whether one is being recorded.
pub fn recording(app: &App) -> bool {
    app.held::<Recorder>().is_some_and(|own| own.on.is_some())
}

/// Whether `id` is the one being recorded.
pub(super) fn records(app: &App, id: &str) -> bool {
    app.held::<Recorder>().and_then(|own| own.on.as_ref()).is_some_and(|on| on.id == id)
}

pub(super) fn kept(app: &mut App) -> Option<Arc<Kept>> {
    app.with(|own: &mut Recorder, _| own.kept.clone())
}

/// The action's: the one being recorded stopped and kept, else what a seminar is is told, and it may be begun.
pub fn toggle(app: &mut App) {
    if recording(app) { stop(app) } else { start::open(app) }
}

fn locked(clock: &Mutex<TakeClock>) -> std::sync::MutexGuard<'_, TakeClock> {
    clock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `start()`: the deck in the builder is the seminar's, the microphone is taken, and what is done is stamped from now on.
/// Whether it began.
pub(super) fn begin(app: &mut App) -> bool {
    if app.android || recording(app) {
        return false;
    }
    let Some(deck) = app.builder.deck_id.clone() else {
        app.note("Save the deck first: a seminar belongs to a saved deck");
        return false;
    };
    app.with(|own: &mut Recorder, app| {
        let Some(kept) = own.kept.clone() else { return false };
        let now = own.timed.clone().unwrap_or_else(|| {
            let (at, since) = (crate::library::now(), Instant::now());
            Arc::new(move || at + i64::try_from(since.elapsed().as_millis()).unwrap_or(i64::MAX))
        });
        let began = now();
        let mut salt = 0;
        let mut id = paths::id(began, salt);
        while kept.is_kept(&deck, &id) {
            salt += 1;
            id = paths::id(began, salt);
        }
        let b = &app.builder;
        let print = ledger::fingerprint(&b.deck, Some(&|id| b.cards.by_id(id)));
        let told = Arc::clone(&now);
        let mut recorder = SeminarRecorder::new(&id, &deck, &b.name, &print, Box::new(move || told()));
        recorder.start();
        let mut clock = TakeClock::default();
        clock.start(now());
        // At once, so that a crash in the first seconds leaves a seminar and not a sound of none.
        kept.records(Some(&id));
        kept.save_working(&recorder.finish(Vec::new()));
        let mut on = On {
            recorder,
            now,
            clock: Arc::new(Mutex::new(clock)),
            hold: None,
            opening: None,
            ear: None,
            trouble: None,
            seen: Seen::of(app, own.page.unwrap_or(PageId::Builder)),
            deck,
            id,
            watch: SeminarDuelWatch::default(),
            adopted: false,
            watched: None,
            saving: None,
            saved: None,
        };
        match app.with(|sound: &mut Sound, _| sound.keep(Owner::Seminar)) {
            Ok((hold, turn)) => {
                on.hold = Some(hold);
                on.opening = open(app, turn);
            }
            Err(_) => on.trouble = Some(String::new()),
        }
        own.on = Some(on);
        true
    })
}

/// The microphone opened once whoever listened has let go of it, and tried once more where it would not.
fn open(app: &App, turn: Turn) -> Option<Work<Result<Ear, String>>> {
    let capture = app.held::<Takes>().and_then(Takes::capture);
    let (name, waker) = (app.settings().record.microphone.clone(), app.waker.clone());
    let does = move |asked: &crate::work::Asked, tell: &crate::work::Tell<Result<Ear, String>>| {
        let mut turn = turn;
        turn.wait();
        let Some(capture) = capture else { return tell.say(Err("there is none".into())) };
        let mut why = String::new();
        for attempt in 0..TRIES {
            if attempt > 0 {
                std::thread::sleep(RETRY);
            }
            if asked.stopped() {
                return;
            }
            let waker = waker.clone();
            match capture.microphone(name.as_deref(), Arc::new(move || waker.wake()), &|| !asked.stopped()) {
                Ok(microphone) => {
                    let since = Instant::now();
                    while !microphone.open()
                        && microphone.error().is_none()
                        && since.elapsed() < OPENS
                        && !asked.stopped()
                    {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    if microphone.open() {
                        return tell.say(Ok(Ear { microphone, _turn: turn }));
                    }
                    why = microphone.error().unwrap_or_default();
                }
                Err(said) => why = said,
            }
        }
        tell.say(Err(why));
    };
    Work::begin("a seminar's microphone", app.waker.clone(), does).ok()
}

const DEAF: &str = "No microphone could be opened: the seminar is recording without your voice";
const UNWRITTEN: &str = "The seminar's sound could not be written: it is recording without your voice";

impl On {
    fn elapsed(&self) -> i64 {
        self.recorder.elapsed()
    }

    /// What came of the microphone. What is to be said of it.
    fn hears(&mut self, kept: &Kept) -> Option<&'static str> {
        let said = if let Some(came) = self.opening.as_ref().and_then(Work::next) {
            self.opening = None;
            match came {
                Came::Found(Ok(ear)) => {
                    let from = self.elapsed();
                    let (now, clock) = (Arc::clone(&self.now), Arc::clone(&self.clock));
                    let moment = move || {
                        let clock = locked(&clock);
                        clock.running().then(|| clock.elapsed(now()) - from)
                    };
                    let at = kept.recorded_at(&self.deck, &self.id);
                    if at.is_some_and(|at| ear.microphone.record(&at, Box::new(moment)).is_ok()) {
                        self.recorder.sound_from = from;
                        self.ear = Some(ear);
                        None
                    } else {
                        Some(UNWRITTEN)
                    }
                }
                _ => Some(DEAF),
            }
        } else {
            // One that says why it stopped is let go of.
            let gone = self.trouble.is_none() && self.ear.as_ref().is_some_and(|ear| ear.microphone.error().is_some());
            // A seminar that has no microphone and waits for none.
            let none = self.trouble.as_ref().is_some_and(String::is_empty);
            if none {
                Some(DEAF)
            } else {
                gone.then_some("The microphone stopped: the seminar goes on without your voice")
            }
        };
        if let Some(why) = said {
            self.trouble = Some(why.to_string());
        }
        said
    }

    /// Everything done since the last look, stamped (`listen(r)`).
    fn looks(&mut self, app: &App, page: PageId, kept: &Kept) {
        let b = &app.builder;
        let name = |id: CardId| b.cards.by_id(id).map(|card| card.name.clone());
        if self.seen.page != page {
            self.seen.page = page;
            self.recorder.page(page.title());
        }
        if self.seen.deck.0 != b.deck_id {
            let place = b.deck_id.clone().unwrap_or_default();
            self.recorder.add(DECK_OPENED, &format!("Opened the deck {}", b.name), &[(WHERE, &place)]);
            self.seen.deck = (b.deck_id.clone(), b.deck.clone());
        } else if self.seen.deck.1 != b.deck {
            let before = std::mem::replace(&mut self.seen.deck.1, b.deck.clone());
            // Another deck opened meanwhile is not this seminar's.
            if b.deck_id.as_ref() == Some(&self.deck) {
                self.recorder.deck(&before, &b.deck, &name);
            }
        }
        for (now, kind, does) in [(app.desk.viewing, CARD_OPENED, "Opened"), (selected(app), CARD_SELECTED, "Selected")]
        {
            let seen = if kind == CARD_OPENED { &mut self.seen.viewing } else { &mut self.seen.selected };
            if *seen != now {
                *seen = now;
                if let Some((id, name)) = now.and_then(|id| Some((id, name(id)?))) {
                    self.recorder.add(kind, &format!("{does} {name}"), &[(CARD, &id.0.to_string())]);
                }
            }
        }
        if self.seen.groups != b.groups.groups {
            let before = std::mem::replace(&mut self.seen.groups, b.groups.groups.clone());
            if let Some(words) =
                group_words(&before, &b.groups.groups).filter(|_| b.deck_id.as_ref() == Some(&self.deck))
            {
                self.recorder.add(GROUPS, &words, &[]);
            }
        }
        self.watches(app, kept);
    }

    /// The duel in play, where there is one and it is not as it was last seen.
    fn watches(&mut self, app: &App, kept: &Kept) {
        let Some(duels) = app.held::<Duels>() else { return };
        let Some(game) = &duels.game else { return };
        let same = |was: &DuelGame| {
            was.header.id == game.header.id && was.cursor == game.cursor && Rc::ptr_eq(&was.state, &game.state)
        };
        if self.watched.as_ref().is_some_and(same) {
            return;
        }
        // Another dealt: the one before is kept beside the sound, to be opened again as a replay.
        if let Some(before) = self.watched.take_if(|was| was.header.id != game.header.id) {
            kept.duel(&self.deck, &self.id, &before, (self.now)());
        }
        self.watched = Some(game.clone());
        let (pool, seat) = (duels.pool(app), duels.bottom);
        let book = duels.effects.written().map_or_else(|| Rc::new(ScriptBook::empty()), |written| written.book.clone());
        let said = if self.adopted {
            let say = |before: &_, after: &_, entry: &_, viewer: i32| {
                words::say(before, after, entry, Some(viewer), &pool, &book).unwrap_or_default()
            };
            self.watch.read(Some(game), seat, &pool, &say).unwrap_or_default()
        } else {
            self.watch.adopt(Some(game), seat, &pool)
        };
        self.adopted = true;
        for Said { kind, words, refs } in said {
            let refs: Vec<(&str, &str)> = refs.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            self.recorder.add(kind, &words, &refs);
        }
    }

    /// The working copy written, when its time has come, away from the window.
    fn saves(&mut self, app: &App, kept: &Arc<Kept>) {
        let since = *self.saved.get_or_insert(app.time);
        let busy = self.saving.as_ref().is_some_and(|work| work.next().is_none());
        if app.time - since < SAVE_MS || busy {
            return;
        }
        self.saved = Some(app.time);
        let (kept, seminar) = (Arc::clone(kept), self.recorder.finish(Vec::new()));
        self.saving = Work::begin("a seminar kept", app.waker.clone(), move |_, _| kept.save_working(&seminar)).ok();
    }
}

/// `groupWords(before, after)`: what changed of the groups, in a line; none where nothing a person would name did.
pub fn group_words(before: &DeckGroups, after: &DeckGroups) -> Option<String> {
    let find = |of: &DeckGroups, id: &str| of.groups.iter().find(|g| g.id == id).map(|g| g.name.clone());
    let mut parts = Vec::new();
    parts.extend(
        after.groups.iter().filter(|g| find(before, &g.id).is_none()).map(|g| format!("Added the group {}", g.name)),
    );
    parts.extend(
        before.groups.iter().filter(|g| find(after, &g.id).is_none()).map(|g| format!("Removed the group {}", g.name)),
    );
    parts.extend(after.groups.iter().filter_map(|g| {
        let was = find(before, &g.id).filter(|was| *was != g.name)?;
        Some(format!("Renamed {was} to {}", g.name))
    }));
    let group =
        |of: &DeckGroups, card: CardId| of.assignments.iter().find(|(own, _)| *own == card).map(|(_, g)| g.clone());
    let cards: HashSet<CardId> = before.assignments.iter().chain(&after.assignments).map(|(card, _)| *card).collect();
    let moved = cards.into_iter().filter(|card| group(before, *card) != group(after, *card)).count();
    match moved {
        0 => {}
        1 => parts.push("Regrouped a card".to_string()),
        many => parts.push(format!("Regrouped {many} cards")),
    }
    // One sentence: the first keeps its capital.
    let lower = |part: &String| {
        let mut letters = part.chars();
        letters.next().into_iter().flat_map(char::to_lowercase).chain(letters).collect::<String>()
    };
    let rest = parts.iter().skip(1).map(lower);
    let said = parts.first().cloned().into_iter().chain(rest).collect::<Vec<_>>().join("; ");
    Some(said).filter(|said| !kotlin::is_blank(said))
}

/// After anything the window did, and as threads tell of what they did: what there is to stamp is stamped, on the page on show.
/// Whether what is drawn changed.
pub fn follow(app: &mut App, page: PageId) -> bool {
    if app.held::<Recorder>().is_none() {
        return false;
    }
    app.with(|own: &mut Recorder, app| {
        own.page = Some(page);
        let mut drawn = own.recovering.take_if(|work| matches!(work.next(), Some(Came::Over | Came::Died(_)))).is_some();
        if drawn {
            own.changed += 1;
        }
        if let Some((on, kept)) = own.on.as_mut().zip(own.kept.as_ref()) {
            if let Some(said) = on.hears(kept) {
                app.note(said);
                drawn = true;
            }
            on.looks(app, page, kept);
            on.saves(app, kept);
        }
        let over = |ended: &mut Ended| matches!(ended.work.next(), Some(Came::Over | Came::Died(_)));
        while let Some(at) = own.ending.iter_mut().position(over) {
            let ended = own.ending.remove(at);
            own.changed += 1;
            drawn = true;
            if !ended.saved {
                app.note("The seminar could not be written: it is kept on this computer and recovered when the app next opens");
                continue;
            }
            app.note(format!("Seminar kept: {}", clock(ended.seminar.duration_ms)));
            // Written out at once where the speech model is here; else when the person asks.
            if app.with(|sound: &mut Sound, app| sound.writes_seminars() && !sound.needs_model(crate::ai::hearing::model(app))) {
                own.begins_writing(app, &ended.seminar.deck, &ended.seminar.id, false);
            }
        }
        drawn | own.hears_writing(app)
    })
}

/// When it is next looked at: its clock's next second, or the copy to be written.
pub fn wakes(app: &App) -> Option<i64> {
    let on = app.held::<Recorder>()?.on.as_ref()?;
    let second = (!on.recorder.paused()).then(|| app.time + 1_000 - on.elapsed().rem_euclid(1_000));
    let copy = on.saved.map_or(app.time, |saved| saved + SAVE_MS);
    Some(second.map_or(copy, |second| second.min(copy)))
}

fn pause_or_go_on(app: &mut App) {
    app.with(|own: &mut Recorder, app| {
        let Some((on, kept)) = own.on.as_mut().zip(own.kept.as_ref()) else { return };
        let now = (on.now)();
        if on.recorder.paused() {
            on.recorder.resume();
            locked(&on.clock).resume(now);
            return;
        }
        on.recorder.pause();
        locked(&on.clock).pause(now);
        if !kept.save(&on.recorder.finish(Vec::new()), false) {
            app.note("The seminar could not be written now; it is kept on this computer");
        }
        own.changed += 1;
    });
}

/// `mark()`: this moment matters.
pub fn mark(app: &mut App) {
    let at = app.with(|own: &mut Recorder, _| {
        let on = own.on.as_mut().filter(|on| !on.recorder.paused())?;
        on.recorder.mark(None);
        Some(on.elapsed())
    });
    if let Some(at) = at {
        app.note(format!("Marked at {}", clock(at)));
    }
}

/// `stop()`: nothing more is stamped, the microphone is let go of, the text is written whole and the sound made small.
pub fn stop(app: &mut App) {
    app.with(|own: &mut Recorder, app| {
        let Some((mut on, kept)) = own.on.take().zip(own.kept.clone()) else { return };
        on.looks(app, own.page.unwrap_or(on.seen.page), &kept);
        let seminar = on.recorder.finish(Vec::new());
        if let Some(game) = &on.watched {
            kept.duel(&on.deck, &on.id, game, (on.now)());
        }
        // The working copy goes only once the text is written: one that would not be is recovered at the next start.
        let saved = kept.save(&seminar, false);
        if saved {
            kept.done(&seminar);
        }
        kept.records(None);
        own.changed += 1;
        let (ear, opening, hold) = (on.ear.take(), on.opening.take(), on.hold.take());
        let (deck, id) = (on.deck.clone(), on.id.clone());
        let does = move |_: &_, _: &_| {
            // One still being opened is let go of here, and not by the window.
            drop((ear, opening, hold));
            kept.convert(&deck, &id);
        };
        if let Ok(work) = Work::begin("a seminar's sound", app.waker.clone(), does) {
            own.ending.push(Ended { seminar, saved, work });
        }
    });
}

/// `flushNow()`: the app ends. What is recorded is written now, with the copy that says at the next start that the app ended on it.
pub fn closing(app: &mut App) {
    if app.held::<Recorder>().is_none() {
        return;
    }
    app.with(|own: &mut Recorder, app| {
        if let Some(writing) = &own.writing {
            writing.stop();
        }
        let Some((mut on, kept)) = own.on.take().zip(own.kept.clone()) else { return };
        on.looks(app, own.page.unwrap_or(on.seen.page), &kept);
        if let Some(ear) = &on.ear {
            ear.microphone.stop_recording();
        }
        if let Some(game) = &on.watched {
            kept.duel(&on.deck, &on.id, game, (on.now)());
        }
        let seminar = on.recorder.finish(Vec::new());
        kept.save_working(&seminar);
        kept.save(&seminar, false);
        kept.records(None);
    });
}

/// `forgetDeck(deck)`: a deck is deleted, and its seminars with it: none is written again, and one of it that is being recorded
/// or written out stops and goes.
pub fn forget_deck(app: &mut App, deck: &str) {
    app.with(|own: &mut Recorder, app| {
        let Some(kept) = own.kept.clone() else { return };
        kept.forget(deck, None);
        own.changed += 1;
        if own.writing.as_ref().is_some_and(|writing| writing.deck == deck) {
            own.writing = None;
        }
        if let Some(mut on) = own.on.take_if(|on| on.deck == deck) {
            kept.records(None);
            let (ear, opening, hold) = (on.ear.take(), on.opening.take(), on.hold.take());
            let deck = deck.to_string();
            let does = move |_: &_, _: &_| {
                drop((ear, opening, hold));
                kept.discard(&deck);
            };
            let _ = Work::<()>::begin("a seminar put off", app.waker.clone(), does);
        }
    });
}

/// `name` pressed, where it is the bar's. Whether it was.
pub(crate) fn chose(app: &mut App, name: &str) -> bool {
    match name {
        PAUSE => pause_or_go_on(app),
        MARK => mark(app),
        STOP => stop(app),
        STOP_WRITING => writing::stop(app),
        _ => return name.starts_with(BAR),
    }
    true
}

/// `SeminarBar`, at the window's foot on every page: whether it records and since when, and the ways to pause it, to mark a
/// moment and to stop; or how far one is written out.
pub(crate) fn bar(kit: &Kit, app: &App) -> Option<Node> {
    let own = app.held::<Recorder>()?;
    let grid = tokens().grid;
    let plain = ActionStyle::default();
    let act = |words: &str, press: Press| kit.action(words, plain).pressing(press);
    let row = if let Some(on) = &own.on {
        let paused = on.recorder.paused();
        let voice = if on.trouble.is_some() {
            kit.words("Without your voice", true, false)
        } else {
            kit.label("Seminar", true)
        };
        let (again, tip) = if paused {
            ("Carry on", "Carry on recording")
        } else {
            ("Pause", "Pause: nothing is recorded until you carry on")
        };
        let off = ActionStyle { disabled: paused, ..plain };
        let marks = Press::new(MARK).tip("Mark this moment: it matters", keys(DeskAction::SeminarMark).as_deref());
        let marks = marks.unless(paused, Some("Paused: nothing is stamped until you carry on"));
        let stops = Press::new(STOP).tip("Stop and keep the seminar", keys(DeskAction::SeminarRecord).as_deref());
        vec![
            kit.words(if paused { "Paused" } else { "Recording" }, !paused, paused),
            kit.words(&clock(on.elapsed()), false, false),
            voice,
            act(again, Press::new(PAUSE).tip(tip, None)),
            kit.action("Mark", off).pressing(marks),
            act("Stop", stops),
        ]
    } else {
        let writing = own.writing.as_ref()?;
        let tip = "Stop: what is written out is kept, and it goes on from there next time";
        vec![
            kit.working("Writing the seminar out", Some(&writing.so_far())),
            act("Stop", Press::new(STOP_WRITING).tip(tip, None)),
        ]
    };
    let (side, above) = (kit.px(grid.gutter as f32), kit.px(grid.unit as f32));
    let bar = Node::row(kit.px(10.0), Bias::CENTER, row).outside(vec![
        app.builder.zen.quiet(),
        Modifier::Press(Press::hold()),
        Modifier::Ground(Ground::Over(kit.colors.paper)),
        Modifier::Padding(side, above, side, above),
    ]);
    Some(Node::stack((Bias::CENTER, Bias::END), vec![bar]).with(Modifier::FillMaxSize).with(Modifier::Padding(
        0,
        0,
        0,
        kit.px(24.0),
    )))
}
