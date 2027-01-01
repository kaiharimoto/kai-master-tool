//! What pages hear and sound with: the one seam to the microphone, words read aloud and the speaker (`Voice`, `Mic`, `Speaker`).
//! The app hands the devices in ([`sound_over`]); a scene and a test have none, and there nobody can listen or speak and nothing
//! plays.
//!
//! A page keeps what it is given, a [`Listening`], a [`Reading`] or a [`Playing`], and lets it go to end it at once. Whatever
//! is heard comes with the window's own ticks, as the rest of its work does.

use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_sound::mic::{Hold, Mic, Owner, Turn};
use neue_sound::speaker::{self, NoSpeaker, Playing, Speaker};
use neue_sound::{Ask, Heard, Voice};

use crate::chessy::sounds::{ByTheApp, Speakers};
use crate::shell::{App, Held, Waker};
use crate::work::{Came, Work};

/// Said wherever the system's ordinary recogniser listens, and for as long as it does (B1647).
pub const ORDINARY: &str = "Your phone's speech service is listening. It may send what you say to its maker.";

/// Whether the system's ordinary recogniser is the one that listens, and whether a screen reader was told of it.
#[derive(Default)]
pub(crate) struct Ordinary {
    pub listens: bool,
    pub told: bool,
}

impl Ordinary {
    /// It listens from now on. Whether a reader is to be told of it: the first time alone, until `told` is taken back.
    pub fn begins(&mut self) -> bool {
        self.listens = true;
        !std::mem::replace(&mut self.told, true)
    }
}

/// What this device hears and sounds with. A copy is the same one: whoever listens by it is told of whoever listens by the other.
#[derive(Clone)]
pub struct Sound {
    voice: Option<Arc<dyn Voice>>,
    speaker: Arc<dyn Speaker>,
    mic: Mic,
}

impl Held for Sound {
    fn make(_: &App) -> Self {
        Sound { voice: None, speaker: Arc::new(NoSpeaker), mic: Mic::default() }
    }
}

/// From now on pages hear and speak by `voice`, and sound by `speaker`: Chessy too.
pub fn sound_over(app: &mut App, voice: Arc<dyn Voice>, speaker: Arc<dyn Speaker>) {
    app.with(|speakers: &mut Speakers, _| speakers.0 = Some(Rc::new(ByTheApp(speaker.clone()))));
    app.with(|sound: &mut Sound, _| {
        sound.voice = Some(voice);
        sound.speaker = speaker;
    });
}

/// The app ends: whoever listens is let go of, and nothing more is read aloud.
pub fn closing(app: &mut App) {
    app.with(|sound: &mut Sound, _| {
        sound.mic.shut();
        if let Some(voice) = &sound.voice {
            voice.close();
        }
    });
}

/// Why nobody listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deaf {
    /// There is no way to listen here.
    NoMicrophone,
    /// Someone keeps the microphone: a seminar being recorded.
    Taken(Owner),
    /// It could not be begun, and why.
    Failed(String),
}

/// Somebody listening, for as long as it is kept.
pub struct Listening {
    hold: Hold,
    work: Work<Heard>,
}

impl Listening {
    /// It stops listening, and what was heard so far is still written out.
    pub fn stop(&self) {
        self.hold.stop();
    }

    /// Who took the microphone from it, when someone else did: it hears nothing more.
    pub fn taken_by(&self) -> Option<Owner> {
        self.hold.taken_by()
    }

    /// The next thing heard, or its end; none while there is nothing new. A thread that died is said as a failure.
    pub fn next(&self) -> Option<Option<Heard>> {
        Some(match self.work.next()? {
            Came::Found(heard) => Some(heard),
            Came::Died(why) => Some(Heard::Failed(why)),
            Came::Over => None,
        })
    }
}

/// Words being read aloud, for as long as it is kept.
pub struct Reading(Work<()>);

impl Reading {
    /// Whether they are read, or were stopped.
    pub fn over(&self) -> bool {
        matches!(self.0.next(), Some(Came::Over | Came::Died(_)))
    }
}

/// A speech model on its way, for as long as it is kept.
pub struct Downloading(Work<Result<u64, String>>);

impl Downloading {
    /// The bytes so far or why it stopped, then its end; none while there is nothing new. An end with no failure before it is a
    /// model in its place.
    pub fn next(&self) -> Option<Option<Result<u64, String>>> {
        Some(match self.0.next()? {
            Came::Found(so_far) => Some(so_far),
            Came::Died(why) => Some(Err(why)),
            Came::Over => None,
        })
    }
}

