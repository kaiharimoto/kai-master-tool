//! `core/duel/DuelLog.kt`: how a duel began ([`DuelHeader`]), what happened ([`DuelEntry`]), the duel as a file
//! ([`DuelRecord`], [`DuelCodec`]) and as a fold over its log ([`DuelSetup`], [`DuelGame`]).
//!
//! A duel's file and a replay's are one shape, a [`DuelRecord`]. An action this build does not know, or cannot read,
//! is kept as [`DuelAction::Unknown`] and written back as it came (`LenientAction`).
//!
//! The tables Kotlin keeps along the logs it folded (`DuelCheckpoints`) and a replay's snapshots (`DuelTimeline`'s)
//! are caches of the fold that change no answer, so the fold is made here each time it is asked.
//!
//! Parity lanes: `duel-codec` (the file), `duel-log` (the fold).

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::json::{Element, Object};
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;
use crate::sync::sha256;

use super::Thrown;
use super::action::{self, DuelAction};
use super::effects::card_script::FxTag;
use super::ids::DuelIds;
use super::opening::Opening;
use super::provenance::Provenance;
use super::rules::{self, DuelRandom, Outcome};
use super::state::{CardInst, DuelState, SEAT_UIDS, START_LP, SeatState, ZONES, index_of};

kotlinx_class! {
    /// `SeatSetup`: a seat's deck as it was dealt, in its written order.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct SeatSetup {
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `main`.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// `extra`.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// `deckId`: the library deck it came from.
        "deckId" => pub deck_id: Option<String> = None,
        /// `deckName`.
        "deckName" => pub deck_name: String = String::new(),
    }
}

kotlinx_class! {
    /// `DuelHeader`: how a duel began, the seed every shuffle and coin comes from, and who went first; a fork's
    /// starting table in `start`.
    #[derive(Debug, Clone)]
    pub struct DuelHeader {
        /// `id`.
        "id" => pub id: String = String::new(),
        /// `seed`.
        "seed" => pub seed: i64 = 0,
        /// `seats`.
        "seats" => pub seats: Vec<SeatSetup> = vec![SeatSetup::default(), SeatSetup::default()],
        /// `first`.
        "first" => pub first: i32 = 0,
        /// `solo`.
        "solo" => pub solo: bool = false,
        /// `startLp`.
        "startLp" => pub start_lp: i32 = START_LP,
        /// `handSize`.
        "handSize" => pub hand_size: i32 = 5,
        /// `created`.
        "created" => pub created: i64 = 0,
        /// `openingRoll`: the duel opens with the dice.
        "openingRoll" => pub opening_roll: bool = false,
        /// `start`: a fork's starting table; none for a dealt duel.
        "start" => pub start: Option<DuelState> = None,
        /// Not Kotlin's: two people share the screen it was dealt at, so each sees with their own seat's eyes, whatever the setting
        /// says (LATER 107). An older app passes over it and plays by its own setting.
        "shared" => pub shared: bool = false,
    }
}

impl Default for DuelHeader {
    fn default() -> Self {
        Self {
            id: String::new(),
            seed: 0,
            seats: vec![SeatSetup::default(), SeatSetup::default()],
            first: 0,
            solo: false,
            start_lp: START_LP,
            hand_size: 5,
            created: 0,
            opening_roll: false,
            start: None,
            shared: false,
        }
    }
}

/// `LenientAction`: an action read as itself, or one it cannot read as [`DuelAction::Unknown`], written back as it came.
#[derive(Debug, Clone)]
pub struct LenientAction(pub DuelAction);

impl Typed for LenientAction {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        // Read as a tree first, as Kotlin's `decodeJsonElement` does: a key given twice once, its last value.
        let tree = kotlinx::as_tree(element)?;
        Ok(Self(kotlinx::from_tree::<DuelAction>(&tree, config).unwrap_or_else(|_| {
            DuelAction::Unknown(action::Unknown {
                raw: match tree {
                    Element::Object(object) => object,
                    _ => Object::default(),
                },
            })
        })))
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match &self.0 {
            DuelAction::Unknown(unknown) => unknown.raw.write(config),
            other => other.write(config),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self.0.same(&other.0)
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        DuelAction::samples(maker)
    }
}

