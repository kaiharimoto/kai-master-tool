//! What a conversation is told beside the person's words (`sendTurn`, `AiHost.situation`, `AiTuning.guideBlock`, `AiMemoryRoom` and
//! `AiContext.standingContext`): what stands in front of each message, the deck's guide and the notes in scope given once
//! each, and what outlives the turns a summary stands for. Its instructions are the run's to write.

use neue_core::ai::chat::{self, AiSession, MODE_DUEL, MODE_REFACTOR, MODE_WRITE};
use neue_core::ai::chessy::chessy_voice;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::crew::schedules;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::report::book::{book_style, guide_book};
use neue_core::ai::skills::deck_skills;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::prep::prep_plan;
use neue_core::stored::generated::AiConnection;

use super::learn::courses;
use super::{Stood, files, learn, memory, policy, read_from};
use crate::ai::recheck;
use crate::builder::{Form, Selection};
use crate::library::now;
use crate::lint;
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
    let open = app.builder.deck_id.is_some().then(|| app.builder.named());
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

/// What a message sent in `session` now is about.
pub(crate) fn stood(app: &mut App, session: &AiSession, on: Option<&(String, String)>) -> Stood {
    if let Some((deck, name)) = on {
        return Stood { scope: policy::scope_on(app, on), deck: Some(deck.clone()), deck_name: name.clone() };
    }
    let pinned = session.pins_guide();
    let deck = session.deck_id.clone().filter(|_| pinned).or_else(|| app.builder.deck_id.clone());
    let deck_name =
        session.deck_name.as_deref().map(one_line::joined).filter(|_| pinned).unwrap_or_else(|| app.builder.named());
    Stood { scope: policy::scope(app), deck, deck_name }
}

