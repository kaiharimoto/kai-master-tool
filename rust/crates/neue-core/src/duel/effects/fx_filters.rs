//! `core/duel/effects/FxFilters.kt`: whose eyes a filter is judged through ([`FxScope`]), the filter evaluator and
//! the condition evaluator (`FxConds`).
//!
//! A face-down card on the field shows only where it is and whose it is; names are compared by identity; archetypes by
//! the words in a name as whole words, in UTF-16 units as Kotlin reads them; Levels as they are now.
//!
//! Parity lanes: `fx-filters`, `fx-rules`, `fx-moves`.

use std::cell::OnceCell;
use std::rc::Rc;

use crate::duel::action::Place;
use crate::duel::state::{CardInst, DuelState, PileKind, ZoneKind};
use crate::kotlin;

use super::card_script::{
    Area, CardAttribute, Cmp, Cond, DeclareKind, Declared, Event, Filter, Num, Pick, ProcKind, Rel, Spot, Stat,
};
use super::fx_facts::FxCard;
use super::fx_state::{Bound, Declarations, FxTable, bound_get};
use super::fx_walk;

/// `FxScope`: `seat` using the card `self_` (none when no card is the source), with the cards bound so far by name.
#[derive(Debug, Clone)]
pub struct FxScope<'a> {
    /// `t`.
    pub t: &'a FxTable,
    /// `seat`.
    pub seat: i32,
    /// `self`.
    pub self_: Option<i32>,
    /// `bound`.
    pub bound: Bound,
    /// `declared`.
    pub declared: Declarations,
}

impl<'a> FxScope<'a> {
    /// `FxScope(t, seat, self)`.
    #[must_use]
    pub fn new(t: &'a FxTable, seat: i32, self_: Option<i32>) -> Self {
        Self { t, seat, self_, bound: Bound::default(), declared: Declarations::default() }
    }

    /// `state`.
    #[must_use]
    pub fn state(&self) -> &'a DuelState {
        &self.t.state
    }

    /// `seats(rel)`: the absolute seats `rel` names, the scope's own first.
    #[must_use]
    pub fn seats(&self, rel: Rel) -> Vec<i32> {
        match rel {
            Rel::You => vec![self.seat],
            Rel::Them => vec![1 - self.seat],
            Rel::Any => vec![self.seat, 1 - self.seat],
        }
    }

    /// `ref(name)`: the cards `name` is bound to, [`Pick::SELF`] the source.
    #[must_use]
    pub fn ref_(&self, name: &str) -> Vec<i32> {
        if name == Pick::SELF {
            self.self_.into_iter().collect()
        } else {
            bound_get(&self.bound, name).cloned().unwrap_or_default()
        }
    }
}

/// What "the same stat" compares: a number, a canonical passcode, a name, an Attribute, a Type.
#[derive(Debug, Clone, PartialEq)]
enum Key {
    Int(i32),
    Text(String),
    Attribute(CardAttribute),
}

fn numeric(s: Stat) -> bool {
    matches!(s, Stat::Level | Stat::Rank | Stat::Link | Stat::Atk | Stat::Def)
}

fn extreme_stat(f: &Filter) -> Stat {
    match f {
        Filter::Lowest(e) | Filter::Highest(e) => e.stat,
        _ => Stat::Atk,
    }
}

/// `matches(f, uid, scope)`: whether `uid` matches `f`, the lowest and highest holding of a card alone.
#[must_use]
pub fn matches(f: &Filter, uid: i32, scope: &FxScope) -> bool {
    Judged::of(uid, scope).is_some_and(|card| card.matches(f, scope))
}

/// A card as a filter and the filters in it judge it, looked up once for them all.
struct Judged<'a> {
    uid: i32,
    inst: &'a CardInst,
    place: Option<Place>,
    hidden: bool,
    facts: OnceCell<Option<Rc<FxCard>>>,
}

impl<'a> Judged<'a> {
    fn of(uid: i32, scope: &FxScope<'a>) -> Option<Self> {
        let inst = scope.t.inst(uid)?;
        let place = scope.state().place_of(uid);
        let hidden = matches!(place, Some(Place::Zone(_))) && !inst.face_up();
        Some(Self { uid, inst, place, hidden, facts: OnceCell::new() })
    }

