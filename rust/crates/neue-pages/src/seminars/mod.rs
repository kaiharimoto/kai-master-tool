//! Seminars (`seminar/Seminars.kt`): the person teaches a deck by doing it, and the app writes it down on one clock, which a pause
//! stops: what they do (pages, deck edits, cards opened and picked out, groups, the duel through their own seat) and their voice.
//!
//! - **The desk alone records**, a saved deck's seminar and one at a time; the microphone is the seminar's until it stops
//!   ([`Seminars::holds_the_microphone`]).
//! - **While it records only a working copy is written**, on this device; the synced file is written on pause, stop and close, so
//!   sync stays quiet. A working copy left behind is recovered at the next start ([`files`]).
//! - **The duel is seen from the person's seat**: never its seed, nor a card that seat cannot see. Its whole log is kept beside
//!   the sound, on this device alone.
//! - What the app must give is [`ways`]; without it nothing is recorded.

pub mod files;
pub mod here;
mod listen;
mod record;
pub mod wave;
pub mod ways;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use neue_core::ai::seminar::seminar::{self, CARD, CARD_OPENED, CARD_SELECTED, DECK_OPENED, GROUPS, WHERE};
use neue_core::ai::seminar::seminar::{DONE, PARTIAL, Seminar};
use neue_core::ai::seminar::seminar_duel_watch::SeminarDuelWatch;
use neue_core::ai::seminar::seminar_recorder::SeminarRecorder;
use neue_core::ai::seminar::seminar_recovery;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame};
use neue_core::duel::state::DuelState;
use neue_core::duel::text::words;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_sound::mic::{Hold, Owner};

pub use files::Files;
use listen::{Told, Wanted};
use record::{Heard, Line, Sound};
use ways::{Ear, Ways};

use crate::awake_clock::AwakeClock;
use crate::builder::Selection;
use crate::library;
use crate::pages::duel::duels::Duels;
use crate::shell::{App, Held, PageId};
use crate::tools;
use crate::webs::{self, Webs};
use crate::work::{Came, Work};

/// `HINTS`: what the voice model is told to expect, at most.
const HINTS: usize = 600;
/// `SAVE_MS`: how often the working copy is written.
const SAVE_MS: i64 = 20_000;
/// How long the app waits, closing, for the last of the sound and of a reading.
const CLOSING: Duration = Duration::from_secs(1);

const NOT_HERE: &str = "A seminar cannot be recorded here yet.";
const HEARS_NOTHING: &str = "The microphone hears nothing: is it muted, or the wrong one? Present\u{2019}s \
                             \u{201c}Camera and microphone\u{2026}\u{201d} chooses it, for the next recording";
const DEAF: &str =
    "To write a seminar out, download the speech model first (Settings \u{203a} Assistant \u{203a} Voice & teaching)";

/// What the person has before them, as it was last looked at.
struct Seen {
    page: PageId,
    deck: (Option<String>, Deck),
    opened: Option<CardId>,
    picked: Option<CardId>,
    groups: DeckGroups,
    /// The turn of the duel's log.
    duel: Option<u64>,
}

/// The seminar being recorded.
struct Live {
    recorder: SeminarRecorder<'static>,
    /// A look at its clock: here as at its sound, which may wait for the microphone first.
    awake: Arc<dyn Fn() -> i64 + Send + Sync>,
    id: String,
    deck: String,
    sound: Option<Work<Heard>>,
    line: Arc<Line>,
    /// The microphone is the seminar's for as long as this is kept (`micHold`).
    _hold: Option<Hold>,
    /// Its microphone is open, and where on its clock the sound begins is known.
    open: bool,
    /// Its microphone hears nothing, and has for a while.
    quiet: bool,
    /// When its working copy was last written.
    saved: i64,
    seen: Seen,
    watch: SeminarDuelWatch,
    /// The duel on the table as it was last seen, kept when another is dealt and when the seminar stops.
    watched: Option<DuelGame>,
}

/// A seminar stopped, whose sound is still being kept.
struct Ending {
    sound: Option<Work<Heard>>,
    seminar: Seminar,
    /// Whether its text was written.
    written: bool,
}

