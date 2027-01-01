//! What a screen reader is told of that nobody has their keys on: Ai's answer as it lands, a move at the table, a card added.
//! Nothing of it is drawn, and nothing is kept while nobody listens.

use std::cell::{Cell, RefCell};

use neue_core::kotlin;
use neue_kit::reader::{Said, What};

use super::Shell;
use super::app::App;
use super::palette::Command;
use crate::builder::copies_said;

/// How long one stands on the page for the reader to find, in milliseconds.
const STANDS_MS: i64 = 4_000;
/// What is told apart from the page's own things by, each one more than the last.
const FIRST: u64 = 0x616c_6f75_6400_0000;

struct Told {
    id: u64,
    words: String,
    until: Option<i64>,
}

/// What was said of late, each a thing of its own: a reader says what comes, and the same words twice are two things.
#[derive(Default)]
pub struct Aloud {
    told: RefCell<Vec<Told>>,
    /// How many were said since the app began.
    count: Cell<u64>,
    /// The dialog open has turned to another step, and its words are to be said once they are laid out.
    turned: Cell<bool>,
    /// Whether one came or went since this was last asked.
    changed: Cell<bool>,
}

impl App {
    /// `words` said to the screen reader that listens, and to nobody else.
    pub fn says(&self, words: &str) {
        if !self.listened || kotlin::is_blank(words) {
            return;
        }
        let aloud = &self.aloud;
        aloud.changed.set(true);
        // All that is said in one go is one thing: a reader is told of several in no order (B1513).
        if let Some(last) = aloud.told.borrow_mut().last_mut().filter(|told| told.until.is_none()) {
            last.words = format!("{} {words}", last.words);
            return;
        }
        aloud.count.set(aloud.count.get() + 1);
        aloud.told.borrow_mut().push(Told { id: FIRST + aloud.count.get(), words: words.to_string(), until: None });
    }
}

impl App {
    /// The dialog open is at another step, under the same title: what stands there now is said once it is laid out.
    pub fn turned_a_step(&self) {
        if self.listened {
            self.aloud.turned.set(true);
            self.aloud.changed.set(true);
        }
    }
}

impl Shell {
    /// To whoever listens, the first of what the search or the palette has found, and how many there are, each time either is
    /// another: the keys are in the field, and are not taken from it to say so.
    pub(super) fn tells_found(&mut self, app: &App) {
        // What was found last stands till the pool is searched for what is written now, and is not what was found of it.
        if app.listened && app.palette.is_none() && !app.builder.has_found() {
            return;
        }
        let now = if app.listened { found(app) } else { None };
        // A card added is the same first card, though the deck holds one more of it.
        let is = now.as_ref().map(|(id, _, count)| (id.clone(), *count));
        if is == self.found {
            return;
        }
        self.found = is;
        if let Some((_, first, count)) = &now {
            match count {
                0 => app.says("No matches."),
                1 => app.says(first),
                _ => app.says(&format!("{first}, 1 of {count}")),
            }
        }
    }
}

/// The first of what is found of the words written in the palette or in the builder's search, by its name and as it is said, and
/// how many there are; none where nothing is
/// sought.
fn found(app: &App) -> Option<(String, String, usize)> {
    if let Some(open) = &app.palette {
        let sought = !kotlin::is_blank(open.field.text());
        let first = open.rows.first().map(Command::called).unwrap_or_default();
        return sought.then(|| (first.clone(), first, open.rows.len()));
    }
    let builder = &app.builder;
    if app.overlaid() || !builder.search_focused || kotlin::is_blank(&builder.query) {
        return None;
    }
    let (cards, count) = builder.results();
    let first = cards.first().map(|card| (card.name.clone(), copies_said(&card.name, builder.copies_in_deck(card))));
    let (name, said) = first.unwrap_or_default();
    Some((name, said, count))
}

impl Aloud {
    /// What the step just turned to says on `page`, from its heading on, once.
    pub fn reads_step(&self, page: &Said) -> Option<String> {
        if !self.turned.take() {
            return None;
        }
        let all = page.all();
        let dialog = all.into_iter().rfind(|said| said.what == What::Dialog)?.all();
        let from = dialog.iter().position(|said| said.what == What::Heading)?;
        let words = dialog[from..].iter().filter(|said| matches!(said.what, What::Heading | What::Words));
        let stopped = |words: &str| {
            let end = if words.ends_with(['.', '?', '!', ':']) { "" } else { "." };
            format!("{words}{end}")
        };
        let words: Vec<String> = words.filter(|said| !said.name.is_empty()).map(|said| stopped(&said.name)).collect();
        Some(words.join(" "))
    }

    /// What stands now, for the page's end.
    pub fn said(&self) -> Vec<Said> {
        let said = |told: &Told| Said { id: told.id, what: What::Note, name: told.words.clone(), ..Said::default() };
        self.told.borrow().iter().map(said).collect()
    }

    /// When the next one goes: at once for one just said, which is not given its time yet.
    pub(super) fn next(&self) -> Option<i64> {
        self.told.borrow().iter().map(|told| told.until.unwrap_or(i64::MIN)).min()
    }

    /// Time passed. Whether one came or went, of which the reader is to be told.
    pub(super) fn tick(&self, time: i64) -> bool {
        let mut told = self.told.borrow_mut();
        let had = told.len();
        told.retain_mut(|told| time < *told.until.get_or_insert(time + STANDS_MS));
        self.changed.take() || told.len() != had
    }
}