    /// Its facts, none while it is hidden.
    fn facts(&self, scope: &FxScope) -> Option<&FxCard> {
        self.facts.get_or_init(|| if self.hidden { None } else { scope.t.card(self.uid) }).as_deref()
    }

    fn matches(&self, f: &Filter, scope: &FxScope) -> bool {
        let (t, uid, hidden) = (scope.t, self.uid, self.hidden);
        match f {
            Filter::Any => true,
            Filter::Itself => Some(uid) == scope.self_,
            Filter::NotSelf => Some(uid) != scope.self_,
            Filter::Name(n) => !hidden && t.code(uid).is_some_and(|code| code == t.book.canonical(n.card)),
            Filter::NameHas(n) => !hidden && named(uid, &n.word, scope),
            Filter::Kind(k) => match (hidden, &k.sub, self.place) {
                (true, None, Some(Place::Zone(z))) => match k.type_ {
                    super::card_script::CardType::Monster => matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz),
                    _ => matches!(z.kind, ZoneKind::Spell | ZoneKind::Field),
                },
                _ => self
                    .facts(scope)
                    .is_some_and(|c| c.type_ == k.type_ && k.sub.as_deref().is_none_or(|s| c.is_spell_sub(s))),
            },
            Filter::Frame(fr) => self.facts(scope).is_some_and(|c| c.frames.contains(&fr.frame)),
            Filter::Attribute(a) => self.facts(scope).and_then(|c| c.attribute).is_some_and(|x| a.any.0.contains(&x)),
            Filter::Race(r) => self
                .facts(scope)
                .and_then(|c| c.race.as_deref())
                .is_some_and(|race| r.any.0.iter().any(|w| kotlin::equals_ignore_case(w, race))),
            Filter::Level(s) => !hidden && t.level(uid).is_some_and(|v| s.span.contains(v)),
            Filter::Rank(s) => self.facts(scope).and_then(|c| c.rank).is_some_and(|v| s.span.contains(v)),
            Filter::LinkRating(s) => self.facts(scope).and_then(|c| c.link).is_some_and(|v| s.span.contains(v)),
            Filter::Atk(s) => !hidden && stat(Stat::Atk, uid, scope).is_some_and(|v| s.span.contains(v)),
            Filter::Def(s) => !hidden && stat(Stat::Def, uid, scope).is_some_and(|v| s.span.contains(v)),
            Filter::FaceUp => self.inst.face_up(),
            Filter::FaceDown => !self.inst.face_up(),
            Filter::Controller(r) => controller_at(uid, self.place.as_ref(), scope.state())
                .is_some_and(|who| scope.seats(r.rel).contains(&who)),
            Filter::Same(s) => {
                !hidden
                    && key(s.stat, uid, scope).is_some_and(|k| {
                        scope.ref_(&s.ref_).iter().any(|r| *r != uid && key(s.stat, *r, scope) == Some(k.clone()))
                    })
            }
            Filter::Lowest(e) | Filter::Highest(e) => !hidden && numeric(e.stat) && stat(e.stat, uid, scope).is_some(),
            Filter::All(a) => a.all.iter().all(|x| self.matches(x, scope)),
            Filter::AnyOf(a) => a.any.iter().any(|x| self.matches(x, scope)),
            Filter::Not(n) => !matches!(*n.not, Filter::Unknown(_)) && !self.matches(&n.not, scope),
            Filter::Declared(d) => {
                !hidden
                    && scope
                        .declared
                        .iter()
                        .find(|(k, _)| *k == d.ref_)
                        .is_some_and(|(_, v)| declared_by(v, uid, scope))
            }
            Filter::Unknown(_) => false,
        }
    }
}

