//! Looking at the app, its decks and its cards (`AiDeckTools`: `app_state`, `list_decks`, `get_deck`, `validate_deck`,
//! `search_cards`, `similar_cards`, `card_info`, `compare_versions`).

use std::collections::HashMap;
use std::task::Poll;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::tool_spec;
use neue_core::cards::banlists::BanlistMatch;
use neue_core::deck::ban_source::BanSource;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::deck_validator::{self, DeckValidation, IssueSeverity};
use neue_core::deck::deck_versions::{self, DeckVersion};
use neue_core::deck::legality;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::card::{Attribute, BanStatus, Card, CardCategory, CardId, Format};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::prep::matchup_ledger::{self, ByVersion};
use neue_core::search::card_filter::{CardFilter, CardSort};
use neue_core::search::card_index::CardIndex;
use neue_core::search::card_likeness::{self, Room};
use neue_core::search::effect_kinds::{self, EffectKind};
use neue_core::search::search_query::SearchScope;
use neue_core::stored::generated::DeckWeb;
use neue_store::decks::{self, StoredDeck};

use super::policy::page_name;
use super::{Answer, Desk, Group, Reply, units};
use crate::banlists::{self, Banlists, Lists};
use crate::builder::BuilderState;
use crate::library::{self, of_entry};
use crate::prep::{self, Prep};
use crate::saved_groups;
use crate::shell::App;
use crate::webs::Webs;
use crate::work::{Came, Work};

/// The tools that look.
pub(super) struct Decks;

/// `CardLikeness.similar`'s own floor.
const LIKE_FLOOR: f64 = 0.2;

type Said = Result<Answer, String>;

impl Group for Decks {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let string = |key: &str| tool_spec::string(i, key);
        let kept = desk.caller.within.kept_lists;
        let app = &mut *desk.app;
        Some(match name {
            "app_state" => app_state(app).into(),
            "list_decks" => list_decks(app, string("query")).into(),
            "get_deck" => get_deck(app, string("deck_id")).into(),
            "validate_deck" => validate(app, kept, string("deck_id"), string("format"), string("as_of")),
            "search_cards" => search_cards(&app.builder, i).into(),
            "similar_cards" => similar_cards(app, i),
            "card_info" => card_info(&app.builder, &tool_spec::strings(i, "cards")).into(),
            "compare_versions" => compare_versions(app, i).into(),
            _ => return None,
        })
    }
}

/// The deck called `id` as it is kept.
pub(crate) fn stored(app: &App, id: &str) -> Result<Option<StoredDeck>, String> {
    let read = app.library.as_deref().map(|library| decks::by_id(library, id)).transpose();
    Ok(read.map_err(|why| why.to_string())?.flatten())
}

/// What a write for a deck that is not in the library is answered (`DECK_IS_GONE`).
pub(crate) const DECK_IS_GONE: &str =
    "That deck is not in the library any more, so nothing is kept for it: nothing was written.";

/// `deckIsGone(id)`: whether the library has no such deck; one that cannot be read is not taken for gone.
pub(crate) fn is_gone(app: &App, id: &str) -> bool {
    app.library.as_deref().is_some_and(|library| matches!(decks::by_id(library, id), Ok(None)))
}

/// The kept decks and webs as they are now, for whoever reads them through the pages' holders.
pub(crate) fn follow(app: &mut App) {
    app.with(|webs: &mut Webs, app| webs.follow(app));
}

/// Whether the call is about the deck on the builder: it names none, or that one.
pub(super) fn open(app: &App, id: Option<&str>) -> bool {
    id.is_none() || id == app.builder.deck_id.as_deref()
}

fn sizes(deck: &Deck) -> String {
    format!("main {}, extra {}, side {}", deck.main.len(), deck.extra.len(), deck.side.len())
}

// ---- looking -------------------------------------------------------------------------------------------------------

fn app_state(app: &mut App) -> Answer {
    let mut o = Object::default();
    let state = &app.builder;
    o.put("page", Element::string(page_name(app.page())));
    o.put("device", Element::string(state.form.word()));
    o.put("format", Element::string(state.format.name()));
    let selected = state.selection.as_ref().and(state.inspected()).map(|card| card.name.clone());
    let size = state.cards.size();
    let open = open_json(app);
    o.put("open_deck", Element::Object(open));
    if let Some(name) = selected {
        o.put("selected_card", Element::string(name));
    }
    let webs = app.with(|webs: &mut Webs, _| {
        let said = |w: &DeckWeb| format!("{} (id {}, {} decks)", w.named(), w.id, w.entries.len());
        webs.library().webs.iter().map(|w| Element::string(said(w))).collect()
    });
    o.put("webs", Element::Array(webs));
    o.put("card_pool", Element::string(format!("{size} cards")));
    Answer::json(o, "Looked at the app")
}

