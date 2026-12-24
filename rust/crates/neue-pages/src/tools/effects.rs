//! Effects as code, Ai's hands (`AiEffects.kt`): the library read, a card's script compiled and checked, cards offered to have
//! written, and the goldfish's targets. **An offer asks for nothing**: only the person's Write puts cards on the asked list, or a
//! crew's profile, within the budget they gave it.

use std::fmt::Write as _;
use std::task::Poll;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat::MODE_EFFECTS;
use neue_core::ai::tool_spec;
use neue_core::ai::tool_tiers::{ALLOW, ASK, DENIED};
use neue_core::deck::deck_dependents::Combo;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_groups_codec;
use neue_core::duel::ai::combos::{self, ComboBook};
use neue_core::duel::effects::fx_asks::{FxOffer, WRITING_STARTS, cost_words};
use neue_core::duel::effects::fx_check::FxReport;
use neue_core::duel::effects::fx_library::{self, FOLDER, PERSON};
use neue_core::duel::effects::fx_suggest::{self, Suggesting};
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::end_board::{self, EndBoard};
use neue_core::duel::effects::goldfish::goldfish::{self, GoldfishSetup};
use neue_core::duel::effects::goldfish::goldfish_result::{self, GoldfishDoc};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;

use super::decks::stored;
use super::{Answer, Desk, Group, Reply};
use crate::effects::goldfish::{Change, GoldfishRuns};
use crate::effects::{Effects, canonical, told};
use crate::library::now;
use crate::pages::duel::store::{Kept, Store};
use crate::shell::App;

/// The effects' tools.
pub(super) struct EffectsTools;

type Go = Result<Reply, String>;

impl Group for EffectsTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let string = |key: &str| tool_spec::string(i, key).map(String::from);
        Some(go(match name {
            "fx_state" => Ok(state(desk.app, string("card"), string("deck_id"))),
            "fx_check" => check(desk, string("card")),
            "fx_request" => Ok(request(desk, i)),
            "fx_target" => target(desk.app, i),
            _ => return None,
        }))
    }
}

fn go(came: Go) -> Reply {
    came.unwrap_or_else(|why| Answer::fail(why).into())
}

/// `then`, once the library has been read.
pub(super) fn read(app: &mut App, then: impl FnOnce(&mut App) -> Go + 'static) -> Reply {
    app.with(|_: &mut Effects, _| ());
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app| {
        if !app.held::<Effects>().is_some_and(|e| e.loaded || e.problem.is_some()) {
            return Poll::Pending;
        }
        then.take().map_or(Poll::Pending, |then| Poll::Ready(go(then(app))))
    }))
}

/// The card a word names, by its name or its number.
fn card(app: &App, word: &str) -> Result<Card, String> {
    match card_words::resolve(word, &app.builder.cards) {
        Resolved::Found { card, .. } => Ok(card.clone()),
        Resolved::Unknown { text, suggestions } => {
            let closest =
                if suggestions.is_empty() { String::new() } else { format!(" Closest: {}.", suggestions.join(", ")) };
            Err(format!("No card \u{201c}{text}\u{201d}.{closest}"))
        }
    }
}

fn name(app: &App, code: i32) -> String {
    app.builder.cards.by_id(CardId(code)).map_or_else(|| code.to_string(), |c| c.name.clone())
}

/// A deck by its id, the builder's for "open" or none: its name, its cards and its groups.
fn deck(app: &App, id: Option<&str>) -> Result<(String, Deck, DeckGroups), String> {
    let b = &app.builder;
    let open = id.is_none_or(|id| kotlin::equals_ignore_case(id, "open") || b.deck_id.as_deref() == Some(id));
    if open {
        return Ok((b.name.clone(), b.deck.clone(), b.groups.groups.clone()));
    }
    let id = id.unwrap_or_default();
    let kept = stored(app, id)?.ok_or_else(|| format!("No deck {id}: list_decks names them."))?;
    Ok((kept.entry.name, kept.entry.deck, deck_groups_codec::read(kept.extended.as_ref()).groups))
}

fn codes(deck: &Deck) -> Vec<i32> {
    deck.main.iter().chain(&deck.extra).map(|c| c.0).collect()
}

// ---- reading and checking ----------------------------------------------------------------------------------------------

