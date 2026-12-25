//! `core/duel/text/DuelNotation.kt`: table notation: every place on the table has a short name from the viewer's own
//! side (`m3`, `oh2`, `gy1`, `e2`), typed, said and read back. A hidden card may be *addressed* by its coordinate, but
//! nothing here ever names a card.
//!
//! Parity lanes: `duel-notation`; `search-ladder` (through the players' typed moves).

use std::sync::LazyLock;

use crate::duel::Thrown;
use crate::duel::action::{Pile, Place, Zone};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::view::{DuelSight, DuelView};
use crate::kotlin::{self, regex::Regex};

/// `DuelNotation.Kind`: a kind of place, in the order Kotlin declares them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Kind {
    Hand,
    Monster,
    Spell,
    Emz,
    Field,
    Gy,
    Banished,
    Extra,
    Deck,
}

impl Kind {
    /// `short`.
    #[must_use]
    pub fn short(self) -> &'static str {
        match self {
            Self::Hand => "h",
            Self::Monster => "m",
            Self::Spell => "s",
            Self::Emz => "e",
            Self::Field => "fz",
            Self::Gy => "gy",
            Self::Banished => "ban",
            Self::Extra => "ex",
            Self::Deck => "dk",
        }
    }

    /// `pile`.
    #[must_use]
    pub fn pile(self) -> Option<PileKind> {
        match self {
            Self::Hand => Some(PileKind::Hand),
            Self::Gy => Some(PileKind::Gy),
            Self::Banished => Some(PileKind::Banished),
            Self::Extra => Some(PileKind::Extra),
            Self::Deck => Some(PileKind::Deck),
            _ => None,
        }
    }

    /// `onField`: a zone on the field, not a pile or the hand.
    #[must_use]
    pub fn on_field(self) -> bool {
        self.pile().is_none()
    }

    fn of(kind: PileKind) -> Self {
        match kind {
            PileKind::Hand => Self::Hand,
            PileKind::Gy => Self::Gy,
            PileKind::Banished => Self::Banished,
            PileKind::Extra => Self::Extra,
            PileKind::Deck => Self::Deck,
        }
    }
}

/// `DuelNotation.Coord`: a place as the viewer names it. An Extra Monster Zone is always `mine`: the zones are shared
/// and named absolutely. `index` counts from 0, none for a whole pile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Coord {
    pub mine: bool,
    pub kind: Kind,
    pub index: Option<i32>,
}

impl Coord {
    const fn new(mine: bool, kind: Kind, index: Option<i32>) -> Self {
        Self { mine, kind, index }
    }
}

/// A place counted from one. The largest number there is goes round, as Kotlin's does: a damaged duel may hold any (B1153).
const fn nth(index: i32) -> i32 {
    index.wrapping_add(1)
}

impl std::fmt::Display for Coord {
    /// The coordinate as typed: `m3`, `ogy2`, `e1`, `fz`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if !self.mine && self.kind != Kind::Emz {
            f.write_str("o")?;
        }
        f.write_str(self.kind.short())?;
        match self.index {
            Some(i) if self.kind != Kind::Field => write!(f, "{}", nth(i)),
            _ => Ok(()),
        }
    }
}

static PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(o)?(h|m|s|gy|ban|ex|dk)(\d{1,2})?$", false));

/// `parse(word)`: the coordinate it is, or none. `m1` and `m2` parse here; the line keeps them as phases when alone.
#[must_use]
pub fn parse(word: &str) -> Option<Coord> {
    let w = kotlin::lowercase(kotlin::trim(word));
    match w.as_str() {
        "e1" => return Some(Coord::new(true, Kind::Emz, Some(0))),
        "e2" => return Some(Coord::new(true, Kind::Emz, Some(1))),
        "fz" => return Some(Coord::new(true, Kind::Field, Some(0))),
        "ofz" => return Some(Coord::new(false, Kind::Field, Some(0))),
        _ => {}
    }
    let m = PATTERN.find(&w)?;
    let mine = m.group(1).is_empty();
    let kind = match m.group(2) {
        "h" => Kind::Hand,
        "m" => Kind::Monster,
        "s" => Kind::Spell,
        "gy" => Kind::Gy,
        "ban" => Kind::Banished,
        "ex" => Kind::Extra,
        _ => Kind::Deck,
    };
    let n = kotlin::to_int_or_null(m.group(3));
    let index = match kind {
        Kind::Hand => Some(n.filter(|n| *n >= 1)? - 1),
        Kind::Monster | Kind::Spell => Some(n.filter(|n| (1..=5).contains(n))? - 1),
        _ => match n {
            Some(n) if n < 1 => return None,
            n => n.map(|n| n - 1),
        },
    };
    Some(Coord::new(mine, kind, index))
}

