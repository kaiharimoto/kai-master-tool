//! The effects written for cards, as the table reads them (`Effects.kt`, `FxShelf`): the files of `effects/` in the app's
//! folder, each card's compiled script checked against its printed text, and the marks of those the person has played by hand
//! (`effects/played.json`). Writing them, and compiling a source, are the Effects app's (R7.5): a script whose source has
//! changed since it was compiled is not used, and that is said. A file this version cannot read is left as it is, and said.
//!
//! They are read a few at a time between frames ([`Effects::read_on`]), so a library of two thousand holds nothing up.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::duel::effects::fx_check;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_facts::FxFacts;
use neue_core::duel::effects::fx_library::{self, FOLDER, FxEntry, FxReview, PLAYED};
use neue_core::duel::effects::fx_trust::{FxPlayed, FxPlayedUse, FxTrust};
use neue_core::duel::shortcuts::Shortcuts;
use neue_core::kotlinx;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::shell::App;

/// How long is read for between two frames.
const A_WHILE: Duration = Duration::from_millis(4);

/// The library as the table has it.
#[derive(Default)]
pub struct Effects {
    root: Option<DataRoot>,
    /// The pool the scripts were read against, by where it lies.
    against: Option<usize>,
    /// The cards whose files are still to be read, the next one last.
    waiting: Vec<i32>,
    found: Vec<(i32, FxEntry)>,
    entries: Vec<(i32, FxEntry)>,
    cards: CardIndex,
    written: Option<Rc<Shortcuts>>,
    /// Changed with the library and its marks.
    revision: u64,
    played: FxPlayed,
    /// The marks have been read, and whether they could be: ones this version cannot read are never written over.
    marks: Option<bool>,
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
        self.waiting = self.listed();
        self.waiting.reverse();
        if self.marks.is_none() {
            self.read_marks();
        }
        if self.waiting.is_empty() {
            self.publish();
        }
    }

    /// The cards the folder has anything for, as many as a library holds.
    fn listed(&self) -> Vec<i32> {
        use neue_core::backup::paths::{compiled_of, review_of, source_of};
        let names = self.root.as_ref().and_then(|root| root.list(FOLDER).ok()).unwrap_or_default();
        let card = |name: &String| source_of(name).or_else(|| compiled_of(name)).or_else(|| review_of(name));
        let mut cards: Vec<i32> = names.iter().filter_map(card).collect();
        cards.sort_unstable();
        cards.dedup();
        fx_library::capped(&cards).0
    }

    /// Some more of the files. Whether that was the last of them, and the table has them now.
    pub fn read_on(&mut self) -> bool {
        if self.waiting.is_empty() {
            return false;
        }
        let began = Instant::now();
        while let Some(card) = self.waiting.pop() {
            let entry = self.entry(card);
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

    /// `readOne(card)`: a card's files, its script checked.
    fn entry(&self, card: i32) -> FxEntry {
        let source = self.text(&fx_library::js(card)).and_then(Result::ok);
        let source_hash = source.as_deref().map(FxCodec::short);
        let compiled = self.text(&fx_library::json(card)).map(|read| match read {
            Ok(text) => FxCodec::read(&text),
            Err(why) => FxRead::Bad(format!("Unreadable: {why}")),
        });
        // Nothing here compiles a source, so a script that is not its source's is not one to play by.
        let stale = fx_library::needs_compile(source_hash.as_deref(), compiled.as_ref());
        let compile_error = stale.then(|| "This version does not compile a script.".to_string());
        let review = self.text(&fx_library::review(card)).and_then(Result::ok);
        let mut entry = FxEntry {
            source_hash,
            compiled,
            compile_error,
            review: FxReview::decode(review.as_deref()),
            ..FxEntry::new(card)
        };
        if let Some(script) = entry.script() {
            let bytes = FxCodec::encode(script).len();
            let canonical = |code: i32| canonical(&self.cards, code);
            let name_of = |code: i32| self.cards.by_id(CardId(code)).map(|c| c.name.clone());
            let printed = self.cards.by_id(CardId(card));
            entry.report = Some(fx_check::full(script, printed, &canonical, Some(card), Some(bytes), &name_of));
        }
        entry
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
        if self.cards.size() == 0 || std::mem::replace(&mut self.said, true) {
            return;
        }
        let unread = |e: &FxEntry| matches!(e.compiled, Some(FxRead::Bad(_) | FxRead::Newer { .. }));
        let of = |which: &dyn Fn(&FxEntry) -> bool| -> Vec<i32> {
            self.entries.iter().filter(|(_, e)| which(e)).map(|(card, _)| *card).collect()
        };
        let named = |card: i32| self.cards.by_id(CardId(card)).map_or_else(|| card.to_string(), |c| c.name.clone());
        let bad = of(&unread);
        let old = of(&|e: &FxEntry| !unread(e) && e.compile_error.is_some());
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
        self.marks = Some(true);
        match self.text(PLAYED) {
            None => {}
            Some(Ok(text)) if kotlinx::decode::<FxPlayed>(&text, &fx_library::JSON).is_ok() => {
                self.played = FxPlayed::decode(Some(&text));
            }
            Some(_) => {
                self.marks = Some(false);
                self.unsaid.push(format!(
                    "The marks of the effects you have played cannot be read by this version. The file is left as it is, in \
                     {FOLDER}/{PLAYED}."
                ));
            }
        }
    }

    /// The marks.
    pub fn marks(&self) -> &FxPlayed {
        &self.played
    }

    /// `played(uses, kept)`: a use the person made kept, or its group undone: the marks follow.
    pub fn play(&mut self, uses: &[FxPlayedUse], kept: bool, at: i64) {
        if uses.is_empty() {
            return;
        }
        let next = if kept { self.played.mark(uses, at) } else { self.played.unmark(uses) };
        if next == self.played {
            return;
        }
        self.played = next;
        self.revision += 1;
        let Some(root) = self.root.as_ref().filter(|_| self.marks == Some(true)) else { return };
        let wrote = root
            .create_dir(FOLDER)
            .and_then(|()| root.write(&format!("{FOLDER}/{PLAYED}"), self.played.encode().as_bytes()));
        if let Err(why) = wrote {
            self.unsaid.push(format!("The marks of the effects you have played could not be kept: {why}"));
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
