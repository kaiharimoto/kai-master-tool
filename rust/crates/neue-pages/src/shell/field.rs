//! A line a person types into, wherever it stands: the palette's, a dialog's, a page's search. Its text and its caret, and
//! what typing and the editing keys do to them.

use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::text::Caret;

/// A field's value while it is typed into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    text: String,
    /// Where the caret stands, as a byte offset into the text, always between two of its letters.
    caret: usize,
    /// Where what is chosen of it began: the caret itself while nothing is.
    from: usize,
}

impl Field {
    /// A field that says `text`, its caret after it.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Field { caret: text.len(), from: text.len(), text }
    }

    /// The same, its caret at the byte `caret` of it.
    pub fn at(text: impl Into<String>, caret: usize) -> Self {
        let text = text.into();
        let caret = if text.is_char_boundary(caret) { caret.min(text.len()) } else { text.len() };
        Field { from: caret, text, caret }
    }

    /// What it says.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where its caret stands and what is chosen of it, as byte offsets.
    pub fn caret(&self) -> Caret {
        Caret { at: self.caret, from: self.from }
    }

    /// What is chosen of it, its start first; none while nothing is.
    pub fn marking(&self) -> Option<(usize, usize)> {
        self.caret().chosen()
    }

    /// The words chosen.
    pub fn marked(&self) -> Option<&str> {
        self.marking().map(|(from, to)| &self.text[from..to])
    }

    /// All of it chosen (Ctrl A).
    pub fn mark(&mut self) {
        (self.from, self.caret) = (0, self.text.len());
    }

    /// The caret put at `at`, or at the letter before it: what was chosen let go, or, when it `keeps` where that began,
    /// chosen as far as there.
    pub fn put(&mut self, at: usize, keeps: bool) {
        self.caret = (0..=at.min(self.text.len())).rev().find(|at| self.text.is_char_boundary(*at)).unwrap_or(0);
        if !keeps {
            self.from = self.caret;
        }
    }

    /// The word at `at` chosen, or the space or the marks between two (a double-click).
    pub fn mark_word(&mut self, at: usize) {
        self.put(at, false);
        let at = self.caret;
        let kind = |c: char| (c.is_alphanumeric() || c == '_', neue_core::kotlin::is_whitespace_char(c));
        let Some(of) = self.text[at..].chars().next().or_else(|| self.text[..at].chars().next_back()).map(kind) else {
            return;
        };
        let after: usize = self.text[at..].chars().take_while(|c| kind(*c) == of).map(char::len_utf8).sum();
        let before: usize = self.text[..at].chars().rev().take_while(|c| kind(*c) == of).map(char::len_utf8).sum();
        (self.from, self.caret) = (at - before, at + after);
    }

    /// What is chosen taken out. Whether anything was.
    fn taken_out(&mut self) -> bool {
        let Some((from, to)) = self.marking() else { return false };
        self.text.replace_range(from..to, "");
        self.put(from, false);
        true
    }

    /// Words typed at the caret, in place of what is chosen; a line break or a tab is not. Whether it changed.
    pub fn typed(&mut self, words: &str) -> bool {
        if words.is_empty() || words.chars().any(char::is_control) {
            return false;
        }
        self.taken_out();
        self.text.insert_str(self.caret, words);
        self.put(self.caret + words.len(), false);
        true
    }

    /// A line broken at the caret, in a field of several.
    pub fn broken(&mut self) {
        self.taken_out();
        self.text.insert(self.caret, '\n');
        self.put(self.caret + 1, false);
    }

    /// Where one of the keys that move the caret takes it: by a letter, by a word, to the ends of its line or of it all. None
    /// for any other key.
    fn goes(&self, key: &str, words: bool) -> Option<usize> {
        let (before, after) = self.text.split_at(self.caret);
        let word = |c: &char| c.is_alphanumeric() || *c == '_';
        // Over what is between two words, then over the word.
        let far = |letters: &mut dyn Iterator<Item = char>| {
            let (mut len, mut inside) = (0, false);
            for c in letters {
                if inside && !word(&c) {
                    break;
                }
                inside |= word(&c);
                len += c.len_utf8();
            }
            len
        };
        Some(match key {
            "left" if words => self.caret - far(&mut before.chars().rev()),
            "right" if words => self.caret + far(&mut after.chars()),
            "left" => self.caret - before.chars().next_back().map_or(0, char::len_utf8),
            "right" => self.caret + after.chars().next().map_or(0, char::len_utf8),
            "home" if words => 0,
            "end" if words => self.text.len(),
            "home" => before.rfind('\n').map_or(0, |at| at + 1),
            "end" => after.find('\n').map_or(self.text.len(), |at| self.caret + at),
            _ => return None,
        })
    }

    /// One of the keys that move the caret, by a whole word where `words`, choosing as it goes where `choosing`. Whether it was
    /// one of them.
    pub fn moved(&mut self, key: &str, words: bool, choosing: bool) -> bool {
        let Some(to) = self.goes(key, words) else { return false };
        // Without Shift the first press of an arrow lets go of what is chosen, at the end it points to.
        let to = match self.marking().filter(|_| !choosing && !words) {
            Some((from, _)) if key == "left" => from,
            Some((_, to)) if key == "right" => to,
            _ => to,
        };
        self.put(to, choosing);
        true
    }

    /// What Backspace or Delete is to take with Ctrl held chosen: the rest of the word on its side. What is chosen already stays.
    pub fn mark_rest(&mut self, key: &str) {
        let way = if key == "backspace" { "left" } else { "right" };
        if self.marking().is_none() {
            self.moved(way, true, true);
        }
    }

    /// One of the editing keys, by itself. Whether it was one of them.
    pub fn key(&mut self, key: &str) -> bool {
        let way = match key {
            "backspace" => "left",
            "delete" => "right",
            key => return self.moved(key, false, false),
        };
        if self.marking().is_none() {
            self.moved(way, false, true);
        }
        self.taken_out();
        true
    }

    /// The field alone on its line, `placeholder` in quiet while it is empty, its caret in it (`BasicTextField`).
    pub fn draw(&self, kit: &Kit, placeholder: &str) -> Node {
        let mut line = Vec::new();
        if self.text.is_empty() {
            line.push(kit.words_line(placeholder, true, skia_safe::textlayout::TextAlign::Left));
        }
        line.push(kit.typed(&self.text, Some(self.caret()), None).outside(vec![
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
        assert_eq!((field.text(), field.caret().at), ("cards", 5));
        assert!(field.key("home") && field.typed("\u{fc}") && field.key("right") && field.key("backspace"));
        assert_eq!((field.text(), field.caret().at), ("\u{fc}ards", 2));
        assert!(field.key("left") && field.key("delete") && field.key("end"));
        assert_eq!((field.text(), field.caret().at), ("ards", 4));
        assert!(field.key("left") && field.key("left") && field.typed("x"));
        assert_eq!(field.text(), "arxds");
        assert!(!field.key("enter"), "not an editing key");
        // At its ends the keys do nothing more, and are still the field's.
        let mut empty = Field::default();
        assert!(["backspace", "delete", "left", "right"].iter().all(|key| empty.key(key)));
        assert_eq!(empty, Field::default());
    }

    #[test]
    fn what_is_chosen_is_typed_over_taken_out_or_let_go() {
        let mut field = Field::new("Marsh choir, twice");
        assert!(field.moved("left", true, true) && field.marked() == Some("twice"));
        assert!(field.moved("left", true, true) && field.marked() == Some("choir, twice"));
        assert!(field.typed("lantern") && field.marking().is_none());
        assert_eq!(field.text(), "Marsh lantern");
        field.mark();
        assert_eq!(field.marked(), Some("Marsh lantern"));
        assert!(
            field.key("left") && field.caret().at == 0 && field.marking().is_none(),
            "an arrow lets go at its side"
        );
        field.mark();
        assert!(field.key("right") && field.caret().at == 13);
        field.mark_word(2);
        assert_eq!(field.marked(), Some("Marsh"));
        assert!(field.key("delete") && field.text() == " lantern" && field.caret().at == 0);
        field.mark_rest("delete");
        assert!(field.key("delete") && field.text().is_empty(), "a word and the space before it");
        field.mark_word(0);
        assert!(!field.typed("") && field.marking().is_none());
    }

    #[test]
    fn the_ends_are_a_line_s_and_with_ctrl_all_of_it_s() {
        let mut note = Field::new("one two\nth\u{fc}r four\nfive");
        note.put(12, false);
        assert_eq!(note.caret().at, 12, "after the letter of two bytes");
        note.put(11, false);
        assert_eq!(note.caret().at, 10, "never inside one");
        assert!(note.moved("home", false, true) && note.marked() == Some("th"));
        assert!(note.moved("end", false, false) && note.caret().at == 18);
        assert!(note.moved("right", true, false) && note.caret().at == 23);
        assert!(note.moved("home", true, false) && note.caret().at == 0);
        assert!(note.moved("right", true, true) && note.moved("right", true, true) && note.marked() == Some("one two"));
        note.broken();
        assert!(note.text().starts_with("\n\nth"), "a break stands in place of what is chosen");
    }
}
