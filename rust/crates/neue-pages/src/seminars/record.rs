//! The microphone of a seminar being recorded, on a thread of its own: opened, its sound written as it comes, and once the seminar
//! stops brought to 16 kHz.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::seminar::{seminar, seminar_listening};
use neue_core::present::record::wav;
use neue_sound::mic::Turn;

use super::files::Files;
use super::wave::{bytes, raw_of};
use super::ways::Microphone;
use crate::work::{Asked, Tell};

/// `MIC_TRIES`, `MIC_RETRY_MS`: how often the microphone is opened before the seminar goes on without it, and the wait between.
const MIC_TRIES: usize = 2;
const MIC_RETRY_MS: u64 = 600;
/// How long it rests when there is nothing to hear.
const REST_MS: u64 = 40;

/// How long the microphone hears nothing before it is said. A room is never as quiet as one that is muted.
const QUIET_MS: i64 = 20_000;

/// What becomes of the sound when the seminar stops.
pub(super) const KEPT: u8 = 0;
/// The app is closing: the recording stands as it is, for the next start.
pub(super) const LEFT: u8 = 1;
/// The seminar's deck is gone, and the sound with it.
pub(super) const DISCARDED: u8 = 2;

/// What the window says to the microphone.
#[derive(Default)]
pub(super) struct Line {
    /// What it hears is written: not before the window knows where on the seminar's clock the sound begins, nor while paused.
    pub writes: AtomicBool,
    /// What becomes of it.
    pub fate: AtomicU8,
}

/// What the window is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard {
    /// It is open.
    Open,
    /// None could be opened.
    None,
    /// The sound could not be written.
    Unwritten,
    /// It stopped by itself.
    Lost,
    /// It hears nothing, and has for a while; whether it ever heard anything.
    Quiet { ever: bool },
    /// It hears again.
    Sounds,
    /// Nothing new: the window is woken to keep the working copy.
    Beat,
}

/// Whether the microphone hears anything, by the seminar's clock.
#[derive(Default)]
struct Quiet {
    /// Since when it heard nothing; none while nothing is written.
    since: Option<i64>,
    said: bool,
    ever: bool,
}

impl Quiet {
    /// `more` was heard at `now`, and is written or not. What there is to say of it.
    fn hears(&mut self, more: &[i16], writes: bool, now: i64) -> Option<Heard> {
        if !writes {
            self.since = None;
            return None;
        }
        let sound: Vec<f32> = more.iter().map(|s| f32::from(*s) / 32_768.0).collect();
        if seminar_listening::heard(&seminar_listening::levels(&sound)) {
            (self.since, self.ever) = (Some(now), true);
            return std::mem::take(&mut self.said).then_some(Heard::Sounds);
        }
        let since = *self.since.get_or_insert(now);
        if self.said || now - since < QUIET_MS {
            return None;
        }
        self.said = true;
        Some(Heard::Quiet { ever: self.ever })
    }
}

/// The sound of one seminar.
pub(super) struct Sound<'a> {
    pub files: &'a Files,
    pub line: &'a Line,
    pub deck: &'a str,
    pub id: &'a str,
    /// A look at the seminar's clock.
    pub looks: &'a (dyn Fn() -> i64 + Send + Sync),
    /// The microphone the person chose; none is the system's own.
    pub microphone: Option<&'a str>,
    /// How often the window is woken to keep the working copy.
    pub beat: Duration,
}

impl Sound<'_> {
    /// From the microphone opened to the sound kept.
    /// `turn` is its turn at the one microphone, once whoever had it before has shut it.
    pub fn records(&self, mut turn: Option<Turn>, asked: &Asked, tell: &Tell<Heard>) {
        if let Some(turn) = &mut turn {
            turn.wait();
        }
        self.hears(asked, tell);
        // Whoever listens next need not wait for the sound to be made small.
        drop(turn);
        match self.line.fate.load(Ordering::SeqCst) {
            KEPT => self.files.convert(self.deck, self.id),
            // This one's alone: the deck may be back by now, and another of it being recorded.
            DISCARDED => _ = self.files.delete(self.deck, self.id, false),
            _ => {}
        }
    }

    fn opens(&self, asked: &Asked) -> Option<Box<dyn Microphone>> {
        for attempt in 0..MIC_TRIES {
            if attempt > 0 {
                rests(MIC_RETRY_MS, asked);
            }
            let microphone = self.files.ways.microphone(self.microphone);
            if microphone.is_some() || asked.stopped() {
                return microphone;
            }
        }
        None
    }

    fn hears(&self, asked: &Asked, tell: &Tell<Heard>) {
        let raw = raw_of(&seminar::audio(self.deck, self.id));
        let root = &self.files.root;
        let mut microphone = self.opens(asked);
        let mut second = usize::MAX;
        tell.say(match &microphone {
            None => Heard::None,
            Some(m) => {
                let (rate, channels) = (m.rate(), m.channels());
                second = usize::try_from(rate.saturating_mul(channels)).unwrap_or(1).max(1);
                let made = root.create_dir(&seminar::audio_dir(self.deck));
                if made.and_then(|()| root.write(&raw, &wav::header(rate, channels, 0))).is_ok() {
                    Heard::Open
                } else {
                    microphone = None;
                    Heard::Unwritten
                }
            }
        });
        let mut heard: Vec<i16> = Vec::new();
        let (mut beat, mut quiet) = (Instant::now(), Quiet::default());
        while !asked.stopped() {
            // Many times a second for as long as it records, with a microphone or without: so a sleep is told from it.
            let now = (self.looks)();
            let writes = self.line.writes.load(Ordering::SeqCst);
            match microphone.as_mut().map(|m| m.hear()) {
                Some(Some(more)) => {
                    if let Some(of) = quiet.hears(&more, writes, now) {
                        tell.say(of);
                    }
                    if more.is_empty() {
                        rests(REST_MS, asked);
                    } else if writes {
                        heard.extend(more);
                    }
                }
                Some(None) => {
                    microphone = None;
                    tell.say(Heard::Lost);
                }
                None => rests(REST_MS, asked),
            }
            if heard.len() >= second && !self.writes_down(&raw, &mut heard) {
                microphone = None;
                tell.say(Heard::Unwritten);
            }
            if beat.elapsed() >= self.beat {
                beat = Instant::now();
                tell.say(Heard::Beat);
            }
        }
        self.writes_down(&raw, &mut heard);
    }

    /// Whether what was heard is written; it is let go of either way.
    fn writes_down(&self, raw: &str, heard: &mut Vec<i16>) -> bool {
        let sound = std::mem::take(heard);
        sound.is_empty() || self.files.root.append(raw, &bytes(&sound)).is_ok()
    }
}