fn list_decks(app: &mut App, query: Option<&str>) -> Said {
    let mut all =
        app.library.as_deref().map(decks::all).transpose().map_err(|why| why.to_string())?.unwrap_or_default();
    all.sort_by_key(|d| std::cmp::Reverse(d.entry.updated_at));
    let q = query.map(kotlin::lowercase);
    let cards = &app.builder.cards;
    let holds = |d: &StoredDeck, q: &str| {
        let deck = &d.entry.deck;
        kotlin::lowercase(&d.entry.named()).contains(q)
            || deck
                .main
                .iter()
                .chain(&deck.extra)
                .chain(&deck.side)
                .any(|id| cards.by_id(*id).is_some_and(|card| kotlin::lowercase(&card.name).contains(q)))
    };
    all.retain(|d| q.as_deref().is_none_or(|q| holds(d, q)));
    let opened = app.builder.deck_id.clone();
    let lines: Vec<String> = app.with(|webs: &mut Webs, _| {
        let line = |d: &StoredDeck| {
            let (entry, deck) = (&d.entry, &d.entry.deck);
            let web =
                webs.library().web_of(Some(&entry.id)).map(|w| format!(" | web: {}", w.named())).unwrap_or_default();
            let open = if Some(&entry.id) == opened.as_ref() { " | open" } else { "" };
            let counts = format!("{}/{}/{}", deck.main.len(), deck.extra.len(), deck.side.len());
            format!("{} | {} | {counts}{web}{open}", entry.id, entry.named())
        };
        all.iter().map(line).collect()
    });
    let content = if lines.is_empty() {
        format!("No decks{}.", q.map(|q| format!(" matching \u{201c}{q}\u{201d}")).unwrap_or_default())
    } else {
        format!("id | name | main/extra/side\n{}", lines.join("\n"))
    };
    Ok(Answer::ok(content, format!("Listed {} decks", lines.len())))
}

/// `counted`: each card once, with its copies, in the deck's order.
fn counted(cards: &CardIndex, ids: &[CardId]) -> Element {
    let mut counts: Vec<(CardId, usize)> = Vec::new();
    for id in ids {
        match counts.iter_mut().find(|(have, _)| have == id) {
            Some((_, n)) => *n += 1,
            None => counts.push((*id, 1)),
        }
    }
    let said = |(id, n): &(CardId, usize)| {
        let name = cards.by_id(*id).map_or("unknown card", |card| card.name.as_str());
        Element::string(format!("{n} {name} ({})", id.0))
    };
    Element::Array(counts.iter().map(said).collect())
}

/// What a deck is shown to Ai from.
struct Shown<'a> {
    id: Option<&'a str>,
    name: &'a str,
    deck: &'a Deck,
    groups: &'a DeckGroups,
    /// Whether it is on the builder.
    open: bool,
    /// The web it is in.
    web: Option<String>,
}

/// `deckJson`.
fn deck_json(state: &BuilderState, of: &Shown<'_>) -> Object {
    let mut o = Object::default();
    o.put("id", Element::string(of.id.unwrap_or("unsaved")));
    o.put("name", Element::string(of.name));
    if of.open {
        o.put("open", Element::literal("true"));
        if state.dirty {
            o.put("unsaved_changes", Element::literal("true"));
        }
    }
    // Checked as the builder checks: the day and list chosen, or Genesys.
    let rules = state.rules();
    let v = validation(state, of.deck);
    // With no pool every card would be one nobody knows, and a good deck told as forty problems (B1014).
    let waits = state.unjudged_of(of.deck);
    match waits {
        Some(waits) => o.put("not_checked_yet", Element::string(waits)),
        None => o.put(format!("legal_{}", state.format.name()), Element::literal(v.is_legal().to_string())),
    }
    if !rules.is_default() {
        o.put("checked_against", Element::string(rules.words()));
    }
    if waits.is_none() && !v.issues.is_empty() {
        o.put("issues", Element::Array(v.issues.iter().map(|i| Element::string(i.message.as_str())).collect()));
    }
    o.put("main", counted(&state.cards, &of.deck.main));
    o.put("extra", counted(&state.cards, &of.deck.extra));
    o.put("side", counted(&state.cards, &of.deck.side));
    if let Some(web) = &of.web {
        o.put("web", Element::string(web.as_str()));
    }
    if !of.groups.is_empty() {
        let group = |g: &neue_core::deck::deck_groups::DeckGroup| {
            let held = of.groups.assignments.iter().filter(|(_, id)| *id == g.id);
            let mut names: Vec<&str> =
                held.filter_map(|(card, _)| state.cards.by_id(*card)).map(|card| card.name.as_str()).collect();
            names.sort_by(|a, b| kotlin::compare(a, b));
            // A card in two artworks is one card of the group.
            names.dedup();
            let mut o = Object::default();
            o.put("name", Element::string(g.name.as_str()));
            o.put("cards", Element::Array(names.into_iter().map(Element::string).collect()));
            Element::Object(o)
        };
        o.put("groups", Element::Array(of.groups.ordered().into_iter().map(group).collect()));
    }
    o
}

/// The web a deck is in, as it is said.
fn web_said(app: &mut App, id: Option<&str>) -> Option<String> {
    app.with(|webs: &mut Webs, _| webs.library().web_of(id).map(|w| format!("{} (id {})", w.named(), w.id)))
}

fn open_json(app: &mut App) -> Object {
    let id = app.builder.deck_id.clone();
    let web = web_said(app, id.as_deref());
    let state = &app.builder;
    let groups = &state.groups.groups;
    deck_json(state, &Shown { id: id.as_deref(), name: &state.named(), deck: &state.deck, groups, open: true, web })
}

fn no_deck(id: &str) -> Answer {
    Answer::fail(format!("No deck {id}. list_decks shows the ids."))
}

fn get_deck(app: &mut App, id: Option<&str>) -> Said {
    let read = |name: &str| format!("Read \u{201c}{name}\u{201d}");
    let Some(id) = id.filter(|_| !open(app, id)) else {
        return Ok(Answer::json(open_json(app), read(&app.builder.named())));
    };
    let Some(s) = stored(app, id)? else { return Ok(no_deck(id)) };
    let groups = saved_groups::of(&app.builder.cards, &s.entry.deck, s.extended.as_ref());
    let web = web_said(app, Some(id));
    let shown = Shown { id: Some(id), name: &s.entry.named(), deck: &s.entry.deck, groups: &groups, open: false, web };
    Ok(Answer::json(deck_json(&app.builder, &shown), read(&s.entry.named())))
}

