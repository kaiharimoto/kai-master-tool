//! What a conversation is told beside the person's words (`sendTurn`, `AiHost.situation`, `AiTuning.guideBlock`, `AiMemoryRoom` and
//! `AiContext.standingContext`): what stands in front of each message, the deck's guide and the notes in scope given once
//! each, and what outlives the turns a summary stands for. Its instructions are the run's to write.

use neue_core::ai::chat::{self, AiSession, MODE_DUEL, MODE_REFACTOR, MODE_WRITE};
use neue_core::ai::chessy::chessy_voice;
use neue_core::ai::evidence::ledger;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::report::book::{book_style, guide_book};
use neue_core::ai::skills::deck_skills;
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::AiConnection;

use super::learn::courses;
use super::{files, learn, memory, policy};
use crate::builder::{Form, Selection};
use crate::effects;
use crate::library::now;
use crate::pages::duel::at_table;
use crate::pages::duel::duels::Duels;
use crate::prep::Prep;
use crate::shell::{App, PageId};
use crate::webs::Webs;
use crate::world::Worlds;

/// `Persona`'s key now: Ai, Chessy, or Chessy with cat mode.
pub(crate) fn voice(app: &App) -> &'static str {
    let prefs = &app.settings().ai;
    chessy_voice::key(&prefs.persona, prefs.cat_mode)
}

fn device(app: &App) -> &'static str {
    match app.builder.form {
        Form::Phone { .. } => "phone",
        form if form.touch() => "tablet",
        _ => "desktop",
    }
}

fn window(on: Option<&AiConnection>) -> i32 {
    on.map_or(0, memory::window_of)
}

/// The names in view, which say which of its notes matter most.
pub(crate) fn names(app: &mut App) -> Vec<String> {
    let open = app.builder.deck_id.is_some().then(|| app.builder.name.clone());
    let mut names: Vec<String> = open.into_iter().collect();
    names.extend(policy::scope(app).map(|s| s.name).filter(|name| !names.contains(name)));
    names
}

/// `promptMemory(kind, id, scope, query, on)`: a memory file as the prompt holds it: its entries within its room on the model,
/// the most relevant first chosen, and a line for the rest.
fn remembered(
    app: &mut App,
    (kind, id, scope): (MemoryKind, Option<&str>, &str),
    query: &str,
    on: Option<&AiConnection>,
) -> String {
    let doc = files::read(app, &ai_memory::path(kind, id)).map(|text| ai_memory::parse(&text));
    let Some(doc) = doc.filter(|doc| !doc.entries.is_empty()) else { return String::new() };
    let focus = Focus { query: query.to_string(), names: names(app) };
    memory_budget::pick(&doc.entries, memory_budget::chars(kind, window(on)), &focus, kind, scope).lines()
}

/// `host.notes(scope, query)`.
fn notes(app: &mut App, scope: &MemoryScope, query: &str, on: Option<&AiConnection>) -> String {
    let word = if scope.kind == MemoryKind::Web { "web" } else { "deck" };
    remembered(app, (scope.kind, Some(&scope.id), word), query, on)
}

