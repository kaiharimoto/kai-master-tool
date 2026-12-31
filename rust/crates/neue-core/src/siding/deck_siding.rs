//! `core/siding/DeckSiding.kt`: a plan per turn against each opponent, kept under the `.ydkx` payload's `siding`
//! key; the legacy tool's `sidingPatterns` read, never written; and the arithmetic of a plan against a deck.

use crate::json::{Element, Object};
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;

/// `SidingCodec.KEY`.
pub const KEY: &str = "siding";
/// `SidingCodec.COVERS`: how many cards an opponent is known by.
pub const COVERS: usize = 3;
const LEGACY: &str = "sidingPatterns";

/// `Turn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Going first.
    First,
    /// Going second.
    Second,
}

impl Turn {
    /// `entries`.
    pub const ENTRIES: [Turn; 2] = [Turn::First, Turn::Second];

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        if self == Turn::First { "Going first" } else { "Going second" }
    }

    /// The title inside a sentence.
    #[must_use]
    pub fn words(self) -> &'static str {
        if self == Turn::First { "going first" } else { "going second" }
    }

    /// `theirs`: the other player's turn in the same game.
    #[must_use]
    pub fn theirs(self) -> Self {
        if self == Turn::First { Turn::Second } else { Turn::First }
    }
}

/// `SidePlan`: what goes out and comes in, why, and which copies are picked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidePlan {
    /// Out of the Main and Extra Decks.
    pub out: Vec<CardId>,
    /// In from the Side Deck.
    pub into: Vec<CardId>,
    /// Why.
    pub note: String,
    /// The copies picked to go out, by card.
    pub out_copies: Vec<(CardId, Vec<i32>)>,
    /// The copies picked to come in, by card.
    pub in_copies: Vec<(CardId, Vec<i32>)>,
}

impl SidePlan {
    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.out.is_empty() && self.into.is_empty() && kotlin::is_blank(&self.note)
    }

    /// `sided`.
    #[must_use]
    pub fn sided(&self) -> bool {
        !self.out.is_empty() || !self.into.is_empty()
    }

    /// `balance`: in minus out.
    #[must_use]
    pub fn balance(&self) -> i64 {
        i64::try_from(self.into.len()).unwrap_or(i64::MAX) - i64::try_from(self.out.len()).unwrap_or(i64::MAX)
    }

    /// `outCount`.
    #[must_use]
    pub fn out_count(&self, card: CardId) -> usize {
        count(&self.out, card)
    }

    /// `inCount`.
    #[must_use]
    pub fn in_count(&self, card: CardId) -> usize {
        count(&self.into, card)
    }

    /// `plusOut`: one more copy of `card` out, the copy picked `at` when one was.
    #[must_use]
    pub fn plus_out(mut self, card: CardId, at: Option<i32>) -> Self {
        self.out.push(card);
        self.out_copies = trimmed(picked(self.out_copies, card, at), &self.out);
        self
    }

    /// `plusIn`.
    #[must_use]
    pub fn plus_in(mut self, card: CardId, at: Option<i32>) -> Self {
        self.into.push(card);
        self.in_copies = trimmed(picked(self.in_copies, card, at), &self.into);
        self
    }

    /// `minusOut`: one copy of `card` back, the copy `at` when it names one, else the last picked beyond the count.
    #[must_use]
    pub fn minus_out(mut self, card: CardId, at: Option<i32>) -> Self {
        minus_one(&mut self.out, card);
        self.out_copies = trimmed(unpicked(self.out_copies, card, at), &self.out);
        self
    }

    /// `minusIn`.
    #[must_use]
    pub fn minus_in(mut self, card: CardId, at: Option<i32>) -> Self {
        minus_one(&mut self.into, card);
        self.in_copies = trimmed(unpicked(self.in_copies, card, at), &self.into);
        self
    }
}

/// The copies picked, by card.
type Copies = Vec<(CardId, Vec<i32>)>;

