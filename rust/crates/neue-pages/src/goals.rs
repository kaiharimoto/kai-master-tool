//! A deck's goals for the runs that work on them (`docs/IMPROVEMENTS.md` 127): what of it is proven now, read off the app's stores, and its
//! goal book, changed on the window's thread alone. What cannot be read is never taken for nothing: no goal is judged by it, and no book
//! is written over it.

use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::goal::manager::{self, GoalRun, Look, Turn};
use neue_core::ai::goal::needs;
use neue_core::ai::goal::record::{self, GoalBook, Piece};
use neue_core::ai::playbook::playbook::Play;
use neue_core::ai::report::book::guide_book;
use neue_core::ai::swarm::rate::parts;
use neue_core::ai::swarm::{progress_chapter, regional_view};
use neue_core::model::card::Card;

use crate::ai::crews::Wishes;
use crate::brain_work;
use crate::shell::App;
use crate::tools::{files, is_gone, learn, stored};
use crate::webs;

/// A deck's goal book; an empty one where none was kept yet.
///
/// # Errors
///
/// It is there and could not be read, or a newer version wrote it: in words.
pub(crate) fn book(app: &App, deck: &str) -> Result<GoalBook, String> {
    let path = record::path(deck);
    let Some(text) = files::known(app, &path)? else { return Ok(GoalBook::new(deck)) };
    record::read(&text).ok_or_else(|| files::unknown(&path))
}

/// `book` kept.
///
/// # Errors
///
/// It could not be, or its deck is in the library no more.
pub(crate) fn keep(app: &App, book: &GoalBook) -> Result<(), String> {
    if is_gone(app, &book.deck_id) {
        return Err("That deck is not in the library any more, so nothing is kept for it.".to_string());
    }
    let text = record::write(book).map_err(|why| why.what)?;
    files::write(app, &record::path(&book.deck_id), &text)
}

/// What `deck` stands at: all that is proven of it, what it needs, and its version. None where a store of it cannot be read, or the window
/// closed.
#[must_use]
pub fn look(window: &Wishes, deck: &str) -> Option<Look> {
    let brain = brain_work::read(window, deck)?;
    let web = brain_work::web(window, deck);
    let of = deck.to_string();
    let (mut facts, print) = window.does(move |app| written(app, &of))??;
    let view = BrainView::new(brain.book);
    let states = (brain.items)(&view);
    let entry = |p: &Play| {
        let id = format!("p:{}", p.id);
        needs::entry(p, states.iter().find(|item| item.id == id)?.state)
    };
    facts.extend(view.book.entries.iter().filter_map(entry));
    let offers = needs::offers(&parts::derive(&parts::Inputs { web, ..parts::Inputs::new(deck) }));
    Some(Look { facts, offers, print })
}

/// The guide's chapters and the siding plans of `deck`, and its print.
fn written(app: &App, deck: &str) -> Option<(Vec<manager::Fact>, String)> {
    let kept = stored(app, deck).ok()??;
    let text = files::known(app, &guide_book::path(deck)).ok()?;
    let guide = match &text {
        Some(text) => guide_book::read(Some(text))?.chapters,
        None => Vec::new(),
    };
    let own = [regional_view::ID, progress_chapter::ID];
    let chapters = guide.iter().filter(|ch| !own.contains(&ch.id.as_str()) && !ch.sections.is_empty());
    let mut facts: Vec<manager::Fact> = chapters.map(|ch| needs::chapter(&ch.id, &ch.title)).collect();
    let (cards, list) = (&app.builder.cards, webs::deck_of(app, &kept));
    let is_extra = |id| cards.by_id(id).map(Card::is_extra_deck);
    facts.extend(webs::siding_of(app, &kept).matchups.iter().filter_map(|m| needs::siding(list, m, is_extra)));
    Some((facts, learn::deck_print(app, deck)))
}

/// A run on `deck` begun with what `by` asked for as its goal `id`; none where its goals or what is proven of it cannot be read, and the run
/// is then one without.
#[must_use]
pub fn begins(window: &Wishes, (deck, id): (&str, &str), by: (&str, &str), now: i64) -> Option<GoalRun> {
    let look = look(window, deck)?;
    let (of, id, who, words) = (deck.to_string(), id.to_string(), by.0.to_string(), by.1.to_string());
    window.does(move |app| {
        let was = book(app, &of).ok()?;
        let (now, run) = manager::begun(&was, &id, (&who, &words), &look, now);
        keep(app, &now).is_ok().then_some(run)
    })?
}

/// What came of a run's piece of work, written into its deck's book, and what the run does next. None as [`begins`] says.
#[must_use]
pub fn judges(window: &Wishes, run: &GoalRun, piece: &Piece, turns: (i32, bool)) -> Option<(GoalRun, Turn)> {
    let look = look(window, &run.deck)?;
    let (run, piece) = (run.clone(), piece.clone());
    window.does(move |app| {
        let was = book(app, &run.deck).ok()?;
        let (now, run, turn) = manager::after(&was, &run, &piece, &look, turns);
        keep(app, &now).is_ok().then_some((run, turn))
    })?
}
