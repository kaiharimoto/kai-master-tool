//! `core/duel/DuelSelection.kt`: several cards, one action. A selection is a list of uids in the order they were picked;
//! what it can do is what every card in it can do, and doing it is one group in the log.
//!
//! A card the table's eyes cannot see is offered only the verbs that need not know what it is, decided by where it lies
//! alone, and is named by where it is.
//!
//! Parity lane: `duel-selection`.

use std::rc::Rc;

use super::Thrown;
use super::action::{self, DuelAction, Pile, Place, Under};
use super::rules::{self, distinct};
use super::state::{DuelState, PileKind, ZoneKind};
use super::text::notation;
use super::verbs::{self, CardKind, DuelCatalog, DuelVerb, name_of};
use super::word::Word;

/// `MANY`: the verbs that make sense on several cards at once, in the order a menu lists them.
pub const MANY: &[DuelVerb] = &[
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::BanishDown,
    DuelVerb::Hand,
    DuelVerb::DeckTop,
    DuelVerb::DeckBottom,
    DuelVerb::DeckShuffle,
    DuelVerb::Extra,
    DuelVerb::Target,
    DuelVerb::Attach,
    DuelVerb::Special,
    DuelVerb::Set,
    DuelVerb::Activate,
    DuelVerb::Flip,
    DuelVerb::Position,
    DuelVerb::Reveal,
    DuelVerb::Detach,
    DuelVerb::CounterUp,
];

/// `ORDERED`: the verbs that put the selection on a Deck in an order the person chooses.
pub const ORDERED: [DuelVerb; 2] = [DuelVerb::DeckTop, DuelVerb::DeckBottom];

/// What an unseen card takes wherever it lies, but to where it is already; what it takes in a zone as well; and what under another card.
const AWAY: [DuelVerb; 8] = [
    DuelVerb::Target,
    DuelVerb::Grave,
    DuelVerb::Banish,
    DuelVerb::BanishDown,
    DuelVerb::Hand,
    DuelVerb::DeckTop,
    DuelVerb::DeckBottom,
    DuelVerb::DeckShuffle,
];
const IN_A_ZONE: [DuelVerb; 3] = [DuelVerb::Flip, DuelVerb::Attach, DuelVerb::CounterUp];
const UNDER_ANOTHER: [DuelVerb; 4] = [DuelVerb::Detach, DuelVerb::Hand, DuelVerb::Banish, DuelVerb::DeckTop];

/// All of them, for the test that no verb is passed by ([`super::verb_lists`]).
#[cfg(test)]
pub(super) fn every_blind_verb() -> Vec<DuelVerb> {
    [&AWAY[..], &IN_A_ZONE, &UNDER_ANOTHER].concat()
}

/// `blindVerbs(s, uid)`: what a card the eyes cannot see takes, by where it lies alone.
#[must_use]
pub fn blind_verbs(s: &DuelState, uid: i32) -> Vec<DuelVerb> {
    let mut away = AWAY.to_vec();
    match s.place_of(uid) {
        Some(Place::Zone(_)) => {
            away.extend(IN_A_ZONE);
            away
        }
        Some(Place::Pile(p)) => {
            let not = match p.kind {
                PileKind::Hand => DuelVerb::Hand,
                PileKind::Gy => DuelVerb::Grave,
                PileKind::Banished => DuelVerb::Banish,
                PileKind::Deck | PileKind::Extra => DuelVerb::Target,
            };
            away.retain(|v| *v != not);
            away
        }
        Some(Place::Under(_)) => UNDER_ANOTHER.to_vec(),
        _ => Vec::new(),
    }
}

