//! `core/duel/text/ShortcutWindow.kt`: the Shortcut window's arithmetic, from the [`Decision`] alone: the sentence for
//! every purpose and destination, the count, Enter's and Esc's words, the candidates grouped by place in the effect's own
//! order, the position chips, the keys, and the band of the table it stands in.
//!
//! Of the table's layout it reads only [`Table`]; the layout itself is a later slice.
//!
//! Parity lane: `duel-shortcut-window`.

use crate::board::board_card::CardPosition;
use crate::duel::action::{Pile, Place, Under, Zone};
use crate::duel::effects::card_script::{Area, DeclareKind, Dest, Effect, Num, Op, Pick, Rel, Spot};
use crate::duel::effects::fx_engine::{Cards, Decision, Purpose, StepKind};
use crate::duel::shortcut_asking::{Given, ShortcutAsking};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::verbs::{CardKind, DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::input::desk_shortcuts::{self, DeskAction, DeskScope};
use crate::kotlin;
use crate::layout::slot::Slot;

use super::{before, capital, distinct, notation, position_glyphs, uncapital, unended, without};

/// `ShortcutWindow.Body`: the shapes a window's body takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Body {
    Which,
    Option,
    YesNo,
    Pick,
    Place,
    Position,
    Order,
    Declare,
}

/// `body(d, which)`: `which` for the card's own "which Shortcut".
#[must_use]
pub fn body(d: &Decision, which: bool) -> Body {
    match d {
        Decision::Option { .. } if which => Body::Which,
        Decision::Option { .. } => Body::Option,
        Decision::YesNo { .. } => Body::YesNo,
        Decision::Cards(_) => Body::Pick,
        Decision::Zone { .. } => Body::Place,
        Decision::Position { .. } => Body::Position,
        Decision::Order { .. } => Body::Order,
        Decision::Declare { .. } => Body::Declare,
    }
}

/// `onTable(d)`: whether the table itself is the answer: the window shrinks to a band.
#[must_use]
pub fn on_table(d: &Decision) -> bool {
    match d {
        Decision::Zone { .. } | Decision::Position { .. } => true,
        Decision::Cards(c) => c.purpose == Purpose::Target,
        _ => false,
    }
}

// ---- the head: who, which, what -----------------------------------------------------------------------------------

const DOT: &str = " \u{00b7} ";
const THEY_CHOOSE: &str = "Your opponent chooses: ";

/// `who(card, label)`: "Gatekeeper Herald · Call · Shortcut".
#[must_use]
pub fn who(card: Option<&str>, label: Option<&str>) -> String {
    let words = [card, label.filter(|l| !kotlin::is_blank(l)), Some("Shortcut")];
    words.into_iter().flatten().collect::<Vec<_>>().join(DOT)
}

/// `verb(d)`: the engine's verb in a card choice's words.
#[must_use]
pub fn verb(d: &Cards) -> &str {
    kotlin::trim(before(without(&d.why, THEY_CHOOSE), DOT))
}

/// The name of a card the seat sees, or owns.
fn name(s: &DuelState, uid: i32, seat: i32, catalog: &dyn DuelCatalog) -> Option<String> {
    let c = s.card(uid)?;
    (DuelSight::sees(s, uid, Some(seat)) || c.owner == seat).then(|| name_of(catalog, c))
}

/// `sentence(d, s, seat, catalog)`: what is chosen, in one sentence.
#[must_use]
pub fn sentence(d: &Decision, s: &DuelState, seat: i32, catalog: &dyn DuelCatalog) -> String {
    match d {
        Decision::Cards(c) => cards_sentence(c, s, seat, catalog),
        Decision::Zone { card, .. } => {
            let named = card.and_then(|u| name(s, u, seat, catalog));
            let whence = card.and_then(|u| from(s.place_of(u).as_ref(), seat));
            let whence = whence.map(|w| format!("{DOT}{w}")).unwrap_or_default();
            format!("Place {}{whence}", named.as_deref().unwrap_or("it"))
        }
        Decision::Position { card, .. } => {
            let named = name(s, *card, seat, catalog);
            format!("{}: which position?", named.as_deref().unwrap_or("It"))
        }
        Decision::YesNo { why, .. } => capital(unended(kotlin::trim(why), "?")) + "?",
        Decision::Option { effect: None, .. } => "Which Shortcut?".to_string(),
        Decision::Option { .. } => "Choose one".to_string(),
        Decision::Order { .. } => "In which order do they go on the chain?".to_string(),
        Decision::Declare { kind, .. } => match kind {
            DeclareKind::Name => "Declare a card name",
            DeclareKind::Type => "Declare a Type",
            DeclareKind::Attribute => "Declare an Attribute",
            DeclareKind::Level => "Declare a Level",
        }
        .to_string(),
    }
}

fn cards_sentence(d: &Cards, s: &DuelState, seat: i32, catalog: &dyn DuelCatalog) -> String {
    let verb = verb(d);
    let noun = noun(d, s, catalog);
    let noun = if d.max > 1 { format!("{noun}s") } else { noun.to_string() };
    let what = format!("{} {noun}", how_many(d));
    let place = places(d, seat, d.purpose == Purpose::Target).map(|w| format!(" {w}")).unwrap_or_default();
    let said = match d.purpose {
        Purpose::Target => format!("Target {what}{place}"),
        Purpose::Cost => format!("Cost: {} {what}{place}", capital(&uncapital(verb))),
        Purpose::Add => format!("Add {what}{place} to your hand"),
        Purpose::Summon => format!("Special Summon {what}{place}"),
        Purpose::Return => {
            let to = d.to.as_ref().map(|t| format!("{DOT}to {}", dest_words(t.dest))).unwrap_or_default();
            format!("{verb}: {what}{place}{to}")
        }
        Purpose::Attach | Purpose::Material | Purpose::Tribute => format!("{verb}: {what}{place}"),
        _ => format!("{verb} {what}{place}"),
    };
    let whose = if d.by.is_some_and(|by| by != seat) { THEY_CHOOSE } else { "" };
    whose.to_string() + &capital(&said)
}

