//! `core/duel/mapper/TrainingExport.kt`: what the trainer learns from: the traced maps written as the files it reads. A
//! change on either side is a change to that contract. A map cut short writes nothing: its tables are what the order it was
//! searched in reached first, and a network trained on them would learn its own taste back.
//!
//! Parity lanes: `train-prior`, `train-loop`.

use std::collections::HashMap;

use super::board_query::pareto;
use super::board_read::{HEADS, MORE_IS_BETTER, THROUGH};
use super::map_deal::MapDeal;
use super::map_search::Mapped;
use crate::ai;
use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::Place;
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::table_key::TableKey;
use crate::duel::state::{PileKind, ZoneKind};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::sync::sha256;

pub use super::map_search::MOST_RECORDS;

/// `MapperVocab.PAD`.
pub const PAD: i32 = 0;
/// `MapperVocab.UNKNOWN`: a card the deck does not hold, or a token.
pub const UNKNOWN: i32 = 1;
const FIRST: usize = 2;

/// `MapperVocab`: the cards the network knows, by index. Only ever added to, so what it learned of a card stays that card's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapperVocab {
    cards: Vec<i32>,
    index: HashMap<i32, i32>,
}

impl MapperVocab {
    /// `MapperVocab.of(cards, previous)`: `previous`'s cards in their order, a card that left the deck among them, then the
    /// deck's others, sorted.
    #[must_use]
    pub fn new(cards: &[i32], previous: &[i32]) -> Self {
        let mut all = ai::distinct(previous.iter().copied());
        let mut added = ai::distinct(cards.iter().copied());
        added.retain(|c| !all.contains(c));
        added.sort_unstable();
        all.extend(added);
        let at = |i: usize| i32::try_from(i + FIRST).unwrap_or(i32::MAX);
        let index = all.iter().enumerate().map(|(i, c)| (*c, at(i))).collect();
        Self { cards: all, index }
    }

    /// `cards`.
    #[must_use]
    pub fn cards(&self) -> &[i32] {
        &self.cards
    }

    /// `of(code)`.
    #[must_use]
    pub fn index_of(&self, code: Option<i32>) -> i32 {
        code.and_then(|c| self.index.get(&c)).copied().unwrap_or(UNKNOWN)
    }

    /// `json()`: `vocab.json`.
    #[must_use]
    pub fn json(&self) -> String {
        file("cards", [0, -1].iter().chain(&self.cards).map(|c| whole(*c)).collect())
    }

    /// `hash()`: what a network is stamped with.
    #[must_use]
    pub fn hash(&self) -> String {
        hash_of(&self.json())
    }
}

/// A run file's stamp: the first sixteen of its hash.
pub(super) fn hash_of(text: &str) -> String {
    sha256::hex_text(text)[..16].to_string()
}

fn whole(n: i32) -> Element {
    Element::literal(n.to_string())
}

/// `{"version":1,"<key>":[…]}`.
fn file(key: &str, items: Vec<Element>) -> String {
    let mut out = Object::default();
    out.put("version", whole(1));
    out.put(key, Element::Array(items));
    json::to_text(&Element::Object(out))
}

/// The list a run file holds under `key`.
fn listed(text: &str, key: &str) -> Option<Vec<Element>> {
    match json::parse_strict(text).ok()?.as_object()?.get(key)? {
        Element::Array(items) => Some(items.clone()),
        _ => None,
    }
}

/// `MapperVocab.read(json)`: a vocabulary's cards, or none when it is none.
#[must_use]
pub fn read_vocab(text: &str) -> Option<Vec<i32>> {
    let cards: Option<Vec<i32>> = listed(text, "cards")?.iter().map(Element::int_or_null).collect();
    Some(cards?.into_iter().skip(FIRST).collect())
}

/// `TrainingExport.VERSION`.
pub const VERSION: i32 = 1;

/// `TrainingExport.Zone`, in the contract's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Hand,
    Deck,
    Extra,
    Gy,
    Banished,
    Monster,
    Spell,
    Field,
    Emz,
    Material,
}

impl Zone {
    fn ordinal(self) -> i32 {
        match self {
            Self::Hand => 0,
            Self::Deck => 1,
            Self::Extra => 2,
            Self::Gy => 3,
            Self::Banished => 4,
            Self::Monster => 5,
            Self::Spell => 6,
            Self::Field => 7,
            Self::Emz => 8,
            Self::Material => 9,
        }
    }

