//! `core/duel/replay/DbConvert.kt`: a `DuelingBook` replay turned into our own duel log, a game at a time: each of its
//! cards one of ours for the whole game, each play the moves that put the table where it was, and a play the table
//! cannot hold kept as a note in its own words. What a replay never shows stays unknown: a card with no face.
//!
//! Parity lane: `replay-convert`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::ai::course::db_replay::{content, is_error, objects, or, root, string};
use crate::ai::course::starts_ignoring_case;
use crate::ai::double_to_long;
use crate::board::board_card::{CardPosition, DuelPhase};
use crate::json::{Element, Object};
use crate::kotlin::{self, regex::Regex};

use super::super::Thrown;
use super::super::action::{self, DuelAction, Pile, Place, Zone};
use super::super::log::{DuelEntry, DuelHeader, DuelRecord, DuelSetup, SeatSetup};
use super::super::rules::{self, Outcome};
use super::super::state::{DuelState, PileKind, SEAT_UIDS, TOKEN_UIDS, ZoneKind, index_of};

/// `DbConvert.Game`: one game of the replay, as our log.
#[derive(Debug, Clone)]
pub struct Game {
    /// Its number, from 1.
    pub n: i32,
    /// The log.
    pub record: DuelRecord,
    /// Plays drawn on the table.
    pub moves: i32,
    /// Plays kept in words.
    pub notes: i32,
    /// Cards never shown.
    pub unseen: usize,
    /// How long the log was before each of the game's plays, by the play's place in the document.
    pub before: Vec<(i32, usize)>,
    /// Each card's face as the record showed it somewhere in the game, by our uid.
    pub names: Vec<(i32, String)>,
    /// The cards dealt into a hand because the record shows them played from one before any draw of theirs.
    pub from_hand: Vec<i32>,
    /// The document carried `DuelingBook`'s card numbers, so every card of both decks was dealt.
    pub numbered: bool,
}

/// `DbConvert.Result`.
#[derive(Debug, Clone)]
pub struct Converted {
    /// The players.
    pub players: Vec<String>,
    /// The games.
    pub games: Vec<Game>,
}

/// Where a card was before the game's first move of it, as far as that move tells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Deck,
    Hand,
    Either,
}

/// What a play is, for the converter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Talk,
    Noise,
    Table,
}

/// `DuelingBook`'s numbers for one player's cards in a game.
struct Range {
    start: Option<i32>,
    main: i32,
    extra: i32,
}

/// The value kept under a key, in the order first put.
fn found<V>(list: &[(i32, V)], key: i32) -> Option<&V> {
    list.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

/// `getOrPut`.
fn put_new<V>(list: &mut Vec<(i32, V)>, key: i32, value: V) {
    if found(list, key).is_none() {
        list.push((key, value));
    }
}

/// `DuelingBook`'s card numbers as ours: the kth card of a player's numbers is our kth, or, with no numbers, each card
/// the next of its player's as it first appears.
struct Ids {
    ranges: Vec<Range>,
    seen: Vec<(i32, i32)>,
    next: [i32; 2],
    tokens: Vec<(i32, i32)>,
}

impl Ids {
    fn numbered(&self) -> bool {
        self.ranges.iter().all(|r| r.start.is_some())
    }

    /// The seat whose card `id` is, and its place among that seat's cards.
    fn place(&self, id: i32) -> Option<(usize, i32)> {
        self.ranges.iter().enumerate().find_map(|(s, r)| {
            let start = r.start?;
            (id >= start && id < start.wrapping_add(r.main).wrapping_add(r.extra)).then(|| (s, id - start))
        })
    }

    fn extra(&self, id: i32) -> bool {
        self.place(id).is_some_and(|(s, k)| k >= self.ranges[s].main)
    }

    /// Ours for `id`; `actor` stands in for its owner when the document has no numbers.
    fn uid(&mut self, id: i32, actor: Option<usize>) -> Option<i32> {
        if let Some(token) = found(&self.tokens, id) {
            return Some(*token);
        }
        if self.numbered() {
            let (s, k) = self.place(id)?;
            return Some(1 + index_of(s) * SEAT_UIDS + k);
        }
        if let Some(uid) = found(&self.seen, id) {
            return Some(*uid);
        }
        let s = actor?;
        if self.next[s] >= SEAT_UIDS - 1 {
            return None;
        }
        let uid = 1 + index_of(s) * SEAT_UIDS + self.next[s];
        self.next[s] += 1;
        self.seen.push((id, uid));
        Some(uid)
    }

    fn token(&mut self, id: i32) -> i32 {
        let next = TOKEN_UIDS + index_of(self.tokens.len());
        put_new(&mut self.tokens, id, next);
        found(&self.tokens, id).copied().unwrap_or(next)
    }
}

/// `(o[key] as? JsonPrimitive)?.contentOrNull` as a whole number, a decimal cut to one.
fn int(o: &Object, key: &str) -> Option<i32> {
    let text = kotlin::trim(content(o, key)?);
    kotlin::to_int_or_null(text).or_else(|| {
        let x = double_to_long(kotlin::to_double_or_null(text)?);
        Some(i32::try_from(x).unwrap_or(if x > 0 { i32::MAX } else { i32::MIN }))
    })
}

/// `booleanOrNull`.
fn boolean(text: &str) -> Option<bool> {
    if kotlin::equals_ignore_case(text, "true") {
        Some(true)
    } else if kotlin::equals_ignore_case(text, "false") {
        Some(false)
    } else {
        None
    }
}

fn named<'a>(o: &'a Object, key: &str) -> Option<&'a Object> {
    o.get(key).and_then(Element::as_object)
}

