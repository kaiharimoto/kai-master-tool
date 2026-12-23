//! Whether motion that moves by itself may ask for frames (`kit/Ambient.kt`, `docs/PERFORMANCE.md` §1): one rule, the
//! window's, so that no page keeps one of its own. It may for a minute after the last input, whether or not anyone's work is
//! going on, and not while the window is not looked at; what was asked for (a held press, a die in the air) never waits on it.
//!
//! Nothing here ticks: an input writes down its time, and the window asks when it next goes to sleep.

/// No input for this long and what moves by itself holds still (`IDLE_AFTER_MS`).
pub const IDLE_AFTER_MS: i64 = 60_000;

/// When somebody was last there, on the clock the inputs are on.
#[derive(Debug, Default)]
pub struct Ambient {
    last: i64,
    /// The window lost the focus, and nothing came in since.
    rested: bool,
}

impl Ambient {
    /// Input came in at `time`: a pointer, a finger, a key, speech heard, the window looked at again (`input`).
    pub fn input(&mut self, time: i64) {
        (self.last, self.rested) = (time, false);
    }

    /// At rest now: the window lost the focus (`rest`).
    pub fn rest(&mut self) {
        self.rested = true;
    }

    /// Whether what moves by itself may move at `time` (`awake`).
    pub fn awake(&self, time: i64) -> bool {
        self.within(time, IDLE_AFTER_MS)
    }

    /// Whether the window is looked at, and somebody was there in the last `ms` milliseconds.
    pub fn within(&self, time: i64, ms: i64) -> bool {
        !self.rested && time - self.last < ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_awake_for_a_minute_after_an_input_and_at_rest_when_nobody_looks() {
        let mut ambient = Ambient::default();
        assert!(ambient.awake(59_999) && !ambient.awake(60_000), "the app's start is as an input");
        ambient.input(70_000);
        assert!(ambient.awake(129_999) && !ambient.awake(130_000));
        ambient.rest();
        assert!(!ambient.awake(70_001), "at once");
        ambient.input(70_002);
        assert!(ambient.awake(70_002), "any input wakes it, whichever window it came to");
    }
}