/// `howMany(d)`: "1", "up to 2", "2 to 3".
#[must_use]
pub fn how_many(d: &Cards) -> String {
    if d.min == d.max {
        d.min.to_string()
    } else if d.min <= 1 {
        format!("up to {}", d.max)
    } else {
        format!("{} to {}", d.min, d.max)
    }
}

/// What the candidates are: "monster" when every one is, "Spell" or "Trap" likewise, else "card".
fn noun(d: &Cards, s: &DuelState, catalog: &dyn DuelCatalog) -> &'static str {
    let cards = d.among.iter().filter_map(|u| s.card(*u));
    let kinds: Vec<Option<CardKind>> =
        cards.map(|c| if c.token { Some(CardKind::Token) } else { catalog.info(c.code).map(|i| i.kind) }).collect();
    let every = |of: &[CardKind]| !kinds.is_empty() && kinds.iter().all(|k| k.is_some_and(|k| of.contains(&k)));
    if every(&[CardKind::Monster, CardKind::ExtraMonster, CardKind::Token]) {
        "monster"
    } else if every(&[CardKind::Spell, CardKind::FieldSpell]) {
        "Spell"
    } else if every(&[CardKind::Trap]) {
        "Trap"
    } else {
        "card"
    }
}

fn whose(seat: i32, mine: i32) -> &'static str {
    if seat == mine { "your" } else { "their" }
}

/// `from(p, seat)`: where a pile's card comes from, as a head says it.
#[must_use]
pub fn from(p: Option<&Place>, seat: i32) -> Option<String> {
    match p? {
        Place::Pile(p) => Some(format!("from {} {}", whose(p.seat, seat), area_word(area_of(p.kind)))),
        Place::Zone(z) => {
            let zone = match z.kind {
                ZoneKind::Monster => "Monster Zone",
                ZoneKind::Spell => "Spell & Trap Zone",
                ZoneKind::Field => "Field Zone",
                ZoneKind::Emz => "Extra Monster Zone",
            };
            Some(format!("from {} {zone}", whose(z.seat, seat)))
        }
        Place::Under(_) => Some("from beneath a monster".to_string()),
        Place::Void => None,
    }
}

/// `destWords(d)`: where the step takes the cards.
#[must_use]
pub fn dest_words(d: Dest) -> &'static str {
    match d {
        Dest::Hand => "the hand",
        Dest::DeckTop => "the top of the Deck",
        Dest::DeckBottom => "the bottom of the Deck",
        Dest::DeckShuffled => "the Deck, shuffled",
        Dest::Extra => "the Extra Deck",
        Dest::Gy => "the GY",
        Dest::Banished => "banishment",
        Dest::MonsterZone => "a Monster Zone",
        Dest::SpellZone => "a Spell & Trap Zone",
        Dest::FieldZone => "the Field Zone",
    }
}

fn on_field(spot: Spot) -> bool {
    matches!(spot.area, Area::Monsters | Area::Spells | Area::Field)
}

/// The piles of `spots` in words, a player at a time: "your hand, Deck or GY", "either GY".
fn whose_piles(spots: &[&Spot]) -> Vec<String> {
    let rels = distinct(spots.iter().map(|x| x.rel));
    let said = |rel: Rel| {
        let whose = match rel {
            Rel::You => "your",
            Rel::Them => "their",
            Rel::Any => "either",
        };
        let areas: Vec<&str> = distinct(spots.iter().filter(|x| x.rel == rel).map(|x| area_word(x.area)));
        format!("{whose} {}", or(&areas))
    };
    rels.into_iter().map(said).collect()
}

/// `places(d, seat, target)`: the places a choice looks in, in the effect's own order, read off what it looked at,
/// else off where the candidates are.
#[must_use]
pub fn places(d: &Cards, seat: i32, target: bool) -> Option<String> {
    let rel = |of: i32| if of == seat { Rel::You } else { Rel::Them };
    let standing = |p: &Place| match p {
        Place::Pile(p) => Some(Spot { rel: rel(p.seat), area: area_of(p.kind) }),
        Place::Zone(z) => {
            let spells = matches!(z.kind, ZoneKind::Spell | ZoneKind::Field);
            Some(Spot { rel: rel(z.seat), area: if spells { Area::Spells } else { Area::Monsters } })
        }
        Place::Under(_) => Some(Spot { rel: Rel::Any, area: Area::Materials }),
        Place::Void => None,
    };
    let spots =
        if d.looked.is_empty() { distinct(d.from.iter().flatten().filter_map(standing)) } else { d.looked.clone() };
    if spots.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    let field: Vec<Rel> = spots.iter().filter(|x| on_field(**x)).map(|x| x.rel).collect();
    if !field.is_empty() {
        let (you, them) = (field.contains(&Rel::You), field.contains(&Rel::Them));
        parts.push(
            if field.contains(&Rel::Any) || (you && them) {
                "on the field"
            } else if them {
                "they control"
            } else {
                "you control"
            }
            .to_string(),
        );
    }
    let piles: Vec<&Spot> = spots.iter().filter(|x| !on_field(**x) && x.area != Area::Materials).collect();
    if !piles.is_empty() {
        let lead = if target || !field.is_empty() { "in" } else { "from" };
        parts.push(format!("{lead} {}", whose_piles(&piles).join(" or ")));
    }
    if spots.iter().any(|x| x.area == Area::Materials) {
        parts.push("among the materials".to_string());
    }
    Some(parts.join(", or "))
}

