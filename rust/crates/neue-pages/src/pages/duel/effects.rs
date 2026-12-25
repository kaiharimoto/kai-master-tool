//! The effects written for cards, as the table reads them (`Effects.kt`, `FxShelf`): the files of `effects/` in the app's
//! folder, each card's compiled script checked against its printed text, and the marks of those the person has played by hand
//! (`effects/played.json`). Writing them, and compiling a source, are the Effects app's (R7.5): a script whose source has
//! changed since it was compiled is not used, and that is said. A file this version cannot read is left as it is, and said.
//! How one is read is [`crate::effects`]', which reads them all for a search.
//!
//! They are read a few at a time between frames ([`Effects::read_on`]), so a library of two thousand holds nothing up.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::duel::effects::fx_codec::FxRead;
use neue_core::duel::effects::fx_facts::FxFacts;
use neue_core::duel::effects::fx_library::{self, FOLDER, FxEntry, PLAYED};
use neue_core::duel::effects::fx_trust::{FxPlayed, FxPlayedUse, FxTrust};
use neue_core::duel::shortcuts::Shortcuts;
use neue_core::kotlinx;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::effects;
use crate::shell::App;

/// How long is read for between two frames.
const A_WHILE: Duration = Duration::from_millis(4);

/// The library as the table has it.
#[derive(Default)]
pub struct Effects {
    root: Option<DataRoot>,
    /// The pool the scripts were read against, by where it lies.
    against: Option<usize>,
    /// The files there are.
    names: Vec<String>,
    /// The cards whose files are still to be read, the next one last.
    waiting: Vec<i32>,
    found: Vec<(i32, FxEntry)>,
    entries: Vec<(i32, FxEntry)>,
    cards: Arc<CardIndex>,
    written: Option<Rc<Shortcuts>>,
    /// Changed with the library and its marks.
    revision: u64,
    played: FxPlayed,
    /// The marks were looked for.
    marked: bool,
    /// What was played since the marks were last written, while their file could not be read or written: made to what it holds
    /// once it can be. One that is there and does not read is never written over.
    owed: Vec<(Vec<FxPlayedUse>, bool, i64)>,
    trust: RefCell<Option<(u64, Rc<FxTrust>)>>,
    /// The scripts were handed in, and no folder is read.
    handed: bool,
    said: bool,
    /// What is still to be said.
    pub unsaid: Vec<String>,
}

impl Effects {
    /// The library in the app's folder, not read yet.
    pub fn new(root: Option<DataRoot>) -> Self {
        Effects { root, ..Self::default() }
    }

    /// Scripts handed in, in the folder's stead: a scene's, or a test's.
    pub fn hand(&mut self, written: Option<Rc<Shortcuts>>) {
        self.handed = true;
        self.waiting = Vec::new();
        self.written = written;
        self.revision += 1;
    }

    /// The written effects, before any duel's log is folded into them; none where none are written.
    pub fn written(&self) -> Option<&Rc<Shortcuts>> {
        self.written.as_ref()
    }

