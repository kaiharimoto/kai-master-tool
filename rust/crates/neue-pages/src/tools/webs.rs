//! Webs of decks and siding (`AiWebs`): a web read, built and changed, a deck's plans against it, and its Side Deck across the
//! field.

use neue_core::ai::card_words;
use neue_core::ai::compaction;
use neue_core::ai::lint::claim::{self, Claim};
use neue_core::ai::lint::rule;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind};
use neue_core::ai::questions::siding;
use neue_core::ai::siding_judge;
use neue_core::ai::tool_spec;
use neue_core::ai::web::one_line;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{DeckSiding, Matchup, SidePlan, Turn};
use neue_core::siding::side_chooser;
use neue_core::web::deck_web::{SOURCE_ESTIMATE, SOURCE_HAND, SOURCE_TOPS};
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::Miniz;
use neue_core::ydk::ydk_codec::YdkDocument;

use super::decks::{follow, open, stored};
use super::{Answer, Desk, Group, Reply, files, must, units};
use crate::ai::review;
use crate::library;
use crate::lint;
use crate::pages;
use crate::prep;
use crate::shell::{App, Held, PageId};
use crate::tray::{self, siding::Wanted};
use crate::webs::{self, Webs};

/// The tools for webs and siding.
pub(crate) struct WebTools;

type Said = Result<Answer, String>;

impl Group for WebTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let app = &mut *desk.app;
        // Every field a tool must have was asked for before it came here.
        let need = |key: &str| must(i, key);
        let whose =
            |app: &App| tool_spec::string(i, "deck_id").map(String::from).or_else(|| app.builder.deck_id.clone());
        let known = matches!(
            name,
            "list_webs"
                | "get_web"
                | "get_siding"
                | "side_coverage"
                | "side_choose"
                | "create_web"
                | "add_deck_to_web"
                | "set_web_entry"
                | "set_web_notes"
                | "remove_from_web"
                | "delete_web"
                | "set_siding_plan"
        );
        if !known {
            return None;
        }
        // The saved decks as they are now: another page may have changed them since the webs were last read.
        follow(app);
        let said = match name {
            "list_webs" => Ok(list_webs(app)),
            "get_web" => need("web_id").map(|id| get_web(app, id)),
            "get_siding" => need("deck_id").and_then(|id| get_siding(app, id, tool_spec::string(i, "against"))),
            "side_coverage" => side_coverage(app, whose(app).as_deref()),
            "side_choose" => side_choose(app, whose(app).as_deref()),
            "create_web" => {
                need("name").map(|name| create_web(app, &one_line::joined(name), tool_spec::string(i, "notes")))
            }
            "add_deck_to_web" => add_deck(app, i),
            "set_web_entry" => set_entry(app, i),
            "set_web_notes" => set_notes(app, i),
            "remove_from_web" => need("web_id").and_then(|web| remove(app, web, need("deck_id")?)),
            "delete_web" => need("web_id").and_then(|id| delete(app, id)),
            _ => set_plan(desk, i),
        };
        Some(said.into())
    }
}

fn no_deck_named() -> Answer {
    Answer::fail("Name a saved deck (deck_id), or open one in the builder.")
}

fn webs<R>(app: &mut App, read: impl FnOnce(&mut Webs, &mut App) -> R) -> R {
    app.with(read)
}

/// The web called `id`, copied, to be read while it is changed.
fn web(app: &mut App, id: &str) -> Option<neue_core::stored::generated::DeckWeb> {
    webs(app, |w, _| w.library().by_id(Some(id)).cloned())
}

/// Each card once with its copies, in the order first found.
fn counted(ids: &[CardId]) -> Vec<(CardId, usize)> {
    let mut out: Vec<(CardId, usize)> = Vec::new();
    for id in ids {
        match out.iter_mut().find(|(have, _)| have == id) {
            Some((_, n)) => *n += 1,
            None => out.push((*id, 1)),
        }
    }
    out
}

