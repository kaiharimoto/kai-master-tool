//! `core/duel/effects/goldfish/GoldfishTable.kt`'s `TableKey` and `Options`: a table read without its uids, each card
//! by identity and place, and the answers a decision is tried with, choices collapsed where they cannot matter.
//!
//! Two keys tell the same tables apart. [`TableKey::key`] mixes the fields a word at a time into two 64-bit lanes, no
//! text made, for a search's own tables; [`TableKey::stored`] hashes the canonical text ([`TableKey::build`]), for a
//! file. Both are Kotlin's `Long` arithmetic, wrapping, so they are the same numbers here. Two of the fields are
//! written as Kotlin's `toString()` of a data class (a grant's filter, a restriction), so those are here too
//! ([`filter_text`], [`restriction_text`]). Kotlin's tests-only switch to the text's key is not.
//!
//! Parity lane: `search-moves`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::action::Place;
use crate::duel::state::{PileKind, Spot};
use crate::duel::word::Word;
use crate::json::{self, Element};
use crate::kotlin;

use super::super::card_script::{Filter, ProcKind, Restriction, Span};
use super::super::fx_engine::{Cards, Decision, Purpose};
use super::super::fx_facts::FxFacts;
use super::super::fx_state::FxTable;
use super::super::script_book::ScriptBook;

/// The position of `v` among `entries`, an enum's `ordinal`.
pub(crate) fn ordinal<T: PartialEq>(entries: &[T], v: &T) -> i32 {
    i32::try_from(entries.iter().position(|e| e == v).expect("a declared value")).expect("a few values")
}

/// Kotlin's `List<String>.sorted()`.
fn sorted_texts(mut v: Vec<String>) -> Vec<String> {
    v.sort_by(|a, b| kotlin::compare(a, b));
    v
}

/// Kotlin's `List.toString()`: `[a, b]`.
fn list_text<T: AsRef<str>>(items: &[T]) -> String {
    let parts: Vec<&str> = items.iter().map(AsRef::as_ref).collect();
    format!("[{}]", parts.join(", "))
}

fn opt_text(n: Option<i32>) -> String {
    n.map_or_else(|| "null".to_string(), |n| n.to_string())
}

/// `append(Int)`: the digits written straight into the text, a card's token being written for every move there is.
pub(crate) fn push_int(out: &mut String, n: i32) {
    let mut digits = [0_u8; 10];
    let mut left = n.unsigned_abs();
    let mut from = digits.len();
    loop {
        from -= 1;
        digits[from] = b'0' + u8::try_from(left % 10).expect("a digit");
        left /= 10;
        if left == 0 {
            break;
        }
    }
    if n < 0 {
        out.push('-');
    }
    out.push_str(std::str::from_utf8(&digits[from..]).expect("digits"));
}

/// `joinToString(by)` of whole numbers, written after what `out` holds.
pub(crate) fn push_list(out: &mut String, list: &[i32], by: &str) {
    for (i, n) in list.iter().enumerate() {
        if i > 0 {
            out.push_str(by);
        }
        push_int(out, *n);
    }
}

fn span_text(s: Span) -> String {
    format!("Span(min={}, max={})", opt_text(s.min), opt_text(s.max))
}

/// Kotlin's `toString()` of a `Filter`, as a data class writes itself.
#[must_use]
pub fn filter_text(f: &Filter) -> String {
    let list = |fs: &[Filter]| list_text(&fs.iter().map(filter_text).collect::<Vec<_>>());
    match f {
        Filter::Any => "Any".to_string(),
        Filter::Itself => "Self".to_string(),
        Filter::NotSelf => "NotSelf".to_string(),
        Filter::Name(n) => format!("Name(card={})", n.card),
        Filter::NameHas(n) => format!("NameHas(word={})", n.word),
        Filter::Kind(k) => {
            format!("Kind(type={}, sub={})", k.type_.serial_name(), k.sub.clone().unwrap_or_else(|| "null".to_string()))
        }
        Filter::Frame(x) => format!("Frame(frame={})", x.frame.serial_name()),
        Filter::Attribute(a) => {
            format!("Attribute(any={})", list_text(&a.any.0.iter().map(|x| x.serial_name()).collect::<Vec<_>>()))
        }
        Filter::Race(r) => format!("Race(any={})", list_text(&r.any.0)),
        Filter::Level(s) => format!("Level(span={})", span_text(s.span)),
        Filter::Rank(s) => format!("Rank(span={})", span_text(s.span)),
        Filter::LinkRating(s) => format!("LinkRating(span={})", span_text(s.span)),
        Filter::Atk(s) => format!("Atk(span={})", span_text(s.span)),
        Filter::Def(s) => format!("Def(span={})", span_text(s.span)),
        Filter::FaceUp => "FaceUp".to_string(),
        Filter::FaceDown => "FaceDown".to_string(),
        Filter::Controller(c) => format!("Controller(rel={})", c.rel.serial_name()),
        Filter::Same(s) => format!("Same(stat={}, ref={})", s.stat.serial_name(), s.ref_),
        Filter::Lowest(s) => format!("Lowest(stat={})", s.stat.serial_name()),
        Filter::Highest(s) => format!("Highest(stat={})", s.stat.serial_name()),
        Filter::All(a) => format!("All(all={})", list(&a.all)),
        Filter::AnyOf(a) => format!("AnyOf(any={})", list(&a.any)),
        Filter::Not(n) => format!("Not(not={})", filter_text(&n.not)),
        Filter::Declared(d) => format!("Declared(ref={})", d.ref_),
        Filter::Unknown(raw) => format!("Unknown(raw={})", json::to_text(&Element::Object(raw.clone()))),
    }
}