/// `sendTurn`'s context: what stands in front of the person's `words`, and the conversation marked with what it has been given.
/// `renamed` is a name it was given since it began, `on` the deck its swarm keeps to whatever is open, and what of Ai's knowledge stands in it is put in `reach`.
pub(crate) fn message(
    app: &mut App,
    session: &mut AiSession,
    connection: &AiConnection,
    words: &str,
    (renamed, on): (Option<&str>, Option<&(String, String)>),
    reach: &mut Vec<KnowledgeReach>,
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
    // A scheduled run's, gone on with for the first time.
    if session.connection.is_none() && schedules::is_run(session) {
        lines.push(schedules::NOT_YOURS.to_string());
    }
    // A guide run reads its own deck's voice and notes, whatever the builder shows.
    let pinned = session.pins_guide();
    let builder = &app.builder;
    // Words typed in the duel's own conversation: what the builder shows is the person's, and Ai sits across from them.
    let secret = session.mode == MODE_DUEL && across(app);
    let deck = session.deck_id.clone().filter(|_| pinned).or_else(|| builder.deck_id.clone()).filter(|_| !secret);
    let deck_name =
        session.deck_name.as_deref().map(one_line::joined).filter(|_| pinned).unwrap_or_else(|| builder.named());
    let (deck, deck_name) = on.map_or((deck, deck_name), |(id, name)| (Some(id.clone()), name.clone()));
    // Another deck open meanwhile is the person's, and nothing of it is a swarm's to go by.
    let theirs = on.is_some_and(|(id, _)| app.builder.deck_id.as_ref() != Some(id));
    let now = situation(app, session, secret);
    if theirs {
        lines.extend(now.into_iter().filter(|line| line.starts_with("Date: ") || line.starts_with("Device: ")));
        let id = deck.as_deref().unwrap_or_default();
        lines.push(format!("This swarm's deck: \u{201c}{deck_name}\u{201d} (id {id}). The person has something else open, which is theirs."));
    } else {
        lines.extend(now);
    }
    if let Some(deck) = deck.as_deref().filter(|deck| session.guide_shown.as_deref() != Some(*deck))
        && let Some(guide) = guide(app, (deck, &deck_name), words, Some(connection))
    {
        lines.extend([String::new(), guide]);
        reach.push(KnowledgeReach::named([format!("guide:{deck}")]));
    }
    let style = style(app, &session.mode, deck.as_deref());
    reach.extend(style.iter().zip(&deck).map(|(_, deck)| KnowledgeReach::named([format!("deck:{deck}")])));
    lines.extend(style);
    let scope = policy::scope_on(app, on).filter(|_| !secret);
    let path = scope.as_ref().map(MemoryScope::path);
    let changed = path != session.scope_shown;
    let given = scope.as_ref().filter(|_| changed).map(|scope| notes(app, scope, words, Some(connection)));
    reach.extend(scope.iter().filter(|_| changed).map(KnowledgeReach::notes));
    let said: String = lines.iter().map(String::as_str).chain(given.as_deref()).collect::<Vec<_>>().join("\n");
    let mut noted: String = reach.iter().map(|reach| read_from::words(app, reach, Some(&said))).collect();
    // Its instructions are still to be written, of what Ai knows of the person and of itself, and its skills.
    if session.system.is_empty() {
        noted.push_str(&read_from::words(app, &KnowledgeReach::beginning(), None));
    }
    if !noted.is_empty() {
        lines.push(kotlin::trim(&noted).to_string());
    }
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
        webs.library().web_of(app.builder.deck_id.as_deref()).map(|w| (w.named(), w.id.clone()))
    });
    let b = &app.builder;
    let rules = b.rules().words();
    let of = b.deck_id.as_ref().map_or_else(|| "never saved".to_string(), |id| format!("id {id}"));
    let unsaved = if b.dirty { ", unsaved changes" } else { "" };
    let legal = match b.failing().0 {
        _ if b.unjudged().is_some() => format!("not checked yet: {}", b.unjudged().unwrap_or_default()),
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
            b.named(),
            b.deck.main.len(),
            b.deck.extra.len(),
            b.deck.side.len()
        ));
    }
    if let Some(id) = session.deck_id.as_ref().filter(|id| session.pins_guide() && Some(*id) != b.deck_id.as_ref()) {
        out.push(format!(
            "This run writes the guide and report for \u{201c}{}\u{201d} (id {id}). Use get_deck with deck_id {id} and only that \
             guide's writing style.",
            session.deck_name.as_deref().map_or_else(|| "this deck".to_string(), one_line::joined)
        ));
    }
    let picked = b.selection.as_ref().map(|s| match s {
        Selection::InPool(id, ..) | Selection::InDeck(id, ..) => *id,
    });
    out.extend(
        picked.filter(|_| !secret).and_then(|id| b.card_of(id)).map(|card| format!("Selected card: {}", card.name)),
    );
    out.extend(on_the_page(app, page));
    out
}