kotlinx_class! {
    /// A log entry as it is written.
    #[derive(Debug, Clone)]
    struct EntryDoc {
        "i" => i: i32,
        "at" => at: i64 = 0,
        "seat" => seat: Option<i32> = None,
        "group" => group: i32 = 0,
        "action" => action: LenientAction,
        "by" => by: Option<Provenance> = None,
        "fx" => fx: Option<FxTag> = None,
    }
}

/// `DuelEntry`: `action` by `seat` (none: the table itself) at `at` ms; entries that share a `group` were one gesture,
/// and undo takes back a group at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct DuelEntry {
    /// `i`.
    pub i: i32,
    /// `at`.
    pub at: i64,
    /// `seat`.
    pub seat: Option<i32>,
    /// `group`.
    pub group: i32,
    /// `action`.
    pub action: DuelAction,
    /// `by`: who made it, stamped on commit.
    pub by: Option<Provenance>,
    /// `fx`: the engine's tag, on entries the engine made.
    pub fx: Option<FxTag>,
}

impl DuelEntry {
    fn doc(&self) -> EntryDoc {
        EntryDoc {
            i: self.i,
            at: self.at,
            seat: self.seat,
            group: self.group,
            action: LenientAction(self.action.clone()),
            by: self.by.clone(),
            fx: self.fx.clone(),
        }
    }
}

impl Typed for DuelEntry {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let d = EntryDoc::read(element, config)?;
        Ok(Self { i: d.i, at: d.at, seat: d.seat, group: d.group, action: d.action.0, by: d.by, fx: d.fx })
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        self.doc().write(config)
    }

    fn same(&self, other: &Self) -> bool {
        self.doc().same(&other.doc())
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        EntryDoc::samples(maker)
    }
}

kotlinx_class! {
    /// `DuelRecord`: a duel as written to a file, a replay's too.
    #[derive(Debug, Clone)]
    pub struct DuelRecord {
        /// `header`.
        "header" => pub header: DuelHeader = DuelHeader::default(),
        /// `entries`.
        "entries" => pub entries: Vec<DuelEntry> = Vec::new(),
        /// `cursor`: how many entries are in play; the rest is undone, kept for redo.
        "cursor" => pub cursor: i32 = index_of(entries.len()),
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `version`.
        "version" => pub version: i32 = DuelRecord::VERSION,
        /// `parent`: the replay a what-if was played on from.
        "parent" => pub parent: Option<String> = None,
        /// `parentAt`: and from where.
        "parentAt" => pub parent_at: Option<i32> = None,
        /// `saved`: when it was saved as a replay, in ms.
        "saved" => pub saved: i64 = 0,
    }
}

impl Default for DuelRecord {
    fn default() -> Self {
        Self {
            header: DuelHeader::default(),
            entries: Vec::new(),
            cursor: 0,
            name: String::new(),
            version: Self::VERSION,
            parent: None,
            parent_at: None,
            saved: 0,
        }
    }
}

impl DuelRecord {
    /// `VERSION`.
    pub const VERSION: i32 = 1;
}

/// `DuelCodec`: how a duel, a replay and the engine's trace are read and written.
pub struct DuelCodec;

impl DuelCodec {
    /// `DuelCodec.json`: unknown keys skipped, words unquoted read, a null or an unknown name read as the default,
    /// defaults left out, a sealed class's kind under `"t"`.
    pub const JSON: Config = Config {
        ignore_unknown_keys: true,
        encode_defaults: false,
        explicit_nulls: true,
        is_lenient: true,
        coerce_input_values: true,
        pretty_print: false,
        class_discriminator: "t",
        special_floats: false,
        tree: false,
    };

    /// `encode(record)`.
    ///
    /// # Errors
    ///
    /// A number in it that is not finite, which kotlinx refuses to write.
    pub fn encode(record: &DuelRecord) -> Result<String, Failure> {
        kotlinx::encode(record, &Self::JSON)
    }

    /// `print(record)`: a short print of a duel's steps, the same for the same steps on every device: another when one was cut,
    /// moved or put in.
    #[must_use]
    pub fn print(record: &DuelRecord) -> String {
        let steps = kotlinx::encode(&record.entries, &Self::JSON);
        steps.map(|steps| sha256::hex_text(&steps).chars().take(16).collect()).unwrap_or_default()
    }

    /// `decode(text)`: none when the text is not a duel at all.
    #[must_use]
    pub fn decode(text: &str) -> Option<DuelRecord> {
        kotlinx::decode(text, &Self::JSON).ok()
    }
}

/// `DuelSetup`: the deal, and the duel as a fold over its log.
pub struct DuelSetup;

