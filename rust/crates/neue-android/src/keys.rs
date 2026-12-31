//! A hardware keyboard's key by the name the shortcut table writes it in (`DeskKeys.names`), from Android's key code
//! (`AKEYCODE_*`, `KeyEvent.KEYCODE_*`): only keys something is bound to are named, as on the desk
//! (`neue-app/src/keys.rs`), so an unbound key is never taken for a bound one. A keyboard plugged into a tablet keeps the
//! desk's idioms (`NEUE.md` §1b).

use std::collections::VecDeque;

/// `META_SHIFT_ON`, `META_ALT_ON`, `META_CTRL_ON` and `META_META_ON`: the modifiers in a key event's meta state.
pub const SHIFT: u32 = 0x1;
/// Alt.
pub const ALT: u32 = 0x2;
/// Control.
pub const CTRL: u32 = 0x1000;
/// Meta, which Kotlin's `DeskKeys.chord` reads as Control.
pub const META: u32 = 0x1_0000;

/// `META_ALT_RIGHT_ON`: `AltGr`, which many keyboards write `@` with.
pub const ALT_RIGHT: u32 = 0x20;

/// The key's name for Android's key `code`, or none for a key nothing binds.
pub fn name(code: i32) -> Option<&'static str> {
    const LETTERS: [&str; 26] = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v",
        "w", "x", "y", "z",
    ];
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    Some(match code {
        // KEYCODE_0 … KEYCODE_9, KEYCODE_A … KEYCODE_Z.
        7..=16 => DIGITS[(code - 7) as usize],
        29..=54 => LETTERS[(code - 29) as usize],
        111 => "escape",
        76 => "slash",
        55 => "comma",
        56 => "period",
        70 | 157 => "equals",
        69 | 156 => "minus",
        19 => "up",
        20 => "down",
        21 => "left",
        22 => "right",
        66 | 160 => "enter",
        112 => "delete",
        67 => "backspace",
        62 => "space",
        131 => "f1",
        135 => "f5",
        141 => "f11",
        92 => "pageup",
        93 => "pagedown",
        122 => "home",
        123 => "end",
        71 => "bracketleft",
        72 => "bracketright",
        68 => "backquote",
        61 => "tab",
        _ => return None,
    })
}

/// Control (or Meta), Shift and Alt from a key event's meta state.
pub fn modifiers(meta: u32) -> (bool, bool, bool) {
    (meta & (CTRL | META) != 0, meta & SHIFT != 0, meta & ALT != 0)
}

/// Whether a letter typed with `meta` is written, and is no shortcut's: `AltGr` makes another letter of the key.
pub fn writes(meta: u32) -> bool {
    meta & ALT_RIGHT != 0 && meta & (CTRL | META) == 0
}

/// Keys heard ahead of the fingers they came after. Android's glue hands over all the keys of a moment and then all its fingers, so a
/// letter typed as a page was slow to draw would come before the tap that chose its field: each waits here for its turn, by its time.
pub struct Waiting<T>(VecDeque<(i64, T)>);

impl<T> Default for Waiting<T> {
    fn default() -> Self {
        Waiting(VecDeque::new())
    }
}

impl<T> Waiting<T> {
    /// `key`, which came at `time`, waits for the fingers before it.
    pub fn waits(&mut self, time: i64, key: T) {
        self.0.push_back((time, key));
    }

    /// The next key that came before `time`; with none, the next there is.
    pub fn before(&mut self, time: Option<i64>) -> Option<T> {
        let first = self.0.pop_front_if(|(at, _)| time.is_none_or(|time| *at < time))?;
        Some(first.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field tapped at 20 and written in at 30 and 31, another key before it, all heard at once and the keys first.
    #[test]
    fn a_letter_typed_after_a_tap_is_heard_after_it() {
        let mut waiting = Waiting::default();
        for (time, key) in [(10, 'a'), (30, 'h'), (31, 't')] {
            waiting.waits(time, key);
        }
        assert_eq!((waiting.before(Some(20)), waiting.before(Some(20))), (Some('a'), None), "the tap's turn");
        assert_eq!(waiting.before(Some(25)), None, "the finger lifted");
        assert_eq!([(); 3].map(|()| waiting.before(None)), [Some('h'), Some('t'), None]);
    }

    #[test]
    fn every_name_is_one_the_shortcut_table_or_the_window_knows() {
        let own = ["pageup", "pagedown", "home", "end", "tab", "f5", "backquote", "bracketleft", "bracketright"];
        let rows = neue_core::input::desk_shortcuts::ALL;
        for code in (0..300).filter_map(name) {
            assert!(rows.iter().any(|r| r.chord.key == code) || own.contains(&code) || code.len() == 1, "{code}");
        }
        // Z, slash, Delete, the arrows, Escape and equals, as Android numbers them.
        assert_eq!(
            [54, 76, 112, 22, 111, 70].map(name),
            [Some("z"), Some("slash"), Some("delete"), Some("right"), Some("escape"), Some("equals")]
        );
        assert_eq!(name(4), None, "Back is the chain's, never a key of the table");
        assert_eq!(name(115), None, "Caps Lock binds nothing");
        assert_eq!(modifiers(CTRL | SHIFT), (true, true, false));
        assert_eq!(modifiers(META | ALT), (true, false, true));
        assert!(writes(ALT | ALT_RIGHT) && !writes(ALT) && !writes(CTRL | ALT | ALT_RIGHT));
    }
}