/// A deck against the rules in force.
pub(super) fn validation(state: &BuilderState, deck: &Deck) -> DeckValidation {
    state.rules().validate(deck, |id| state.cards.by_id(id), &state.today)
}

/// The errors of a check, in the words of what is wrong.
pub(super) fn errors(v: &DeckValidation) -> Vec<&str> {
    v.issues.iter().filter(|i| i.severity == IssueSeverity::Error).map(|i| i.message.as_str()).collect()
}

fn severity(s: IssueSeverity) -> &'static str {
    if s == IssueSeverity::Error { "error" } else { "warning" }
}

/// What a deck checked against `rules` is told as, and what the chat says of it when that is `short`.
fn checked(name: &str, deck: &Deck, v: &DeckValidation, rules: &str, (legal, bad): (&str, &str)) -> Answer {
    let content = if v.issues.is_empty() {
        format!("\u{201c}{name}\u{201d} is legal in {rules}: {}.", sizes(deck))
    } else {
        let line = |i: &deck_validator::DeckIssue| format!("- {}: {}", severity(i.severity), i.message);
        let lines: Vec<String> = v.issues.iter().map(line).collect();
        format!("\u{201c}{name}\u{201d} in {rules}:\n{}", lines.join("\n"))
    };
    let summary = if v.is_legal() {
        format!("\u{201c}{name}\u{201d} is legal {legal}")
    } else {
        format!("\u{201c}{name}\u{201d}: {} problems {bad}", errors(v).len())
    };
    Answer::ok(content, summary)
}

fn validate(app: &mut App, kept: bool, id: Option<&str>, format: Option<&str>, as_of: Option<&str>) -> Reply {
    let found = if open(app, id) {
        Ok(Some((app.builder.named(), app.builder.deck.clone())))
    } else {
        stored(app, id.unwrap_or_default()).map(|s| s.map(|s| (s.entry.named(), s.entry.deck)))
    };
    let (name, deck) = match found {
        Ok(Some(found)) => found,
        Ok(None) => return Answer::fail(format!("No deck {}.", id.unwrap_or("null"))).into(),
        Err(why) => return Reply::Threw(why),
    };
    let state = &app.builder;
    if let Some(waits) = state.unjudged_of(&deck) {
        let why = format!("\u{201c}{name}\u{201d} is not checked yet: {waits}. Try again once the cards are here.");
        return Answer::fail(why).into();
    }
    let named = format.and_then(|w| Format::ENTRIES.iter().find(|f| kotlin::equals_ignore_case(f.name(), w)));
    let f = named.copied().unwrap_or(state.format);
    let day = as_of.map(kotlin::trim).filter(|day| !day.is_empty());
    if day.is_none() && format.is_none() {
        // Asked plainly: as the builder and get_deck check it, a chosen day, Genesys and what is out yet included.
        let words = state.rules().words();
        let on = format!("in {words}");
        return checked(&name, &deck, &validation(state, &deck), &words, (&on, &on)).into();
    }
    let Some(day) = day else {
        let v = deck_validator::validate(&deck, |id| state.cards.by_id(id), f, None, None);
        let on = format!("in {}", f.name());
        return checked(&name, &deck, &v, f.name(), (&on, &on)).into();
    };
    // As of a day: that day's Forbidden & Limited list, and the cards released by then.
    let (day, asked) = (day.to_string(), day.to_string());
    list_on(app, f, &asked, kept, move |app, dated| {
        let dated = match dated {
            Ok(dated) => dated,
            Err(why) => return Answer::fail(why).into(),
        };
        let state = &app.builder;
        let limits: &dyn BanSource = &dated.list;
        let v = deck_validator::validate(&deck, |id| state.cards.by_id(id), f, Some(&day), Some(limits));
        let title = &dated.list.list.title;
        let on = format!("{} on {} (the {title}, from Yugipedia, CC BY-SA)", f.name(), legality::readable(&day));
        let short = format!("on the {title}");
        let mut answer = checked(&name, &deck, &v, &on, (&short, &short));
        if let Some(note) = &dated.note {
            answer.content += &format!("\n{note}");
        }
        answer.into()
    })
}

/// `AiBanlist.Dated`: a day's list, matched to the pool, and what is said of it when it could not be refreshed.
pub(super) struct Dated {
    pub list: BanlistMatch,
    pub note: Option<String>,
}

/// What is said after what may not reach outside.
const NOT_OUTSIDE: &str = "reaching outside the app is not allowed here.";

/// `AiBanlist.listOn`: the region's list in force on a day, read again first when that is due, or as it is `kept` where nothing
/// may be asked for; then `then`.
pub(super) fn list_on(
    app: &mut App,
    region: Format,
    day: &str,
    kept: bool,
    then: impl FnOnce(&mut App, Result<Dated, String>) -> Reply + 'static,
) -> Reply {
    if !legality::is_date(day) {
        return then(app, Err(format!("as_of is a day, yyyy-MM-dd (it was \u{201c}{day}\u{201d}).")));
    }
    let day = day.to_string();
    let read = move |app: &mut App, lists: Lists| {
        let dated = match &lists.history {
            None if kept => Err(format!("No {} lists are kept on this device yet, and {NOT_OUTSIDE}", region.name())),
            None => Err(unread(region, &lists)),
            Some(history) => match history.as_of(&day) {
                None => Err(before(history, &day)),
                Some(list) => {
                    let cards = &app.builder.cards;
                    let list = list.matched(&|name: &str| cards.by_name(name));
                    let here = || format!("(These are the lists kept on this device, not read again: {NOT_OUTSIDE})");
                    let note = if kept { Some(here()) } else { lists.problem.as_deref().map(stale) };
                    Ok(Dated { list, note })
                }
            },
        };
        then(app, dated)
    };
    if kept {
        let lists = app.with(|b: &mut Banlists, _| b.kept(region));
        return read(app, lists);
    }
    lists_of(app, region, read)
}

