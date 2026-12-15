//! A key of the keyboard by the name the shortcut table writes it in (`DeskKeys.names`): only keys something is bound
//! to are named, so an unbound key is never taken for a bound one. Read off the key's place on the keyboard, as Compose
//! reads a key event's `key`.

use winit::keyboard::{KeyCode, PhysicalKey};

/// The key's name, or none for a key nothing binds.
pub fn name(key: PhysicalKey) -> Option<&'static str> {
    let PhysicalKey::Code(code) = key else { return None };
    Some(match code {
        KeyCode::Escape => "escape",
        KeyCode::Slash => "slash",
        KeyCode::Comma => "comma",
        KeyCode::Period => "period",
        KeyCode::Equal | KeyCode::NumpadAdd => "equals",
        KeyCode::Minus | KeyCode::NumpadSubtract => "minus",
        KeyCode::ArrowUp => "up",
        KeyCode::ArrowLeft => "left",
        KeyCode::ArrowRight => "right",
        KeyCode::ArrowDown => "down",
        KeyCode::Enter | KeyCode::NumpadEnter => "enter",
        KeyCode::Delete => "delete",
        KeyCode::Backspace => "backspace",
        KeyCode::Space => "space",
        KeyCode::F1 => "f1",
        KeyCode::F11 => "f11",
        KeyCode::F5 => "f5",
        KeyCode::PageUp => "pageup",
        KeyCode::PageDown => "pagedown",
        KeyCode::Home => "home",
        KeyCode::End => "end",
        KeyCode::BracketLeft => "bracketleft",
        KeyCode::BracketRight => "bracketright",
        KeyCode::Backquote => "backquote",
        KeyCode::Tab => "tab",
        KeyCode::Digit0 => "0",
        KeyCode::Digit1 => "1",
        KeyCode::Digit2 => "2",
        KeyCode::Digit3 => "3",
        KeyCode::Digit4 => "4",
        KeyCode::Digit5 => "5",
        KeyCode::Digit6 => "6",
        KeyCode::Digit7 => "7",
        KeyCode::Digit8 => "8",
        KeyCode::Digit9 => "9",
        KeyCode::KeyA => "a",
        KeyCode::KeyB => "b",
        KeyCode::KeyC => "c",
        KeyCode::KeyD => "d",
        KeyCode::KeyE => "e",
        KeyCode::KeyF => "f",
        KeyCode::KeyG => "g",
        KeyCode::KeyH => "h",
        KeyCode::KeyI => "i",
        KeyCode::KeyJ => "j",
        KeyCode::KeyK => "k",
        KeyCode::KeyL => "l",
        KeyCode::KeyM => "m",
        KeyCode::KeyN => "n",
        KeyCode::KeyO => "o",
        KeyCode::KeyP => "p",
        KeyCode::KeyQ => "q",
        KeyCode::KeyR => "r",
        KeyCode::KeyS => "s",
        KeyCode::KeyT => "t",
        KeyCode::KeyU => "u",
        KeyCode::KeyV => "v",
        KeyCode::KeyW => "w",
        KeyCode::KeyX => "x",
        KeyCode::KeyY => "y",
        KeyCode::KeyZ => "z",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_one_the_shortcut_table_or_the_window_knows() {
        // The window's own keys beyond the table's (`DeskKeys.names`): the ones it binds for menus and moving about.
        let own = ["pageup", "pagedown", "home", "end", "tab", "f5", "backquote", "bracketleft", "bracketright"];
        let rows = neue_core::input::desk_shortcuts::ALL;
        for code in
            [KeyCode::KeyZ, KeyCode::Slash, KeyCode::Delete, KeyCode::ArrowRight, KeyCode::Escape, KeyCode::Equal]
        {
            let name = name(PhysicalKey::Code(code)).expect("a name");
            assert!(rows.iter().any(|r| r.chord.key == name) || own.contains(&name), "{name}");
        }
        assert_eq!(name(PhysicalKey::Code(KeyCode::CapsLock)), None);
    }
}