/// `picked`: `at` put last among the card's picks.
fn picked(mut copies: Copies, card: CardId, at: Option<i32>) -> Copies {
    let Some(at) = at.filter(|n| *n >= 0) else { return copies };
    if let Some((_, picks)) = copies.iter_mut().find(|(c, _)| *c == card) {
        // Kotlin's `list - element` takes out the first alone.
        if let Some(old) = picks.iter().position(|n| *n == at) {
            picks.remove(old);
        }
        picks.push(at);
    } else {
        copies.push((card, vec![at]));
    }
    copies
}

/// `unpicked`.
fn unpicked(mut copies: Copies, card: CardId, at: Option<i32>) -> Copies {
    if let Some((_, picks)) = copies.iter_mut().find(|(c, _)| *c == card)
        && let Some(old) = picks.iter().position(|n| Some(*n) == at)
    {
        picks.remove(old);
    }
    copies
}

/// `trimmed`: no card picked more often than the plan moves it, and no empty entries.
fn trimmed(mut copies: Copies, moved: &[CardId]) -> Copies {
    for (card, picks) in &mut copies {
        picks.truncate(count(moved, *card));
    }
    copies.retain(|(_, picks)| !picks.is_empty());
    copies
}

/// `minusOne`: the last copy.
fn minus_one(list: &mut Vec<CardId>, card: CardId) {
    if let Some(at) = list.iter().rposition(|id| *id == card) {
        list.remove(at);
    }
}

/// `Matchup`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matchup {
    /// Its id.
    pub id: String,
    /// The opponent's name.
    pub name: String,
    /// The web deck it is against.
    pub deck_id: Option<String>,
    /// Notes.
    pub note: String,
    /// Going first.
    pub first: SidePlan,
    /// Going second.
    pub second: SidePlan,
    /// The cards the opponent is known by.
    pub covers: Vec<CardId>,
}

impl Matchup {
    /// `plan`.
    #[must_use]
    pub fn plan(&self, turn: Turn) -> &SidePlan {
        if turn == Turn::First { &self.first } else { &self.second }
    }

    /// `started`: whether anything is written here: cards moved for a turn, its reason, or a note on the matchup.
    #[must_use]
    pub fn started(&self) -> bool {
        !self.first.is_empty() || !self.second.is_empty() || !kotlin::is_blank(&self.note)
    }

    /// `withPlan`.
    #[must_use]
    pub fn with_plan(mut self, turn: Turn, plan: SidePlan) -> Self {
        *(if turn == Turn::First { &mut self.first } else { &mut self.second }) = plan;
        self
    }

    /// `mark`: `■` sided with its reason, `□` sided, `·` not yet.
    #[must_use]
    pub fn mark(&self, turn: Turn) -> char {
        let plan = self.plan(turn);
        if plan.sided() && !kotlin::is_blank(&plan.note) {
            '■'
        } else if plan.sided() {
            '□'
        } else {
            '·'
        }
    }
}

/// `DeckSiding`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeckSiding {
    /// Every matchup, in the order made.
    pub matchups: Vec<Matchup>,
}

impl DeckSiding {
    /// `byId`.
    #[must_use]
    pub fn by_id(&self, id: Option<&str>) -> Option<&Matchup> {
        let id = id?;
        self.matchups.iter().find(|m| m.id == id)
    }

    /// `against`: the matchup against the deck `deck_id`, or linked to no deck and against one called `name`. Of several, the
    /// one made last that says anything, else the first of the linked, else the first so called (B23).
    #[must_use]
    pub fn against(&self, deck_id: Option<&str>, name: Option<&str>) -> Option<&Matchup> {
        let plain = |text: &str| kotlin::lowercase(kotlin::trim(text));
        let name = name.map(plain).filter(|n| !n.is_empty());
        let linked = |m: &&Matchup| deck_id.is_some() && m.deck_id.as_deref() == deck_id;
        let called = |m: &&Matchup| m.deck_id.is_none() && name.as_ref().is_some_and(|name| plain(&m.name) == *name);
        let all = || self.matchups.iter();
        let used = all().rfind(|m| m.started() && (linked(m) || called(m)));
        used.or_else(|| all().find(linked)).or_else(|| all().find(called))
    }