/// "3 Lantern Warden, 1 912345678".
fn named(cards: &CardIndex, counts: &[(CardId, usize)]) -> String {
    let one = |(id, n): &(CardId, usize)| {
        cards.by_id(*id).map_or_else(|| format!("{n} {}", id.0), |card| format!("{n} {}", card.name))
    };
    counts.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// `names(ids).ifEmpty { "nothing" }`.
pub(crate) fn names(cards: &CardIndex, ids: &[CardId]) -> String {
    if ids.is_empty() { "nothing".into() } else { named(cards, &counted(ids)) }
}

/// How long notes may be and still stand whole in an answer beside what else it says: longer, it is cut in its middle
/// ([`compaction::RESULT_CAP`]).
const TOLD_WHOLE: usize = compaction::RESULT_CAP - 1_000;

/// Why `now` is not written over what notes say: they are too long for [`replaced`] to tell whole, and Ai has read them with their middle
/// cut out too, so what it leaves out it may never have seen (LATER 61). None where they may be, or all of them stand in it.
pub(super) fn too_long(was: &str, now: Option<&str>) -> Option<String> {
    let long = kotlin::length(was);
    now.filter(|now| long > TOLD_WHOLE && !now.contains(was)).map(|_| {
        format!(
            "Nothing was changed. The notes there are {long} characters, more than an answer can hold whole, and there is no Undo for them: \
             what they say would be lost. Tell the person, who can shorten them or clear them first."
        )
    })
}

/// What notes said that `now` took the place of, for the answer: they may be the person's, and there is no Undo for them (B1312).
pub(super) fn replaced(was: &str, now: Option<&str>) -> String {
    if now.is_none_or(|now| now == was) || kotlin::is_blank(was) {
        return String::new();
    }
    format!(
        "\nThe notes before, which these took the place of: \u{201c}{was}\u{201d}. If the person wrote them, put back what \
         should stay."
    )
}

fn noted(notes: &[String]) -> String {
    if notes.is_empty() { String::new() } else { format!("\n{}", notes.join("\n")) }
}

// ---- reading -------------------------------------------------------------------------------------------------------

fn list_webs(app: &mut App) -> Answer {
    let lines: Vec<String> = webs(app, |w, _| {
        let entry = |e: &neue_core::stored::generated::WebEntry| {
            let name = w.deck(&e.deck_id).map_or_else(|| "?".to_string(), |d| d.entry.named());
            let share = e.share.map(|s| format!(" {s}%")).unwrap_or_default();
            format!("{name}{share}{}", if e.mine { " \u{2605}" } else { "" })
        };
        let line = |of: &neue_core::stored::generated::DeckWeb| {
            let entries: Vec<String> = of.entries.iter().map(entry).collect();
            format!("{} | {} | {} decks: {}", of.id, of.named(), of.entries.len(), entries.join("; "))
        };
        w.library().webs.iter().map(line).collect()
    });
    if lines.is_empty() {
        return Answer::ok("No webs yet. create_web makes one.", "No webs yet");
    }
    Answer::ok(lines.join("\n"), format!("Listed {} webs", lines.len()))
}

fn get_web(app: &mut App, id: &str) -> Answer {
    let Some(of) = web(app, id) else { return Answer::fail(format!("No web {id}. list_webs shows them.")) };
    let decks: Vec<Element> = webs(app, |w, app| {
        let cards = &app.builder.cards;
        let one = |e: &neue_core::stored::generated::WebEntry| {
            let deck = w.deck(&e.deck_id)?;
            let mut o = Object::default();
            o.put("deck_id", Element::string(e.deck_id.as_str()));
            o.put("name", Element::string(deck.entry.named().as_str()));
            if let Some(share) = e.share {
                o.put("share", Element::literal(share.to_string()));
            }
            if e.mine {
                o.put("mine", Element::literal("true"));
            }
            let mut top = counted(&deck.entry.deck.main);
            top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            top.truncate(10);
            o.put("headline", Element::string(named(cards, &top)));
            Some(Element::Object(o))
        };
        of.entries.iter().filter_map(one).collect()
    });
    let mut o = Object::default();
    o.put("id", Element::string(of.id.as_str()));
    o.put("name", Element::string(of.named().as_str()));
    o.put("notes", Element::string(of.notes.as_str()));
    o.put("decks", Element::Array(decks));
    o.put("total_share", Element::literal(of.total_share().to_string()));
    Answer::json(o, format!("Read the web \u{201c}{}\u{201d}", of.named()))
}

/// What is said of a plan kept beside the one that is sided by.
const SECOND: &str = " \u{2014} a second plan, which no page sides by; the person can remove it on Siding";

fn get_siding(app: &mut App, id: &str, against: Option<&str>) -> Said {
    let Some(s) = stored(app, id)? else { return Ok(Answer::fail(format!("No deck {id}."))) };
    let siding = webs::siding_of(app, &s);
    let second = webs(app, |w, app| w.in_use(app, &s).1);
    let asked = |m: &&Matchup| {
        against.is_none_or(|a| m.deck_id.as_deref() == Some(a) || kotlin::equals_ignore_case(&m.name, a))
    };
    let shown: Vec<&Matchup> = siding.matchups.iter().filter(asked).collect();
    let name = &s.entry.named();
    if shown.is_empty() {
        let of = against.map(|a| format!(" against {a}")).unwrap_or_default();
        return Ok(Answer::ok(format!("No siding plans for \u{201c}{name}\u{201d}{of} yet."), "No plans yet"));
    }
    let cards = &app.builder.cards;
    let turn = |m: &Matchup, t: Turn| {
        let p = m.plan(t);
        let why = if kotlin::is_blank(&p.note) { String::new() } else { format!(". Why: {}", p.note) };
        format!("  {}: out {}; in {}{why}", t.title(), names(cards, &p.out), names(cards, &p.into))
    };
    let said = |m: &&Matchup| {
        let linked = m.deck_id.as_ref().map(|id| format!(" (web deck {id})")).unwrap_or_default();
        let turns = Turn::ENTRIES.map(|t| turn(m, t)).join("\n");
        let beside = if second.iter().any(|(_, s)| s.id == m.id) { SECOND } else { "" };
        format!("Against {}{linked}{beside}:\n{turns}", m.name)
    };
    let text: Vec<String> = shown.iter().map(said).collect();
    Ok(Answer::ok(text.join("\n\n"), format!("Read the siding for \u{201c}{name}\u{201d}")))
}

fn side_coverage(app: &mut App, id: Option<&str>) -> Said {
    let s = id.map(|id| stored(app, id)).transpose()?.flatten();
    let Some(s) = s else { return Ok(no_deck_named()) };
    let c = webs(app, |w, app| w.coverage(app, &s));
    let name = &s.entry.named();
    if c.cards.is_empty() && c.unplanned.is_empty() {
        let content = format!("\u{201c}{name}\u{201d} has no Side Deck and no matchups to read.");
        return Ok(Answer::ok(content, "Nothing to cover"));
    }
    let cards = &app.builder.cards;
    let words = c.words(|id| cards.by_id(id).map_or_else(|| format!("#{}", id.0), |card| card.name.clone()));
    Ok(Answer::ok(
        format!("\u{201c}{name}\u{201d}\n{words}"),
        format!("Read \u{201c}{name}\u{201d}'s Side Deck across the field"),
    ))
}

fn side_choose(app: &mut App, id: Option<&str>) -> Said {
    let s = id.map(|id| stored(app, id)).transpose()?.flatten();
    let Some(s) = s else { return Ok(no_deck_named()) };
    prep::start(app);
    let name = &s.entry.named();
    let Some((suggestion, opponents)) = pages::side_choice(app, &s) else {
        return Ok(Answer::fail(format!(
            "\u{201c}{name}\u{201d} is in no web: put it in one with the decks it expects to face (Format)."
        )));
    };
    let cards = &app.builder.cards;
    let card = |code: i32| cards.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |card| card.name.clone());
    let who = |id: &str| opponents.iter().find(|o| o.id == id).map_or_else(|| id.to_string(), |o| o.name.clone());
    let words = side_chooser::words(&suggestion, card, who);
    Ok(Answer::ok(
        format!("\u{201c}{name}\u{201d}\n{words}"),
        format!("Chose a Side Deck for \u{201c}{name}\u{201d}'s field"),
    ))
}