/// `sendTurn`'s context: what stands in front of the person's `words`, and the conversation marked with what it has been given.
/// `renamed` is a name it was given since it began.
pub(crate) fn message(
    app: &mut App,
    session: &mut AiSession,
    connection: &AiConnection,
    words: &str,
    renamed: Option<&str>,
) -> String {
    let mut lines = Vec::new();
    // Its instructions are frozen once they are written, with the voice of that moment: who answers now is said with the message.
    let voice = voice(app);
    if !session.system.is_empty() && voice != session.voice_shown.as_deref().unwrap_or(chessy_voice::AI) {
        lines.push(chessy_voice::switched(voice, &app.settings().ai.name));
    }
    lines.extend(renamed.map(|name| {
        format!("The person renamed you: you are {name} from now on, whatever the instructions above call you.")
    }));
    // A guide run reads its own deck's voice and notes, whatever the builder shows.
    let pinned = session.pins_guide();
    let builder = &app.builder;
    // Words typed in the duel's own conversation: what the builder shows is the person's, and Ai sits across from them.
    let secret = session.mode == MODE_DUEL && across(app);
    let deck = session.deck_id.clone().filter(|_| pinned).or_else(|| builder.deck_id.clone()).filter(|_| !secret);
    let deck_name = session.deck_name.clone().filter(|_| pinned).unwrap_or_else(|| builder.name.clone());
    lines.extend(situation(app, session, secret));
    if let Some(deck) = deck.as_deref().filter(|deck| session.guide_shown.as_deref() != Some(*deck))
        && let Some(guide) = guide(app, (deck, &deck_name), words, Some(connection))
    {
        lines.extend([String::new(), guide]);
    }
    lines.extend(style(app, &session.mode, deck.as_deref()));
    let scope = policy::scope(app).filter(|_| !secret);
    let path = scope.as_ref().map(MemoryScope::path);
    let changed = path != session.scope_shown;
    let given = scope.as_ref().filter(|_| changed).map(|scope| notes(app, scope, words, Some(connection)));
    session.voice_shown = Some(voice.to_string());
    session.guide_shown = deck.or_else(|| session.guide_shown.take());
    session.scope_shown = path.or_else(|| session.scope_shown.take());
    prompt_builder::context(&lines, scope.as_ref(), given.as_deref(), changed)
}

/// `acrossTheTable`: whether Ai sits across a table from the person and is to know its own seat's cards alone.
fn across(app: &App) -> bool {
    app.held::<Duels>().is_some_and(|duels| duels.across(app))
}

/// `host.situation(duel)`: the date, the device, the page and what is open on it. For `duel`, the duel's own conversation, a seat
/// that knows its own cards alone is told neither the builder's deck nor the card chosen there: they are mostly the person's
/// own, whom Ai plays against.
pub(crate) fn situation(app: &mut App, session: &AiSession, duel: bool) -> Vec<String> {
    let secret = duel && across(app);
    let at = now();
    let days = (at + (app.zone)(at)).div_euclid(86_400_000);
    // The first of January 1970 was a Thursday.
    let week = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    let day = usize::try_from(days.rem_euclid(7)).ok().and_then(|day| week.get(day)).copied().unwrap_or_default();
    let page = app.page();
    let web = app.with(|webs: &mut Webs, app| {
        webs.library().web_of(app.builder.deck_id.as_deref()).map(|w| (w.name.clone(), w.id.clone()))
    });
    let b = &app.builder;
    let rules = b.rules().words();
    let of = b.deck_id.as_ref().map_or_else(|| "never saved".to_string(), |id| format!("id {id}"));
    let unsaved = if b.dirty { ", unsaved changes" } else { "" };
    let legal = match b.failing().0 {
        0 => format!("legal in {rules}"),
        n => format!("{n} rule problems in {rules}"),
    };
    let web = web.map(|(name, id)| format!("; in the web \u{201c}{name}\u{201d} (id {id})")).unwrap_or_default();
    let mut out = vec![
        format!("Date: {} ({day})", prep_plan::iso_of(days)),
        format!("Device: {}; format {}", device(app), b.format.name()),
        format!("Page: {}", page.title()),
    ];
    if !secret {
        out.push(format!(
            "Open deck: \u{201c}{}\u{201d} ({of}{unsaved}) \u{2014} main {}, extra {}, side {}; {legal}{web}",
            b.name,
            b.deck.main.len(),
            b.deck.extra.len(),
            b.deck.side.len()
        ));
    }
    if let Some(id) = session.deck_id.as_ref().filter(|id| session.pins_guide() && Some(*id) != b.deck_id.as_ref()) {
        out.push(format!(
            "This run writes the guide and report for \u{201c}{}\u{201d} (id {id}). Use get_deck with deck_id {id} and only that \
             guide's writing style.",
            session.deck_name.as_deref().unwrap_or("this deck")
        ));
    }
    let picked = b.selection.as_ref().map(|s| match s {
        Selection::InPool(id, ..) | Selection::InDeck(id, ..) => *id,
    });
    out.extend(
        picked.filter(|_| !secret).and_then(|id| b.cards.by_id(id)).map(|card| format!("Selected card: {}", card.name)),
    );
    out.extend(on_the_page(app, page));
    out
}