/// `h.banlists.ensure(region)`: the region's lists, read again first when that is due; then `then`.
pub(super) fn lists_of(app: &mut App, region: Format, then: impl FnOnce(&mut App, Lists) -> Reply + 'static) -> Reply {
    banlists::ask(app, region);
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app: &mut App| {
        banlists::ask(app, region);
        let Some(lists) = app.held::<Banlists>().and_then(|b| b.of(region)).cloned() else { return Poll::Pending };
        then.take().map_or(Poll::Pending, |then| Poll::Ready(then(app, lists)))
    }))
}

/// Why there are none.
pub(super) fn unread(region: Format, lists: &Lists) -> String {
    let why = lists.problem.as_deref().unwrap_or_default();
    kotlin::trim(&format!("The {} lists could not be read from Yugipedia. {why}", region.name())).to_string()
}

pub(super) fn before(history: &neue_core::cards::banlists::BanlistHistory, day: &str) -> String {
    let region = history.region.name();
    let first = history.lists().first();
    let (title, start) = first.map(|l| (l.title.as_str(), l.start.as_str())).unwrap_or_default();
    format!(
        "No {region} list was in force on {}: the first kept is {title}, from {}.",
        legality::readable(day),
        legality::readable(start)
    )
}

pub(super) fn stale(problem: &str) -> String {
    format!("(The lists could not be refreshed just now, so these are the ones kept: {problem})")
}

/// `similar_cards`: cards like a card, or more for a group's role, only what the rules in force let in.
fn similar_cards(app: &mut App, i: &Object) -> Reply {
    let limit = usize::try_from(tool_spec::int(i, "limit").unwrap_or(12).clamp(1, 30)).unwrap_or(1);
    let state = &app.builder;
    let (cards, deck, groups) = (&state.cards, &state.deck, &state.groups.groups);
    let every: Vec<CardId> = deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect();
    let (targets, label): (Vec<&Card>, String) = if let Some(n) = tool_spec::string(i, "card") {
        let Some(card) = cards.by_name(n) else {
            return Answer::fail(format!("No card named \u{201c}{n}\u{201d}.")).into();
        };
        (vec![card], card.name.clone())
    } else if let Some(n) = tool_spec::string(i, "group") {
        let Some(g) = groups.groups.iter().find(|g| kotlin::equals_ignore_case(&g.name, n)) else {
            return Answer::fail(format!("No group called \u{201c}{n}\u{201d} in \u{201c}{}\u{201d}.", state.named()))
                .into();
        };
        let mut of: Vec<&Card> = Vec::new();
        for id in every.iter().filter(|id| groups.group_of(**id) == Some(&g.id)) {
            if let Some(card) = cards.by_id(*id)
                && !of.iter().any(|have| have.id == card.id)
            {
                of.push(card);
            }
        }
        (of, format!("the group {}", g.named()))
    } else {
        return Answer::fail("Name a card or a group.").into();
    };
    if targets.is_empty() {
        return Answer::fail("That group holds no cards.").into();
    }
    let rules = state.rules();
    let mut held: HashMap<CardId, i32> = HashMap::new();
    for id in &every {
        *held.entry(card_identity::canonical(*id, |id| cards.by_id(id))).or_default() += 1;
    }
    let freed = match targets.as_slice() {
        [only] if held.contains_key(&only.id) => only.genesys_points.unwrap_or(0),
        _ => 0,
    };
    let left = rules.points(deck, |id| cards.by_id(id)).map(|p| p.cap.wrapping_sub(p.points).wrapping_add(freed));
    // What the rules let in is asked here, which is quick; how alike they are is worked out away from the window.
    let room = Room { rules: Some(&rules), today: state.today.clone(), points_left: left, held };
    let pool: Vec<Card> = cards.cards().iter().filter(|card| room.admits(card)).cloned().collect();
    let targets: Vec<Card> = targets.into_iter().cloned().collect();
    let words = Words::of(&rules);
    let name = state.named();
    let begun = Work::begin("alike", app.waker.clone(), move |_, tell| {
        let targets: Vec<&Card> = targets.iter().collect();
        let open = Room { rules: None, today: String::new(), points_left: None, held: HashMap::new() };
        let like = card_likeness::similar(&targets, &pool, &open, limit, LIKE_FLOOR);
        tell.say(like.into_iter().map(|l| (l.card.clone(), l.score)).collect::<Vec<_>>());
    });
    let work = match begun {
        Ok(work) => work,
        Err(why) => return Reply::Threw(why),
    };
    Reply::Waits(Box::new(move |_| match work.next() {
        None => Poll::Pending,
        Some(Came::Found(found)) => Poll::Ready(alike(&found, &label, &name, &words).into()),
        Some(Came::Died(why)) => Poll::Ready(Reply::Threw(why)),
        Some(Came::Over) => Poll::Ready(Reply::Threw("it ended without a word".into())),
    }))
}