    /// The matchups that mean one of `opponents` (each its deck's id and its name) and are not the one [`Self::against`] reads, so no page sides
    /// by them, each with the name of whom it means: a deck may hold a second plan from before one was kept for each opponent (B23).
    #[must_use]
    pub fn beside(&self, opponents: &[(&str, &str)]) -> Vec<(String, &Matchup)> {
        let used: Vec<&str> =
            opponents.iter().filter_map(|(id, name)| Some(self.against(Some(id), Some(name))?.id.as_str())).collect();
        let plain = |text: &str| kotlin::lowercase(kotlin::trim(text));
        let means = |m: &Matchup| {
            let is = |(id, name): &&(&str, &str)| {
                m.deck_id.as_deref().map_or_else(|| plain(&m.name) == plain(name), |d| d == *id)
            };
            opponents.iter().find(is).map(|(_, name)| (*name).to_string())
        };
        let left = self.matchups.iter().filter(|m| !used.contains(&m.id.as_str()));
        left.filter_map(|m| Some((means(m)?, m))).collect()
    }

    /// `put`: `matchup` in place of the one with its id, else last.
    #[must_use]
    pub fn with_matchup(mut self, matchup: Matchup) -> Self {
        if self.by_id(Some(&matchup.id)).is_none() {
            self.matchups.push(matchup);
            return self;
        }
        for old in self.matchups.iter_mut().filter(|m| m.id == matchup.id) {
            old.clone_from(&matchup);
        }
        self
    }

    /// `remove`.
    #[must_use]
    pub fn remove(mut self, id: &str) -> Self {
        self.matchups.retain(|m| m.id != id);
        self
    }

    /// `remapped`: every web deck id through `ids`; one `ids` does not know is dropped, the name kept.
    #[must_use]
    pub fn remapped(&self, ids: &[(&str, &str)]) -> Self {
        let matchups = self
            .matchups
            .iter()
            .map(|m| Matchup {
                deck_id: m
                    .deck_id
                    .as_deref()
                    .and_then(|d| ids.iter().find(|(from, _)| *from == d))
                    .map(|(_, to)| (*to).to_string()),
                ..m.clone()
            })
            .collect();
        Self { matchups }
    }
}

/// A quoted string's text.
fn string(obj: &Object, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(Element::Primitive { content, is_string: true }) => Some(content.clone()),
        _ => None,
    }
}

/// Passcodes, as numbers or as the strings the legacy tool wrote; only positive ones.
fn ids(element: Option<&Element>) -> Vec<CardId> {
    let Some(Element::Array(items)) = element else { return Vec::new() };
    items
        .iter()
        .filter_map(|e| {
            let content = e.content()?;
            let n = e.int_or_null().or_else(|| kotlin::to_int_or_null(kotlin::trim(content)))?;
            (n > 0).then_some(CardId(n))
        })
        .collect()
}

/// `{ "passcode": [copy, …] }`, each card positive, each copy not negative, an empty list left out.
fn copies(element: Option<&Element>) -> Vec<(CardId, Vec<i32>)> {
    let Some(Element::Object(obj)) = element else { return Vec::new() };
    let mut out: Vec<(CardId, Vec<i32>)> = Vec::new();
    for (key, value) in obj.entries() {
        let Some(card) = kotlin::to_int_or_null(key).filter(|n| *n > 0).map(CardId) else { continue };
        let mut picks: Vec<i32> = Vec::new();
        if let Element::Array(items) = value {
            for n in items.iter().filter_map(Element::int_or_null).filter(|n| *n >= 0) {
                if !picks.contains(&n) {
                    picks.push(n);
                }
            }
        }
        if picks.is_empty() {
            continue;
        }
        match out.iter_mut().find(|(c, _)| *c == card) {
            Some(entry) => entry.1 = picks,
            None => out.push((card, picks)),
        }
    }
    out
}

fn plan(element: Option<&Element>) -> SidePlan {
    let Some(Element::Object(obj)) = element else { return SidePlan::default() };
    SidePlan {
        out: ids(obj.get("out")),
        into: ids(obj.get("in")),
        note: string(obj, "note").unwrap_or_default(),
        out_copies: copies(obj.get("outCopies")),
        in_copies: copies(obj.get("inCopies")),
    }
}