/// `verbs(s, uids, …)`: the verbs every card takes, in [`MANY`]'s order. `seat_for` is the seat acting on a card, `plays`
/// whether the person plays it or only points at it, `sees` whether the table's eyes see it. Fewer than two: nothing.
#[must_use]
pub fn verbs(
    s: &DuelState,
    uids: &[i32],
    catalog: &dyn DuelCatalog,
    seat_for: &dyn Fn(i32) -> i32,
    plays: &dyn Fn(i32) -> bool,
    sees: &dyn Fn(i32) -> bool,
) -> Vec<DuelVerb> {
    let live: Vec<i32> = uids.iter().copied().filter(|u| s.cards.contains(*u)).collect();
    if live.len() < 2 {
        return Vec::new();
    }
    // An Extra Deck monster by itself is offered the Extra Deck alone. Among others it takes nothing from them: sent to a hand
    // with the rest it goes back to the Extra Deck, and into a Deck it is left out, and said to be.
    let extra = |u: i32| s.card(u).is_some_and(|c| c.extra_deck);
    let mixed = !live.iter().all(|u| extra(*u));
    let mut common = MANY.to_vec();
    for u in live {
        let own = if !plays(u) {
            vec![DuelVerb::Target]
        } else if !sees(u) {
            blind_verbs(s, u)
        } else {
            let mut own = verbs::offered(s, seat_for(u), u, catalog, None);
            if mixed && extra(u) && own.contains(&DuelVerb::Extra) {
                own.extend([DuelVerb::Hand, DuelVerb::DeckTop, DuelVerb::DeckBottom, DuelVerb::DeckShuffle]);
            }
            own
        };
        common.retain(|v| own.contains(v));
    }
    common
}

/// `DuelSelection.Plan`: the actions as one group, and the cards left alone with why.
#[derive(Debug, Clone, Default)]
#[allow(missing_docs)]
pub struct Plan {
    pub actions: Vec<DuelAction>,
    pub skipped: Vec<(i32, String)>,
    pub needs_host: bool,
}

impl Plan {
    fn of(actions: Vec<DuelAction>) -> Self {
        Self { actions, ..Self::default() }
    }

    /// `ok`.
    #[must_use]
    pub fn ok(&self) -> bool {
        !self.actions.is_empty()
    }
}

/// `actions(s, uids, verb, …)`: `verb` on every card, in order, each on the table the one before left.
#[allow(clippy::too_many_arguments)] // Kotlin's own.
pub fn actions(
    s: &Rc<DuelState>,
    uids: &[i32],
    verb: DuelVerb,
    catalog: &dyn DuelCatalog,
    seat: i32,
    seat_for: &dyn Fn(i32) -> i32,
    host: Option<i32>,
    sees: &dyn Fn(i32) -> bool,
) -> Result<Plan, Thrown> {
    let live = live(s, uids);
    if live.is_empty() {
        return Ok(Plan::default());
    }
    match verb {
        DuelVerb::DeckTop | DuelVerb::DeckBottom | DuelVerb::DeckShuffle => {
            let (fit, not) = deckable(s, &live, catalog, sees);
            let skipped = not.into_iter().map(|u| (u, not_to_deck(s, u, catalog))).collect();
            let actions = match verb {
                DuelVerb::DeckShuffle => shuffled_in(s, &fit),
                _ => to_deck(s, &fit, verb == DuelVerb::DeckBottom),
            };
            return Ok(Plan { actions, skipped, needs_host: false });
        }
        DuelVerb::Target => {
            let arrow = action::Target { seat, from: None, to: live, on: true };
            return Ok(Plan::of(vec![DuelAction::Target(arrow)]));
        }
        DuelVerb::Reveal => {
            return Ok(Plan::of(vec![DuelAction::Reveal(action::Reveal { seat, uids: live, to: None })]));
        }
        DuelVerb::Attach => {
            let Some(host) = host else { return Ok(Plan { needs_host: true, ..Plan::default() }) };
            let under = |u| moved(u, Place::Under(Under { host, index: -1 }), "attach");
            return Ok(Plan::of(live.into_iter().filter(|u| *u != host).map(under).collect()));
        }
        _ => {}
    }
    let mut st = s.clone();
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for u in live {
        let r = verbs::plain(&st, seat_for(u), u, verb, catalog)?;
        if r.needs_target || r.needs_host {
            skipped.push((u, "one at a time".to_string()));
        } else if let Some(problem) = r.problem {
            skipped.push((u, problem));
        } else if let Ok(next) = rules::apply_all(&st, &r.actions, None)? {
            out.extend(r.actions);
            st = next;
        } else {
            skipped.push((u, "the table refused it".to_string()));
        }
    }
    Ok(Plan { actions: out, skipped, needs_host: false })
}