    fn of(place: &Place) -> Option<Self> {
        match place {
            Place::Zone(z) => Some(match z.kind {
                ZoneKind::Monster => Self::Monster,
                ZoneKind::Spell => Self::Spell,
                ZoneKind::Field => Self::Field,
                ZoneKind::Emz => Self::Emz,
            }),
            Place::Pile(p) => Some(match p.kind {
                PileKind::Hand => Self::Hand,
                PileKind::Deck => Self::Deck,
                PileKind::Extra => Self::Extra,
                PileKind::Gy => Self::Gy,
                PileKind::Banished => Self::Banished,
            }),
            Place::Under(_) => Some(Self::Material),
            Place::Void => None,
        }
    }
}

/// `Zone.DECK.ordinal`.
pub(super) const DECK_ZONE: i32 = 1;

/// `TrainingExport.grownHeads(current, previous)`.
#[must_use]
pub fn grown_heads(current: &[String], previous: &[String]) -> Vec<String> {
    let new = ai::distinct(current.iter().cloned());
    let new = new.into_iter().filter(|h| !previous.contains(h));
    ai::distinct(previous.iter().cloned()).into_iter().chain(new).collect()
}

/// `TrainingExport.readHeads(json)`.
#[must_use]
pub fn read_heads(text: &str) -> Option<Vec<String>> {
    listed(text, "traits")?.iter().map(|h| h.content().map(str::to_string)).collect()
}

/// `TrainingExport.heads(heads)`: `heads.json`.
#[must_use]
pub fn heads(heads: &[String]) -> String {
    file("traits", heads.iter().map(Element::string).collect())
}

/// `BoardTraits.HEADS`, as a run holds them.
#[must_use]
pub fn board_heads() -> Vec<String> {
    HEADS.iter().map(ToString::to_string).collect()
}

/// `TrainingExport.tokens(t, seat, vocab)`: `[card, zone, owner, face, pos]` for every card as `seat` sees the table, sorted.
#[must_use]
pub fn tokens(t: &FxTable, seat: i32, vocab: &MapperVocab) -> Vec<[i32; 5]> {
    let s = &t.state;
    let mut out = Vec::new();
    for c in s.cards.values() {
        let Some(place) = s.place_of(c.uid) else { continue };
        let Some(zone) = Zone::of(&place) else { continue };
        let side = match &place {
            Place::Zone(z) if z.kind != ZoneKind::Emz => z.seat,
            Place::Pile(p) => p.seat,
            Place::Under(u) => s.cards.get(u.host).map_or(c.owner, |host| host.controller),
            _ => c.controller,
        };
        let pos = match (zone, c.pos) {
            (Zone::Monster | Zone::Emz, CardPosition::FaceUpAtk | CardPosition::FaceDownAtk) => 1,
            (Zone::Monster | Zone::Emz, _) => 2,
            _ => 0,
        };
        let card = vocab.index_of(t.code(c.uid));
        out.push([card, zone.ordinal(), i32::from(side != seat), i32::from(c.face_up()), pos]);
    }
    out.sort_unstable();
    out
}

/// `TrainingExport.move(t, m, vocab)`: `[kind, card, effect, zone]`.
#[must_use]
pub fn move_row(t: &FxTable, m: &FxMove, vocab: &MapperVocab) -> [i32; 4] {
    let card = |uid: i32| vocab.index_of(t.code(uid));
    let zone = |uid: i32| t.state.place_of(uid).as_ref().and_then(Zone::of).map_or(0, Zone::ordinal);
    match m {
        FxMove::Activate { uid, effect } => {
            let at = t.script(*uid).and_then(|s| s.effects.iter().position(|e| e.id == *effect));
            let at = at.map_or(0, |i| i32::try_from(i + 1).unwrap_or(i32::MAX));
            [0, card(*uid), at, zone(*uid)]
        }
        FxMove::NormalSummon { uid, set } => [if *set { 2 } else { 1 }, card(*uid), 0, zone(*uid)],
        FxMove::Procedure { uid, proc } => [3, card(*uid), proc.wrapping_add(1), zone(*uid)],
        FxMove::Phase(DuelPhase::End) => [4, 0, 0, 0],
        FxMove::Phase(_) | FxMove::Pass | FxMove::Resolve => [5, 0, 0, 0],
    }
}