/// Kotlin's `toString()` of a `Restriction`.
#[must_use]
pub fn restriction_text(r: &Restriction) -> String {
    format!(
        "Restriction(ban={}, except={}, seat={}, until={})",
        r.ban.serial_name(),
        r.except.as_ref().map_or_else(|| "null".to_string(), filter_text),
        r.seat.serial_name(),
        r.until
    )
}

/// `TableKey.Key`: two 64-bit hashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    /// `a`.
    pub a: i64,
    /// `b`.
    pub b: i64,
}

/// `TableKey(t, ordered)`: a table read without its uids. Deck order is kept only when `ordered`.
pub struct TableKey<'a> {
    t: &'a FxTable,
    ordered: bool,
}

/// A card's canonical passcode, where it stands and its position.
pub(crate) type Told = (i32, Spot, CardPosition);

const A0: i64 = -0x340d_631b_7bdd_dcdb;
const B0: i64 = 0x2545_F491_4F6C_DD1D;
const M1: i64 = -0x61c8_8646_80b5_83eb;
const M2: i64 = -0x40a7_b892_e31b_1a47;
const NULL: i64 = -0x5a5a_5a5a_5a5a_5a5b;
const GONE: i64 = 101;
const TOKEN: i64 = 102;
const CARD: i64 = 103;
const ZONE: i64 = 104;
const PILE: i64 = 105;
const AT: i64 = 106;
const UNDER: i64 = 107;
const VOID: i64 = 108;
const CARDS: i64 = 201;
const NORMALS: i64 = 202;
const GRANTS: i64 = 203;
const USES: i64 = 204;
const COPY: i64 = 205;
const PLAIN: i64 = 206;
const SPECIALS: i64 = 207;
const RESTRICTIONS: i64 = 208;
const DEEDS: i64 = 209;
const LEVELS: i64 = 210;
const NEGATED: i64 = 211;
const CHAIN: i64 = 212;
const LINKS: i64 = 213;
const RESOLVED: i64 = 214;
const PENDING: i64 = 215;

/// `ushr`: a logical shift right of a `Long`.
fn ushr(x: i64, by: u32) -> i64 {
    (x.cast_unsigned() >> by).cast_signed()
}

/// Two 64-bit lanes, a word at a time.
struct Lanes {
    a: i64,
    b: i64,
}

impl Lanes {
    fn new() -> Self {
        Self { a: A0, b: B0 }
    }

    fn reset(&mut self) {
        self.a = A0;
        self.b = B0;
    }

    fn w(&mut self, x: i64) {
        self.a = (self.a ^ x).wrapping_mul(M1);
        self.a ^= ushr(self.a, 32);
        self.b = self.b.wrapping_add(x).wrapping_mul(M2);
        self.b ^= ushr(self.b, 29);
    }

    fn i(&mut self, x: i32) {
        self.w(i64::from(x));
    }

    fn z(&mut self, x: bool) {
        self.w(i64::from(x));
    }

    fn n(&mut self, x: Option<i32>) {
        match x {
            None => self.w(NULL),
            Some(x) => {
                self.w(1);
                self.w(i64::from(x));
            }
        }
    }

    fn s(&mut self, x: &str) {
        self.w(i64::try_from(kotlin::length(x)).expect("a string's length"));
        for u in x.encode_utf16() {
            self.w(i64::from(u));
        }
    }

    fn pair(&mut self, pa: i64, pb: i64) {
        self.w(pa);
        self.w(pb);
    }
}

impl<'a> TableKey<'a> {
    /// `TableKey(t, ordered)`.
    #[must_use]
    pub fn new(t: &'a FxTable, ordered: bool) -> Self {
        Self { t, ordered }
    }

    /// `token(uid)`: a card as identity and place, `900000001z0.0.2+0`.
    #[must_use]
    pub fn token(&self, uid: i32) -> String {
        let mut out = String::with_capacity(32);
        self.write_token(uid, &mut out);
        out
    }

