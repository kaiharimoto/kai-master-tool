//! Building (`AiDeckTools`): a deck made, edited, grouped, saved, opened, imported, exported and deleted, and a change
//! proposed to the person instead of made.

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::evidence::evidence::{self, Source, Verdict};
use neue_core::ai::playbook::playbook;
use neue_core::ai::proposals::proposal_score;
use neue_core::ai::proposals::proposals::{self, Beside, Expect, KINDS, Proposal, ProposalBook, ProposalOp, SERIES};
use neue_core::ai::questions::tray::{Deed, State};
use neue_core::ai::questions::{asking, cards, telling};
use neue_core::ai::tool_spec;
use neue_core::ai::web::one_line;
use neue_core::deck::deck_dependents::{self, Combo, Play, StarterRow};
use neue_core::deck::deck_editor::{self, DeckEdit, RejectionReason};
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::duel::ai::combos::{self, ComboBook};
use neue_core::duel::matches::series::series_compare::{self, SeriesRun};
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_filter::CardFilter;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::Miniz;
use neue_profile::DataRoot;

use super::decks::{errors, filter_of, follow, open, print, section_of, stored, validation};
use super::{Answer, Desk, Group, Reply, files, units};
use crate::ai::AiState;
use crate::builder::BuilderState;
use crate::deck_files::{self, Format, Which};
use crate::edits::Hand;
use crate::library::{self, base36, now};
use crate::mapper::Mappers;
use crate::prep::Prep;
use crate::shell::{App, PageId};

/// The tools that build.
pub(super) struct Edits;

type Said = Result<Answer, String>;

impl Group for Edits {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let string = |key: &str| tool_spec::string(i, key);
        let strings = |key: &str| tool_spec::strings(i, key);
        // Every field a tool must have was asked for before it came here (`ToolArgs.problem`).
        let must = |key: &str| super::must(i, key);
        let said: Said = match name {
            "show_in_pool" => Ok(show_in_pool(desk.app, i)),
            "open_deck" => must("deck_id").and_then(|id| open_deck(desk.app, id)),
            "new_deck" => must("name").and_then(|name| {
                new_deck(desk.app, &one_line::joined(name), &strings("main"), &strings("extra"), &strings("side"))
            }),
            "edit_deck" => edit_deck(desk, &tool_spec::objects(i, "ops")),
            "set_groups" => {
                let replace = tool_spec::bool(i, "replace").unwrap_or(false);
                let show = tool_spec::bool(i, "show").unwrap_or(true);
                Ok(set_groups(desk.app, &tool_spec::objects(i, "groups"), replace, show))
            }
            "rename_deck" => must("name").map(|name| {
                let name = one_line::joined(name);
                let state = &mut desk.app.builder;
                if state.name != name {
                    state.name.clone_from(&name);
                    state.dirty = true;
                }
                Answer::ok(
                    format!("Renamed to \u{201c}{name}\u{201d}."),
                    format!("Renamed the deck \u{201c}{name}\u{201d}"),
                )
            }),
            "save_deck" => save(desk.app).map(|id| {
                Answer::ok(format!("Saved as {id}."), format!("Saved \u{201c}{}\u{201d}", desk.app.builder.named()))
            }),
            "undo" => {
                let steps = tool_spec::int(i, "steps").unwrap_or(1);
                let of = |name| tool_spec::bool(i, name) == Some(true);
                Ok(undo(desk, steps, of("redo"), of("all")))
            }
            "import_deck" => must("text")
                .and_then(|text| import_deck(desk.app, text, string("name").map(one_line::joined).as_deref())),
            "export_deck" => must("format").map(|format| export_deck(desk.app, format)),
            "delete_deck" => must("deck_id").and_then(|id| delete_deck(desk, id)),
            "deck_propose" => deck_propose(desk, i),
            "proposals_scored" => Ok(proposals_scored(desk.app)),
            _ => return None,
        };
        Some(said.into())
    }
}

/// The deck on the builder saved, quietly. Its id.
fn save(app: &mut App) -> Result<String, String> {
    if let Some(why) = library::held_for_a_backup(app) {
        return Err(format!("{why}. Nothing was saved: try save_deck again then."));
    }
    library::save_builder(app).map_err(|why| {
        format!("Saving the deck did not finish: {why}. Nothing may have been saved; try save_deck again.")
    })?;
    library::reread(app);
    follow(app);
    app.builder.deck_id.clone().ok_or_else(|| "the deck has no id".to_string())
}

/// What is on the builder and not kept, kept before another deck takes its place.
fn keep_open(app: &mut App) -> Result<(), String> {
    let owed = app.builder.dirty;
    if !library::keep_standing(app) {
        let waits = library::held_for_a_backup(app);
        let waits = waits.map(|why| format!("{why}. Nothing was put in its place: try again then."));
        return Err(waits.unwrap_or_else(|| NOT_KEPT.into()));
    }
    if owed {
        library::reread(app);
        follow(app);
    }
    Ok(())
}

/// What Ai is told when the open deck could not be saved, so its new one was not put in its place.
const NOT_KEPT: &str = "The deck open on the builder has changes that could not be saved, so nothing was put in its place. Tell the person.";

fn show_in_pool(app: &mut App, i: &Object) -> Answer {
    app.go(PageId::Builder, None);
    if !app.settings().pool_visible {
        app.update_settings(|s| s.pool_visible = true);
    }
    app.builder.bring_pool();
    if tool_spec::bool(i, "clear") == Some(true) {
        app.builder.query = String::new();
        app.builder.set_filter(CardFilter::NONE);
        return Answer::ok("The pool shows every card.", "Cleared the pool's search");
    }
    let query = tool_spec::string(i, "query");
    // The list on show and the order it is in are the person's; the rules in force are asked for as the pool is searched.
    let now = app.builder.filter.clone();
    let filter = CardFilter { only_ids: now.only_ids.clone(), sort: now.sort, ..filter_of(&app.builder, i) };
    app.builder.query = query.unwrap_or_default().to_string();
    app.builder.set_filter(filter);
    let of = query.map(|q| format!(" for \u{201c}{q}\u{201d}")).unwrap_or_default();
    Answer::ok("The pool shows the search.", format!("Searched the pool{of}"))
}

