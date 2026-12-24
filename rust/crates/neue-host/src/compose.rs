//! Words made by an input method (Chinese, Japanese, Korean, a Mac's accents). While they are being made they are drawn at the
//! caret, underlined, and are not the field's yet: nothing is searched, saved or undone by them. What comes of them is put in as a
//! paste is, one step to undo. The window tells of it; no key does.

use crate::Host;

impl Host {
    /// Where the caret is drawn while a field has the keys: left, top, width and height, in the window's pixels. An input method is
    /// wanted while there is one, and its own window stands there. None while no field has them, since a key is an action then and no
    /// method may keep it; and none over a password, which no method learns.
    pub fn writes(&mut self) -> Option<[f32; 4]> {
        if self.companion.is_some() || self.shell.field(&self.app).is_none() || self.shell.hides(&mut self.app) {
            self.makes(None);
            return None;
        }
        self.lay_out()?;
        self.laid.as_ref()?.placed.caret_place()
    }

    /// Whether words are being made: a key is the method's until they are.
    pub fn is_making(&self) -> bool {
        self.making.is_some()
    }

    /// `words` are being made at the caret, in place of those that were; none any more where they are empty.
    pub fn composes(&mut self, words: &str) {
        let made = !words.is_empty() && self.shell.field(&self.app).is_some() && !self.shell.hides(&mut self.app);
        self.makes(made.then(|| words.to_string()));
    }

    /// What was being made is `words`.
    pub fn composed(&mut self, words: &str) {
        self.makes(None);
        if self.shell.field(&self.app).is_some() {
            self.pasted(words);
        }
    }

    fn makes(&mut self, words: Option<String>) {
        if self.making != words {
            self.making = words;
            self.invalidate();
        }
    }
}