// ---- building ------------------------------------------------------------------------------------------------------

fn create_web(app: &mut App, name: &str, notes: Option<&str>) -> Answer {
    let id = webs(app, |w, app| {
        let id = w.create(app, name);
        if let Some(notes) = notes {
            w.set_notes(app, &id, notes);
        }
        id
    });
    app.go(PageId::Format, None);
    let said = format!("Made the web \u{201c}{name}\u{201d}");
    Answer::ok(format!("{said} (id {id})."), said)
}

/// `shareSource`: what a share came from, as the web keeps it; none when it is not said.
pub(super) fn share_source(i: &Object) -> Option<&'static str> {
    let said = kotlin::lowercase(kotlin::trim(tool_spec::string(i, "share_source")?));
    [SOURCE_TOPS, SOURCE_ESTIMATE, SOURCE_HAND].into_iter().find(|s| *s == said)
}

fn add_deck(app: &mut App, i: &Object) -> Said {
    let string = |key: &str| tool_spec::string(i, key);
    let web_id = must(i, "web_id")?;
    let Some(of) = web(app, web_id) else { return Ok(Answer::fail(format!("No web {web_id}."))) };
    let (mut notes, mut kept) = (Vec::new(), String::new());
    let from = string("deck_id");
    let (name, document) = if let Some(id) = from {
        let Some(s) = stored(app, id)? else { return Ok(Answer::fail(format!("No deck {id}."))) };
        // The builder's copy when it is open there: its unsaved edits go in too.
        let deck = if open(app, Some(id)) { app.builder.deck.clone() } else { s.entry.deck.clone() };
        let extended = webs::extended_of(app, &s);
        let name = string("name").map_or_else(|| s.entry.named(), one_line::joined);
        kept = s.entry.notes;
        (name, YdkDocument { deck, extended, ..YdkDocument::default() })
    } else if let Some(text) = string("text") {
        let read = if let Some(read) = deck_exports::read_codes(text, &Miniz) {
            let name = string("name").map(one_line::joined).or(read.name).unwrap_or_else(|| "Deck".into());
            (name, read.parsed.document)
        } else {
            let (deck, problems) = card_words::deck_list(text, &app.builder.cards);
            notes = problems;
            if deck.total_cards() == 0 {
                return Ok(Answer::fail("No deck in that text."));
            }
            (string("name").unwrap_or("Deck").to_string(), YdkDocument { deck, ..YdkDocument::default() })
        };
        if let Some(why) = read.1.deck.too_many() {
            return Ok(Answer::fail(why));
        }
        read
    } else {
        return Ok(Answer::fail("Give deck_id (a library deck) or text (a decklist)."));
    };
    let id = webs(app, |w, app| w.add(app, web_id, &name, &document, &kept))?;
    if let Some(from) = from {
        crate::library::begins(app, &id);
        let folded = fold_into_web(app, from, &name, &of);
        files::or_say(app, &ai_memory::path(MemoryKind::Web, Some(&of.id)), folded)?;
        files::carry_learning(app, from, &id);
    }
    webs(app, |w, app| {
        if let Some(share) = tool_spec::int(i, "share") {
            w.share_from(app, web_id, &id, Some(share), share_source(i));
        }
        if tool_spec::bool(i, "mine") == Some(true) {
            w.star(app, web_id, &id, true);
        }
    });
    library::reread(app);
    let said = format!("Added \u{201c}{name}\u{201d} to \u{201c}{}\u{201d}", of.named());
    Ok(Answer::ok(format!("{said} as deck {id}.{}", noted(&notes)), said))
}