/// `printed(f, c, script, scope)`: whether a card off the table, by its printed facts alone, matches `f`: what a name
/// declaration may name.
#[must_use]
pub fn printed(f: &Filter, c: &FxCard, script: Option<&super::card_script::CardScript>, scope: &FxScope) -> bool {
    match f {
        Filter::Any | Filter::NotSelf | Filter::FaceUp | Filter::FaceDown | Filter::Controller(_) => true,
        Filter::Itself
        | Filter::Same(_)
        | Filter::Lowest(_)
        | Filter::Highest(_)
        | Filter::Declared(_)
        | Filter::Unknown(_) => false,
        Filter::Name(n) => scope.t.book.canonical(c.code) == scope.t.book.canonical(n.card),
        Filter::NameHas(n) => {
            let w = kotlin::trim(&n.word);
            !w.is_empty() && (says(&c.name, w) || script.is_some_and(|s| s.also_named.iter().any(|n| treated(n, w))))
        }
        Filter::Kind(k) => c.type_ == k.type_ && k.sub.as_deref().is_none_or(|s| c.is_spell_sub(s)),
        Filter::Frame(fr) => c.frames.contains(&fr.frame),
        Filter::Attribute(a) => c.attribute.is_some_and(|x| a.any.0.contains(&x)),
        Filter::Race(r) => {
            c.race.as_deref().is_some_and(|race| r.any.0.iter().any(|w| kotlin::equals_ignore_case(w, race)))
        }
        Filter::Level(s) => c.level.is_some_and(|v| s.span.contains(v)),
        Filter::Rank(s) => c.rank.is_some_and(|v| s.span.contains(v)),
        Filter::LinkRating(s) => c.link.is_some_and(|v| s.span.contains(v)),
        Filter::Atk(s) => c.atk.is_some_and(|v| s.span.contains(v)),
        Filter::Def(s) => c.def.is_some_and(|v| s.span.contains(v)),
        Filter::All(a) => a.all.iter().all(|x| printed(x, c, script, scope)),
        Filter::AnyOf(a) => a.any.iter().any(|x| printed(x, c, script, scope)),
        Filter::Not(n) => !matches!(*n.not, Filter::Unknown(_)) && !printed(&n.not, c, script, scope),
    }
}

/// `among(f, uids, scope)`: the cards of `uids` that match `f`, in their order, the lowest and highest judged among
/// them.
#[must_use]
pub fn among(f: &Filter, uids: &[i32], scope: &FxScope) -> Vec<i32> {
    match f {
        Filter::All(a) => {
            let (extremes, rest): (Vec<&Filter>, Vec<&Filter>) =
                a.all.iter().partition(|x| matches!(x, Filter::Lowest(_) | Filter::Highest(_)));
            let judged = |u: i32| Judged::of(u, scope);
            let mut kept: Vec<i32> = uids
                .iter()
                .copied()
                .filter(|u| rest.is_empty() || judged(*u).is_some_and(|c| rest.iter().all(|x| c.matches(x, scope))))
                .collect();
            for e in extremes {
                kept = extreme(e, &kept, scope);
            }
            kept
        }
        Filter::Lowest(_) | Filter::Highest(_) => extreme(f, uids, scope),
        _ => uids.iter().copied().filter(|u| matches(f, *u, scope)).collect(),
    }
}

fn extreme(f: &Filter, uids: &[i32], scope: &FxScope) -> Vec<i32> {
    let s = extreme_stat(f);
    if !numeric(s) {
        return Vec::new();
    }
    let values: Vec<(i32, i32)> =
        uids.iter().filter_map(|u| stat(s, *u, scope).filter(|_| matches(f, *u, scope)).map(|v| (*u, v))).collect();
    let best = if matches!(f, Filter::Lowest(_)) {
        values.iter().map(|(_, v)| *v).min()
    } else {
        values.iter().map(|(_, v)| *v).max()
    };
    let Some(best) = best else { return Vec::new() };
    values.into_iter().filter(|(_, v)| *v == best).map(|(u, _)| u).collect()
}

/// `stat(stat, uid, scope)`: `uid`'s numeric stat now, or none when it has none.
#[must_use]
pub fn stat(s: Stat, uid: i32, scope: &FxScope) -> Option<i32> {
    let inst = scope.t.inst(uid)?;
    let c = scope.t.card(uid)?;
    match s {
        Stat::Level => scope.t.level(uid),
        Stat::Rank => c.rank,
        Stat::Link => c.link,
        Stat::Atk => {
            if inst.token {
                inst.atk.or(c.atk)
            } else {
                c.atk
            }
        }
        Stat::Def => {
            if inst.token {
                inst.def.or(c.def)
            } else {
                c.def
            }
        }
        Stat::Name | Stat::Attribute | Stat::Race => None,
    }
}