fn state(app: &mut App, word: Option<String>, id: Option<String>) -> Reply {
    read(app, move |app| {
        let shelf = app.held::<Effects>().ok_or("The library could not be read.")?.shelf().clone();
        let pool = &app.builder.cards;
        if let Some(word) = word {
            let card = card(app, &word)?;
            let did = format!("Read {}'s written effect", card.name);
            return Ok(Answer::ok(told::card(&shelf, pool, &card), did).into());
        }
        let Some(id) = id else {
            return Ok(Answer::ok(told::library(&shelf, pool), "Read the library of written effects").into());
        };
        let (name, deck, _) = deck(app, Some(&id))?;
        let said = told::deck(&shelf, pool, &name, &codes(&deck));
        Ok(Answer::ok(said, format!("Read {name}'s written effects")).into())
    })
}

fn check(desk: &mut Desk<'_>, word: Option<String>) -> Go {
    let word = word.ok_or("fx_check needs a card.")?;
    let card = card(desk.app, &word)?;
    let code = card.id.0;
    let session = desk.talk.session.as_ref().filter(|s| s.mode == MODE_EFFECTS).map(|s| s.id.clone());
    let spent = desk.talk.spent.clone();
    Ok(read(desk.app, move |app| {
        let there =
            app.folder.as_ref().is_some_and(|root| root.size(&format!("{FOLDER}/{}", fx_library::js(code))).is_ok());
        if !there {
            return Err(format!(
                "There is no lib/effects/{code}.js for {}: write it in a world with world_write, then fx_check it.",
                card.name
            ));
        }
        let ticket = app.with(|e: &mut Effects, app| e.compile(app, code));
        let mut session = session;
        Ok(Reply::Waits(Box::new(move |app| {
            let Some(came) = app.with(|e: &mut Effects, _| e.outcome(ticket)) else { return Poll::Pending };
            let Some(entry) = came.entry else { return Poll::Ready(Answer::fail(came.words).into()) };
            // In an effects session the rounds since the last check are what this card cost.
            if let Some(session) = session.take() {
                app.with(|e: &mut Effects, app| e.checked(app, code, &session, &spent));
            }
            let words = app.with(|e: &mut Effects, app| e.shelf().words(&app.builder.cards, code));
            let mut said = came.words;
            if !words.is_empty() {
                let _ = write!(
                    said,
                    "\n\nRead back in words (compare with the printed text):{}\nPrinted text: {}",
                    told::listed(&words),
                    told::printed(&card)
                );
            }
            let broken = entry.compile_error.is_some() || entry.report.as_ref().is_some_and(FxReport::broken);
            let did = format!("Checked {}'s written effect: {}", card.name, entry.status().words());
            Poll::Ready(Answer { is_error: broken, ..Answer::ok(said, did) }.into())
        })))
    }))
}

// ---- offering ----------------------------------------------------------------------------------------------------------

/// A deck's saved combos, read without a table; none where they do not read.
fn combos_of(app: &App, id: Option<&str>) -> Vec<Combo> {
    let store = Store::under(app.folder.clone(), "duel");
    let kept = id.map_or(Kept::None, |id| store.read(&combos::path(id), ComboBook::read));
    let Kept::Read(book) = kept else { return Vec::new() };
    book.combos.into_iter().map(|c| Combo { name: c.name, needs: c.needs, steps: c.steps }).collect()
}

fn named<'a, T>(all: &'a [T], name: &dyn Fn(&T) -> &str, asked: Option<&str>) -> Option<&'a T> {
    let asked = asked?;
    let same = all.iter().find(|t| kotlin::equals_ignore_case(name(t), asked));
    same.or_else(|| all.iter().find(|t| kotlin::contains_ignore_case(name(t), asked)))
}

fn or(words: String, none: &str) -> String {
    if kotlin::is_blank(&words) { none.to_string() } else { words }
}