/// What the rules in force are called where cards alike are listed.
struct Words {
    list: String,
    cap: Option<i32>,
}

impl Words {
    fn of(rules: &DeckRules) -> Self {
        let list = rules.list_name.clone().unwrap_or_else(|| "the rules in force".into());
        Words { list, cap: rules.genesys_cap }
    }
}

fn alike(found: &[(Card, f64)], label: &str, deck: &str, rules: &Words) -> Answer {
    if found.is_empty() {
        let content = format!("Nothing like {label} that the rules in force let into \u{201c}{deck}\u{201d}.");
        return Answer::ok(content, "Nothing alike");
    }
    let line = |(card, score): &(Card, f64)| {
        let points = card.genesys_points.filter(|_| rules.cap.is_some());
        let points = points.map(|p| format!(" \u{b7} {p} points")).unwrap_or_default();
        #[allow(clippy::cast_possible_truncation)] // `toInt()`: a score is between nothing and one.
        let of = (score * 100.0) as i32;
        format!("- {} ({of}){points} \u{2014} {}", card.name, card.type_name)
    };
    let within = rules.cap.map(|cap| format!(", within the Genesys points left of {cap}")).unwrap_or_default();
    let head = format!(
        "Cards like {label}, the most alike first (likeness 0\u{2013}100 by effect kinds, what the card is, archetype and text; legal under {}{within}):",
        rules.list
    );
    let lines: Vec<String> = found.iter().map(line).collect();
    Answer::ok(format!("{head}\n{}", lines.join("\n")), format!("Found {} cards like {label}", found.len()))
}

/// `compare_versions`: a deck's versions and the ledger's games at each, or two of them side by side.
fn compare_versions(app: &mut App, i: &Object) -> Said {
    let Some(id) = tool_spec::string(i, "deck_id").map(String::from).or_else(|| app.builder.deck_id.clone()) else {
        return Ok(Answer::fail("Name a saved deck (deck_id), or open one in the builder."));
    };
    let Some(s) = stored(app, &id)? else { return Ok(Answer::fail(format!("No deck {id}."))) };
    follow(app);
    // The deck as it stands is a version too, kept now if a save outside the builder made it.
    let versions = {
        let cards = &app.builder.cards;
        let by_id = |id: CardId| cards.by_id(id);
        let known: Option<deck_versions::Cards<'_, '_>> = if cards.size() > 0 { Some(&by_id) } else { None };
        let kept = app.folder.as_ref().map(|root| {
            library::record(root, &of_entry(&s.entry), known);
            library::versions(root, &id)
        });
        kept.unwrap_or_default()
    };
    let (read, counted) = app.with(|prep: &mut Prep, app| {
        let webs = app.held::<Webs>().map(Webs::library).cloned().unwrap_or_default();
        let event = prep.active().filter(|e| e.deck_id.as_deref() == Some(&id)).and_then(|e| e.web_id.clone());
        let web = webs.by_id(event.as_deref()).or_else(|| webs.webs.iter().find(|w| w.entry(&id).is_some()));
        let counted: Vec<String> = if tool_spec::bool(i, "all_sources") == Some(true) {
            matchup_ledger::OTHERS.iter().map(ToString::to_string).collect()
        } else {
            prep.doc().sources.clone()
        };
        prep.look_again();
        let mut read = prep.read_ledger(app, Some(&id), web);
        let sources: Vec<&str> = counted.iter().map(String::as_str).collect();
        read.games = matchup_ledger::select(&read.all, &sources);
        (read, counted)
    });
    let games: Vec<_> = read.games.iter().filter(|g| g.round.is_none()).cloned().collect();
    let told = Versions {
        deck: &s.entry.deck,
        name: &s.entry.named(),
        all: &versions,
        zone: app.zone,
        by: matchup_ledger::by_version(&games),
        cards: &app.builder.cards,
    };
    let (from, to) = (tool_spec::string(i, "from"), tool_spec::string(i, "to"));
    let content = if from.is_none() && to.is_none() {
        let of = |id: &str| app.folder.as_ref().map(|root| library::versions(root, id)).unwrap_or_default();
        let parent = deck_versions::lineage(&id, of).into_iter().next();
        let parent = parent.map(|(deck, print)| {
            let at = deck_versions::name_of(Some(&print), &of(&deck));
            format!("Duplicated from deck {deck} at its {at}: its games at that list count here too.\n")
        });
        told.every(&prep::ledger_words(&read, &counted), &parent.unwrap_or_default())
    } else {
        match told.two(from.unwrap_or("previous"), to.unwrap_or("now")) {
            Ok(content) => content,
            Err(why) => return Ok(Answer::fail(why)),
        }
    };
    let summary = format!("Read the versions of \u{201c}{}\u{201d}", s.entry.named());
    Ok(Answer::ok(kotlin::trim(&content), summary))
}

/// A deck's versions and the games at each, to be told.
struct Versions<'a> {
    deck: &'a Deck,
    name: &'a str,
    all: &'a [DeckVersion],
    zone: fn(i64) -> i64,
    by: Vec<ByVersion>,
    cards: &'a CardIndex,
}