/// `DbConvert.convert(raw, title, codeOf)`: the document as one [`Game`] a game; none when it is not a replay. `code_of`
/// gives a card's passcode from its name.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn convert(raw: &str, title: &str, code_of: &dyn Fn(&str) -> Option<i32>) -> Result<Option<Converted>, Thrown> {
    let Some(root) = root(raw).filter(|r| !is_error(r)) else { return Ok(None) };
    let players: Vec<String> = ["player1", "player2"]
        .iter()
        .map(|k| named(&root, k).map_or("", |p| string(p, "username")).to_string())
        .collect();
    if players.iter().all(|p| kotlin::is_blank(p)) {
        return Ok(None);
    }
    // The games, each from the deck numbers it was dealt with to the next. A play keeps its place in the document.
    let mut segments: Vec<(&Object, Vec<(i32, &Object)>)> = Vec::new();
    let mut deal = &root;
    let mut current = Vec::new();
    for (i, p) in (0..).zip(objects(root.get("plays"))) {
        if NEW_GAME.contains(&kotlin::lowercase(string(p, "play")).as_str()) {
            segments.push((deal, std::mem::take(&mut current)));
            if named(p, "player1").is_some_and(|one| one.get("start").is_some()) {
                deal = p;
            }
            continue;
        }
        current.push((i, p));
    }
    segments.push((deal, current));
    segments.retain(|(_, plays)| plays.iter().any(|(_, p)| kind_of(string(p, "play")) == Kind::Table));
    if segments.is_empty() {
        return Ok(None);
    }
    let games = (1..)
        .zip(&segments)
        .map(|(n, (deal, plays))| game(n, deal, plays, &players, title, code_of))
        .collect::<Result<_, _>>()?;
    Ok(Some(Converted { players: players.into_iter().filter(|p| !kotlin::is_blank(p)).collect(), games }))
}

/// What the record tells of each card before the deal: its face, its number, and where it was first moved from.
#[derive(Default)]
struct Told {
    names: Vec<(i32, String)>,
    serials: Vec<(i32, i32)>,
    origins: Vec<(i32, Origin)>,
}

fn told(plays: &[(i32, &Object)], ids: &mut Ids, seat: &dyn Fn(&Object) -> Option<usize>) -> Told {
    let mut out = Told::default();
    for (_, p) in plays {
        let actor = seat(p);
        let key = kotlin::lowercase(string(p, "play"));
        if kind_of(&key) != Kind::Table {
            continue;
        }
        // A token is numbered apart from the decks, before anything else asks after its number.
        if key == "summon token" {
            if let Some(id) = int(p, "id") {
                ids.token(id);
            }
            continue;
        }
        if key == "remove token" {
            continue;
        }
        let moved = int(p, "id").or_else(|| int(p, "start_id"));
        let uid = moved.and_then(|id| ids.uid(id, actor));
        if let (Some(c), Some(uid)) = (named(p, "card"), uid) {
            let name = string(c, "name");
            if !kotlin::is_blank(name) {
                put_new(&mut out.names, uid, name.to_string());
            }
            if let Some(serial) = int(c, "serial_number").filter(|s| *s > 0) {
                put_new(&mut out.serials, uid, serial);
            }
        }
        if let Some(uid) = uid {
            put_new(&mut out.origins, uid, origin(&key, &said(p)));
        }
        for k in ["end_id", "attacking_id", "attacked_id"] {
            if let Some(uid) = int(p, k).and_then(|id| ids.uid(id, actor)) {
                put_new(&mut out.origins, uid, Origin::Either);
            }
        }
    }
    out
}

/// The log being written: the table, the gesture and what was counted.
struct Writing {
    state: Rc<DuelState>,
    entries: Vec<DuelEntry>,
    group: i32,
    moves: i32,
    notes: i32,
}

