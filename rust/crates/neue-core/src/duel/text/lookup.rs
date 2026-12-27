//! `core/duel/text/DuelCommand.kt`'s `lookup`, `find` and `zoneOf`: the card a typed name, coordinate or `#uid` means, and
//! the zone a typed place means.
//!
//! Only what the seat may see is ever matched by name, plus its own Deck and Extra Deck, whose list it knows.
//!
//! Parity lane: `duel-lookup`.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::ai::vision::name_match;
use crate::duel::Thrown;
use crate::duel::action::{Place, Zone};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::verbs::{DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin::{self, regex::Regex};

use super::command::NO_CARD;
use super::{distinct, name_score, notation, phonetic};

/// `DuelCommand.Want`: what a command wants of the card it names, so the lookup reaches where a player would.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Want {
    #[default]
    Any,
    Hand,
    Play,
    Away,
    Target,
}

/// `DuelCommand.Lookup`: a name looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// One card.
    One(i32),
    /// None: why, what the player may have meant, and the words those replace.
    None(Missing),
    /// Several different cards it could mean.
    Many(Vec<String>),
}

/// `DuelCommand.Lookup.None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Missing {
    pub why: String,
    pub choices: Vec<String>,
    pub query: Option<String>,
}

impl Missing {
    /// Only why.
    #[must_use]
    pub fn new(why: impl Into<String>) -> Self {
        Self { why: why.into(), ..Self::default() }
    }
}

fn missing(why: impl Into<String>) -> Lookup {
    Lookup::None(Missing::new(why))
}

/// How a name is looked up, each what [`lookup`]'s Kotlin takes by name with a default.
#[derive(Debug, Clone, Copy, Default)]
pub struct Search {
    /// `want`.
    pub want: Want,
    /// `from`: only this pile.
    pub from: Option<PileKind>,
    /// `fieldOnly`.
    pub field_only: bool,
    /// `everywhere`: both seats' cards, and it names what it finds.
    pub everywhere: bool,
    /// `secret`: the duel's, for the order of the other hand.
    pub secret: i64,
    /// `anyCopy`: copies of one name on the field are interchangeable to the caller.
    pub any_copy: bool,
}

static UID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#(\d+)$", false));
static THEIRS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(their|theirs|opp|opponent|opponents|opponent's|the opponent's)\s+", true));
static MINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(my|mine|own)\s+", true));

/// The text after `re`'s match at its head, or none.
pub(super) fn past(re: &Regex, text: &str) -> Option<String> {
    re.find(text).map(|f| text.chars().skip(f.end).collect())
}

/// `find(query, …)`: the card the query names, or none, for a caller that needs only one.
pub fn find(
    query: &str,
    s: &DuelState,
    seat: i32,
    catalog: &dyn DuelCatalog,
    from: Option<PileKind>,
    field_only: bool,
) -> Result<Option<i32>, Thrown> {
    let how = Search { from, field_only, ..Search::default() };
    Ok(match lookup(query, s, seat, catalog, &how)? {
        Lookup::One(uid) => Some(uid),
        _ => None,
    })
}

/// A card of the seat's own Deck or Extra Deck, whose list it knows.
pub(crate) fn listed(s: &DuelState, uid: i32, seat: i32) -> bool {
    s.card(uid).is_some_and(|c| c.owner == seat)
        && matches!(s.place_of(uid), Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra))
}

/// `lookup(query, …)`: the card `query` names. A coordinate is the card there, before any name; a name is looked for tier
/// by tier in the order `want` reaches, and the first tier with a match wins; when no spelling matches, by edit distance
/// and by sound, a sure match taken, else "Did you mean".
pub fn lookup(
    query: &str,
    s: &DuelState,
    seat: i32,
    catalog: &dyn DuelCatalog,
    how: &Search,
) -> Result<Lookup, Thrown> {
    let mut q = kotlin::trim(query).to_string();
    match spelt(&mut q, s, seat, catalog, how)? {
        Spelt::Found(found) => Ok(found),
        Spelt::Not { side, named } => Ok(forgiven(&q, side, &named, s, seat, how)),
    }
}