impl Versions<'_> {
    fn now(&self) -> String {
        self.print(self.deck)
    }

    fn print(&self, deck: &Deck) -> String {
        print(self.cards, deck)
    }

    fn changes(&self, from: &DeckVersion, to: &DeckVersion, most: usize) -> String {
        let by_id = |id: CardId| self.cards.by_id(id);
        let known: Option<deck_versions::Cards<'_, '_>> = if self.cards.size() > 0 { Some(&by_id) } else { None };
        let changes = deck_versions::changes(&from.deck(), &to.deck(), known);
        let name = |id: CardId| self.cards.by_id(id).map_or_else(|| format!("#{}", id.0), |card| card.name.clone());
        deck_versions::words(&changes, name, most)
    }

    fn label(&self, v: &DeckVersion) -> String {
        let at = deck_versions::name_of(Some(&v.print), self.all);
        let now = if v.print == self.now() { " (now)" } else { "" };
        let label = if kotlin::is_blank(&v.label) { String::new() } else { format!(" \u{2014} {}", v.label) };
        format!("{at}{now}, saved {}{label}", library::day_of(v.at, self.zone))
    }

    fn at(&self, print: Option<&str>) -> Option<&ByVersion> {
        // `associateBy`: the last of a print wins, and there is one of each.
        self.by.iter().rev().find(|b| b.print.as_deref() == print)
    }

    fn rates(&self, print: Option<&str>) -> String {
        self.at(print).map_or_else(
            || "no games".to_string(),
            |b| {
                format!(
                    "{}; going first {}, second {}",
                    matchup_ledger::rate_words(b.all),
                    matchup_ledger::rate_words(b.first),
                    matchup_ledger::rate_words(b.second)
                )
            },
        )
    }

    /// Every version and its games.
    fn every(&self, counted: &str, parent: &str) -> String {
        let numbered = deck_versions::numbered(self.all);
        let count = self.all.len();
        let word = if count == 1 { "version" } else { "versions" };
        let mut out = format!(
            "\u{201c}{}\u{201d} has {count} {word} (a new one each time the Main or Extra Deck changes by card). Games: {counted}\n",
            self.name
        );
        for (_, v) in &numbered {
            let from = deck_versions::changed_from(v, self.all);
            let change = from.map(|(n, p)| format!(". From v{n}: {}", self.changes(p, v, 6))).unwrap_or_default();
            out += &format!("- {}: {}{change}\n", self.label(v), self.rates(Some(&v.print)));
        }
        let kept = |print: Option<&str>| print.is_some_and(|p| self.all.iter().any(|v| v.print == p));
        for b in self.by.iter().filter(|b| !kept(b.print.as_deref())) {
            let rates = self.rates(b.print.as_deref());
            let what = if b.print.is_some() { crate::versions::NOT_KEPT } else { crate::versions::BEFORE };
            out += &format!("- {} (games {what}): {rates}\n", deck_versions::UNKNOWN);
        }
        out + parent + "Name two (from, to) to compare them."
    }

    fn find(&self, word: &str) -> Option<&DeckVersion> {
        let numbered = deck_versions::numbered(self.all);
        let w = kotlin::lowercase(kotlin::trim(word));
        let now = self.now();
        let at = numbered.iter().position(|(_, v)| v.print == now);
        let number = w.strip_prefix('v').and_then(kotlin::to_int_or_null);
        match w.as_str() {
            "now" | "current" => Some(numbered[at?].1),
            "previous" | "before" => Some(numbered[at?.checked_sub(1)?].1),
            _ => match number {
                Some(n) => numbered.iter().find(|(have, _)| i32::try_from(*have) == Ok(n)).map(|(_, v)| *v),
                None => self.all.iter().find(|v| v.print == kotlin::trim(word)),
            },
        }
    }

    /// Two of them, side by side.
    fn two(&self, from: &str, to: &str) -> Result<String, String> {
        let found = |word: &str| {
            self.find(word).ok_or_else(|| {
                format!(
                    "No version \u{201c}{word}\u{201d} of \u{201c}{}\u{201d}: it has v1 to v{}.",
                    self.name,
                    self.all.len()
                )
            })
        };
        let (a, b) = (found(from)?, found(to)?);
        let name = |v: &DeckVersion| deck_versions::name_of(Some(&v.print), self.all);
        let changed = self.changes(a, b, usize::MAX);
        let mut out = format!("{} \u{2192} {}: {changed}.\n", self.label(a), self.label(b));
        for v in [a, b] {
            out += &format!("- {}: {}\n", name(v), self.rates(Some(&v.print)));
        }
        let both = self.at(Some(&a.print)).zip(self.at(Some(&b.print)));
        let differ = both.and_then(|(x, y)| matchup_ledger::difference(x.all, y.all));
        Ok(out
            + &differ.map_or_else(
                || "Not enough games at both to compare: play the version with none.".to_string(),
                |d| {
                    format!(
                        "Game win {} against {}: {} (95% range, two independent sets of games: the opponents faced may differ).",
                        name(b),
                        name(a),
                        matchup_ledger::difference_words(d)
                    )
                },
            ))
    }
}

/// `DeckVersions.print`: by card once the pool is read.
pub(crate) fn print(cards: &CardIndex, deck: &Deck) -> String {
    let by_id = |id: CardId| cards.by_id(id);
    let known: Option<deck_versions::Cards<'_, '_>> = if cards.size() > 0 { Some(&by_id) } else { None };
    neue_core::ai::evidence::ledger::fingerprint(deck, known)
}

// ---- cards ---------------------------------------------------------------------------------------------------------