fn area_of(k: PileKind) -> Area {
    match k {
        PileKind::Deck => Area::Deck,
        PileKind::Hand => Area::Hand,
        PileKind::Gy => Area::Gy,
        PileKind::Banished => Area::Banished,
        PileKind::Extra => Area::Extra,
    }
}

fn area_word(a: Area) -> &'static str {
    match a {
        Area::Hand => "hand",
        Area::Deck => "Deck",
        Area::Extra => "Extra Deck",
        Area::Gy => "GY",
        Area::Banished => "banishment",
        Area::Monsters => "Monster Zones",
        Area::Spells => "Spell & Trap Zones",
        Area::Field => "field",
        Area::Materials => "materials",
    }
}

/// `or(words)`: "a", "a or b", "a, b or c".
#[must_use]
pub fn or(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    }
}

// ---- the step, the count, Enter and Esc ---------------------------------------------------------------------------

/// `step(d)`: "Step 2 of 3"; none when the decision does not say.
#[must_use]
pub fn step(d: &Decision) -> Option<String> {
    let Decision::Cards(c) = d else { return None };
    c.step.as_ref().map(|s| format!("Step {s}"))
}

/// `Crumb.State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum CrumbState {
    Done,
    Now,
    Later,
}

/// `Crumb`: one part of the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Crumb {
    pub word: &'static str,
    pub state: CrumbState,
}

/// `crumbs(step)`: the parts of this step, given the decision standing, those answered before it, and whether it is the
/// card's own "which Shortcut".
#[must_use]
pub fn crumbs(d: &Decision, asked: &[Decision], which: bool) -> Vec<Crumb> {
    let mut words: Vec<&'static str> = Vec::new();
    if which || matches!(asked.first(), Some(Decision::Option { effect: None, .. })) {
        words.push("Which");
    }
    let now = if which { "Which" } else { kind_word(d) };
    words.extend(asked.iter().map(kind_word));
    words.push(now);
    // What a summon still asks once its cards are picked.
    if matches!(d, Decision::Cards(c) if c.purpose == Purpose::Summon) {
        words.push("Place");
    }
    let words = distinct(words);
    let at = words.iter().position(|w| *w == now).unwrap_or_default();
    let state = |i: usize| match i.cmp(&at) {
        std::cmp::Ordering::Less => CrumbState::Done,
        std::cmp::Ordering::Equal => CrumbState::Now,
        std::cmp::Ordering::Greater => CrumbState::Later,
    };
    words.into_iter().enumerate().map(|(i, word)| Crumb { word, state: state(i) }).collect()
}

fn kind_word(d: &Decision) -> &'static str {
    match d {
        Decision::Cards(c) => match (c.step_kind, c.purpose) {
            (Some(StepKind::Cost), _) => "Cost",
            (Some(StepKind::Target), _) | (_, Purpose::Target) => "Target",
            (_, Purpose::Cost) => "Cost",
            _ => "Pick",
        },
        Decision::Zone { .. } | Decision::Position { .. } => "Place",
        Decision::YesNo { .. } => "Use",
        Decision::Order { .. } => "Order",
        Decision::Option { effect: None, .. } => "Which",
        Decision::Option { .. } => "Choose",
        Decision::Declare { .. } => "Declare",
    }
}

/// `count(d, picked)`: the count against what is asked.
#[must_use]
pub fn count(d: &Decision, picked: i32) -> String {
    match d {
        Decision::Cards(c) if c.purpose == Purpose::Target => format!("{picked} of {}", c.max),
        Decision::Cards(c) if c.min == c.max => format!("{picked} / {}", c.max),
        Decision::Cards(c) => format!("{picked} / up to {}", c.max),
        Decision::Order { triggers, .. } => triggers.len().to_string(),
        _ => String::new(),
    }
}

/// `ready(d, picked)`: whether the count is met.
#[must_use]
pub fn ready(d: &Cards, picked: i32) -> bool {
    (d.min..=d.max).contains(&picked)
}

/// `waiting(d, picked)`: why Enter waits; none when it does not.
#[must_use]
pub fn waiting(d: &Cards, picked: i32) -> Option<String> {
    if picked < d.min {
        let what = if d.purpose == Purpose::Target { "Target" } else { "Pick" };
        Some(format!("{what} {} more", d.min.wrapping_sub(picked)))
    } else if picked > d.max {
        Some(format!("Let {} go", picked.wrapping_sub(d.max)))
    } else {
        None
    }
}

