//! The table, as `core/duel/DuelState.kt` keeps it: immutable values that share what a change leaves alone (Kotlin's
//! `data class copy` keeps every unchanged field's reference; here each field is an `Rc` and a copy clones the pointers).
//! The place index is built and carried from the table a move was made from exactly as Kotlin's (`placeOf`, `madeFrom`,
//! `carried`, `walked`), identity compared where Kotlin compares with `===`.

use rustc_hash::FxHashMap;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pos {
    FaceUpAtk,
    FaceUpDef,
    FaceDownDef,
    FaceDownAtk,
}

impl Pos {
    pub fn face_up(self) -> bool {
        matches!(self, Pos::FaceUpAtk | Pos::FaceUpDef)
    }
    pub fn ordinal(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Draw,
    Standby,
    Main1,
    Battle,
    Main2,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ZoneKind {
    Monster,
    Spell,
    Field,
    Emz,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PileKind {
    Hand,
    Deck,
    Extra,
    Gy,
    Banished,
}

pub const PILES: [PileKind; 5] = [PileKind::Hand, PileKind::Deck, PileKind::Extra, PileKind::Gy, PileKind::Banished];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Zone { seat: i32, kind: ZoneKind, index: i32 },
    /// `at` None is the pile's natural place.
    Pile { seat: i32, kind: PileKind, at: Option<i32> },
    Under { host: i32, index: i32 },
    Void,
}

pub const ZONES: usize = 5;
pub const TOKEN_UIDS: i32 = 100_000;

#[derive(Clone, Debug)]
pub struct CardInst {
    pub uid: i32,
    pub code: i32,
    pub owner: i32,
    pub controller: i32,
    pub pos: Pos,
    /// Kotlin's `Map<String, Int>` (a `LinkedHashMap`): small, copied whole on a change.
    pub counters: Rc<Vec<(Rc<str>, i32)>>,
    pub token: bool,
    pub name: Option<Rc<str>>,
    pub under: Rc<Vec<i32>>,
    pub atk: Option<i32>,
    pub def: Option<i32>,
    pub extra_deck: bool,
}

impl CardInst {
    pub fn face_up(&self) -> bool {
        self.pos.face_up()
    }
    pub fn defense(&self) -> bool {
        matches!(self.pos, Pos::FaceUpDef | Pos::FaceDownDef)
    }
}

#[derive(Clone, Debug)]
pub struct SeatState {
    pub name: Rc<str>,
    pub lp: i32,
    pub hand: Rc<Vec<i32>>,
    pub deck: Rc<Vec<i32>>,
    pub extra: Rc<Vec<i32>>,
    pub gy: Rc<Vec<i32>>,
    pub banished: Rc<Vec<i32>>,
    pub monsters: Rc<Vec<Option<i32>>>,
    pub spells: Rc<Vec<Option<i32>>>,
    pub field: Option<i32>,
}

impl SeatState {
    pub fn pile(&self, k: PileKind) -> &Rc<Vec<i32>> {
        match k {
            PileKind::Hand => &self.hand,
            PileKind::Deck => &self.deck,
            PileKind::Extra => &self.extra,
            PileKind::Gy => &self.gy,
            PileKind::Banished => &self.banished,
        }
    }
    pub fn with_pile(&self, k: PileKind, list: Rc<Vec<i32>>) -> SeatState {
        let mut s = self.clone();
        match k {
            PileKind::Hand => s.hand = list,
            PileKind::Deck => s.deck = list,
            PileKind::Extra => s.extra = list,
            PileKind::Gy => s.gy = list,
            PileKind::Banished => s.banished = list,
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChainLink {
    pub seat: i32,
    pub uid: Option<i32>,
    pub note: Rc<str>,
    pub targets: Rc<Vec<i32>>,
    pub negated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub seat: i32,
    pub from: Option<i32>,
    pub to: Rc<Vec<i32>>,
}

#[derive(Clone, Debug)]
pub struct Attack {
    pub seat: i32,
    pub attacker: i32,
    pub target: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct Lock {
    pub id: i32,
    pub seat: i32,
    pub text: Rc<str>,
    pub until: Rc<str>,
}

#[derive(Clone, Debug)]
pub struct Proposal {
    pub seat: i32,
    pub phase: Option<Phase>,
    pub end: bool,
}

/// `CardMap`'s slots: a uid's position, read off an array for a dealt card's uid, open-addressed for a token's.
#[derive(Debug)]
pub struct Slots {
    direct: Vec<i32>,
    keys: Vec<i32>,
    at: Vec<i32>,
}

const DIRECT: i32 = 4 * 1000;

impl Slots {
    pub fn new(uids: &[i32]) -> Slots {
        let mut most = -1;
        let mut far = 0usize;
        for &u in uids {
            if (0..DIRECT).contains(&u) {
                most = most.max(u)
            } else {
                far += 1
            }
        }
        let mut direct = vec![0; (most + 1) as usize];
        let mut cap = 8usize;
        while cap < far * 2 {
            cap <<= 1
        }
        let mut keys = vec![0; cap];
        let mut at = vec![0; cap];
        let mask = cap - 1;
        for (p, &u) in uids.iter().enumerate() {
            if (0..DIRECT).contains(&u) {
                direct[u as usize] = p as i32 + 1;
                continue;
            }
            let mut i = (mix(u) as usize) & mask;
            while at[i] != 0 {
                i = (i + 1) & mask
            }
            keys[i] = u;
            at[i] = p as i32 + 1;
        }
        Slots { direct, keys, at }
    }

    #[inline]
    pub fn find(&self, uid: i32) -> i32 {
        if (0..DIRECT).contains(&uid) {
            return if (uid as usize) < self.direct.len() { self.direct[uid as usize] - 1 } else { -1 };
        }
        let mask = self.keys.len() - 1;
        let mut i = (mix(uid) as usize) & mask;
        loop {
            let p = self.at[i];
            if p == 0 {
                return -1;
            }
            if self.keys[i] == uid {
                return p - 1;
            }
            i = (i + 1) & mask
        }
    }
}

#[inline]
fn mix(key: i32) -> u32 {
    let h = key.wrapping_mul(-0x61c88647) as u32;
    h ^ (h >> 16)
}

/// `CardMap`: the uids and their slots shared by every table made from one while no card joins or leaves; the cards copied
/// (an array of pointers) when one changes.
#[derive(Clone, Debug)]
pub struct CardMap {
    pub uids: Rc<Vec<i32>>,
    pub held: Vec<Rc<CardInst>>,
    pub slots: Rc<Slots>,
}

impl CardMap {
    pub fn of(entries: Vec<Rc<CardInst>>) -> CardMap {
        let uids: Vec<i32> = entries.iter().map(|c| c.uid).collect();
        let slots = Rc::new(Slots::new(&uids));
        CardMap { uids: Rc::new(uids), held: entries, slots }
    }
    #[inline]
    pub fn get(&self, uid: i32) -> Option<&Rc<CardInst>> {
        let i = self.slots.find(uid);
        if i < 0 {
            None
        } else {
            Some(&self.held[i as usize])
        }
    }
    #[inline]
    pub fn contains(&self, uid: i32) -> bool {
        self.slots.find(uid) >= 0
    }
    #[inline]
    pub fn position(&self, uid: i32) -> i32 {
        self.slots.find(uid)
    }
    pub fn len(&self) -> usize {
        self.held.len()
    }
    pub fn same_positions(&self, other: &CardMap) -> bool {
        Rc::ptr_eq(&self.slots, &other.slots)
    }
    /// This map with [uid] holding [card]: in its place when held, else last.
    pub fn with(&self, uid: i32, card: CardInst) -> CardMap {
        let i = self.slots.find(uid);
        if i >= 0 {
            let mut held = self.held.clone();
            held[i as usize] = Rc::new(card);
            return CardMap { uids: self.uids.clone(), held, slots: self.slots.clone() };
        }
        let mut held = self.held.clone();
        held.push(Rc::new(card));
        CardMap::of(held)
    }
    /// Kotlin's `cards - uid`: a new map without it (a `LinkedHashMap` there, made a `CardMap` again at the next change).
    pub fn without(&self, uid: i32) -> CardMap {
        CardMap::of(self.held.iter().filter(|c| c.uid != uid).cloned().collect())
    }
}

/// Kotlin's `Map<Int, Set<Int>>` and `Map<Int, Int>`, copied whole on a change as `+` and `-` copy a `LinkedHashMap`.
pub type Seen = FxHashMap<i32, Rc<Vec<i32>>>;

pub struct DuelState {
    pub cards: Rc<CardMap>,
    pub seats: Rc<Vec<Rc<SeatState>>>,
    pub emz: Rc<Vec<Option<i32>>>,
    pub turn: i32,
    pub active: i32,
    pub phase: Phase,
    pub chain: Rc<Vec<ChainLink>>,
    pub arrows: Rc<Vec<Arrow>>,
    pub seen: Rc<Seen>,
    pub epoch: Rc<FxHashMap<i32, i32>>,
    /// A response window: only ever cleared in the trace (`Answer`).
    pub window: bool,
    pub thinking: Rc<Vec<i32>>,
    pub conceded: Option<i32>,
    pub solo: bool,
    pub next_uid: i32,
    pub last_lock: i32,
    pub proposal: Option<Proposal>,
    pub locks: Rc<Vec<Lock>>,
    pub resolved: Rc<Vec<i32>>,
    pub attacks: Rc<Vec<Attack>>,
    // ---- never part of the table: the place index, as Kotlin's @Transient fields ----
    asked: Cell<u8>,
    by_position: RefCell<Option<Rc<Vec<Option<Place>>>>>,
    from: RefCell<Option<Rc<DuelState>>>,
}

impl Clone for DuelState {
    /// Kotlin's `copy`: every field's reference kept, the transient index not.
    fn clone(&self) -> Self {
        DuelState {
            cards: self.cards.clone(),
            seats: self.seats.clone(),
            emz: self.emz.clone(),
            turn: self.turn,
            active: self.active,
            phase: self.phase,
            chain: self.chain.clone(),
            arrows: self.arrows.clone(),
            seen: self.seen.clone(),
            epoch: self.epoch.clone(),
            window: self.window,
            thinking: self.thinking.clone(),
            conceded: self.conceded,
            solo: self.solo,
            next_uid: self.next_uid,
            last_lock: self.last_lock,
            proposal: self.proposal.clone(),
            locks: self.locks.clone(),
            resolved: self.resolved.clone(),
            attacks: self.attacks.clone(),
            asked: Cell::new(0),
            by_position: RefCell::new(None),
            from: RefCell::new(None),
        }
    }
}

const SCANS: u8 = 2;

impl DuelState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(cards: CardMap, seats: Vec<SeatState>, emz: Vec<Option<i32>>, turn: i32, active: i32, phase: Phase, next_uid: i32) -> DuelState {
        DuelState {
            cards: Rc::new(cards),
            seats: Rc::new(seats.into_iter().map(Rc::new).collect()),
            emz: Rc::new(emz),
            turn,
            active,
            phase,
            chain: Rc::new(Vec::new()),
            arrows: Rc::new(Vec::new()),
            seen: Rc::new(Seen::default()),
            epoch: Rc::new(FxHashMap::default()),
            window: false,
            thinking: Rc::new(Vec::new()),
            conceded: None,
            solo: false,
            next_uid,
            last_lock: 0,
            proposal: None,
            locks: Rc::new(Vec::new()),
            resolved: Rc::new(Vec::new()),
            attacks: Rc::new(Vec::new()),
            asked: Cell::new(0),
            by_position: RefCell::new(None),
            from: RefCell::new(None),
        }
    }

    #[inline]
    pub fn card(&self, uid: i32) -> Option<&Rc<CardInst>> {
        self.cards.get(uid)
    }

    /// This table, made by the rules from [parent]: its place index, when built, starts from the nearest one built before.
    pub fn made_from(self: &Rc<Self>, parent: &Rc<DuelState>) {
        if !Rc::ptr_eq(parent, self) && self.by_position.borrow().is_none() {
            let p = if parent.by_position.borrow().is_some() { Some(parent.clone()) } else { parent.from.borrow().clone() };
            *self.from.borrow_mut() = p;
        }
    }

    pub fn place_of(&self, uid: i32) -> Option<Place> {
        let p = self.cards.position(uid);
        if p < 0 {
            return None;
        }
        if self.asked.get() < SCANS {
            self.asked.set(self.asked.get() + 1);
            return self.scan(uid, &self.cards.held[p as usize]);
        }
        self.positioned()[p as usize]
    }

    fn positioned(&self) -> Rc<Vec<Option<Place>>> {
        if let Some(b) = self.by_position.borrow().as_ref() {
            return b.clone();
        }
        let built = Rc::new(self.positions());
        *self.by_position.borrow_mut() = Some(built.clone());
        *self.from.borrow_mut() = None;
        built
    }

    fn positions(&self) -> Vec<Option<Place>> {
        let before = self.from.borrow().clone();
        if let Some(before) = before {
            let base = before.by_position.borrow().clone();
            if let Some(base) = base {
                if before.cards.same_positions(&self.cards) {
                    return self.carried(&before, &base);
                }
            }
        }
        self.walked()
    }

    fn carried(&self, before: &DuelState, base: &[Option<Place>]) -> Vec<Option<Place>> {
        let held = &self.cards;
        let held_before = &before.cards;
        let mut out = base.to_vec();
        let drop = |out: &mut Vec<Option<Place>>, list: &[i32]| {
            for &u in list {
                let p = held.position(u);
                if p >= 0 {
                    out[p as usize] = None
                }
            }
        };
        let drop_opt = |out: &mut Vec<Option<Place>>, list: &[Option<i32>]| {
            for u in list.iter().flatten() {
                let p = held.position(*u);
                if p >= 0 {
                    out[p as usize] = None
                }
            }
        };
        drop_opt(&mut out, &before.emz);
        for s in 0..self.seats.len() {
            let now = &self.seats[s];
            let was = match before.seats.get(s) {
                Some(w) => w,
                None => return self.walked(),
            };
            if Rc::ptr_eq(now, was) {
                continue;
            }
            if !Rc::ptr_eq(&now.monsters, &was.monsters) {
                drop_opt(&mut out, &was.monsters)
            }
            if !Rc::ptr_eq(&now.spells, &was.spells) {
                drop_opt(&mut out, &was.spells)
            }
            if now.field != was.field {
                if let Some(u) = was.field {
                    let p = held.position(u);
                    if p >= 0 {
                        out[p as usize] = None
                    }
                }
            }
            for k in PILES {
                let pile = now.pile(k);
                let old = was.pile(k);
                if !Rc::ptr_eq(pile, old) {
                    drop(&mut out, old)
                }
            }
        }
        for h in 0..held.len() {
            let was = &held_before.held[h];
            if !Rc::ptr_eq(&held.held[h], was) && !was.under.is_empty() {
                drop(&mut out, &was.under)
            }
        }
        for (i, u) in self.emz.iter().enumerate() {
            if let Some(u) = *u {
                let p = held.position(u);
                if p >= 0 && out[p as usize].is_none() {
                    out[p as usize] = Some(Place::Zone { seat: held.held[p as usize].controller, kind: ZoneKind::Emz, index: i as i32 })
                }
            }
        }
        let put = |out: &mut Vec<Option<Place>>, uid: i32, place: Place| {
            let p = held.position(uid);
            if p >= 0 && out[p as usize].is_none() {
                out[p as usize] = Some(place)
            }
        };
        for s in 0..self.seats.len() {
            let now = &self.seats[s];
            let was = &before.seats[s];
            if Rc::ptr_eq(now, was) {
                continue;
            }
            let seat = s as i32;
            if !Rc::ptr_eq(&now.monsters, &was.monsters) {
                for (i, u) in now.monsters.iter().enumerate() {
                    if let Some(u) = *u {
                        put(&mut out, u, Place::Zone { seat, kind: ZoneKind::Monster, index: i as i32 })
                    }
                }
            }
            if !Rc::ptr_eq(&now.spells, &was.spells) {
                for (i, u) in now.spells.iter().enumerate() {
                    if let Some(u) = *u {
                        put(&mut out, u, Place::Zone { seat, kind: ZoneKind::Spell, index: i as i32 })
                    }
                }
            }
            if now.field != was.field {
                if let Some(u) = now.field {
                    put(&mut out, u, Place::Zone { seat, kind: ZoneKind::Field, index: 0 })
                }
            }
            for k in PILES {
                let pile = now.pile(k);
                if !Rc::ptr_eq(pile, was.pile(k)) {
                    for (i, &u) in pile.iter().enumerate() {
                        put(&mut out, u, Place::Pile { seat, kind: k, at: Some(i as i32) })
                    }
                }
            }
        }
        for h in 0..held.len() {
            let host = &held.held[h];
            if Rc::ptr_eq(host, &held_before.held[h]) {
                continue;
            }
            for (i, &u) in host.under.iter().enumerate() {
                put(&mut out, u, Place::Under { host: host.uid, index: i as i32 })
            }
        }
        out
    }

    fn walked(&self) -> Vec<Option<Place>> {
        let held = &self.cards;
        let mut out: Vec<Option<Place>> = vec![None; held.len()];
        let put = |out: &mut Vec<Option<Place>>, uid: i32, place: Place| {
            let p = held.position(uid);
            if p >= 0 && out[p as usize].is_none() {
                out[p as usize] = Some(place)
            }
        };
        for (i, u) in self.emz.iter().enumerate() {
            if let Some(u) = *u {
                let p = held.position(u);
                if p >= 0 && out[p as usize].is_none() {
                    out[p as usize] = Some(Place::Zone { seat: held.held[p as usize].controller, kind: ZoneKind::Emz, index: i as i32 })
                }
            }
        }
        for (s, seat) in self.seats.iter().enumerate() {
            let s = s as i32;
            for (i, u) in seat.monsters.iter().enumerate() {
                if let Some(u) = *u {
                    put(&mut out, u, Place::Zone { seat: s, kind: ZoneKind::Monster, index: i as i32 })
                }
            }
            for (i, u) in seat.spells.iter().enumerate() {
                if let Some(u) = *u {
                    put(&mut out, u, Place::Zone { seat: s, kind: ZoneKind::Spell, index: i as i32 })
                }
            }
            if let Some(u) = seat.field {
                put(&mut out, u, Place::Zone { seat: s, kind: ZoneKind::Field, index: 0 })
            }
            for k in PILES {
                for (i, &u) in seat.pile(k).iter().enumerate() {
                    put(&mut out, u, Place::Pile { seat: s, kind: k, at: Some(i as i32) })
                }
            }
        }
        for host in held.held.iter() {
            for (i, &u) in host.under.iter().enumerate() {
                let p = held.position(u);
                if p >= 0 && out[p as usize].is_none() {
                    out[p as usize] = Some(Place::Under { host: host.uid, index: i as i32 })
                }
            }
        }
        out
    }

    /// [place_of] by walking the table: the EMZ, then each seat's zones and piles, then every card's materials.
    fn scan(&self, uid: i32, card: &CardInst) -> Option<Place> {
        for (i, u) in self.emz.iter().enumerate() {
            if *u == Some(uid) {
                return Some(Place::Zone { seat: card.controller, kind: ZoneKind::Emz, index: i as i32 });
            }
        }
        for (s, seat) in self.seats.iter().enumerate() {
            let s = s as i32;
            for (i, u) in seat.monsters.iter().enumerate() {
                if *u == Some(uid) {
                    return Some(Place::Zone { seat: s, kind: ZoneKind::Monster, index: i as i32 });
                }
            }
            for (i, u) in seat.spells.iter().enumerate() {
                if *u == Some(uid) {
                    return Some(Place::Zone { seat: s, kind: ZoneKind::Spell, index: i as i32 });
                }
            }
            if seat.field == Some(uid) {
                return Some(Place::Zone { seat: s, kind: ZoneKind::Field, index: 0 });
            }
            for k in PILES {
                if let Some(i) = seat.pile(k).iter().position(|&x| x == uid) {
                    return Some(Place::Pile { seat: s, kind: k, at: Some(i as i32) });
                }
            }
        }
        for host in self.cards.held.iter() {
            if let Some(i) = host.under.iter().position(|&x| x == uid) {
                return Some(Place::Under { host: host.uid, index: i as i32 });
            }
        }
        None
    }

    /// The uid in a single zone. EMZ ignores the seat.
    pub fn at(&self, seat: i32, kind: ZoneKind, index: i32) -> Option<i32> {
        let get = |v: &Vec<Option<i32>>| if index >= 0 { v.get(index as usize).copied().flatten() } else { None };
        match kind {
            ZoneKind::Emz => get(&self.emz),
            ZoneKind::Monster => get(&self.seats[seat as usize].monsters),
            ZoneKind::Spell => get(&self.seats[seat as usize].spells),
            ZoneKind::Field => self.seats[seat as usize].field,
        }
    }
}