impl DuelSetup {
    /// `initial(h)`: the decks laid out in their written order, or a fork's starting table.
    #[must_use]
    pub fn initial(h: &DuelHeader) -> DuelState {
        if let Some(start) = h.start.as_ref().filter(|start| Self::sound(start)) {
            return start.clone();
        }
        let mut cards: Vec<(i32, CardInst)> = Vec::new();
        let mut seats = Vec::with_capacity(2);
        for s in 0..2 {
            let setup = h.seats.get(usize::try_from(s).expect("0 or 1")).cloned().unwrap_or_default();
            let mut uid = s * SEAT_UIDS + 1;
            let mut lay = |code: i32, extra_deck: bool| {
                let u = uid;
                uid = uid.wrapping_add(1);
                cards.push((u, CardInst { extra_deck, ..CardInst::new(u, code, s) }));
                u
            };
            let deck: Vec<i32> = setup.main.iter().map(|c| lay(*c, false)).collect();
            let extra: Vec<i32> = setup.extra.iter().map(|c| lay(*c, true)).collect();
            seats.push(Rc::new(SeatState {
                name: setup.name,
                lp: h.start_lp,
                deck: Rc::new(deck),
                extra: Rc::new(extra),
                ..SeatState::default()
            }));
        }
        DuelState {
            cards: Rc::new(super::card_map::Cards::plain(cards)),
            seats: Rc::new(seats),
            active: h.first,
            solo: h.solo,
            opening: if h.opening_roll && !h.solo { Some(Opening::default()) } else { None },
            ..DuelState::default()
        }
    }

    /// `sound(s)`: whether the rules could have made a table read from a file: two seats with their zones, every card its own
    /// number's and a seat's, in one place at most, no material with materials of its own. A duel does not begin from any
    /// other: its moves would throw where the rules only refuse.
    fn sound(s: &DuelState) -> bool {
        /// Numbers a starting table may have come to: well past [`super::ids::LAST`], and a duel's worth short of the most.
        const ROOM: i32 = 2_000_000_000;
        let seat = |i: i32| (0..=1).contains(&i);
        let zones = |list: &[Option<i32>]| list.len() == ZONES;
        if s.seats.len() != 2 || s.emz.len() != 2 || !seat(s.active) || s.next_uid > ROOM || s.last_lock > ROOM {
            return false;
        }
        if s.seats.iter().any(|x| !zones(&x.monsters) || !zones(&x.spells)) || s.locks.iter().any(|l| l.id > ROOM) {
            return false;
        }
        if s.cards
            .uids()
            .iter()
            .zip(s.cards.values())
            .any(|(uid, c)| c.uid != *uid || !seat(c.owner) || !seat(c.controller))
        {
            return false;
        }
        let mut placed = std::collections::HashSet::new();
        let mut stands = |uid: i32| s.cards.contains(uid) && placed.insert(uid);
        let on_table = s.emz.iter().flatten().all(|u| stands(*u))
            && s.seats.iter().all(|x| {
                let zones = x.monsters.iter().chain(x.spells.iter()).chain([&x.field]).flatten();
                let piles = [&x.hand, &x.deck, &x.extra, &x.gy, &x.banished].into_iter().flat_map(|pile| pile.iter());
                zones.chain(piles).all(|u| stands(*u))
            });
        on_table
            && s.cards
                .values()
                .flat_map(|host| &host.under)
                .all(|u| stands(*u) && s.card(*u).is_some_and(|c| c.under.is_empty()))
    }

    /// `opening(h)`: what every duel's log begins with, each deck shuffled and the opening hands drawn.
    #[must_use]
    pub fn opening(h: &DuelHeader) -> Vec<DuelAction> {
        let mut out = Vec::new();
        for s in 0..2_i32 {
            let Some(setup) = h.seats.get(usize::try_from(s).expect("0 or 1")) else { continue };
            if setup.main.is_empty() || (h.solo && s == 1) {
                continue;
            }
            out.push(DuelAction::Shuffle(action::Shuffle { seat: s, pile: super::state::PileKind::Deck, salt: 0 }));
            out.push(DuelAction::Draw(action::Draw { seat: s, n: h.hand_size.min(index_of(setup.main.len())) }));
        }
        out
    }