/// `enter(d, names, zone, position)`: Enter's words, the answer said exactly; `names` are the cards picked.
#[must_use]
pub fn enter(d: &Decision, names: &[String], zone: Option<&str>, position: Option<CardPosition>) -> String {
    let one = if let [one] = names { Some(one.as_str()) } else { None };
    let these = || one.map_or_else(|| format!("these {}", names.len()), str::to_string);
    match d {
        Decision::Cards(c) => match c.purpose {
            Purpose::Target if one.is_some() => "Confirm 1 target".to_string(),
            Purpose::Target => format!("Confirm {} targets", names.len()),
            Purpose::Summon => one.map_or_else(|| format!("Summon these {}", names.len()), |n| format!("Summon {n}")),
            Purpose::Cost => format!("Pay: {} {}", kotlin::lowercase(verb(c)), these()),
            Purpose::Add => format!("Add {}", these()),
            Purpose::Send => format!("Send {}", these()),
            Purpose::Destroy => format!("Destroy {}", these()),
            Purpose::Banish => format!("Banish {}", these()),
            Purpose::Discard => format!("Discard {}", these()),
            Purpose::Return => format!("Return {}", these()),
            Purpose::Reveal => format!("Reveal {}", these()),
            Purpose::Attach | Purpose::Material | Purpose::Tribute => format!("Use {}", these()),
            Purpose::Other => "Confirm".to_string(),
        },
        Decision::Zone { positions, .. } => {
            let mut out = "Place".to_string();
            if let Some(one) = one {
                out.push(' ');
                out.push_str(one);
            }
            if let Some(zone) = zone {
                out.push_str(" in ");
                out.push_str(zone);
            }
            let fixed = if let [only] = positions.as_slice() { Some(*only) } else { None };
            if let Some(p) = position.or(fixed) {
                out.push_str(DOT);
                out.push_str(position_glyphs::word(p));
            }
            out
        }
        Decision::Position { .. } => position.map_or("Confirm", position_glyphs::word).to_string(),
        Decision::YesNo { .. } => "Yes".to_string(),
        Decision::Option { .. } => one.map_or_else(|| "Choose".to_string(), |n| format!("Use {n}")),
        Decision::Order { .. } => "Put them on the chain".to_string(),
        Decision::Declare { .. } => one.map_or_else(|| "Declare".to_string(), |n| format!("Declare {n}")),
    }
}

/// `back(asking, last)`: Esc's words; `last` says the answer being taken back.
#[must_use]
pub fn back(asking: &ShortcutAsking, last: Option<&str>) -> String {
    if asking.given.is_empty() {
        return "Cancel".to_string();
    }
    last.map_or_else(|| "Back".to_string(), |l| format!("Back: {l}"))
}

/// `lastWords(asking, asked, s, seat, catalog)`: the words for the answer Esc takes back.
#[must_use]
pub fn last_words(
    asking: &ShortcutAsking,
    asked: &[Decision],
    s: &DuelState,
    seat: i32,
    catalog: &dyn DuelCatalog,
) -> Option<String> {
    let picked = |back: usize| match asking.given.len().checked_sub(back).and_then(|i| asking.given.get(i)) {
        Some(Given::Pick(a)) => Some(a.as_slice()),
        _ => None,
    };
    let mut d = asked.last()?;
    let mut a = picked(1)?;
    // A position the zone's chips answered goes back with its zone: say the zone.
    let before = asked.len().checked_sub(2).and_then(|i| asked.get(i));
    if let (Decision::Position { card, .. }, Some(zone @ Decision::Zone { card: of, .. })) = (d, before)
        && *of == Some(*card)
    {
        d = zone;
        a = picked(2)?;
    }
    let one = if let [one] = a { usize::try_from(*one).ok() } else { None };
    let called = |u: Option<i32>| u.and_then(|u| name(s, u, seat, catalog)).unwrap_or_else(|| "it".to_string());
    match d {
        Decision::Zone { among, card, .. } => {
            let z = among.get(one?)?;
            Some(format!("take {} out of {}", called(*card), zone_label(z, seat)))
        }
        Decision::Position { card, .. } => Some(format!("{}'s position", called(Some(*card)))),
        Decision::Cards(c) if a.len() == 1 => {
            Some(format!("let {} go", called(one.and_then(|i| c.among.get(i)).copied())))
        }
        Decision::Cards(_) => Some(format!("let these {} go", a.len())),
        Decision::Option { among, .. } => among.get(one?).map(|o| format!("not {o}")),
        Decision::YesNo { .. } => Some(if one == Some(1) { "the last Use" } else { "the last Skip" }.to_string()),
        Decision::Order { .. } => Some("the order".to_string()),
        Decision::Declare { .. } => Some("the declaration".to_string()),
    }
}

/// `zoneLabel(z, seat)`: a zone as the window and the log write it.
#[must_use]
pub fn zone_label(z: &Zone, seat: i32) -> String {
    let base = match z.kind {
        ZoneKind::Monster => format!("M{}", z.index.wrapping_add(1)),
        ZoneKind::Spell => format!("S{}", z.index.wrapping_add(1)),
        ZoneKind::Emz => format!("E{}", z.index.wrapping_add(1)),
        ZoneKind::Field => "FZ".to_string(),
    };
    if z.seat != seat && z.kind != ZoneKind::Emz { format!("their {base}") } else { base }
}

/// `zoneKey(z)`: the key that answers a zone.
#[must_use]
pub fn zone_key(z: &Zone) -> String {
    match z.kind {
        ZoneKind::Monster => (z.index.wrapping_add(1)).to_string(),
        ZoneKind::Spell => format!("Shift {}", z.index.wrapping_add(1)),
        ZoneKind::Emz => if z.index == 0 { "6" } else { "7" }.to_string(),
        ZoneKind::Field => "0".to_string(),
    }
}