fn key(s: Stat, uid: i32, scope: &FxScope) -> Option<Key> {
    match s {
        Stat::Name => scope.t.code(uid).map(Key::Int).or_else(|| scope.t.card(uid).map(|c| Key::Text(c.lower_name()))),
        Stat::Attribute => scope.t.card(uid).and_then(|c| c.attribute).map(Key::Attribute),
        Stat::Race => scope.t.card(uid).and_then(|c| c.race.as_deref().map(kotlin::lowercase)).map(Key::Text),
        _ => stat(s, uid, scope).map(Key::Int),
    }
}

fn declared_by(d: &Declared, uid: i32, scope: &FxScope) -> bool {
    let Some(c) = scope.t.card(uid) else { return false };
    match d.kind {
        DeclareKind::Name => scope.t.code(uid) == Some(scope.t.book.canonical(d.value)),
        DeclareKind::Type => c.race.as_deref().is_some_and(|r| kotlin::equals_ignore_case(r, &d.word)),
        DeclareKind::Attribute => c.attribute.is_some_and(|a| kotlin::equals_ignore_case(a.serial_name(), &d.word)),
        DeclareKind::Level => scope.t.level(uid) == Some(d.value),
    }
}

/// `named(uid, word, scope)`: whether `uid` is "a `word` card": the words in its name, or one its script says it is
/// always treated as.
#[must_use]
pub fn named(uid: i32, word: &str, scope: &FxScope) -> bool {
    let w = kotlin::trim(word);
    if w.is_empty() {
        return false;
    }
    let Some(card) = scope.t.card(uid) else { return false };
    if says(&card.name, w) {
        return true;
    }
    let Some(script) = scope.t.script(uid) else { return false };
    script.also_named.iter().any(|n| treated(n, w))
}

/// Whether `n`, a name a script says its card is always treated as, is `w` or has it among its words, any case.
fn treated(n: &str, w: &str) -> bool {
    kotlin::lowercase(kotlin::trim(n)) == kotlin::lowercase(w) || says(n, w)
}

/// `phrase(name.lowercase(), w.lowercase())`: `w` in `name` as whole words, any case. Kotlin keeps each card's name and
/// each filter's word in lower case; where both are ASCII, as nearly all are, the port reads them as they are.
fn says(name: &str, w: &str) -> bool {
    if !name.is_ascii() || !w.is_ascii() {
        return phrase(&kotlin::lowercase(name), &kotlin::lowercase(w));
    }
    let (name, w) = (name.as_bytes(), w.as_bytes());
    let apart = |u: Option<&u8>| u.is_none_or(|u| !u.is_ascii_alphanumeric());
    name.windows(w.len()).enumerate().any(|(i, run)| {
        run.eq_ignore_ascii_case(w) && apart(i.checked_sub(1).map(|k| &name[k])) && apart(name.get(i + w.len()))
    })
}

/// `phrase(name, w)`: `w` in `name` as whole words, in UTF-16 units.
fn phrase(name: &str, w: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().collect();
    let w: Vec<u16> = w.encode_utf16().collect();
    let mut from = 0;
    loop {
        let Some(i) = (from..=name.len().saturating_sub(w.len()))
            .find(|&i| name.len() >= w.len() && name[i..i + w.len()] == w[..])
        else {
            return false;
        };
        let before = i.checked_sub(1).map(|k| name[k]);
        let after = name.get(i + w.len()).copied();
        if before.is_none_or(|u| !kotlin::is_letter_or_digit(u)) && after.is_none_or(|u| !kotlin::is_letter_or_digit(u))
        {
            return true;
        }
        from = i + 1;
    }
}

/// `controller(uid, s)`: a zone's seat, a pile's owner, a material's host's controller.
#[must_use]
pub fn controller(uid: i32, s: &DuelState) -> Option<i32> {
    controller_at(uid, s.place_of(uid).as_ref(), s)
}