/// `toPlace(c, viewer)`: where it is on the table; an Extra Monster Zone carries the viewer's seat.
#[must_use]
pub fn to_place(c: &Coord, viewer: i32) -> Place {
    let seat = if c.mine { viewer } else { 1 - viewer };
    let zone = |seat, kind| Place::Zone(Zone { seat, kind, index: c.index.unwrap_or(0) });
    match c.kind.pile() {
        Some(kind) => Place::pile(seat, kind, c.index),
        None => match c.kind {
            Kind::Monster => zone(seat, ZoneKind::Monster),
            Kind::Spell => zone(seat, ZoneKind::Spell),
            Kind::Emz => zone(viewer, ZoneKind::Emz),
            _ => Place::zone(seat, ZoneKind::Field, 0),
        },
    }
}

/// `DuelNotation.handOrder(s, seat, viewer, secret)`: a hand in the order `viewer` is shown it, their own in its real
/// order, the other seat's sorted by each card's veil.
#[must_use]
pub fn hand_order(s: &DuelState, seat: i32, viewer: i32, secret: i64) -> Vec<i32> {
    let Some(hand) = usize::try_from(seat).ok().and_then(|i| s.seats.get(i)).map(|x| x.hand.clone()) else {
        return Vec::new();
    };
    if seat == viewer {
        return hand.to_vec();
    }
    let epoch = |uid: i32| s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, e)| *e);
    let mut out = hand.to_vec();
    out.sort_by_key(|uid| {
        if DuelSight::sees(s, *uid, Some(viewer)) { *uid } else { DuelView::veil(secret, *uid, epoch(*uid)) }
    });
    out
}

/// `at(s, c, viewer, secret)`: the card there, a whole pile its top card, or none.
pub fn at(s: &DuelState, c: &Coord, viewer: i32, secret: i64) -> Result<Option<i32>, Thrown> {
    let nth = |list: &[i32], i: Option<i32>| usize::try_from(i.unwrap_or(0)).ok().and_then(|i| list.get(i)).copied();
    Ok(match to_place(c, viewer) {
        Place::Zone(z) => s.at(&z)?,
        Place::Pile(p) if p.kind == PileKind::Hand => nth(&hand_order(s, p.seat, viewer, secret), p.at),
        Place::Pile(p) => s.seat(p.seat).ok().and_then(|seat| nth(seat.pile(p.kind), p.at)),
        _ => None,
    })
}

/// `at(s, word, viewer, secret)`: [`at`] for a typed word.
pub fn at_word(s: &DuelState, word: &str, viewer: i32, secret: i64) -> Result<Option<i32>, Thrown> {
    parse(word).map_or(Ok(None), |c| at(s, &c, viewer, secret))
}

/// `DuelNotation.slotCoord(place, viewer)`: the coordinate of a place, filled or empty; a hand without an index has none
/// of its own.
#[must_use]
pub fn slot_coord(place: &Place, viewer: i32) -> Option<String> {
    match place {
        Place::Zone(z) => {
            let kind = match z.kind {
                ZoneKind::Monster => Kind::Monster,
                ZoneKind::Spell => Kind::Spell,
                ZoneKind::Field => Kind::Field,
                ZoneKind::Emz => Kind::Emz,
            };
            Some(Coord::new(z.seat == viewer, kind, Some(z.index)).to_string())
        }
        Place::Pile(Pile { seat, kind, at }) => {
            let at = at.filter(|a| *a >= 0);
            if *kind == PileKind::Hand && at.is_none() {
                None
            } else {
                Some(Coord::new(*seat == viewer, Kind::of(*kind), at).to_string())
            }
        }
        _ => None,
    }
}