    /// `fold(h, entries, from)`: the entries folded onto `from`, each the table refuses skipped and named.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn fold(entries: &[DuelEntry], from: Rc<DuelState>) -> Result<(Rc<DuelState>, Vec<i32>), Thrown> {
        let mut s = from;
        let mut refused = Vec::new();
        for e in entries {
            match rules::apply(&s, &e.action, e.seat)? {
                Outcome::Ok(next) => s = next,
                Outcome::Refused(_) => {
                    if !refused.contains(&e.i) {
                        refused.push(e.i);
                    }
                }
            }
        }
        Ok((s, refused))
    }

    /// `fold(h, entries)`: from the deal.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn fold_dealt(h: &DuelHeader, entries: &[DuelEntry]) -> Result<(Rc<DuelState>, Vec<i32>), Thrown> {
        Self::fold(entries, Rc::new(Self::initial(h)))
    }
}

/// `DuelGame.Result`: the game after an act, and why it was refused if it was.
#[derive(Debug, Clone)]
pub struct Acted {
    /// `game`.
    pub game: DuelGame,
    /// `problem`.
    pub problem: Option<String>,
}

/// `DuelGame`: a duel in play: the log, how much of it is in play, and the table it folds to. Every act, undo and redo
/// is a new game.
#[derive(Debug, Clone)]
pub struct DuelGame {
    /// `header`.
    pub header: DuelHeader,
    /// `entries`.
    pub entries: Vec<DuelEntry>,
    /// `cursor`.
    pub cursor: usize,
    /// `state`.
    pub state: Rc<DuelState>,
    /// `floor`: undo never goes behind the deal.
    pub floor: usize,
}

