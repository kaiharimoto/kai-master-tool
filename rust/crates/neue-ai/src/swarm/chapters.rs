//! A chapter of the guide from its unit to the book ([`neue_core::ai::swarm::keep::chapter`]): what a unit is given to teach, the
//! gates on what it wrote, the advisor's brief, the Keep into the deck's own book under its lock, and out of it again. The
//! guide is the person's: a chapter that is theirs is held for them, and none is written over one that changed meanwhile.

use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::playbook::playbook_search::render;
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::report::book::guide_pages;
use neue_core::ai::report::book::{book_notes, book_suggestions};
use neue_core::ai::swarm::campaign::Campaign;
use neue_core::ai::swarm::keep::chapter::{self, Rests, Taught};
use neue_core::ai::swarm::keep::draft::{Draft, HELD, KEPT, READ, REFUSED, SITTING, UNDONE, WAITING};
use neue_core::ai::swarm::keep::keep_gates::{G7, G14, Refusal};
use neue_core::ai::swarm::keep::keep_journal::{JournalEntry, JournalOutcome};
use neue_core::ai::swarm::keep::keeper_verdict::Facts;
use neue_core::ai::swarm::keep::unit_job;
use neue_core::ai::swarm::rate::parts::{FIELD, GUIDE, MATCHUP, PLAN, Part, SIDING};
use neue_core::ai::swarm::rate::proved::Known;
use neue_core::ai::swarm::swarm_book::Step;
use neue_core::ai::swarm::swarm_paths;
use neue_core::ai::web::untrusted;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::judge::{claims, entry_of, refused};
use super::review::READS_CARDS;
use super::study::Cut;
use super::{HAND, Swarms, held};
use crate::remote::kept;

const NO_BOOK: &str = "the deck's guide book could not be read: the draft waits";
const NO_BRAIN: &str = "the deck's brain could not be read whole, so the gates cannot run: the draft waits";
pub(super) const NO_RULES: &str = "the deck's rules could not be read, so the gates cannot run: the draft waits";
const NO_MARKS: &str = "your suggestions or notes in this guide could not be read: the draft waits";
const NO_LIST: &str = "which chapters the study wrote could not be read: the draft waits";

/// What a chapter's unit is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teaches {
    /// The chapter's id.
    pub chapter: String,
    /// Its title, where it is new.
    pub title: String,
    /// The deck it is against, by its id; empty for the deck's own play.
    pub against: String,
    /// The entries it teaches, as they stand.
    pub rests: Vec<Rests>,
}

fn known(view: &BrainView) -> Known<'_> {
    Known { entries: &view.book.entries, states: &view.states }
}

/// What a draft of a chapter was written on.
fn rests_of(d: &Draft) -> Vec<Rests> {
    d.proofs.iter().filter_map(|p| Rests::of(p)).collect()
}

impl Swarms {
    /// The chapters the study wrote into a deck's guide.
    ///
    /// # Errors
    ///
    /// The list is there and does not read: every chapter could be the person's.
    pub(super) fn taught(&self, deck: &str) -> Result<Vec<Taught>, String> {
        chapter::read(kept(&*self.0.files, &swarm_paths::taught(deck))?.as_deref())
    }

    /// The deck's book; an empty one where there is none.
    fn book(&self, deck: &str) -> Option<GuideBook> {
        let text = kept(&*self.0.files, &guide_book::path(deck)).ok()?;
        if text.as_deref().is_none_or(kotlin::is_blank) {
            return Some(GuideBook::new(&self.0.home.deck_name(deck).unwrap_or_default()));
        }
        guide_book::read(text.as_deref())
    }

    /// The guide's chapters as parts: one for each subject that has something proven to teach, and the part it teaches.
    pub(super) fn chapters_of(&self, c: &Campaign, parts: &[Part]) -> Vec<(String, String)> {
        let Some(view) = self.brain(&c.deck) else { return Vec::new() };
        let mut out: Vec<(String, String)> = Vec::new();
        for p in parts.iter().filter(|p| p.kind != GUIDE) {
            let Some((id, _)) = chapter::of_part(p, "") else { continue };
            // How they play, the matchup and its siding are one chapter, which teaches the matchup.
            let first = out.iter().position(|(had, _)| *had == id);
            match first {
                Some(at) if p.kind == MATCHUP => out[at].1.clone_from(&p.id),
                Some(_) => {}
                None if chapter::entries(&known(&view), p).is_empty() => {}
                None => out.push((id, p.id.clone())),
            }
        }
        out
    }