/// `Seminars.Listening`: a seminar being written out: which, and how far into its sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    /// Its deck.
    pub deck: String,
    /// Its id.
    pub id: String,
    /// How far, in milliseconds.
    pub done: i64,
    /// Of how long.
    pub total: i64,
}

/// `Seminars`, held by the app.
#[derive(Default)]
pub struct Seminars {
    files: Option<Arc<Files>>,
    live: Option<Live>,
    ending: Vec<Ending>,
    /// The seminars an app before this one closed on, being recovered.
    keeping: Option<Work<()>>,
    reading: Option<(Work<Told>, Listening)>,
    /// Whether the person keeps a sound that is written out, for who writes it out.
    keeps_sound: Arc<AtomicBool>,
    /// `soundTrouble`: why the seminar has no sound, once it has none.
    pub trouble: Option<&'static str>,
    /// Counted up as anything kept changes, for whoever lists them to read them again.
    pub changed: u64,
}

impl std::fmt::Debug for Seminars {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Seminars").field("recording", &self.recording()).finish_non_exhaustive()
    }
}

impl Held for Seminars {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// The app hands over what a seminar needs of this computer; one the app closed on is recovered now.
pub fn opened_by(app: &mut App, ways: Arc<dyn Ways>) {
    let Some(root) = app.folder.clone() else { return };
    let files = Arc::new(Files::new(root, ways));
    let kept = Arc::clone(&files);
    let keeping = Work::begin("seminars kept", app.waker.clone(), move |_, _| {
        kept.recover();
        kept.sweep();
    });
    app.with(|s: &mut Seminars, _| (s.files, s.keeping) = (Some(files), keeping.ok()));
}

/// What the person did since the last look, stamped, while a seminar records. Asked after every input.
pub(crate) fn follow(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if app.held::<Seminars>().is_some_and(Seminars::recording) && !app.previewing() {
        app.with(|s: &mut Seminars, app| s.looks(app));
    }
}

/// What came of the threads. Whether anything drawn changed.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    app.held::<Seminars>().is_some_and(Seminars::busy) && app.with(|s: &mut Seminars, app| s.hears(app))
}

/// `flushNow()`: the app is closing. What is recorded is written now, and its recording kept as it stands for the next start.
///
/// Whether the disk took it.
pub fn shut(app: &mut App) -> bool {
    app.held::<Seminars>().is_none() || app.with(|s: &mut Seminars, app| s.shuts(app))
}

/// Whether one is being recorded, which is to be kept as the app closes.
pub fn owes(app: &App) -> bool {
    app.held::<Seminars>().is_some_and(|s| s.live.is_some())
}

/// `forgetDeck(deck)`: a deck is deleted: nothing writes a seminar of it again, and one being recorded goes, sound and all.
pub(crate) fn forget_deck(app: &mut App, deck: &str) {
    if app.held::<Seminars>().is_some() {
        app.with(|s: &mut Seminars, _| s.forgets(deck));
    }
}