impl Writing {
    fn push(&mut self, at: i64, seat: Option<i32>, action: DuelAction) {
        let i = index_of(self.entries.len());
        self.entries.push(DuelEntry { i, at, seat, group: self.group, action, by: None, fx: None });
    }

    fn note(&mut self, at: i64, seat: Option<i32>, text: String) {
        self.notes += 1;
        self.push(at, seat, DuelAction::Note(action::Note { text, seat }));
    }
}

fn game(
    n: i32,
    deal: &Object,
    plays: &[(i32, &Object)],
    players: &[String],
    title: &str,
    code_of: &dyn Fn(&str) -> Option<i32>,
) -> Result<Game, Thrown> {
    // The document's player1 is seat 0, whatever a later game's own order says.
    let ranges = (0..2)
        .map(|s| {
            let dealt: Vec<&Object> = ["player1", "player2"].iter().filter_map(|k| named(deal, k)).collect();
            let obj = dealt
                .into_iter()
                .find(|o| string(o, "username") == players[s])
                .or_else(|| named(deal, if s == 0 { "player1" } else { "player2" }));
            let number = |key: &str| obj.and_then(|o| int(o, key));
            let (main, extra) = (number("main_total").unwrap_or(0), number("extra_total").unwrap_or(0));
            // More cards than a seat has numbers for, or fewer than none, is no deck: each card is numbered as it first appears.
            let whole = main >= 0 && extra >= 0 && i64::from(main) + i64::from(extra) < i64::from(SEAT_UIDS);
            Range { start: number("start").filter(|_| whole), main, extra }
        })
        .collect();
    let mut ids = Ids { ranges, seen: Vec::new(), next: [0, 0], tokens: Vec::new() };
    let seat = |p: &Object| {
        let who = string(p, "username");
        players.iter().position(|name| name == who).filter(|_| !kotlin::is_blank(who))
    };
    let told = told(plays, &mut ids, &seat);
    let numbered = ids.numbered();
    let code = |uid: i32| {
        let by_name = found(&told.names, uid).and_then(|name| code_of(name));
        by_name.or_else(|| found(&told.serials, uid).copied()).unwrap_or(0)
    };
    let seats = (0..2)
        .map(|s| {
            let r = &ids.ranges[s];
            let total = if numbered { r.main.wrapping_add(r.extra) } else { ids.next[s] };
            let main = usize::try_from(if numbered { r.main } else { total }).unwrap_or(0);
            let codes: Vec<i32> = (0..total).map(|k| code(1 + index_of(s) * SEAT_UIDS + k)).collect();
            let cut = main.min(codes.len());
            Ok(SeatSetup {
                name: players[s].clone(),
                main: codes[..cut].to_vec(),
                extra: codes[cut..].to_vec(),
                ..SeatSetup::default()
            })
        })
        .collect::<Result<_, _>>()?;
    let starts = plays.iter().find(|(_, p)| kotlin::equals_ignore_case(string(p, "play"), "Start turn"));
    let acts = || plays.iter().find(|(_, p)| kind_of(&kotlin::lowercase(string(p, "play"))) == Kind::Table);
    let first = starts.and_then(|(_, p)| seat(p)).or_else(|| acts().and_then(|(_, p)| seat(p))).unwrap_or(0);
    let header = DuelHeader {
        id: format!("db-{n}"),
        seats,
        first: index_of(first),
        hand_size: index_of(HAND),
        ..DuelHeader::default()
    };

    let mut w =
        Writing { state: Rc::new(DuelSetup::initial(&header)), entries: Vec::new(), group: 0, moves: 0, notes: 0 };
    let (from_hand, unseen) = open_hands(&mut w, &told.origins)?;
    let mut before = Vec::new();
    let mut started = false;
    for (place, p) in plays {
        before.push((*place, w.entries.len()));
        play(&mut w, p, seat(p), &mut ids, &mut started)?;
    }
    let shown: Vec<&str> = players.iter().map(String::as_str).filter(|p| !kotlin::is_blank(p)).collect();
    let name = format!("{} · game {n}", or(title, &shown.join(" vs ")));
    let cursor = index_of(w.entries.len());
    let record = DuelRecord {
        header,
        entries: w.entries,
        cursor,
        name,
        version: DuelRecord::VERSION,
        parent: None,
        parent_at: None,
        saved: 0,
    };
    Ok(Game { n, record, moves: w.moves, notes: w.notes, unseen, before, names: told.names, from_hand, numbered })
}