fn open_deck(app: &mut App, id: &str) -> Said {
    let Some(s) = stored(app, id)? else {
        return Ok(Answer::fail(format!("No deck {id}. list_decks shows the ids.")));
    };
    library::open_kept(app, id);
    follow(app);
    let (name, state) = (&s.entry.named(), &app.builder);
    // Said as it is: "Opened" only once it is.
    if state.deck_id.as_deref() != Some(id) || state.named() != *name {
        return Ok(Answer::fail(format!(
            "\u{201c}{name}\u{201d} did not open in time: the builder still shows \u{201c}{}\u{201d}. app_state says what is open.",
            state.named()
        )));
    }
    let said = format!("Opened \u{201c}{name}\u{201d}");
    Ok(Answer::ok(format!("{said}."), said))
}

/// `why`: why an edit was refused, to Ai.
fn why(state: &BuilderState, reason: RejectionReason, card: &Card) -> String {
    let name = &card.name;
    match reason {
        RejectionReason::SectionFull => "that section is full".into(),
        RejectionReason::CopyLimit => {
            let rules = state.rules();
            format!("{name} is at its limit ({} in {})", rules.copy_limit(card), rules.short(None))
        }
        RejectionReason::WrongSection if card.is_extra_deck() => format!("{name} belongs in the extra deck"),
        RejectionReason::WrongSection => format!("{name} cannot go in the extra deck"),
        RejectionReason::NotPlayable => format!("{name} cannot be put in a deck"),
        RejectionReason::NotPresent => format!("{name} is not there"),
    }
}

fn unknown(text: &str, suggestions: &[String]) -> String {
    let close = if suggestions.is_empty() {
        String::new()
    } else {
        format!(" (closest: {})", suggestions.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(", "))
    };
    format!("No card \u{201c}{text}\u{201d}{close}.")
}

fn add(state: &BuilderState, deck: &Deck, card: &Card, section: DeckSection) -> DeckEdit {
    let rules = state.rules();
    deck_editor::add(deck, card, section, state.format, Some(rules.ban_source().as_ref()))
}

/// `fill`: cards added to a deck from words, into their sections; what did not go in is noted.
fn fill(state: &BuilderState, mut deck: Deck, words: &[String], side: bool, notes: &mut Vec<String>) -> Deck {
    for w in words {
        match card_words::resolve(w, &state.cards) {
            Resolved::Found { card, count, guessed, .. } => {
                if guessed {
                    notes.push(format!("Read \u{201c}{}\u{201d} as {}.", card_words::split(w).text, card.name));
                }
                let target = if side { DeckSection::Side } else { card.required_section() };
                for _ in 0..count.clamp(1, 3) {
                    match add(state, &deck, card, target) {
                        DeckEdit::Applied(next) => deck = next,
                        DeckEdit::Rejected(reason, _) => {
                            notes.push(format!("Left out a copy of {}: {}.", card.name, why(state, reason, card)));
                        }
                    }
                }
            }
            Resolved::Unknown { text, suggestions } => notes.push(unknown(&text, &suggestions)),
        }
    }
    deck
}

fn noted(notes: &[String]) -> String {
    if notes.is_empty() { String::new() } else { format!("\n{}", notes.join("\n")) }
}

fn sizes(deck: &Deck) -> String {
    format!("main {}, extra {}, side {}", deck.main.len(), deck.extra.len(), deck.side.len())
}

fn new_deck(app: &mut App, name: &str, main: &[String], extra: &[String], side: &[String]) -> Said {
    if app.builder.cards.size() == 0 {
        return Ok(Answer::fail("The card pool has not loaded yet."));
    }
    let mut notes = Vec::new();
    let mut deck = Deck::default();
    for (words, side) in [(main, false), (extra, false), (side, true)] {
        deck = fill(&app.builder, deck, words, side, &mut notes);
    }
    keep_open(app)?;
    app.builder.adopt(deck.clone(), name, None);
    app.go(PageId::Builder, None);
    let id = save(app)?;
    let state = &app.builder;
    let v = validation(state, &deck);
    let legal = if v.is_legal() {
        format!("legal in {}.", state.rules().words())
    } else {
        format!("not legal yet: {}.", errors(&v).join("; "))
    };
    let content = format!("Made \u{201c}{name}\u{201d} (id {id}): {}; {legal}{}", sizes(&deck), noted(&notes));
    let counts = format!("{}/{}/{}", deck.main.len(), deck.extra.len(), deck.side.len());
    Ok(Answer::ok(content, format!("Built \u{201c}{name}\u{201d} \u{2014} {counts}")))
}

/// `Applied`: the deck after some ops, what was done and what could not be.
struct Applied {
    deck: Deck,
    done: Vec<String>,
    problems: Vec<String>,
}

fn copies(deck: &Deck, section: DeckSection, id: CardId) -> usize {
    deck.section(section).iter().filter(|c| **c == id).count()
}

/// `applyOps`: ops as `edit_deck` reads them, in order.
///
/// Broken down, as Kotlin's is, on a move of a card that stands nowhere to be moved from.
fn apply_ops(state: &BuilderState, base: &Deck, ops: &[&Object]) -> Result<Applied, String> {
    let mut out = Applied { deck: base.clone(), done: Vec::new(), problems: Vec::new() };
    for op in ops {
        apply(state, &mut out, op)?;
    }
    Ok(out)
}