    /// The chapters written in the deck's guide now, by their ids; none where it does not read.
    pub(super) fn written_chapters(&self, deck: &str) -> Vec<String> {
        let all = self.book(deck).map(|b| b.chapters).unwrap_or_default();
        all.into_iter().filter(Chapter::written).map(|c| c.id).collect()
    }

    /// What a chapter's part has to teach, and how much of it the study wrote as it stands, whether its chapter is still there or not:
    /// one the person took out is not written again.
    pub(super) fn teaching(view: &BrainView, taught: &[Taught], part: &Part, parts: &[Part]) -> (usize, usize) {
        let Some(of) = subject(part, parts) else { return (0, 0) };
        let all = chapter::entries(&known(view), of);
        (chapter::teaches(taught.iter().find(|t| t.chapter == part.target), &all), all.len())
    }

    /// What a unit on a chapter's `part` is given, and its brief; none where nothing is left to teach.
    pub(super) fn teaches(&self, c: &Campaign, part: &Part, parts: &[Part]) -> Option<(Teaches, String)> {
        let (view, of) = (self.brain(&c.deck)?, subject(part, parts)?);
        let entries = chapter::entries(&known(&view), of);
        if entries.is_empty() {
            return None;
        }
        let field = [FIELD, MATCHUP, SIDING].contains(&of.kind.as_str());
        let against = if field { of.target.clone() } else { String::new() };
        let name = if field { self.0.home.deck_name(&of.target).unwrap_or_default() } else { String::new() };
        let (id, title) = chapter::of_part(of, &name)?;
        let there = self.book(&c.deck)?.chapters.iter().any(|ch| ch.id == id && ch.written());
        let words: Vec<String> = entries.iter().map(|p| render(p, false)).collect();
        let job = if there {
            format!(
                "The chapter is in the guide as {id}. Read it with reader_guide read_chapter, and write it anew where it no longer says what is known."
            )
        } else {
            format!("Write it with reader_guide write_chapter: its id {id}, its title \u{201c}{title}\u{201d}.")
        };
        let brief = kotlin::trim_indent(&format!(
            "
            Write one chapter of this deck's guide, for the owner to read and play from: {title}.
            - It teaches the entries below and nothing else: each was run by the app or said by the owner. Say what to do, in the order a
              player does it, and why. Where something is not known, say so in a line; never fill it with a guess.
            - {job} You can write this chapter alone. Its numbers are those in the entries, or ones a tool computes here.
            - Name only cards that are in the deck or in the entries.
            - What you write is a draft: the advisor keeps or undoes it after the app's gates, and a chapter of the owner's own waits for them.
        "
        ));
        let brief = format!(
            "{brief}\n\n## What it teaches\n{}",
            untrusted::wrap("the deck's playbook as kept", &words.join("\n\n"))
        );
        Some((Teaches { chapter: id, title, against, rests: entries.iter().map(|p| Rests::on(p)).collect() }, brief))
    }