/// `zoneFor(among, kind, index)`: the zone a zone key means: the key's own kind and index.
#[must_use]
pub fn zone_for(among: &[Zone], kind: ZoneKind, index: i32) -> Option<usize> {
    among.iter().position(|z| z.kind == kind && (kind == ZoneKind::Field || z.index == index))
}

// ---- the picking strip --------------------------------------------------------------------------------------------

/// `ShortcutWindow.Group`: one place's candidates: indexes into the decision's `among`, in the pile's own order. `none`
/// says why a place looked in holds nothing legal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Group {
    pub place: Option<Place>,
    pub head: String,
    pub coord: Option<String>,
    pub indices: Vec<usize>,
    pub none: Option<String>,
}

const MATERIALS: Place = Place::Under(Under { host: 0, index: -1 });

/// `groups(d, s, seat)`: the candidates grouped by where they are, in the order the effect names its places, then any
/// other place a candidate is in.
#[must_use]
pub fn groups(d: &Cards, s: &DuelState, seat: i32) -> Vec<Group> {
    let key_of = |p: Option<Place>| match p? {
        Place::Pile(p) => Some(Place::pile(p.seat, p.kind, None)),
        Place::Zone(z) if matches!(z.kind, ZoneKind::Spell | ZoneKind::Field) => {
            Some(Place::zone(z.seat, ZoneKind::Spell, 0))
        }
        Place::Zone(z) => {
            // The engine's zones are the table's, so each is one to look in.
            let shared = if z.kind == ZoneKind::Emz { s.at(&z).ok().flatten().and_then(|u| s.card(u)) } else { None };
            Some(Place::zone(shared.map_or(z.seat, |c| c.controller), ZoneKind::Monster, 0))
        }
        Place::Under(_) => Some(MATERIALS),
        Place::Void => None,
    };
    let given = |i: usize| d.from.get(i).copied().flatten();
    let from: Vec<Option<Place>> =
        d.among.iter().enumerate().map(|(i, u)| key_of(given(i).or_else(|| s.place_of(*u)))).collect();
    let looked = d.looked.iter().flat_map(|spot| places_of(*spot, seat)).map(Some);
    let order = distinct(looked.chain(from.iter().copied()));
    let depth = |uid: i32| match s.place_of(uid) {
        Some(Place::Pile(p)) => {
            let pile = s.seat(p.seat).ok().map(|x| x.pile(p.kind));
            pile.and_then(|l| l.iter().position(|u| *u == uid)).unwrap_or_default()
        }
        _ => 0,
    };
    let group = |place: Option<Place>| {
        let mut indices: Vec<usize> = (0..from.len()).filter(|i| from[*i] == place).collect();
        indices.sort_by_key(|i| depth(d.among[*i]));
        // Only a place the effect looked in can be empty here.
        let none = indices.is_empty().then(|| none_why(d, s, place.as_ref()));
        Group { place, head: head_of(place.as_ref(), seat), coord: coord_of(place.as_ref(), seat), indices, none }
    };
    order.into_iter().map(group).collect()
}

/// Why a place holds nothing to choose: what the engine refused there, else that nothing there fits.
fn none_why(d: &Cards, s: &DuelState, p: Option<&Place>) -> String {
    let there = d.refused.iter().find(|(u, _)| key_matches(s.place_of(*u).as_ref(), p));
    there.map_or_else(|| "none".to_string(), |(_, why)| format!("none: {why}"))
}

fn key_matches(a: Option<&Place>, b: Option<&Place>) -> bool {
    match (a, b) {
        (Some(Place::Pile(a)), Some(Place::Pile(b))) => a.seat == b.seat && a.kind == b.kind,
        (Some(Place::Zone(a)), Some(Place::Zone(b))) => {
            a.seat == b.seat && matches!(a.kind, ZoneKind::Spell | ZoneKind::Field) == (b.kind == ZoneKind::Spell)
        }
        _ => false,
    }
}

/// The table places a spot of the effect's names, as group keys.
fn places_of(spot: Spot, seat: i32) -> Vec<Place> {
    let seats = match spot.rel {
        Rel::You => vec![seat],
        Rel::Them => vec![1 - seat],
        Rel::Any => vec![seat, 1 - seat],
    };
    let at = |st: i32| {
        let pile = |kind| vec![Place::pile(st, kind, None)];
        let (monsters, spells) = (Place::zone(st, ZoneKind::Monster, 0), Place::zone(st, ZoneKind::Spell, 0));
        match spot.area {
            Area::Hand => pile(PileKind::Hand),
            Area::Deck => pile(PileKind::Deck),
            Area::Extra => pile(PileKind::Extra),
            Area::Gy => pile(PileKind::Gy),
            Area::Banished => pile(PileKind::Banished),
            Area::Monsters => vec![monsters],
            Area::Spells => vec![spells],
            Area::Field => vec![monsters, spells],
            Area::Materials => vec![MATERIALS],
        }
    };
    seats.into_iter().flat_map(at).collect()
}

fn head_of(p: Option<&Place>, seat: i32) -> String {
    match p {
        Some(Place::Pile(p)) if p.seat == seat => p.kind.label().to_string(),
        Some(Place::Pile(p)) => match p.kind {
            PileKind::Hand => "Their hand".to_string(),
            PileKind::Banished => "Their banished".to_string(),
            kind => format!("Their {}", kind.label()),
        },
        Some(Place::Zone(z)) => {
            let whose = if z.seat == seat { "Your" } else { "Their" };
            format!("{whose} {}", if z.kind == ZoneKind::Spell { "Spells & Traps" } else { "monsters" })
        }
        Some(Place::Under(_)) => "Materials".to_string(),
        _ => "Elsewhere".to_string(),
    }
}