    /// [`TableKey::token`], written after what `out` holds.
    pub(crate) fn write_token(&self, uid: i32, out: &mut String) {
        let s = &self.t.state;
        let Some(p) = s.cards.position(uid) else {
            out.push_str("gone");
            return;
        };
        let c = s.cards.card_at(p);
        if c.token {
            out.push('T');
            out.push_str(c.name.as_deref().unwrap_or_default());
            if let Some(level) = self.t.fx.tokens.get(&uid).and_then(|f| f.level) {
                push_int(out, level);
            }
        } else {
            push_int(out, self.t.canonical_at(p));
        }
        match s.place_at(p) {
            Some(Place::Zone(z)) => {
                out.push('z');
                push_int(out, z.seat);
                out.push('.');
                push_int(out, ordinal(crate::duel::state::ZoneKind::ENTRIES, &z.kind));
                out.push('.');
                push_int(out, z.index);
            }
            Some(Place::Pile(at)) => {
                out.push('p');
                push_int(out, at.seat);
                out.push('.');
                push_int(out, ordinal(PileKind::ENTRIES, &at.kind));
                if at.kind == PileKind::Deck && self.ordered {
                    out.push('@');
                    out.push_str(&opt_text(at.at));
                }
            }
            Some(Place::Under(u)) => {
                out.push_str("u(");
                self.write_token(u.host, out);
                out.push(')');
                push_int(out, u.index);
            }
            Some(Place::Void) | None => out.push('v'),
        }
        out.push(if c.face_up() { '+' } else { '-' });
        push_int(out, ordinal(CardPosition::ENTRIES, &c.pos));
    }

    /// What the token of a card that is no token and lies under no other is written from: two such cards have the same
    /// token exactly when these are the same.
    pub(crate) fn told(&self, uid: i32) -> Option<Told> {
        let s = &self.t.state;
        let p = s.cards.position(uid)?;
        let c = s.cards.card_at(p);
        let at = s.spot_at(p);
        (!c.token && !at.is_under()).then(|| (self.t.canonical_at(p), at.in_pile(self.ordered), c.pos))
    }

    /// `choice(uid)`: a pick's candidate as the choice collapses it.
    #[must_use]
    pub fn choice(&self, uid: i32) -> String {
        self.token(uid)
    }