fn on_the_page(app: &mut App, page: PageId) -> Option<String> {
    match page {
        PageId::Format | PageId::Siding => app.with(|webs: &mut Webs, _| {
            let web = webs.selected()?;
            Some(format!("Web on screen: \u{201c}{}\u{201d} (id {}), {} decks", web.named(), web.id, web.entries.len()))
        }),
        PageId::Prep => app.with(|prep: &mut Prep, _| {
            let (e, tab) = (prep.active()?, prep.tab.title());
            Some(format!(
                "Event being prepared for: \u{201c}{}\u{201d} (id {}) on {}, tab {tab}; prep_state has the rest",
                e.name, e.id, e.date
            ))
        }),
        PageId::Duel => {
            // At a table of two people it neither reads nor sits: the duel in play here is not the one shown, or not its own.
            let duels = app.held::<Duels>().filter(|duels| !duels.networked())?;
            let game = duels.game.as_ref()?;
            let (s, d) = (&game.state, &app.settings().duel);
            let seats = if s.solo { "one player's table" } else { "two seats" };
            Some(format!(
                "Duel on the table: turn {}, {} Phase, {seats}; you play seat {} with {} knowledge; duel_state reads it",
                s.turn,
                s.phase.label(),
                d.ai_seat,
                duels.ai_knows(app)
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

/// `guideBlock(deck, name, query)`: how the deck plays, within its room; none where there is no guide.
fn guide(app: &mut App, (deck, name): (&str, &str), query: &str, on: Option<&AiConnection>) -> Option<String> {
    let entries = Some(recheck::read(app, deck)).filter(|entries| !entries.is_empty())?;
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
    let rules = lint::told(app, deck);
    if book == 0 && studied.is_empty() && rules.is_empty() {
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
    if !rules.is_empty() {
        out.push_str(&format!("\n{rules}"));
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
/// What of it rests on a write that waits is `given`'s to weigh.
pub(crate) fn standing(
    app: &mut App,
    session: &AiSession,
    (on, about): (Option<&AiConnection>, Option<&(String, String)>),
    given: &mut Vec<KnowledgeReach>,
) -> String {
    // At the table the guide is the duel's own block, which its cues give once a conversation.
    if session.mode == MODE_DUEL {
        return at_table::guide(app).map_or_else(String::new, |guide| format!("{STILL}\n\n{guide}"));
    }
    let builder = &app.builder;
    let deck = session.deck_id.clone().filter(|_| session.pins_guide()).or_else(|| session.guide_shown.clone());
    let pinned = session.deck_name.as_deref().map(one_line::joined);
    let named = pinned.or_else(|| (deck == builder.deck_id).then(|| builder.named()));
    let named = named.unwrap_or_else(|| "the deck".into());
    let (deck, named) = about.map_or((deck, named), |(id, name)| (Some(id.clone()), name.clone()));
    let last =
        session.turns.iter().rev().find(|t| t.role == chat::Role::User && !kotlin::trim(&t.person_text()).is_empty());
    let last = last.map(chat::ChatTurn::person_text).unwrap_or_default();
    let against = session.against_id.as_ref().filter(|_| chat::DECK_MODES.contains(&session.mode.as_str()));
    let matchup = against.map(|id| {
        let name = session.against_name.as_deref().map(one_line::joined).unwrap_or_default();
        format!(
            "This run also studies the matchup against \u{201c}{name}\u{201d} (deck_id {id}); entries about it say against: \
             \u{201c}{name}\u{201d}. The skill's section on it:\n{}",
            kotlin::trim(deck_skills::MATCHUP_STEP)
        )
    });
    let guide = deck.as_deref().and_then(|deck| guide(app, (deck, &named), &last, on));
    let style = style(app, &session.mode, deck.as_deref());
    let scope = policy::scope_on(app, about);
    let of_the_deck = guide.iter().map(|_| "guide").chain(style.iter().map(|_| "deck"));
    given.extend(
        of_the_deck.zip(deck.iter().cycle()).map(|(kind, deck)| KnowledgeReach::named([format!("{kind}:{deck}")])),
    );
    let notes = scope.and_then(|scope| {
        given.push(KnowledgeReach::notes(&scope));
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

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
    use neue_core::model::deck::Deck;

    use super::{App, Duels, PageId, on_the_page};
    use crate::builder::BuilderState;
    use crate::faces::Faces;
    use crate::pages::duel::net::Role;

    /// `TableOfOthersTest.aiIsHandedNoTableOfTwoPeople`.
    #[test]
    fn a_table_of_two_people_is_not_said_to_be_its_own() {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "abc", StoredGroups::default(), "2026-12-26");
        let mut app = App::new(builder, Faces::new());
        let seat = || SeatSetup { main: vec![900_000_001; 40], ..SeatSetup::default() };
        let header = DuelHeader { id: "own".into(), seats: vec![seat(), seat()], ..DuelHeader::default() };
        app.with(|duels: &mut Duels, _| duels.game = DuelGame::start(&header, 0).ok());
        assert!(on_the_page(&mut app, PageId::Duel).is_some_and(|said| said.starts_with("Duel on the table: turn 1")));
        app.with(|duels: &mut Duels, _| duels.net.role = Some(Role::Host));
        assert_eq!(on_the_page(&mut app, PageId::Duel), None);
    }
}