impl DuelGame {
    /// `canUndo`.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.cursor > self.floor
    }

    /// `canRedo`.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.cursor < self.entries.len()
    }

    /// `played`: the entries in play.
    #[must_use]
    pub fn played(&self) -> &[DuelEntry] {
        &self.entries[..self.cursor]
    }

    /// `goesOnFrom(was)`: whether this is `was` with nothing but words said since: whatever was asked of that table holds of
    /// this one.
    #[must_use]
    pub fn goes_on_from(&self, was: &DuelGame) -> bool {
        let last = |g: &DuelGame| was.cursor.checked_sub(1).and_then(|i| g.entries.get(i).cloned());
        self.header.id == was.header.id
            && last(self) == last(was)
            && self.entries.get(was.cursor..self.cursor).is_some_and(|since| since.iter().all(|e| e.action.social()))
    }

    /// `act(actions, seat, at, join, by, fx)`: one group by `seat`, all or nothing; chance and ids stamped, who moved
    /// sealed. Anything undone is dropped.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn act(
        &self,
        actions: &[DuelAction],
        seat: Option<i32>,
        at: i64,
        join: bool,
        by: Option<&Provenance>,
        fx: &[Option<FxTag>],
    ) -> Result<Acted, Thrown> {
        if actions.is_empty() {
            return Ok(Acted { game: self.clone(), problem: None });
        }
        // One gesture made in steps: the last group grows, never one behind the deal.
        let last = self.cursor.checked_sub(1).and_then(|k| self.entries.get(k));
        let group = match last {
            Some(l) if join && self.cursor > self.floor => l.group,
            _ => last.map_or(-1, |l| l.group).wrapping_add(1),
        };
        // Chance from the dice of the roll it is, not of the entry.
        let mut roll = index_of(self.played().iter().filter(|e| DuelRandom::rolls(&e.action)).count());
        let rolled: Vec<DuelAction> = actions
            .iter()
            .map(|a| {
                if DuelRandom::rolls(a) {
                    let stamped = DuelRandom::stamp(a, &mut DuelRandom::for_roll(self.header.seed, roll));
                    roll = roll.wrapping_add(1);
                    stamped
                } else {
                    a.clone()
                }
            })
            .collect();
        // A token's uid and a lock's id written in too.
        let stamped = DuelIds::stamp(&self.state, &rolled, DuelIds::next(&self.state, self.played()))?;
        let next = match rules::apply_all(&self.state, &stamped, seat)? {
            Ok(next) => next,
            Err(problem) => return Ok(Acted { game: self.clone(), problem: Some(problem) }),
        };
        // Who moved, stamped as the dice are.
        let sealed = Provenance::seal(by, &self.state, &self.header, self.played())?;
        let added = stamped.into_iter().enumerate().map(|(k, a)| DuelEntry {
            i: index_of(self.cursor + k),
            at,
            seat,
            group,
            action: a,
            by: sealed.clone(),
            fx: fx.get(k).cloned().flatten(),
        });
        let mut entries = self.played().to_vec();
        entries.extend(added);
        let cursor = entries.len();
        Ok(Acted { game: Self { entries, cursor, state: next, ..self.clone() }, problem: None })
    }

    /// `undo()`: the last group taken back.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn undo(&self) -> Result<Self, Thrown> {
        if !self.can_undo() {
            return Ok(self.clone());
        }
        let to = self.group_start(self.cursor);
        Ok(Self { cursor: to, state: self.state_at(to)?, ..self.clone() })
    }

    /// `redo()`: the next group put back.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn redo(&self) -> Result<Self, Thrown> {
        if !self.can_redo() {
            return Ok(self.clone());
        }
        let group = self.entries[self.cursor].group;
        let mut to = self.cursor + 1;
        while to < self.entries.len() && self.entries[to].group == group {
            to += 1;
        }
        let (state, _) = DuelSetup::fold(&self.entries[self.cursor..to], self.state.clone())?;
        Ok(Self { cursor: to, state, ..self.clone() })
    }

    /// `lastMove`: the newest entry in play that is a move and not talk: whose move a take-back would take.
    #[must_use]
    pub fn last_move(&self) -> Option<&DuelEntry> {
        self.entries.get(self.floor..self.cursor)?.iter().rev().find(|e| !Self::is_talk(&e.action))
    }

    /// `takenBack(seat)`: a seat's last move taken back, and the other player's Respond or Pass to it with it; none when the last
    /// move is not theirs. An answer to a window moves nothing on the table, and a move it was given to could never be taken back.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn taken_back(&self, seat: i32) -> Result<Option<Self>, Thrown> {
        let mut game = self.clone();
        loop {
            let Some(last) = game.last_move() else { return Ok(None) };
            if last.seat == Some(seat) {
                return game.undo_move().map(Some);
            }
            if !matches!(last.action, DuelAction::Answer(_)) {
                return Ok(None);
            }
            game = game.undo_move()?;
        }
    }

    /// `sharedWith(other)`: how much of this log and another's is one: past it, whoever was sent the other's is sent this
    /// one's lines again.
    #[must_use]
    pub fn shared_with(&self, other: &Self) -> usize {
        self.played().iter().zip(other.played()).take_while(|(a, b)| a == b).count()
    }

    /// `canUndoMove`: some table move is in play to take back; talk alone is not one.
    #[must_use]
    pub fn can_undo_move(&self) -> bool {
        (self.floor..self.cursor).any(|k| !Self::is_talk(&self.entries[k].action))
    }

    /// `begun(from)`: whether a player has played it, from entry `from` on (a what-if's first of its own): more than its
    /// deal, the roll for who goes first, a turn's opening and talk.
    #[must_use]
    pub fn begun(&self, from: usize) -> bool {
        (self.floor.max(from)..self.cursor).any(|k| match &self.entries[k].action {
            DuelAction::OpeningRoll(_) | DuelAction::GoFirst(_) | DuelAction::Draw(_) => false,
            DuelAction::Phase(p) => !matches!(p.phase, DuelPhase::Standby | DuelPhase::Main1),
            action => !Self::is_talk(action),
        })
    }

    /// `undoMove()`: undo that steps over talk; the talk made after the move stays, now just before it.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn undo_move(&self) -> Result<Self, Thrown> {
        let mut end = self.cursor;
        while end > self.floor {
            let start = self.group_start(end);
            if (start..end).any(|k| !Self::is_talk(&self.entries[k].action)) {
                if end == self.cursor {
                    return self.undo();
                }
                let talk = &self.entries[end..self.cursor];
                let moved = &self.entries[start..end];
                // The same run of group numbers in the new order, so groups stay distinct and rising.
                let mut next = moved[0].group;
                let mut was: Option<i32> = None;
                let reordered: Vec<DuelEntry> = talk
                    .iter()
                    .chain(moved)
                    .enumerate()
                    .map(|(k, e)| {
                        if was.is_some() && Some(e.group) != was {
                            next = next.wrapping_add(1);
                        }
                        was = Some(e.group);
                        DuelEntry { i: index_of(start + k), group: next, ..e.clone() }
                    })
                    .collect();
                let mut entries = self.entries[..start].to_vec();
                entries.extend(reordered);
                entries.extend_from_slice(&self.entries[self.cursor..]);
                let to = start + talk.len();
                let state = state_at(&self.header, &entries, to)?;
                return Ok(Self { entries, cursor: to, state, ..self.clone() });
            }
            end = start;
        }
        Ok(self.clone())
    }

    /// `redoMove()`: groups put back until one that moves something on the table is.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn redo_move(&self) -> Result<Self, Thrown> {
        let mut g = self.clone();
        while g.can_redo() {
            let from = g.cursor;
            g = g.redo()?;
            if (from..g.cursor).any(|k| !Self::is_talk(&g.entries[k].action)) {
                break;
            }
        }
        Ok(g)
    }

    /// `groupStart(end)`: where the group that ends just before entry `end` begins, never behind the deal.
    fn group_start(&self, end: usize) -> usize {
        let group = self.entries[end - 1].group;
        let mut to = end - 1;
        while to > self.floor && self.entries[to - 1].group == group {
            to -= 1;
        }
        to
    }

    /// `stateAt(n)`: the table after the first `n` entries.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn state_at(&self, n: usize) -> Result<Rc<DuelState>, Thrown> {
        state_at(&self.header, &self.entries, n)
    }

    /// `record(name, parent, parentAt, saved)`.
    #[must_use]
    pub fn record(&self, name: &str, parent: Option<&str>, parent_at: Option<i32>, saved: i64) -> DuelRecord {
        DuelRecord {
            header: self.header.clone(),
            entries: self.entries.clone(),
            cursor: index_of(self.cursor),
            name: name.to_string(),
            version: DuelRecord::VERSION,
            parent: parent.map(str::to_string),
            parent_at,
            saved,
        }
    }

    /// `isTalk(a)`: said at the table and changing nothing on it. An ask, the answer to one and a lock are moves.
    #[must_use]
    pub fn is_talk(a: &DuelAction) -> bool {
        matches!(
            a,
            DuelAction::Chat(_)
                | DuelAction::Ping(_)
                | DuelAction::Thinking(_)
                | DuelAction::Note(_)
                | DuelAction::Unknown(_)
        )
    }

    /// `start(header, at)`: a new duel, dealt; the opening shuffles and draws its first entries, behind undo's reach.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn start(header: &DuelHeader, at: i64) -> Result<Self, Thrown> {
        let base = Self {
            header: header.clone(),
            entries: Vec::new(),
            cursor: 0,
            state: Rc::new(DuelSetup::initial(header)),
            floor: 0,
        };
        let dealt = base.act(&DuelSetup::opening(header), None, at, false, None, &[])?.game;
        Ok(Self { floor: dealt.cursor, ..dealt })
    }

    /// `of(record)`: a duel read back from its file, folded to where it was.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn of(record: &DuelRecord) -> Result<Self, Thrown> {
        let entries: Vec<DuelEntry> =
            record.entries.iter().enumerate().map(|(i, e)| DuelEntry { i: index_of(i), ..e.clone() }).collect();
        let cursor = usize::try_from(record.cursor.max(0)).expect("not below 0").min(entries.len());
        let floor = entries.iter().position(|e| e.seat.is_some()).unwrap_or(cursor).min(cursor);
        let state = state_at(&record.header, &entries, cursor)?;
        Ok(Self { header: record.header.clone(), entries, cursor, state, floor })
    }
}

/// `DuelCheckpoints.stateAt(header, entries, n)`: the fold of the first `n` entries on the header's deal.
fn state_at(header: &DuelHeader, entries: &[DuelEntry], n: usize) -> Result<Rc<DuelState>, Thrown> {
    Ok(DuelSetup::fold_dealt(header, &entries[..n.min(entries.len())])?.0)
}

/// `DuelTimeline`: a long log scrubbed back and forth, the table at any entry.
pub struct DuelTimeline {
    header: DuelHeader,
    entries: Vec<DuelEntry>,
}

impl DuelTimeline {
    /// `DuelTimeline(header, entries)`.
    #[must_use]
    pub fn new(header: DuelHeader, entries: Vec<DuelEntry>) -> Self {
        Self { header, entries }
    }

    /// `at(n)`: the table after the first `n` entries, and which of them were refused.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn at(&self, n: i32) -> Result<(Rc<DuelState>, Vec<i32>), Thrown> {
        let target = usize::try_from(n.max(0)).expect("not below 0").min(self.entries.len());
        DuelSetup::fold_dealt(&self.header, &self.entries[..target])
    }
}
