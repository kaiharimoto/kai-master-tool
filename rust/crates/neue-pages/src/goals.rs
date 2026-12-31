//! A deck's goals for the runs that work on them (`docs/IMPROVEMENTS.md` 127): what of it is proven now, read off the app's stores, and its
//! goal book, changed on the window's thread alone. What cannot be read is never taken for nothing: no goal is judged by it, and no book
//! is written over it.

use std::collections::BTreeMap;

use neue_core::ai::brain::brain_items::BrainItem;
use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::crew::crew_log;
use neue_core::ai::goal::judge::Held;
use neue_core::ai::goal::manager::{self, GoalRun, Look, Turn};
use neue_core::ai::goal::needs;
use neue_core::ai::goal::record::{self, GoalBook, Piece};
use neue_core::ai::playbook::playbook::{Play, Playbook};
use neue_core::ai::report::book::guide_book;
use neue_core::ai::swarm::rate::parts;
use neue_core::ai::swarm::{progress_chapter, regional_view};
use neue_core::model::card::Card;

use crate::ai::crews::Wishes;
use crate::brain_work;
use crate::shell::App;
use crate::tools::{brain, files, is_gone, learn, stored};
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

/// What `deck` stands at: all that is proven of it, what it needs, its version, and the goals asked for here. None where a store of it cannot
/// be read, or the window closed.
#[must_use]
pub fn look(window: &Wishes, deck: &str) -> Option<Look> {
    let brain = brain_work::read(window, deck)?;
    let of = deck.to_string();
    let rest = window.does(move |app| written(app, &of))??;
    let book = brain.book.clone();
    let items = (brain.items)(&BrainView::new(brain.book));
    Some(whole(rest, &book, &items))
}

/// [`look`] on the window's own thread, for a tool's answer.
pub(crate) fn look_here(app: &mut App, deck: &str) -> Option<Look> {
    let brain = brain::read(app, deck)?;
    let items = brain.items(app);
    Some(whole(written(app, deck)?, &brain.book, &items))
}

/// All but the playbook's, and with it what its `items` say stands.
fn whole(rest: Look, book: &Playbook, items: &[BrainItem]) -> Look {
    let entry = |p: &Play| {
        let id = format!("p:{}", p.id);
        needs::entry(p, items.iter().find(|item| item.id == id)?.state)
    };
    let facts = rest.facts.into_iter().chain(book.entries.iter().filter_map(entry)).collect();
    Look { facts, ..rest }
}

/// The guide's chapters and the siding plans of `deck`, what it needs, its print, and the goals asked for on this device.
fn written(app: &mut App, deck: &str) -> Option<Look> {
    let kept = stored(app, deck).ok()??;
    let text = files::known(app, &guide_book::path(deck)).ok()?;
    let guide = match &text {
        Some(text) => guide_book::read(Some(text))?.chapters,
        None => Vec::new(),
    };
    let own = [regional_view::ID, progress_chapter::ID];
    let chapters = guide.iter().filter(|ch| !own.contains(&ch.id.as_str()) && !ch.sections.is_empty());
    let (mut facts, again) = needs::chapters(chapters);
    let web = brain_work::web_of(app, deck);
    let (cards, list) = (&app.builder.cards, webs::deck_of(app, &kept));
    let is_extra = |id| cards.by_id(id).map(Card::is_extra_deck);
    facts.extend(webs::siding_of(app, &kept).matchups.iter().filter_map(|m| needs::siding(list, m, is_extra)));
    let (asked, held) = asked(app, deck);
    let offers = needs::offers(&parts::derive(&parts::Inputs { web, ..parts::Inputs::new(deck) }));
    Some(Look { facts, offers, print: learn::deck_print(app, deck), asked, held, again })
}

/// The goals of `deck` that were asked for on this device, each in the words of then, and as this device last left it: a swarm's own folder says
/// so, which no sync brings.
fn asked(app: &App, deck: &str) -> (BTreeMap<String, String>, BTreeMap<String, Held>) {
    let (mut asked, mut held) = (BTreeMap::new(), BTreeMap::<String, Held>::new());
    let Some(root) = &app.folder else { return (asked, held) };
    let runs = root.list(&format!("{}/{}", files::FOLDER, crew_log::FOLDER)).unwrap_or_default();
    let runs = runs.iter().filter_map(|run| manager::read(&files::read(app, &manager::path(run))?));
    for run in runs.filter(|run| run.deck == deck && !run.first.is_empty()) {
        asked.insert(run.first, run.asked);
        for (id, own) in run.held {
            if held.get(&id).is_none_or(|was| was.at < own.at) {
                held.insert(id, own);
            }
        }
    }
    (asked, held)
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