    /// `build()`: the canonical text.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn build(&self) -> String {
        let t = self.t;
        let s = &t.state;
        let fx = &t.fx;
        let life = |uid: i32| fx.lives.get(&uid).copied().unwrap_or(0);
        let mut b = String::with_capacity(2048);
        b.push_str(&format!(
            "{}|{}|{}|",
            s.turn,
            ordinal(crate::board::board_card::DuelPhase::ENTRIES, &s.phase),
            s.active
        ));
        for seat in s.seats.iter() {
            b.push_str(&format!("{},", seat.lp));
        }
        let mut cards: Vec<String> = Vec::new();
        for c in s.cards.values() {
            let u = c.uid;
            let mut sb = self.token(u);
            if !c.counters.0.is_empty() {
                let mut entries: Vec<&(String, i32)> = c.counters.0.iter().collect();
                entries.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
                let joined: Vec<String> = entries.iter().map(|(k, v)| format!("{k}={v}")).collect();
                sb.push('c');
                sb.push_str(&joined.join(","));
            }
            if matches!(s.place_of(u), Some(Place::Zone(_)))
                && let Some(l) = t.level(u)
            {
                sb.push_str(&format!("L{l}"));
            }
            if fx.proper.contains(&u) {
                sb.push('P');
            }
            if let Some(k) = fx.summoned.get(&u) {
                sb.push_str(&format!("S{}", ordinal(super::super::card_script::ProcKind::ENTRIES, k)));
            }
            if fx.sent.contains(&u) {
                sb.push('G');
            }
            if fx.set_cards.contains(&u) {
                sb.push('Z');
            }
            cards.push(sb);
        }
        for c in sorted_texts(cards) {
            b.push_str(&c);
            b.push(';');
        }
        let normals: Vec<String> = fx.normals.iter().map(|(k, v)| format!("{k}={v}")).collect();
        b.push_str("|n");
        b.push_str(&normals.join(","));
        let grants: Vec<String> = fx
            .grants
            .iter()
            .map(|g| format!("{}:{}:{}:{}", g.seat, self.token(g.source), filter_text(&g.filter), g.used))
            .collect();
        b.push_str("|g");
        b.push_str(&sorted_texts(grants).join(","));
        let uses: Vec<String> = fx
            .uses
            .iter()
            .filter_map(|u| {
                let key = if u.key.starts_with("copy:") {
                    if life(u.uid) != u.life {
                        return None;
                    }
                    format!("copy:{}:{}", self.token(u.uid), u.effect)
                } else {
                    u.key.clone()
                };
                Some(format!("{}:{key}:{}:{}", u.seat, u.duel, u.link.map(|l| l.to_string()).unwrap_or_default()))
            })
            .collect();
        b.push_str("|u");
        b.push_str(&sorted_texts(uses).join(","));
        let specials: Vec<String> = fx
            .specials
            .iter()
            .map(|(k, v)| {
                let vs: Vec<String> = v.iter().map(ToString::to_string).collect();
                format!("{k}:{}", list_text(&vs))
            })
            .collect();
        b.push_str("|x");
        b.push_str(&specials.join(","));
        let restrictions: Vec<String> = fx
            .restrictions
            .iter()
            .map(|r| {
                format!(
                    "{}:{}:{}",
                    restriction_text(&r.restriction),
                    r.seat,
                    r.link.map(|l| l.to_string()).unwrap_or_default()
                )
            })
            .collect();
        b.push_str("|r");
        b.push_str(&sorted_texts(restrictions).join(","));
        let deeds: Vec<String> = fx
            .deeds
            .iter()
            .map(|d| {
                format!(
                    "{}:{}:{}:{}:{}",
                    d.seat,
                    opt_text(s.card(d.uid).map(|c| t.book.canonical(c.code))),
                    d.ban.serial_name(),
                    d.extra,
                    d.link.map(|l| l.to_string()).unwrap_or_default()
                )
            })
            .collect();
        b.push_str("|d");
        b.push_str(&sorted_texts(deeds).join(","));
        let levels: Vec<String> = fx
            .levels
            .iter()
            .filter(|l| life(l.uid) == l.life)
            .map(|l| format!("{}:{}:{}:{}", self.token(l.uid), opt_text(l.to), opt_text(l.by), l.until))
            .collect();
        b.push_str("|l");
        b.push_str(&sorted_texts(levels).join(","));
        if !fx.negated.is_empty() {
            let negated: Vec<String> = fx
                .negated
                .iter()
                .filter(|n| life(n.uid) == n.life)
                .map(|n| format!("{}:{}", self.token(n.uid), n.until))
                .collect();
            b.push_str("|v");
            b.push_str(&sorted_texts(negated).join(","));
        }
        if !s.chain.is_empty() || !fx.pending.is_empty() {
            let chain: Vec<String> = s
                .chain
                .iter()
                .map(|c| {
                    let targets: Vec<String> = c.targets.iter().map(|x| self.token(*x)).collect();
                    format!(
                        "{}:{}:{}:{}",
                        c.seat,
                        c.uid.map_or_else(|| "null".to_string(), |u| self.token(u)),
                        c.negated,
                        list_text(&targets)
                    )
                })
                .collect();
            b.push_str("|C");
            b.push_str(&chain.join(","));
            let links: Vec<String> = fx
                .links
                .iter()
                .map(|l| {
                    let mut bound: Vec<&(Word, Vec<i32>)> = l.bound.iter().collect();
                    bound.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
                    let parts: Vec<String> = bound
                        .iter()
                        .map(|(k, v)| {
                            let toks: Vec<String> = v.iter().map(|x| self.token(*x)).collect();
                            format!("{k}={}", list_text(&toks))
                        })
                        .collect();
                    format!("{}:{}:{}:{}", l.link, l.effect, l.effect_negated, parts.join(", "))
                })
                .collect();
            b.push_str("|K");
            b.push_str(&links.join(","));
            let resolved: Vec<String> = s.resolved.iter().map(|x| self.token(*x)).collect();
            b.push_str("|R");
            b.push_str(&list_text(&resolved));
            let pending: Vec<String> = fx
                .pending
                .iter()
                .map(|p| format!("{}:{}:{}:{}", self.token(p.uid), p.effect, p.mandatory, p.last))
                .collect();
            b.push_str("|Q");
            b.push_str(&list_text(&sorted_texts(pending)));
            b.push_str(&format!("|p{}:{}:{}", opt_text(fx.priority), fx.passes, fx.resolving));
        }
        b
    }

    /// `stored()`: the canonical text's two 64-bit hashes, the key written to files.
    #[must_use]
    pub fn stored(&self) -> Key {
        let text = self.build();
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut a: i64 = A0;
        let mut h: i64 = 1_125_899_906_842_597;
        for ch in &units {
            a = (a ^ i64::from(*ch)).wrapping_mul(0x0000_0100_0000_01b3);
            h = h.wrapping_mul(31).wrapping_add(i64::from(*ch));
        }
        let length = i64::try_from(units.len()).expect("a string's length");
        Key { a, b: h ^ length.wrapping_shl(48) }
    }

    /// `key()`: the fields `build` writes, mixed a word at a time, for a search's own tables.
    #[must_use]
    pub fn key(&self) -> Key {
        Structural { k: self, main: Lanes::new(), item: Lanes::new() }.key()
    }
}

/// What the engine's state holds of one card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Mark {
    proper: bool,
    sent: bool,
    set: bool,
    summoned: Option<ProcKind>,
}

impl Mark {
    /// Every card's mark, by its position: the engine's few marked cards each found once, not every card looked for in
    /// each of its four lists.
    fn all(t: &FxTable) -> Vec<Self> {
        let cards = &t.state.cards;
        let mut out = vec![Self::default(); cards.len()];
        let mut mark = |uid: i32, how: &dyn Fn(&mut Self)| {
            if let Some(p) = cards.position(uid) {
                how(&mut out[p]);
            }
        };
        t.fx.proper.iter().for_each(|u| mark(*u, &|m| m.proper = true));
        t.fx.sent.iter().for_each(|u| mark(*u, &|m| m.sent = true));
        t.fx.set_cards.iter().for_each(|u| mark(*u, &|m| m.set = true));
        t.fx.summoned.iter().for_each(|(u, k)| mark(*u, &|m| m.summoned = Some(*k)));
        out
    }
}