/// `foldIntoWeb`: a deck that joins a web takes its notes there, where the web's own are.
pub(crate) fn fold_into_web(
    app: &App,
    deck: &str,
    name: &str,
    of: &neue_core::stored::generated::DeckWeb,
) -> Result<(), String> {
    let Some(notes) = files::read(app, &ai_memory::path(MemoryKind::Deck, Some(deck))) else { return Ok(()) };
    let notes = ai_memory::parse(&notes);
    if notes.entries.is_empty() {
        return Ok(());
    }
    let path = ai_memory::path(MemoryKind::Web, Some(&of.id));
    let held = files::known(app, &path)?.map_or_else(
        || MemoryDoc::blank(&ai_memory::title(MemoryKind::Web, &of.named())),
        |text| ai_memory::parse(&text),
    );
    files::write(app, &path, &ai_memory::fold(&held, &notes, name).render())
}

fn set_entry(app: &mut App, i: &Object) -> Said {
    let (web_id, deck) = (must(i, "web_id")?, must(i, "deck_id")?);
    let Some(of) = web(app, web_id) else { return Ok(Answer::fail(format!("No web {web_id}."))) };
    if !of.has(deck) {
        return Ok(Answer::fail(format!("Deck {deck} is not in \u{201c}{}\u{201d}.", of.named())));
    }
    webs(app, |w, app| {
        if let Some(share) = tool_spec::int(i, "share") {
            w.share_from(app, web_id, deck, Some(share).filter(|s| *s >= 0), share_source(i));
        }
        if let Some(mine) = tool_spec::bool(i, "mine") {
            w.star(app, web_id, deck, mine);
        }
        if let Some(position) = tool_spec::int(i, "position") {
            w.move_to(app, web_id, deck, position);
        }
    });
    Ok(Answer::ok("Updated.", format!("Updated a deck in \u{201c}{}\u{201d}", of.named())))
}