/// The cards of `uids` on the table, each once, in order.
fn live(s: &DuelState, uids: &[i32]) -> Vec<i32> {
    let mut out = distinct(uids);
    out.retain(|u| s.cards.contains(*u));
    out
}

fn moved(uid: i32, to: Place, how: &'static str) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos: None, how: Some(Word::Known(how)), over: false })
}

/// `deckable(s, uids, catalog, sees)`: the cards that go into a Deck, and those that do not: a token and an Extra Deck
/// monster. A card the eyes do not see goes with the rest.
#[must_use]
pub fn deckable(
    s: &DuelState,
    uids: &[i32],
    catalog: &dyn DuelCatalog,
    sees: &dyn Fn(i32) -> bool,
) -> (Vec<i32>, Vec<i32>) {
    uids.iter().partition(|u| {
        s.card(**u).is_some_and(|c| !sees(**u) || (!c.token && verbs::kind_of(c, catalog) != CardKind::ExtraMonster))
    })
}

fn not_to_deck(s: &DuelState, uid: i32, catalog: &dyn DuelCatalog) -> String {
    match s.card(uid) {
        Some(c) if !c.token => format!("{} goes to the Extra Deck, not the Deck", name_of(catalog, c)),
        _ => "a token leaves the duel".to_string(),
    }
}

fn deck_of(s: &DuelState, uid: i32) -> i32 {
    s.card(uid).map_or(0, |c| c.owner)
}

fn deck(seat: i32, bottom: bool) -> Pile {
    Pile { seat, kind: PileKind::Deck, at: Some(if bottom { Place::BOTTOM } else { Place::TOP }) }
}

/// `toDeck(s, order, bottom)`: `order` onto the Deck, read top first: the order the cards will stand in it.
#[must_use]
pub fn to_deck(s: &DuelState, order: &[i32], bottom: bool) -> Vec<DuelAction> {
    let mut placed = live(s, order);
    if !bottom {
        placed.reverse();
    }
    placed.into_iter().map(|u| moved(u, Place::Pile(deck(deck_of(s, u), bottom)), "return")).collect()
}

/// `randomToDeck(s, seat, order, bottom)`: `order` onto the Deck in an order chance picks, stamped on commit.
#[must_use]
pub fn random_to_deck(s: &DuelState, seat: i32, order: &[i32], bottom: bool) -> action::Pick {
    let among = live(s, order);
    let n = super::state::index_of(among.len());
    let how = Some(Word::Known("return"));
    action::Pick { seat, to: deck(seat, bottom), from: None, among, n, pos: None, how, salt: 0 }
}

/// `shuffledIn(s, order)`: every card into its owner's Deck, then each Deck it went into shuffled once.
#[must_use]
pub fn shuffled_in(s: &DuelState, order: &[i32]) -> Vec<DuelAction> {
    let live = live(s, order);
    let owners: Vec<i32> = live.iter().map(|u| deck_of(s, *u)).collect();
    let mut out: Vec<DuelAction> =
        live.into_iter().map(|u| moved(u, Place::Pile(deck(deck_of(s, u), false)), "shuffle")).collect();
    out.extend(distinct(&owners).into_iter().map(verbs::shuffle));
    out
}