/// The work ends, or `CLOSING` has passed.
fn ends<T: Send + 'static>(work: &Work<T>) {
    work.stop();
    let begun = Instant::now();
    while begun.elapsed() < CLOSING {
        match work.next() {
            Some(Came::Over) => return,
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

impl Seminars {
    /// A seminar is being recorded.
    pub fn recording(&self) -> bool {
        self.live.is_some()
    }

    /// `paused`.
    pub fn paused(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.recorder.paused())
    }

    /// Its microphone is open and hears nothing, and has for a while.
    pub fn hears_nothing(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.quiet && !live.recorder.paused())
    }

    /// `elapsed`: the seminar's clock.
    pub fn elapsed(&self) -> i64 {
        self.live.as_ref().map_or(0, |live| live.recorder.elapsed())
    }

    /// `Mic.seminar`: whoever else would listen steps aside.
    pub fn holds_the_microphone(&self) -> bool {
        self.recording()
    }

    /// `listening`: the seminar being written out now.
    pub fn listening(&self) -> Option<&Listening> {
        self.reading.as_ref().map(|(_, at)| at)
    }

    /// The seminars' files; none before the app handed its ways over.
    pub fn files(&self) -> Option<&Arc<Files>> {
        self.files.as_ref()
    }

    fn busy(&self) -> bool {
        self.live.is_some() || !self.ending.is_empty() || self.keeping.is_some() || self.reading.is_some()
    }

    /// `canRecord`: the desk alone.
    pub fn can_record(app: &App) -> bool {
        !app.android && !app.guest
    }

    /// `start()`: the deck in the builder is the seminar's.
    pub fn start(&mut self, app: &mut App) {
        if !Self::can_record(app) || self.recording() {
            return;
        }
        let Some(files) = self.files.clone() else { return app.note(NOT_HERE) };
        let Some(deck) = app.builder.deck_id.clone() else {
            return app.note("Save the deck first: a seminar belongs to a saved deck");
        };
        let now = files.ways.now();
        files.comes_back(&deck, None);
        // Of so many one is free, but where the folder will not say so of any: what is written as it ends is refused then, and says why.
        let free = |salt: &i32| !files.knows(&deck, &seminar::id(now, *salt));
        let id = seminar::id(now, (0..100).find(free).unwrap_or(100));
        let print = tools::print(&app.builder.cards, &app.builder.deck);
        let (awake, ways) = (Arc::new(AwakeClock::default()), Arc::clone(&files.ways));
        let looks: Arc<dyn Fn() -> i64 + Send + Sync> = Arc::new(move || awake.of(ways.now()));
        let (now_of, seen_by) = (Arc::clone(&looks), Arc::clone(&looks));
        let mut recorder = SeminarRecorder::new(&id, &deck, &app.builder.name, &print, Box::new(move || now_of()));
        recorder.start();
        *crate::study::halt::held(&files.recording) = Some(id.clone());
        // At once, so a crash in the first seconds leaves a seminar to recover, and not a sound of none.
        files.keep_working(&recorder.finish(Vec::new()));
        let line = Arc::new(Line::default());
        let (its, of) = (Arc::clone(&line), (deck.clone(), id.clone()));
        let (microphone, kept) = (app.settings().record.microphone.clone(), Arc::clone(&files));
        // Whoever listened stops, and whoever would is told that a seminar records.
        let (hold, turn) = app.with(|sound: &mut crate::sound::Sound, _| sound.keep(Owner::Seminar)).ok().unzip();
        let sound = Work::begin("a seminar's sound", app.waker.clone(), move |asked, tell| {
            let (deck, id) = (&of.0, &of.1);
            Sound {
                files: &kept,
                line: &its,
                looks: &*looks,
                deck,
                id,
                microphone: microphone.as_deref(),
                beat: Duration::from_millis(SAVE_MS.unsigned_abs()),
            }
            .records(turn, asked, tell);
        });
        self.trouble = None;
        if sound.is_err() {
            self.silent(app, Heard::None);
        }
        let seen = Seen {
            page: app.page(),
            deck: (Some(deck.clone()), app.builder.deck.clone()),
            opened: app.desk.viewing,
            picked: picked(app),
            groups: app.builder.groups.groups.clone(),
            duel: None,
        };
        let (watch, sound) = (SeminarDuelWatch::default(), sound.ok());
        files.event(&format!("A seminar began ({id})"));
        self.live = Some(Live {
            recorder,
            awake: seen_by,
            id,
            deck,
            sound,
            line,
            _hold: hold,
            open: false,
            quiet: false,
            saved: now,
            seen,
            watch,
            watched: None,
        });
        self.looks(app);
    }

    /// `pause()`: the clock stops, and the synced file is written.
    pub fn pause(&mut self, app: &mut App) {
        let (Some(live), Some(files)) = (&mut self.live, &self.files) else { return };
        live.recorder.pause();
        live.line.writes.store(false, Ordering::SeqCst);
        if !files.keep(&live.recorder.finish(Vec::new()), false) {
            app.failed("The seminar could not be written now; it is kept on this computer");
        }
    }

    /// `resume()`.
    pub fn resume(&mut self) {
        let Some(live) = &mut self.live else { return };
        live.recorder.resume();
        live.line.writes.store(live.open, Ordering::SeqCst);
    }

    /// `mark()`: this moment matters.
    pub fn mark(&mut self, app: &mut App) {
        let Some(live) = self.live.as_mut().filter(|live| !live.recorder.paused()) else { return };
        live.recorder.mark(None);
        app.note(format!("Marked at {}", clock(live.recorder.elapsed())));
    }

    /// `stop()`: the timeline is written whole, and the sound kept at 16 kHz.
    pub fn stop(&mut self, app: &mut App) {
        self.looks(app);
        let (Some(live), Some(files)) = (self.live.take(), self.files.clone()) else { return };
        let seminar = live.recorder.finish(Vec::new());
        live.keep_duel(&files);
        // The working copy goes only once the seminar is written: else it is recovered at the next start.
        let written = files.keep(&seminar, false);
        if written {
            files.drop_working(&seminar);
        }
        *crate::study::halt::held(&files.recording) = None;
        if let Some(sound) = &live.sound {
            sound.stop();
        }
        files.event(&format!("A seminar ended ({}, {} events)", seminar.id, seminar.events.len()));
        self.ending.push(Ending { sound: live.sound, seminar, written });
        self.hears(app);
    }

    fn forgets(&mut self, deck: &str) {
        let Some(files) = &self.files else { return };
        files.forget(deck, None);
        self.changed += 1;
        if self.listening().is_some_and(|at| at.deck == deck) {
            self.reading = None;
        }
        // One that has just stopped is kept no more, and nobody is told that it is.
        for ended in self.ending.extract_if(.., |ended| ended.seminar.deck == deck) {
            files.silences(deck, &ended.seminar.id);
        }
        let Some(live) = self.live.take_if(|live| live.deck == deck) else { return };
        live.line.fate.store(record::DISCARDED, Ordering::SeqCst);
        *crate::study::halt::held(&files.recording) = None;
        files.event(&format!("A seminar was discarded with its deck ({})", live.id));
        // Its sound's thread, let go of, stops and clears what is beside it; with none there is nobody but this to.
        if live.sound.is_none() {
            files.drop_deck(deck);
        }
    }

    fn shuts(&mut self, app: &mut App) -> bool {
        self.stop_transcribing();
        let (mut kept, live) = (true, self.live.take());
        // The one being recorded first: the system may not wait for more.
        if let (Some(live), Some(files)) = (&live, &self.files) {
            live.line.fate.store(record::LEFT, Ordering::SeqCst);
            let seminar = live.recorder.finish(Vec::new());
            // Both: the synced file as it stands, and the copy that says, next time, that the app closed on it.
            kept &= files.keep_working(&seminar);
            kept &= files.keep(&seminar, false);
            kept &= live.keep_duel(files);
            if let Some(sound) = &live.sound {
                ends(sound);
            }
        }
        let begun = Instant::now();
        // What it says last is heard too: of one read to its end the sound may have to go.
        while self.reading.is_some() && begun.elapsed() < CLOSING {
            if !self.hears_reading(app) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.reading = None;
        kept
    }

    /// The seminar goes on without its sound, and says so.
    fn silent(&mut self, app: &mut App, why: Heard) {
        let (trouble, note) = match why {
            Heard::None => (
                "No microphone could be opened: the seminar records what you do without your voice.",
                "No microphone could be opened: the seminar is recording without your voice",
            ),
            Heard::Lost => (
                "The microphone stopped: the seminar goes on without your voice.",
                "The microphone stopped: the seminar is recording without your voice",
            ),
            _ => (
                "The sound's file could not be written: the seminar goes on without your voice.",
                "The seminar's sound could not be written: it is recording without your voice",
            ),
        };
        self.trouble = Some(trouble);
        app.note(note);
    }

    fn hears(&mut self, app: &mut App) -> bool {
        let mut drawn = self.hears_sound(app);
        for at in (0..self.ending.len()).rev() {
            let over = |sound: &Work<Heard>| {
                std::iter::from_fn(|| sound.next()).take_while(|came| *came != Came::Over).for_each(drop);
                matches!(sound.next(), Some(Came::Over))
            };
            if self.ending[at].sound.as_ref().is_none_or(over) {
                let ended = self.ending.remove(at);
                self.changed += 1;
                self.ended(app, &ended);
                drawn = true;
            }
        }
        if self.keeping.as_ref().is_some_and(|work| matches!(work.next(), Some(Came::Over))) {
            self.keeping = None;
            self.changed += 1;
            drawn = true;
        }
        drawn | self.hears_reading(app)
    }

    /// What the microphone's thread says, and the working copy kept each while.
    fn hears_sound(&mut self, app: &mut App) -> bool {
        let (mut trouble, mut told, mut never) = (None, false, false);
        let (Some(live), Some(files)) = (&mut self.live, &self.files) else { return false };
        while let Some(came) = live.sound.as_ref().and_then(Work::next) {
            match came {
                Came::Found(Heard::Open) => {
                    live.recorder.sound_from = live.recorder.elapsed();
                    live.open = true;
                    live.line.writes.store(!live.recorder.paused(), Ordering::SeqCst);
                }
                Came::Found(Heard::Beat) => {}
                Came::Found(of @ (Heard::Quiet { .. } | Heard::Sounds)) => {
                    (live.quiet, told) = (of != Heard::Sounds, true);
                    never |= of == Heard::Quiet { ever: false };
                }
                Came::Found(why) => trouble = Some(why),
                Came::Died(_) => trouble = Some(Heard::Lost),
                Came::Over => live.sound = None,
            }
        }
        (live.awake)();
        let now = files.ways.now();
        if !(0..SAVE_MS).contains(&(now - live.saved)) {
            live.saved = now;
            files.keep_working(&live.recorder.finish(Vec::new()));
            // The moves it tells of are in the duel's own log, which a crash would take with it.
            live.keep_duel(files);
        }
        if never {
            app.note(HEARS_NOTHING);
        }
        let Some(why) = trouble else { return told };
        self.silent(app, why);
        true
    }

    /// A seminar's sound is kept: the person is told, and it is written out when the voice model is here.
    fn ended(&mut self, app: &mut App, ending: &Ending) {
        let s = &ending.seminar;
        if !ending.written {
            return app.failed(
                "The seminar could not be written: it is kept on this computer and recovered when the app next opens",
            );
        }
        app.note(format!("Seminar kept: {}", clock(s.duration_ms)));
        let ear = self.files.as_ref().map(|files| files.ways.ear(&app.settings().ai.voice_model));
        if ear == Some(Ear::Ready) {
            self.transcribe(app, &s.deck, &s.id, false);
        }
    }

    // ---- written out ------------------------------------------------------------

    /// `transcribe(deck, id, again)`: a seminar's sound written out on this computer, from where it was left or `again` from its
    /// start; one at a time.
    pub fn transcribe(&mut self, app: &mut App, deck: &str, id: &str, again: bool) {
        let Some(files) = self.files.clone() else { return };
        let live = self.live.as_ref().is_some_and(|live| live.id == id);
        if self.reading.is_some() || live || files.is_converting(deck, id) {
            return;
        }
        let model = app.settings().ai.voice_model.clone();
        match files.ways.ear(&model) {
            Ear::None => return,
            Ear::NeedsModel => return app.note(DEAF),
            Ear::Ready => {}
        }
        let Some(s) = files.read(deck, id) else { return };
        // Kept again since it was deleted, from a backup or another device.
        files.comes_back(deck, Some(id));
        let wanted = Wanted {
            deck: deck.into(),
            id: id.into(),
            model,
            language: app.settings().ai.seminar.language.clone(),
            hints: hints(app, &s),
            again,
            keeps: Arc::clone(&self.keeps_sound),
        };
        self.keeps_sound.store(app.settings().ai.seminar.keep_audio, Ordering::SeqCst);
        let work = Work::begin("a seminar written out", app.waker.clone(), move |asked, tell| {
            listen::write_out(&files, &wanted, asked, tell);
        });
        match work {
            Ok(work) => {
                let at = Listening { deck: deck.into(), id: id.into(), done: 0, total: 0 };
                self.reading = Some((work, at));
            }
            Err(why) => app.note(why),
        }
    }

    /// `stopTranscribing()`: what it read is kept, and it goes on from there next time.
    pub fn stop_transcribing(&mut self) {
        if let Some((work, _)) = &self.reading {
            work.stop();
        }
    }

    fn hears_reading(&mut self, app: &mut App) -> bool {
        let mut drawn = false;
        self.keeps_sound.store(app.settings().ai.seminar.keep_audio, Ordering::SeqCst);
        while let Some((work, at)) = &mut self.reading {
            let Some(came) = work.next() else { break };
            drawn = true;
            match came {
                Came::Found(Told::At(done, total)) => (at.done, at.total) = (done, total),
                // Its sound stays, whatever the settings have: it may be read again, by another model.
                Came::Found(Told::Written { lines: 0, .. }) => {
                    app.note("The seminar was written out, and no words were heard in it: its sound is kept");
                }
                Came::Found(Told::Written { lines, whole }) => {
                    if let Some(files) = self.files.as_ref().filter(|_| whole) {
                        if app.settings().ai.seminar.keep_audio {
                            files.unmarks(&at.deck, &at.id);
                        } else {
                            // The person keeps no sound once it is written out.
                            files.delete(&at.deck, &at.id, true);
                        }
                    }
                    app.note(format!("Seminar written out: {lines} lines"));
                }
                Came::Found(Told::Not(why)) => app.note(why),
                Came::Died(why) => app.failed(format!("The seminar could not be written out: {why}")),
                Came::Over => {
                    self.reading = None;
                    self.changed += 1;
                }
            }
        }
        drawn
    }

    // ---- the list ---------------------------------------------------------------

    /// Whether sound is written out here, with the model the person chose.
    pub fn ear(&self, app: &App) -> Ear {
        self.files.as_ref().map_or(Ear::None, |files| files.ways.ear(&app.settings().ai.voice_model))
    }

    /// Whether something of this one is still being written: it is recording, its sound is being kept, or it is written out.
    pub fn works_on(&self, deck: &str, id: &str) -> bool {
        self.live.as_ref().is_some_and(|live| live.id == id)
            || self.ending.iter().any(|ending| ending.seminar.id == id)
            || self.files.as_ref().is_some_and(|files| files.is_converting(deck, id))
            || self.listening().is_some_and(|at| at.id == id)
    }

    /// `delete(s, soundOnly)`: a seminar deleted on this device, and unless `sound_only` its text, which every device lets go of.
    /// Never the one recording.
    pub fn delete(&mut self, app: &mut App, deck: &str, id: &str, sound_only: bool) {
        let live = self.live.as_ref().is_some_and(|live| live.id == id);
        let Some(files) = self.files.clone().filter(|_| !live) else { return };
        if !sound_only {
            files.forget(deck, Some(id));
        }
        if !sound_only {
            self.ending.retain(|ended| ended.seminar.id != id);
        }
        // Waited for: a reading of it still under way holds its sound open.
        if let Some((work, _)) = self.reading.take_if(|(_, at)| at.id == id) {
            ends(&work);
        }
        let gone = files.delete(deck, id, sound_only);
        app.note_ended(match (gone, sound_only) {
            (false, _) => Err("The seminar could not be deleted".into()),
            (true, true) => Ok("The seminar's sound is deleted; its text is kept".into()),
            (true, false) => Ok("Seminar deleted".into()),
        });
        self.changed += 1;
    }

    /// `openDuel(s, duelId)`: a duel the seminar played, opened on the Duel page as a replay that is not saved.
    /// Whether it was.
    pub fn open_duel(&self, app: &mut App, s: &Seminar, duel: &str) -> bool {
        let read = self.files.as_ref().and_then(|files| files.root.read(&seminar::duel(&s.deck, &s.id, duel)).ok());
        let record = read.and_then(|bytes| String::from_utf8(bytes).ok()).and_then(|text| DuelCodec::decode(&text));
        let Some(game) = record.and_then(|record| DuelGame::of(&record).ok()) else {
            app.note("That duel is not kept on this computer");
            return false;
        };
        let of = if kotlin::is_blank(&s.deck_name) { "a deck" } else { &s.deck_name };
        let name = format!("Seminar \u{b7} {of}");
        let opened = app.with(|duels: &mut Duels, _| duels.open_game(&name, &game));
        if opened {
            app.go(PageId::Duel, None);
        }
        opened
    }

    // ---- what the person does ---------------------------------------------------

    fn looks(&mut self, app: &App) {
        if let (Some(live), Some(files)) = (&mut self.live, &self.files) {
            live.looks(app, files);
        }
    }
}

/// `neue.selection?.card`.
fn picked(app: &App) -> Option<CardId> {
    app.builder.selection.as_ref().map(|picked| match picked {
        Selection::InDeck(card, ..) | Selection::InPool(card, _) => *card,
    })
}

impl Live {
    /// `keepDuel`: the duel on the table kept whole beside the sound, once anything was played.
    /// Whether the disk took it.
    fn keep_duel(&self, files: &Files) -> bool {
        let Some(game) = self.watched.as_ref().filter(|game| game.played().len() > game.floor) else { return true };
        let id = if kotlin::is_blank(&game.header.id) { "duel" } else { &game.header.id };
        let path = seminar::duel(&self.deck, &self.id, id);
        match DuelCodec::encode(&game.record("Seminar", None, None, files.ways.now())) {
            Ok(text) => files.write_here(&path, &text),
            Err(why) => {
                files.event(&format!("A seminar's duel could not be written: {why}"));
                false
            }
        }
    }

    /// Every hook of Kotlin's `listen(r)`: what changed since the last look.
    fn looks(&mut self, app: &App, files: &Files) {
        let name = |id: CardId| app.builder.cards.by_id(id).map(|card| card.name.clone());
        let page = app.page();
        if page != self.seen.page {
            self.seen.page = page;
            self.recorder.page(page.title());
        }
        let b = &app.builder;
        if b.deck_id != self.seen.deck.0 {
            let before = std::mem::replace(&mut self.seen.deck, (b.deck_id.clone(), b.deck.clone()));
            // The same cards with an id now, where they had none: that deck saved for the first time, and none opened. Never told by
            // its name, which a deck never saved shares with many (B924).
            let saved = before.0.is_none() && !before.1.is_empty() && before.1 == b.deck;
            if !saved {
                let at = b.deck_id.as_deref().unwrap_or_default();
                self.recorder.add(DECK_OPENED, &format!("Opened the deck {}", b.name), &[(WHERE, at)]);
            }
        } else if b.deck != self.seen.deck.1 {
            let before = std::mem::replace(&mut self.seen.deck.1, b.deck.clone());
            // Edits to another deck opened meanwhile are that deck's.
            if b.deck_id.as_deref() == Some(&self.deck) {
                self.recorder.deck(&before, &b.deck, &name);
            }
        }
        let (opened, picked) = (app.desk.viewing, picked(app));
        for (now, was, kind, did) in [
            (opened, &mut self.seen.opened, CARD_OPENED, "Opened"),
            (picked, &mut self.seen.picked, CARD_SELECTED, "Selected"),
        ] {
            if now == *was {
                continue;
            }
            *was = now;
            if let Some((id, called)) = now.and_then(|id| Some((id, name(id)?))) {
                self.recorder.add(kind, &format!("{did} {called}"), &[(CARD, &id.0.to_string())]);
            }
        }
        if b.groups.groups != self.seen.groups {
            let before = std::mem::replace(&mut self.seen.groups, b.groups.groups.clone());
            if b.deck_id.as_deref() == Some(&self.deck)
                && let Some(words) = group_words(&before, &b.groups.groups)
            {
                self.recorder.add(GROUPS, &words, &[]);
            }
        }
        if let Some(duels) = app.held::<Duels>() {
            self.looks_at(app, duels, files);
        }
    }

    /// The duel's table, through the seat the person sits at.
    fn looks_at(&mut self, app: &App, duels: &Duels, files: &Files) {
        let turn = Some(duels.turn());
        let Some(game) = duels.game.as_ref().filter(|_| turn != self.seen.duel) else { return };
        self.seen.duel = turn;
        // Another deal: the duel before it is kept, to be opened again.
        if self.watched.as_ref().is_some_and(|before| before.header.id != game.header.id) {
            self.keep_duel(files);
        }
        let (pool, seat) = (duels.pool(app), duels.bottom);
        let said = if self.watched.is_none() {
            Ok(self.watch.adopt(Some(game), seat, &pool))
        } else {
            let say = |before: &DuelState, after: &DuelState, e: &DuelEntry, viewer: i32| {
                words::say(before, after, e, Some(viewer), &pool, &ScriptBook::empty()).unwrap_or_default()
            };
            self.watch.read(Some(game), seat, &pool, &say)
        };
        self.watched = Some(game.clone());
        for said in said.unwrap_or_default() {
            let refs: Vec<(&str, &str)> = said.refs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            self.recorder.add(said.kind, &said.words, &refs);
        }
    }
}

/// `hints(s, deck)`: what the voice model is told to expect: the names of the seminar's own deck, never another's.
fn hints(app: &mut App, s: &Seminar) -> String {
    tools::follow(app);
    let ids: Vec<CardId> = app.with(|webs: &mut Webs, app| {
        let deck = webs.deck(&s.deck).map(|stored| webs::deck_of(app, stored));
        deck.map(|deck| deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect()).unwrap_or_default()
    });
    let mut met: Vec<CardId> = Vec::new();
    for id in ids {
        if !met.contains(&id) {
            met.push(id);
        }
    }
    let names: Vec<&str> =
        met.iter().filter_map(|id| app.builder.cards.by_id(*id)).map(|card| card.name.as_str()).collect();
    let about = if kotlin::is_blank(&s.deck_name) { String::new() } else { format!(" about {}", s.deck_name) };
    tools::units(&format!("A Yu-Gi-Oh! deck seminar{about}. {}", names.join(", ")), HINTS)
}

/// `Seminars.clock(ms)`.
pub fn clock(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// `Seminars.day(at)`: the day it began, where the device is.
pub fn day(at: i64, zone: fn(i64) -> i64) -> String {
    if at <= 0 { String::new() } else { library::day(at.wrapping_add(zone(at))) }
}

/// `Seminars.state(s, sound)`: where a seminar stands, in words.
pub fn state(s: &Seminar, sound: bool) -> String {
    let written = match s.transcription.state.as_str() {
        DONE => format!("written out, {} lines", s.speech.len()),
        PARTIAL => format!("written out to {}", clock(s.transcription.up_to_ms)),
        _ => "not written out".into(),
    };
    let heard = if sound { "its sound on this computer" } else { "no sound here" };
    let cut = if seminar_recovery::interrupted(s) { " \u{b7} the app closed during it" } else { "" };
    format!("{} things done \u{b7} {written} \u{b7} {heard}{cut}", s.events.len())
}

/// `Seminars.groupWords(before, after)`: what changed in the groups, in a line; none when nothing a person would name did.
pub fn group_words(before: &DeckGroups, after: &DeckGroups) -> Option<String> {
    let named = |of: &DeckGroups, id: &str| of.groups.iter().rfind(|g| g.id == id).map(|g| g.name.clone());
    let ids = |of: &DeckGroups| {
        let mut ids: Vec<String> = Vec::new();
        for group in &of.groups {
            if !ids.contains(&group.id) {
                ids.push(group.id.clone());
            }
        }
        ids
    };
    let (was, now) = (ids(before), ids(after));
    let mut parts = Vec::new();
    let new = now.iter().filter(|id| !was.contains(id));
    parts.extend(new.filter_map(|id| named(after, id)).map(|name| format!("Added the group {name}")));
    let gone = was.iter().filter(|id| !now.contains(id));
    parts.extend(gone.filter_map(|id| named(before, id)).map(|name| format!("Removed the group {name}")));
    for id in &now {
        if let (Some(old), Some(new)) = (named(before, id), named(after, id))
            && old != new
        {
            parts.push(format!("Renamed {old} to {new}"));
        }
    }
    let at = |of: &DeckGroups, card: CardId| of.assignments.iter().find(|(c, _)| *c == card).map(|(_, id)| id.clone());
    let mut cards: Vec<CardId> = Vec::new();
    for (card, _) in before.assignments.iter().chain(&after.assignments) {
        if !cards.contains(card) && at(before, *card) != at(after, *card) {
            cards.push(*card);
        }
    }
    match cards.len() {
        0 => {}
        1 => parts.push("Regrouped a card".into()),
        n => parts.push(format!("Regrouped {n} cards")),
    }
    let first = parts.first()?.clone();
    // One sentence: the first keeps its capital.
    let rest = parts[1..].iter().map(|part| format!("; {}{}", part[..1].to_ascii_lowercase(), &part[1..]));
    Some(rest.fold(first, |all, part| all + &part))
}
