//! `core/duel/mapper/BoardRead.kt`: an end board read two ways, what it is ([`BoardCards`], keyed by [`key`]) and what
//! it measures ([`BoardTraits`]). Nothing here is an opinion: every trait is counted off the table and the scripts.
//!
//! `through` is a Kotlin `Map`, only ever looked up or read in key order, so it is a sorted map here: its insertion
//! order could be seen only in the library's file, which is not ported.
//!
//! Parity lanes: `search-value`, `mapper-run`.

use crate::kotlin::java_hash_map::JavaHash;
use crate::kotlinx_class;
use std::collections::BTreeMap;

use crate::duel::action::Place;
use crate::duel::effects::card_script::{Effect, Event, FxTag, Kind, Op, Opt, Where};
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::{FxTable, bound_to};
use crate::duel::effects::fx_steps::{self, FxAct};
use crate::duel::effects::fx_walk;
use crate::duel::effects::goldfish::end_board;
use crate::duel::effects::goldfish::table_key::{push_int, push_list};
use crate::duel::state::ZoneKind;

kotlinx_class! {
    /// `BoardCards`: what an end board holds, by card identity (canonical passcodes, sorted).
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
    pub struct BoardCards {
        /// `monsters`: face-up monsters, the Extra Monster Zone the seat holds counted in.
        "monsters" => pub monsters: Vec<i32> = Vec::new(),
        /// `setMonsters`: face-down monsters.
        "setMonsters" => pub set_monsters: Vec<i32> = Vec::new(),
        /// `spells`: face-up Spells and Traps, and the Field Spell.
        "spells" => pub spells: Vec<i32> = Vec::new(),
        /// `set`: Set Spells and Traps.
        "set" => pub set: Vec<i32> = Vec::new(),
        /// `hand`.
        "hand" => pub hand: Vec<i32> = Vec::new(),
        /// `gy`.
        "gy" => pub gy: Vec<i32> = Vec::new(),
        /// `banished`.
        "banished" => pub banished: Vec<i32> = Vec::new(),
        /// `under`: materials attached, by host, "host:material+material".
        "under" => pub under: Vec<String> = Vec::new(),
        /// `lp`: life points left.
        "lp" => pub lp: i32 = 0,
        /// `tokens`: the tokens on the field by name.
        "tokens" => pub tokens: Vec<String> = Vec::new(),
    }
}

impl BoardCards {
    /// `BoardCards.of(t, seat, fodder)`: seat `seat`'s board on `t`, `fodder` left out of the hand, the GY and the
    /// banished cards.
    ///
    /// # Panics
    ///
    /// A seat the table does not have, where Kotlin throws.
    #[must_use]
    pub fn of(t: &FxTable, seat: i32, fodder: &[i32]) -> Self {
        let s = &t.state;
        let side = s.seat(seat).expect("a seat of the table");
        let code = |uid: i32| t.code(uid).unwrap_or(0);
        let mut mons: Vec<i32> = side.monsters.iter().flatten().copied().collect();
        mons.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
        let sorted = |mut v: Vec<i32>| {
            v.sort_unstable();
            v
        };
        let up: Vec<i32> = mons.iter().copied().filter(|u| s.card(*u).is_some_and(|c| c.face_up())).collect();
        let down: Vec<i32> = mons.iter().copied().filter(|u| s.card(*u).is_some_and(|c| !c.face_up())).collect();
        let mut st: Vec<i32> = side.spells.iter().flatten().copied().collect();
        st.extend(side.field);
        let mut under: Vec<String> = mons
            .iter()
            .filter_map(|h| {
                let m = s.card(*h).map(|c| c.under.clone()).unwrap_or_default();
                if m.is_empty() {
                    return None;
                }
                let mats: Vec<String> =
                    sorted(m.iter().map(|u| code(*u)).collect()).iter().map(i32::to_string).collect();
                Some(format!("{}:{}", code(*h), mats.join("+")))
            })
            .collect();
        under.sort_by(|a, b| crate::kotlin::compare(a, b));
        let mut tokens: Vec<String> = mons
            .iter()
            .filter_map(|u| {
                s.card(*u).filter(|c| c.token).map(|c| c.name.clone().unwrap_or_else(|| "Token".to_string()))
            })
            .collect();
        tokens.sort_by(|a, b| crate::kotlin::compare(a, b));
        let kept = |pile: &[i32]| sorted(pile.iter().copied().filter(|u| !fodder.contains(u)).map(code).collect());
        Self {
            monsters: sorted(up.iter().map(|u| code(*u)).collect()),
            set_monsters: sorted(down.iter().map(|u| code(*u)).collect()),
            spells: sorted(st.iter().copied().filter(|u| s.card(*u).is_some_and(|c| c.face_up())).map(code).collect()),
            set: sorted(st.iter().copied().filter(|u| s.card(*u).is_some_and(|c| !c.face_up())).map(code).collect()),
            hand: kept(&side.hand),
            gy: kept(&side.gy),
            banished: kept(&side.banished),
            under,
            lp: side.lp,
            tokens,
        }
    }
}