/// A table's cards as its key hashed them, by position, for the key of a table made from it.
#[derive(Debug)]
pub(crate) struct Hashed {
    cards: Rc<crate::duel::card_map::Cards>,
    book: Rc<ScriptBook>,
    facts: Rc<FxFacts>,
    ordered: bool,
    /// Whether any card's Level was changed.
    levels: bool,
    /// The table's own place index.
    spots: Rc<Vec<Spot>>,
    marks: Vec<Mark>,
    pairs: Vec<(i64, i64)>,
    /// The positions in their hashes' order.
    order: Vec<u16>,
}

impl Hashed {
    /// Whether `t`'s cards can keep any of these: read by the same book and facts, the uids in the same positions.
    fn fits(&self, t: &FxTable, ordered: bool) -> bool {
        self.ordered == ordered
            && Rc::ptr_eq(&self.book, &t.book)
            && Rc::ptr_eq(&self.facts, &t.facts)
            && self.cards.same_positions(&t.state.cards)
    }

    /// These beside the cards of `t`, which they fit.
    fn of<'h>(&'h self, t: &'h FxTable) -> Beside<'h> {
        Beside { hashed: self, now: &t.state.cards, levels: self.levels || !t.fx.levels.is_empty() }
    }
}

/// A table's cards beside the ones hashed before it.
struct Beside<'h> {
    hashed: &'h Hashed,
    now: &'h crate::duel::card_map::Cards,
    /// Whether any card's Level is changed on either table.
    levels: bool,
}

impl Beside<'_> {
    /// The hash of the card at `p`, standing at `at` and at `now` as its Level is read, when every word of it is what it
    /// was: the same card (its passcode, position and counters), in the same place, marked the same. A token's words
    /// read the engine's state and a material's its host, so neither is kept; nor is a card in a zone, whose words hold
    /// its Level, while any Level is changed.
    fn holds(&self, p: usize, at: Spot, now: Spot, mark: Mark) -> Option<(i64, i64)> {
        let h = self.hashed;
        let c = self.now.card_at(p);
        (Rc::ptr_eq(c, h.cards.card_at(p))
            && at == now
            && h.spots[p].same_told(at, h.ordered)
            && h.marks[p] == mark
            && !c.token
            && !at.is_under()
            && !(self.levels && at.is_zone()))
        .then(|| h.pairs[p])
    }
}

/// One key's work: the table's words into `main`, a list's items each into `item` and their hashes sorted.
struct Structural<'k, 'a> {
    k: &'k TableKey<'a>,
    main: Lanes,
    item: Lanes,
}

/// Which lanes a card's words go into.
#[derive(Clone, Copy)]
enum Into {
    Main,
    Item,
}

impl Structural<'_, '_> {
    fn lanes(&mut self, into: Into) -> &mut Lanes {
        match into {
            Into::Main => &mut self.main,
            Into::Item => &mut self.item,
        }
    }

    /// `token`'s words.
    fn token(&mut self, into: Into, uid: i32) {
        let t = self.k.t;
        let Some(p) = t.state.cards.position(uid) else {
            self.lanes(into).w(GONE);
            return;
        };
        self.words(into, p, t.state.place_at(p));
    }

    /// `token`'s words of the card at position `p`, in the place `at`.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, its place.
    fn words(&mut self, into: Into, p: usize, at: Option<Place>) {
        let t = self.k.t;
        let c = t.state.cards.card_at(p);
        let l = self.lanes(into);
        if c.token {
            l.w(TOKEN);
            l.s(c.name.as_deref().unwrap_or(""));
            l.n(t.fx.tokens.get(&t.state.cards.uids()[p]).and_then(|f| f.level));
        } else {
            l.w(CARD);
            l.i(t.canonical_at(p));
        }
        match at {
            Some(Place::Zone(z)) => {
                let l = self.lanes(into);
                l.w(ZONE);
                l.i(z.seat);
                l.i(ordinal(crate::duel::state::ZoneKind::ENTRIES, &z.kind));
                l.i(z.index);
            }
            Some(Place::Pile(p)) => {
                let ordered = self.k.ordered;
                let l = self.lanes(into);
                l.w(PILE);
                l.i(p.seat);
                l.i(ordinal(PileKind::ENTRIES, &p.kind));
                if p.kind == PileKind::Deck && ordered {
                    l.w(AT);
                    l.n(p.at);
                }
            }
            Some(Place::Under(u)) => {
                self.lanes(into).w(UNDER);
                self.token(into, u.host);
                self.lanes(into).i(u.index);
            }
            Some(Place::Void) | None => self.lanes(into).w(VOID),
        }
        let l = self.lanes(into);
        l.z(c.face_up());
        l.i(ordinal(CardPosition::ENTRIES, &c.pos));
    }

    /// A list `build` sorts: each item hashed alone by `each`, the pairs sorted, then the count and the pairs.
    fn sorted<T>(&mut self, tag: i64, items: &[T], each: impl Fn(&mut Self, &T) -> bool) {
        self.main.w(tag);
        if items.is_empty() {
            self.main.i(0);
            return;
        }
        let mut pairs: Vec<(i64, i64)> = Vec::with_capacity(items.len());
        for x in items {
            self.item.reset();
            if !each(self, x) {
                continue;
            }
            pairs.push((self.item.a, self.item.b));
        }
        // In order of a, then b; pairs that are equal are the same pair, so any sort gives Kotlin's order.
        pairs.sort_unstable();
        self.main.i(i32::try_from(pairs.len()).expect("a list the size of an Int"));
        for (a, b) in pairs {
            self.main.pair(a, b);
        }
    }

