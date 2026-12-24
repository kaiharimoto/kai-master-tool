//! What a trial's thread works with: the lab's files, the cards, and the window, asked where only the window knows.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use neue_core::ai::lab::lab_log::{self, LabEvent};
use neue_core::ai::lab::lab_trial::LabPaths;
use neue_core::ai::report::book::book_writer::Context;
use neue_core::model::card::Card;
use neue_core::search::card_index::CardIndex;

use super::files::Files;
use crate::library::day;
use crate::shell::{App, Waker};
use crate::study::halt::{Halt, held};
use crate::study::ways::Ways;
use crate::tools::stats;

type Deed = Box<dyn FnOnce(&mut App) + Send>;

/// The way to the window (`withContext(Dispatchers.Main)`): what is asked is done as it ticks.
#[derive(Clone)]
pub(super) struct Main {
    asked: Arc<Mutex<VecDeque<Deed>>>,
    waker: Waker,
}

impl Main {
    pub fn new(waker: Waker) -> Self {
        Main { asked: Arc::default(), waker }
    }

    /// What `does` finds there; none when the work was stopped first.
    pub fn ask<R: Send + 'static>(&self, halt: &Halt, does: impl FnOnce(&mut App) -> R + Send + 'static) -> Option<R> {
        let (to, from) = channel();
        let ends = to.clone();
        let _ends = halt.also(Box::new(move || {
            let _ = ends.send(None);
        }));
        held(&self.asked).push_back(Box::new(move |app| {
            let _ = to.send(Some(does(app)));
        }));
        self.waker.wake();
        from.recv().ok().flatten()
    }

    pub fn next(&self) -> Option<Deed> {
        held(&self.asked).pop_front()
    }
}

/// What the lab reads of the app, taken as a trial begins.
#[derive(Clone, Default)]
pub(super) struct Table {
    pub cards: Arc<CardIndex>,
    /// How many copies of each card the rules in force allow.
    pub limits: Arc<HashMap<i32, usize>>,
    /// The app's version.
    pub version: String,
    /// How far this device's clock is ahead of UTC.
    pub zone: Option<fn(i64) -> i64>,
}

/// What it runs, and what it said last.
#[derive(Debug, Clone, Default)]
pub(super) struct Stands {
    pub running: Option<(String, String)>,
    pub said: String,
}

/// The lab's own hands, on any thread.
pub(super) struct Bench {
    pub ways: Arc<dyn Ways>,
    pub files: Files,
    pub main: Main,
    pub table: Mutex<Table>,
    pub stands: Mutex<Stands>,
}

impl Bench {
    pub fn now(&self) -> i64 {
        self.ways.now()
    }

    /// `today()`: this device's day.
    pub fn today(&self) -> String {
        let now = self.now();
        day(now + held(&self.table).zone.map_or(0, |zone| zone(now)))
    }

    /// `log(kind, trial, run, words)`.
    pub fn log(&self, kind: &str, trial: &str, run: &str, words: &str) {
        let event = LabEvent {
            at: self.now(),
            kind: kind.into(),
            trial: trial.into(),
            run: run.into(),
            words: words.into(),
        };
        if let Ok(line) = lab_log::line(&event) {
            // One that cannot be written is said all the same.
            let _ = self.files.append(LabPaths::LOG, &line);
        }
        let all = [kind, trial, run, words];
        let said: Vec<&str> = all.into_iter().filter(|s| !neue_core::kotlin::is_blank(s)).collect();
        held(&self.stands).said = said.join(" \u{b7} ");
    }

    pub fn text_of(&self, name: &str) -> Option<String> {
        held(&self.table).cards.by_name(name).map(|c| c.description.clone())
    }

    /// `labBookContext`: a chapter's context as the shipped tool makes it, for a run, a chapter kept and the measures alike.
    pub fn context<R>(
        &self,
        (main, extra): (&[String], &[String]),
        print: &str,
        notes_hash: &str,
        now: i64,
        does: impl FnOnce(&Context<'_>) -> R,
    ) -> R {
        let table = held(&self.table).clone();
        let limit = |card: &Card| table.limits.get(&card.id.0).copied().unwrap_or(3);
        let of = |name: &str| table.cards.by_name(name).map(|card| stats(card, limit(card)));
        let known = |name: &str| table.cards.by_name(name).map(|card| card.name.clone());
        does(&Context {
            known: &known,
            deck: Some(main),
            now,
            deck_print: print,
            notes_hash,
            extra: Some(extra),
            stats: &of,
            app_version: &table.version,
            review_deck: None,
        })
    }
}