/// The deal: each opening hand is what was played from it before any draw, filled out with cards never shown. Answers
/// the cards the record is sure of, and how many it never shows.
fn open_hands(w: &mut Writing, origins: &[(i32, Origin)]) -> Result<(Vec<i32>, usize), Thrown> {
    let mut from_hand = Vec::new();
    let mut unseen = 0;
    for s in 0..2 {
        let deck: Vec<i32> = w.state.seat(s)?.deck.to_vec();
        let first_from = |origin: Origin| {
            origins.iter().filter(move |(_, o)| *o == origin).map(|(u, _)| *u).filter(|u| deck.contains(u))
        };
        let never: Vec<i32> = deck.iter().copied().filter(|u| found(origins, *u).is_none()).collect();
        unseen += never.len();
        let sure: Vec<i32> = first_from(Origin::Hand).collect();
        let hand: Vec<i32> = sure.iter().copied().chain(first_from(Origin::Either)).chain(never).take(HAND).collect();
        from_hand.extend(hand.iter().copied().filter(|u| sure.contains(u)));
        for u in hand {
            let a = DuelAction::Move(action::Move {
                uid: u,
                to: Place::pile(s, PileKind::Hand, None),
                pos: None,
                how: Some("deal".into()),
                over: false,
            });
            if let Outcome::Ok(next) = rules::apply(&w.state, &a, None)? {
                w.state = next;
                w.push(0, None, a);
            }
        }
    }
    Ok((from_hand, unseen))
}

/// One play of the document, a gesture of ours.
fn play(w: &mut Writing, p: &Object, actor: Option<usize>, ids: &mut Ids, started: &mut bool) -> Result<(), Thrown> {
    let key = kotlin::lowercase(string(p, "play"));
    let kind = kind_of(&key);
    if kind == Kind::Noise {
        return Ok(());
    }
    let seat = actor.map(index_of);
    let seconds = content(p, "seconds").and_then(kotlin::to_double_or_null).unwrap_or(0.0);
    let at = if seconds > 0.0 { double_to_long(seconds * 1000.0) } else { 0 };
    if kind == Kind::Talk {
        let text = kotlin::trim(or(or(string(p, "message"), string(p, "text")), string(p, "msg")));
        if text.is_empty() {
            return Ok(());
        }
        w.group += 1;
        let action = match seat {
            Some(seat) if key == "duel message" => DuelAction::Chat(action::Chat { seat, text: text.to_string() }),
            _ => DuelAction::Note(action::Note {
                text: format!("{}: {text}", or(string(p, "username"), "A watcher")),
                seat: None,
            }),
        };
        w.push(at, seat, action);
        return Ok(());
    }
    let state = Rc::clone(&w.state);
    let drawn = match actor {
        Some(actor) => Drawing { p, actor, seat: index_of(actor), s: &state, ids }.actions(&key, started)?,
        None => None,
    };
    let Some(actions) = drawn else {
        // Nothing of the table's: kept in DuelingBook's words, when it said any.
        let words = said(p);
        if !words.is_empty() {
            w.group += 1;
            w.note(at, seat, words);
        }
        return Ok(());
    };
    if actions.is_empty() {
        return Ok(());
    }
    w.group += 1;
    let mut drew = false;
    let mut refused: Option<String> = None;
    for a in actions {
        match rules::apply(&w.state, &a, seat)? {
            Outcome::Ok(next) => {
                w.state = next;
                w.push(at, seat, a);
                drew = true;
            }
            Outcome::Refused(why) => {
                refused.get_or_insert(why);
            }
        }
    }
    if drew {
        w.moves += 1;
    }
    if let Some(why) = refused {
        let words = said(p);
        w.note(at, seat, format!("{} (not on the table: {why})", or(&words, string(p, "play"))));
    }
    Ok(())
}

/// One play being read onto the table.
struct Drawing<'a> {
    p: &'a Object,
    actor: usize,
    seat: i32,
    s: &'a DuelState,
    ids: &'a mut Ids,
}

/// Whether a play is known by its whole name, and what it does.
enum Known {
    Play(Option<Vec<DuelAction>>),
    Another,
}

type Drawn = Result<Option<Vec<DuelAction>>, Thrown>;

/// One move that does what the play did.
#[allow(clippy::unnecessary_wraps)] // Every play answers whether the table draws it, and what with.
fn one(a: DuelAction) -> Option<Vec<DuelAction>> {
    Some(vec![a])
}

fn position(uid: i32, pos: CardPosition) -> DuelAction {
    DuelAction::Position(action::Position { uid, pos })
}

fn moved(uid: i32, to: Place, pos: Option<CardPosition>, how: &str) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos, how: Some(how.into()), over: false })
}