/// [`lookup`], where only a card whose name is spelt as typed will do: what a system word's line is asked before it is
/// taken for one. A near name is never one, so it is not looked for.
pub(super) fn named_as_typed(
    query: &str,
    s: &DuelState,
    seat: i32,
    catalog: &dyn DuelCatalog,
    how: &Search,
) -> Result<Lookup, Thrown> {
    let mut q = kotlin::trim(query).to_string();
    Ok(match spelt(&mut q, s, seat, catalog, how)? {
        Spelt::Found(found) => found,
        Spelt::Not { .. } => missing(String::new()),
    })
}

/// What the spelling alone found, or the names in reach, tier by tier, and whose they were asked to be.
enum Spelt {
    Found(Lookup),
    Not { side: Option<i32>, named: Vec<Vec<(i32, String)>> },
}

/// A coordinate, a uid or a spelling: `q` is left without the "their" or "my" it began with.
fn spelt(q: &mut String, s: &DuelState, seat: i32, catalog: &dyn DuelCatalog, how: &Search) -> Result<Spelt, Thrown> {
    let found = |l: Lookup| Ok(Spelt::Found(l));
    // "#17": a card by its uid, only one the seat may see (or its own deck's).
    if let Some(m) = UID.find(q) {
        let Some(uid) = kotlin::to_int_or_null(m.group(1)) else {
            return found(missing(format!("No card {q} you can see")));
        };
        let seen = s.card(uid).is_some() && (DuelSight::sees(s, uid, Some(seat)) || listed(s, uid, seat));
        return found(if seen { Lookup::One(uid) } else { missing(format!("No card #{uid} you can see")) });
    }
    let other = 1 - seat;
    let mut side = if how.everywhere || how.want == Want::Target { None } else { Some(seat) };
    if let Some(rest) = past(&THEIRS, q) {
        side = Some(other);
        *q = rest;
    }
    if let Some(rest) = past(&MINE, q) {
        side = Some(seat);
        *q = rest;
    }
    if kotlin::is_blank(q) {
        return found(missing("Which card?"));
    }
    if let Some(c) = notation::parse(q) {
        return at(c, side == Some(other), s, seat, how).map(Spelt::Found);
    }
    let mut tiers: Vec<Vec<i32>> = Vec::new();
    for of in match side {
        Some(of) => vec![of],
        None if how.want == Want::Target => vec![other, seat],
        None => vec![seat, other],
    } {
        tiers.extend(reach(s, of, how)?);
    }
    let in_hand = |uid: i32| s.place_of(uid).is_some_and(|p| p.is_pile(PileKind::Hand));
    for tier in &mut tiers {
        // The Deck and Extra Deck are searchable by their owner; nothing else hidden is. A search never reaches for a
        // card already in the hand.
        tier.retain(|uid| {
            (DuelSight::sees(s, *uid, Some(seat)) || listed(s, *uid, seat))
                && !(how.want == Want::Hand && in_hand(*uid))
        });
    }
    let named: Vec<Vec<(i32, String)>> = tiers
        .into_iter()
        .filter(|tier| !tier.is_empty())
        .map(|tier| tier.into_iter().filter_map(|u| s.card(u).map(|c| (u, name_of(catalog, c)))).collect())
        .collect();
    // Spelling: a prefix, word starts or initials first, tier by tier; then a substring, tier by tier.
    for floor in [60, 50] {
        for tier in &named {
            let scored: Vec<i32> = tier.iter().map(|(_, name)| name_score::of(q, name)).collect();
            let best = scored.iter().copied().max().unwrap_or_default();
            if best >= floor {
                let top: Vec<_> = tier.iter().zip(&scored).filter(|(_, n)| **n == best).map(|(c, _)| c).collect();
                return found(pick(&top, q, s, seat, how));
            }
        }
    }
    Ok(Spelt::Not { side, named })
}