fn on_the_page(app: &mut App, page: PageId) -> Option<String> {
    match page {
        PageId::Format | PageId::Siding => app.with(|webs: &mut Webs, _| {
            let web = webs.selected()?;
            Some(format!("Web on screen: \u{201c}{}\u{201d} (id {}), {} decks", web.name, web.id, web.entries.len()))
        }),
        PageId::Prep => app.with(|prep: &mut Prep, _| {
            let (e, tab) = (prep.active()?, prep.tab.title());
            Some(format!(
                "Event being prepared for: \u{201c}{}\u{201d} (id {}) on {}, tab {tab}; prep_state has the rest",
                e.name, e.id, e.date
            ))
        }),
        PageId::Duel => {
            let game = app.held::<Duels>()?.game.as_ref()?;
            let (s, d) = (&game.state, &app.settings().duel);
            let seats = if s.solo { "one player's table" } else { "two seats" };
            Some(format!(
                "Duel on the table: turn {}, {} Phase, {seats}; you play seat {} with {} knowledge; duel_state reads it",
                s.turn,
                s.phase.label(),
                d.ai_seat,
                d.ai_knowledge
            ))
        }
        PageId::World => app.with(|worlds: &mut Worlds, _| {
            let Some(w) = &worlds.open else {
                return Some("On Ai World, with no world open: world_new makes one.".to_string());
            };
            let shows = worlds.editor_path.as_ref().map(|p| format!("; the editor shows {p}")).unwrap_or_default();
            Some(format!(
                "On Ai World: \u{201c}{}\u{201d} (id {}) is open, {} files, {} boards{shows}; world_state has the rest",
                w.title,
                w.id,
                worlds.files.len(),
                w.boards.len()
            ))
        }),
        _ => None,
    }
}

// ---- the deck's guide ----------------------------------------------------------------------------------------------

/// `guideEntries(deck)`: each entry with a number wears what its proof says now; one worked out on another deck than the
/// builder's is marked so, and kept so. Not here yet: `recheckGuide`, which works those out again; until it is, they stay marked
/// stale and are never read as checked.
pub(crate) fn entries(app: &App, deck: &str) -> Vec<String> {
    let doc = files::read(app, &ai_memory::path(MemoryKind::Guide, Some(deck))).map(|text| ai_memory::parse(&text));
    let Some(doc) = doc.filter(|doc| !doc.entries.is_empty()) else { return Vec::new() };
    let mut proofs = ledger::read(files::read(app, &ledger::path(deck)).as_deref());
    let b = &app.builder;
    if b.deck_id.as_deref() == Some(deck) && !proofs.is_empty() {
        let library = proofs.iter().any(|p| p.proofs.iter().any(|x| !x.library.is_empty())).then(|| {
            let codes: Vec<i32> = b.deck.main.iter().chain(&b.deck.extra).map(|c| c.0).collect();
            effects::kit(app.folder.as_ref(), b.cards.cards().to_vec()).0.library(&codes)
        });
        let print = super::decks::print(&b.cards, &b.deck);
        let marked = ledger::stale_against(&proofs, &print, library.as_deref(), &[ledger::fingerprint_v1(&b.deck)]);
        if marked != proofs
            && let Ok(text) = ledger::write(&marked)
        {
            // One that cannot be written is marked again the next time.
            let _ = files::write(app, &ledger::path(deck), &text);
        }
        proofs = marked;
    }
    ledger::annotate(&doc.entries, &proofs)
}

/// `guideBlock(deck, name, query)`: how the deck plays, within its room; none where there is no guide.
fn guide(app: &App, (deck, name): (&str, &str), query: &str, on: Option<&AiConnection>) -> Option<String> {
    let entries = Some(entries(app, deck)).filter(|entries| !entries.is_empty())?;
    let focus = Focus { query: query.to_string(), names: vec![name.to_string()] };
    let room = memory_budget::chars(MemoryKind::Guide, window(on));
    let shown = memory_budget::pick(&entries, room, &focus, MemoryKind::Guide, "guide").lines();
    let shown = memory_budget::tagged(&ai_memory::path(MemoryKind::Guide, Some(deck)), &shown);
    Some(format!(
        "Your guide to how \u{201c}{name}\u{201d} plays (memory scope guide; a mark in brackets says whether its number still \
         holds):\n{shown}{}",
        reference(app, deck)
    ))
}

