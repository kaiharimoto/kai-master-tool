//! A seminar's sound written out on this computer (`Seminars.transcribe`): a window at a time, cut between words, each segment on
//! the seminar's own clock, and kept as it goes, so that one stopped, by the person or as the app ends, goes on from where it
//! was. One at a time, away from the window; whoever listens meanwhile has the speech model first.

use std::sync::Arc;
use std::time::Duration;

use neue_core::ai::seminar::seminar::{self as paths, DONE, PARTIAL, Seminar, Transcription};
use neue_core::ai::seminar::seminar_listening::{self as listening, FRAME_MS, MAX_MS, RATE};
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_sound::mic::Owner;
use neue_takes::sound::Reader;

use super::kept::Kept;
use super::recording::Recorder;
use super::{clock, raw};
use crate::ai::hearing;
use crate::shell::App;
use crate::sound::Sound;
use crate::work::{Asked, Came, Tell, Work};

/// `HINTS`: what the model is told to expect, at most, in UTF-16 units.
const HINTS: usize = 600;
/// `YIELD_MS`: how long it waits between looks while somebody else has the microphone.
const YIELD: Duration = Duration::from_millis(500);
/// `SAVE_WINDOWS`: the text is written after so many windows, and at the end: each write is a whole file to sync.
const SAVE_WINDOWS: usize = 8;

/// What comes of it.
enum Told {
    /// So far into it, of so much, in ms.
    Far(i64, i64),
    /// It is over: why nothing came of it, or the seminar as it is now, whole or not.
    Over(Result<Box<Seminar>, &'static str>),
    /// The model failed, and why; what was written out before is kept.
    Failed(String),
}

/// The one being written out.
pub(super) struct Writing {
    pub deck: String,
    pub id: String,
    done: i64,
    total: i64,
    work: Work<Told>,
}

impl Writing {
    /// `0:20 of 12:01`.
    pub fn so_far(&self) -> String {
        format!("{} of {}", clock(self.done), clock(self.total))
    }

    pub fn stop(&self) {
        self.work.stop();
    }
}

/// `transcribe(deck, id, again)`: it written out, `again` from its start.
pub(super) fn begin(app: &mut App, deck: &str, id: &str, again: bool) {
    app.with(|own: &mut Recorder, app| own.begins_writing(app, deck, id, again));
}

/// `stopTranscribing()`: what was read is kept.
pub(super) fn stop(app: &mut App) {
    app.with(|own: &mut Recorder, _| {
        if let Some(writing) = &own.writing {
            writing.stop();
        }
    });
}

impl Recorder {
    pub(super) fn begins_writing(&mut self, app: &mut App, deck: &str, id: &str, again: bool) {
        let Some(kept) = self.kept_here().filter(|kept| self.writing.is_none() && !kept.converting(deck, id)) else {
            return;
        };
        let model = hearing::model(app);
        let sound = app.with(|sound: &mut Sound, _| sound.clone());
        if !sound.writes_seminars() {
            return;
        }
        if sound.needs_model(model) {
            app.note("To write a seminar out, download the voice model first (Settings \u{203a} Voice)");
            return;
        }
        let language = app.settings().ai.seminar.language.clone();
        let (deck, id) = (deck.to_string(), id.to_string());
        let names = names(app, &deck);
        let order = Order { deck: deck.clone(), id: id.clone(), model, again, language, names };
        let does = move |asked: &Asked, tell: &Tell<Told>| {
            let told = written(&kept, &sound, &order, asked, tell);
            tell.say(told);
        };
        match Work::begin("a seminar written out", app.waker.clone(), does) {
            Ok(work) => self.writing = Some(Writing { deck, id, done: 0, total: 0, work }),
            Err(why) => app.note(why),
        }
    }