fn joined(cards: &[i32]) -> String {
    let mut sorted = cards.to_vec();
    sorted.sort_unstable();
    sorted.iter().map(ToString::to_string).collect::<Vec<_>>().join(".")
}

/// A hand's cards, sorted, and the seat order, the blanks beside it named when `fodder` is asked for.
pub(super) fn hand_key(deal: &MapDeal, fodder: bool) -> String {
    let beside = if fodder && !deal.fodder.is_empty() { format!("+{}", joined(&deal.fodder)) } else { String::new() };
    format!("{}{beside}/{}", joined(&deal.hand), if deal.first { "1st" } else { "2nd" })
}

/// `TrainingExport.handId(deal)`: what the trainer splits on: never the seed, so one hand over two deck orders stays on one
/// side.
#[must_use]
pub fn hand_id(deal: &MapDeal) -> String {
    hand_key(deal, true)
}

/// `TrainingExport.records(deal, mapped, vocab, heads, prior, most)`: a line for each decision whose moves reach an end. The
/// policy's target is the share of the position's own front each move reaches; the value's, the most of each trait any end
/// below it has. Both are measured, and neither is anyone's ranking.
#[must_use]
pub fn records(
    deal: &MapDeal,
    mapped: &Mapped,
    vocab: &MapperVocab,
    heads: &[String],
    prior: &str,
    most: usize,
) -> Vec<String> {
    if !mapped.reach_exact {
        return Vec::new();
    }
    let mut stress = ai::distinct(mapped.ends.iter().flat_map(|e| e.traits.through.keys().cloned()));
    stress.sort_by(|a, b| kotlin::compare(a, b));
    let dims: Vec<String> = MORE_IS_BETTER
        .iter()
        .map(ToString::to_string)
        .chain(stress.into_iter().map(|k| format!("{THROUGH}{k}")))
        .collect();
    let point = |i: usize| -> Vec<f64> {
        dims.iter().map(|d| mapped.ends[i].traits.get(d).unwrap_or(f64::NEG_INFINITY)).collect()
    };
    let hand = hand_id(deal);
    let mut out = Vec::new();
    for n in &mapped.nodes {
        if out.len() >= most {
            break;
        }
        let mut all: Vec<usize> = n.reach.iter().flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        if all.is_empty() {
            continue;
        }
        let points: Vec<Vec<f64>> = all.iter().map(|i| point(*i)).collect();
        let front: Vec<usize> = pareto::front(&points).into_iter().map(|i| all[i]).collect();
        let counts: Vec<f64> =
            n.reach.iter().map(|r| ai::count(r.iter().filter(|i| front.contains(i)).count())).collect();
        let total = counts.iter().fold(0.0, |sum, c| sum + c);
        let double = |x: f64| Element::literal(kotlin::double_to_string(x));
        let mut value = Object::default();
        for h in heads {
            let best = all.iter().filter_map(|i| mapped.ends[*i].traits.get(h)).reduce(f64::max);
            if let Some(best) = best {
                value.put(h, double(best));
            }
        }
        let rows = |of: Vec<Vec<i32>>| {
            Element::Array(of.into_iter().map(|r| Element::Array(r.into_iter().map(whole).collect())).collect())
        };
        let key = TableKey::new(&n.table, false).stored();
        let mut record = Object::default();
        record.put("v", whole(VERSION));
        record.put("hand", Element::string(&hand));
        record.put("pos", Element::string(format!("{:x}{:x}", key.a, key.b)));
        record.put("prior", Element::string(prior));
        record.put("step", whole(n.step));
        record.put("tokens", rows(tokens(&n.table, n.seat, vocab).iter().map(|r| r.to_vec()).collect()));
        record.put("moves", rows(n.moves.iter().map(|m| move_row(&n.table, m, vocab).to_vec()).collect()));
        record.put("policy", Element::Array(counts.iter().map(|c| double(c / total)).collect()));
        record.put("value", Element::Object(value));
        out.push(json::to_text(&Element::Object(record)));
    }
    out
}