fn set_notes(app: &mut App, i: &Object) -> Said {
    let web_id = must(i, "web_id")?;
    let Some(of) = web(app, web_id) else { return Ok(Answer::fail(format!("No web {web_id}."))) };
    if let Some(why) = too_long(&of.notes, tool_spec::string(i, "notes")) {
        return Ok(Answer::fail(why));
    }
    let name = tool_spec::string(i, "name").map(one_line::joined);
    webs(app, |w, app| {
        if let Some(name) = &name {
            w.rename(app, web_id, name);
        }
        if let Some(notes) = tool_spec::string(i, "notes") {
            w.set_notes(app, web_id, notes);
        }
    });
    Ok(Answer::ok(
        format!("Updated \u{201c}{}\u{201d}.{}", of.named(), replaced(&of.notes, tool_spec::string(i, "notes"))),
        format!("Updated the web \u{201c}{}\u{201d}", name.unwrap_or_else(|| of.named())),
    ))
}

fn remove(app: &mut App, web_id: &str, deck: &str) -> Said {
    let Some(of) = web(app, web_id) else { return Ok(Answer::fail(format!("No web {web_id}."))) };
    if !of.has(deck) {
        return Ok(Answer::fail(format!("Deck {deck} is not in \u{201c}{}\u{201d}.", of.named())));
    }
    webs(app, |w, app| w.remove(app, web_id, deck))?;
    library::reread(app);
    let name = of.named();
    Ok(Answer::ok(
        format!("Removed it from \u{201c}{name}\u{201d}."),
        format!("Removed a deck from \u{201c}{name}\u{201d}"),
    ))
}

fn delete(app: &mut App, web_id: &str) -> Said {
    let Some(of) = web(app, web_id) else { return Ok(Answer::fail(format!("No web {web_id}."))) };
    webs(app, |w, app| w.delete(app, web_id))?;
    library::reread(app);
    let name = of.named();
    Ok(Answer::ok(format!("Deleted \u{201c}{name}\u{201d}."), format!("Deleted the web \u{201c}{name}\u{201d}")))
}

// ---- a plan --------------------------------------------------------------------------------------------------------

/// The deck a word means, where it means one; or why it means none, in words.
type Meant = Result<Option<String>, String>;

