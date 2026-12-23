//! `core/ai/seminar/SeminarRecorder.kt`: a seminar being recorded: its own clock, which a pause stops, its log and its
//! pauses. Nothing is stamped while it is paused.
//!
//! Parity lane: `seminars`.

use super::seminar::{DECK_EDIT, MARK, PAGE, PAUSE, Pause, RESUME, Seminar, SeminarEvent, SpeechSegment};
use super::seminar::{Transcription, VERSION};
use super::seminar_log::SeminarLog;
use crate::deck::deck_history;
use crate::model::card::CardId;
use crate::model::deck::{Deck, DeckSection};
use crate::present::record::take_clock::TakeClock;

/// `SeminarRecorder`, on the machine's clock `now`.
pub struct SeminarRecorder<'a> {
    id: String,
    deck_id: String,
    deck_name: String,
    deck_print: String,
    now: Box<dyn Fn() -> i64 + 'a>,
    clock: TakeClock,
    log: SeminarLog,
    pauses: Vec<Pause>,
    paused_at_wall: i64,
    started_at: i64,
    /// `soundFrom`: where on the clock the sound began.
    pub sound_from: i64,
}

/// `SeminarRecorder.Change`: one card's copies in one section, before and after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// The card.
    pub card: CardId,
    /// The section.
    pub section: DeckSection,
    /// Before.
    pub before: i32,
    /// After.
    pub after: i32,
}

/// `SeminarRecorder.MANY`: more cards than this changed at once is one entry.
pub const MANY: usize = 3;

impl<'a> SeminarRecorder<'a> {
    /// `SeminarRecorder(id, deckId, deckName, deckPrint, now)`.
    #[must_use]
    pub fn new(id: &str, deck_id: &str, deck_name: &str, deck_print: &str, now: Box<dyn Fn() -> i64 + 'a>) -> Self {
        Self {
            id: id.to_string(),
            deck_id: deck_id.to_string(),
            deck_name: deck_name.to_string(),
            deck_print: deck_print.to_string(),
            now,
            clock: TakeClock::default(),
            log: SeminarLog::default(),
            pauses: Vec::new(),
            paused_at_wall: -1,
            started_at: 0,
            sound_from: 0,
        }
    }

    /// `running`.
    #[must_use]
    pub fn running(&self) -> bool {
        self.clock.running()
    }

    /// `paused`.
    #[must_use]
    pub fn paused(&self) -> bool {
        self.clock.paused()
    }

    /// `elapsed`.
    #[must_use]
    pub fn elapsed(&self) -> i64 {
        self.clock.elapsed((self.now)())
    }

    /// `start()`.
    pub fn start(&mut self) {
        if self.clock.started() {
            return;
        }
        self.started_at = (self.now)();
        self.clock.start((self.now)());
    }

    /// `pause()`.
    pub fn pause(&mut self) {
        if !self.clock.running() {
            return;
        }
        self.log.add(SeminarEvent::new(self.elapsed(), PAUSE, "Paused", &[]));
        self.clock.pause((self.now)());
        self.paused_at_wall = (self.now)();
    }

    /// `resume()`.
    pub fn resume(&mut self) {
        if !self.clock.paused() {
            return;
        }
        let at = self.elapsed();
        self.pauses.push(Pause { at, for_ms: (self.now)().wrapping_sub(self.paused_at_wall) });
        self.clock.resume((self.now)());
        self.log.add(SeminarEvent::new(at, RESUME, "Went on", &[]));
    }

    /// `add(kind, words, refs)`: stamped now; nothing while paused.
    pub fn add(&mut self, kind: &str, words: &str, refs: &[(&str, &str)]) {
        if self.clock.running() {
            self.log.add(SeminarEvent::new(self.elapsed(), kind, words, refs));
        }
    }

    /// `mark(words)`; Kotlin's `words` left out are "This matters".
    pub fn mark(&mut self, words: Option<&str>) {
        self.add(MARK, words.unwrap_or("This matters"), &[]);
    }

    /// `page(name)`.
    pub fn page(&mut self, name: &str) {
        self.add(PAGE, name, &[]);
    }

    /// `deck(before, after, name)`: each card whose copies changed in a section its own entry; a change of many at once, or
    /// of the order alone, one entry in the history's words.
    pub fn deck(&mut self, before: &Deck, after: &Deck, name: &dyn Fn(CardId) -> Option<String>) {
        if !self.clock.running() {
            return;
        }
        let changes = changes(before, after);
        if changes.is_empty() && before == after {
            return;
        }
        if changes.is_empty() || changes.len() > MANY {
            self.add(DECK_EDIT, &deck_history::describe(before, after, false, false, false, name), &[]);
            return;
        }
        for c in changes {
            let named = name(c.card).unwrap_or_else(|| c.card.0.to_string());
            let at = self.elapsed();
            self.log.deck_edit(at, c.card.0, &named, c.section.display_name(), c.before, c.after);
        }
    }

    /// `finish(speech)`: the seminar as it stands.
    #[must_use]
    pub fn finish(&self, speech: Vec<SpeechSegment>) -> Seminar {
        Seminar {
            version: VERSION,
            id: self.id.clone(),
            title: String::new(),
            deck: self.deck_id.clone(),
            deck_name: self.deck_name.clone(),
            deck_print: self.deck_print.clone(),
            started_at: self.started_at,
            duration_ms: self.elapsed(),
            pauses: self.pauses.clone(),
            events: self.log.events().to_vec(),
            speech,
            transcription: Transcription::default(),
            dropped: self.log.dropped(),
            sound_from: self.sound_from,
            unheard: Vec::new(),
        }
    }
}

/// `SeminarRecorder.changes(before, after)`: each card whose copies changed, a section at a time.
#[must_use]
pub fn changes(before: &Deck, after: &Deck) -> Vec<Change> {
    let mut out = Vec::new();
    for section in DeckSection::ENTRIES {
        let (b, a) = (before.section(section), after.section(section));
        let copies =
            |of: &[CardId], card: CardId| i32::try_from(of.iter().filter(|c| **c == card).count()).unwrap_or(i32::MAX);
        let mut met: Vec<CardId> = Vec::new();
        for card in b.iter().chain(a.iter()).copied() {
            if met.contains(&card) {
                continue;
            }
            met.push(card);
            let (x, y) = (copies(b, card), copies(a, card));
            if x != y {
                out.push(Change { card, section, before: x, after: y });
            }
        }
    }
    out
}
