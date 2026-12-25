//! Words made by an input method (Chinese, Japanese, Korean, a Mac's accents). While they are being made they are drawn at the
//! caret, underlined, and are not the field's yet: nothing is searched, saved or undone by them. What comes of them is put in as a
//! paste is, one step to undo. The window tells of it; no key does.

use crate::Host;

/// Words that are being made: where, by the field's name on the page, and what they are so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Making {
    field: Option<String>,
    pub(crate) words: String,
}

/// The field that is written in, and where its caret is drawn: left, top, width and height, in the window's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Writes {
    /// Its name on the page: another one is another field, and a method begins there anew.
    pub field: Option<String>,
    /// The method's own window stands there.
    pub caret: [f32; 4],
}

impl Host {
    /// Where words go while a field has the keys: an input method is wanted while there is such a place. None while no field has
    /// them, since a key is an action then and no method may keep it; and none over a password, which no method learns.
    pub fn writes(&mut self) -> Option<Writes> {
        self.stays();
        let caret = self.takes_words().then(|| self.laid.as_ref()?.placed.caret_place()).flatten();
        if caret.is_none() {
            self.makes(None);
        }
        Some(Writes { field: self.written_in(), caret: caret? })
    }

    /// Whether words are being made: a key is the method's until they are.
    pub fn is_making(&self) -> bool {
        self.making.is_some()
    }

    /// `words` are being made at the caret, in place of those that were; none any more where they are empty.
    pub fn composes(&mut self, words: &str) {
        if self.stays() {
            let made = !words.is_empty() && self.takes_words();
            let field = self.written_in();
            self.makes(made.then(|| Making { field, words: words.to_string() }));
        }
    }

    /// What was being made is `words`.
    pub fn composed(&mut self, words: &str) {
        let stays = self.stays();
        self.makes(None);
        if stays && self.shell.field(&self.app).is_some() {
            self.pasted(words);
        }
    }

    /// Whether the field with the keys may have words made in it. The page is laid out then.
    fn takes_words(&mut self) -> bool {
        self.companion.is_none()
            && self.shell.field(&self.app).is_some()
            && !self.shell.hides(&mut self.app)
            && self.lay_out().is_some()
    }

    /// The name of the field the caret is in.
    fn written_in(&self) -> Option<String> {
        self.laid.as_ref()?.placed.caret_name()
    }

    /// Whether what is being made, if anything is, still belongs to the field with the keys. Begun in another, it is let go of:
    /// half a word follows nobody to the next field.
    fn stays(&mut self) -> bool {
        let Some(begun) = self.making.as_ref().map(|making| making.field.clone()) else { return true };
        let stays = self.takes_words() && self.written_in() == begun;
        if !stays {
            self.makes(None);
        }
        stays
    }

    fn makes(&mut self, making: Option<Making>) {
        if self.making != making {
            self.making = making;
            self.invalidate();
        }
    }
}