    /// The words of the card at position `p` standing at `at`, marked `m`: its hash, as one of the sorted list's items.
    /// `now` is where it stands as its Level is read.
    fn card(&mut self, p: usize, at: Spot, now: Spot, m: Mark) -> (i64, i64) {
        let t = self.k.t;
        let c = t.state.cards.card_at(p);
        self.item.reset();
        self.words(Into::Item, p, at.place());
        let mut counters: Vec<&(String, i32)> = c.counters.0.iter().collect();
        counters.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
        self.item.i(i32::try_from(counters.len()).expect("a few counters"));
        for (k, v) in counters {
            self.item.s(k);
            self.item.i(*v);
        }
        let level = if now.is_zone() { t.level(c.uid) } else { None };
        self.item.n(level);
        self.item.z(m.proper);
        self.item.n(m.summoned.map(|k| ordinal(ProcKind::ENTRIES, &k)));
        self.item.z(m.sent);
        self.item.z(m.set);
        (self.item.a, self.item.b)
    }

    /// The cards' list: each card hashed alone, the hashes in order, as [`Structural::sorted`] writes any other.
    ///
    /// Most of a table's cards stand as they stood on the table before it, so a card whose words cannot have changed
    /// since that one was keyed keeps its hash ([`Beside::holds`]) and its place in the order.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, its place.
    fn cards(&mut self) {
        let t = self.k.t;
        let s = &t.state;
        let n = s.cards.len();
        self.main.w(CARDS);
        self.main.i(i32::try_from(n).expect("a list the size of an Int"));
        if n == 0 {
            return;
        }
        // Asked as Kotlin asks: the first card's words and its Level are the table's first two asks, which walk it, and
        // every ask after them reads the index.
        let first = (s.spot_at(0), s.spot_at(0));
        let spots = s.spots();
        let before = s.hashed().filter(|h| h.fits(t, self.k.ordered));
        let marks = Mark::all(t);
        let mut fresh: Vec<u16> = Vec::with_capacity(16);
        let mut pairs: Vec<(i64, i64)> = Vec::with_capacity(n);
        let hashed = before.as_ref().map(|h| h.of(t));
        pairs.extend(marks.iter().zip(spots.iter()).enumerate().map(|(p, (mark, spot))| {
            let (at, now) = if p == 0 { first } else { (*spot, *spot) };
            if let Some(kept) = hashed.as_ref().and_then(|h| h.holds(p, at, now, *mark)) {
                return kept;
            }
            fresh.push(u16::try_from(p).expect("a table's cards"));
            self.card(p, at, now, *mark)
        }));
        let by = |p: &u16| pairs[usize::from(*p)];
        let order = match &before {
            // A few cards changed: each put where its new hash belongs among the rest, in the order they had.
            Some(h) if fresh.len() < n / 4 => {
                fresh.sort_unstable_by_key(by);
                let mut changed = fresh.iter().peekable();
                let mut order = Vec::with_capacity(n);
                for p in h.order.iter().filter(|p| !fresh.contains(p)) {
                    while let Some(f) = changed.next_if(|f| by(f) < by(p)) {
                        order.push(*f);
                    }
                    order.push(*p);
                }
                order.extend(changed);
                order
            }
            _ => {
                let mut order: Vec<u16> = (0..u16::try_from(n).expect("a table's cards")).collect();
                order.sort_unstable_by_key(by);
                order
            }
        };
        for p in &order {
            let (a, b) = pairs[usize::from(*p)];
            self.main.pair(a, b);
        }
        s.keep_hashed(Rc::new(Hashed {
            cards: s.cards.clone(),
            book: t.book.clone(),
            facts: t.facts.clone(),
            ordered: self.k.ordered,
            levels: !t.fx.levels.is_empty(),
            spots: spots.clone(),
            marks,
            pairs,
            order,
        }));
    }