fn apply(state: &BuilderState, out: &mut Applied, op: &Object) -> Result<(), String> {
    let string = |key: &str| tool_spec::string(op, key);
    let Some((kind, word)) = string("op").zip(string("card")) else {
        out.problems.push("An op needs op and card.".into());
        return Ok(());
    };
    let (card, written) = match card_words::resolve(word, &state.cards) {
        Resolved::Unknown { text, suggestions } => {
            out.problems.push(unknown(&text, &suggestions));
            return Ok(());
        }
        Resolved::Found { card, count, guessed, explicit } => {
            if guessed {
                out.problems.push(format!("Read \u{201c}{word}\u{201d} as {}.", card.name));
            }
            (card, explicit.then_some(count))
        }
    };
    let name = &card.name;
    let section = section_of(string("section"), card);
    let count = tool_spec::int(op, "count").or(written);
    let lower = |s: DeckSection| kotlin::lowercase(s.name());
    match kind {
        "add" => {
            let mut added = 0;
            for _ in 0..count.unwrap_or(1).clamp(1, 3) {
                match add(state, &out.deck, card, section) {
                    DeckEdit::Applied(next) => {
                        out.deck = next;
                        added += 1;
                    }
                    DeckEdit::Rejected(reason, _) => {
                        out.problems.push(format!("Could not add {name}: {}.", why(state, reason, card)));
                    }
                }
            }
            if added > 0 {
                out.done.push(format!("+{added} {name}"));
            }
        }
        "remove" => {
            let have = i32::try_from(copies(&out.deck, section, card.id)).unwrap_or(i32::MAX);
            let n = count.unwrap_or(have).min(have);
            if n == 0 {
                out.problems.push(format!("{name} is not in the {} deck.", lower(section)));
            }
            for _ in 0..n {
                if let DeckEdit::Applied(next) = deck_editor::remove(&out.deck, card.id, section) {
                    out.deck = next;
                }
            }
            if n > 0 {
                out.done.push(format!("\u{2212}{n} {name}"));
            }
        }
        "set" => {
            let rules = state.rules();
            let (to, source) = (count.unwrap_or(1).clamp(0, 3), rules.ban_source());
            match deck_editor::set_count(&out.deck, card, section, to, state.format, Some(source.as_ref())) {
                DeckEdit::Applied(next) => {
                    out.deck = next;
                    out.done.push(format!("{name} \u{d7}{}", copies(&out.deck, section, card.id)));
                }
                DeckEdit::Rejected(reason, _) => {
                    out.problems.push(format!("Could not set {name}: {}.", why(state, reason, card)));
                }
            }
        }
        "move" => {
            let Some(to) = string("to_section").map(|to| section_of(Some(to), card)) else {
                out.problems.push(format!("A move of {name} needs to_section."));
                return Ok(());
            };
            let held = |s: &DeckSection| *s != to && out.deck.section(*s).contains(&card.id);
            let from = string("section").map(|from| section_of(Some(from), card));
            // Kotlin's `first`, which throws when the card is nowhere else.
            let from = from.or_else(|| DeckSection::ENTRIES.into_iter().find(held));
            let from = from.ok_or("Collection contains no element matching the predicate.")?;
            let mut moved = 0;
            for _ in 0..count.unwrap_or(1).clamp(1, 3) {
                match deck_editor::move_copy(&out.deck, card, from, to) {
                    DeckEdit::Applied(next) => {
                        moved += i32::from(next != out.deck);
                        out.deck = next;
                    }
                    DeckEdit::Rejected(reason, _) => {
                        out.problems.push(format!("Could not move {name}: {}.", why(state, reason, card)));
                    }
                }
            }
            if moved > 0 {
                out.done.push(format!("{moved} {name} \u{2192} {}", lower(to)));
            }
        }
        kind => out.problems.push(format!("Unknown op {kind}.")),
    }
    Ok(())
}

fn first_three(done: &[String]) -> String {
    done.iter().take(3).map(String::as_str).collect::<Vec<_>>().join(", ")
}

/// Which deck it was, for Claude at the desk: it works beside the person, who may have opened another since Claude last looked. Ai works in the deck its
/// conversation is about, and is stopped where another came into view.
fn to_claude(desk: &Desk<'_>, word: &str) -> String {
    if desk.caller.operator.is_none() {
        return String::new();
    }
    let name = one_line::quoted(&desk.app.builder.named(), one_line::MAX);
    desk.app.builder.deck_id.as_ref().map_or_else(|| format!(" {word} {name}"), |id| format!(" {word} {name} ({id})"))
}

fn edit_deck(desk: &mut Desk<'_>, ops: &[&Object]) -> Said {
    if ops.is_empty() {
        return Ok(Answer::fail("No ops given."));
    }
    let before = desk.app.builder.deck.clone();
    let a = apply_ops(&desk.app.builder, &before, ops)?;
    // Claude at the desk: a change that takes back or does again what the person decided is theirs.
    let id = desk.app.builder.deck_id.clone();
    if let Some(why) = desk.law().and_then(|law| law.change(desk.app, id.as_deref(), (&before, &a.deck))) {
        return Ok(Answer::fail(why));
    }
    let (done, now) = (a.done, a.deck);
    if !done.is_empty() {
        let more = if done.len() > 3 { "\u{2026}" } else { "" };
        // Whose it was, as the person is told.
        let name = if desk.caller.operator.is_some() { "Claude".to_string() } else { desk.name() };
        let said = format!("{name}: {}{more}", first_three(&done));
        desk.app.builder.set_cards(now.clone(), &said);
    }
    desk.app.go(PageId::Builder, None);
    let broke = cut_breaks(desk.app, id.as_deref(), &before, &now);
    let mut content = if done.is_empty() {
        "Nothing changed.".to_string()
    } else {
        format!("Done{}: {}. Now {}.", to_claude(desk, "on"), done.join("; "), sizes(&now))
    };
    content += &noted(&a.problems);
    if !broke.is_empty() {
        content += &format!("\nWhat the cut breaks \u{2014} check these lines:\n{}", deck_dependents::report(&broke));
    }
    let summary = if done.is_empty() { "Changed nothing".into() } else { units(&done.join(", "), 140) };
    Ok(Answer { is_error: done.is_empty() && !a.problems.is_empty(), ..Answer::ok(content, summary) })
}

/// A card's last copy gone from a deck, and the boards its starters reach where the Mapper holds the deck: what is still to be read
/// is in the deck's files.
pub(crate) struct Cut {
    deck: String,
    gone: Vec<Card>,
    /// The names of other cards that hold one of theirs.
    longer: Vec<String>,
    starters: Vec<StarterRow>,
}