/// Forgiving: spelling by edit distance, or sound: sure, tier by tier; else "Did you mean".
fn forgiven(
    q: &str,
    side: Option<i32>,
    named: &[Vec<(i32, String)>],
    s: &DuelState,
    seat: i32,
    how: &Search,
) -> Lookup {
    let whose = match side {
        Some(of) if of == seat => "of yours ",
        Some(_) => "of theirs ",
        None => "",
    };
    let theirs = if side == Some(seat) && how.want != Want::Target {
        format!(" (theirs: \u{201c}their {q}\u{201d})")
    } else {
        String::new()
    };
    let why = format!("{NO_CARD}{whose}you can see matches \u{201c}{q}\u{201d}{theirs}");
    let mut near: Vec<(&str, f64)> = Vec::new();
    // Copies of one name score the same: a name is scored once.
    let mut known: HashMap<&str, f64> = HashMap::new();
    let heard = phonetic::key(q);
    let score = |name: &str| name_match::score(q, name).max(phonetic::sounds_like(&heard, name));
    for tier in named {
        let scored: Vec<f64> = tier.iter().map(|(_, name)| *known.entry(name).or_insert_with(|| score(name))).collect();
        let best = scored.iter().copied().fold(0.0, f64::max);
        let is_best = |n: f64| n.total_cmp(&best).is_eq();
        if best >= name_match::SURE {
            let top: Vec<_> = tier.iter().zip(&scored).filter(|(_, n)| is_best(**n)).map(|(c, _)| c).collect();
            let meanings = sorted(distinct(top.iter().map(|(_, name)| name.clone())));
            return if meanings.len() == 1 { pick(&top, q, s, seat, how) } else { meant(&why, meanings, q) };
        }
        near.extend(tier.iter().zip(&scored).filter(|(_, n)| **n >= 0.45).map(|((_, name), n)| (name.as_str(), *n)));
    }
    near.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| kotlin::compare(a.0, b.0)));
    let choices = distinct(near.into_iter().map(|(name, _)| name.to_string()));
    if choices.is_empty() {
        return Lookup::None(Missing { why, choices, query: Some(q.to_string()) });
    }
    meant(&why, choices, q)
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort_by(|a, b| kotlin::compare(a, b));
    names
}

/// "Did you mean": the first three of `names`.
fn meant(why: &str, mut names: Vec<String>, query: &str) -> Lookup {
    names.truncate(3);
    let list: Vec<String> = names.iter().enumerate().map(|(i, n)| format!("{}. {n}", i + 1)).collect();
    let why = format!("{why}. Did you mean: {}?", list.join(" "));
    Lookup::None(Missing { why, choices: names, query: Some(query.to_string()) })
}

/// The best matches of one tier: one card, several names, or copies of one name on the field, which are different cards
/// to a player.
fn pick(best: &[&(i32, String)], q: &str, s: &DuelState, seat: i32, how: &Search) -> Lookup {
    // By the alphabet: in the order found they would tell which comes first in the seat's own Deck.
    let mut names = sorted(distinct(best.iter().map(|(_, name)| name.clone())));
    if names.len() > 1 {
        return Lookup::Many(names);
    }
    let on_field = |uid: &i32| matches!(s.place_of(*uid), Some(Place::Zone(_)));
    let zoned = distinct(best.iter().map(|(uid, _)| *uid).filter(on_field));
    if !how.any_copy && zoned.len() > 1 && zoned.len() == best.len() {
        let coords: Vec<String> = zoned.iter().filter_map(|u| notation::coord_of(s, *u, seat, how.secret)).collect();
        let name = names.remove(0);
        let why = format!("{name} is on the field more than once: say which \u{2014} {}", coords.join(" or "));
        return Lookup::None(Missing { why, choices: coords, query: Some(q.to_string()) });
    }
    Lookup::One(best[0].0)
}

/// The card at a coordinate, a hidden one too, since where a card lies is no secret; but with `everywhere`, which names
/// what it finds, only one the seat sees. "their m3" is om3.
fn at(mut c: notation::Coord, theirs: bool, s: &DuelState, seat: i32, how: &Search) -> Result<Lookup, Thrown> {
    if theirs && c.kind != notation::Kind::Emz {
        c.mine = false;
    }
    if c.index.is_none() && !c.kind.on_field() {
        return Ok(missing(format!("Which card of {}? {c}1, {c}2\u{2026} or its name", notation::label(&c))));
    }
    if how.field_only && !c.kind.on_field() {
        return Ok(missing(format!("{c} is not on the field")));
    }
    let Some(uid) = notation::at(s, &c, seat, how.secret)? else {
        return Ok(missing(format!("Nothing is in {c}")));
    };
    if how.everywhere && !DuelSight::sees(s, uid, Some(seat)) {
        return Ok(missing(format!("You cannot see the card in {c}")));
    }
    Ok(Lookup::One(uid))
}

