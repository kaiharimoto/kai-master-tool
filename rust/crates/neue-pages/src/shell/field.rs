//! A line a person types into, wherever it stands: the palette's, a dialog's, a page's search. Its text and its caret, and
//! what typing and the editing keys do to them.

use neue_core::kotlin::is_whitespace_char;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::text::{Caret, from_the_right};

/// A field's value while it is typed into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    text: String,
    /// Where the caret stands, as a byte offset into the text, always between two of its letters.
    caret: usize,
    /// Where what is chosen of it began: the caret itself while nothing is.
    from: usize,
    /// What it said before each step taken in it, the last step at the end.
    before: Vec<Said>,
    /// What it said before each step undone, the last one undone at the end.
    undone: Vec<Said>,
    /// Where typing letter by letter has left the caret: the next letter there is of the same step.
    run: Option<usize>,
    /// It holds what is never handed out again: a password, drawn as dots.
    hidden: bool,
    /// Such a one is drawn as its words are for now, at the person's own press (`SecretField`'s Show).
    bare: bool,
}

/// What a field said, and its caret then.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Said {
    text: String,
    caret: Caret,
}

/// How many steps a field can go back.
const STEPS: usize = 200;

impl Field {
    /// A field that says `text`, its caret after it.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Field { caret: text.len(), from: text.len(), text, ..Field::default() }
    }

    /// The same, its words a password: none of them is ever copied out of it, as Compose copies none out of a password's field.
    #[must_use]
    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    /// Whether its words are a password or a key: nothing of them is told, logged or learned from.
    pub fn hides(&self) -> bool {
        self.hidden
    }

    /// Whether a password is drawn as it is, and not as dots: nothing more of it is copied out either way.
    pub fn show(&mut self, bare: bool) {
        self.bare = bare;
    }

    /// The byte of its words that is drawn at the byte `at`: a password has a dot for each letter as Compose counts them.
    fn drawn_at(&self, at: usize) -> usize {
        const DOT: usize = '\u{2022}'.len_utf8();
        if !self.hidden || self.bare {
            return at;
        }
        let (dots, mut units) = (at / DOT, 0);
        let past = |(_, c): &(usize, char)| {
            units += c.len_utf16();
            units > dots
        };
        self.text.char_indices().find(past).map_or(self.text.len(), |(at, _)| at)
    }

    /// The caret put where the words are drawn at the byte `at`, which a press found; as [`Self::put`].
    pub fn put_drawn(&mut self, at: usize, keeps: bool) {
        self.put(self.drawn_at(at), keeps);
    }

    /// The word drawn at the byte `at` chosen; all of a password, whose words nobody is told of.
    pub fn mark_drawn(&mut self, at: usize) {
        if self.hidden && !self.bare { self.mark() } else { self.mark_word(at) }
    }

    /// The same, its caret at the byte `caret` of it.
    pub fn at(text: impl Into<String>, caret: usize) -> Self {
        let text = text.into();
        let caret = if text.is_char_boundary(caret) { caret.min(text.len()) } else { text.len() };
        Field { from: caret, text, caret, ..Field::default() }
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

    /// The words chosen, to be copied; none of a password's.
    pub fn marked(&self) -> Option<&str> {
        if self.hidden {
            return None;
        }
        self.marking().map(|(from, to)| &self.text[from..to])
    }

    /// All of it chosen (Ctrl A).
    pub fn mark(&mut self) {
        (self.from, self.caret) = (0, self.text.len());
    }

    /// The caret put at `at`, or at the letter before it: what was chosen let go, or, when it `keeps` where that began,
    /// chosen as far as there.
    pub fn put(&mut self, at: usize, keeps: bool) {
        self.run = None;
        self.caret = (0..=at.min(self.text.len())).rev().find(|at| self.text.is_char_boundary(*at)).unwrap_or(0);
        if !keeps {
            self.from = self.caret;
        }
    }

    /// The word at `at` chosen, or the space or the marks between two (a double-click).
    pub fn mark_word(&mut self, at: usize) {
        self.put(at, false);
        let at = self.caret;
        let kind = |c: char| (c.is_alphanumeric() || c == '_', is_whitespace_char(c));
        let Some(of) = self.text[at..].chars().next().or_else(|| self.text[..at].chars().next_back()).map(kind) else {
            return;
        };
        let after: usize = self.text[at..].chars().take_while(|c| kind(*c) == of).map(char::len_utf8).sum();
        let before: usize = self.text[..at].chars().rev().take_while(|c| kind(*c) == of).map(char::len_utf8).sum();
        (self.from, self.caret) = (at - before, at + after);
    }

    /// What it says and its caret, as they are.
    fn said(&self) -> Said {
        Said { text: self.text.clone(), caret: self.caret() }
    }

    /// A step begun at `said`, which one undo goes back to.
    fn step_from(&mut self, said: Said) {
        self.undone = Vec::new();
        self.before.push(said);
        if self.before.len() > STEPS {
            self.before.remove(0);
        }
    }

    /// One step undone, or done again when `back` is false. A step is a word typed, a deletion, a line broken or what is pasted:
    /// Compose's is up to five seconds of typing.
    fn undo(&mut self, back: bool) {
        let now = self.said();
        let (from, to) = if back { (&mut self.before, &mut self.undone) } else { (&mut self.undone, &mut self.before) };
        if let Some(said) = from.pop() {
            to.push(now);
            (self.text, self.caret, self.from, self.run) = (said.text, said.caret.at, said.caret.from, None);
        }
    }

    /// The steps `was` could go back and forth by, which this has too when it says the same: the same field, given the keys
    /// again.
    pub(super) fn goes_on_from(&mut self, was: Field) {
        if self.text == was.text {
            (self.before, self.undone) = (was.before, was.undone);
        }
    }

    /// It made to say `text`, as an input method has it.
    pub fn say(&mut self, text: String) {
        *self = Field { hidden: self.hidden, bare: self.bare, ..Field::new(text) };
    }

    /// It made to say `text`, the caret after it, with no step taken: what a page keeps of what is typed.
    pub fn cut_to(&mut self, text: String) {
        self.text = text;
        self.put(self.text.len(), false);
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
        // Another letter of the word being typed, or the spaces after it, is the same step.
        let letter = words.chars().nth(1).is_none();
        let begins = !words.starts_with(is_whitespace_char) && self.text[..self.caret].ends_with(is_whitespace_char);
        if !letter || begins || self.marking().is_some() || self.run != Some(self.caret) {
            self.step_from(self.said());
        }
        self.taken_out();
        self.text.insert_str(self.caret, words);
        self.put(self.caret + words.len(), false);
        self.run = letter.then_some(self.caret);
        true
    }

    /// Up or down in a field of several lines, as many letters into the line over it or under it, choosing as it goes where
    /// `choosing`: for a caret whose neighbouring line is not laid out, since the window goes by where the lines stand. Whether
    /// it was one of the two.
    pub fn line_key(&mut self, key: &str, choosing: bool) -> bool {
        let start = |at: usize| self.text[..at].rfind('\n').map_or(0, |n| n + 1);
        let end = |at: usize| self.text[at..].find('\n').map_or(self.text.len(), |n| at + n);
        let from = start(self.caret);
        let along = self.text[from..self.caret].chars().count();
        let into = |line: usize| {
            let words = &self.text[line..end(line)];
            line + words.char_indices().nth(along).map_or(words.len(), |(at, _)| at)
        };
        let to = match key {
            "up" => from.checked_sub(1).map_or(0, |over| into(start(over))),
            "down" => match end(self.caret) {
                at if at == self.text.len() => at,
                at => into(at + 1),
            },
            _ => return false,
        };
        self.put(to, choosing);
        true
    }

    /// A line broken at the caret, in a field of several.
    pub fn broken(&mut self) {
        self.step_from(self.said());
        self.taken_out();
        self.text.insert(self.caret, '\n');
        self.put(self.caret + 1, false);
    }

    /// The way an arrow goes in the words: `back` or `on`. In words read from the right, Left goes on (`moveCursorLeft`), whichever
    /// letter it is over. A field whose words are hidden shows dots.
    fn way<'a>(&self, key: &'a str) -> &'a str {
        let right = !self.hidden && from_the_right(&self.text);
        match key {
            "left" => ["back", "on"][usize::from(right)],
            "right" => ["on", "back"][usize::from(right)],
            // A Mac's Command: the line's ends by their side.
            "line-left" => ["home", "end"][usize::from(right)],
            "line-right" => ["end", "home"][usize::from(right)],
            key => key,
        }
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
            "back" if words => self.caret - far(&mut before.chars().rev()),
            "on" if words => self.caret + far(&mut after.chars()),
            "back" => self.caret - before.chars().next_back().map_or(0, char::len_utf8),
            "on" => self.caret + after.chars().next().map_or(0, char::len_utf8),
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
        let key = self.way(key);
        let Some(to) = self.goes(key, words) else { return false };
        // Without Shift the first press of an arrow lets go of what is chosen, at the end it points to.
        let to = match self.marking().filter(|_| !choosing && !words) {
            Some((from, _)) if key == "back" => from,
            Some((_, to)) if key == "on" => to,
            _ => to,
        };
        self.put(to, choosing);
        true
    }

    /// What Backspace or Delete is to take with Ctrl held chosen: the rest of the word on its side. What is chosen already stays.
    pub fn mark_rest(&mut self, key: &str) {
        let way = if key == "backspace" { "back" } else { "on" };
        if self.marking().is_none() {
            self.moved(way, true, true);
        }
    }

    /// One of the editing keys, by itself, `undo` and `redo` among them (Ctrl Z and Ctrl Y). Whether it was one of them.
    pub fn key(&mut self, key: &str) -> bool {
        let way = match key {
            "backspace" => "back",
            "delete" => "on",
            "undo" | "redo" => {
                self.undo(key == "undo");
                return true;
            }
            key => return self.moved(key, false, false),
        };
        let said = self.said();
        if self.marking().is_none() {
            self.moved(way, false, true);
        }
        if self.taken_out() {
            self.step_from(said);
        }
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

    /// A password's field is typed in, marked and cleared as any is, and gives none of its words out.
    #[test]
    fn a_password_is_never_copied_out() {
        let mut field = Field::new("lantern").hidden();
        field.mark();
        assert_eq!((field.marking(), field.marked()), (Some((0, 7)), None));
        field.say("parade".into());
        field.mark();
        assert_eq!((field.text(), field.marked()), ("parade", None));
        assert!(field.typed("x") && field.text() == "x");
    }

    #[test]
    fn the_keys_of_several_lines_keep_to_their_column_and_their_line() {
        let mut field = Field::new("abcd\n\u{fc}\nwxyz");
        let mut go = |key: &str| {
            assert!(field.line_key(key, false) || field.moved(key, false, false));
            field.caret().at
        };
        // Four letters in, the short line's end, and its one letter in from there on.
        assert_eq!([go("up"), go("up"), go("up"), go("up")], [7, 1, 0, 0]);
        assert_eq!([go("end"), go("down"), go("down"), go("down")], [4, 7, 9, 12]);
        assert_eq!([go("home"), go("up"), go("home"), go("end")], [8, 5, 5, 7]);
        assert!(!field.line_key("left", false));
    }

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
    fn a_word_a_deletion_and_what_is_pasted_are_each_a_step_back_and_on_again() {
        let mut field = Field::default();
        let letters = |field: &mut Field, words: &str| {
            for letter in words.chars() {
                assert!(field.typed(&letter.to_string()));
            }
        };
        letters(&mut field, "Marsh choir");
        assert!(field.typed(" twice over") && field.key("backspace") && field.key("home"));
        letters(&mut field, "Old ");
        let said = [
            "",
            "Marsh ",
            "Marsh choir",
            "Marsh choir twice over",
            "Marsh choir twice ove",
            "Old Marsh choir twice ove",
        ];
        assert_eq!(field.text(), said[5]);
        for before in said[..5].iter().rev() {
            assert!(field.key("undo") && field.text() == *before, "{before}");
        }
        assert!(field.key("undo") && field.text().is_empty(), "and no further");
        for after in &said[1..] {
            assert!(field.key("redo") && field.text() == *after, "{after}");
        }
        assert!(field.key("redo") && field.text() == said[5]);
        // The caret and what was chosen come back with the words; what is typed after an undo is a step of its own.
        field.mark_word(1);
        assert!(field.typed("New") && field.key("undo") && field.marked() == Some("Old"));
        assert!(field.key("end"));
        letters(&mut field, "r");
        assert!(field.key("redo") && field.text() == "Old Marsh choir twice over", "nothing is left to do again");
        // A key that finds nothing to take is no step, and the caret moved away begins another.
        assert!(field.key("delete") && field.key("left") && field.key("right"));
        letters(&mut field, "t");
        assert!(field.key("undo") && field.text().ends_with("over"));
        field.broken();
        assert!(field.key("undo") && !field.text().contains('\n'));
    }

    #[test]
    fn a_field_goes_back_two_hundred_steps_and_keeps_them_when_its_words_are_cut() {
        let mut field = Field::default();
        for _ in 0..205 {
            assert!(field.typed("ab"));
        }
        field.cut_to("ab".repeat(100));
        assert_eq!(field.caret().at, 200);
        for _ in 0..300 {
            field.key("undo");
        }
        assert_eq!(field.text(), "ab".repeat(5));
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

    /// B578: the arrows go by the side the words are read from, as Compose's do, and Backspace and Delete by the words themselves.
    #[test]
    fn in_words_read_from_the_right_left_goes_on() {
        const HEBREW: &str = "\u{5e9}\u{5ea}\u{5d9} \u{5e7}\u{5dc}\u{5e4}";
        let mut field = Field::new(HEBREW);
        assert!(field.key("left") && field.caret().at == 13, "at the end there is nothing to go on to");
        assert!(field.key("right") && field.caret().at == 11);
        assert!(field.moved("right", true, false) && field.caret().at == 7);
        assert!(field.moved("left", true, true) && field.marking() == Some((7, 13)));
        assert!(field.key("right") && field.caret().at == 7, "let go of at the side it points to");
        assert!(field.key("backspace") && field.key("delete") && field.text().chars().count() == 5);
        assert_eq!(field.text(), "\u{5e9}\u{5ea}\u{5d9}\u{5dc}\u{5e4}");
        assert!(field.key("home") && field.caret().at == 0 && field.key("end") && field.caret().at == 10);
        assert!(field.moved("line-right", false, false) && field.caret().at == 0, "a Mac's Command");
        // By the first letter that has a side, and not where the words are dots.
        let mut other = Field::new("Two \u{5e9}");
        assert!(other.key("left") && other.caret().at == 4 && other.moved("line-right", false, false));
        let mut hidden = Field::new("\u{5e9}\u{5ea}").hidden();
        assert!(hidden.key("left") && hidden.caret().at == 2);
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