impl Cut {
    /// What the change from `before` to `after` took out of `deck`; none where every card is still in it.
    pub(crate) fn of(app: &App, deck: Option<&str>, before: &Deck, after: &Deck) -> Option<Cut> {
        let cards = &app.builder.cards;
        if cards.size() == 0 {
            return None;
        }
        let gone = deck_dependents::last_copies_gone(before, after, |id| cards.by_id(id));
        let deck = deck.filter(|_| !gone.is_empty())?;
        let mapped = app.held::<Mappers>().filter(|mapper| mapper.deck_id() == Some(deck));
        let rows = mapped.map(Mappers::starter_rows).unwrap_or_default();
        let starters = rows.iter().map(|r| StarterRow { cards: r.cards.clone(), ends: r.ends.clone() }).collect();
        let longer = deck_dependents::longer_names(&gone, cards.cards());
        Some(Cut { deck: deck.to_string(), gone, longer, starters })
    }

    /// What it breaks of the deck's lines: the combos and the playbook's lines that used a card of it, and the boards.
    pub(crate) fn breaks(&self, root: Option<&DataRoot>) -> Vec<deck_dependents::Of> {
        let said = |path: String| root.and_then(|root| files::said(root, &path));
        let book = said(format!("duel/{}", combos::path(&self.deck))).map(|text| ComboBook::decode(&text));
        let lines = book.map(|b| b.combos).unwrap_or_default().into_iter();
        let lines: Vec<Combo> = lines.map(|c| Combo { name: c.name, needs: c.needs, steps: c.steps }).collect();
        let text = said(format!("{}/{}", files::FOLDER, playbook::path(&self.deck)));
        let plays = playbook::read(text.as_deref(), &self.deck).map(|b| b.entries).unwrap_or_default().into_iter();
        let plays: Vec<Play> = plays
            .map(|p| Play {
                title: p.title,
                cards: p.cards,
                needs: p.needs,
                step_cards: p.steps.into_iter().map(|s| s.card).collect(),
            })
            .collect();
        deck_dependents::of(&self.gone, &self.longer, &lines, &plays, &self.starters)
    }
}

/// `cutBreaks`: what a change breaks of a deck's lines ([`Cut`]).
fn cut_breaks(app: &App, deck: Option<&str>, before: &Deck, after: &Deck) -> Vec<deck_dependents::Of> {
    Cut::of(app, deck, before, after).map(|cut| cut.breaks(app.folder.as_ref())).unwrap_or_default()
}

// ---- proposals -----------------------------------------------------------------------------------------------------

/// What a deck's file of proposals says: nothing where there is none, and none where it says nothing this version knows.
fn book(text: Option<&str>) -> Option<ProposalBook> {
    match text.filter(|t| !kotlin::is_blank(t)) {
        Some(text) => proposals::read_book(text),
        None => Some(proposals::decode(None)),
    }
}

/// `keepProposal`: kept, or put in place of the one with its id.
fn keep_proposal(app: &App, p: &Proposal) -> Result<(), String> {
    let path = proposals::path(&p.deck_id);
    let mut book = files::known_as(app, &path, book)?;
    book.deck_id.clone_from(&p.deck_id);
    let text = proposals::encode(&book.put(p.clone())).map_err(|why| why.what)?;
    files::write(app, &path, &text)
}

/// Every comparison played, by its id.
fn series(app: &App) -> Vec<SeriesRun> {
    let kept = crate::prep::files(app, &format!("duel/{}", series_compare::FOLDER));
    kept.iter().filter_map(|(_, text)| series_compare::decode(text)).collect()
}

/// A change's expectations, one measured by simulated matches read from its run and never from Ai's words; or why not. With
/// them, what the runs measured, as sources of the numbers.
fn expected(app: &App, i: &Object, deck: &str, prints: (&str, &str)) -> Result<(Vec<Expect>, Vec<Source>), String> {
    let mut runs: Option<Vec<SeriesRun>> = None;
    let (mut all, mut measured) = (Vec::new(), Vec::new());
    for e in tool_spec::objects(i, "expect") {
        let string = |key: &str| tool_spec::string(e, key);
        let kind = string("measured_by").filter(|k| KINDS.contains(k));
        if kind != Some(SERIES) {
            let number = |key: &str| tool_spec::double(e, key);
            all.push(Expect {
                metric: string("metric").unwrap_or_default().into(),
                before: number("before"),
                after: number("after"),
                low: number("low"),
                high: number("high"),
                unit: string("unit").unwrap_or("%").into(),
                kind: kind.map(String::from),
                run: None,
                n: None,
            });
            continue;
        }
        let run = string("run").ok_or("An expectation measured by simulated matches names its run (match_results).")?;
        let runs = runs.get_or_insert_with(|| series(app));
        let found = runs.iter().rev().find(|r| r.id == run);
        let found = found.ok_or_else(|| format!("No comparison {run}: match_results lists them."))?;
        if found.deck != deck {
            return Err(format!("Comparison {run} is of another deck."));
        }
        let Some(expect) = series_compare::for_proposal(found, prints.0, prints.1) else {
            let why = series_compare::refusal(found, prints.0, prints.1).unwrap_or_else(|| "null".into());
            return Err(format!(
                "Not proposed: {why}. Measure this change with match_request, or give the expectation without measured_by: series."
            ));
        };
        measured.push(Source::new("match_results", run, &proposals::expect_words(&expect)));
        all.push(expect);
    }
    Ok((all, measured))
}

/// The deck `id` as it stands, on the builder or in the library, and what `raw` would make of it: an error where that is nothing.
fn tried(app: &App, id: &str, raw: &[&Object]) -> Result<(Deck, Applied), String> {
    let state = &app.builder;
    let base = if open(app, Some(id)) {
        state.deck.clone()
    } else {
        stored(app, id)?.ok_or_else(|| format!("No deck {id}."))?.entry.deck
    };
    let tried = apply_ops(state, &base, raw)?;
    if tried.done.is_empty() {
        let problems = tried.problems.join(" ");
        let problems = if kotlin::is_blank(&problems) { "check the cards and sections." } else { &problems };
        return Err(format!("None of the ops would change the deck: {problems}"));
    }
    Ok((base, tried))
}