/// `reorder(order, from, to)`: the card at `from` moved to `to`, both clamped.
#[must_use]
pub fn reorder(order: &[i32], from: i32, to: i32) -> Vec<i32> {
    let mut out = order.to_vec();
    let Some(last) = order.len().checked_sub(1) else { return out };
    let clamped = |i: i32| usize::try_from(i).unwrap_or(0).min(last);
    let u = out.remove(clamped(from));
    out.insert(clamped(to), u);
    out
}

/// `toggle(selection, uid)`: with the card in it, or out of it when it was.
#[must_use]
pub fn toggle(selection: &[i32], uid: i32) -> Vec<i32> {
    if selection.contains(&uid) { rules::minus_first(selection, uid) } else { [selection, &[uid]].concat() }
}

/// `rowOf(s, uid, hand)`: the cards that share a row with it as the table lays them. `hand` is a hand in the order the
/// eyes are shown it.
#[must_use]
pub fn row_of(s: &DuelState, uid: i32, hand: &dyn Fn(i32) -> Vec<i32>) -> Option<Vec<i32>> {
    match s.place_of(uid)? {
        Place::Pile(p) if p.kind == PileKind::Hand => Some(hand(p.seat)),
        Place::Pile(p) => Some(s.seat(p.seat).ok()?.pile(p.kind).to_vec()),
        Place::Zone(z) => {
            let seat = s.seat(z.seat).ok()?;
            match z.kind {
                ZoneKind::Monster => Some(seat.monsters.iter().flatten().copied().collect()),
                ZoneKind::Spell => Some(seat.spells.iter().flatten().copied().collect()),
                ZoneKind::Field | ZoneKind::Emz => None,
            }
        }
        _ => None,
    }
}

/// `range(s, selection, anchor, uid, hand)`: every card from `anchor` to `uid` in the row they share added to the
/// selection, in the row's order from the anchor; when they share none, `uid` toggled.
#[must_use]
pub fn range(
    s: &DuelState,
    selection: &[i32],
    anchor: Option<i32>,
    uid: i32,
    hand: &dyn Fn(i32) -> Vec<i32>,
) -> Vec<i32> {
    let row = anchor.and_then(|a| row_of(s, a, hand));
    let place = |u: i32| row.as_ref().and_then(|r| r.iter().position(|x| *x == u));
    let (Some(a), Some(b), Some(row)) = (anchor.and_then(place), place(uid), &row) else {
        return toggle(selection, uid);
    };
    let mut run = row[a.min(b)..=a.max(b)].to_vec();
    if a > b {
        run.reverse();
    }
    distinct(&[selection, &run].concat())
}

/// `DuelSelection.Label`: a selected card's words, its coordinate, and whether the name is its own.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Label {
    pub name: String,
    pub coord: Option<String>,
    pub named: bool,
}

impl std::fmt::Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.coord {
            Some(coord) => write!(f, "{} \u{00b7} {coord}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// `label(s, uid, sees, catalog, viewer, secret)`: a selected card for `viewer`'s eyes: its name when it `sees`, else
/// where it is.
#[must_use]
pub fn label(s: &DuelState, uid: i32, sees: bool, catalog: &dyn DuelCatalog, viewer: i32, secret: i64) -> Label {
    let Some(c) = s.card(uid) else {
        return Label { name: "a card".to_string(), coord: None, named: false };
    };
    let coord = notation::coord_of(s, uid, viewer, secret);
    if sees {
        return Label { name: name_of(catalog, c), coord, named: true };
    }
    let words = match s.place_of(uid) {
        Some(Place::Zone(_)) => "a face-down card",
        Some(Place::Pile(_)) => "a hidden card",
        _ => "a card",
    };
    Label { name: words.to_string(), coord, named: false }
}

/// `orderHead(bottom)`.
#[must_use]
pub fn order_head(bottom: bool) -> &'static str {
    if bottom { "Bottom of the Deck, top first" } else { "Top of the Deck, top first" }
}