/// `SidingCodec.read`: the `siding` key, else the legacy patterns.
#[must_use]
pub fn read(extended: Option<&Object>) -> DeckSiding {
    let Some(node) = extended.and_then(|e| e.get(KEY)).and_then(Element::as_object) else {
        return read_legacy(extended.and_then(|e| e.get(LEGACY)).and_then(Element::as_object));
    };
    let Some(Element::Array(list)) = node.get("matchups") else { return DeckSiding::default() };
    let mut matchups: Vec<Matchup> = Vec::new();
    for (i, element) in list.iter().enumerate() {
        let Some(obj) = element.as_object() else { continue };
        let id = string(obj, "id").unwrap_or_else(|| format!("m-{i}"));
        if matchups.iter().any(|m| m.id == id) {
            continue;
        }
        let mut covers: Vec<CardId> = Vec::new();
        for card in ids(obj.get("covers")) {
            if !covers.contains(&card) && covers.len() < COVERS {
                covers.push(card);
            }
        }
        matchups.push(Matchup {
            id,
            name: string(obj, "name").unwrap_or_else(|| "Opponent".to_string()),
            deck_id: string(obj, "deck"),
            note: string(obj, "note").unwrap_or_default(),
            first: plan(obj.get("first")),
            second: plan(obj.get("second")),
            covers,
        });
    }
    DeckSiding { matchups }
}

fn read_legacy(patterns: Option<&Object>) -> DeckSiding {
    let Some(patterns) = patterns else { return DeckSiding::default() };
    let mut matchups = Vec::new();
    for (i, (key, value)) in patterns.entries().enumerate() {
        let Some(obj) = value.as_object() else { continue };
        let name = string(obj, "deckName")
            .filter(|n| !kotlin::is_blank(n))
            .or_else(|| string(obj, "ydkDeckName"))
            .unwrap_or_else(|| key.to_string());
        // The oldest shape had one plan, { out, in }, which the legacy tool read as going first.
        let flat = obj.get("goingFirst").is_none() && obj.get("goingSecond").is_none();
        matchups.push(Matchup {
            id: format!("legacy-{i}"),
            name,
            first: if flat { plan(Some(value)) } else { plan(obj.get("goingFirst")) },
            second: if flat { SidePlan::default() } else { plan(obj.get("goingSecond")) },
            ..Matchup::default()
        });
    }
    DeckSiding { matchups }
}

/// `SidingCodec.write`: `extended` with the siding key rewritten after the others, or removed when there is none. Beside the legacy
/// tool's plans an empty one is written, or they would be read again (B1096).
#[must_use]
pub fn write(extended: Option<&Object>, siding: &DeckSiding) -> Option<Object> {
    let mut out = Object::default();
    for (key, value) in extended.map(Object::entries).into_iter().flatten() {
        if key != KEY {
            out.put(key, value.clone());
        }
    }
    let legacy = read_legacy(out.get(LEGACY).and_then(Element::as_object));
    if !siding.matchups.is_empty() || !legacy.matchups.is_empty() {
        out.put(KEY, node(siding));
    }
    (!out.is_empty()).then_some(out)
}

/// `SidingCodec.node`: the siding key's value alone.
#[must_use]
pub fn node(siding: &DeckSiding) -> Element {
    let matchups = siding
        .matchups
        .iter()
        .map(|m| {
            let mut o = Object::default();
            o.put("id", Element::string(&m.id));
            o.put("name", Element::string(&m.name));
            if let Some(deck) = &m.deck_id {
                o.put("deck", Element::string(deck));
            }
            if !kotlin::is_blank(&m.note) {
                o.put("note", Element::string(&m.note));
            }
            o.put("first", plan_node(&m.first));
            o.put("second", plan_node(&m.second));
            if !m.covers.is_empty() {
                o.put("covers", numbers(&m.covers));
            }
            Element::Object(o)
        })
        .collect();
    let mut node = Object::default();
    node.put("matchups", Element::Array(matchups));
    Element::Object(node)
}

