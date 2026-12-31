//! What a trial wrote, put into the deck's own guide by the person's own tap, and taken out again by it (`Labs.keepDraft`,
//! `undoDraft`): the one thing of the lab's that writes outside its folder.

use std::sync::Arc;

use neue_core::ai::lab::lab_book::{self, Beside};
use neue_core::ai::lab::lab_log::{self, LabKept};
use neue_core::ai::lab::lab_start;
use neue_core::ai::lab::lab_trial::LabPaths;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
use neue_core::ai::report::book::{book_writer, guide_pages};
use neue_core::ai::report::reader_guide;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx;

use super::bench::Bench;
use super::files::Files;
use super::{Labs, names, run, stored, table};
use crate::reader::shelf;
use crate::shell::App;
use crate::study::halt::held;
use crate::tools;

/// The log's lines that a trial's chapter was kept in the guide, and undone.
const ADOPTED: &str = "kept";
const UNDONE: &str = "undone";

fn encoded(c: &Chapter) -> Result<String, String> {
    kotlinx::encode(c, &guide_book::JSON).map_err(|why| why.what)
}

fn is_titled(c: &Chapter, title: &str) -> bool {
    kotlin::equals_ignore_case(&c.title, title)
}

/// The chapter as the shipped tool takes one: without what the tool stamps, and on the one it replaces.
fn asked(chapter: &Chapter, had: Option<&Chapter>) -> Result<Object, String> {
    let words = json::parse(&encoded(chapter)?).map_err(|why| why.to_string())?;
    let Element::Object(words) = words else { return Err("The chapter could not be read.".into()) };
    let mut body = Object::default();
    for (key, value) in words.entries().filter(|(key, _)| !["id", "deckPrint", "notesHash"].contains(key)) {
        body.put(key, value.clone());
    }
    let mut input = Object::default();
    input.put("action", Element::string("write_chapter"));
    if let Some(had) = had {
        body.put("id", Element::string(had.id.clone()));
        input.put("base", Element::string(guide_pages::stamp(had).map_err(|why| why.what)?));
        // The person's Keep is of the chapter as they read it: what it has no more is meant to go.
        let drops = book_writer::lost(had, chapter).into_iter().map(|b| Element::string(b.id())).collect();
        input.put("drops", Element::Array(drops));
    }
    input.put("chapter", Element::Object(body));
    Ok(input)
}

/// `adoptable(trial, run)`.
pub(super) fn adoptable(files: &Files, trial: &str, run: &str) -> Vec<Chapter> {
    let (Some(snap), Some(book)) = (files.snapshot(trial), files.book(trial, run)) else { return Vec::new() };
    lab_start::added(guide_book::read(snap.book.as_deref()).as_ref(), &book)
}

impl Bench {
    /// The guide written, only while it is still `text`; whether it was. `first` is done before it under the same lock, and
    /// where that fails the guide is not touched; `failed` is told what `first` gave where the guide could not be written.
    fn writes_guide<T>(
        app: &mut App,
        (path, text): (&str, Option<&str>),
        book: &GuideBook,
        first: impl FnOnce() -> Result<T, String>,
        failed: impl FnOnce(T),
    ) -> Result<bool, String> {
        let written = guide_book::write(book).map_err(|why| why.what)?;
        let kept = app.books.with(|| {
            if tools::read_file(app, path).as_deref() != text {
                return Ok(false);
            }
            let done = first()?;
            tools::write_file(app, path, &written).inspect_err(|_| failed(done)).map(|()| true)
        })?;
        if kept {
            shelf::changed(app);
        }
        Ok(kept)
    }
}

impl Labs {
    /// `adoptable(trial, run)`: the chapters `run` wrote that its starting book did not have.
    #[must_use]
    pub fn adoptable(&self, trial: &str, run: &str) -> Vec<Chapter> {
        self.bench.as_ref().map(|b| adoptable(&b.files, trial, run)).unwrap_or_default()
    }

