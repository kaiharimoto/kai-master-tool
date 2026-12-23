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
    /// Whether all of it is marked (Ctrl A), so that what is typed next stands in its place.
    marked: bool,
}

impl Field {
    /// A field that says `text`, its caret after it.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Field { caret: text.len(), text, marked: false }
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
        self.unmark(true);
        self.text.insert_str(self.caret, words);
        self.caret += words.len();
        true
    }

    /// A line broken at the caret, in a field of several.
    pub fn broken(&mut self) {
        self.text.insert(self.caret, '\n');
        self.caret += 1;
    }

    /// All of it marked (Ctrl A).
    pub fn mark(&mut self) {
        self.marked = !self.text.is_empty();
    }

    /// The part that is marked, for its underline.
    pub fn marking(&self) -> Option<(usize, usize)> {
        self.marked.then_some((0, self.text.len()))
    }

    /// The mark let go, and what was marked taken away when `away`. Whether anything was.
    fn unmark(&mut self, away: bool) -> bool {
        let taken = std::mem::take(&mut self.marked) && away;
        if taken {
            self.text = String::new();
            self.caret = 0;
        }
        taken
    }

    /// One of the editing keys. Whether it was one of them.
    pub fn key(&mut self, key: &str) -> bool {
        if !matches!(key, "backspace" | "delete" | "left" | "right" | "home" | "end") {
            return false;
        }
        if self.unmark(matches!(key, "backspace" | "delete")) {
            return true;
        }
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
            _ => self.caret = self.text.len(),
        }
        true
    }

    /// The field alone on its line, `placeholder` in quiet while it is empty, its caret in it (`BasicTextField`).
    pub fn draw(&self, kit: &Kit, placeholder: &str) -> Node {
        let mut line = Vec::new();
        if self.text.is_empty() {
            line.push(kit.words_line(placeholder, true, skia_safe::textlayout::TextAlign::Left));
        }
        line.push(kit.typed(&self.text, Some(self.caret), self.marking()).outside(vec![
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
        // All of it marked is typed over, or taken away; an arrow lets go of the mark.
        field.mark();
        assert!(field.marking() == Some((0, 5)) && field.typed("new") && field.marking().is_none());
        assert_eq!((field.text(), field.caret()), ("new", 3));
        field.mark();
        assert!(field.key("left") && field.key("backspace"));
        assert_eq!(field.text(), "nw");
        field.mark();
        assert!(field.key("delete") && field.text().is_empty());
        // At its ends the keys do nothing more, and are still the field's.
        let mut empty = Field::default();
        assert!(["backspace", "delete", "left", "right"].iter().all(|key| empty.key(key)));
        assert_eq!(empty, Field::default());
    }
}