/// `filterOf`: the facets a call names. The rules in force are the caller's to add ([`within`]).
pub(super) fn filter_of(state: &BuilderState, i: &Object) -> CardFilter<'static> {
    fn set<T: Copy + PartialEq>(i: &Object, key: &str, all: &[T], name: impl Fn(T) -> &'static str) -> Vec<T> {
        let named = |w: &String| all.iter().copied().find(|v| kotlin::equals_ignore_case(name(*v), kotlin::trim(w)));
        distinct(tool_spec::strings(i, key).iter().filter_map(named))
    }
    let int = |key: &str| tool_spec::int(i, key);
    let range = |low: &str, high: &str, most: i32| match (int(low), int(high)) {
        (None, None) => None,
        (low, high) => Some(low.unwrap_or(0)..=high.unwrap_or(most)),
    };
    let word = |w: &str| {
        let mut letters = w.chars();
        letters.next().map_or_else(String::new, |c| kotlin::uppercase(c.encode_utf8(&mut [0; 4])) + letters.as_str())
    };
    let cased = |t: &String| kotlin::trim(t).split(' ').map(word).collect::<Vec<_>>().join(" ");
    let types = distinct(tool_spec::strings(i, "types").iter().map(cased));
    let known = state.cards.archetypes();
    let archetype = |a: &String| {
        let a = kotlin::trim(a);
        known.iter().find(|k| kotlin::equals_ignore_case(k, a)).cloned().unwrap_or_else(|| a.to_string())
    };
    let day = |d: &&str| {
        let b = d.as_bytes();
        b.len() == 10
            && b.iter().enumerate().all(|(at, c)| if at == 4 || at == 7 { *c == b'-' } else { c.is_ascii_digit() })
    };
    CardFilter {
        categories: set(i, "categories", CATEGORIES, CardCategory::name),
        attributes: set(i, "attributes", ATTRIBUTES, Attribute::name),
        races: types.clone(),
        properties: types,
        levels: distinct(tool_spec::ints(i, "levels")),
        archetypes: distinct(tool_spec::strings(i, "archetypes").iter().map(archetype)),
        ban_statuses: set(i, "ban_status", BanStatus::ENTRIES, BanStatus::name),
        atk_range: range("atk_min", "atk_max", 99_999),
        def_range: range("def_min", "def_max", 99_999),
        extra_deck_only: tool_spec::bool(i, "extra_deck"),
        effects: set(i, "effects", EffectKind::ENTRIES, EffectKind::name),
        format: state.format,
        sort: match tool_spec::string(i, "sort") {
            Some("points") => CardSort::Points,
            Some("newest") => CardSort::Newest,
            Some("name") => CardSort::Name,
            _ => CardSort::Relevance,
        },
        legal_only: tool_spec::bool(i, "legal_only") == Some(true),
        points: range("points_min", "points_max", 999),
        released_after: tool_spec::string(i, "released_after").map(kotlin::trim).filter(day).map(String::from),
        not_yet_in_tcg: tool_spec::bool(i, "not_yet_in_tcg") == Some(true),
        ..CardFilter::NONE
    }
}

const CATEGORIES: &[CardCategory] =
    &[CardCategory::Monster, CardCategory::Spell, CardCategory::Trap, CardCategory::Other];
const ATTRIBUTES: &[Attribute] = &[
    Attribute::Dark,
    Attribute::Light,
    Attribute::Earth,
    Attribute::Water,
    Attribute::Fire,
    Attribute::Wind,
    Attribute::Divine,
    Attribute::Unknown,
];

/// Each once, in the order first found (`toSet`).
fn distinct<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for one in all {
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// `withRules`: a filter read under the rules in force.
pub(super) fn within<'a>(
    filter: CardFilter<'a>,
    rules: &'a DeckRules,
    source: &'a dyn BanSource,
    today: &str,
) -> CardFilter<'a> {
    CardFilter { ban_source: Some(source), rules: Some(rules), today: today.to_string(), ..filter }
}

/// Where a card stands under rules that are not the region's list of today, or nothing where there is nothing to say of it.
fn stands(c: &Card, (rules, today): (&DeckRules, &str)) -> String {
    let standing = rules.standing(c, today);
    let free = if rules.genesys_cap.is_some() {
        c.genesys_points == Some(0)
    } else {
        rules.status_of(c) == BanStatus::Unlimited
    };
    if free && !standing.blocked { String::new() } else { format!("; {}", standing.words) }
}

/// `cardLine`, by `rules` where they are not the region's list of today.
fn card_line(c: &Card, full: bool, rules: (&DeckRules, &str)) -> String {
    let mut out = format!("{} ({}) \u{2014} {}", c.name, c.id.0, c.type_name);
    if c.category() == CardCategory::Monster {
        out += &format!("; {} {}", c.attribute.name(), c.race.as_deref().unwrap_or_default());
        if let Some(level) = c.level {
            out += &format!("{}{level}", if c.frame_type.contains("xyz") { " Rank " } else { " Level " });
        }
        if let Some(link) = c.link_value {
            out += &format!(" Link-{link}");
        }
        let stat = |v: Option<i32>| v.map_or_else(|| "?".to_string(), |v| v.to_string());
        let def = if c.link_value.is_some() { "-".to_string() } else { stat(c.def) };
        out += &format!(" {}/{def}", stat(c.atk));
    } else if let Some(race) = &c.race {
        out += &format!("; {race}");
    }
    if let Some(archetype) = &c.archetype {
        out += &format!("; archetype {archetype}");
    }
    let plain = rules.0.is_default();
    if !plain {
        out += &stands(c, rules);
    }
    let (tcg, ocg) = (c.ban_status(Format::Tcg), c.ban_status(Format::Ocg));
    if (plain || full) && (tcg != BanStatus::Unlimited || ocg != BanStatus::Unlimited) {
        let today = if plain { "" } else { "today " };
        out += &format!("; {today}TCG {}, OCG {}", kotlin::lowercase(tcg.name()), kotlin::lowercase(ocg.name()));
    }
    if full {
        let kinds: Vec<&str> = effect_kinds::of(c).into_iter().map(EffectKind::label).collect();
        if !kinds.is_empty() {
            out += &format!("\nDoes: {}", kinds.join(", "));
        }
        if c.alternate_ids.len() > 1 {
            let codes: Vec<String> = c.alternate_ids.iter().map(|id| id.0.to_string()).collect();
            out += &format!(
                "\nArtworks: {} (passcodes {}: one card, every printing counted against its limit)",
                codes.len(),
                codes.join(", ")
            );
        }
        if let Some(line) = release_line(c) {
            out += &format!("\n{line}");
        }
        out += &format!("\n{}", c.description);
    } else if !kotlin::is_blank(&c.description) {
        let more = if kotlin::length(&c.description) > 170 { "\u{2026}" } else { "" };
        out += &format!(" \u{2014} {}{more}", units(&c.description.replace('\n', " "), 170));
    }
    out
}