/// The deck `against` means, for a plan of `deck`'s: by its id, or by its name in the web, or as a plan is linked to it. A second
/// plan would stand unused beside the first (B23).
fn opponent(app: &mut App, deck: &str, against: &str, siding: &DeckSiding) -> Result<Meant, String> {
    let named = |name: &str| kotlin::equals_ignore_case(kotlin::trim(name), kotlin::trim(against));
    let web = webs(app, |w, _| w.library().web_of(Some(deck)).cloned());
    if web.as_ref().is_some_and(|of| of.has(against)) {
        return Ok(Ok(Some(against.to_string())));
    }
    let mut called = Vec::new();
    for e in web.iter().flat_map(|of| &of.entries).filter(|e| e.deck_id != deck) {
        if stored(app, &e.deck_id)?.is_some_and(|d| named(&d.entry.named())) {
            called.push(e.deck_id.clone());
        }
    }
    if called.len() > 1 {
        let web = web.map(|of| of.named()).unwrap_or_default();
        return Ok(Err(format!(
            "{} decks of \u{201c}{web}\u{201d} are called \u{201c}{}\u{201d}: {}. Give the id of the one that is meant.",
            called.len(),
            kotlin::trim(against),
            called.join(", ")
        )));
    }
    if called.len() == 1 {
        return Ok(Ok(called.pop()));
    }
    let linked = siding.matchups.iter().rev().filter_map(|m| Some((m, m.deck_id.as_deref()?)));
    Ok(Ok(linked.filter(|(m, id)| *id == against || named(&m.name)).map(|(_, id)| id.to_string()).next()))
}

/// Whether a plan stands in `m` for `turn`: a why alone is one, for the person may write it before they choose a card (B1547).
fn stands(m: &Matchup, turn: Turn) -> bool {
    !m.plan(turn).is_empty()
}

/// Whether a plan stands where `set_siding_plan` with this input would put one on `deck`.
///
/// # Errors
///
/// It cannot be said, and why.
pub(crate) fn plan_stands(app: &mut App, deck: &str, i: &Object) -> Result<bool, String> {
    let Some(s) = stored(app, deck)? else { return Err(format!("No deck {deck}.")) };
    let against = must(i, "against")?;
    let turn = if tool_spec::string(i, "turn") == Some("second") { Turn::Second } else { Turn::First };
    let siding = webs::siding_of(app, &s);
    let opponent = opponent(app, deck, against, &siding)??;
    let there = siding.against(opponent.as_deref(), Some(against));
    Ok(there.is_some_and(|m| stands(m, turn)))
}

/// The deck `against` means for a rule on `deck`, as a siding plan would take it: its id, where the library has it, and its name.
///
/// # Errors
///
/// None is called so, or two are.
pub(super) fn across(app: &mut App, deck: &str, against: &str) -> Result<(String, String), String> {
    let Some(s) = stored(app, deck)? else { return Err(format!("no deck {deck}")) };
    let siding = webs::siding_of(app, &s);
    let id = opponent(app, deck, against, &siding)??;
    let there = siding.against(id.as_deref(), Some(against)).map(|m| m.name.clone());
    let name = match &id {
        Some(id) => stored(app, id)?.map(|o| o.entry.named()).or(there),
        None => there,
    };
    let name = name.ok_or_else(|| {
        format!("no deck is called \u{201c}{}\u{201d} in this deck\u{2019}s web or on Siding", units(against, 60))
    })?;
    Ok((id.unwrap_or_default(), name))
}

/// `deck`'s plan against `across` on `turn` as the rules read it, where it stands as Ai saved it.
///
/// # Errors
///
/// There is none, or it is the person's.
pub(super) fn plan_of_ais(app: &mut App, deck: &str, across: &(String, String), turn: Turn) -> Result<Claim, String> {
    let Some(s) = stored(app, deck)? else { return Err(format!("no deck {deck}")) };
    let siding = webs::siding_of(app, &s);
    let id = Some(across.0.as_str()).filter(|id| !id.is_empty());
    let there = siding.against(id, Some(&across.1)).filter(|m| m.plan(turn).sided());
    let there = there.ok_or_else(|| format!("no plan stands against {} for that turn", across.1))?;
    let (plan, place) = (there.plan(turn), lint::plan_at(&there.id, turn));
    let moves = lint::moves_of(&app.builder.cards, turn, plan);
    let rules = files::known_as(app, &rule::path(deck), rule::read)?;
    if !rules.is_ais(&place, &moves) {
        return Err(format!("the plan against {} is the person's own, or they changed it: ask them", across.1));
    }
    Ok(claim::of_plan((&across.0, &across.1), moves, &plan.note))
}