/// What of a deck is asked about: its cards, and what they are called together.
fn of_the_deck(
    app: &App,
    id: Option<&str>,
    scope: Option<&str>,
    asked: Option<&str>,
) -> Result<(Vec<i32>, String), String> {
    let (deck_name, deck, groups) = deck(app, id)?;
    let own = id.filter(|id| !kotlin::equals_ignore_case(id, "open")).or(app.builder.deck_id.as_deref());
    let canon = |c: i32| canonical(app, c);
    let in_deck: Vec<i32> = codes(&deck).into_iter().map(canon).collect();
    let mut cards: Vec<Card> = Vec::new();
    for card in codes(&deck).iter().filter_map(|c| app.builder.cards.by_id(CardId(*c))) {
        if !cards.iter().any(|c| c.id == card.id) {
            cards.push(card.clone());
        }
    }
    let combos = combos_of(app, own);
    let engine = fx_suggest::engine(&groups, canon);
    let of_combos = || combos.iter().map(|c| fx_suggest::combo_cards(c, &cards));
    let said = asked.unwrap_or_default();
    match scope.map(kotlin::lowercase).as_deref().unwrap_or("engine") {
        "group" => {
            let Some(g) = named(&groups.groups, &|g| &g.name, asked) else {
                let names: Vec<&str> = groups.ordered().iter().map(|g| g.name.as_str()).collect();
                let names = or(names.join(", "), "none");
                return Err(format!("No group \u{201c}{said}\u{201d} in {deck_name}: its groups are {names}."));
            };
            let mut of: Vec<i32> =
                groups.assignments.iter().filter(|(_, id)| **id == g.id).map(|(c, _)| canon(c.0)).collect();
            // As the deck has them, one that is not in it first.
            of.sort_by_key(|c| in_deck.iter().position(|d| d == c).map_or(0, |at| at + 1));
            Ok((of, format!("{deck_name}'s {}", g.name)))
        }
        "combo" => {
            let Some(combo) = named(&combos, &|c| &c.name, asked) else {
                let names: Vec<&str> = combos.iter().map(|c| c.name.as_str()).collect();
                let names = or(names.join(", "), "it has none yet");
                return Err(format!("No combo \u{201c}{said}\u{201d} kept for {deck_name}: {names}."));
            };
            let of = fx_suggest::combo_cards(combo, &cards);
            Ok((of, format!("the cards of the combo \u{201c}{}\u{201d}", combo.name)))
        }
        "suggested" => {
            let ids = |of: &[CardId]| of.iter().map(|c| c.0).collect::<Vec<_>>();
            let (main, extra) = (ids(&deck.main), ids(&deck.extra));
            let combos: Vec<Vec<i32>> = of_combos().collect();
            let from = Suggesting { main: &main, extra: &extra, combos: &combos, engine: &engine };
            let shelf = app.held::<Effects>().ok_or("The library could not be read.")?.shelf().clone();
            let picks = fx_suggest::of(from, |c| shelf.status(&app.builder.cards, c), canon, SUGGESTED);
            Ok((picks.iter().map(|p| p.card).collect(), format!("what to write first for {deck_name}")))
        }
        _ => {
            let of: Vec<i32> = of_combos().flatten().chain(engine.iter().copied()).collect();
            Ok((of, format!("{deck_name}'s engine")))
        }
    }
}

/// What of a deck may be asked about, but its engine.
const SCOPES: [&str; 3] = ["group", "combo", "suggested"];
/// Cards suggested at most.
const SUGGESTED: usize = 12;

fn request(desk: &mut Desk<'_>, i: &Object) -> Reply {
    let words = tool_spec::strings(i, "cards");
    let string = |key: &str| tool_spec::string(i, key).map(String::from);
    let (id, scope, asked) = (string("deck_id"), string("scope"), string("name"));
    let crew = desk.caller.agent.clone();
    read(desk.app, move |app| {
        let (mut cards, mut unknown) = (Vec::new(), Vec::new());
        for word in &words {
            match card(app, word) {
                Ok(card) => cards.push(card.id.0),
                Err(why) => unknown.push(why),
            }
        }
        let mut what = match &cards[..] {
            [] => String::new(),
            [one] => format!("{}'s effect", name(app, *one)),
            some => format!("{} cards' effects", some.len()),
        };
        let mut of = None;
        if id.is_some() || (words.is_empty() && scope.is_some()) {
            let (more, called) = of_the_deck(app, id.as_deref(), scope.as_deref(), asked.as_deref())?;
            of = id.clone().filter(|id| !kotlin::equals_ignore_case(id, "open")).or(app.builder.deck_id.clone());
            cards.extend(more);
            what = called;
            if cards.is_empty() && scope.as_deref().is_none_or(|s| !SCOPES.contains(&kotlin::lowercase(s).as_str())) {
                let (name, ..) = deck(app, id.as_deref())?;
                return Err(format!(
                    "{name} has no saved combos and no group that reads as its engine (Starters, Extenders\u{2026}): name the cards, or use scope suggested."
                ));
            }
        }
        if cards.is_empty() {
            return Err(if unknown.is_empty() {
                "fx_request needs cards, or a deck with what of it to write.".into()
            } else {
                unknown.join(" ")
            });
        }
        let offer = app.with(|e: &mut Effects, app| e.offer(app, &cards, &what, of.as_deref()));
        let mut said = offer.words(|c| name(app, c));
        if !unknown.is_empty() {
            let _ = write!(said, "\nNot found: {}", unknown.join(" "));
        }
        let _ = write!(said, "\n{}", offer.embed());
        let n = offer.to_write().len();
        let did = if n == 0 {
            "Every card asked about is already written".to_string()
        } else {
            format!("Offered {n} card{} to write", if n == 1 { "" } else { "s" })
        };
        let offered = Answer::ok(said, did);
        match crew {
            Some(agent) if n > 0 => Ok(Reply::Offers(Box::new((agent, offer, offered)))),
            _ => Ok(offered.into()),
        }
    })
}