/// What a held question's `ops` come to in the deck `id`. Every one of them has to hold: the person says yes to the change as it is shown.
///
/// # Errors
///
/// They change nothing, or one of them does not hold.
pub(super) fn change(app: &App, id: &str, raw: &[&Object]) -> Result<Deed, String> {
    let (base, tried) = tried(app, id, raw)?;
    if !tried.problems.is_empty() {
        return Err(format!("Nothing was held. Not every op holds: {}", tried.problems.join(" ")));
    }
    let cards = &app.builder.cards;
    cards::deed(&cards::moved(&base, &tried.deck, cards), &print(cards, &base))
        .ok_or_else(|| "Nothing was held. The ops leave the deck as it is.".to_string())
}

/// The change `p` proposes, on its deck as it stands; none where it would change nothing there any more.
pub(crate) fn deed_of(app: &App, p: &Proposal) -> Option<Deed> {
    let ops: Vec<Object> = p.ops.iter().map(op_of).collect();
    let (base, tried) = tried(app, &p.deck_id, &ops.iter().collect::<Vec<_>>()).ok()?;
    let cards = &app.builder.cards;
    cards::deed(&cards::moved(&base, &tried.deck, cards), &print(cards, &base))
}

/// What the person has said about the change `deed` or its cards: why it is not proposed, or what stands beside it on its card. `there`: they are,
/// and their newer word goes before their older one, so a no to the very change is shown and refuses nothing.
fn said_of(
    app: &App,
    id: &str,
    deed: Option<&Deed>,
    (unlike, there): (&str, bool),
) -> Result<Option<(Beside, String)>, String> {
    // A tray that does not read refuses nothing: Apply is the person's own.
    let (Some(deed), Ok(tray)) = (deed, crate::tray::of(app, id)) else { return Ok(None) };
    let asked = cards::asked(&tray, deed);
    match asked {
        Some((q, State::No)) if there => {
            let noes = std::iter::once(q).chain(cards::noes(&tray, "", Some(deed), &app.builder.cards));
            let told = format!(
                "\nThey have said no to this very change before: {}. The card is made with that no on it, for this answers a turn of theirs. That is right only if they asked for this change now: if they did not, say so to them and leave it.",
                telling::line(&tray, q)
            );
            let noes = noes.map(|q| q.id.clone()).collect();
            return Ok(Some((Beside { noes, unlike: String::new(), in_answer: true }, told)));
        }
        Some((q, State::No)) => {
            return Err(format!(
                "Not proposed: they have said no to that very change. {}. Go by it.",
                telling::line(&tray, q)
            ));
        }
        Some((q, _)) if !there => {
            return Err(format!(
                "Not proposed: that very change waits for them as a question already, [{}]. Go on with other work.",
                q.id
            ));
        }
        _ => {}
    }
    let noes = cards::noes(&tray, "", Some(deed), &app.builder.cards);
    if noes.is_empty() {
        return Ok(None);
    }
    let lines: Vec<String> = noes.iter().map(|q| format!("- {}", telling::line(&tray, q))).collect();
    let how = if kotlin::is_blank(unlike) {
        " You did not say how this is another, and the card says so: propose it once more, the same, with `unlike` to say it."
    } else {
        ""
    };
    let told = format!("\nThe card shows what they have said no to about its cards:\n{}{how}", lines.join("\n"));
    Ok(Some((
        Beside { noes: noes.iter().map(|q| q.id.clone()).collect(), unlike: unlike.to_string(), in_answer: false },
        told,
    )))
}

fn deck_propose(desk: &mut Desk<'_>, i: &Object) -> Said {
    let no = |why: String| Ok(Answer::fail(why));
    let string = |key: &str| tool_spec::string(i, key);
    let state = &desk.app.builder;
    let Some(id) = string("deck_id").map(String::from).or_else(|| state.deck_id.clone()) else {
        return no("Save the deck first, or name one (deck_id): a proposal is kept with its deck.".into());
    };
    let raw = tool_spec::objects(i, "ops");
    if raw.is_empty() {
        return no("A proposal needs its ops.".into());
    }
    let (base, tried) = match self::tried(desk.app, &id, &raw) {
        Ok(tried) => tried,
        Err(why) => return no(why),
    };
    let (before, after) = (print(&state.cards, &base), print(&state.cards, &tried.deck));
    let (expect, measured) = match expected(desk.app, i, &id, (&before, &after)) {
        Ok(read) => read,
        Err(why) => return no(why),
    };
    let unlike = one_line::flat(string("unlike").unwrap_or_default(), asking::LINE);
    let deed = cards::deed(&cards::moved(&base, &tried.deck, &state.cards), &before);
    let there = desk.caller.for_the_person;
    let (beside, told) = match said_of(desk.app, &id, deed.as_ref(), (&unlike, there)) {
        Ok(said) => said.map_or((None, String::new()), |(beside, told)| (Some(beside), told)),
        Err(why) => return no(why),
    };
    let at = now();
    let some = |o: &Object, key: &str| tool_spec::string(o, key).map(String::from);
    let op = |o: &&Object| ProposalOp {
        op: some(o, "op").unwrap_or_default(),
        card: some(o, "card").unwrap_or_default(),
        count: tool_spec::int(o, "count"),
        section: some(o, "section"),
        to_section: some(o, "to_section"),
    };
    let title = string("title").unwrap_or_default();
    let two = || tried.done.iter().take(2).map(String::as_str).collect::<Vec<_>>().join(", ");
    let mut p = Proposal {
        id: format!("prop-{}-{}", base36(u64::try_from(at).unwrap_or(0)), base36(random(0x1000))),
        deck_id: id.clone(),
        title: if kotlin::is_blank(title) { two() } else { title.to_string() },
        ops: raw.iter().map(op).collect(),
        why: string("why").unwrap_or_default().into(),
        evidence: tool_spec::strings(i, "evidence"),
        expect,
        at,
        state: proposals::OPEN.into(),
        decided_at: None,
        from_print: Some(before),
        to_print: None,
        version: proposals::VERSION,
        beside,
    };
    // Every number a tool's or the person's, else marked (estimate); a change with none says whose judgment it is.
    let mut sources = evidence::sources(desk.proof());
    sources.extend(measured);
    match evidence::judge(&proposals::claims(&p), &sources, "", at, &[], &|_| false) {
        Verdict::Refused(why) => return no(format!("Not proposed: {why}")),
        Verdict::Words if !kotlin::contains_ignore_case(&p.why, "(judgment)") => {
            return no("Not proposed: say what the change should do with a tool's numbers (expect), or mark why (judgment) when it is a judgment.".into());
        }
        Verdict::Words | Verdict::Proved(_) => {}
    }
    let broke = cut_breaks(desk.app, Some(&id), &base, &tried.deck);
    // The same once more with the word it was asked for: one proposal, and the card that is there says it.
    if !unlike.is_empty() && p.beside.is_some() {
        let was = files::known_as(desk.app, &proposals::path(&id), book)?.proposals.into_iter().rev().find(|was| {
            let silent = was.beside.as_ref().is_some_and(|b| b.unlike.is_empty());
            silent && was.state == proposals::OPEN && was.ops == p.ops && was.from_print == p.from_print
        });
        p.id = was.map_or(p.id, |was| was.id);
    }
    keep_proposal(desk.app, &p)?;
    let problems = if tried.problems.is_empty() { String::new() } else { format!(" ({})", tried.problems.join(" ")) };
    let breaks = if broke.is_empty() {
        String::new()
    } else {
        format!("\nWhat the cut breaks:\n{}", deck_dependents::report(&broke))
    };
    let content = format!(
        "Proposed to the person: \u{201c}{}\u{201d} \u{2014} {}{problems}. They see a card with Apply and Not now; nothing changes until they press Apply. Do not edit the deck for it yourself.{breaks}{told}\n{}",
        p.title,
        tried.done.join("; "),
        proposals::embed(&p).map_err(|why| why.what)?
    );
    Ok(Answer::ok(content, format!("Proposed \u{201c}{}\u{201d}", p.title)))
}