    /// Moves on with every change of them.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether there are files still to be read.
    pub fn reading(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// The library is read when it never was, and again for another pool: what a script is checked against is the card it is
    /// for.
    pub fn look(&mut self, app: &App) {
        let pool = &app.builder.cards;
        let at = pool.cards().as_ptr() as usize;
        if self.handed || self.against == Some(at) {
            return;
        }
        self.against = Some(at);
        self.cards = pool.clone();
        self.found = Vec::new();
        self.names = self.root.as_ref().and_then(|root| root.list(FOLDER).ok()).unwrap_or_default();
        self.waiting = effects::kept(&self.names);
        self.waiting.reverse();
        if !self.marked {
            self.read_marks();
        }
        if self.waiting.is_empty() {
            self.publish();
        }
    }

    /// Some more of the files. Whether that was the last of them, and the table has them now.
    pub fn read_on(&mut self) -> bool {
        if self.waiting.is_empty() {
            return false;
        }
        let Some(root) = &self.root else { return false };
        let began = Instant::now();
        while let Some(card) = self.waiting.pop() {
            let entry = effects::entry(root, &self.names, card, &self.cards, &|code| canonical(&self.cards, code));
            self.found.push((card, entry));
            if began.elapsed() >= A_WHILE {
                break;
            }
        }
        if self.waiting.is_empty() {
            self.publish();
        }
        self.waiting.is_empty()
    }

    fn text(&self, name: &str) -> Option<Result<String, String>> {
        let root = self.root.as_ref()?;
        let file = format!("{FOLDER}/{name}");
        if !root.file_path(&file).is_ok_and(|path| path.is_file()) {
            return None;
        }
        let bytes = root.read(&file).map_err(|why| why.to_string());
        Some(bytes.and_then(|bytes| String::from_utf8(bytes).map_err(|why| why.to_string())))
    }

    /// `publish(…)`: what was read is the table's.
    fn publish(&mut self) {
        self.entries = std::mem::take(&mut self.found);
        self.tell();
        let entries: Vec<FxEntry> = self.entries.iter().map(|(_, e)| e.clone()).collect();
        let cards = self.cards.clone();
        let canon = Rc::new(move |code: i32| canonical(&cards, code));
        let book = fx_library::book(&entries, canon);
        self.written = (book.size() > 0).then(|| {
            let (looked, canons, named) = (self.cards.clone(), self.cards.clone(), self.cards.clone());
            let facts = FxFacts::new(
                Box::new(move |code| looked.by_id(CardId(code)).map(FxFacts::of_card)),
                Box::new(move |code| canonical(&canons, code)),
            );
            let mut written = Shortcuts::new(Rc::new(book), Rc::new(facts));
            written.names = Some(Rc::new(move |name| named.by_name(name).map(|c| c.id.0).into_iter().collect()));
            Rc::new(written)
        });
        self.revision += 1;
    }

    /// What cannot be used is said, once.
    fn tell(&mut self) {
        // Before the pool is here there are no names to say it with.
        if self.cards.size() == 0 || self.said {
            return;
        }
        let unread = |e: &FxEntry| matches!(e.compiled, Some(FxRead::Bad(_) | FxRead::Newer { .. }));
        let of = |which: &dyn Fn(&FxEntry) -> bool| -> Vec<i32> {
            self.entries.iter().filter(|(_, e)| which(e)).map(|(card, _)| *card).collect()
        };
        let named = |card: i32| self.cards.by_id(CardId(card)).map_or_else(|| card.to_string(), |c| c.name.clone());
        let bad = of(&unread);
        let old = of(&|e: &FxEntry| !unread(e) && e.compile_error.is_some());
        self.said = !(bad.is_empty() && old.is_empty());
        match bad.as_slice() {
            [] => {}
            [one] => self.unsaid.push(format!(
                "The effect written for {} cannot be read by this version. The file is left as it is, in {FOLDER}/{}.",
                named(*one),
                fx_library::json(*one)
            )),
            many => self.unsaid.push(format!(
                "The effects written for {} cards cannot be read by this version. Their files are left as they are, in \
                 {FOLDER}/.",
                many.len()
            )),
        }
        match old.as_slice() {
            [] => {}
            [one] => self.unsaid.push(format!(
                "The effect written for {} changed since it was compiled, which this version cannot do: it is not used.",
                named(*one)
            )),
            many => self.unsaid.push(format!(
                "The effects written for {} cards changed since they were compiled, which this version cannot do: they are \
                 not used.",
                many.len()
            )),
        }
    }

    // ---- "played by you" -------------------------------------------------------------------------------------------------

    fn read_marks(&mut self) {
        self.marked = true;
        match self.marks_there() {
            Some(played) => self.played = played,
            None => self.unsaid.push(format!(
                "The marks of the effects you have played cannot be read by this version. The file is left as it is, in \
                 {FOLDER}/{PLAYED}."
            )),
        }
    }

    /// The marks as their file has them now, none where there is no file; none at all where it is there and does not read.
    fn marks_there(&self) -> Option<FxPlayed> {
        let Some(text) = self.text(PLAYED) else { return Some(FxPlayed::decode(None)) };
        kotlinx::decode::<FxPlayed>(&text.ok()?, &fx_library::JSON).ok()
    }

    /// The marks.
    pub fn marks(&self) -> &FxPlayed {
        &self.played
    }

    /// `played(uses, kept)`: a use the person made kept, or its group undone: the marks follow. Each change is made to what the
    /// file holds then, which another device's marks may have come into since it was read.
    pub fn play(&mut self, uses: &[FxPlayedUse], kept: bool, at: i64) {
        if uses.is_empty() {
            return;
        }
        let made = |marks: &FxPlayed, (uses, kept, at): &(Vec<FxPlayedUse>, bool, i64)| {
            if *kept { marks.mark(uses, *at) } else { marks.unmark(uses) }
        };
        let change = (uses.to_vec(), kept, at);
        let next = made(&self.played, &change);
        // Marks not read yet may hold what is taken back.
        if next == self.played && kept {
            return;
        }
        self.show_marks(next);
        self.owed.push(change);
        let Some(root) = self.root.clone() else { return self.owed.clear() };
        let Some(there) = self.marks_there() else { return };
        let whole = self.owed.iter().fold(there.clone(), |marks, change| made(&marks, change));
        let wrote = if whole == there {
            Ok(())
        } else {
            root.create_dir(FOLDER).and_then(|()| root.write(&format!("{FOLDER}/{PLAYED}"), whole.encode().as_bytes()))
        };
        match wrote {
            Ok(()) => {
                self.owed.clear();
                self.show_marks(whole);
            }
            Err(why) => {
                self.unsaid.push(format!("The marks of the effects you have played could not be kept: {why}"));
            }
        }
    }

    fn show_marks(&mut self, marks: FxPlayed) {
        if self.played != marks {
            self.played = marks;
            self.revision += 1;
        }
    }

    /// `trust()`: what the marks and the library trust, any printing resolved.
    pub fn trust(&self) -> Rc<FxTrust> {
        let mut kept = self.trust.borrow_mut();
        if let Some((_, trust)) = kept.as_ref().filter(|(of, _)| *of == self.revision) {
            return trust.clone();
        }
        let cards = self.cards.clone();
        let canon = Rc::new(move |code: i32| canonical(&cards, code));
        let trust = Rc::new(FxTrust::new(self.entries.clone(), self.played.clone(), canon));
        *kept = Some((self.revision, trust.clone()));
        trust
    }
}

/// A card's own passcode, for any printing of it.
fn canonical(cards: &CardIndex, code: i32) -> i32 {
    cards.by_id(CardId(code)).map_or(code, |card: &Card| card.id.0)
}