/// What an offer comes to for a crew's agent: as its crew's profile says of writing effects (`underProfile`).
pub(super) type Offering = (super::crews::Agent, FxOffer, Answer);

/// Off, it is refused; Ask, the person is asked with its cost, as the crew asks; Allow, the profile asks by itself within its
/// budget. In a crew without a profile, an offer stays one.
pub(super) fn under_profile(host: &mut super::Host, app: &mut App, (agent, offer, offered): Offering) -> Reply {
    let Some(profile) = host.crews.profile_of(&agent.crew) else { return offered.into() };
    let request = offer.request(now());
    let cost = cost_words(&offer.estimate());
    if profile.write_effects == ALLOW {
        let budget = profile.effects_budget;
        let said = app.with(|e: &mut Effects, app| e.go_profile(app, &request, &agent.crew, budget));
        return match said {
            Ok(words) => Answer::ok(format!("{words} The estimate: {cost}."), words).into(),
            Err(why) => Answer::fail(why).into(),
        };
    }
    if profile.write_effects != ASK {
        return Answer::fail("This swarm's profile writes no card effects (Off). Say in your report which cards' effects would help and why.").into();
    }
    let n = offer.to_write().len();
    let title = format!("Write {}", offer.what);
    let s = if n == 1 { "" } else { "s" };
    let detail = format!("{n} card{s}' effects, {cost}. A swarm asks; you decide.");
    let mut asks = host.crews.ask(&agent, "fx_request", &title, &detail);
    Reply::Waits(Box::new(move |app| {
        asks(app).map(|why| {
            if let Some(why) = why {
                let not = "Not asked: the person did not say yes. Say in your report which cards' effects would help and why.";
                return Answer::fail(if why == DENIED { not.to_string() } else { why }).into();
            }
            match app.with(|e: &mut Effects, app| e.go(app, &request, PERSON)) {
                Err(why) => Answer::fail(why).into(),
                Ok(_) => Answer::ok(
                    format!("The person said yes: {} is asked for. {WRITING_STARTS}", offer.what),
                    "Asked by the person",
                )
                .into(),
            }
        })
    }))
}

// ---- the goldfish's targets --------------------------------------------------------------------------------------------

/// Whose Ai's targets are (`EndBoard.AI`).
const AI: &str = "ai";
/// `Effects.GOLDFISH_HELD`.
const HELD: &str = "This deck's goldfish targets and results are there but could not be read just now, so nothing was written and they are as they were. Try again in a moment.";

/// A deck's goldfish file as it is once `change` was made to it, or only read.
fn file(
    app: &mut App,
    id: &str,
    change: Option<Change>,
    then: impl FnOnce(&mut App, GoldfishDoc) -> Go + 'static,
) -> Reply {
    let ticket = app.with(|runs: &mut GoldfishRuns, app| runs.asked_of(app, id, change));
    let mut then = Some(then);
    Reply::Waits(Box::new(move |app| {
        let Some(came) = app.with(|runs: &mut GoldfishRuns, _| runs.answer(ticket)) else { return Poll::Pending };
        let doc = match came {
            Ok(Some(doc)) => doc,
            Ok(None) => return Poll::Ready(Answer::fail(HELD).into()),
            Err(why) => return Poll::Ready(Answer::fail(why).into()),
        };
        then.take().map_or(Poll::Pending, |then| Poll::Ready(go(then(app, doc))))
    }))
}

fn target(app: &mut App, i: &Object) -> Go {
    let string = |key: &str| tool_spec::string(i, key).map(String::from);
    let (given, asked, remove) = (string("deck_id"), string("name"), string("remove"));
    let all = i.get("all").filter(|all| !matches!(all, Element::Null)).cloned();
    let id = given.clone().filter(|id| !kotlin::equals_ignore_case(id, "open")).or(app.builder.deck_id.clone());
    let id = id.ok_or("Save the deck first: a goldfish target is kept with its deck.")?;
    let (called, cards, _) = deck(app, given.as_deref())?;
    Ok(read(app, move |app| {
        let of = id.clone();
        Ok(file(app, &of, None, move |app, doc| match (remove, asked, all) {
            (Some(remove), ..) => taken_away(app, &id, called, &doc, &remove),
            (None, None, None) => Ok(listed(app, &called, &doc)),
            (None, asked, all) => put(app, &id, called, (&cards, &doc), (&asked.unwrap_or_default(), all)),
        }))
    }))
}