fn numbers(ids: &[CardId]) -> Element {
    Element::Array(ids.iter().map(|id| Element::literal(id.0.to_string())).collect())
}

fn plan_node(p: &SidePlan) -> Element {
    let mut o = Object::default();
    o.put("out", numbers(&p.out));
    o.put("in", numbers(&p.into));
    if !kotlin::is_blank(&p.note) {
        o.put("note", Element::string(&p.note));
    }
    for (key, copies) in [("outCopies", &p.out_copies), ("inCopies", &p.in_copies)] {
        if !copies.is_empty() {
            let mut node = Object::default();
            for (card, picks) in copies {
                node.put(
                    card.0.to_string(),
                    Element::Array(picks.iter().map(|n| Element::literal(n.to_string())).collect()),
                );
            }
            o.put(key, Element::Object(node));
        }
    }
    Element::Object(o)
}

/// `SidingCodec.remap`: `extended` with every web deck id its siding names replaced; as it was when it has no siding.
#[must_use]
pub fn remap(extended: Option<&Object>, ids: &[(&str, &str)]) -> Option<Object> {
    if extended.and_then(|e| e.get(KEY)).and_then(Element::as_object).is_none() {
        return extended.cloned();
    }
    write(extended, &read(extended).remapped(ids))
}

fn count(ids: &[CardId], card: CardId) -> usize {
    ids.iter().filter(|id| **id == card).count()
}

/// `SidingMath.outOf`: copies in the Main and Extra Decks.
#[must_use]
pub fn out_of(deck: &Deck, card: CardId) -> usize {
    count(&deck.main, card) + count(&deck.extra, card)
}

/// `SidingMath.inOf`: copies in the Side Deck.
#[must_use]
pub fn in_of(deck: &Deck, card: CardId) -> usize {
    count(&deck.side, card)
}

/// `SidingMath.canOut`.
#[must_use]
pub fn can_out(deck: &Deck, plan: &SidePlan, card: CardId) -> bool {
    count(&plan.out, card) < out_of(deck, card)
}

/// `SidingMath.canIn`.
#[must_use]
pub fn can_in(deck: &Deck, plan: &SidePlan, card: CardId) -> bool {
    count(&plan.into, card) < in_of(deck, card)
}

/// `SidingMath.counted`: each card once with its copies, in first-seen order.
#[must_use]
pub fn counted(ids: &[CardId]) -> Vec<(CardId, usize)> {
    let mut out: Vec<(CardId, usize)> = Vec::new();
    for id in ids {
        match out.iter_mut().find(|(seen, _)| seen == id) {
            Some((_, n)) => *n += 1,
            None => out.push((*id, 1)),
        }
    }
    out
}

/// `SidingMath.stale`: the copies the plan names that the deck no longer has, outs then ins.
#[must_use]
pub fn stale(deck: &Deck, plan: &SidePlan) -> Vec<(CardId, usize)> {
    let outs = counted(&plan.out)
        .into_iter()
        .filter_map(|(c, n)| n.checked_sub(out_of(deck, c)).filter(|d| *d > 0).map(|d| (c, d)));
    let ins = counted(&plan.into)
        .into_iter()
        .filter_map(|(c, n)| n.checked_sub(in_of(deck, c)).filter(|d| *d > 0).map(|d| (c, d)));
    outs.chain(ins).collect()
}

/// `SidingMath.balanceWords`.
#[must_use]
pub fn balance_words(plan: &SidePlan) -> String {
    match plan.balance() {
        0 => "even".to_string(),
        n if n > 0 => format!("{n} more in"),
        n => format!("{} more out", -n),
    }
}

/// The first copy of `card` in `list`, taken out.
fn take(list: &mut Vec<CardId>, card: CardId) -> bool {
    list.iter().position(|id| *id == card).map(|at| list.remove(at)).is_some()
}