impl Sound {
    /// `Voice.canListen`.
    pub fn can_listen(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.can_listen())
    }

    /// `Voice.usesModels`.
    pub fn uses_models(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.uses_models())
    }

    /// `Voice.needsModel(model)`.
    pub fn needs_model(&self, model: VoiceModel) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.needs_model(model))
    }

    /// Whether what is said is written out here as things stand: by the system, or with `model`, which is here.
    pub fn writes_out(&self, model: VoiceModel) -> bool {
        self.voice.as_ref().is_some_and(|voice| !voice.uses_models() || !voice.needs_model(model))
    }

    /// Whether this device has a voice at all: a scene and most tests have none.
    pub fn is_here(&self) -> bool {
        self.voice.is_some()
    }

    /// `Voice.canSpeak`.
    pub fn can_speak(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.can_speak())
    }

    /// Who listens now (`Mic.owner`): what the window says while anybody does.
    pub fn owner(&self) -> Option<Owner> {
        self.mic.owner()
    }

    /// `owner` listens for `ask`. Whoever listened before stops, and is told ([`Listening::taken_by`]).
    ///
    /// # Errors
    ///
    /// Why nobody listens.
    pub fn listen(&self, owner: Owner, ask: Ask, waker: Waker) -> Result<Listening, Deaf> {
        let voice = Arc::clone(self.voice.as_ref().ok_or(Deaf::NoMicrophone)?);
        let (hold, turn) = self.mic.take(owner).map_err(Deaf::Taken)?;
        let work = Work::begin("listening", waker, move |_, tell| {
            voice.listen(&ask, turn, &mut |heard| tell.say(heard));
        });
        Ok(Listening { hold, work: work.map_err(Deaf::Failed)? })
    }

    /// `owner`'s turn at the microphone for as long as the hold is kept, to open it by itself: a seminar's, which is recorded and
    /// not listened to. Whoever listened before stops, and is told.
    ///
    /// # Errors
    ///
    /// Who keeps it.
    pub fn keep(&self, owner: Owner) -> Result<(Hold, Turn), Owner> {
        self.mic.take(owner)
    }

    /// Whether a seminar's sound can be written out here (`SeminarSpeech.canTranscribe`).
    pub fn writes_seminars(&self) -> bool {
        self.voice.as_ref().is_some_and(|voice| voice.writes_seminars())
    }

    /// A window of a seminar's sound written out: it takes as long as it takes, and is never called by the window.
    ///
    /// # Errors
    ///
    /// Why it was not, in words.
    pub fn segments(
        &self,
        model: VoiceModel,
        samples: &[f32],
        hints: &str,
        language: &str,
    ) -> Result<Vec<Raw>, String> {
        let voice = self.voice.as_ref().ok_or("There is no speech model here")?;
        voice.segments(model, samples, hints, language)
    }

    /// Whoever listens stops, and what they heard is written out (`Voice.stopListening`).
    pub fn stop_listening(&self) {
        self.mic.stop();
    }

    /// `Voice.download(model)`; none where there is nothing to download with.
    pub fn download(&self, model: VoiceModel, waker: Waker) -> Option<Downloading> {
        let voice = Arc::clone(self.voice.as_ref()?);
        let work = Work::begin("the speech model", waker, move |asked, tell| {
            let mut told = 0;
            let done = voice.download(model, &mut |bytes| {
                // A bar of a hundredth's steps: not every piece wakes the window.
                if bytes.saturating_sub(told) >= model.bytes() / 100 {
                    told = bytes;
                    tell.say(Ok(bytes));
                }
                !asked.stopped()
            });
            if let Err(why) = done {
                tell.say(Err(why));
            }
        });
        work.ok().map(Downloading)
    }

    /// `Voice.prewarm(model)`, away from the window. It is not waited for.
    pub fn prewarm(&self, model: VoiceModel) {
        let Some(voice) = self.voice.clone() else { return };
        let _ = Work::<()>::begin("the speech model made ready", Waker::default(), move |_, _| voice.prewarm(model));
    }

    /// `text` read aloud at `rate` for as long as what is given back is kept; none where nothing can speak. Whatever was being
    /// read stops.
    pub fn speak(&self, text: &str, rate: f32, waker: Waker) -> Option<Reading> {
        let voice = self.voice.clone().filter(|voice| voice.can_speak())?;
        let (text, mut leaving) = (text.to_string(), self.mic.leaving());
        let work = Work::begin("reading aloud", waker, move |asked, _| {
            leaving.wait();
            voice.speak(&text, rate, &|| !asked.stopped());
        });
        work.ok().map(Reading)
    }

    /// `Voice.stopSpeaking()`.
    pub fn stop_speaking(&self) {
        if let Some(voice) = &self.voice {
            voice.stop_speaking();
        }
    }

    /// `Speaker.play(pcm, rate, from)`.
    pub fn play(&self, pcm: Arc<[i16]>, rate: u32, from: usize) -> Option<Playing> {
        speaker::play(self.speaker.as_ref(), pcm, rate, from)
    }

    /// `Speaker.stream(rate, fill)`.
    pub fn stream(&self, rate: u32, fill: impl FnMut(&mut [i16]) + Send + 'static) -> Playing {
        speaker::stream(self.speaker.as_ref(), rate, fill)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_sound::mic::Turn;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;

    /// A voice that hears two things and waits to be stopped, and reads until it is.
    #[derive(Default)]
    struct MadeUp {
        read: Mutex<Vec<String>>,
        closed: Mutex<bool>,
    }

    impl Voice for MadeUp {
        fn can_listen(&self) -> bool {
            true
        }

        fn uses_models(&self) -> bool {
            true
        }

        fn needs_model(&self, model: VoiceModel) -> bool {
            model == VoiceModel::Base
        }

        fn download(&self, model: VoiceModel, goes_on: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
            let whole = model.bytes();
            for bytes in [1, whole / 2, whole / 2 + 1, whole] {
                if !goes_on(bytes) {
                    return Err("Stopped.".to_string());
                }
            }
            if model == VoiceModel::Base { Err("damaged".to_string()) } else { Ok(()) }
        }

        fn listen(&self, ask: &Ask, turn: Turn, hears: &mut dyn FnMut(Heard)) {
            hears(Heard::Level(0.5));
            assert_ne!(ask.hints, "die", "as it was told to");
            while !turn.asked().stopped() {
                std::thread::sleep(Duration::from_millis(1));
            }
            if !turn.asked().gone() {
                hears(Heard::Final(ask.hints.clone()));
            }
        }

        fn prewarm(&self, model: VoiceModel) {
            self.read.lock().expect("a list").push(model.id().to_string());
        }

        fn can_speak(&self) -> bool {
            true
        }

        fn speak(&self, text: &str, rate: f32, wanted: &dyn Fn() -> bool) {
            self.read.lock().expect("a list").push(format!("{text} at {rate}"));
            while text == "long" && wanted() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        fn stop_speaking(&self) {}

        fn close(&self) {
            *self.closed.lock().expect("a flag") = true;
        }
    }

    fn sound() -> (Sound, Arc<MadeUp>) {
        let voice = Arc::new(MadeUp::default());
        let sound = Sound { voice: Some(voice.clone()), speaker: Arc::new(NoSpeaker), mic: Mic::default() };
        (sound, voice)
    }

    fn ask(hints: &str) -> Ask {
        Ask { model: VoiceModel::BaseEn, hints: hints.to_string(), command: true }
    }

    fn until<T>(next: impl Fn() -> Option<T>) -> T {
        let begun = Instant::now();
        loop {
            if let Some(came) = next() {
                return came;
            }
            assert!(begun.elapsed() < Duration::from_secs(20), "it never came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn what_is_heard_comes_to_the_page_and_ends() {
        let (sound, _) = sound();
        let listening = sound.listen(Owner::Duel, ask("draw"), Waker::default()).expect("listening");
        assert_eq!(sound.owner(), Some(Owner::Duel));
        assert_eq!(until(|| listening.next()), Some(Heard::Level(0.5)));
        listening.stop();
        assert_eq!(until(|| listening.next()), Some(Heard::Final("draw".into())));
        assert_eq!(until(|| listening.next()), None);
        assert_eq!(sound.owner(), None);
        let died = sound.listen(Owner::Duel, ask("die"), Waker::default()).expect("listening");
        assert_eq!(until(|| died.next()), Some(Heard::Level(0.5)));
        assert!(matches!(until(|| died.next()), Some(Heard::Failed(why)) if why.contains("as it was told to")));
        assert_eq!((until(|| died.next()), sound.owner()), (None, None));
    }

    #[test]
    fn whoever_is_refused_is_told_who_has_the_microphone() {
        let (sound, _) = sound();
        let ai = sound.listen(Owner::Ai, ask("a"), Waker::default()).expect("listening");
        let seminar = sound.listen(Owner::Seminar, ask("b"), Waker::default()).expect("listening");
        assert_eq!(ai.taken_by(), Some(Owner::Seminar));
        let refused = sound.listen(Owner::Duel, ask("c"), Waker::default());
        assert_eq!(refused.err(), Some(Deaf::Taken(Owner::Seminar)));
        drop(seminar);
        assert!(sound.listen(Owner::Duel, ask("c"), Waker::default()).is_ok());
        let none = Sound { voice: None, ..sound };
        assert_eq!(none.listen(Owner::Ai, ask("a"), Waker::default()).err(), Some(Deaf::NoMicrophone));
        assert!(!none.can_listen() && !none.can_speak() && !none.uses_models() && !none.needs_model(VoiceModel::Base));
        assert!(
            none.speak("x", 1.0, Waker::default()).is_none()
                && none.download(VoiceModel::Base, Waker::default()).is_none()
        );
    }

    #[test]
    fn a_model_s_download_is_told_by_the_hundredth_and_by_its_end() {
        let (sound, _) = sound();
        let all = |model: VoiceModel| {
            let work = sound.download(model, Waker::default()).expect("begun");
            std::iter::from_fn(move || until(|| work.next())).collect::<Vec<_>>()
        };
        let whole = VoiceModel::TinyEn.bytes();
        assert_eq!(all(VoiceModel::TinyEn), [Ok(whole / 2), Ok(whole)]);
        assert_eq!(all(VoiceModel::Base).pop(), Some(Err("damaged".to_string())));
    }

    #[test]
    fn words_are_read_for_as_long_as_the_page_keeps_them() {
        let (sound, voice) = sound();
        let short = sound.speak("short", 1.5, Waker::default()).expect("reading");
        until(|| short.over().then_some(()));
        let long = sound.speak("long", 1.0, Waker::default()).expect("reading");
        until(|| (voice.read.lock().expect("a list").len() == 2).then_some(()));
        assert!(!long.over());
        drop(long);
        until(|| (Arc::strong_count(&voice) == 2).then_some(()));
        sound.prewarm(VoiceModel::Base);
        until(|| (voice.read.lock().expect("a list").len() == 3).then_some(()));
        assert_eq!(*voice.read.lock().expect("a list"), ["short at 1.5", "long at 1", "base"]);
    }

    /// A device that keeps what it is to play.
    #[derive(Default)]
    struct Kept(Mutex<Vec<speaker::Feed>>);

    impl Speaker for Kept {
        fn open(&self, feed: speaker::Feed) {
            self.0.lock().expect("a list").push(feed);
        }
    }

    #[test]
    fn chessy_sounds_by_the_speaker_the_app_hands_in() {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        let device = Arc::new(Kept::default());
        sound_over(&mut app, Arc::new(MadeUp::default()), device.clone());
        let hers = app.held::<Speakers>().and_then(|speakers| speakers.0.clone()).expect("her speaker");
        let playing = hers.stream(32_000, Box::new(|out| out.fill(16_384)));
        let mut feed = device.0.lock().expect("a list").pop().expect("the machine's own speaker is asked");
        let mut out = [0.0; 64];
        assert!(feed.draw(&mut out, 1, 32_000, Duration::ZERO));
        assert_eq!((feed.rate(), out), (32_000, [0.5; 64]));
        assert!(feed.draw(&mut out, 1, 32_000, Duration::ZERO));
        assert_eq!(playing.heard(), Some(2));
        playing.stop();
        assert!(!feed.draw(&mut out, 1, 32_000, Duration::ZERO), "stopped with her");
        // Where there is no device nothing plays, and nobody waits for it.
        sound_over(&mut app, Arc::new(MadeUp::default()), Arc::new(NoSpeaker));
        let hers = app.held::<Speakers>().and_then(|speakers| speakers.0.clone()).expect("her speaker");
        assert_eq!(hers.stream(32_000, Box::new(|_| ())).heard(), None);
    }

    #[test]
    fn the_app_s_end_lets_go_of_everything() {
        let (sound, voice) = sound();
        let listening = sound.listen(Owner::Seminar, ask("a"), Waker::default()).expect("listening");
        assert_eq!(until(|| listening.next()), Some(Heard::Level(0.5)));
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        app.with(|held: &mut Sound, _| *held = sound);
        closing(&mut app);
        assert!(*voice.closed.lock().expect("a flag"));
        assert_eq!(until(|| listening.next()), None, "not a word more");
    }
}