fn coord_of(p: Option<&Place>, seat: i32) -> Option<String> {
    let bare = |of: i32, word: &str| Some(if of == seat { word.to_string() } else { format!("o{word}") });
    match p? {
        Place::Pile(p) if p.kind == PileKind::Hand => bare(p.seat, "h"),
        p @ Place::Pile(_) => notation::slot_coord(p, seat),
        Place::Zone(z) => bare(z.seat, if z.kind == ZoneKind::Spell { "s" } else { "m" }),
        _ => None,
    }
}

/// `coord(s, uid, seat, secret)`: a candidate's coordinate under its name; a card in the Deck or a face-down Extra Deck is
/// the pile's own, since a deck's order is no one's to see.
#[must_use]
pub fn coord(s: &DuelState, uid: i32, seat: i32, secret: i64) -> Option<String> {
    notation::coord_of(s, uid, seat, secret).or_else(|| match s.place_of(uid) {
        Some(Place::Pile(p)) => notation::slot_coord(&Place::Pile(Pile { at: None, ..p }), seat),
        _ => None,
    })
}

// ---- position chips -----------------------------------------------------------------------------------------------

/// `ShortcutWindow.Chip`: a position chip, and, where the rules forbid it, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Chip {
    pub position: CardPosition,
    pub word: &'static str,
    pub key: &'static str,
    pub allowed: bool,
    pub why: Option<&'static str>,
}

/// `chips(allowed, link)`: Attack, Defense and Set for a card placed in one of `allowed`.
#[must_use]
pub fn chips(allowed: &[CardPosition], link: bool) -> Vec<Chip> {
    let chip = |p: CardPosition| {
        let why = if allowed.contains(&p) {
            None
        } else if link && p == CardPosition::FaceDownDef {
            Some("A Link is never Set")
        } else if link && p != CardPosition::FaceUpAtk {
            Some("A Link is never in Defense")
        } else if p == CardPosition::FaceDownDef && allowed.iter().any(|a| a.face_up()) {
            Some("This effect summons face-up")
        } else if p == CardPosition::FaceUpDef && allowed == [CardPosition::FaceUpAtk] {
            Some("This effect summons in Attack")
        } else if p == CardPosition::FaceUpAtk {
            Some("This effect summons in Defense")
        } else {
            Some("Not this time")
        };
        let (word, key) = (position_glyphs::word(p), position_glyphs::key(p));
        Chip { position: p, word, key, allowed: why.is_none(), why }
    };
    [CardPosition::FaceUpAtk, CardPosition::FaceUpDef, CardPosition::FaceDownDef].map(chip).to_vec()
}

// ---- which Shortcut, and what each needs --------------------------------------------------------------------------

/// `needs(e)`: what an effect needs before it resolves, from the script's costs and targets.
#[must_use]
pub fn needs(e: &Effect) -> String {
    let mut parts: Vec<String> = Vec::new();
    for p in &e.targets {
        let n = if p.all {
            "every".to_string()
        } else if p.up_to {
            format!("up to {}", p.n)
        } else {
            p.n.to_string()
        };
        let s = if p.n > 1 || p.all { "s" } else { "" };
        let place = if p.from.is_empty() { String::new() } else { format!("{DOT}{}", spots_words(&p.from)) };
        parts.push(format!("{n} target{s}{place}"));
    }
    if e.targets.is_empty() {
        parts.push("no target".to_string());
    }
    parts.extend(e.cost.iter().map(|step| format!("cost: {}", cost_words(&step.op))));
    parts.join(DOT)
}

fn spots_words(spots: &[Spot]) -> String {
    let field = distinct(spots.iter().filter(|x| on_field(**x)).map(|x| x.rel));
    let mut bits: Vec<String> = Vec::new();
    if !field.is_empty() {
        bits.push(
            match field.as_slice() {
                [Rel::Them] => "they control",
                [Rel::You] => "you control",
                _ => "on the field",
            }
            .to_string(),
        );
    }
    let rest: Vec<&Spot> = spots.iter().filter(|x| !on_field(**x)).collect();
    bits.extend(whose_piles(&rest));
    bits.join(", ")
}

fn cost_words(op: &Op) -> String {
    let pick = |p: &Pick| {
        if p.ref_.as_deref() == Some(Pick::SELF) {
            "this card".to_string()
        } else {
            format!("{} card{}", p.n, if p.n > 1 { "s" } else { "" })
        }
    };
    match op {
        Op::Banish(o) => format!("banish {}", pick(&o.pick)),
        Op::Discard(o) => format!("discard {}", pick(&o.pick)),
        Op::Send(o) => format!("send {} to the GY", pick(&o.pick)),
        Op::Tribute(o) => format!("Tribute {}", pick(&o.pick)),
        Op::Detach(o) => format!("detach {}", o.n),
        Op::PayLp(o) => match &o.n {
            Num::Const(n) => format!("pay {n} LP"),
            _ => "pay LP".to_string(),
        },
        _ => "a cost".to_string(),
    }
}

// ---- the keys -----------------------------------------------------------------------------------------------------

