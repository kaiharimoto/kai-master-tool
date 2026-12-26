//! A hardware keyboard's key by the name the shortcut table writes it in (`DeskKeys.names`), from Android's key code
//! (`AKEYCODE_*`, `KeyEvent.KEYCODE_*`): only keys something is bound to are named, as on the desk
//! (`neue-app/src/keys.rs`), so an unbound key is never taken for a bound one. A keyboard plugged into a tablet keeps the
//! desk's idioms (`NEUE.md` §1b).

/// `META_SHIFT_ON`, `META_ALT_ON`, `META_CTRL_ON` and `META_META_ON`: the modifiers in a key event's meta state.
pub const SHIFT: u32 = 0x1;
/// Alt.
pub const ALT: u32 = 0x2;
/// Control.
pub const CTRL: u32 = 0x1000;
/// Meta, which Kotlin's `DeskKeys.chord` reads as Control.
pub const META: u32 = 0x1_0000;

/// `KEYCODE_BACK`.
pub const BACK: i32 = 4;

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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(name(BACK), None, "Back is the chain's, never a key of the table");
        assert_eq!(name(115), None, "Caps Lock binds nothing");
        assert_eq!(modifiers(CTRL | SHIFT), (true, true, false));
        assert_eq!(modifiers(META | ALT), (true, false, true));
    }
}