    /// `kept()`: the trials' chapters the person kept, and undid, in order.
    #[must_use]
    pub fn kept(&self) -> Vec<LabKept> {
        self.bench.as_ref().map(|b| b.files.kept()).unwrap_or_default()
    }

    /// `adopted(…)`: whether `title` of `run` stands kept in the guide.
    #[must_use]
    pub fn adopted(&self, trial: &str, run: &str, title: &str) -> bool {
        lab_log::standing(&self.kept(), trial, run, title).is_some()
    }

    /// `keepDraft(…)`: the person's Keep, a tap alone: chapter `chapter` of `run` into the deck's own guide, through the
    /// shipped tool's checks, its numbers proven by what the run itself worked out. A chapter the guide has is replaced only
    /// while it is still the one the run was handed; never on a deck changed since, never over a book this version cannot
    /// read.
    ///
    /// # Errors
    ///
    /// Why not.
    pub fn keep_draft(&self, app: &mut App, trial: &str, run: &str, chapter: &str) -> Result<(), String> {
        let bench = self.bench()?;
        let files = &bench.files;
        let plan = files.trial(trial).ok_or_else(|| format!("No trial {trial}."))?;
        let snap = files.snapshot(trial).ok_or_else(|| format!("Trial {trial} has no snapshot."))?;
        let written = files.book(trial, run).ok_or("This run's book is missing.")?;
        let start = guide_book::read(snap.book.as_deref());
        let added = lab_start::added(start.as_ref(), &written);
        let chapter = added.into_iter().find(|c| c.id == chapter).ok_or("That chapter is not one this run wrote.")?;
        let title = &chapter.title;
        if self.adopted(trial, run, title) {
            return Err(format!("\u{201c}{title}\u{201d} from this run is in your guide already."));
        }
        let (deck, name) = stored(app, &plan.deck_id).ok_or("The deck is gone.")?;
        let cards = Arc::clone(&app.builder.cards);
        if run::print(&cards, &deck) != plan.deck_print {
            return Err("The deck changed since this trial: its numbers were worked out on the old list. A new trial on the deck as it is writes one you can keep.".into());
        }
        let path = guide_book::path(&plan.deck_id);
        let text = tools::known_file(app, &path)?;
        let real = match &text {
            None => GuideBook::new(&name),
            Some(text) => guide_book::read(Some(text))
                .ok_or("Your guide book cannot be read by this version: nothing is written over it.")?,
        };
        let had = real.chapters.iter().find(|c| c.written() && is_titled(c, title));
        let handed = start.as_ref().and_then(|s| s.chapters.iter().find(|c| is_titled(c, title)));
        if let Some(had) = had.filter(|had| handed != Some(*had)) {
            let title = &had.title;
            return Err(format!(
                "Your chapter \u{201c}{title}\u{201d} changed since this trial was made: nothing is written over it."
            ));
        }
        let notes = tools::read_file(app, &ai_memory::path(MemoryKind::Guide, Some(&plan.deck_id)));
        let hash = reader_guide::hash_of(&notes.unwrap_or_default());
        *held(&bench.table) = table(app);
        let dir = format!("{}/runs/{run}", LabPaths::trial(trial));
        // What the run itself worked out is what proves the chapter's numbers, as it proved them in the run.
        let turns = files.turns(&dir);
        let entries = files.read(&format!("{dir}/notes.md")).map(|n| ai_memory::parse(&n).entries).unwrap_or_default();
        let input = asked(&chapter, had)?;
        let lists = (names(&cards, &deck.main), names(&cards, &deck.extra));
        let now = bench.now();
        let result = bench.context((&lists.0, &lists.1), &plan.deck_print, &hash, now, |ctx| {
            let beside = Beside { transcript: &turns, notes: &entries, app_facts: &[] };
            let p = lab_book::proofs(&written, ctx, beside);
            let proofs =
                Proofs { sources: &p.sources, calculated: &p.calculated, heard: &p.heard, ..Proofs::default() };
            reader_guide_tool::run(&real, &input, ctx, &proofs)
        });
        let result = result.map_err(|why| why.what)?;
        if !result.ok {
            return Err(result.message);
        }
        let landed = result.book.chapters.iter().find(|c| c.written() && is_titled(c, title));
        let landed = landed.ok_or("The chapter did not land in the book: nothing is written.")?.clone();
        let line = LabKept {
            trial: trial.into(),
            run: run.into(),
            title: title.clone(),
            chapter_id: landed.id.clone(),
            before: had.map(encoded).transpose()?,
            after: encoded(&landed)?,
            at: now,
            undone: 0,
        };
        let undone = lab_log::line(&LabKept { undone: now, ..line.clone() }).map_err(|why| why.what)?;
        let line = lab_log::line(&line).map_err(|why| why.what)?;
        let book = GuideBook { notes_hash: hash, ..result.book };
        // What the guide said before is written down first (B731): it is never changed with no way back.
        let failed = |before| {
            if files.adds_kept(&undone).is_err() {
                files.unkept(before);
            }
        };
        let wrote = Bench::writes_guide(app, (&path, text.as_deref()), &book, || files.adds_kept(&line), failed);
        if !wrote.map_err(|why| format!("It could not be written, and your guide is as it was: {why}"))? {
            return Err("Your guide changed just now: nothing was written. Try again.".into());
        }
        bench.log(ADOPTED, trial, run, title);
        Ok(())
    }

