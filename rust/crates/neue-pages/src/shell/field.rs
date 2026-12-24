//! A line a person types into, wherever it stands: the palette's, a dialog's, a page's search. Its text and its caret, and
//! what typing and the editing keys do to them.

use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};

/// A field's value while it is typed into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    text: String,
    /// Where the caret stands, as a byte offset into the text, always between two of its letters.
    caret: usize,
}

impl Field {
    /// A field that says `text`, its caret after it.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Field { caret: text.len(), text }
    }

    /// What it says.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where its caret stands, as a byte offset.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Words typed at the caret; a line break or a tab is not. Whether it changed.
    pub fn typed(&mut self, words: &str) -> bool {
        if words.is_empty() || words.chars().any(char::is_control) {
            return false;
        }
        self.text.insert_str(self.caret, words);
        self.caret += words.len();
        true
    }

    /// A line broken at the caret, in a field of several.
    pub fn broken(&mut self) {
        self.text.insert(self.caret, '\n');
        self.caret += 1;
    }

    /// One of the keys that go by lines, in a field of several: up, down, and a line's start and end. Whether it was one.
    pub fn line_key(&mut self, key: &str) -> bool {
        let start = |at: usize| self.text[..at].rfind('\n').map_or(0, |at| at + 1);
        let end = |at: usize| self.text[at..].find('\n').map_or(self.text.len(), |by| at + by);
        let (from, to) = (start(self.caret), end(self.caret));
        // As many letters into the line gone to as into the one left, or its end.
        let across = self.text[from..self.caret].chars().count();
        let into = |from: usize| {
            let line = &self.text[from..end(from)];
            from + line.char_indices().nth(across).map_or(line.len(), |(at, _)| at)
        };
        self.caret = match key {
            "home" => from,
            "end" => to,
            "up" if from == 0 => 0,
            "up" => into(start(from - 1)),
            "down" if to == self.text.len() => to,
            "down" => into(to + 1),
            _ => return false,
        };
        true
    }

    /// One of the editing keys. Whether it was one of them.
    pub fn key(&mut self, key: &str) -> bool {
        let before = self.text[..self.caret].char_indices().next_back().map(|(at, _)| at);
        let after = self.text[self.caret..].chars().next().map(|c| self.caret + c.len_utf8());
        match key {
            "backspace" => {
                if let Some(at) = before {
                    self.text.replace_range(at..self.caret, "");
                    self.caret = at;
                }
            }
            "delete" => {
                if let Some(at) = after {
                    self.text.replace_range(self.caret..at, "");
                }
            }
            "left" => self.caret = before.unwrap_or(0),
            "right" => self.caret = after.unwrap_or(self.text.len()),
            "home" => self.caret = 0,
            "end" => self.caret = self.text.len(),
            _ => return false,
        }
        true
    }

    /// The field alone on its line, `placeholder` in quiet while it is empty, its caret in it (`BasicTextField`).
    pub fn draw(&self, kit: &Kit, placeholder: &str) -> Node {
        let mut line = Vec::new();
        if self.text.is_empty() {
            line.push(kit.words_line(placeholder, true, skia_safe::textlayout::TextAlign::Left));
        }
        line.push(kit.typed(&self.text, Some(self.caret), None).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Editable(self.text.clone()),
            Modifier::Silent,
        ]));
        Node::stack((Bias::START, Bias::START), line)
    }
}

#[cfg(test)]
mod tests {
    use super::Field;

    #[test]
    fn the_keys_of_several_lines_keep_to_their_column_and_their_line() {
        let mut field = Field::new("abcd\n\u{fc}\nwxyz");
        let mut go = |key: &str| {
            assert!(field.line_key(key));
            field.caret()
        };
        // Four letters in, the short line's end, and its one letter in from there on.
        assert_eq!([go("up"), go("up"), go("up"), go("up")], [7, 1, 0, 0]);
        assert_eq!([go("end"), go("down"), go("down"), go("down")], [4, 7, 9, 12]);
        assert_eq!([go("home"), go("up"), go("home"), go("end")], [8, 5, 5, 7]);
        assert!(!field.line_key("left"));
    }

    #[test]
    fn typing_and_the_editing_keys_go_at_the_caret() {
        let mut field = Field::new("card");
        assert!(field.typed("s") && !field.typed("\n") && !field.typed(""));
        assert_eq!((field.text(), field.caret()), ("cards", 5));
        assert!(field.key("home") && field.typed("\u{fc}") && field.key("right") && field.key("backspace"));
        assert_eq!((field.text(), field.caret()), ("\u{fc}ards", 2));
        assert!(field.key("left") && field.key("delete") && field.key("end"));
        assert_eq!((field.text(), field.caret()), ("ards", 4));
        assert!(field.key("left") && field.key("left") && field.typed("x"));
        assert_eq!(field.text(), "arxds");
        assert!(!field.key("enter"), "not an editing key");
        // At its ends the keys do nothing more, and are still the field's.
        let mut empty = Field::default();
        assert!(["backspace", "delete", "left", "right"].iter().all(|key| empty.key(key)));
        assert_eq!(empty, Field::default());
    }
}