fn taken_away(app: &mut App, id: &str, called: String, doc: &GoldfishDoc, asked: &str) -> Go {
    let by_name = || doc.targets.iter().find(|t| kotlin::equals_ignore_case(&t.name, asked));
    let Some(t) = doc.target(asked).or_else(by_name) else {
        let names: Vec<&str> = doc.targets.iter().map(|t| t.name.as_str()).collect();
        let names = if names.is_empty() { "it has none".to_string() } else { names.join(", ") };
        return Err(format!("No target \u{201c}{asked}\u{201d} for {called}: {names}."));
    };
    if t.by != AI {
        return Err(format!("\u{201c}{}\u{201d} is the person's target: only they take it away.", t.name));
    }
    let (gone, name) = (t.id.clone(), t.name.clone());
    Ok(file(app, id, Some(Box::new(move |doc| doc.drop_target(&gone))), move |_, _| {
        let said = format!("Took away \u{201c}{name}\u{201d} from {called}'s targets.");
        Ok(Answer::ok(said, "Took away a goldfish target").into())
    }))
}

fn listed(app: &App, called: &str, doc: &GoldfishDoc) -> Reply {
    let did = format!("Read {called}'s goldfish targets");
    if doc.targets.is_empty() {
        let said = format!("{called} has no goldfish targets yet: name one with name and all.");
        return Answer::ok(said, did).into();
    }
    let one = |t: &EndBoard| {
        let whose = if t.by == AI { "Ai's" } else { "yours" };
        format!("- {} ({whose}, id {}): {}", t.name, t.id, end_board::words(t, &|c| name(app, c)))
    };
    let all: Vec<String> = doc.targets.iter().map(one).collect();
    let said = format!(
        "{called}'s goldfish targets:\n{}\nRun one with world_tool goldfish {{\"target\": \"<its name>\"}}.",
        all.join("\n")
    );
    Answer::ok(said, did).into()
}

fn put(
    app: &mut App,
    id: &str,
    called: String,
    (deck, doc): (&Deck, &GoldfishDoc),
    (asked, all): (&str, Option<Element>),
) -> Go {
    // The conditions may come written out, as one text.
    let all = match all {
        Some(Element::Primitive { content, .. }) => json::parse(&content).ok(),
        all => all,
    };
    let same = doc.targets.iter().find(|t| kotlin::equals_ignore_case(&t.name, kotlin::trim(asked)));
    if let Some(theirs) = same.filter(|t| t.by != AI) {
        return Err(format!("\u{201c}{}\u{201d} is the person's target: name yours differently.", theirs.name));
    }
    let at = now();
    let own = same.map_or_else(|| format!("ai-{at}"), |t| t.id.clone());
    let t = goldfish_result::target(&own, asked, id, all.as_ref(), AI, at).map_err(|why| format!("Not kept: {why}"))?;
    let ids = |of: &[CardId]| of.iter().map(|c| c.0).collect::<Vec<_>>();
    let dealt = GoldfishDeck::new(ids(&deck.main), ids(&deck.extra));
    let (kept, id) = (t.clone(), id.to_string());
    Ok(file(app, &id.clone(), Some(Box::new(move |doc| doc.put_target(&kept))), move |app, _| {
        // One that needs a card the goldfish plays as inert is kept, and said to be so: it is not computable until it is written.
        let kit = app.with(|e: &mut Effects, app| e.kit(app));
        let refused = goldfish::refusal(&GoldfishSetup::new(dealt, t.clone()), &kit);
        let words = end_board::words(&t, &|c| name(app, c));
        let called_it = &t.name;
        let mut said = format!(
            "Kept \u{201c}{called_it}\u{201d} for {called} as Ai's target: {words}. Run it with world_tool goldfish {{\"deck\": \"{id}\", \"target\": \"{called_it}\"}}."
        );
        if let Some(refused) = refused {
            let _ = write!(said, "\nNot computable yet: {}", refused.why);
        }
        Ok(Answer::ok(said, format!("Named a goldfish target: {called_it}")).into())
    }))
}