/// `DuelNotation.coordOf(s, uid, viewer, secret)`: the coordinate of the card `uid` for `viewer`; none for a material,
/// a card gone, and a Deck card the viewer does not know.
#[must_use]
pub fn coord_of(s: &DuelState, uid: i32, viewer: i32, secret: i64) -> Option<String> {
    let p = s.place_of(uid)?;
    if let Place::Pile(pile) = &p {
        if pile.kind == PileKind::Deck && !DuelSight::sees(s, uid, Some(viewer)) {
            return None;
        }
        if pile.kind == PileKind::Hand {
            let order = hand_order(s, pile.seat, viewer, secret);
            let i = order.iter().position(|u| *u == uid).map_or(-1, |i| i32::try_from(i).expect("a hand"));
            let mut at = *pile;
            at.at = Some(i);
            return slot_coord(&Place::Pile(at), viewer);
        }
    }
    slot_coord(&p, viewer)
}

/// `label(c)`: a coordinate as the preview writes it: `M3`, `their GY 2`.
#[must_use]
pub fn label(c: &Coord) -> String {
    let slot = |letter: &str| format!("{letter}{}", nth(c.index.unwrap_or(0)));
    let pile = |name: &str| c.index.map_or_else(|| name.to_string(), |i| format!("{name} {}", nth(i)));
    let base = match c.kind {
        Kind::Monster => slot("M"),
        Kind::Spell => slot("S"),
        Kind::Emz => slot("E"),
        Kind::Field => "FZ".to_string(),
        Kind::Hand => c.index.map_or_else(|| "hand".to_string(), |i| format!("h{}", nth(i))),
        Kind::Gy => pile("GY"),
        Kind::Banished => pile("banished"),
        Kind::Extra => pile("Extra Deck"),
        Kind::Deck => pile("Deck"),
    };
    if c.mine || c.kind == Kind::Emz { base } else { format!("their {base}") }
}

const ORDINALS: [&str; 10] =
    ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
const NUMBERS: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

fn nth_word(words: &[&str], n: i32) -> Option<String> {
    n.checked_sub(1).and_then(|i| usize::try_from(i).ok()).and_then(|i| words.get(i)).map(|w| (*w).to_string())
}

/// `spoken(c)`: a coordinate as it is said aloud.
#[must_use]
pub fn spoken(c: &Coord) -> String {
    let whose = if c.mine { "your" } else { "their" };
    let i = c.index.map(nth);
    let number = || {
        let n = i.unwrap_or(1);
        nth_word(&NUMBERS, n).unwrap_or_else(|| n.to_string())
    };
    let one_of = |whole: &str, joined: &str| match i {
        None => format!("{whose} {whole}"),
        Some(n) => {
            let ordinal = nth_word(&ORDINALS, n).unwrap_or_else(|| format!("number {n}"));
            format!("the {ordinal} {joined} {whose} {whole}")
        }
    };
    match c.kind {
        Kind::Monster => format!("{whose} monster zone {}", number()),
        Kind::Spell => format!("{whose} spell and trap zone {}", number()),
        Kind::Emz => format!("extra monster zone {}", number()),
        Kind::Field => format!("{whose} field zone"),
        Kind::Hand => one_of("hand", "card in"),
        Kind::Gy => one_of("graveyard", "card in"),
        Kind::Banished => one_of("banished cards", "of"),
        Kind::Extra => one_of("extra deck", "card in"),
        Kind::Deck => one_of("deck", "card of"),
    }
}

/// `zones(mine)`: every zone coordinate of one side, in reading order.
#[must_use]
pub fn zones(mine: bool) -> Vec<Coord> {
    let mut out: Vec<Coord> = (0..5).map(|i| Coord::new(mine, Kind::Monster, Some(i))).collect();
    out.extend((0..5).map(|i| Coord::new(mine, Kind::Spell, Some(i))));
    out.push(Coord::new(mine, Kind::Field, Some(0)));
    out
}

/// `piles(mine)`: the pile coordinates of one side.
#[must_use]
pub fn piles(mine: bool) -> Vec<Coord> {
    [Kind::Gy, Kind::Banished, Kind::Extra, Kind::Deck].map(|k| Coord::new(mine, k, None)).to_vec()
}