/// `SidingMath.postSide`: the deck after siding. Copies the deck does not have are ignored.
pub fn post_side(deck: &Deck, plan: &SidePlan, is_extra: impl Fn(CardId) -> bool) -> Deck {
    let (mut main, mut extra, mut side) = (deck.main.clone(), deck.extra.clone(), deck.side.clone());
    for card in &plan.out {
        // An Extra Deck card is looked for there first, any other in the Main Deck first.
        let (first, then) = if is_extra(*card) { (&mut extra, &mut main) } else { (&mut main, &mut extra) };
        let taken = take(first, *card) || take(then, *card);
        if taken {
            side.push(*card);
        }
    }
    for card in &plan.into {
        if take(&mut side, *card) {
            if is_extra(*card) { extra.push(*card) } else { main.push(*card) }
        }
    }
    Deck { main, extra, side }
}

/// `LoungeMatch.check`: whether `proposed` is a legal siding of `kept`, the problem in words, or none: card for card, the
/// Side Deck the same size, 40 to 60 in the Main Deck (or no smaller than it came), at most 15 in the Extra Deck, and each
/// card where it belongs. `is_extra` is none for a card not known, which is not judged.
pub fn check(kept: &Deck, proposed: &Deck, is_extra: impl Fn(CardId) -> Option<bool>) -> Option<String> {
    let all = |deck: &Deck| {
        let mut cards: Vec<CardId> = [&deck.main, &deck.extra, &deck.side].into_iter().flatten().copied().collect();
        cards.sort_by_key(|id| id.0);
        cards
    };
    if all(kept) != all(proposed) {
        return Some("Siding moves cards between your decks: none may come in or go out".to_string());
    }
    if proposed.side.len() != kept.side.len() {
        return Some(format!("Side card for card: your Side Deck stays at {}", kept.side.len()));
    }
    let least = kept.main.len().min(40);
    if proposed.main.len() < least {
        return Some(format!("Your Main Deck needs at least {least} cards"));
    }
    if proposed.main.len() > 60 {
        return Some("Your Main Deck holds at most 60 cards".to_string());
    }
    if proposed.extra.len() > 15 {
        return Some("Your Extra Deck holds at most 15 cards".to_string());
    }
    if proposed.main.iter().any(|id| is_extra(*id) == Some(true)) {
        return Some("An Extra Deck card cannot go in the Main Deck".to_string());
    }
    if proposed.extra.iter().any(|id| is_extra(*id) == Some(false)) {
        return Some("Only Extra Deck cards go in the Extra Deck".to_string());
    }
    None
}

/// `SidingMath.legalAfter`: what is wrong with the deck `plan` leaves of `deck`, or none.
pub fn legal_after(deck: &Deck, plan: &SidePlan, is_extra: impl Fn(CardId) -> Option<bool>) -> Option<String> {
    check(deck, &post_side(deck, plan, |id| is_extra(id) == Some(true)), is_extra)
}

/// `SidingMarks.ordinals`: each position's place among the copies of its card.
#[must_use]
pub fn ordinals(cards: &[CardId]) -> Vec<usize> {
    cards.iter().enumerate().map(|(i, card)| count(cards.get(..i).unwrap_or_default(), *card)).collect()
}

/// `SidingMarks.of`: for each position of `cards`, whether the plan marks that copy: the picked copies the section
/// still has, then the first ones not picked.
#[must_use]
pub fn marks(cards: &[CardId], moved: &[CardId], picked: &[(CardId, Vec<i32>)]) -> Vec<bool> {
    let mut marked: Vec<(CardId, Vec<usize>)> = Vec::new();
    for (card, n) in counted(moved) {
        let have = count(cards, card);
        let mut chosen: Vec<usize> = Vec::new();
        for pick in picked.iter().filter(|(c, _)| *c == card).flat_map(|(_, p)| p) {
            if let Ok(at) = usize::try_from(*pick)
                && at < have
                && !chosen.contains(&at)
                && chosen.len() < n
            {
                chosen.push(at);
            }
        }
        let rest: Vec<usize> = (0..have).filter(|at| !chosen.contains(at)).take(n - chosen.len()).collect();
        chosen.extend(rest);
        marked.push((card, chosen));
    }
    let places = ordinals(cards);
    cards
        .iter()
        .zip(places)
        .map(|(card, at)| marked.iter().any(|(c, chosen)| c == card && chosen.contains(&at)))
        .collect()
}
