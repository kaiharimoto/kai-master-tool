//! Ai's reading of a deck as it is kept, every line of it the person's to change, and the results written into the deck's
//! guide with their proofs (`shootout/ShootoutReading.kt`).

use neue_core::ai::evidence::ledger;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind};
use neue_core::ai::memory::memory_review;
use neue_core::shootout::bench::shootout_write_up::{self, About, WriteUpEntry};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::store::shootout_priors::{self, BY_PERSON, MOST_STEPS, RoleLean, ShootoutPriors};
use neue_profile::DataRoot;

use super::{Shootouts, text, to_change, worker};
use crate::shell::{App, Note};

/// The reading kept for a deck and its target; none where there is none.
pub(super) fn read(app: &App, deck: &str, opponent: Option<&str>) -> Option<ShootoutPriors> {
    shootout_priors::decode(text(app, &shootout_paths::priors(deck, opponent)).as_deref())
}

/// `AiFiles`' folder, the app's own.
fn ai(path: &str) -> String {
    format!("ai/{path}")
}

/// A file made what it was: gone, where it was not there. Why it could not be, in words.
fn put_back(root: &DataRoot, path: &str, was: Option<&str>) -> Option<String> {
    match was {
        Some(text) => worker::write(root, path, text),
        // One that is not there already is as it was.
        None if root.is_none(path) => None,
        None => root.remove_file(path).err().map(|why| why.to_string()),
    }
}

impl Shootouts {
    /// A role's lean stepped to `step`, on.
    pub fn set_step(&mut self, app: &mut App, role: &str, step: i32) {
        let step = step.clamp(-MOST_STEPS, MOST_STEPS);
        self.edit(app, |p| match p.leans.iter_mut().find(|l| l.role == role) {
            Some(lean) => (lean.step, lean.on) = (step, true),
            None => p.leans.push(RoleLean { role: role.to_string(), step, why: String::new(), on: true }),
        });
    }

    /// A role's lean turned off, or back on.
    pub fn toggle_lean(&mut self, app: &mut App, role: &str) {
        self.edit(app, |p| p.leans.iter_mut().filter(|l| l.role == role).for_each(|l| l.on = !l.on));
    }

    /// A pair turned off, or back on.
    pub fn toggle_pair(&mut self, app: &mut App, pair: (i32, i32)) {
        self.edit(app, |p| p.pairs.iter_mut().filter(|x| (x.a, x.b) == pair).for_each(|x| x.on = !x.on));
    }

    fn edit(&mut self, app: &mut App, change: impl FnOnce(&mut ShootoutPriors)) {
        let Some((deck, opponent)) = self.target() else { return };
        let mut next = self.priors.clone().unwrap_or_default();
        change(&mut next);
        next.by = BY_PERSON.to_string();
        if let (Some(root), Ok(text)) = (&app.folder, shootout_priors::encode(&next))
            && let Some(why) = worker::write(root, &shootout_paths::priors(&deck, opponent.as_deref()), &text)
        {
            app.failed(format!("The reading could not be written: {why}"));
        }
        // The bench is built again: the leans and the pairs are where the fit starts.
        self.prepare(app, self.deck_id.clone(), self.opponent_id.clone());
    }

    /// The reading put away: every role starts level again.
    pub fn clear_reading(&mut self, app: &mut App) {
        let Some((deck, opponent)) = self.target() else { return };
        if let Some(root) = &app.folder {
            let _ = root.remove_file(&shootout_paths::priors(&deck, opponent.as_deref()));
        }
        self.prepare(app, self.deck_id.clone(), self.opponent_id.clone());
    }

