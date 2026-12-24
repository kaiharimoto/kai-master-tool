//! `core/ai/voice/Voice.kt`'s `SpeechGate`: when someone has finished speaking, from the loudness of each slice of sound.
//!
//! Parity lane: `voice`.

/// `SpeechGate.TAIL`: seconds of quiet that end a turn once speech was heard.
pub const TAIL: f64 = 1.2;
/// `SpeechGate.NOTHING`: seconds with nothing said that end it.
pub const NOTHING: f64 = 8.0;
/// `SpeechGate.MOST`: the longest a turn runs, in seconds.
pub const MOST: f64 = 60.0;
/// `SpeechGate.RATIO`: how much louder than the room speech is.
pub const RATIO: f32 = 2.5;
/// `SpeechGate.FLOOR`: below this nothing is speech, however quiet the room.
pub const FLOOR: f32 = 0.015;
/// `SpeechGate.COMMAND_MOST`: a key held this long is let go of by the gate, in seconds.
pub const COMMAND_MOST: f64 = 20.0;

/// The slices the room's level is learnt from.
const ROOM: u8 = 5;

/// `SpeechGate.State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Nothing was said yet.
    Waiting,
    /// Someone is speaking.
    Speaking,
    /// They finished.
    DoneSpoken,
    /// Nothing was said.
    DoneNothing,
    /// It ran as long as a turn may.
    DoneTooLong,
}

/// `SpeechGate`: fed one slice at a time.
#[derive(Debug, Clone)]
pub struct SpeechGate {
    tail: f64,
    nothing: f64,
    most: f64,
    learns_room: bool,
    state: State,
    room: f32,
    room_slices: u8,
    last_loud: f64,
    heard: bool,
}

impl Default for SpeechGate {
    fn default() -> Self {
        SpeechGate::new(TAIL, NOTHING, MOST, true)
    }
}

impl SpeechGate {
    /// `SpeechGate(tail, nothing, most, learnsRoom)`.
    #[must_use]
    pub const fn new(tail: f64, nothing: f64, most: f64, learns_room: bool) -> Self {
        SpeechGate {
            tail,
            nothing,
            most,
            learns_room,
            state: State::Waiting,
            room: 0.0,
            room_slices: 0,
            last_loud: 0.0,
            heard: false,
        }
    }

    /// `pushToTalk()`: letting go of the key ends the turn, never a pause, so there is no tail and no room is learnt. The gate
    /// gives up only on a key held with nothing said, or held far longer than any command.
    #[must_use]
    pub const fn push_to_talk() -> Self {
        SpeechGate::new(f64::INFINITY, NOTHING, COMMAND_MOST, false)
    }

    /// `state`.
    #[must_use]
    pub const fn state(&self) -> State {
        self.state
    }

    /// `done`.
    #[must_use]
    pub const fn is_done(&self) -> bool {
        !matches!(self.state, State::Waiting | State::Speaking)
    }

    /// `feed(level, seconds)`: a slice this loud, that ended `seconds` from the start.
    pub fn feed(&mut self, level: f32, seconds: f64) -> State {
        if self.is_done() {
            return self.state;
        }
        // The room: the quiet before anyone speaks, a floor under which nothing counts.
        if self.learns_room && !self.heard && self.room_slices < ROOM {
            let slices = f32::from(self.room_slices);
            self.room = (self.room * slices + level) / (slices + 1.0);
            self.room_slices += 1;
        }
        if level > FLOOR.max(self.room * RATIO) {
            self.heard = true;
            self.last_loud = seconds;
            self.state = State::Speaking;
        }
        if seconds >= self.most {
            self.state = State::DoneTooLong;
        } else if self.heard && seconds - self.last_loud >= self.tail {
            self.state = State::DoneSpoken;
        } else if !self.heard && seconds >= self.nothing {
            self.state = State::DoneNothing;
        }
        self.state
    }
}