impl Drawing<'_> {
    fn uid(&mut self, key: &str) -> Option<i32> {
        int(self.p, key).and_then(|id| self.ids.uid(id, Some(self.actor)))
    }

    fn on_field(&self, uid: i32) -> Option<Zone> {
        match self.s.place_of(uid) {
            Some(Place::Zone(z)) => Some(z),
            _ => None,
        }
    }

    fn pile(&self, uid: i32, kind: PileKind, at: Option<i32>, pos: Option<CardPosition>, how: &str) -> DuelAction {
        let owner = self.s.card(uid).map_or(self.seat, |c| c.owner);
        moved(uid, Place::Pile(Pile { seat: owner, kind, at }), pos, how)
    }

    /// The card moved into the zone the play names, or one like it; nothing when there is none.
    fn zoned(&self, uid: i32, kind: ZoneKind, pos: Option<CardPosition>, how: &str) -> Result<Vec<DuelAction>, Thrown> {
        let zone = zone_for(string(self.p, "zone"), self.seat, kind, self.s, Some(uid))?;
        Ok(zone.map(|z| moved(uid, Place::Zone(z), pos, how)).into_iter().collect())
    }

    /// One monster laid on another, its zone the one beneath's.
    fn over(&mut self, pos: Option<CardPosition>) -> Option<Vec<DuelAction>> {
        let top = self.uid("start_id")?;
        let under = self.uid("end_id")?;
        let to = Place::Zone(self.on_field(under)?);
        one(DuelAction::Move(action::Move { uid: top, to, pos, how: Some("special".into()), over: true }))
    }

    /// `actions(key, p, actor, s, ids, turn)`: the moves of ours that do what the play did; empty when it changes nothing
    /// on the table, none when it is nothing the table draws and is kept in words.
    fn actions(&mut self, key: &str, started: &mut bool) -> Drawn {
        let seat = self.seat;
        let phase = PHASES.iter().find(|(k, _)| *k == key);
        if let Some((_, phase)) = phase {
            return Ok(one(DuelAction::Phase(action::Phase { phase: *phase })));
        }
        let id = self.uid("id").or_else(|| self.uid("start_id"));
        if let Known::Play(done) = self.named_play(key, id, started)? {
            return Ok(done);
        }
        let Some(u) = id else { return Ok(None) };
        if let Some(done) = self.placed(key, u)? {
            return Ok(Some(done));
        }
        let up = CardPosition::FaceUpAtk;
        Ok(if key.starts_with("activate field spell") || key.starts_with("set field spell") {
            let activated = key.starts_with("activate");
            let theirs = key.ends_with(" 2") || key.contains("opponent") || string(self.p, "zone") == "F-2";
            let zone = Zone { seat: if theirs { 1 - seat } else { seat }, kind: ZoneKind::Field, index: 0 };
            let pos = if activated { up } else { CardPosition::FaceDownAtk };
            if self.on_field(u) == Some(zone) {
                let as_it_is = self.s.card(u).is_some_and(|c| c.pos == pos);
                Some(if as_it_is { Vec::new() } else { vec![position(u, pos)] })
            } else {
                // A Field Spell that was there goes to the GY, as DuelingBook sends it.
                let there = self.s.at(&zone)?.map(|it| self.pile(it, PileKind::Gy, None, None, "send"));
                let how = if activated { "activate" } else { "set" };
                Some(there.into_iter().chain([moved(u, Place::Zone(zone), Some(pos), how)]).collect())
            }
        } else if key.starts_with("activate pendulum") {
            let index = if key.contains("right") { 4 } else { 0 };
            let zone = Zone { seat, kind: ZoneKind::Spell, index };
            if self.on_field(u) == Some(zone) {
                Some(Vec::new())
            } else {
                one(moved(u, Place::Zone(zone), Some(up), "activate"))
            }
        } else if key.starts_with("to hand") {
            one(self.pile(u, PileKind::Hand, None, None, "add"))
        } else if key.starts_with("to gy") || key.starts_with("to grave") || key == "mill" {
            one(self.pile(u, PileKind::Gy, None, None, "send"))
        } else if key.starts_with("banish") {
            let down = FACE_DOWN.contains_match_in(key).then_some(CardPosition::FaceDownDef);
            one(self.pile(u, PileKind::Banished, None, down, "banish"))
        } else if key.starts_with("to t deck") {
            one(self.pile(u, PileKind::Deck, Some(Place::TOP), None, "return"))
        } else if key.starts_with("to b deck") {
            one(self.pile(u, PileKind::Deck, Some(Place::BOTTOM), None, "return"))
        } else if key.starts_with("to ed") || key.starts_with("to extra") {
            // A Main Deck card goes there face-up only, as a Pendulum Monster does.
            let theirs = int(self.p, "id").or_else(|| int(self.p, "start_id")).unwrap_or(0);
            let dealt_there = self.ids.numbered() && self.ids.extra(theirs);
            let face_up = FACE_UP.contains_match_in(key) || !dealt_there;
            let pos = if face_up { up } else { CardPosition::FaceDownDef };
            one(self.pile(u, PileKind::Extra, None, Some(pos), "return"))
        } else {
            None
        })
    }

    /// The plays that put a card in a zone, by how their names begin.
    fn placed(&self, key: &str, u: i32) -> Result<Option<Vec<DuelAction>>, Thrown> {
        let up = CardPosition::FaceUpAtk;
        let done = if key == "normal summon" {
            self.zoned(u, ZoneKind::Monster, Some(up), "normal")?
        } else if key.starts_with("ss ") {
            let written = kotlin::lowercase(string(self.p, "position"));
            let pos = if written == "set" || written.contains("fd") {
                CardPosition::FaceDownDef
            } else if key.contains("def") || written.starts_with("def") {
                CardPosition::FaceUpDef
            } else {
                up
            };
            self.zoned(u, ZoneKind::Monster, Some(pos), "special")?
        } else if key.starts_with("set monster to st") || key.starts_with("set st") {
            self.zoned(u, ZoneKind::Spell, Some(CardPosition::FaceDownAtk), "set")?
        } else if key.starts_with("set monster") {
            self.zoned(u, ZoneKind::Monster, Some(CardPosition::FaceDownDef), "set")?
        } else if key.starts_with("to st") {
            self.zoned(u, ZoneKind::Spell, Some(up), "place")?
        } else if key.starts_with("activate st") || key.starts_with("activate spell") {
            if self.on_field(u).is_none() {
                self.zoned(u, ZoneKind::Spell, Some(up), "activate")?
            } else if self.s.card(u).is_some_and(|c| c.face_up()) {
                Vec::new()
            } else {
                vec![position(u, up)]
            }
        } else {
            return Ok(None);
        };
        Ok(Some(done))
    }

    /// The plays known by their whole name.
    #[allow(clippy::too_many_lines)]
    fn named_play(&mut self, key: &str, id: Option<i32>, started: &mut bool) -> Result<Known, Thrown> {
        let (p, s, seat) = (self.p, self.s, self.seat);
        let ends = || Some(if s.active == seat { vec![DuelAction::EndTurn] } else { Vec::new() });
        Ok(Known::Play(match key {
            "start turn" => {
                // The turn passes when DuelingBook's End turn was missed, or the turn player is not who we think.
                let begun = std::mem::replace(started, true);
                Some(if begun && s.active != seat { vec![DuelAction::EndTurn] } else { Vec::new() })
            }
            "end turn" => ends(),
            "life points" => match (int(p, "life"), int(p, "amount")) {
                (Some(life), _) => one(DuelAction::Lp(action::Lp { seat, delta: 0, set: Some(life.max(0)) })),
                (None, Some(delta)) => one(DuelAction::Lp(action::Lp { seat, delta, set: None })),
                (None, None) => None,
            },
            "coin" => content(p, "result").and_then(|r| {
                let heads = boolean(r).unwrap_or_else(|| {
                    let r = kotlin::lowercase(r);
                    r.starts_with('h') || r == "1"
                });
                one(DuelAction::Coin(Box::new(action::Coin { seat, heads, toss: None })))
            }),
            "die" => int(p, "result")
                .filter(|v| (1..=6).contains(v))
                .and_then(|value| one(DuelAction::Dice(Box::new(action::Dice { seat, value, toss: None })))),
            "shuffle deck" => one(DuelAction::Shuffle(action::Shuffle { seat, pile: PileKind::Deck, salt: 0 })),
            "shuffle hand" => Some(if s.seat(seat)?.hand.len() > 1 {
                vec![DuelAction::Shuffle(action::Shuffle { seat, pile: PileKind::Hand, salt: 0 })]
            } else {
                Vec::new()
            }),
            "summon token" => {
                let Some(theirs) = int(p, "id") else { return Ok(Known::Play(None)) };
                let zone = zone_for(string(p, "zone"), seat, ZoneKind::Monster, s, None)?;
                let Some(to) = zone else { return Ok(Known::Play(None)) };
                one(DuelAction::Token(action::Token {
                    seat,
                    to,
                    pos: CardPosition::FaceUpDef,
                    code: 0,
                    name: "Token".to_string(),
                    atk: None,
                    def: None,
                    uid: Some(self.ids.token(theirs)),
                }))
            }
            "remove token" => id.and_then(|u| one(moved(u, Place::Void, None, "remove"))),
            "attack" | "attack directly" => {
                let target = if key == "attack" { self.uid("attacked_id") } else { None };
                self.uid("attacking_id")
                    .or(id)
                    .and_then(|attacker| one(DuelAction::Attack(action::Attack { seat, attacker, target })))
            }
            "target card" => {
                id.and_then(|u| one(DuelAction::Target(action::Target { seat, from: None, to: vec![u], on: true })))
            }
            "add counter" | "remove counter" => id.map(|u| {
                let now = s.card(u).map_or(0, |c| c.counters.0.iter().find(|(k, _)| k.is_empty()).map_or(0, |c| c.1));
                let total = int(p, "total").unwrap_or(now.wrapping_add(if key == "add counter" { 1 } else { -1 }));
                if total == now {
                    Vec::new()
                } else {
                    vec![DuelAction::Counter(action::Counter {
                        uid: u,
                        delta: total.wrapping_sub(now),
                        kind: String::new(),
                    })]
                }
            }),
            "overlay" => self.over(None),
            "ol atk" | "ol def" | "ol atk from extra" | "ol def from extra" => {
                self.over(Some(if key.contains("def") { CardPosition::FaceUpDef } else { CardPosition::FaceUpAtk }))
            }
            "attach" | "attach top card from deck 2" => {
                let (material, host) = (self.uid("start_id"), self.uid("end_id"));
                material.zip(host).and_then(|(material, host)| {
                    one(moved(material, Place::Under(action::Under { host, index: -1 }), None, "attach"))
                })
            }
            "detach" => id.and_then(|u| one(self.pile(u, PileKind::Gy, None, None, "detach"))),
            "draw card" => id.and_then(|u| one(self.pile(u, PileKind::Hand, None, None, "draw"))),
            "flip" | "flip monster" => id.and_then(|u| one(position(u, CardPosition::FaceUpDef))),
            "flip summon" | "to atk" => id.and_then(|u| one(position(u, CardPosition::FaceUpAtk))),
            "to def" => {
                let down = content(p, "face_down").and_then(boolean) == Some(true);
                let pos = if down { CardPosition::FaceDownDef } else { CardPosition::FaceUpDef };
                id.and_then(|u| one(position(u, pos)))
            }
            "turn face-down" => id.and_then(|u| {
                let monster = matches!(self.on_field(u)?.kind, ZoneKind::Monster | ZoneKind::Emz);
                one(position(u, if monster { CardPosition::FaceDownDef } else { CardPosition::FaceDownAtk }))
            }),
            "change control" => match id {
                Some(u) => self.control(u)?,
                None => None,
            },
            "reveal" | "reveal card from hand" | "reveal card from deck" | "reveal from extra" => {
                id.and_then(|u| one(DuelAction::Reveal(action::Reveal { seat, uids: vec![u], to: None })))
            }
            "move" => {
                let z = string(p, "zone");
                let kind = if z.starts_with('M') || z.contains("EMZ") || z.contains("Extra Monster") {
                    ZoneKind::Monster
                } else if z.starts_with('F') {
                    ZoneKind::Field
                } else {
                    ZoneKind::Spell
                };
                let Some(u) = id else { return Ok(Known::Play(None)) };
                zone_for(z, seat, kind, s, Some(u))?.and_then(|to| one(moved(u, Place::Zone(to), None, "move")))
            }
            _ => return Ok(Known::Another),
        }))
    }

    /// A card given to the other player: the zone named when it is free, else the first of theirs that is.
    fn control(&self, u: i32) -> Drawn {
        let Some(from) = self.on_field(u) else { return Ok(None) };
        let to = 1 - self.s.card(u).map_or(self.seat, |c| c.controller);
        let kind = if from.kind == ZoneKind::Emz { ZoneKind::Monster } else { from.kind };
        let index = DIGIT.find(string(self.p, "zone")).and_then(|m| kotlin::to_int_or_null(m.value()));
        let named = match index.map(|i| Zone { seat: to, kind, index: i - 1 }) {
            Some(zone) if self.s.at(&zone)?.is_none() => Some(zone),
            _ => None,
        };
        let zone = match named {
            Some(zone) => Some(zone),
            None => self.s.free_zones(to, kind)?.first().copied(),
        };
        Ok(zone.and_then(|z| one(moved(u, Place::Zone(z), None, "control"))))
    }
}

