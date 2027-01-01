//! A deck's goals for the runs that work on them (`docs/IMPROVEMENTS.md` 127): what of it is proven now, read off the app's stores, and its
//! goal book, changed on the window's thread alone. What cannot be read is never taken for nothing: no goal is judged by it, and no book
//! is written over it.

use std::collections::BTreeMap;

use neue_core::ai::brain::brain_items::BrainItem;
use neue_core::ai::brain::sleep::sleep::BrainView;
use neue_core::ai::crew::crew_log;
use neue_core::ai::goal::asked::{self, AskedHere};
use neue_core::ai::goal::judge::{Held, Offered};
use neue_core::ai::goal::manager::{self, GoalRun, Look, Turn};
use neue_core::ai::goal::needs;
use neue_core::ai::goal::record::{self, CLAUDE, Goal, GoalBook, OPEN, PERSON, Piece};
use neue_core::ai::playbook::playbook::{Play, Playbook};
use neue_core::ai::report::book::guide_book;
use neue_core::ai::swarm::rate::parts;
use neue_core::ai::swarm::{progress_chapter, regional_view};
use neue_core::model::card::Card;
use neue_core::operator::goal_seat;
use neue_core::operator::operator_inbox::GOAL;

use crate::ai::crews::Wishes;
use crate::brain_work;
use crate::library::now;
use crate::operator;
use crate::shell::App;
use crate::tools::{brain, files, is_gone, learn, stored};
use crate::webs;

/// A deck's goal book; an empty one where none was kept yet.
///
/// # Errors
///
/// It is there and could not be read, or a newer version wrote it: in words.
pub fn book(app: &App, deck: &str) -> Result<GoalBook, String> {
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
    facts.extend(webs::in_use(app, &kept).matchups.iter().filter_map(|m| needs::siding(list, m, is_extra)));
    let (asked, held) = asked(app, deck);
    Some(Look { facts, offers: offers(web, deck), print: learn::deck_print(app, deck), asked, held, again })
}

fn offers(web: Vec<parts::WebDeck>, deck: &str) -> Vec<Offered> {
    needs::offers(&parts::derive(&parts::Inputs { web, ..parts::Inputs::new(deck) }))
}

/// The goals set on this device with no swarm begun.
fn set_here(app: &App) -> Result<AskedHere, String> {
    let text = files::known(app, asked::PATH)?;
    text.map_or_else(|| Ok(AskedHere::default()), |t| asked::read(&t).ok_or_else(|| files::unknown(asked::PATH)))
}

/// The person's word on the goal `id` of `deck`, whose proof is there: reached, or not yet. What it was and what it is now.
///
/// # Errors
///
/// It does not wait for them any more, or was not written: in words.
pub(crate) fn says(app: &mut App, deck: &str, id: &str, reached: bool) -> Result<(Goal, Goal), String> {
    let mut did = None;
    by_the_person(app, deck, |book, print| {
        let was = book.goals.get(id).filter(|g| g.state == record::MET);
        let was = was.ok_or("That goal does not wait for you any more.")?.clone();
        let next = if reached {
            record::reached_by(&was, PERSON, print, now())?
        } else {
            record::not_yet(&was, PERSON, now())?
        };
        let mut book = book.clone();
        book.goals.insert(id.to_string(), next.clone());
        did = Some((was, next));
        Ok(book)
    })?;
    did.ok_or_else(|| "That goal does not wait for you any more.".to_string())
}

/// What [`says`] came to taken back, as long as the goal stands as it left it.
///
/// # Errors
///
/// It changed since, or was not written: in words.
pub(crate) fn unsays(app: &mut App, deck: &str, id: &str, (was, is): (&Goal, &Goal)) -> Result<(), String> {
    by_the_person(app, deck, |book, _| {
        let stands = book.goals.get(id).filter(|g| *g == is);
        let stands = stands.ok_or("That goal changed since, and is left as it is.")?;
        let mut book = book.clone();
        let back = record::unsaid(stands, was, PERSON, now())?;
        book.goals.insert(id.to_string(), back);
        Ok(book)
    })
}

/// [`changed_at_the_desk`] by the person's own press, which Claude is told of where it is there.
fn by_the_person(
    app: &mut App,
    deck: &str,
    change: impl FnOnce(&GoalBook, &str) -> Result<GoalBook, String>,
) -> Result<(), String> {
    let was = book(app, deck)?;
    let next = changed_at_the_desk(app, deck, |book, _, print| change(book, print))?;
    told(app, deck, &was, &next);
    Ok(())
}

/// What is another in `next` than in `was` told to Claude, where it is there.
fn told(app: &App, deck: &str, was: &GoalBook, next: &GoalBook) {
    if let Some(claude) = operator::desk(app) {
        let name = learn::known_name(app, deck).unwrap_or_else(|| "a deck".to_string());
        claude.tells(GOAL, goal_seat::told(&name, was, next));
    }
}