    /// The person's open suggestions and notes on a draft's chapter, as it stands: why it waits for them, none where there are none.
    ///
    /// # Errors
    ///
    /// The book or what they wrote beside it cannot be read.
    fn marked(&self, d: &Draft) -> Result<Option<String>, &'static str> {
        let read = |path: String| kept(&*self.0.files, &path).map_err(|_| NO_MARKS);
        let asked = book_suggestions::read(read(book_suggestions::path(&d.deck))?.as_deref());
        let notes = book_notes::read(read(book_notes::path(&d.deck))?.as_deref());
        let book = self.book(&d.deck).ok_or(NO_BOOK)?;
        Ok(d.ops.first().and_then(|op| chapter::marked(&op.id, &book, &asked, &notes)))
    }

    /// A chapter held for the person, and why.
    fn hold_chapter(&self, d: &Draft, why: String) -> Result<(), String> {
        let line = JournalEntry { reasons: vec![why], ..entry_of(d, JournalOutcome::Held) };
        self.settle(d, HELD, line)
    }

    /// The gates on a chapter, and why it waits for the person; none where something it is judged by cannot be read, and why.
    fn chapter_gates(&self, d: &Draft, stored: &Playbook) -> Result<(Vec<Refusal>, Option<String>), &'static str> {
        let mut view = self.brain(&d.deck).ok_or(NO_BRAIN)?;
        if view.book != *stored {
            view = self.brain(&d.deck).ok_or(NO_BRAIN)?;
        }
        let (book, taught) = (self.book(&d.deck).ok_or(NO_BOOK)?, self.taught(&d.deck).map_err(|_| NO_LIST)?);
        let deck = self.campaign(&d.campaign).map(|c| c.deck);
        let scope: Vec<String> = deck.map(|deck| chapter::store(&deck)).into_iter().collect();
        let (index, list) = (self.0.home.cards(), self.0.home.deck(&d.deck));
        let names: Vec<String> = list
            .iter()
            .flat_map(|l| l.main.iter().chain(&l.extra).chain(&l.side))
            .filter_map(|id| index.by_id(*id))
            .map(|c| kotlin::lowercase(&c.name))
            .collect();
        let mut refusals = chapter::judge(
            d,
            &chapter::Context {
                book: &book,
                playbook: &view.book,
                known: known(&view),
                rests: &rests_of(d),
                scope: &scope,
                in_deck: &|name| names.contains(&kotlin::lowercase(name)),
            },
        );
        // The deck's rules last, of what every other gate lets through: the person may have made one since the unit wrote.
        if refusals.is_empty()
            && let Some(op) = d.ops.first()
        {
            let broken = self.0.home.ruled(&d.deck, &chapter::claims(op)).ok_or(NO_RULES)?;
            let said = |(place, all): (String, Vec<String>)| all.into_iter().map(move |why| format!("{place}{why}"));
            refusals.extend(broken.into_iter().flat_map(said).map(|words| Refusal {
                gate: G14,
                words,
                op: Some(op.id.clone()),
            }));
        }
        let theirs = d.ops.first().and_then(|op| chapter::theirs(op, &taught));
        Ok((refusals, theirs.map_or_else(|| self.marked(d), |why| Ok(Some(why)))?))
    }

    /// A chapter judged: the gates, whose refusal is final; then the person, where it is theirs; else the advisor.
    pub(super) fn judge_chapter(&self, d: &Draft, stored: &Playbook, stop: &Stop) -> Result<String, Cut> {
        // Written into the book and not yet written down: settled as it was decided, and never written twice.
        if let Some(decided) = &d.decided
            && self.lands(d)
        {
            return Ok(self.chapter_kept(d, decided)?);
        }
        let (gates, theirs) = match self.chapter_gates(d, stored) {
            // Of one decided on, the rules are asked as it lands.
            Ok((mut gates, theirs)) => {
                gates.retain(|r| d.decided.is_none() || r.gate != G14);
                (gates, theirs)
            }
            Err(why) => return Ok(self.waits(d, WAITING, why, READ, d.decided.as_ref())?),
        };
        let base = entry_of(d, JournalOutcome::Refused);
        if let Some(first) = gates.first() {
            self.kept_with_the_rules(d, &gates);
            self.settle(d, REFUSED, refused(&gates, base))?;
            return Ok(format!("Refused by {first}"));
        }
        if let Some(decided) = &d.decided {
            return Ok(self.land_chapter(d, decided)?);
        }
        if let Some(why) = theirs {
            let said = format!("Held for you: {}.", why.trim_end_matches(": held for you"));
            self.hold_chapter(d, why)?;
            return Ok(said);
        }
        if let Some(said) = self.held_by_class(d, &base)? {
            return Ok(said);
        }
        self.ask_the_advisor(d, &self.chapter_brief(d, stored), base, stop)
    }

    fn chapter_brief(&self, d: &Draft, stored: &Playbook) -> (String, Facts) {
        let index = self.0.home.cards();
        let name = |id| index.by_id(id).map(|c| c.name.clone());
        let list = self.0.home.deck(&d.deck).map(|deck| unit_job::list(&deck, &name)).unwrap_or_default();
        chapter::brief(d, &rests_of(d), stored, &list)
    }

    /// Whether the chapter stands in the book as the draft would leave it.
    fn lands(&self, d: &Draft) -> bool {
        let after = d.ops.first().and_then(|op| chapter::chapter(Some(&op.after)));
        let Some((after, book)) = after.zip(self.book(&d.deck)) else { return false };
        let stamp = guide_pages::stamp(&after).ok();
        stamp.is_some() && book.chapters.iter().any(|c| c.id == after.id && guide_pages::stamp(c).ok() == stamp)
    }

    /// A chapter kept: into the book, only where it is still what the unit read, then into the list of what the study wrote.
    pub(super) fn land_chapter(&self, d: &Draft, decided: &JournalEntry) -> Result<String, String> {
        let waits = |why: &str| self.waits(d, WAITING, why, READ, Some(decided));
        if !self.on() {
            return waits("Heavy Swarm is off: the Keep lands when it is on again");
        }
        // Its answers are held to what Ai knows as it sits: neither the playbook nor the guide moves under it.
        if self.0.home.sitting(&d.deck) {
            return self.waits(
                d,
                WAITING,
                "the deck's exam is sitting: the Keep waits until it ends",
                SITTING,
                Some(decided),
            );
        }
        if held(&self.0.gone).contains(&d.deck) {
            return self.deck_went(d);
        }
        // A suggestion or a note made while the advisor was asked is seen here; the person's own Keep has seen them.
        if decided.reverses.is_none() {
            match self.marked(d) {
                Err(why) => return waits(why),
                Ok(Some(why)) => {
                    let said = format!("Held for you: {}.", why.trim_end_matches(": held for you"));
                    self.hold_chapter(d, why)?;
                    return Ok(said);
                }
                Ok(None) => {}
            }
        }
        if let Some(said) = self.held_by_a_rule(d, decided)? {
            return Ok(said);
        }
        let Some(op) = d.ops.first() else { return Ok("Nothing to keep.".to_string()) };
        let Some(after) = chapter::chapter(Some(&op.after)) else {
            return Ok("The chapter does not read.".to_string());
        };
        // Its decision is on the disk first: an app that ends between the book and the journal finds it, and settles it.
        self.save_draft(&Draft { state: WAITING.to_string(), decided: Some(decided.clone()), ..d.clone() })?;
        let moved = std::cell::Cell::new(false);
        let put = |book: GuideBook| {
            moved.set(chapter::moved(op, &book));
            if moved.get() { book } else { GuideBook { updated_at: self.now(), ..chapter::into(&book, &after) } }
        };
        let title = self.0.home.deck_name(&d.deck).unwrap_or_default();
        let step = self.write_book(&d.deck, &title, "a chapter of the guide", &put);
        if moved.get() {
            let why = "the chapter changed as it was being kept: the unit goes again".to_string();
            self.settle(d, REFUSED, super::land::refusal(decided, G7, why.clone()))?;
            return Ok(format!("Refused: {why}."));
        }
        match step {
            Step::Write(_) if self.lands(d) => self.chapter_kept(d, decided),
            Step::Unreadable(why) => waits(&format!("{why}: the Keep waits")),
            _ => waits("the guide book could not be written: the Keep waits"),
        }
    }

    /// The chapter is in the book: written down as the study's own, and the draft settled.
    fn chapter_kept(&self, d: &Draft, decided: &JournalEntry) -> Result<String, String> {
        let Some(after) = d.ops.first().and_then(|op| chapter::chapter(Some(&op.after))) else {
            return Ok("The chapter does not read.".to_string());
        };
        let stamp = guide_pages::stamp(&after).map_err(|why| why.what)?;
        let mut one = Taught { chapter: after.id.clone(), stamp, rests: rests_of(d), at: self.now(), theirs: false };
        self.list_taught(&d.deck, |all| {
            // Over the person's own it stays theirs. Listed before an end of the app, it stands as it was listed.
            let listed = all.iter().find(|t| t.chapter == one.chapter && t.stamp == one.stamp);
            let over = d.ops.first().is_some_and(|op| chapter::theirs(op, all).is_some());
            one.theirs = listed.map_or(over, |t| t.theirs);
            chapter::put(all, one.clone())
        })?;
        self.settle(d, KEPT, JournalEntry { outcome: JournalOutcome::Kept, ..decided.clone() })?;
        let who = if decided.reverses.is_some() { "Kept" } else { "Kept by the advisor" };
        Ok(format!("{who}: the chapter \u{201c}{}\u{201d}.", after.title))
    }

    fn list_taught(&self, deck: &str, change: impl FnOnce(&[Taught]) -> Vec<Taught>) -> Result<(), String> {
        let next = change(&self.taught(deck)?);
        let text = chapter::write(&next).map_err(|why| why.what)?;
        self.0.files.write(&swarm_paths::taught(deck), Some(&text))
    }

    /// The person takes a kept chapter back: out of the book, where nobody has gone on with it since.
    pub(super) fn undo_chapter(&self, d: &Draft) -> Result<(), String> {
        let op = d.ops.first().ok_or("the draft holds nothing")?;
        let why = std::cell::RefCell::new(None);
        let put = |book: GuideBook| match chapter::out_of(&book, op) {
            Ok(back) => GuideBook { updated_at: self.now(), ..back },
            Err(said) => {
                *why.borrow_mut() = Some(said);
                book
            }
        };
        let title = self.0.home.deck_name(&d.deck).unwrap_or_default();
        let step = self.write_book(&d.deck, &title, "a chapter taken back", &put);
        if let Some(why) = why.into_inner() {
            return Err(why);
        }
        match step {
            Step::Write(_) if !self.lands(d) => {}
            Step::Unreadable(why) => return Err(why.to_string()),
            _ => return Err("the guide book could not be written".to_string()),
        }
        // What stands there now is what stood there before: the study's own where it wrote that too.
        let was = chapter::chapter(op.before.as_deref()).and_then(|c| guide_pages::stamp(&c).ok());
        self.list_taught(&d.deck, |all| {
            let mut out = all.to_vec();
            out.retain(|t| t.chapter != op.id || was.as_ref() == Some(&t.stamp));
            out
        })
    }

    /// The person keeps a chapter that was held or undone: the gates run on today's stores, and their word lifts none but a rule of
    /// theirs, as it does of an entry. `theirs` says whether it is theirs, and not the operator's in their name.
    pub(super) fn chapter_by_hand(&self, d: &Draft, decided: &JournalEntry, theirs: bool) -> Result<String, String> {
        if self.no_cards() {
            return Ok(READS_CARDS.to_string());
        }
        let Some(stored) = self.stored(&d.deck) else { return Ok("The playbook cannot be read.".to_string()) };
        match self.chapter_gates(d, &stored) {
            Err(why) => Ok(format!("Not kept: {}.", why.split(": the draft").next().unwrap_or(why))),
            Ok((gates, _)) => match gates.first() {
                Some(_) if theirs && gates.iter().all(|r| r.gate == G14) => {
                    self.0.home.rules_outvoted(&d.deck, &claims(d));
                    self.land_chapter(d, decided)
                }
                Some(first) => Ok(format!("Not kept: {first} still refuses it, and your word does not lift a gate.")),
                None => self.land_chapter(d, decided),
            },
        }
    }

    /// Whether a chapter's draft is of a campaign: one begun by hand writes none.
    pub(super) fn is_chapter(d: &Draft) -> bool {
        chapter::is(d) && !d.campaign.starts_with(HAND) && d.state != UNDONE
    }
}

/// The part a chapter teaches, by the chapter's id: the matchup where it is against a deck, else the first of its kind.
fn subject<'a>(part: &Part, parts: &'a [Part]) -> Option<&'a Part> {
    let of = |p: &&Part| chapter::of_part(p, "").is_some_and(|(id, _)| id == part.target);
    let all = || parts.iter().filter(|p| p.kind != GUIDE).filter(of);
    all().find(|p| p.kind == MATCHUP || p.kind == PLAN).or_else(|| all().next())
}