/// `BoardKey.VERSION`: the version of [`text`] and of the counting it reads.
pub const VERSION: i32 = 1;

/// `BoardKey.text(c, t)`: a board's cards and counted interruptions as one canonical text.
#[must_use]
pub fn text(c: &BoardCards, t: &BoardTraits) -> String {
    let mut out = String::with_capacity(256);
    let lists = [
        ("M", &c.monsters),
        ("|D", &c.set_monsters),
        ("|S", &c.spells),
        ("|Z", &c.set),
        ("|H", &c.hand),
        ("|G", &c.gy),
        ("|B", &c.banished),
    ];
    for (head, list) in lists {
        out.push_str(head);
        push_list(&mut out, list, ",");
    }
    out.push_str("|U");
    out.push_str(&c.under.join(","));
    out.push_str("|L");
    push_int(&mut out, c.lp);
    out.push_str("|K");
    out.push_str(&c.tokens.join(","));
    out.push_str("|T");
    push_list(&mut out, &[t.interruptions, t.negates, t.removal, t.hand_interruptions], ",");
    out
}

/// `BoardKey.of(c, t)`: FNV-1a over [`text`]'s UTF-16 units, 64 bits, in hex.
#[must_use]
pub fn key(c: &BoardCards, t: &BoardTraits) -> String {
    let mut h: i64 = -0x340d_631b_7bdd_dcdb;
    for unit in text(c, t).encode_utf16() {
        h = (h ^ i64::from(unit)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:016x}", h.cast_unsigned())
}

/// `BoardTraits.HEADS`: the value heads every board has, in the network's order.
pub const HEADS: [&str; 9] =
    ["interruptions", "negates", "removal", "bodies", "set", "hand", "gy", "banished", "handInterruptions"];

/// `BoardTraits.MORE_IS_BETTER`: the traits where more is plainly better.
pub const MORE_IS_BETTER: [&str; 4] = ["interruptions", "negates", "removal", "handInterruptions"];

/// `BoardTraits.THROUGH`: a stress key's head is this and the key.
pub const THROUGH: &str = "through:";

kotlinx_class! {
    /// `BoardTraits`: a seat's board counted.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
    pub struct BoardTraits {
        /// `interruptions`: answers the board holds on the other player's turn, one per once-per-turn group.
        "interruptions" => pub interruptions: i32 = 0,
        /// `negates`: of them, the ones that negate.
        "negates" => pub negates: i32 = 0,
        /// `removal`: of them, the ones that destroy, banish or return a card of theirs.
        "removal" => pub removal: i32 = 0,
        /// `bodies`: face-up monsters.
        "bodies" => pub bodies: i32 = 0,
        /// `set`: Set Spells and Traps.
        "set" => pub set: i32 = 0,
        /// `hand`: cards left in hand.
        "hand" => pub hand: i32 = 0,
        /// `gy`.
        "gy" => pub gy: i32 = 0,
        /// `banished`.
        "banished" => pub banished: i32 = 0,
        /// `handInterruptions`: effects in the hand that could answer on the other player's turn.
        "handInterruptions" => pub hand_interruptions: i32 = 0,
        /// `through`: what the board's best line plays through, by an interruption set's key; absent is not tested.
        "through" => pub through: BTreeMap<String, i32> = BTreeMap::new(),
    }
}

impl JavaHash for &BoardTraits {
    /// The data class's own: each field's hash in turn, the map's the sum of its entries'.
    fn java_hash(self) -> i32 {
        let through = self.through.iter().fold(0_i32, |sum, (k, v)| sum.wrapping_add(k.as_str().java_hash() ^ v));
        let fields = [
            self.interruptions,
            self.negates,
            self.removal,
            self.bodies,
            self.set,
            self.hand,
            self.gy,
            self.banished,
            self.hand_interruptions,
            through,
        ];
        fields.into_iter().fold(0_i32, |h, field| h.wrapping_mul(31).wrapping_add(field))
    }
}

impl BoardTraits {
    /// `get(head)`: the trait named `head` ([`HEADS`], or [`THROUGH`] and a key), none when it was not measured.
    #[must_use]
    pub fn get(&self, head: &str) -> Option<f64> {
        Some(f64::from(match head {
            "interruptions" => self.interruptions,
            "negates" => self.negates,
            "removal" => self.removal,
            "bodies" => self.bodies,
            "set" => self.set,
            "hand" => self.hand,
            "gy" => self.gy,
            "banished" => self.banished,
            "handInterruptions" => self.hand_interruptions,
            _ => return head.strip_prefix(THROUGH).and_then(|k| self.through.get(k)).map(|n| f64::from(*n)),
        }))
    }

    /// `heads()`: every head this board has a value for, [`HEADS`] then its stress keys sorted.
    #[must_use]
    pub fn heads(&self) -> Vec<String> {
        let mut out: Vec<String> = HEADS.iter().map(ToString::to_string).collect();
        let mut keys: Vec<&String> = self.through.keys().collect();
        keys.sort_by(|a, b| crate::kotlin::compare(a, b));
        out.extend(keys.into_iter().map(|k| format!("{THROUGH}{k}")));
        out
    }

    /// `copy(through = emptyMap())`.
    #[must_use]
    pub fn untested(&self) -> Self {
        Self { through: BTreeMap::new(), ..self.clone() }
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a count the size of an Int")
}

/// `BoardTraits.of(t, seat, fodder)`: seat `seat`'s board on `t`, counted; `fodder` left out of the cards counted in
/// the hand, the GY and banished.
///
/// # Panics
///
/// A seat the table does not have, where Kotlin throws.
#[must_use]
pub fn of(t: &FxTable, seat: i32, fodder: &[i32]) -> BoardTraits {
    let s = &t.state;
    let groups: Vec<(i32, String)> = end_board::groups(t, seat)
        .into_iter()
        .map(|(_, v)| v)
        .filter(|(uid, effect)| usable(t, seat, *uid, effect))
        .collect();
    let mut negates = 0;
    let mut removal = 0;
    for (uid, effect) in &groups {
        let Some(e) = t.script(*uid).and_then(|sc| sc.effect(effect)) else { continue };
        if fx_walk::steps(&e.does).iter().any(|st| negates_op(&st.op)) {
            negates += 1;
        } else {
            removal += 1;
        }
    }
    let side = s.seat(seat).expect("a seat of the table");
    let face_up = end_board::field(t, seat)
        .into_iter()
        .filter(|u| {
            s.card(*u).is_some_and(|c| c.face_up())
                && matches!(s.place_of(*u), Some(Place::Zone(z)) if z.kind == ZoneKind::Monster || z.kind == ZoneKind::Emz)
        })
        .count();
    BoardTraits {
        interruptions: count(groups.len()),
        negates,
        removal,
        bodies: count(face_up),
        set: count(end_board::set(t, seat).len()),
        hand: count(side.hand.iter().filter(|u| !fodder.contains(u)).count()),
        gy: count(side.gy.iter().filter(|u| !fodder.contains(u)).count()),
        banished: count(side.banished.iter().filter(|u| !fodder.contains(u)).count()),
        hand_interruptions: hand_traps(t, seat),
        through: BTreeMap::new(),
    }
}

/// Whether the board could use `uid`'s `effect` on the other player's turn as it stands: not spent for the Duel, its
/// cost payable.
fn usable(t: &FxTable, seat: i32, uid: i32, effect: &str) -> bool {
    let Some(e) = t.script(uid).and_then(|sc| sc.effect(effect)) else { return false };
    if matches!(e.opt, Some(Opt::PerDuel)) && fx_rules::opt_refusal(t, seat, uid, effect, e.opt.as_ref()).is_some() {
        return false;
    }
    payable(t, seat, uid, e)
}

fn payable(t: &FxTable, seat: i32, uid: i32, e: &Effect) -> bool {
    if e.cost.is_empty() {
        return true;
    }
    let act = FxAct {
        link: Some(1),
        bound: bound_to(uid),
        ..FxAct::new(seat, uid, t.code(uid).unwrap_or(0), e.id.clone(), FxTag::COST)
    };
    fx_steps::able(t, &act, &e.cost)
}

/// The hand's answers: a Quick Effect (or a trigger on an activation) used from the hand that answers, its cost
/// payable.
fn hand_traps(t: &FxTable, seat: i32) -> i32 {
    let mut groups: Vec<String> = Vec::new();
    let Ok(side) = t.state.seat(seat) else { return 0 };
    for uid in side.hand.iter().copied() {
        let Some(code) = t.code(uid) else { continue };
        let Some(script) = t.script(uid) else { continue };
        for e in &script.effects {
            let from_hand = e.from.0.contains(&Where::Hand)
                && (e.kind == Kind::Quick
                    || (e.kind == Kind::Trigger
                        && e.trigger.as_ref().is_some_and(|tr| tr.on.event == Event::Activated)));
            if !from_hand || !end_board::answers(e) || !usable(t, seat, uid, &e.id) {
                continue;
            }
            let key = match &e.opt {
                Some(Opt::ByName(o)) => format!("name:{code}:{}", o.group.as_deref().unwrap_or(&e.id)),
                _ => format!("copy:{uid}:{}", e.id),
            };
            if !groups.contains(&key) {
                groups.push(key);
            }
        }
    }
    count(groups.len())
}

fn negates_op(op: &Op) -> bool {
    match op {
        Op::Negate(_) | Op::NegateEffects(_) => true,
        Op::Choose(c) => c.options.iter().any(|o| o.iter().any(|s| negates_op(&s.op))),
        Op::If(i) => i.then.iter().chain(i.otherwise.iter()).any(|s| negates_op(&s.op)),
        _ => false,
    }
}