/// `applyProposal`: the person's Apply on a proposal's card: its deck opened on the builder if it is not, the ops made as one
/// step of undo, and the proposal kept as applied with the print it made. What the card says of it.
pub fn apply_proposal(app: &mut App, p: &Proposal) -> String {
    // A second press, before the card has read that the first one was made (B715).
    if app.held::<AiState>().is_some_and(|ai| ai.made.contains(&p.id)) {
        return "Applied already: nothing more was changed.".into();
    }
    // Asked before the deck is touched: an Apply nothing remembers would be offered again.
    if let Err(why) = files::known_as(app, &proposals::path(&p.deck_id), book) {
        return why;
    }
    if app.builder.deck_id.as_deref() != Some(&p.deck_id) {
        let Ok(Some(target)) = stored(app, &p.deck_id) else {
            return "That deck is no longer kept: nothing changed.".into();
        };
        // Another deck open with unsaved changes is never thrown away for a proposal.
        if app.builder.dirty {
            return format!(
                "\u{201c}{}\u{201d} has unsaved changes on the builder: save them first, then Apply.",
                app.builder.named()
            );
        }
        if !library::load(app, &p.deck_id) {
            return format!("\u{201c}{}\u{201d} did not open: nothing changed.", target.entry.named());
        }
    }
    let before = app.builder.deck.clone();
    let ops: Vec<Object> = p.ops.iter().map(op_of).collect();
    let Ok(a) = apply_ops(&app.builder, &before, &ops.iter().collect::<Vec<_>>()) else {
        return "It could not be applied.".into();
    };
    if a.done.is_empty() {
        return format!("Nothing changed: {}", a.problems.join(" "));
    }
    app.builder.set_cards(a.deck.clone(), &format!("{}: {}. Save to keep it.", p.title, first_three(&a.done)));
    // The deck is changed whatever becomes of the book (a full disk, a drive that went).
    app.with(|ai: &mut AiState, _| ai.made.insert(p.id.clone()));
    app.go(PageId::Builder, None);
    let cards = app.builder.cards.clone();
    let deed = cards::deed(&cards::moved(&before, &a.deck, &cards), &print(&cards, &before));
    let taken = deed.map_or(Ok(()), |deed| crate::tray::applied(app, &p.deck_id, &deed));
    let cards = &cards;
    let applied = Proposal {
        state: proposals::APPLIED.into(),
        decided_at: Some(now()),
        from_print: Some(print(cards, &before)),
        to_print: Some(print(cards, &a.deck)),
        ..p.clone()
    };
    let kept = keep_proposal(app, &applied);
    if let Err(why) = files::or_say(app, &proposals::path(&p.deck_id), kept) {
        return format!("Applied, but the proposal could not be kept: {why}");
    }
    let problems = if a.problems.is_empty() { String::new() } else { format!(" ({})", a.problems.join(" ")) };
    let no = taken.map_or_else(|why| format!(" Your earlier no to it stands still: {why}"), |()| String::new());
    format!("Applied: {}{problems}{no}", a.done.join("; "))
}

fn op_of(o: &ProposalOp) -> Object {
    let mut out = Object::default();
    out.put("op", Element::string(o.op.as_str()));
    out.put("card", Element::string(o.card.as_str()));
    if let Some(count) = o.count {
        out.put("count", Element::literal(count.to_string()));
    }
    for (key, value) in [("section", &o.section), ("to_section", &o.to_section)] {
        if let Some(value) = value {
            out.put(key, Element::string(value.as_str()));
        }
    }
    out
}

/// `proposalScore`: every applied proposal held to the games of its deck since.
fn proposals_scored(app: &mut App) -> Answer {
    follow(app);
    let all: Vec<Proposal> =
        files::all(app, proposals::FOLDER).iter().flat_map(|text| proposals::decode(Some(text)).proposals).collect();
    let mut decks: Vec<&str> = Vec::new();
    for p in all.iter().filter(|p| p.state == proposals::APPLIED) {
        if !decks.contains(&p.deck_id.as_str()) {
            decks.push(&p.deck_id);
        }
    }
    let read = app.with(|prep: &mut Prep, app| {
        prep.look_again();
        decks.iter().flat_map(|id| prep.read_ledger(app, Some(id), None).all).collect::<Vec<_>>()
    });
    let mut games: Vec<neue_core::stored::generated::TestGame> = Vec::new();
    for game in read {
        if !games.iter().any(|have| have.id == game.id) {
            games.push(game);
        }
    }
    let score = proposal_score::score(&all, &games);
    let summary = format!("Read {} suggestions scored against the games since", score.scored.len());
    Answer::ok(proposal_score::words(&score), summary)
}