/// What `change` makes of `deck`'s goals for whoever speaks at the desk, Claude or the person: it is given the book, the parts a proof may be asked of, and the deck's print. A
/// goal of Claude's that is open by it is one set on this device, in its words of now, so that a run here works on it.
///
/// # Errors
///
/// Why it was not done, in words: nothing was changed then.
pub fn changed_at_the_desk(
    app: &mut App,
    deck: &str,
    change: impl FnOnce(&GoalBook, &[String], &str) -> Result<GoalBook, String>,
) -> Result<GoalBook, String> {
    let was = book(app, deck)?;
    let parts = needs::parts_of(&offers(brain_work::web_of(app, deck), deck));
    let next = change(&was, &parts, &learn::deck_print(app, deck))?;
    let here = set_here(app)?;
    let own = next.goals.iter().filter(|(id, g)| g.by == CLAUDE && g.state == OPEN && was.goals.get(*id) != Some(g));
    let set = own.fold(here.clone(), |here, (id, g)| here.with(deck, id, &g.words));
    let measured = |id: &String| next.goals.get(id).map(|g| g.measured) != was.goals.get(id).map(|g| g.measured);
    let mut runs = runs_on(app, deck);
    let facts = if runs.iter().any(|(_, run)| measured(&run.goal)) {
        let look = look_here(app, deck);
        look.ok_or("What is proven of the deck cannot be read just now, so nothing was kept. Try again in a moment.")?
            .facts
    } else {
        Vec::new()
    };
    // Before the book: a run then counts less than it might, and never what was there.
    for (path, run) in &mut runs {
        let before = run.clone();
        if let Some(g) = next.goals.get(&run.first).filter(|g| g.by == CLAUDE && was.goals.get(&run.first) != Some(g)) {
            run.asked.clone_from(&g.words);
        }
        if measured(&run.goal) {
            *run = run.from_here(&facts);
        }
        for (id, g) in &next.goals {
            if let Some(was) = was.goals.get(id).filter(|was| *was != g) {
                *run = run.said_here(id, was, g, now());
            }
        }
        if *run != before {
            files::write(app, path, &manager::write(run))?;
        }
    }
    if set != here {
        // First: one said to be set here that is in no book sets nothing going.
        files::write(app, asked::PATH, &asked::write(&set))?;
    }
    keep(app, &next)?;
    Ok(next)
}

/// The deck `deck` was deleted: what was set for it here is nobody's to work on.
pub(crate) fn deck_gone(app: &App, deck: &str) {
    if let Ok(here) = set_here(app)
        && here.without(deck) != here
    {
        // One that stays names goals of a book that is gone.
        let _ = files::write(app, asked::PATH, &asked::write(&here.without(deck)));
    }
}

/// The goals of `deck` that were asked for on this device, each in the words of then, and as this device last left it: a swarm's own folder says
/// so, or what was set here with no swarm begun; no sync brings either.
fn asked(app: &App, deck: &str) -> (BTreeMap<String, String>, BTreeMap<String, Held>) {
    let (mut asked, mut held) = (BTreeMap::new(), BTreeMap::<String, Held>::new());
    for (_, run) in runs_on(app, deck).into_iter().filter(|(_, run)| !run.first.is_empty()) {
        asked.insert(run.first, run.asked);
        for (id, own) in run.held {
            if held.get(&id).is_none_or(|was| was.at < own.at) {
                held.insert(id, own);
            }
        }
    }
    asked.extend(set_here(app).unwrap_or_default().of(deck));
    (asked, held)
}

/// The swarms of this device that are about `deck`, each with where it keeps so.
fn runs_on(app: &App, deck: &str) -> Vec<(String, GoalRun)> {
    let Some(root) = &app.folder else { return Vec::new() };
    let runs = root.list(&format!("{}/{}", files::FOLDER, crew_log::FOLDER)).unwrap_or_default();
    let runs = runs.iter().filter_map(|run| {
        let path = manager::path(run);
        let run = manager::read(&files::read(app, &path)?)?;
        Some((path, run))
    });
    runs.filter(|(_, run)| run.deck == deck).collect()
}

/// The goals of `deck`, and those of them that were asked for on this device; none where they cannot be read, or the window closed.
#[must_use]
pub fn asked_here(window: &Wishes, deck: &str) -> Option<(GoalBook, BTreeMap<String, String>)> {
    let of = deck.to_string();
    window.does(move |app| Some((book(app, &of).ok()?, asked(app, &of).0)))?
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
        keep(app, &now).ok()?;
        told(app, &run.deck, &was, &now);
        Some((run, turn))
    })?
}