/// `releaseLine`: where and when it was released, Konami's id and its Genesys points, as the pool has them.
fn release_line(c: &Card) -> Option<String> {
    let mut parts = Vec::new();
    if !c.formats.is_empty() {
        let region = |f: Format, date: Option<&str>| {
            let word = legality::word(f);
            // Not printed there only when Yugipedia agrees with the pool; otherwise it is said to be unknown.
            if matches!(legality::release(c, f, None), legality::Release::NotReleased(_)) {
                format!("not released in the {word}")
            } else if !c.formats.iter().any(|have| have == word) {
                format!("{word} unknown (the sources disagree or have not been read)")
            } else {
                date.map_or_else(|| word.to_string(), |date| format!("{word} {}", legality::readable(date)))
            }
        };
        let (tcg, ocg) = (region(Format::Tcg, c.tcg_date.as_deref()), region(Format::Ocg, c.ocg_date.as_deref()));
        parts.push(format!("Released: {tcg}, {ocg}"));
    }
    parts.extend(c.genesys_points.map(|p| format!("Genesys {p} point{}", if p == 1 { "" } else { "s" })));
    parts.extend(c.konami_id.map(|id| format!("Konami id {id}")));
    (!parts.is_empty()).then(|| parts.join("; "))
}

fn search_cards(state: &BuilderState, i: &Object) -> Answer {
    if state.cards.size() == 0 {
        return Answer::fail("The card pool has not loaded yet. Try again in a moment.");
    }
    let query = tool_spec::string(i, "query").unwrap_or_default();
    let scope = match tool_spec::string(i, "scope") {
        Some("names") => SearchScope::Names,
        Some("text") => SearchScope::Text,
        _ => SearchScope::All,
    };
    let limit = usize::try_from(tool_spec::int(i, "limit").unwrap_or(20).clamp(1, 60)).unwrap_or(1);
    let rules = state.rules();
    let source = rules.ban_source();
    let filter = within(filter_of(state, i), &rules, source.as_ref(), &state.today);
    let found = state.cards.search(query, &filter, scope, limit, || false);
    if found.cards.is_empty() {
        return Answer::ok("No cards match.", format!("No cards for \u{201c}{query}\u{201d}"));
    }
    let count = found.match_count;
    let head = format!(
        "{count} match{}{}{}:",
        if count == 1 { "" } else { "es" },
        if found.truncated() { format!(", first {limit} shown") } else { String::new() },
        if rules.is_default() { String::new() } else { format!(", under {}", rules.words()) }
    );
    let lines: Vec<String> = found.cards.iter().map(|card| card_line(card, false, (&rules, &state.today))).collect();
    let of = if kotlin::is_blank(query) { String::new() } else { format!(" for \u{201c}{query}\u{201d}") };
    Answer::ok(format!("{head}\n{}", lines.join("\n")), format!("Found {count} cards{of}"))
}

fn card_info(state: &BuilderState, words: &[String]) -> Answer {
    if words.is_empty() {
        return Answer::fail("Name at least one card.");
    }
    let (cards, rules) = (&state.cards, state.rules());
    let said = |word: &String| match card_words::resolve(word, cards) {
        Resolved::Found { card, guessed, .. } => {
            let guess =
                if guessed { format!("\n(read \u{201c}{word}\u{201d} as {})", card.name) } else { String::new() };
            card_line(card, true, (&rules, &state.today)) + &guess
        }
        Resolved::Unknown { text, suggestions } => {
            let close =
                if suggestions.is_empty() { String::new() } else { format!(" Closest: {}.", suggestions.join(", ")) };
            format!("No card \u{201c}{text}\u{201d}.{close}")
        }
    };
    let out: Vec<String> = words.iter().take(12).map(said).collect();
    let first: Vec<String> = words.iter().take(3).map(|w| card_words::split(w).text).collect();
    let more = if words.len() > 3 { "\u{2026}" } else { "" };
    Answer::ok(out.join("\n\n"), format!("Read {}{more}", first.join(", ")))
}

/// `sectionOf`: the section a word names for a card, the one it belongs in when it names none.
pub(super) fn section_of(word: Option<&str>, card: &Card) -> DeckSection {
    match word.map(kotlin::lowercase).as_deref() {
        Some("side") => DeckSection::Side,
        Some("extra") => DeckSection::Extra,
        _ => card.required_section(),
    }
}