/// The zone `DuelingBook` named, or, when it named none or that zone holds another card, the first free one of `kind` on
/// the player's side.
fn zone_for(z: &str, seat: i32, kind: ZoneKind, s: &DuelState, uid: Option<i32>) -> Result<Option<Zone>, Thrown> {
    let named = parse_zone(z, seat);
    if let Some(zone) = named {
        let there = s.at(&zone)?;
        if there.is_none() || there == uid {
            return Ok(named);
        }
    }
    let side = named.map_or(seat, |n| n.seat);
    let want = named.map_or(kind, |n| if n.kind == ZoneKind::Emz { ZoneKind::Monster } else { n.kind });
    // A card already in a zone of that kind on that side stays where it is.
    if let Some(Place::Zone(at)) = uid.and_then(|u| s.place_of(u))
        && at.seat == side
        && at.kind == want
    {
        return Ok(Some(at));
    }
    Ok(s.free_zones(side, want)?.first().copied().or(named))
}

fn parse_zone(z: &str, seat: i32) -> Option<Zone> {
    let t = kotlin::trim(z);
    if kotlin::contains_ignore_case(t, "EMZ") || kotlin::contains_ignore_case(t, "Extra Monster Zone") {
        // Left and right as the player sees them; ours are as seat 0 sees them.
        let left = starts_ignoring_case(t, "Left");
        return Some(Zone { seat, kind: ZoneKind::Emz, index: i32::from(left != (seat == 0)) });
    }
    let m = ZONE.find(t).filter(|_| ZONE.matches(t))?;
    let other = m.group(2) == "2";
    let index = kotlin::to_int_or_null(m.group(3))? - 1;
    let side = |theirs: bool| if theirs { 1 - seat } else { seat };
    match kotlin::uppercase(m.group(1)).as_str() {
        "M" => Some(Zone { seat: side(other), kind: ZoneKind::Monster, index }),
        "S" => Some(Zone { seat: side(other), kind: ZoneKind::Spell, index }),
        // F-1 is the player's own Field Zone, F-2 the other's.
        "F" => Some(Zone { seat: side(index == 1 || other), kind: ZoneKind::Field, index: 0 }),
        _ => None,
    }
}