/// `keys(body)`: the keys of a body, as the foot writes them, read off the window's own rows; `mac` as a Mac writes them.
#[must_use]
pub fn keys(body: Body, mac: bool) -> String {
    let k = |action: DeskAction, fallback: &str| {
        let mut rows = desk_shortcuts::ALL.iter();
        let row = rows.find(|r| r.action == action && r.scope == DeskScope::ShortcutWindow);
        row.map_or_else(|| fallback.to_string(), |r| desk_shortcuts::kbd(&r.chord, mac))
    };
    let enter = k(DeskAction::ShortcutConfirm, "Enter");
    let space = k(DeskAction::ShortcutToggle, "Space");
    let own = match body {
        Body::Which | Body::Option => "1\u{2013}9 \u{00b7} \u{2191}\u{2193}".to_string(),
        Body::YesNo => {
            format!("{}{DOT}{}", k(DeskAction::ShortcutYes, "Y"), k(DeskAction::ShortcutNo, "N"))
        }
        Body::Pick => {
            let tab = k(DeskAction::ShortcutNextPlace, "Tab");
            format!("1\u{2013}9 or {space} \u{00b7} \u{2190}\u{2192} \u{00b7} {tab} \u{00b7} type gy1")
        }
        Body::Place => {
            "1\u{2013}5 \u{00b7} Shift 1\u{2013}5 \u{00b7} 6 7 \u{00b7} 0 \u{00b7} A D E \u{00b7} \u{2190}\u{2192}"
                .to_string()
        }
        Body::Position => format!("A \u{00b7} D \u{00b7} E \u{00b7} {space}"),
        Body::Order => format!("\u{2191}\u{2193} \u{00b7} Alt \u{2191}\u{2193} move \u{00b7} {space}"),
        Body::Declare => "type \u{00b7} \u{2191}\u{2193} \u{00b7} 1\u{2013}9".to_string(),
    };
    format!("{own}{DOT}{enter}{DOT}Esc")
}

// ---- where it stands ----------------------------------------------------------------------------------------------

/// What the window reads of `DuelLayout`: the table's size, its field, where each hand stands, whether it has two sides
/// and whether the far hand is folded into a count.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Table {
    pub width: f32,
    pub height: f32,
    pub field: Slot,
    pub near_hand: Option<Slot>,
    pub far_hand: Option<Slot>,
    pub two_sided: bool,
    pub far_hand_folded: bool,
}

/// `ShortcutWindow.Band`: over the far half, over the near half, a band over a hand, or a phone's sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Band {
    FarHalf,
    NearHalf,
    FarBand,
    NearBand,
    Sheet,
    SheetHigh,
}

/// `ShortcutWindow.Placement`: the window's band, and its rectangle on the table.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Placement {
    pub band: Band,
    pub slot: Slot,
}

/// `place(l, lit, height, table, phone)`: where the window stands, `height` tall: never over a lit slot where some place
/// is clear of them all, else the place that covers least. `table` when the table itself is the answer.
#[must_use]
pub fn place(l: &Table, lit: &[Slot], height: f32, table: bool, phone: bool) -> Placement {
    let f = l.field;
    if phone {
        let sheet =
            |band, top: f32| Placement { band, slot: Slot { left: 0.0, top: top.max(0.0), width: l.width, height } };
        // On the bottom edge; above the near hand; at the top: the first that covers nothing asked for, else the least of it.
        let mut least = sheet(Band::Sheet, l.height - height);
        let above = l.near_hand.map(|near| near.top - height);
        for top in above.into_iter().chain([0.0]) {
            let p = sheet(Band::SheetHigh, top);
            if covered(lit, &p) < covered(lit, &least) {
                least = p;
            }
        }
        return least;
    }
    let h = height.min(l.height);
    let at = |band, top| Placement { band, slot: Slot { left: f.left, top, width: f.width, height: h } };
    let far_half = at(Band::FarHalf, f.top);
    let near_half = at(Band::NearHalf, (l.near_hand.map_or(f.bottom(), |n| n.top) - h).max(0.0));
    let far_hand = l.far_hand.filter(|_| l.two_sided && !l.far_hand_folded);
    let far_edge = at(Band::FarBand, far_hand.map_or(0.0, |s| (s.bottom() - h).max(0.0)));
    let near_edge = at(Band::NearBand, (l.height - h).max(0.0));
    let order =
        if table { [near_edge, far_edge, far_half, near_half] } else { [far_half, near_half, near_edge, far_edge] };
    if let Some(clear) = order.iter().find(|p| !lit.iter().any(|s| overlap(s, &p.slot) > 0.0)) {
        return *clear;
    }
    let mut least = order[0];
    for p in &order[1..] {
        if covered(lit, p) < covered(lit, &least) {
            least = *p;
        }
    }
    least
}

/// How much of what the question lights a place would lie over.
fn covered(lit: &[Slot], p: &Placement) -> f64 {
    lit.iter().fold(0.0_f64, |sum, s| sum + f64::from(overlap(s, &p.slot)))
}

/// `offered(d, typed)`: the words of a declaration offered while `typed` is typed, by their places in it.
#[must_use]
pub fn offered(among: &[String], typed: Option<&str>) -> Vec<usize> {
    let typed = typed.unwrap_or_default();
    let fits = |w: &String| kotlin::is_blank(typed) || kotlin::contains_ignore_case(w, typed);
    among.iter().enumerate().filter(|(_, w)| fits(w)).map(|(i, _)| i).collect()
}

