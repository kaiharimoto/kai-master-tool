//! A key of the browser's by the name the shortcut table writes it in, read off its place on the keyboard (`KeyboardEvent.code`),
//! as the desktop's window reads its own (`neue-app`'s `keys`).

/// The key's name, or none for a key nothing binds.
pub fn name(code: &str) -> Option<String> {
    if let Some(letter) = code.strip_prefix("Key").or_else(|| code.strip_prefix("Digit")) {
        return (letter.len() == 1).then(|| letter.to_ascii_lowercase());
    }
    let named = match code {
        "Escape" => "escape",
        "Slash" => "slash",
        "Comma" => "comma",
        "Period" => "period",
        "Equal" | "NumpadAdd" => "equals",
        "Minus" | "NumpadSubtract" => "minus",
        "ArrowUp" => "up",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "ArrowDown" => "down",
        "Enter" | "NumpadEnter" => "enter",
        "Delete" => "delete",
        "Backspace" => "backspace",
        "Space" => "space",
        "F1" => "f1",
        "PageUp" => "pageup",
        "PageDown" => "pagedown",
        "Home" => "home",
        "End" => "end",
        "BracketLeft" => "bracketleft",
        "BracketRight" => "bracketright",
        "Backquote" => "backquote",
        "Tab" => "tab",
        _ => return None,
    };
    Some(named.to_string())
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn every_key_the_duel_is_played_by_has_its_name() {
        use neue_core::input::desk_shortcuts;
        let codes: Vec<String> = ('A'..='Z')
            .map(|c| format!("Key{c}"))
            .chain(('0'..='9').map(|c| format!("Digit{c}")))
            .chain(
                "Escape Slash Comma Period Equal Minus ArrowUp ArrowLeft ArrowRight ArrowDown Enter Delete Backspace Space F1 Tab BracketLeft BracketRight"
                    .split(' ')
                    .map(str::to_string),
            )
            .collect();
        let names: Vec<String> = codes.iter().map(|code| name(code).expect("a name")).collect();
        for row in desk_shortcuts::ALL.iter().filter(|row| row.action.name().starts_with("DUEL_")) {
            assert!(names.iter().any(|name| name == row.chord.key), "{} has no key here", row.chord.key);
        }
        assert_eq!((name("CapsLock"), name("KeyAB"), name("")), (None, None, None));
    }
}