/// Where the card a play first moves was before it, read off the play's name and, for a plain one, its words.
fn origin(key: &str, words: &str) -> Origin {
    let w = kotlin::lowercase(words);
    let from = key.find(" from ").map_or("", |at| &key[at + " from ".len()..]);
    if key.contains("from hand") {
        Origin::Hand
    } else if ["draw card", "mill", "to hand", "to hand 2"].contains(&key)
        || from.contains("deck")
        || key.contains("top card")
    {
        Origin::Deck
    } else if FROM_HAND.contains(&key) {
        Origin::Hand
    } else if ["from extra", "from grave", "from field", "from banished"].iter().any(|f| key.contains(f)) {
        Origin::Either
    } else if HAND_WORDS.contains_match_in(&w) {
        Origin::Hand
    } else if DECK_WORDS.contains_match_in(&w) {
        Origin::Deck
    } else {
        Origin::Either
    }
}

fn kind_of(play: &str) -> Kind {
    let lower = kotlin::lowercase(play);
    let k = kotlin::trim(&lower);
    if TALK.contains(&k) {
        Kind::Talk
    } else if k.is_empty() || NOISE.contains(&k) {
        Kind::Noise
    } else {
        Kind::Table
    }
}

/// What `DuelingBook` wrote of a play, as both players saw it: its public words, never the private ones.
fn said(p: &Object) -> String {
    let in_log = match p.get("log") {
        Some(Element::Object(log)) => string(log, "public_log"),
        _ => string(p, "log"),
    };
    kotlin::trim(&or(in_log, string(p, "public_log")).replace('\n', " ")).to_string()
}

