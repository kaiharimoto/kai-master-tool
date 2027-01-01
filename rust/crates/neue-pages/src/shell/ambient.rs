//! Whether motion that moves by itself may ask for frames (`kit/Ambient.kt`, `docs/PERFORMANCE.md` §1): one rule, the
//! window's, so that no page keeps one of its own. It may for a minute after the last input, whether or not anyone's work is
//! going on, and not while the window is not looked at; what was asked for (a held press, a die in the air) never waits on it.
//! Ten minutes after the last input, or at once when nobody can see the window, nobody is taken to be there at all.
//!
//! Nothing here ticks: an input writes down its time, and the window asks when it next goes to sleep.

/// No input for this long and what moves by itself holds still (`IDLE_AFTER_MS`).
pub const IDLE_AFTER_MS: i64 = 60_000;
/// No input for this long and nobody is taken to be there (`AWAY_AFTER_MS`).
pub const AWAY_AFTER_MS: i64 = 10 * 60_000;

/// When somebody was last there, on the clock the inputs are on.
#[derive(Debug, Default)]
pub struct Ambient {
    last: i64,
    /// When somebody last came back: the input before which nobody had been there, or the window was not looked at.
    back: i64,
    /// The window lost the focus, and nothing came in since.
    rested: bool,
    /// Nobody could see it, and nothing came in since.
    gone: bool,
}

impl Ambient {
    /// Input came in at `time`: a pointer, a finger, a key, speech heard, the window looked at again (`input`).
    pub fn input(&mut self, time: i64) {
        let back = if self.watched(time) { self.back } else { time };
        *self = Ambient { last: time, back, ..Ambient::default() };
    }

    /// At rest now: the window lost the focus (`rest`).
    pub fn rest(&mut self) {
        self.rested = true;
    }

    /// Whether the window is the one in front.
    pub fn looked_at(&self) -> bool {
        !self.rested
    }

    /// Nobody can see it: minimised, the session locked, the screen asleep (`gone`).
    pub fn gone(&mut self) {
        (self.rested, self.gone) = (true, true);
    }

    /// Whether what moves by itself may move at `time` (`awake`).
    pub fn awake(&self, time: i64) -> bool {
        self.within(time, IDLE_AFTER_MS)
    }

    /// Whether the window is looked at, and somebody was there in the last `ms` milliseconds.
    pub fn within(&self, time: i64, ms: i64) -> bool {
        !self.rested && self.since(time) < ms
    }

    /// Whether somebody is there to watch what begins by itself at `time`: who reads and touches nothing is, and whoever looks at another
    /// window is not.
    pub fn watched(&self, time: i64) -> bool {
        self.within(time, AWAY_AFTER_MS)
    }

    /// When whoever is there came back, by their first input.
    pub fn back(&self) -> i64 {
        self.back
    }

    /// Whether nobody is there at `time` (`isAway`): what holds longer than a minute stops too.
    pub fn away(&self, time: i64) -> bool {
        self.gone || self.since(time) >= AWAY_AFTER_MS
    }

    /// How long since the last input, in milliseconds (`sinceInputMs`).
    pub fn since(&self, time: i64) -> i64 {
        time - self.last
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

    #[test]
    fn nobody_is_there_ten_minutes_after_an_input_or_at_once_when_nobody_can_see_it() {
        let mut ambient = Ambient::default();
        ambient.input(1_000);
        assert!(!ambient.away(600_999) && ambient.away(601_000));
        assert_eq!(ambient.since(601_000), 600_000);
        ambient.rest();
        assert!(!ambient.away(2_000), "a glance at another window is not going away");
        ambient.gone();
        assert!(ambient.away(2_000) && !ambient.awake(2_000));
        ambient.input(3_000);
        assert!(!ambient.away(3_000) && ambient.awake(3_000));
    }

    #[test]
    fn whoever_reads_is_there_and_whoever_was_away_came_back_at_their_first_input() {
        let mut ambient = Ambient::default();
        ambient.input(1_000);
        ambient.input(500_000);
        assert!(ambient.watched(1_099_999) && !ambient.watched(1_100_000));
        assert_eq!(ambient.back(), 0, "never away");
        ambient.input(1_100_000);
        ambient.input(1_100_400);
        assert_eq!(ambient.back(), 1_100_000, "the first touch of them");
        for leaves in [Ambient::rest, Ambient::gone] {
            leaves(&mut ambient);
            let last = ambient.last;
            assert!(!ambient.watched(last + 1));
            ambient.input(last + 2);
            assert_eq!((ambient.back(), ambient.watched(last + 2)), (last + 2, true));
        }
    }
}