/// `controllerAt(uid, p, s)`: [`controller`] with the place already asked.
pub(crate) fn controller_at(uid: i32, p: Option<&Place>, s: &DuelState) -> Option<i32> {
    match p {
        Some(Place::Zone(z)) => {
            if z.kind == ZoneKind::Emz {
                s.card(uid).map(|c| c.controller)
            } else {
                Some(z.seat)
            }
        }
        Some(Place::Pile(p)) => Some(p.seat),
        Some(Place::Under(u)) => controller(u.host, s),
        _ => None,
    }
}

/// `cards(spots, scope)`: the cards in `spots`, each spot's seats, each area top first, never twice.
#[must_use]
pub fn cards(spots: &[Spot], scope: &FxScope) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for spot in spots {
        for seat in scope.seats(spot.rel) {
            for u in area(spot.area, seat, scope.state()) {
                if !out.contains(&u) {
                    out.push(u);
                }
            }
        }
    }
    out
}

/// `area(area, seat, s)`: the cards in `seat`'s `area`.
#[must_use]
pub fn area(area: Area, seat: i32, s: &DuelState) -> Vec<i32> {
    let Some(side) = usize::try_from(seat).ok().and_then(|i| s.seats.get(i)) else { return Vec::new() };
    let monsters = || {
        let mut out: Vec<i32> = side.monsters.iter().flatten().copied().collect();
        out.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
        out
    };
    let spells = || {
        let mut out: Vec<i32> = side.spells.iter().flatten().copied().collect();
        out.extend(side.field);
        out
    };
    match area {
        Area::Hand => side.pile(PileKind::Hand).to_vec(),
        Area::Deck => side.pile(PileKind::Deck).to_vec(),
        Area::Extra => side.pile(PileKind::Extra).to_vec(),
        Area::Gy => side.pile(PileKind::Gy).to_vec(),
        Area::Banished => side.pile(PileKind::Banished).to_vec(),
        Area::Monsters => monsters(),
        Area::Spells => spells(),
        Area::Field => {
            let mut out = monsters();
            out.extend(spells());
            out
        }
        Area::Materials => {
            monsters().iter().flat_map(|u| s.card(*u).map(|c| c.under.clone()).unwrap_or_default()).collect()
        }
    }
}

/// `candidates(pick, scope)`: the cards `pick` may choose among, at most [`Pick::MOST`].
#[must_use]
pub fn candidates(pick: &Pick, scope: &FxScope) -> Vec<i32> {
    let s = scope.state();
    let out = if let Some(r) = &pick.ref_ {
        let held: Vec<i32> = scope.ref_(r).into_iter().filter(|u| s.cards.contains(*u)).collect();
        among(&pick.where_, &held, scope)
    } else if pick.top {
        let n = usize::try_from(pick.n.clamp(0, Pick::MOST)).expect("clamped");
        cards(&pick.from, scope).into_iter().take(n).collect()
    } else {
        among(&pick.where_, &cards(&pick.from, scope), scope)
    };
    // Face-up banished cards only, unless the effect says otherwise.
    let seen: Vec<i32> = if pick.face_down {
        out
    } else {
        out.into_iter()
            .filter(|u| {
                !(matches!(s.place_of(*u), Some(Place::Pile(p)) if p.kind == PileKind::Banished)
                    && scope.t.inst(*u).is_some_and(|c| !c.face_up()))
            })
            .collect()
    };
    seen.into_iter().take(usize::try_from(Pick::MOST).expect("a few")).collect()
}

/// `bounds(pick, n)`: how many cards `pick` takes at least and at most from `n` candidates.
#[must_use]
pub fn bounds(pick: &Pick, n: i32) -> (i32, i32) {
    if pick.all || pick.top {
        (n, n)
    } else if pick.up_to {
        (1.min(n), pick.n.min(n))
    } else {
        let k = pick.n.min(Pick::MOST);
        (k, k)
    }
}

// ---- FxConds ------------------------------------------------------------------------------------------------------