/// Cards a hand is dealt in a `DuelingBook` game.
const HAND: usize = 5;

const NEW_GAME: [&str; 2] = ["begin next duel", "back to rps"];
const TALK: [&str; 3] = ["duel message", "message", "watcher message"];
const NOISE: [&str; 28] = [
    "add watcher",
    "remove watcher",
    "countdown",
    "swap cards",
    "thinking",
    "permission event",
    "permission granted",
    "permission denied",
    "good",
    "stop good",
    "rps",
    "call admin",
    "cancel call",
    "left duel",
    "rejoin duel",
    "resume game",
    "show deck",
    "show hand",
    "show ed",
    "show extra deck",
    "pick first",
    "initialize cards",
    "ready",
    "done siding",
    "resume siding",
    "stop viewing",
    "view deck",
    "preview skillback",
];
const PHASES: [(&str, DuelPhase); 6] = [
    ("enter dp", DuelPhase::Draw),
    ("enter sp", DuelPhase::Standby),
    ("enter m1", DuelPhase::Main1),
    ("enter bp", DuelPhase::Battle),
    ("enter m2", DuelPhase::Main2),
    ("enter ep", DuelPhase::End),
];
/// Plays that only ever take a card from a hand.
const FROM_HAND: [&str; 11] = [
    "normal summon",
    "set monster",
    "set st",
    "activate st",
    "activate spell",
    "to st",
    "activate field spell",
    "set field spell",
    "activate pendulum left",
    "activate pendulum right",
    "set monster to st from hand",
];

static HAND_WORDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bfrom (?:the |their |his |her |your )?hand\b", false));
static DECK_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\bfrom (?:the |their |his |her |your )?deck\b|\btop (?:card )?of (?:the |their |his |her |your )?deck\b",
        false,
    )
});
static FACE_DOWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bfd\b", false));
static FACE_UP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bfu\b", false));
static ZONE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^([MSF])(2)?-([1-5])$", true));
static DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new("[1-5]$", false));