    #[allow(clippy::too_many_lines)]
    fn key(mut self) -> Key {
        let t = self.k.t;
        let s = &t.state;
        let fx = &t.fx;
        let life = |uid: i32| fx.lives.get(&uid).copied().unwrap_or(0);
        self.main.i(s.turn);
        self.main.i(ordinal(crate::board::board_card::DuelPhase::ENTRIES, &s.phase));
        self.main.i(s.active);
        self.main.i(i32::try_from(s.seats.len()).expect("two seats"));
        for seat in s.seats.iter() {
            self.main.i(seat.lp);
        }
        self.cards();
        self.main.w(NORMALS);
        self.main.i(i32::try_from(fx.normals.len()).expect("two seats"));
        for (k, v) in &fx.normals {
            self.main.i(*k);
            self.main.i(*v);
        }
        self.sorted(GRANTS, &fx.grants, |me, g| {
            me.item.i(g.seat);
            me.token(Into::Item, g.source);
            me.item.s(&filter_text(&g.filter));
            me.item.z(g.used);
            true
        });
        self.sorted(USES, &fx.uses, |me, u| {
            if u.key.starts_with("copy:") {
                if life(u.uid) != u.life {
                    return false;
                }
                me.item.w(COPY);
                me.token(Into::Item, u.uid);
                me.item.s(&u.effect);
            } else {
                me.item.w(PLAIN);
                me.item.s(&u.key);
            }
            me.item.i(u.seat);
            me.item.z(u.duel);
            me.item.n(u.link);
            true
        });
        self.main.w(SPECIALS);
        self.main.i(i32::try_from(fx.specials.len()).expect("a few"));
        for (k, v) in &fx.specials {
            self.main.i(*k);
            self.main.i(i32::try_from(v.len()).expect("a few"));
            for x in v {
                self.main.i(*x);
            }
        }
        self.sorted(RESTRICTIONS, &fx.restrictions, |me, r| {
            me.item.s(&restriction_text(&r.restriction));
            me.item.i(r.seat);
            me.item.n(r.link);
            true
        });
        self.sorted(DEEDS, &fx.deeds, |me, d| {
            me.item.i(d.seat);
            me.item.n(s.cards.position(d.uid).map(|p| t.canonical_at(p)));
            me.item.i(ordinal(super::super::card_script::Ban::ENTRIES, &d.ban));
            me.item.z(d.extra);
            me.item.n(d.link);
            true
        });
        self.sorted(LEVELS, &fx.levels, |me, c| {
            if life(c.uid) != c.life {
                return false;
            }
            me.token(Into::Item, c.uid);
            me.item.n(c.to);
            me.item.n(c.by);
            me.item.s(&c.until);
            true
        });
        self.main.z(!fx.negated.is_empty());
        if !fx.negated.is_empty() {
            self.sorted(NEGATED, &fx.negated, |me, n| {
                if life(n.uid) != n.life {
                    return false;
                }
                me.token(Into::Item, n.uid);
                me.item.s(&n.until);
                true
            });
        }
        let chained = !s.chain.is_empty() || !fx.pending.is_empty();
        self.main.z(chained);
        if chained {
            self.main.w(CHAIN);
            self.main.i(i32::try_from(s.chain.len()).expect("a chain"));
            for c in s.chain.iter() {
                self.main.i(c.seat);
                match c.uid {
                    None => self.main.w(NULL),
                    Some(u) => {
                        self.main.w(1);
                        self.token(Into::Main, u);
                    }
                }
                self.main.z(c.negated);
                self.main.i(i32::try_from(c.targets.len()).expect("a few"));
                for x in &c.targets {
                    self.token(Into::Main, *x);
                }
            }
            self.main.w(LINKS);
            self.main.i(i32::try_from(fx.links.len()).expect("a chain"));
            for l in &fx.links {
                self.main.i(l.link);
                self.main.s(&l.effect);
                self.main.z(l.effect_negated);
                self.main.i(i32::try_from(l.bound.len()).expect("a few"));
                let mut keys: Vec<&(Word, Vec<i32>)> = l.bound.iter().collect();
                keys.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
                for (k, v) in keys {
                    self.main.s(k);
                    self.main.i(i32::try_from(v.len()).expect("a few"));
                    for x in v {
                        self.token(Into::Main, *x);
                    }
                }
            }
            self.main.w(RESOLVED);
            self.main.i(i32::try_from(s.resolved.len()).expect("a chain"));
            for x in s.resolved.iter() {
                self.token(Into::Main, *x);
            }
            self.sorted(PENDING, &fx.pending, |me, p| {
                me.token(Into::Item, p.uid);
                me.item.s(&p.effect);
                me.item.z(p.mandatory);
                me.item.z(p.last);
                true
            });
            self.main.n(fx.priority);
            self.main.i(fx.passes);
            self.main.z(fx.resolving);
        }
        Key { a: self.main.a, b: self.main.b }
    }
}

/// `Options`: the answers a decision is tried with. `truncated` says a decision had more answers than [`Options::MOST`].
#[derive(Debug, Clone, Default)]
pub struct Options {
    zones_matter: bool,
    /// `truncated`.
    pub truncated: bool,
}

impl Options {
    /// `MOST`: the most answers one decision is tried with.
    pub const MOST: usize = 48;

    /// `Options(zonesMatter)`.
    #[must_use]
    pub fn new(zones_matter: bool) -> Self {
        Self { zones_matter, truncated: false }
    }

    /// `BARRED`: what a card played as inert may never be picked for.
    fn barred(p: Purpose) -> bool {
        matches!(p, Purpose::Summon | Purpose::Material | Purpose::Tribute)
    }

