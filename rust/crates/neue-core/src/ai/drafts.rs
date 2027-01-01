//! What is half written in a dialog, kept while the app is not there (B1674): a phone ends an app out of sight and says nothing. The words
//! stand there again when the same thing is opened again; nothing opens by itself. On this device alone, as all of `run/` is: no sync, backup
//! or helper is handed it. What is typed to Ai itself is [`super::unsent`]'s.

use std::collections::BTreeMap;

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// Where it is kept, in Ai's folder.
pub const DRAFTS_PATH: &str = "run/drafts.json";

kotlinx_class! {
    /// The words of one field.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Word {
        /// What is typed.
        "text" => pub text: String = String::new(),
        /// What was there when it was begun.
        "base" => pub base: String = String::new(),
        /// What else belongs to it, as whoever wrote it says it.
        "about" => pub about: String = String::new(),
    }
}

kotlinx_class! {
    /// What one dialog held.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Draft {
        /// The deck or the talk it goes with when that is deleted; empty for none.
        "of" => pub of: String = String::new(),
        /// Its fields, each by its name.
        "words" => pub words: BTreeMap<String, Word> = BTreeMap::new(),
    }
}

kotlinx_class! {
    /// Every one there is.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Drafts {
        /// Each by what it was opened on.
        "drafts" => pub drafts: BTreeMap<String, Draft> = BTreeMap::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `text` read; none where it does not read, which is never written over.
#[must_use]
pub fn read(text: &str) -> Option<Drafts> {
    kotlinx::decode(text, &JSON).ok()
}

/// The text to keep.
///
/// # Errors
///
/// Where it cannot be written.
pub fn write(drafts: &Drafts) -> Result<String, Failure> {
    kotlinx::encode(drafts, &JSON)
}

impl Word {
    /// What a field that says `now` is to say: these words where nothing changed meanwhile. What changed elsewhere stands, and these after
    /// it, so that neither is lost and the person sees both.
    #[must_use]
    pub fn over(&self, now: &str) -> String {
        if now == self.base || now == self.text || kotlin::is_blank(now) {
            self.text.clone()
        } else if self.text == self.base || kotlin::is_blank(&self.text) {
            now.to_string()
        } else {
            format!("{now}\n\n{}", self.text)
        }
    }
}

impl Draft {
    /// One of `of` with no words yet.
    #[must_use]
    pub fn of(of: &str) -> Self {
        Self { of: of.to_string(), words: BTreeMap::new() }
    }

    /// With the field `name`, where what it says is not what it began as.
    #[must_use]
    pub fn with(mut self, name: &str, text: &str, base: &str) -> Self {
        if text != base {
            self.words.insert(name.to_string(), Word { text: text.into(), base: base.into(), about: String::new() });
        }
        self
    }

    /// What the field `name` is to say where it says `now` ([`Word::over`]).
    #[must_use]
    pub fn over(&self, name: &str, now: &str) -> String {
        self.words.get(name).map_or_else(|| now.to_string(), |word| word.over(now))
    }
}