/// One seat's cards, tier by tier, in the order `how` reaches for them.
fn reach(s: &DuelState, of: i32, how: &Search) -> Result<Vec<Vec<i32>>, Thrown> {
    use PileKind::{Banished, Deck, Extra, Gy, Hand};
    let mut field = s.on_field();
    field.retain(|u| s.card(*u).is_some_and(|c| c.controller == of));
    if how.field_only {
        return Ok(vec![field]);
    }
    let seat = s.seat(of)?;
    let piles = |kinds: &[PileKind]| kinds.iter().flat_map(|k| seat.pile(*k).iter().copied()).collect::<Vec<i32>>();
    if let Some(from) = how.from {
        return Ok(vec![piles(&[from])]);
    }
    let materials: Vec<i32> = field.iter().filter_map(|u| s.card(*u)).flat_map(|c| c.under.clone()).collect();
    let gone = piles(&[Gy, Banished]);
    Ok(match how.want {
        Want::Hand => vec![piles(&[Deck]), gone, field, piles(&[Extra]), materials],
        Want::Play => vec![piles(&[Hand]), field, gone, piles(&[Extra]), piles(&[Deck]), materials],
        Want::Away => vec![field, piles(&[Hand]), materials, gone, piles(&[Deck, Extra])],
        Want::Target => vec![field, gone, piles(&[Hand]), materials],
        Want::Any => vec![piles(&[Hand]), field, gone, materials, piles(&[Extra, Deck])],
    })
}

static MONSTER_ZONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(m|mz|monster)([1-5])$", false));
static SPELL_ZONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(s|st|sz|spell|trap)([1-5])$", false));
static PENDULUM_ZONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(p|pz|pendulum)([12])$", false));
static EXTRA_ZONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(emz)([12])$", false));

/// `zoneOf(word, seat)`: "m3", "s2", "st2", "p1", "fz", and the Extra Monster Zones: "emz left" and "emz right" are the
/// acting seat's own left and right, "el", "er", "emz1" and "emz2" the left and right as seat 0 sees them.
#[must_use]
pub fn zone_of(word: &str, seat: i32) -> Option<Zone> {
    let mut w = kotlin::lowercase(word);
    w.retain(|c| !matches!(c, '/' | '-' | ' '));
    let zone = |kind, index| Some(Zone { seat, kind, index });
    let nth = |re: &Regex| re.find(&w).and_then(|f| kotlin::to_int_or_null(f.group(2)));
    if let Some(n) = nth(&MONSTER_ZONE) {
        return zone(ZoneKind::Monster, n - 1);
    }
    if let Some(n) = nth(&SPELL_ZONE) {
        return zone(ZoneKind::Spell, n - 1);
    }
    if let Some(n) = nth(&PENDULUM_ZONE) {
        return zone(ZoneKind::Spell, if n == 1 { 0 } else { 4 });
    }
    if let Some(n) = nth(&EXTRA_ZONE) {
        return zone(ZoneKind::Emz, n - 1);
    }
    // Seat 0's left is index 0; across the table, seat 1's left is index 1.
    let left = i32::from(seat != 0);
    match w.as_str() {
        "emz" | "extramonster" | "emzleft" | "leftemz" | "myleftemz" | "emzmyleft" | "emzmine" | "myemz" => {
            zone(ZoneKind::Emz, left)
        }
        "emzright" | "rightemz" | "myrightemz" | "emzmyright" => zone(ZoneKind::Emz, 1 - left),
        "el" | "emzl" => zone(ZoneKind::Emz, 0),
        "er" | "emzr" => zone(ZoneKind::Emz, 1),
        "fz" | "fieldzone" | "fieldspell" | "fieldspellzone" => zone(ZoneKind::Field, 0),
        _ => None,
    }
}