    /// `of(key, d, inert)`.
    pub fn of(&mut self, key: &TableKey<'_>, d: &Decision, inert: &dyn Fn(i32) -> bool) -> Vec<Vec<i32>> {
        let n = |len: usize| i32::try_from(len).expect("a list the size of an Int");
        match d {
            Decision::Cards(c) => self.cards(key, c, inert),
            Decision::Zone { among, .. } => {
                if self.zones_matter {
                    (0..n(among.len())).map(|i| vec![i]).collect()
                } else {
                    let mut kinds = Vec::new();
                    let mut out = Vec::new();
                    for (i, z) in among.iter().enumerate() {
                        if !kinds.contains(&z.kind) {
                            kinds.push(z.kind);
                            out.push(vec![n(i)]);
                        }
                    }
                    out
                }
            }
            Decision::Position { among, .. } => {
                let up = among
                    .iter()
                    .position(|p| *p == CardPosition::FaceUpAtk)
                    .or_else(|| among.iter().position(|p| *p == CardPosition::FaceUpDef));
                let down = among.iter().position(|p| !p.face_up());
                [up, down].into_iter().flatten().map(|i| vec![n(i)]).collect()
            }
            Decision::Order { triggers, .. } => {
                let count = triggers.len();
                if count <= 3 {
                    permutations(count)
                } else {
                    vec![(0..n(count)).collect(), (0..n(count)).rev().collect()]
                }
            }
            Decision::YesNo { .. } => vec![vec![1], vec![0]],
            Decision::Option { among, .. } => (0..n(among.len())).map(|i| vec![i]).collect(),
            Decision::Declare { among, .. } => {
                if among.len() > Self::MOST {
                    self.truncated = true;
                }
                (0..n(among.len().min(Self::MOST))).map(|i| vec![i]).collect()
            }
        }
    }

    /// `inertUse(d, answer, inert)`: `answer` uses a card played as inert where it never may.
    #[must_use]
    pub fn inert_use(d: &Decision, answer: &[i32], inert: &dyn Fn(i32) -> bool) -> bool {
        let Decision::Cards(c) = d else { return false };
        Self::barred(c.purpose)
            && answer.iter().any(|i| usize::try_from(*i).ok().and_then(|i| c.among.get(i)).is_some_and(|u| inert(*u)))
    }

    fn cards(&mut self, key: &TableKey<'_>, d: &Cards, inert: &dyn Fn(i32) -> bool) -> Vec<Vec<i32>> {
        let usable: Vec<usize> =
            (0..d.among.len()).filter(|&i| !Self::barred(d.purpose) || !inert(d.among[i])).collect();
        // One option a group: the same card in the same place, its candidates in the decision's order.
        let mut groups: Vec<(String, Vec<i32>)> = Vec::new();
        // The groups' cards already told apart, by what their tokens are written from: a copy joins its group unwritten.
        let mut met: Vec<(Told, usize)> = Vec::new();
        for &i in &usable {
            let told = key.told(d.among[i]);
            let known = told.and_then(|t| met.iter().find(|(m, _)| *m == t)).map(|(_, g)| *g);
            let at = known.unwrap_or_else(|| {
                let k = key.choice(d.among[i]);
                groups.iter().position(|(g, _)| *g == k).unwrap_or_else(|| {
                    groups.push((k, Vec::new()));
                    groups.len() - 1
                })
            });
            if known.is_none() {
                met.extend(told.map(|t| (t, at)));
            }
            groups[at].1.push(i32::try_from(i).expect("a list the size of an Int"));
        }
        groups.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
        let groups: Vec<Vec<i32>> = groups.into_iter().map(|(_, g)| g).collect();
        let most = d.max.min(i32::try_from(usable.len()).expect("a list the size of an Int"));
        if d.min > most {
            return Vec::new();
        }
        let mut out: Vec<Vec<i32>> = Vec::new();
        for size in d.min..=most {
            combos(&groups, size, 0, &mut Vec::new(), &mut out);
            if out.len() > Self::MOST {
                break;
            }
        }
        if out.len() > Self::MOST {
            self.truncated = true;
        }
        out.truncate(Self::MOST);
        out
    }
}

fn combos(groups: &[Vec<i32>], left: i32, from: usize, acc: &mut Vec<i32>, out: &mut Vec<Vec<i32>>) {
    if out.len() > Options::MOST {
        return;
    }
    if left == 0 {
        out.push(acc.clone());
        return;
    }
    for g in from..groups.len() {
        let group = &groups[g];
        let size = i32::try_from(group.len()).expect("a few");
        // Take k of this group (its first k copies), then the rest from later groups.
        for k in (1..=left.min(size)).rev() {
            let n = acc.len();
            acc.extend_from_slice(&group[..usize::try_from(k).expect("not below 1")]);
            combos(groups, left - k, g + 1, acc, out);
            acc.truncate(n);
        }
    }
}

fn permutations(n: usize) -> Vec<Vec<i32>> {
    fn go(acc: &[i32], left: &[i32], out: &mut Vec<Vec<i32>>) {
        if left.is_empty() {
            out.push(acc.to_vec());
            return;
        }
        for x in left {
            let mut next = acc.to_vec();
            next.push(*x);
            let rest: Vec<i32> = left.iter().copied().filter(|y| y != x).collect();
            go(&next, &rest, out);
        }
    }
    let all: Vec<i32> = (0..i32::try_from(n).expect("a few")).collect();
    if n <= 1 {
        return vec![all];
    }
    let mut out = Vec::new();
    go(&[], &all, &mut out);
    out
}