/// A number below `most`, from the system's own randomness.
fn random(most: u64) -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish() % most
}

// ---- groups --------------------------------------------------------------------------------------------------------

/// `DeckGroups.nextColor()`: the hue a new group takes, the least used, green, cyan, violet and magenta before red and
/// amber.
fn next_color(groups: &DeckGroups) -> i32 {
    let used = |color: i32| groups.groups.iter().filter(|g| g.color == color).count();
    let mut order = [2, 3, 4, 5, 0, 1];
    order.sort_by_key(|color| used(*color));
    order[0]
}

/// `DeckGroups.assign(card, group)`.
fn assign(groups: &mut DeckGroups, card: CardId, group: &str) {
    match groups.assignments.iter_mut().find(|(have, _)| *have == card) {
        Some((_, of)) => *of = group.to_string(),
        None => groups.assignments.push((card, group.to_string())),
    }
}

/// `DeckGroups.assignCard`: a card, with every printing of it the deck or the groups hold.
fn assign_card(state: &BuilderState, groups: &mut DeckGroups, card: CardId, group: &str) {
    let canonical = |id: CardId| card_identity::canonical(id, |id| state.cards.by_id(id));
    let own = canonical(card);
    let mut printings = vec![card];
    let held: Vec<CardId> = DeckSection::ENTRIES.iter().flat_map(|s| state.deck.section(*s)).copied().collect();
    for id in held.into_iter().chain(groups.assignments.iter().map(|(id, _)| *id).collect::<Vec<_>>()) {
        if canonical(id) == own && !printings.contains(&id) {
            printings.push(id);
        }
    }
    for id in printings {
        assign(groups, id, group);
    }
}

fn set_groups(app: &mut App, specs: &[&Object], replace: bool, show: bool) -> Answer {
    let state = &app.builder;
    let current = &state.groups.groups;
    let mut g =
        if replace { DeckGroups { fitted: current.fitted.clone(), ..DeckGroups::default() } } else { current.clone() };
    let mut notes = Vec::new();
    let mut made = 0;
    let holds = |card: &Card| {
        let codes = card.passcodes();
        DeckSection::ENTRIES.iter().any(|s| state.deck.section(*s).iter().any(|id| codes.contains(id)))
    };
    for spec in specs {
        let Some(name) = tool_spec::string(spec, "name") else { continue };
        let existing = g.groups.iter().find(|have| kotlin::equals_ignore_case(&have.name, name)).cloned();
        let color = tool_spec::int(spec, "color");
        let color = color.or(existing.as_ref().map(|e| e.color)).unwrap_or_else(|| next_color(&g));
        let known = existing.is_some();
        let group = match existing {
            Some(have) => DeckGroup { color, ..have },
            None => DeckGroup {
                id: format!("g-{}", &library::new_id()[..8]),
                name: name.to_string(),
                color,
                order: i32::try_from(g.groups.len()).unwrap_or(i32::MAX),
            },
        };
        g.groups.retain(|have| have.id != group.id);
        g.groups.push(group.clone());
        // A group named again is its cards as named now: the old ones leave it.
        if known {
            g.assignments.retain(|(_, of)| *of != group.id);
        }
        for word in tool_spec::strings(spec, "cards") {
            match card_words::resolve(&word, &state.cards) {
                // The deck may hold the card by another printing: it is in the deck all the same.
                Resolved::Found { card, .. } if holds(card) => assign_card(state, &mut g, card.id, &group.id),
                Resolved::Found { card, .. } => notes.push(format!("{} is not in the deck.", card.name)),
                Resolved::Unknown { text, .. } => notes.push(format!("No card \u{201c}{text}\u{201d}.")),
            }
        }
        made += 1;
    }
    app.builder.update_groups(g);
    if show {
        app.builder.groups_on = true;
    }
    app.go(PageId::Builder, None);
    let names: Vec<&str> = specs.iter().filter_map(|s| tool_spec::string(s, "name")).collect();
    Answer::ok(
        format!("Set {made} groups.{}", noted(&notes)),
        format!("Grouped the deck: {}", units(&names.join(", "), 120)),
    )
}

// ---- the deck's own steps, in and out ------------------------------------------------------------------------------

/// `OperatorDeckLaw.steps`: why so many undos or redos are the person's to make, read a step at a time on the same deck.
pub fn steps_refused(app: &App, law: &dyn super::Law, redo: bool, steps: usize) -> Option<String> {
    let state = &app.builder;
    let entries = if redo { &state.history.redo } else { &state.history.undo };
    let (mut id, mut cards) = (state.deck_id.clone(), state.deck.clone());
    for entry in entries.iter().rev().take(steps) {
        let next = entry.identity.as_ref().map_or_else(|| id.clone(), |who| who.id.clone());
        // A step onto another deck changes no deck's cards.
        if id.is_some()
            && next == id
            && let Some(why) = law.change(app, id.as_deref(), (&cards, &entry.deck))
        {
            return Some(why);
        }
        (id, cards) = (next, entry.deck.clone());
    }
    None
}

/// The same, for whoever asks through a tool: none for anybody but Claude at the desk.
pub(super) fn held_back(desk: &Desk<'_>, redo: bool, steps: usize) -> Option<String> {
    steps_refused(desk.app, &*desk.law()?, redo, steps)
}

/// How many of the steps are said one by one.
const SAID: usize = 10;

/// Whose a step is, as whoever asks through a tool is told, and whether it is not theirs to take back unasked: Claude at the desk
/// acts for the person, and tidies what Ai did.
fn whose(desk: &Desk<'_>, by: Hand) -> (&'static str, bool) {
    match (by, desk.caller.operator.is_some()) {
        (Hand::Person, _) => ("the person's", true),
        (Hand::Ai, false) | (Hand::Claude, true) => ("yours", false),
        (Hand::Ai, true) => ("Ai's", false),
        (Hand::Claude, false) => ("Claude's, for the person", true),
    }
}