/// A siding plan that Claude at the desk wrote, and what stood there before it (B1859).
struct Written {
    deck: String,
    matchup: String,
    turn: Turn,
    plan: SidePlan,
    /// The matchup as it was; none where there was none.
    before: Option<Matchup>,
}

/// Those of this run of the app, one for a place: what is taken back is one's own last writing, and only while nobody has touched it since. A start
/// later nobody can say that, and the person is asked as of any plan that stands.
#[derive(Default)]
struct ClaudesPlans(Vec<Written>);

impl Held for ClaudesPlans {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// Claude's own plan at `there` taken back where it stands as it wrote it, and what was before put in its place. None where it is not its own, or was
/// touched since.
fn taken_back(
    app: &mut App,
    deck: &str,
    siding: &DeckSiding,
    there: &Matchup,
    turn: Turn,
) -> Result<Option<String>, String> {
    let own = app.with(|own: &mut ClaudesPlans, _| {
        let at = own.0.iter().position(|w| {
            (w.deck.as_str(), w.matchup.as_str(), w.turn) == (deck, there.id.as_str(), turn)
                && w.plan == *there.plan(turn)
        });
        at.map(|at| own.0.remove(at))
    });
    let Some(own) = own else { return Ok(None) };
    let plan = own.before.as_ref().map(|m| m.plan(turn).clone()).unwrap_or_default();
    let left = there.clone().with_plan(turn, plan);
    // The opponent came with the plan, and goes with it where nothing else was written of them.
    let goes = own.before.is_none() && !left.started() && left.covers == Matchup::default().covers;
    let next = if goes { siding.clone().remove(&there.id) } else { siding.clone().with_matchup(left) };
    if let Err(why) = webs(app, |w, app| w.save_siding(app, deck, &next)) {
        app.with(|all: &mut ClaudesPlans, _| all.0.push(own));
        return Err(why);
    }
    Ok(Some(format!("Taken back: your plan against {}, {}. No plan stands there now.", there.name, turn.words())))
}

fn set_plan(at: &mut Desk<'_>, i: &Object) -> Said {
    let id = must(i, "deck_id")?;
    let mut rules = match lint::of(at.app, id) {
        Ok(rules) => rules,
        Err(why) => return Ok(Answer::fail(why)),
    };
    let heard = lint::said_in(at.proof());
    rules.hears(at.app, &heard);
    let (app, caller) = (&mut *at.app, at.caller);
    let claude = caller.operator.is_some();
    let Some(s) = stored(app, id)? else { return Ok(Answer::fail(format!("No deck {id}."))) };
    let against = must(i, "against")?;
    let turn = if tool_spec::string(i, "turn") == Some("second") { Turn::Second } else { Turn::First };
    let siding = webs::siding_of(app, &s);
    let opponent = match opponent(app, id, against, &siding)? {
        Ok(opponent) => opponent,
        Err(two) => return Ok(Answer::fail(two)),
    };
    let name = match &opponent {
        Some(o) => {
            let linked = || siding.matchups.iter().find(|m| m.deck_id.as_ref() == Some(o)).map(|m| m.name.clone());
            stored(app, o)?.map(|o| o.entry.named()).or_else(linked)
        }
        None => None,
    };
    let name = name.unwrap_or_else(|| against.to_string());
    let deck = webs::deck_of(app, &s).clone();
    let existing = siding.against(opponent.as_deref(), Some(&name)).cloned();
    let nothing = ["out", "in"].iter().all(|key| tool_spec::strings(i, key).is_empty());
    if let Some(there) = existing.as_ref().filter(|m| claude && nothing && stands(m, turn))
        && let Some(said) = taken_back(app, id, &siding, there, turn)?
    {
        return Ok(Answer::ok(said, format!("Took back the siding vs {name}")));
    }
    let why = tool_spec::string(i, "why").map(String::from);
    let note = why.or_else(|| existing.as_ref().map(|m| m.plan(turn).note.clone())).unwrap_or_default();
    let cards = &app.builder.cards;
    // Judged whole before anything is written (B1391): what could be used of a wrong plan was saved over the one that was there.
    let plan = match siding_judge::judge(&deck, &tool_spec::strings(i, "out"), &tool_spec::strings(i, "in"), cards) {
        Ok(plan) => SidePlan { note, ..plan },
        Err(problems) => return Ok(Answer::fail(siding_judge::refusal(&problems))),
    };
    // Then by the rules made of Ai's mistakes, which speak last.
    let moves = lint::moves_of(cards, turn, &plan);
    let across = (opponent.as_deref().unwrap_or_default(), name.as_str());
    let refused = rules.asks(app, &claim::of_plan(across, moves.clone(), &plan.note));
    rules.keep(app, "siding", &lint::call(caller, id, "set_siding_plan", i))?;
    if !refused.is_empty() {
        return Ok(Answer::fail(format!("Not saved, and the plan that was there stays: {}", refused.join(" "))));
    }
    // One that stands is the person's to change, whoever made it: they are shown both, and nothing is written meanwhile.
    if let Some(there) = existing.as_ref().filter(|m| stands(m, turn)) {
        let print = super::print(&app.builder.cards, &deck);
        let canonical = |id: CardId| card_identity::canonical(id, |id| app.builder.cards.by_id(id));
        let going = turn.words();
        if siding::same(there.plan(turn), &plan, &canonical) {
            let said = format!("That plan stands already against {name}, {going}: nothing is changed.");
            return Ok(Answer::ok(said, format!("The siding vs {name} stands already")));
        }
        let (by, outside) = (super::questions::asker(at), caller.outside.clone());
        let wanted = Wanted { deck: id, print, matchup: there, turn, next: &plan, by, outside };
        return Ok(match tray::siding::asks(at.app, &wanted) {
            Ok(said) if claude => {
                let more = "Only the owner answers it, in the app; held_questions shows it. A plan of your own writing that nobody has touched \
                            since you take back by this call with no out and no in, and then write anew.";
                Answer::ok(
                    format!("{said} {more}"),
                    format!("Asks you before it changes the siding vs {name}, {going}"),
                )
            }
            Ok(said) => Answer::ok(said, format!("Asks you before it changes the siding vs {name}, {going}")),
            Err(why) => Answer::fail(why),
        });
    }
    let cards = &app.builder.cards;
    let (out, into) = (names(cards, &plan.out), names(cards, &plan.into));
    let counts = (plan.out.len(), plan.into.len());
    let made = || Matchup { id: webs::new_matchup(), name: name.clone(), deck_id: opponent, ..Matchup::default() };
    let before = existing.clone();
    let matchup = existing.unwrap_or_else(made).with_plan(turn, plan);
    let own =
        Written { deck: id.to_string(), matchup: matchup.id.clone(), turn, plan: matchup.plan(turn).clone(), before };
    // Known for Ai's by it while it stands unchanged. Not written, it is only not offered to be marked wrong.
    rules.saved(app, &lint::plan_at(&matchup.id, turn), &moves);
    let next = siding.with_matchup(matchup);
    webs(app, |w, app| w.save_siding(app, id, &next))?;
    review::taught(app, caller, |lesson| lesson.sided(format!("{} against {name}", s.entry.named())));
    let back = if claude {
        app.with(|all: &mut ClaudesPlans, _| {
            all.0.retain(|w| (w.deck.as_str(), w.matchup.as_str(), w.turn) != (id, own.matchup.as_str(), turn));
            all.0.push(own);
        });
        " Until somebody touches it you may take it back: this call again with no out and no in."
    } else {
        ""
    };
    let going = kotlin::lowercase(turn.title());
    Ok(Answer::ok(
        format!("{} against {name}, {going}: out {out}; in {into}.{back}", s.entry.named()),
        format!("Siding vs {name} ({going}): \u{2212}{} +{}", counts.0, counts.1),
    ))
}