    /// What came of it since the last look. Whether any of it is drawn.
    pub(super) fn hears_writing(&mut self, app: &mut App) -> bool {
        let mut any = false;
        while let Some(came) = self.writing.as_ref().and_then(|writing| writing.work.next()) {
            any = true;
            match came {
                Came::Found(Told::Far(done, total)) => {
                    if let Some(writing) = &mut self.writing {
                        (writing.done, writing.total) = (done, total);
                    }
                    continue;
                }
                Came::Found(Told::Over(Err(why))) => app.note(why),
                Came::Found(Told::Over(Ok(s))) => {
                    if s.transcription.state == DONE {
                        if let Some(kept) = self.kept_here().filter(|_| !app.settings().ai.seminar.keep_audio) {
                            // It is not kept once it is written out.
                            let sound = paths::audio(&s.deck, &s.id);
                            for path in [raw(&sound), sound] {
                                let _ = kept.root.remove_file(&path);
                            }
                        }
                        app.note(format!("Seminar written out: {} lines", s.speech.len()));
                    }
                }
                Came::Found(Told::Failed(why)) | Came::Died(why) => {
                    app.note(format!("The seminar could not be written out: {why}"));
                }
                Came::Over => {}
            }
            self.writing = None;
            self.changed += 1;
        }
        any
    }
}

/// The seminar's own deck's cards by name (`deckOf`): the builder's while it is open there, else the library's.
fn names(app: &App, deck: &str) -> Vec<String> {
    let named = |deck: &Deck| {
        let mut seen = std::collections::HashSet::new();
        let all = deck.main.iter().chain(&deck.extra).chain(&deck.side).filter(|id| seen.insert(**id));
        all.filter_map(|id| Some(app.builder.cards.by_id(*id)?.name.clone())).collect()
    };
    if app.builder.deck_id.as_deref() == Some(deck) {
        return named(&app.builder.deck);
    }
    let stored = app.library.as_ref().and_then(|library| neue_store::decks::by_id(library, deck).ok()?);
    stored.map(|stored| named(&stored.entry.deck)).unwrap_or_default()
}

/// `hints(s, deck)`.
fn hints(s: &Seminar, names: &[String]) -> String {
    let about = if kotlin::is_blank(&s.deck_name) { String::new() } else { format!(" about {}", s.deck_name) };
    let all = format!("A Yu-Gi-Oh! deck seminar{about}. {}", names.join(", "));
    String::from_utf16_lossy(&all.encode_utf16().take(HINTS).collect::<Vec<_>>())
}

/// What is to be written out, and how.
struct Order {
    deck: String,
    id: String,
    model: VoiceModel,
    again: bool,
    language: String,
    names: Vec<String>,
}

/// `listen(deck, id, model, again)`.
fn written(kept: &Arc<Kept>, sound: &Sound, order: &Order, asked: &Asked, tell: &Tell<Told>) -> Told {
    const NO_SOUND: Told = Told::Over(Err("No sound is kept for this seminar"));
    let (deck, id) = (&order.deck, &order.id);
    let Some(mut s) = kept.text(deck, id) else { return NO_SOUND };
    // Again from the start: what was written out before stays past the point the new reading has come to, so that one stopped
    // early loses nothing.
    let before = if order.again { std::mem::take(&mut s.speech) } else { Vec::new() };
    if order.again {
        s.transcription = Transcription::default();
    }
    // One an end of the app left as it was recorded.
    kept.convert(deck, id);
    let path = kept.root.file_path(&paths::audio(deck, id)).ok();
    let reader = path.and_then(|path| Reader::open(&path).ok().flatten());
    let Some(mut reader) = reader.filter(|r| usize::try_from(r.rate()) == Ok(RATE) && r.channels() == 1) else {
        return NO_SOUND;
    };
    let hints = hints(&s, &order.names);
    let rate = RATE as i64;
    let total = reader.samples().1 * 1_000 / rate;
    let mut at = s.transcription.up_to_ms.clamp(0, total);
    // What was read before is passed over, a second at a time.
    let (mut given, skip) = (0, at * rate / 1_000);
    while given < skip {
        given = skip.min(given + rate);
        if reader.take(given).is_err() {
            return NO_SOUND;
        }
    }
    let most = (MAX_MS + 4_000) * RATE / 1_000;
    let mut held: Vec<f32> = Vec::with_capacity(most);
    let mut speech = s.speech.clone();
    let mut unsaved = 0;
    let mut failed = None;
    tell.say(Told::Far(at, total));
    while !asked.stopped() {
        // Whoever listens now, at the table or to Ai, has the model first.
        if sound.owner().is_some_and(|owner| owner != Owner::Seminar) {
            std::thread::sleep(YIELD);
            continue;
        }
        let some = i64::try_from(most - held.len()).unwrap_or(0).min(reader.samples().1);
        if some > 0 {
            given += some;
            match reader.take(given) {
                Ok(got) => held.extend(got.iter().map(|sample| f32::from(*sample) / 32_768.0)),
                Err(why) => {
                    failed = Some(why.to_string());
                    break;
                }
            }
        }
        if held.is_empty() {
            break;
        }
        let levels = listening::levels(&held);
        let ended = reader.samples().1 == 0;
        let frames = listening::cut(&levels, ended);
        let cut = (frames * RATE * FRAME_MS / 1_000).min(held.len());
        let end = at + cut as i64 * 1_000 / rate;
        if listening::heard(&levels[..frames.min(levels.len())]) {
            match sound.segments(order.model, &held[..cut], &hints, &order.language) {
                Ok(segments) => {
                    let placed = listening::place(s.sound_from + at, s.sound_from + end, &segments);
                    speech = listening::merge(&speech, s.sound_from + at, &placed);
                }
                Err(why) => {
                    failed = Some(why);
                    break;
                }
            }
        }
        held.drain(..cut);
        at = end;
        let state = if held.is_empty() && ended { DONE } else { PARTIAL };
        s.speech = listening::with_tail(&speech, &before, s.sound_from + at);
        s.transcription = Transcription {
            state: state.to_string(),
            up_to_ms: at,
            model: order.model.id().to_string(),
            language: order.language.clone(),
            at: crate::library::now(),
        };
        unsaved += 1;
        if unsaved >= SAVE_WINDOWS || state == DONE {
            // Deleted while it was being written out, it is not written back.
            if !kept.save(&s, true) {
                return if kept.is_kept(deck, id) {
                    Told::Failed("its text could not be written".into())
                } else {
                    Told::Over(Ok(Box::new(Seminar { transcription: Transcription::default(), ..s })))
                };
            }
            unsaved = 0;
        }
        tell.say(Told::Far(at, total));
        if cut == 0 {
            break;
        }
    }
    if unsaved > 0 {
        kept.save(&s, true);
    }
    failed.map_or_else(|| Told::Over(Ok(Box::new(s))), Told::Failed)
}
