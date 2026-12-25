//! This device's [`Ways`]: the microphone a take is recorded with, the speech model Ai's voice is written out with, and a clock that
//! never goes back while the app runs.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_sound::mic::Owner;
use neue_takes::capture::Capture;
use neue_takes::microphone;

use super::ways::{Ear, Microphone, Ways};
use crate::library;
use crate::present::takes::Takes;
use crate::shell::App;
use crate::sound::Sound;

/// How long a microphone may take to open.
const OPENS: Duration = Duration::from_secs(4);

/// `DiagnosticLog.event`.
type Event = Box<dyn Fn(&str) + Send + Sync>;

/// The clock.
type Clock = Box<dyn Fn() -> i64 + Send + Sync>;

/// What this device hears and writes sound out with.
pub struct Here {
    sound: Sound,
    capture: Option<Arc<dyn Capture>>,
    event: Event,
    clock: Clock,
}

impl Here {
    /// What the app was given already to sound and to record a take with; `event` writes a line in its log.
    pub fn new(app: &mut App, event: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Self {
            sound: app.with(|sound: &mut Sound, _| sound.clone()),
            capture: app.held::<Takes>().and_then(Takes::capture),
            event: Box::new(event),
            clock: Box::new(onward(library::now)),
        }
    }

    /// The same by another clock: a test's.
    #[must_use]
    pub fn timed_by(self, clock: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        Self { clock: Box::new(clock), ..self }
    }
}

/// The wall's time, but for its going back: a seminar's clock may not. A night the computer slept through is in it, which a clock of
/// the time the app ran would leave out, and a seminar be put on the day before.
fn onward(wall: impl Fn() -> i64) -> impl Fn() -> i64 {
    let latest = AtomicI64::new(i64::MIN);
    move || {
        let now = wall();
        latest.fetch_max(now, Ordering::SeqCst).max(now)
    }
}

/// A take's microphone, open.
struct Open {
    ear: microphone::Ear,
    rate: i32,
}

impl Microphone for Open {
    fn rate(&self) -> i32 {
        self.rate
    }

    fn channels(&self) -> i32 {
        1
    }

    fn hear(&mut self) -> Option<Vec<i16>> {
        match (self.ear)() {
            microphone::Heard::Samples(some) => Some(some),
            microphone::Heard::Waiting | microphone::Heard::Open(_) | microphone::Heard::Silenced(_) => {
                Some(Vec::new())
            }
            microphone::Heard::Gone(_) => None,
        }
    }
}

impl Ways for Here {
    fn microphone(&self, name: Option<&str>) -> Option<Box<dyn Microphone>> {
        let mut ear = self.capture.as_ref()?.ear(name)?;
        let since = Instant::now();
        while since.elapsed() < OPENS {
            match ear() {
                microphone::Heard::Open(rate) => {
                    return Some(Box::new(Open { ear, rate: i32::try_from(rate).ok()? }));
                }
                microphone::Heard::Gone(why) => {
                    (self.event)(&format!("A seminar's microphone would not open: {why}"));
                    return None;
                }
                microphone::Heard::Waiting | microphone::Heard::Samples(_) | microphone::Heard::Silenced(_) => {}
            }
        }
        None
    }

    fn taken(&self) -> bool {
        self.sound.owner().is_some_and(|owner| owner != Owner::Seminar)
    }

    fn ear(&self, model: &str) -> Ear {
        if !self.sound.writes_seminars() {
            Ear::None
        } else if self.sound.needs_model(VoiceModel::of(Some(model))) {
            Ear::NeedsModel
        } else {
            Ear::Ready
        }
    }

    fn segments(&self, model: &str, sound: &[f32], hints: &str, language: &str) -> Result<Vec<Raw>, String> {
        self.sound.segments(VoiceModel::of(Some(model)), sound, hints, language)
    }

    fn event(&self, words: &str) {
        (self.event)(words);
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::onward;

    #[test]
    fn the_clock_goes_on_with_the_wall_s_and_never_back() {
        let wall = Cell::new(1_000);
        let clock = onward(|| wall.get());
        assert_eq!(clock(), 1_000);
        // The computer slept for eight hours.
        wall.set(28_801_000);
        assert_eq!(clock(), 28_801_000);
        // The system's clock was put right by a minute.
        wall.set(28_741_000);
        assert_eq!(clock(), 28_801_000);
        wall.set(28_801_500);
        assert_eq!(clock(), 28_801_500);
    }
}
