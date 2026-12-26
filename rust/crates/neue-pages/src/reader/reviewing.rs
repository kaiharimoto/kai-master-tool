//! What a review of a guide writes (`GuideReview.kt`'s `markGuideReviewed`, `ReviewWrites.kt`), and which passages a view of it
//! shows (`ReviewCenter.kt`'s `reviewQueue`).

use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::report::book::book_notes::{self, BookNotes};
use neue_core::ai::report::book::guide_book::{self, Chapter};
use neue_core::ai::report::book::guide_review::{self, Against, ReviewItem};
use neue_core::ai::report::book::review_record::{ReviewRecord, ReviewStatus};
use neue_core::ai::report::reader_guide;
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::model::deck::Deck;

use super::shelf;
use crate::shell::App;

const UNVERIFIED: &str = "The saved review could not be verified.";

/// `markGuideReviewed`: one chapter checked against the deck of `print`. The words, the other chapters and what a newer build
/// keeps stay as they are; a deck check says nothing about teaching notes or roles.
///
/// # Errors
///
/// The chapter is not one to review, or changed since: in the words said to the person.
pub fn mark_reviewed(app: &App, deck: &str, chapter: &Chapter, print: &str) -> Result<(), String> {
    app.books.with(|| mark_reviewed_held(app, deck, chapter, print))
}

fn mark_reviewed_held(app: &App, deck: &str, chapter: &Chapter, print: &str) -> Result<(), String> {
    let unsaved = "Could not save the review.";
    if kotlin::is_blank(print) || !guide_book::kept(chapter) {
        return Err(unsaved.into());
    }
    let path = guide_book::path(deck);
    let raw = shelf::read(app, &path).ok_or("Reopen the guide and try again.")?;
    let book = guide_book::read(Some(&raw)).ok_or("This guide could not be read.")?.with_ids();
    let mut same = book.chapters.iter().enumerate().filter(|(_, c)| c.id == chapter.id);
    let found = same.next().filter(|_| same.next().is_none()).filter(|(_, c)| *c == chapter);
    let (index, _) = found.ok_or("This chapter changed. Check the latest text before marking it reviewed.")?;
    let Ok(Element::Object(mut fields)) = json::parse(&raw) else { return Err(unsaved.into()) };
    let Some(Element::Array(mut chapters)) = fields.get("chapters").cloned() else { return Err(unsaved.into()) };
    let Some(Element::Object(one)) = chapters.get_mut(index) else { return Err(unsaved.into()) };
    one.put("deckPrint", Element::string(print));
    fields.put("chapters", Element::Array(chapters));
    fields.put("updatedAt", Element::literal(shelf::now().max(book.updated_at.wrapping_add(1)).to_string()));
    let text = json::write_pretty(&Element::Object(fields)).map_err(|_| unsaved)?;
    let wanted = Chapter { deck_print: print.into(), ..chapter.clone() };
    let kept = guide_book::read(Some(&text)).map(|b| b.with_ids()).and_then(|b| b.chapters.get(index).cloned());
    if kept != Some(wanted) {
        return Err(unsaved.into());
    }
    shelf::write(app, &path, &text)
}