/// `FxConds.holds(c, scope)`: a condition holds; one with a word this build cannot read never does.
#[must_use]
pub fn holds(c: &Cond, scope: &FxScope) -> bool {
    if fx_walk::unread_cond(Some(c), 0) {
        return false;
    }
    eval(c, scope)
}

#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
fn eval(c: &Cond, scope: &FxScope) -> bool {
    let t = scope.t;
    let s = scope.state();
    match c {
        Cond::Controls(x) => {
            let Some(n) = value(&x.n, scope) else { return false };
            scope
                .seats(x.seat)
                .iter()
                .any(|seat| count(among(&x.where_, &area(Area::Field, *seat, s), scope).len()) >= n)
        }
        Cond::NoMonsters(x) => scope.seats(x.seat).iter().all(|seat| area(Area::Monsters, *seat, s).is_empty()),
        Cond::Count(x) => {
            let Some(n) = value(&x.n, scope) else { return false };
            compare(count(among(&x.where_, &cards(&x.from, scope), scope).len()), x.cmp, n)
        }
        Cond::Phase(x) => x.any.0.contains(&s.phase),
        Cond::Turn(x) => scope.seats(x.whose).contains(&s.active),
        Cond::ChainEmpty => s.chain.is_empty(),
        Cond::Newest(x) => {
            let Some(top) = s.chain.last() else { return false };
            let size = count(s.chain.len());
            let link = t.fx.links.iter().find(|l| l.link == size);
            scope.seats(x.seat).contains(&top.seat)
                && x.about.as_ref().is_none_or(|about| top.uid.is_some_and(|u| matches(about, u, scope)))
                && (x.includes.is_empty()
                    || link.is_some_and(|l| {
                        t.book.effect(l.card, &l.effect).is_some_and(|e| {
                            let has = fx_walk::includes(e);
                            x.includes.iter().all(|i| has.contains(i))
                        })
                    }))
        }
        Cond::ThisTurn(x) => {
            let Some(me) = scope.self_ else { return false };
            let how = t.fx.summoned.get(&me).copied();
            match x.event {
                Event::Summoned => how.is_some(),
                Event::NormalSummoned => matches!(how, Some(ProcKind::Normal | ProcKind::Tribute)),
                Event::SpecialSummoned => {
                    how.is_some_and(|h| !matches!(h, ProcKind::Normal | ProcKind::Tribute | ProcKind::Flip))
                }
                Event::Flipped => how == Some(ProcKind::Flip),
                Event::SentToGy => t.fx.sent.contains(&me),
                _ => false,
            }
        }
        Cond::Lp(x) => {
            let Some(n) = value(&x.n, scope) else { return false };
            scope.seats(x.seat).iter().any(|seat| compare(s.seat(*seat).expect("a seat of the table's").lp, x.cmp, n))
        }
        Cond::Compare(x) => {
            let (Some(l), Some(r)) = (value(&x.left, scope), value(&x.right, scope)) else { return false };
            compare(l, x.cmp, r)
        }
        Cond::All(x) => x.all.iter().all(|y| eval(y, scope)),
        Cond::AnyOf(x) => x.any.iter().any(|y| eval(y, scope)),
        Cond::Not(x) => !eval(&x.not, scope),
        Cond::Unknown(_) => false,
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a count the size of an Int")
}

/// `FxConds.value(n, scope)`: a number's value now, or none when it has none.
#[must_use]
pub fn value(n: &Num, scope: &FxScope) -> Option<i32> {
    match n {
        Num::Const(v) => Some(*v),
        Num::Count(c) => Some(count(among(&c.where_, &cards(&c.from, scope), scope).len())),
        Num::Of(o) => scope.ref_(&o.ref_).first().and_then(|u| stat(o.stat, *u, scope)),
        Num::Unknown(_) => None,
    }
}

/// `FxConds.compare(a, cmp, b)`.
#[must_use]
pub fn compare(a: i32, cmp: Cmp, b: i32) -> bool {
    match cmp {
        Cmp::Ge => a >= b,
        Cmp::Le => a <= b,
        Cmp::Eq => a == b,
        Cmp::Gt => a > b,
        Cmp::Lt => a < b,
        Cmp::Ne => a != b,
    }
}