/// `reference(deck)`: what else Ai knows of the deck, named under its guide.
fn reference(app: &App, deck: &str) -> String {
    let book = learn::view(app, deck).map_or(0, |book| book.entries.len());
    let studied: Vec<String> =
        courses(app).into_iter().filter(|c| c.deck_id == deck && c.listed).map(|c| c.id).collect();
    if book == 0 && studied.is_empty() {
        return String::new();
    }
    let mut out = "\n".to_string();
    if book > 0 {
        out.push_str(&format!(
            "\nIts playbook holds {book} entries \u{2014} lines card by card, decisions, card roles, matchups: playbook_search, \
             then playbook_read, before you answer how to play it."
        ));
    }
    if !studied.is_empty() {
        out.push_str(&format!(
            "\nStudied for it: {} course{} ({}) \u{2014} course_search and course_open read it, chapter and replay, as the \
             reference it is.",
            studied.len(),
            if studied.len() == 1 { "" } else { "s" },
            studied.join(", ")
        ));
    }
    out
}

/// `guideWritingStyle(mode, deck)`: the author's style, in the modes that write a book alone.
fn style(app: &App, mode: &str, deck: Option<&str>) -> Option<String> {
    let deck = deck.filter(|_| [MODE_REFACTOR, MODE_WRITE].contains(&mode))?;
    guide_book::read(files::read(app, &guide_book::path(deck)).as_deref()).map(|book| book_style::preference(&book))
}

// ---- after a summary -----------------------------------------------------------------------------------------------

const STILL: &str = "\n\n(Still in force after the summary.)";

/// `standingContext(s)`: what the summarised turns held and must not take with them, read afresh.
pub(crate) fn standing(app: &mut App, session: &AiSession, on: Option<&AiConnection>) -> String {
    // At the table the guide is the duel's own block, which its cues give once a conversation.
    if session.mode == MODE_DUEL {
        return at_table::guide(app).map_or_else(String::new, |guide| format!("{STILL}\n\n{guide}"));
    }
    let builder = &app.builder;
    let deck = session.deck_id.clone().filter(|_| session.pins_guide()).or_else(|| session.guide_shown.clone());
    let named = session.deck_name.clone().or_else(|| (deck == builder.deck_id).then(|| builder.name.clone()));
    let named = named.unwrap_or_else(|| "the deck".into());
    let last =
        session.turns.iter().rev().find(|t| t.role == chat::Role::User && !kotlin::trim(&t.person_text()).is_empty());
    let last = last.map(chat::ChatTurn::person_text).unwrap_or_default();
    let against = session.against_id.as_ref().filter(|_| chat::DECK_MODES.contains(&session.mode.as_str()));
    let matchup = against.map(|id| {
        let name = session.against_name.as_deref().unwrap_or_default();
        format!(
            "This run also studies the matchup against \u{201c}{name}\u{201d} (deck_id {id}); entries about it say against: \
             \u{201c}{name}\u{201d}. The skill's section on it:\n{}",
            kotlin::trim(deck_skills::MATCHUP_STEP)
        )
    });
    let guide = deck.as_deref().and_then(|deck| guide(app, (deck, &named), &last, on));
    let style = style(app, &session.mode, deck.as_deref());
    let scope = policy::scope(app);
    let notes = scope.and_then(|scope| {
        let notes = notes(app, &scope, &last, on);
        let said = memory_budget::tagged(&scope.path(), &notes);
        (!kotlin::trim(&notes).is_empty()).then(|| format!("Notes for {}:\n{said}", scope.name))
    });
    let still: Vec<String> = [matchup, guide, style, notes].into_iter().flatten().collect();
    if still.is_empty() {
        return String::new();
    }
    format!("{STILL}\n\n{}", still.join("\n\n"))
}
