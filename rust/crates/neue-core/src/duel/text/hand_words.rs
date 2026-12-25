//! `core/duel/text/HandWords.kt`: the table's own hints, said to the hand that is there: a mouse points, clicks and presses keys; a
//! finger taps, holds and drags, and has no key to press.

/// `read(touch)`: where no card is read, how one is, and what else a hand does with it.
#[must_use]
pub fn read(touch: bool) -> &'static str {
    if touch {
        "Tap a card to read it here. Press and hold it for what it can do; double-tap does the default action; drag puts it anywhere."
    } else {
        "Point at a card to read it here. Click it for what it can do; right-click does the default action; drag puts it anywhere."
    }
}

/// `roll(touch, key)`: how the opening dice are thrown, by `key` too where there is one to press.
#[must_use]
pub fn roll(touch: bool, key: Option<&str>) -> String {
    match (key, touch) {
        (Some(key), true) => format!("Throw with a drag, a tap, or {key}"),
        (Some(key), false) => format!("Throw with a drag, a click, or {key}"),
        (None, true) => "Throw with a drag or a tap".into(),
        (None, false) => "Throw with a drag or a click".into(),
    }
}

/// `steps(n)`: "1 step", "4 steps".
#[must_use]
pub fn steps(n: usize) -> String {
    if n == 1 { "1 step".into() } else { format!("{n} steps") }
}

#[cfg(test)]
mod tests {
    use super::{read, roll, steps};

    #[test]
    fn a_finger_is_told_of_what_a_finger_does() {
        for words in [read(true).to_string(), roll(true, None)] {
            for not in ["click", "Point at", "Shift"] {
                assert!(!words.contains(not), "{words}");
            }
        }
        assert_eq!(roll(true, Some("Shift R")), "Throw with a drag, a tap, or Shift R");
        assert_eq!(roll(false, Some("Shift R")), "Throw with a drag, a click, or Shift R");
        assert_eq!([steps(1), steps(2)], ["1 step", "2 steps"]);
    }
}