/// The steps undo or redo would take next, the first first: each in the words of History, and whose it was.
fn steps_ahead(state: &BuilderState, redo: bool) -> Vec<(String, Hand)> {
    let (done, undone) = state.told();
    let (words, entries) = if redo { (undone, &state.history.redo) } else { (done, &state.history.undo) };
    words.into_iter().zip(entries.iter().rev().map(|entry| entry.by)).collect()
}

/// Why the next step is not taken back or put back by a tool: somebody else's, and nobody asked for that (B1333).
pub(super) fn not_yours(desk: &Desk<'_>, redo: bool) -> Option<String> {
    let (what, by) = steps_ahead(&desk.app.builder, redo).into_iter().next()?;
    let (whose, theirs) = whose(desk, by);
    let does = if redo { "Put it back" } else { "Take it back" };
    theirs.then(|| {
        format!(
            "The next step is {whose}: \u{201c}{what}\u{201d}. {does} only if the person asked for that, with undo and all: true."
        )
    })
}

/// The same for Claude's own press of Undo or Redo: why the builder's next step is not its to take, in the words of `app`.
pub fn step_not_claudes(app: &App, redo: bool) -> Option<String> {
    let (what, by) = steps_ahead(&app.builder, redo).into_iter().next()?;
    let (step, tool) = if redo { ("put back", "redo: true and all: true") } else { ("taken back", "all: true") };
    let whose = match by {
        Hand::Claude => return None,
        Hand::Person => "the person's",
        Hand::Ai => "Ai's",
    };
    Some(format!(
        "The next step is {whose}, and not yours: \u{201c}{what}\u{201d}. It is {step} only if the person asked for that, by desk_ai_tool undo \
         with {tool}."
    ))
}

/// `steps` taken back or put back, up to the first that is somebody else's unless `all` were asked for, and each said (LATER 62).
fn undo(desk: &mut Desk<'_>, steps: i32, redo: bool, all: bool) -> Answer {
    let steps = usize::try_from(steps.clamp(1, 50)).unwrap_or(1);
    let mut ahead = steps_ahead(&desk.app.builder, redo);
    ahead.truncate(steps);
    let own = ahead.iter().take_while(|(_, by)| all || !whose(desk, *by).1).count();
    let stopped = own < ahead.len();
    ahead.truncate(own);
    if let Some(why) = held_back(desk, redo, own) {
        return Answer::fail(why);
    }
    for _ in 0..own {
        if redo { desk.app.builder.redo() } else { desk.app.builder.undo() }
    }
    let left = if stopped { not_yours(desk, redo) } else { None };
    if let Some(why) = left.as_ref().filter(|_| own == 0) {
        return Answer::fail(why.clone());
    }
    let did = if redo { "Redid" } else { "Undid" };
    let one = |(what, by): &(String, Hand)| format!("\u{201c}{what}\u{201d} ({})", whose(desk, *by).0);
    let mut said = ahead.iter().take(SAID).map(one).collect::<Vec<_>>().join(", ");
    if own > SAID {
        said.push_str(&format!(" and {} more", own - SAID));
    }
    let said = if own == 0 { ".".to_string() } else { format!(": {said}.") };
    let left = left.map(|why| format!(" {why}")).unwrap_or_default();
    let of = to_claude(desk, "of");
    Answer::ok(format!("{did} {own} step{}{of}{said}{left}", if own == 1 { "" } else { "s" }), format!("{did} {own}"))
}

fn import_deck(app: &mut App, text: &str, name: Option<&str>) -> Said {
    let mut notes = Vec::new();
    let (deck, extended, title) = if let Some(read) = deck_exports::read_codes(text, &Miniz) {
        let document = read.parsed.document;
        (document.deck, document.extended, name.map(String::from).or(read.name))
    } else {
        let (deck, problems) = card_words::deck_list(text, &app.builder.cards);
        notes = problems;
        (deck, None, name.map(String::from))
    };
    if deck.total_cards() == 0 {
        let first: Vec<&str> = notes.iter().take(5).map(String::as_str).collect();
        let first = if first.is_empty() { String::new() } else { format!(" {}", first.join(" ")) };
        return Ok(Answer::fail(format!("No deck in that text.{first}")));
    }
    if let Some(why) = deck.too_many() {
        return Ok(Answer::fail(why));
    }
    keep_open(app)?;
    let name = title.unwrap_or_else(|| "Imported deck".into());
    app.builder.adopt(deck.clone(), &name, extended);
    app.go(PageId::Builder, None);
    let id = save(app)?;
    let said = format!("Imported \u{201c}{name}\u{201d}");
    Ok(Answer::ok(format!("{said} (id {id}): {}.{}", sizes(&deck), noted(&notes)), said))
}

fn export_deck(app: &mut App, format: &str) -> Answer {
    let format = match kotlin::lowercase(format).as_str() {
        "ydk" => Format::Ydk,
        "ydkx" => Format::Ydkx,
        "ydke" => Format::Ydke,
        "text" => Format::Text,
        "qr" => Format::Qr,
        _ => return Answer::fail("Formats: ydk, ydkx, ydke, text, qr."),
    };
    deck_files::export(app, &Which::Builder, format);
    let content = match format {
        Format::Ydke | Format::Text => "Copied to the clipboard.",
        Format::Qr => "The QR code is on screen.",
        Format::Ydk | Format::Ydkx => "A save dialog is open for the person.",
    };
    Answer::ok(content, format!("Exported as {}", format.label()))
}

fn delete_deck(desk: &mut Desk<'_>, id: &str) -> Said {
    let Some(s) = stored(desk.app, id)? else { return Ok(Answer::fail(format!("No deck {id}."))) };
    if let Some(why) = desk.law().and_then(|law| law.deleting(desk.app, id)) {
        return Ok(Answer::fail(why));
    }
    library::delete(desk.app, id)?;
    library::reread(desk.app);
    follow(desk.app);
    let said = format!("Deleted \u{201c}{}\u{201d}", s.entry.named());
    Ok(Answer::ok(format!("{said}."), said))
}