    /// Why the results cannot go into the guide now.
    pub fn write_up_problem(&self) -> Option<&'static str> {
        if self.target().is_none() {
            Some("Choose a saved deck: the guide is the deck's.")
        } else if self.results.is_none() {
            Some("Read the results first.")
        } else {
            None
        }
    }

    /// The lines the results would write, to keep or leave; none, and why, where nothing is called.
    pub fn write_up(&self, app: &mut App) -> Option<Vec<WriteUpEntry>> {
        let (results, stand) = (self.results.as_ref()?, self.stand.as_ref()?);
        let (deck, opponent) = self.target()?;
        let cards = &app.builder.cards;
        let name = |id: i32| {
            let card = cards.by_id(neue_core::model::card::CardId(id));
            card.map_or_else(|| format!("#{id}"), |card| card.name.clone())
        };
        let about = About {
            opponent: stand.opponent.as_deref(),
            name: &name,
            deck: &deck,
            opponent_deck: opponent.as_deref(),
            print: &stand.print,
            at: (self.clock)(),
        };
        let lines = shootout_write_up::entries(results, &about);
        if lines.is_empty() {
            app.note("Nothing is called yet: the guide is written from what the hands have called.");
            return None;
        }
        Some(lines)
    }

    /// `chosen` written into the deck's guide in the place of the lines this target wrote before, each with its proof in the
    /// ledger beside it; the note that says so puts both back as they were.
    pub fn keep_write_up(&self, app: &mut App, chosen: &[WriteUpEntry]) {
        let (Some((deck, _)), Some(root)) = (self.target(), app.folder.clone()) else { return };
        if chosen.is_empty() {
            return;
        }
        let guide_path = ai(&ai_memory::path(MemoryKind::Guide, Some(&deck)));
        let ledger_path = ai(&ledger::path(&deck));
        let unread = "The guide could not be read, so nothing is written over it.";
        let (Ok(guide), Ok(proofs)) = (to_change(app, &guide_path), to_change(app, &ledger_path)) else {
            return app.note(unread);
        };
        // Proofs that say nothing this version knows are as little an empty list.
        let Some(was) = ledger::read_or_none(proofs.as_deref()) else {
            return app.note(crate::tools::unknown(&ledger::path(&deck)));
        };
        let doc = guide
            .as_deref()
            .filter(|text| !neue_core::kotlin::is_blank(text))
            .map_or_else(|| MemoryDoc::blank(&ai_memory::title(MemoryKind::Guide, &self.deck_name)), ai_memory::parse);
        let mut next = doc;
        next.entries.retain(|entry| !shootout_write_up::is_ours(entry, self.opponent_name()));
        next.entries.extend(chosen.iter().map(|line| line.text.clone()));
        let now = (self.clock)();
        let mut proven = ledger::prune(&was, &next.entries);
        for line in chosen {
            proven = ledger::put(&proven, line.proven(now), None);
        }
        let written = (next.render(), ledger::write(&proven));
        let failed = match &written.1 {
            Ok(text) => {
                worker::write(&root, &guide_path, &written.0).or_else(|| worker::write(&root, &ledger_path, text))
            }
            Err(why) => Some(format!("{why}")),
        };
        if let Some(why) = failed {
            // Whatever was not written over is as it was already.
            let _ = put_back(&root, &guide_path, guide.as_deref());
            let _ = put_back(&root, &ledger_path, proofs.as_deref());
            return app.failed(format!("The guide could not be written: {why}"));
        }
        let n = chosen.len();
        let s = if n == 1 { "" } else { "s" };
        let words = format!("{n} line{s} written into the guide of {}, each with its proof.", self.deck_name);
        let undo = move |app: &mut App| {
            let back = |left: Option<&str>, proofs: Option<&str>| {
                put_back(&root, &guide_path, left).or_else(|| put_back(&root, &ledger_path, proofs))
            };
            let say = |app: &mut App, failed: Option<String>, done: &str| {
                app.note_ended(
                    failed.map_or_else(|| Ok(done.into()), |why| Err(format!("The guide could not be written: {why}"))),
                );
            };
            let (Ok(now), Ok(proven)) = (to_change(app, &guide_path), to_change(app, &ledger_path)) else {
                return app.failed("The guide could not be read, so nothing is written over it.");
            };
            if now.as_ref() == Some(&written.0) && proven.as_ref() == written.1.as_ref().ok() {
                return say(app, back(guide.as_deref(), proofs.as_deref()), "The guide is as it was.");
            }
            // Somebody has written in it since, and that stays: these lines alone go, and those they replaced come back (B1316).
            let of = |text: Option<&str>| vec![(guide_path.clone(), text.map(String::from))];
            let changes = memory_review::diff(&of(guide.as_deref()), &of(Some(&written.0)));
            let left =
                changes.first().map_or_else(|| now.clone(), |change| memory_review::revert(now.as_deref(), change));
            let Some(mut kept) = ledger::read_or_none(proven.as_deref()) else {
                return app.note(crate::tools::unknown(&ledger::path(&deck)));
            };
            let lost: Vec<_> = was.iter().filter(|p| kept.iter().all(|k| k.entry != p.entry)).cloned().collect();
            kept.extend(lost);
            let entries = left.as_deref().map(ai_memory::parse).unwrap_or_default().entries;
            let Ok(text) = ledger::write(&ledger::prune(&kept, &entries)) else { return };
            let done = "Those lines are out of the guide again. What was written in it since stays.";
            say(app, back(left.as_deref(), Some(&text)), done);
        };
        app.notes.say(Note::new(words).with("Undo", undo).lasting(10_000));
    }
}