/// `declared(d, typed, cursor)`: what Enter declares: the word the keys stand on where it is offered, else the first that is.
#[must_use]
pub fn declared(among: &[String], typed: Option<&str>, cursor: usize) -> Option<usize> {
    let shown = offered(among, typed);
    if shown.contains(&cursor) { Some(cursor) } else { shown.first().copied() }
}

/// `overlap(a, b)`: the area two rectangles share.
#[must_use]
pub fn overlap(a: &Slot, b: &Slot) -> f32 {
    let w = a.right().min(b.right()) - a.left.max(b.left);
    let h = a.bottom().min(b.bottom()) - a.top.max(b.top);
    if w > 0.01 && h > 0.01 { w * h } else { 0.0 }
}

/// `beside(l, anchor, width, height, inHand, gap)`: beside a card, as the verb strip stands: right of `anchor` where there
/// is room, else left; above a card in the hand. Kept inside the table.
#[must_use]
pub fn beside(l: &Table, anchor: &Slot, width: f32, height: f32, in_hand: bool, gap: f32) -> Slot {
    let (x, y) = if in_hand {
        (anchor.center_x() - width / 2.0, anchor.top - height - gap)
    } else {
        let right = anchor.right() + gap;
        let fits = right + width <= l.width - 4.0 || anchor.left - gap - width < 0.0;
        (if fits { right } else { anchor.left - gap - width }, anchor.top)
    };
    let left = x.clamp(0.0, (l.width - width).max(0.0));
    let top = y.clamp(0.0, (l.height - height).max(0.0));
    Slot { left, top, width, height }
}

/// The least a card's menu is tall, whatever stands round the card: two lines for a finger.
const MENU_LEAST: f32 = 96.0;

/// `menu(width, height, card, wide, tall, inHand, unit)`: where the menu of a card stands, never over the card itself, or a
/// double-tap's second tap would press a line of it: right of `card` where there is room, else left; over a card in the hand,
/// or one with no room at either side, or under it where there is more. It is no taller than its room there, and scrolls. The
/// table and the menu are each as wide and as tall as they are told, and `unit` is one dp in what they are measured in.
#[must_use]
pub fn menu(table: (f32, f32), card: &Slot, (wide, tall): (f32, f32), in_hand: bool, unit: f32) -> Slot {
    let (width, height) = table;
    let (gap, edge) = (6.0 * unit, 4.0 * unit);
    let (right, left) = (card.right() + gap, card.left - gap - wide);
    let fits = right + wide <= width - edge;
    if !in_hand && (fits || left >= 0.0) {
        let h = tall.min((height - 2.0 * edge).max(0.0));
        let top = card.top.clamp(0.0, (height - h).max(0.0));
        return Slot { left: if fits { right } else { left }, top, width: wide, height: h };
    }
    let (above, below) = (card.top - gap - edge, height - card.bottom() - gap - edge);
    let over = tall <= above || (tall > below && above >= below);
    let h = tall.min((if over { above } else { below }).max(MENU_LEAST * unit));
    let top = if over { card.top - gap - h } else { card.bottom() + gap };
    Slot {
        left: (card.center_x() - wide / 2.0).clamp(0.0, (width - wide).max(0.0)),
        top: top.clamp(0.0, (height - h).max(0.0)),
        width: wide,
        height: h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::duel_layout::{Asked, DuelSpot, HAND_CUT, solve};
    use crate::layout::form_factor::FormFactor;

    /// B616: the sheet lay over the very zones it asked for.
    #[test]
    fn on_a_phone_the_sheet_leaves_the_zones_it_asks_for_in_reach() {
        let form = FormFactor::Phone;
        let l = solve(&Asked {
            width: 412.0,
            height: 700.0,
            two_sided: true,
            form,
            bottom: 0,
            want_rails: true,
            column: false,
            cut: HAND_CUT,
        });
        let table = Table {
            width: l.width,
            height: l.height,
            field: l.field,
            near_hand: l.get(DuelSpot::Hand(0)),
            far_hand: l.get(DuelSpot::Hand(1)),
            two_sided: l.two_sided,
            far_hand_folded: l.far_hand_folded,
        };
        let row =
            |kind| (0..5).filter_map(|index| l.get(DuelSpot::Zone(Zone { seat: 0, kind, index }))).collect::<Vec<_>>();
        let (monsters, spells) = (row(ZoneKind::Monster), row(ZoneKind::Spell));
        assert_eq!((monsters.len(), spells.len()), (5, 5));
        for lit in [monsters.clone(), spells.clone(), [monsters, spells].concat()] {
            let p = place(&table, &lit, 220.0, true, true);
            assert!(lit.iter().all(|zone| overlap(zone, &p.slot) <= 0.0), "{p:?} covers what it asks for");
            assert!(p.slot.top >= 0.0 && p.slot.bottom() <= l.height + 0.01);
        }
    }

    /// B616: the foot said Enter, and Enter did nothing.
    #[test]
    fn enter_declares_what_the_keys_stand_on() {
        let among = ["DARK", "EARTH", "LIGHT"].map(String::from);
        assert_eq!(declared(&among, None, 1), Some(1));
        // Typed on, the first that still fits; and nothing where none does.
        assert_eq!(declared(&among, Some("li"), 0), Some(2));
        assert_eq!(declared(&among, Some("ar"), 1), Some(1));
        assert_eq!(declared(&among, Some("zz"), 0), None);
        assert_eq!(offered(&among, Some("ar")), [0, 1]);
    }
}