/// Waits, a moment at a time, for as long as nothing stops it.
fn rests(ms: u64, asked: &Asked) {
    let begun = Instant::now();
    while !asked.stopped() && begun.elapsed() < Duration::from_millis(ms) {
        thread::sleep(Duration::from_millis(REST_MS.min(ms)));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use neue_core::ai::seminar::seminar;
    use neue_core::ai::seminar::seminar_listening::Raw;
    use neue_profile::DataRoot;
    use neue_sound::mic::{Mic, Owner};

    use super::{Heard, Line, Quiet, Sound};
    use crate::seminars::files::Files;
    use crate::seminars::wave::raw_of;
    use crate::seminars::ways::{Ear, Microphone, Ways};
    use crate::shell::Waker;
    use crate::work::{Came, Work};

    /// A microphone that gives thirteen tenths of a second and stops.
    struct Short(usize);

    impl Microphone for Short {
        fn rate(&self) -> i32 {
            48_000
        }

        fn channels(&self) -> i32 {
            1
        }

        fn hear(&mut self) -> Option<Vec<i16>> {
            self.0 = self.0.checked_sub(1)?;
            Some(vec![1_000; 4_800])
        }
    }

    const BEAT: Duration = Duration::from_secs(20);

    struct Here;

    impl Ways for Here {
        fn microphone(&self, _: Option<&str>) -> Option<Box<dyn Microphone>> {
            Some(Box::new(Short(13)))
        }

        fn taken(&self) -> bool {
            false
        }

        fn ear(&self, _: &str) -> Ear {
            Ear::None
        }

        fn segments(&self, _: &str, _: &[f32], _: &str, _: &str) -> Result<Vec<Raw>, String> {
            Ok(Vec::new())
        }

        fn event(&self, _: &str) {}

        fn now(&self) -> i64 {
            0
        }
    }

    /// Whether it was seen to wait: it does for four tenths of a second and no longer, which may be over before it is looked at on
    /// a computer that stands still for a moment.
    fn waits_for_whoever_listened() -> bool {
        let folder = DataRoot::scratch().expect("a folder");
        let files = Arc::new(Files::new(folder.root().clone(), Arc::new(Here)));
        let mic = Mic::default();
        let (_ai, listening) = mic.take(Owner::Ai).expect("free");
        let (_seminar, turn) = mic.take(Owner::Seminar).expect("taken over");
        let work = Work::begin("a test's sound", Waker::default(), move |asked, tell| {
            let line = Line::default();
            Sound { files: &files, line: &line, looks: &|| 0, deck: "a", id: "s1", microphone: None, beat: BEAT }
                .records(Some(turn), asked, tell);
        });
        let work = work.expect("begun");
        std::thread::sleep(std::time::Duration::from_millis(80));
        let waits = work.next().is_none();
        drop(listening);
        while waits && work.next().is_none() {
            std::thread::yield_now();
        }
        waits
    }

    /// A seminar of which nothing can be said for a moment is there: it is not known, and not none (B1422).
    #[test]
    fn a_seminar_nothing_can_be_said_of_is_not_taken_for_none() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root();
        let files = Files::new(root.clone(), Arc::new(Here));
        files.write("ai/seminars/a/s1.json", "{}").expect("written");
        assert_eq!(files.known("ai/seminars/a/s2.json"), Ok(None));
        root.refuse_place("ai/seminars/a/s1.json", true);
        assert!(files.known("ai/seminars/a/s1.json").is_err());
    }

    #[test]
    fn a_pause_is_no_quiet_of_the_microphone_s() {
        let (none, loud) = ([0; 40], [6_000, -6_000]);
        let mut quiet = Quiet::default();
        assert_eq!(quiet.hears(&loud, true, 0), None);
        assert_eq!(quiet.hears(&none, true, 15_000), None);
        assert_eq!(quiet.hears(&none, false, 60_000), None);
        assert_eq!(quiet.hears(&none, true, 61_000), None, "it is counted from where the seminar goes on");
        assert_eq!(quiet.hears(&none, true, 80_999), None);
        assert_eq!(quiet.hears(&none, true, 81_000), Some(Heard::Quiet { ever: true }));
        assert_eq!(quiet.hears(&none, true, 99_000), None, "it is said once");
        assert_eq!(quiet.hears(&loud, true, 100_000), Some(Heard::Sounds));
        // A microphone that is off gives a little all the same, and that is nothing heard.
        let mut off = Quiet::default();
        assert_eq!([0, 20_000].map(|now| off.hears(&[1, -1], true, now)), [None, Some(Heard::Quiet { ever: false })]);
    }

    #[test]
    fn whoever_listened_shuts_the_microphone_before_it_is_opened() {
        assert!((0..20).any(|_| waits_for_whoever_listened()), "it waits");
    }

    #[test]
    fn every_moment_heard_is_kept_the_last_part_of_a_second_too() {
        let folder = DataRoot::scratch().expect("a folder");
        let files = Arc::new(Files::new(folder.root().clone(), Arc::new(Here)));
        let line = Arc::new(Line::default());
        line.writes.store(true, Ordering::SeqCst);
        let kept = Arc::clone(&files);
        let work = Work::begin("a test's sound", Waker::default(), move |asked, tell| {
            Sound { files: &kept, line: &line, looks: &|| 0, deck: "a", id: "s1", microphone: None, beat: BEAT }
                .records(None, asked, tell);
        });
        let work = work.expect("begun");
        let mut heard = Vec::new();
        loop {
            match work.next() {
                Some(Came::Found(Heard::Lost)) => work.stop(),
                Some(Came::Found(what)) => heard.push(what),
                Some(_) => break,
                None => std::thread::yield_now(),
            }
        }
        assert_eq!(heard, [Heard::Open]);
        assert_eq!(folder.root().size(&seminar::audio("a", "s1")), Ok(44 + 2 * 13 * 1_600));
    }

    /// A microphone that stopped is said once, and the window is woken no oftener than it has to be.
    #[test]
    fn a_microphone_that_stopped_is_said_once_and_the_window_left_to_sleep() {
        let folder = DataRoot::scratch().expect("a folder");
        let files = Arc::new(Files::new(folder.root().clone(), Arc::new(Here)));
        let line = Arc::new(Line::default());
        let (beat, begun) = (Duration::from_millis(200), std::time::Instant::now());
        let work = Work::begin("a test's sound", Waker::default(), move |asked, tell| {
            Sound { files: &files, line: &line, looks: &|| 0, deck: "a", id: "s1", microphone: None, beat }
                .records(None, asked, tell);
        });
        let (work, mut heard) = (work.expect("begun"), Vec::new());
        let of = |heard: &[Heard], what: Heard| heard.iter().filter(|one| **one == what).count();
        while of(&heard, Heard::Beat) < 3 {
            match work.next() {
                Some(Came::Found(what)) => heard.push(what),
                Some(_) => break,
                None => std::thread::yield_now(),
            }
        }
        work.stop();
        assert!(begun.elapsed() >= 3 * beat, "{:?}", begun.elapsed());
        assert_eq!([of(&heard, Heard::Open), of(&heard, Heard::Lost), heard.len()], [1, 1, 5]);
    }

    /// While nobody touches anything the window sleeps, and it is this that has the working copy kept. A file that will not take any more
    /// sound is said once, and the seminar goes on without it.
    #[test]
    fn the_window_is_woken_for_the_working_copy_and_told_of_a_sound_that_is_not_written() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let raw = raw_of(&seminar::audio("a", "s1"));
        // What stands where it goes is no file.
        root.create_dir(&format!("{raw}/in-the-way")).expect("made");
        let files = Arc::new(Files::new(root, Arc::new(Here)));
        let line = Arc::new(Line::default());
        let work = Work::begin("a test's sound", Waker::default(), move |asked, tell| {
            let beat = Duration::from_millis(30);
            Sound { files: &files, line: &line, looks: &|| 0, deck: "a", id: "s1", microphone: None, beat }
                .records(None, asked, tell);
        });
        let (work, mut heard) = (work.expect("begun"), Vec::new());
        while heard.len() < 4 {
            match work.next() {
                Some(Came::Found(what)) => heard.push(what),
                Some(_) => break,
                None => std::thread::yield_now(),
            }
        }
        work.stop();
        assert_eq!(heard, [Heard::Unwritten, Heard::Beat, Heard::Beat, Heard::Beat]);
    }
}