    /// `undoDraft(…)`: the person's Undo of a Keep: the chapter put back as it was, or taken out when the Keep added it, only
    /// while it is still exactly as kept.
    ///
    /// # Errors
    ///
    /// Why not.
    pub fn undo_draft(&self, app: &mut App, trial: &str, run: &str, title: &str) -> Result<(), String> {
        let bench = self.bench()?;
        let plan = bench.files.trial(trial).ok_or_else(|| format!("No trial {trial}."))?;
        let kept = bench.files.kept();
        let k = lab_log::standing(&kept, trial, run, title).ok_or("Nothing of this run is kept to undo.")?;
        let path = guide_book::path(&plan.deck_id);
        let text = tools::read_file(app, &path).ok_or("Your guide book is gone.")?;
        let mut book = guide_book::read(Some(&text))
            .ok_or("Your guide book cannot be read by this version: nothing is changed.")?;
        let line = lab_log::line(&LabKept { undone: bench.now(), ..k.clone() }).map_err(|why| why.what)?;
        let writes_down = || {
            bench.files.adds_kept(&line).map(drop).map_err(|why| {
                format!("Your guide is as it was before Keep, but that could not be written down here: {why}")
            })
        };
        let at = book.chapters.iter().position(|c| c.id == k.chapter_id);
        // The guide says already what it said before Keep (the app closed between the two writes, or an Undo was not written
        // down): only the line is owed, or neither Keep nor Undo could ever be pressed again (B731).
        if at.map(|at| encoded(&book.chapters[at])).transpose()? == k.before {
            writes_down()?;
            bench.log(UNDONE, trial, run, title);
            return Ok(());
        }
        let at = at.ok_or_else(|| format!("\u{201c}{title}\u{201d} is no longer in your guide."))?;
        if encoded(&book.chapters[at])? != k.after {
            return Err(format!(
                "You changed \u{201c}{title}\u{201d} since you kept it: Undo would lose that, so nothing is changed."
            ));
        }
        match &k.before {
            Some(before) => {
                book.chapters[at] = kotlinx::decode(before, &guide_book::JSON)
                    .map_err(|_| "The chapter as it was cannot be read: nothing is changed.")?;
            }
            None => {
                book.chapters.remove(at);
            }
        }
        let wrote = Bench::writes_guide(app, (&path, Some(&text)), &book, || Ok(()), |()| ());
        if !wrote.map_err(|why| format!("It could not be undone, and your guide is as it was: {why}"))? {
            return Err("Your guide changed just now: nothing was changed. Try again.".into());
        }
        // After the guide: an Undo written down that did not happen would leave nothing to undo by.
        writes_down()?;
        bench.log(UNDONE, trial, run, title);
        Ok(())
    }
}