/// What a review's save changes.
pub enum Change<'a> {
    /// What the review covers.
    Scope(&'a str),
    /// A decision on the passage of this key.
    Decision(&'a str, ReviewRecord),
    /// A file of findings, as questions.
    Findings(&'a str),
}

/// The deck a review is made against: its print, and its cards where it is here.
#[derive(Clone, Copy)]
pub struct Checked<'a> {
    /// Its print.
    pub print: &'a str,
    /// Its cards.
    pub deck: Option<&'a Deck>,
}

/// `saveReviewChanges`: a change put into the marks' file as it is now, and how many decisions it made.
///
/// # Errors
///
/// It cannot be done without writing over something: in the words said to the person.
pub fn save(app: &App, id: &str, base: &BookNotes, with: Checked<'_>, change: &Change<'_>) -> Result<usize, String> {
    app.books.with(|| save_held(app, id, base, with, change))
}

fn save_held(app: &App, id: &str, base: &BookNotes, with: Checked<'_>, change: &Change<'_>) -> Result<usize, String> {
    let path = book_notes::path(id);
    let raw = shelf::read(app, &path);
    if raw.is_none() && shelf::there(app, &path) {
        return Err("Could not read the saved notes.".into());
    }
    let latest = book_notes::read(raw.as_deref());
    let whole = |e: &Element| !matches!(e, Element::Object(_) | Element::Array(_));
    if !latest.review_storage_readable() || latest.unread.iter().any(whole) {
        return Err("Unreadable notes. Check the recovered copies before editing.".into());
    }
    if latest.review_scope != base.review_scope {
        return Err("The review scope changed. Reopen the review.".into());
    }
    let original = shelf::read(app, &guide_book::path(id)).ok_or("The guide is unavailable.")?;
    let book = guide_book::read(Some(&original)).ok_or("The guide could not be read.")?;
    let mut next = latest.clone();
    if let Change::Scope(scope) = change {
        next.review_scope = kotlin::trim(scope).to_string();
    } else {
        let now = shelf::now();
        let hash = shelf::read(app, &ai_memory::path(MemoryKind::Guide, Some(id)));
        let hash = hash.filter(|text| !kotlin::is_blank(text)).map(|text| reader_guide::hash_of(&text));
        let against = Against { deck_print: with.print, deck: with.deck, teaching_hash: hash.as_deref(), now };
        let items = guide_review::scan(&book, &latest, against).map_err(|why| why.to_string())?;
        let updates = match change {
            Change::Findings(text) => guide_review::triage(text, &original, &items, &latest, now)?,
            Change::Decision(key, record) => vec![((*key).to_string(), record.clone())],
            Change::Scope(_) => Vec::new(),
        };
        for (key, record) in updates {
            if latest.unread_reviews.iter().any(|(k, _)| *k == key) || base.review(&key) != latest.review(&key) {
                return Err("This review changed on another device. Check the latest decision.".into());
            }
            let item = items.iter().rfind(|i| i.key == key).ok_or("The passage was removed. Reopen the review.")?;
            if let Some(problem) = guide_review::problem(item, &record, shelf::now()) {
                return Err(problem);
            }
            match next.reviews.iter_mut().find(|(k, _)| *k == key) {
                Some((_, was)) => *was = record,
                None => next.reviews.push((key, record)),
            }
        }
    }
    let out = book_notes::write(&next).map_err(|_| UNVERIFIED)?;
    if book_notes::read(Some(&out)) != next {
        return Err(UNVERIFIED.into());
    }
    shelf::write(app, &path, &out)?;
    Ok(next.reviews.iter().filter(|(key, record)| latest.review(key) != Some(record)).count())
}

/// `ReviewFilter`: which passages are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Those not decided.
    Open,
    /// Those with something found.
    Findings,
    /// The author's to answer.
    Author,
    /// Someone else's to check.
    External,
    /// Those with a decision.
    Saved,
    /// The release's own checks.
    Release,
    /// Every one.
    All,
}

impl Filter {
    /// Every one, by the word it is chosen by.
    pub const ALL: [(Filter, &'static str); 7] = [
        (Filter::Open, "Open"),
        (Filter::Findings, "Findings"),
        (Filter::Author, "Author"),
        (Filter::External, "External"),
        (Filter::Saved, "Decisions"),
        (Filter::Release, "Release"),
        (Filter::All, "All"),
    ];
}

/// What a decision is called.
pub fn label(status: ReviewStatus) -> &'static str {
    match status {
        ReviewStatus::Open => "Open",
        ReviewStatus::Author => "Author decision",
        ReviewStatus::External => "External review",
        ReviewStatus::Testing => "Still testing",
        ReviewStatus::Remove => "Remove",
        ReviewStatus::Verified => "Verified",
        ReviewStatus::Corrected => "Corrected",
    }
}

/// `reviewQueue`: the passages `filter` and `search` show, those to check first at the top.
pub fn queue<'a>(items: &'a [ReviewItem], notes: &BookNotes, filter: Filter, search: &str) -> Vec<&'a ReviewItem> {
    let query = kotlin::trim(search);
    let shown = |item: &&ReviewItem| {
        let record = notes.review(&item.key);
        let show = match filter {
            Filter::Open => !item.complete && !item.release,
            Filter::Findings => {
                !item.complete && !item.release && (record.is_some() || !kotlin::is_blank(&item.blocker))
            }
            Filter::Author => {
                let theirs = [ReviewStatus::Author, ReviewStatus::Testing, ReviewStatus::Remove];
                !item.release && theirs.contains(&item.status)
            }
            Filter::External => {
                !item.release && !item.complete && (item.status == ReviewStatus::External || item.needs_second)
            }
            Filter::Saved => record.is_some(),
            Filter::Release => item.release,
            Filter::All => true,
        };
        let signals = item.signals.join(" ");
        let (reason, evidence) = record.map_or(("", ""), |r| (&r.reason, &r.evidence));
        let words = [&item.text, &item.location, &item.key, &*signals, reason, evidence, label(item.status)];
        show && (query.is_empty() || words.iter().any(|said| kotlin::contains_ignore_case(said, query)))
    };
    let mut out: Vec<&ReviewItem> = items.iter().filter(shown).collect();
    if !matches!(filter, Filter::All | Filter::Release) {
        out.sort_by_key(|item| match item {
            item if item.stale => 0,
            item if !item.blocker.is_empty() => 1,
            item if notes.review(&item.key).is_some() => 2,
            _ => 3,
        });
    }
    out
}
