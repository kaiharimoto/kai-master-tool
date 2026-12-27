//! The duel's lanes (R4.1): `duel-codec`, `duel-rules`, in the shapes `ParityDuel.kt` wrote Kotlin's answers.

use std::collections::HashMap;
use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::board::board_card::CardPosition;
use neue_core::duel::Thrown;
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::ai::brief;
use neue_core::duel::battle::{BattleOutcome, DuelBattle};
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::folds::{DuelFolds, Read};
use neue_core::duel::fork::{self, DuelFork};
use neue_core::duel::ids::DuelIds;
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame, DuelHeader, DuelRecord, DuelSetup, DuelTimeline};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::reach::DuelReach;
use neue_core::duel::rules::{self, DuelRandom, Outcome};
use neue_core::duel::seats::DuelSeats;
use neue_core::duel::state::{CardInst, DuelState, PileKind, ZoneKind};
use neue_core::duel::tally::DuelTally;
use neue_core::duel::text::words;
use neue_core::duel::turn_start::TurnStart;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::view::{DuelSight, DuelView};
use neue_core::json::{self, Element};
use neue_core::kotlinx::{self, Typed};
use neue_core::stored::generated::DuelPrefs;
use neue_parity::double_bits;
use serde_json::{Map, Value, json};

pub(crate) fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

pub(crate) fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

pub(crate) fn int(input: &Value, key: &str) -> i32 {
    i32::try_from(field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is no number: {input}")))
        .expect("an Int")
}

/// `ParityDuel.whole`: a whole number as the fixtures hold one.
fn whole(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
        && text != "-0"
}

/// `ParityDuel.out` on what the port wrote: a number that is not whole as its text behind `#`, so the digits are the
/// port's own and compared as text.
pub(crate) fn out(e: &Element) -> Value {
    match e {
        Element::Null => Value::Null,
        Element::Primitive { content, is_string: true } => Value::String(content.clone()),
        Element::Primitive { content, .. } => match content.as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            number if whole(number) => serde_json::from_str(number).expect("a whole number"),
            other => Value::String(format!("#{other}")),
        },
        Element::Array(items) => Value::Array(items.iter().map(out).collect()),
        Element::Object(object) => Value::Object(object.entries().map(|(k, v)| (k.to_string(), out(v))).collect()),
    }
}

/// JSON the port wrote, read back as kotlinx reads it and held as the fixtures hold it.
pub(crate) fn value(text: &str) -> Value {
    out(&json::parse(text).unwrap_or_else(|e| panic!("the port wrote what is not JSON ({e}): {text}")))
}

/// A value of the port's, written as `DuelCodec` writes it.
pub(crate) fn written<T: Typed>(v: &T) -> Value {
    value(&text_of(v))
}

pub(crate) fn text_of<T: Typed>(v: &T) -> String {
    kotlinx::encode(v, &DuelCodec::JSON).expect("writes")
}

/// A value of the port's, read from JSON text in a fixture as `DuelCodec` reads it.
pub(crate) fn read<T: Typed>(v: &Value) -> T {
    let source = v.as_str().unwrap_or_else(|| panic!("not text: {v}"));
    kotlinx::decode(source, &DuelCodec::JSON).unwrap_or_else(|e| panic!("the port does not read {source}: {e}"))
}

fn read_record(text: &str) -> Value {
    DuelCodec::decode(text).map_or(Value::Null, |r: DuelRecord| value(&DuelCodec::encode(&r).expect("writes")))
}

/// `duel-codec`: a duel file, an action or a table read, and written back.
pub fn duel_codec(input: &Value) -> Value {
    let source = text(input, "text");
    match text(input, "doc") {
        "action" => {
            let alone = kotlinx::decode::<DuelAction>(source, &DuelCodec::JSON).map_or(Value::Null, |a| written(&a));
            let record = read_record(&format!(r#"{{"header":{{}},"entries":[{{"i":0,"action":{source}}}]}}"#));
            let logged = record.pointer("/entries/0/action").cloned().unwrap_or(Value::Null);
            json!({ "alone": alone, "logged": if logged == alone { json!("alone") } else { logged } })
        }
        "record" => match DuelCodec::decode(source) {
            Some(record) => json!({ "read": read_record(source), "print": DuelCodec::print(&record) }),
            None => json!({ "read": null }),
        },
        "state" => {
            json!({ "read": kotlinx::decode::<DuelState>(source, &DuelCodec::JSON).map_or(Value::Null, |s| written(&s)) })
        }
        other => panic!("no doc {other:?}"),
    }
}

/// `ParityDuel.diff`: what changed from `before` to `after`, an object's by its own keys, a key gone as null.
pub(crate) fn diff(before: &Map<String, Value>, after: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, v) in after {
        match before.get(k) {
            None => {
                out.insert(k.clone(), v.clone());
            }
            Some(b) if b != v => {
                let changed = match (b, v) {
                    (Value::Object(b), Value::Object(v)) => Value::Object(diff(b, v)),
                    _ => v.clone(),
                };
                out.insert(k.clone(), changed);
            }
            Some(_) => {}
        }
    }
    for k in before.keys() {
        if !after.contains_key(k) {
            out.insert(k.clone(), Value::Null);
        }
    }
    out
}

pub(crate) fn object(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(o) => o,
        other => panic!("not an object: {other}"),
    }
}

/// `ParityDuel.placeWord`.
pub(crate) fn place_word(p: Option<Place>) -> String {
    match p {
        None => "none".to_string(),
        Some(Place::Zone(z)) => format!("zone {} {} {}", z.seat, z.kind.serial_name(), z.index),
        Some(Place::Pile(p)) => {
            format!(
                "pile {} {} {}",
                p.seat,
                p.kind.serial_name(),
                p.at.map_or_else(|| "null".to_string(), |a| a.to_string())
            )
        }
        Some(Place::Under(u)) => format!("under {} {}", u.host, u.index),
        Some(Place::Void) => "void".to_string(),
    }
}

/// `ParityDuel.places`: every card's place, asked in the cards' order.
fn places(s: &DuelState) -> Map<String, Value> {
    s.cards.uids().iter().map(|u| (u.to_string(), Value::String(place_word(s.place_of(*u))))).collect()
}

/// `ParityDuel.Start`: a table as a file holds it, or a header dealt and actions made on it.
pub(crate) fn start(input: &Value) -> Rc<DuelState> {
    if let Some(table) = input.get("table") {
        return Rc::new(read(table));
    }
    let header: DuelHeader = read(field(input, "header"));
    let mut s = Rc::new(DuelSetup::initial(&header));
    for a in field(input, "setup").as_array().expect("setup") {
        match rules::apply(&s, &read(a), None) {
            Ok(Outcome::Ok(next)) => s = next,
            _ => panic!("the setup's {a} was not made"),
        }
    }
    s
}

fn rules_case(input: &Value) -> Value {
    let mut s = start(input);
    let begun = hex_text(&text_of(&*s));
    let mut was = object(written(&*s));
    let mut placed = places(&s);
    let mut answers = Vec::new();
    for step in field(input, "steps").as_array().expect("steps") {
        let a: DuelAction = read(field(step, "a"));
        let by = step.get("by").and_then(Value::as_i64).map(|b| i32::try_from(b).expect("an Int"));
        match rules::apply(&s, &a, by) {
            Err(_) => {
                answers.push(json!({ "throws": true }));
                break;
            }
            Ok(Outcome::Refused(reason)) => answers.push(json!({ "refused": reason })),
            Ok(Outcome::Ok(next)) => {
                s = next;
                let now = object(written(&*s));
                let where_now = places(&s);
                answers.push(json!({ "ok": diff(&was, &now), "places": diff(&placed, &where_now) }));
                was = now;
                placed = where_now;
            }
        }
    }
    json!({ "start": begun, "answers": answers })
}

/// `duel-rules`: the physics, action by action, and the helpers the rules are built of.
pub fn duel_rules(input: &Value) -> Value {
    let Some(op) = input.get("op").and_then(Value::as_str) else { return rules_case(input) };
    let positions: Vec<Option<CardPosition>> =
        std::iter::once(None).chain(CardPosition::ENTRIES.iter().copied().map(Some)).collect();
    let places: Vec<Place> = ZoneKind::ENTRIES
        .iter()
        .map(|k| Place::zone(0, *k, 0))
        .chain(PileKind::ENTRIES.iter().map(|k| Place::pile(0, *k, None)))
        .chain([Place::Under(neue_core::duel::action::Under { host: 1, index: -1 }), Place::Void])
        .collect();
    match op {
        "positionFor" => {
            let mut out = Vec::new();
            for to in &places {
                for wanted in &positions {
                    for held in &positions {
                        for from_field in [false, true] {
                            let card = held.map(|pos| CardInst { pos, ..CardInst::new(1, 1, 0) });
                            out.push(json!(rules::position_for(to, *wanted, card.as_ref(), from_field).serial_name()));
                        }
                    }
                }
            }
            Value::Array(out)
        }
        "zoneCount" => json!(ZoneKind::ENTRIES.iter().map(|k| rules::zone_count(*k)).collect::<Vec<_>>()),
        "hidesOnSet" => {
            let mut out = Vec::new();
            for from in std::iter::once(None).chain(places.iter().map(Some)) {
                for to in &places {
                    for pos in CardPosition::ENTRIES {
                        out.push(json!(rules::hides_on_set(from, to, *pos)));
                    }
                }
            }
            Value::Array(out)
        }
        "riffle" => {
            let n = int(input, "n");
            let list: Vec<i32> = (1..=n).collect();
            json!(DuelRandom::riffle(&list, field(input, "seed").as_i64().expect("a seed")))
        }
        "picked" => {
            let s: DuelState = read(field(input, "table"));
            let DuelAction::Pick(pick) = read(field(input, "pick")) else { panic!("not a pick") };
            json!(rules::picked(&s, &pick))
        }
        "applyAll" => {
            let s: Rc<DuelState> = Rc::new(read(field(input, "table")));
            let actions: Vec<DuelAction> =
                field(input, "actions").as_array().expect("actions").iter().map(read).collect();
            let before = object(written(&*s));
            match rules::apply_all(&s, &actions, Some(0)).expect("no throw") {
                Ok(next) => json!({ "ok": diff(&before, &object(written(&*next))), "problem": null }),
                Err(problem) => json!({ "ok": null, "problem": problem }),
            }
        }
        "table" => {
            let s: DuelState = read(field(input, "table"));
            let mut at = Vec::new();
            for seat in 0..2 {
                for kind in ZoneKind::ENTRIES {
                    for index in -1..=5 {
                        at.push(json!(s.at(&Zone { seat, kind: *kind, index }).ok().flatten()));
                    }
                }
            }
            let knowers: Map<String, Value> =
                s.cards.uids().iter().map(|u| (u.to_string(), json!(DuelSight::knowers(&s, *u)))).collect();
            json!({ "onField": s.on_field(), "at": at, "knowers": knowers, "beforeTurnOne": s.before_turn_one() })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// duel-log
// ---------------------------------------------------------------------------------------------------------------

/// `ParityDuelLog`'s made-up pool, as the case hands it over.
struct Pool(Vec<(i32, DuelCardInfo)>);

impl Pool {
    fn of(input: &Value) -> Self {
        let kind = |name: &str| match name {
            "MONSTER" => CardKind::Monster,
            "EXTRA_MONSTER" => CardKind::ExtraMonster,
            "SPELL" => CardKind::Spell,
            "FIELD_SPELL" => CardKind::FieldSpell,
            "TRAP" => CardKind::Trap,
            "TOKEN" => CardKind::Token,
            other => panic!("no kind {other:?}"),
        };
        let cards = field(input, "catalog").as_object().expect("a catalog");
        Self(
            cards
                .iter()
                .map(|(code, c)| {
                    let number =
                        |key: &str| c.get(key).and_then(Value::as_i64).map(|n| i32::try_from(n).expect("an Int"));
                    let info = DuelCardInfo {
                        atk: number("atk"),
                        def: number("def"),
                        ..DuelCardInfo::new(text(c, "name"), kind(text(c, "kind")))
                    };
                    (code.parse().expect("a passcode"), info)
                })
                .collect(),
        )
    }
}

impl DuelCatalog for Pool {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        self.0.iter().find(|(c, _)| *c == code).map(|(_, info)| info.clone())
    }
}

pub(crate) fn sha(text: &str) -> Value {
    json!(hex_text(text))
}

pub(crate) fn record_text(g: &DuelGame) -> String {
    DuelCodec::encode(&g.record("", None, None, 0)).expect("writes")
}

fn battle(s: &DuelState, o: &BattleOutcome, catalog: &dyn DuelCatalog) -> Value {
    json!({
        "damaged": o.damaged,
        "damage": o.damage,
        "destroyed": o.destroyed,
        "nothing": o.nothing(),
        "actions": DuelBattle::actions(s, o).iter().map(text_of).collect::<Vec<_>>(),
        "words": DuelBattle::words(s, o, catalog),
    })
}

fn game_answer(g: &DuelGame, problem: Option<&str>, catalog: &dyn DuelCatalog) -> Value {
    let next = match TurnStart::next(g) {
        Ok(a) => a.map_or(Value::Null, |a| json!(text_of(&a))),
        Err(_) => json!("throws"),
    };
    let tally: Vec<String> = [None, Some(0), Some(1)]
        .iter()
        .map(|viewer| DuelTally::of(g, catalog, *viewer).expect("a tally").words(&g.state).join("\n"))
        .collect();
    json!({
        "cursor": g.cursor,
        "floor": g.floor,
        "can": [g.can_undo(), g.can_redo(), g.can_undo_move(), g.begun(0), g.begun(g.cursor.saturating_sub(1))],
        "problem": problem,
        "state": sha(&text_of(&*g.state)),
        "record": sha(&record_text(g)),
        "next": next,
        "drew": TurnStart::drew_this_turn(g),
        "pending": DuelBattle::pending(g, catalog).map_or(Value::Null, |o| battle(&g.state, &o, catalog)),
        "owed": DuelBattle::owed(g, catalog).map_or(Value::Null, |o| battle(&g.state, &o, catalog)),
        "arrow": DuelBattle::arrow(g).map(|a| {
            format!("{} {} {}", a.seat, a.attacker, a.target.map_or("null".to_string(), |t| t.to_string()))
        }),
        "tally": tally,
    })
}

fn provenance(v: &Value) -> Option<Provenance> {
    (!v.is_null()).then(|| kotlinx::decode(&v.to_string(), &DuelCodec::JSON).expect("a provenance"))
}

fn game_case(input: &Value) -> Value {
    let catalog = Pool::of(input);
    let header: DuelHeader = read(field(input, "game"));
    let mut g = DuelGame::start(&header, field(input, "at").as_i64().expect("at")).expect("starts");
    let other = DuelHeader { id: "another".into(), ..header.clone() };
    let mut stood = vec![DuelGame::start(&other, field(input, "at").as_i64().expect("at")).expect("starts"), g.clone()];
    let mut answers = vec![game_answer(&g, None, &catalog)];
    for op in field(input, "ops").as_array().expect("ops") {
        let mut problem = None;
        let next = match op.as_str() {
            Some("undo") => g.undo(),
            Some("redo") => g.redo(),
            Some("undoMove") => g.undo_move(),
            Some("redoMove") => g.redo_move(),
            Some("reopen") => DuelGame::of(&DuelCodec::decode(&record_text(&g)).expect("reads")),
            Some(other) => panic!("no op {other:?}"),
            None => {
                let actions: Vec<DuelAction> =
                    field(op, "actions").as_array().expect("actions").iter().map(read).collect();
                let seat = op.get("seat").and_then(Value::as_i64).map(|s| i32::try_from(s).expect("an Int"));
                let by = provenance(field(op, "by"));
                let fx: Vec<Option<FxTag>> = field(op, "fx")
                    .as_array()
                    .expect("fx")
                    .iter()
                    .map(|f| (!f.is_null()).then(|| kotlinx::decode(&f.to_string(), &DuelCodec::JSON).expect("a tag")))
                    .collect();
                let at = field(op, "at").as_i64().expect("at");
                let join = field(op, "join").as_bool().expect("join");
                g.act(&actions, seat, at, join, by.as_ref(), &fx).map(|acted| {
                    problem = acted.problem;
                    acted.game
                })
            }
        };
        let Ok(next) = next else {
            answers.push(json!({ "throws": true }));
            break;
        };
        g = next;
        answers.push(game_answer(&g, problem.as_deref(), &catalog));
        stood.push(g.clone());
    }
    let size = g.entries.len();
    stood.truncate(40);
    let went =
        |now: &DuelGame| stood.iter().map(|was| if now.goes_on_from(was) { '1' } else { '0' }).collect::<String>();
    let goes_on: Vec<String> = stood.iter().map(went).collect();
    let timeline = DuelTimeline::new(g.header.clone(), g.entries.clone());
    let timeline: Vec<Value> = [0, 3, size / 2, size]
        .iter()
        .map(|n| {
            let (s, refused) = timeline.at(i32::try_from(*n).expect("an Int")).expect("folds");
            json!({ "state": sha(&text_of(&*s)), "refused": refused })
        })
        .collect();
    json!({
        "answers": answers,
        "record": sha(&record_text(&g)),
        "goesOnFrom": goes_on,
        "timeline": timeline,
        "afterOpening": (0..=size).map(|k| TurnStart::after_opening(&g.entries, k, size).to_string()).collect::<Vec<_>>().join(","),
    })
}

fn random_case(input: &Value) -> Value {
    let seed = field(input, "seed").as_i64().expect("a seed");
    let i = int(input, "i");
    let mut r = DuelRandom::for_entry(seed, i);
    let ints: Vec<i32> = (0..3).map(|_| r.next_int()).collect();
    let bounded: Vec<i32> = [1, 2, 3, 6, 7, 16, 100, 1 << 30, i32::MAX].iter().map(|n| r.next_int_until(*n)).collect();
    let mut ranged: Vec<i32> = (0..3).map(|_| r.next_int_range(1, 7)).collect();
    ranged.push(r.next_int_range(-5, 5));
    ranged.push(r.next_int_range(i32::MIN, i32::MAX));
    let longs: Vec<i64> = (0..3).map(|_| r.next_long()).collect();
    let booleans: Vec<bool> = (0..3).map(|_| r.next_boolean()).collect();
    let doubles: Vec<Value> = (0..3).map(|_| double_bits(r.next_double())).collect();
    let shuffled = r.shuffled(&(0..9).collect::<Vec<i32>>());
    json!({
        "ints": ints, "bounded": bounded, "ranged": ranged, "longs": longs, "booleans": booleans, "doubles": doubles,
        "shuffled": shuffled, "forRoll": DuelRandom::for_roll(seed, i).next_int(),
    })
}

fn of_record(text: &str) -> DuelGame {
    DuelGame::of(&DuelCodec::decode(text).expect("a duel")).expect("folds")
}

/// `duel-log`: the duel as a fold over its log, and what is read off it.
pub fn duel_log(input: &Value) -> Value {
    let Some(op) = input.get("op").and_then(Value::as_str) else { return game_case(input) };
    match op {
        "random" => random_case(input),
        "stamp" => {
            let a: DuelAction = read(field(input, "action"));
            let mut r = DuelRandom::for_roll(field(input, "seed").as_i64().expect("a seed"), int(input, "n"));
            json!({ "rolls": DuelRandom::rolls(&a), "stamped": written(&DuelRandom::stamp(&a, &mut r)) })
        }
        "ids" => {
            let g = of_record(text(input, "game"));
            let actions: Vec<DuelAction> =
                field(input, "actions").as_array().expect("actions").iter().map(read).collect();
            let next = DuelIds::next(&g.state, g.played());
            let stamped = DuelIds::stamp(&g.state, &actions, next).expect("stamps");
            let uids: HashMap<i32, i32> = [(100_000, 7), (100_001, 8)].into_iter().collect();
            let locks: HashMap<i32, i32> = [(1, 9)].into_iter().collect();
            json!({
                "next": [next.uid, next.lock],
                "stamped": stamped.iter().map(written).collect::<Vec<_>>(),
                "remapped": actions.iter().map(|a| written(&DuelIds::remap(a, &uids, &locks))).collect::<Vec<_>>(),
            })
        }
        "settle" => {
            let r: DuelRecord = DuelCodec::decode(text(input, "record")).expect("a duel");
            let settled = DuelIds::settle(&r.header, &r.entries, int(input, "at")).expect("settles");
            json!({
                "entries": settled.entries.iter().map(written).collect::<Vec<_>>(),
                "before": sha(&text_of(&*settled.before)),
                "end": sha(&text_of(&*settled.end)),
            })
        }
        "fold" => fold_case(text(input, "record")),
        "folds" => folds_case(input),
        other => panic!("no op {other:?}"),
    }
}

fn fold_case(source: &str) -> Value {
    let r = DuelCodec::decode(source).expect("a duel");
    let answer = || -> Result<Value, Thrown> {
        let g = DuelGame::of(&r)?;
        let (_, refused) = DuelSetup::fold_dealt(&r.header, &r.entries)?;
        let more = g.act(
            &[
                DuelAction::Token(action::Token {
                    seat: 0,
                    to: Zone { seat: 0, kind: ZoneKind::Monster, index: 3 },
                    pos: CardPosition::FaceUpDef,
                    code: 0,
                    name: "Token".to_string(),
                    atk: None,
                    def: None,
                    uid: None,
                }),
                DuelAction::Lock(action::Lock { seat: 0, text: "z".to_string(), until: "turn".to_string(), id: None }),
                DuelAction::Shuffle(action::Shuffle { seat: 0, pile: PileKind::Deck, salt: 0 }),
            ],
            Some(0),
            0,
            false,
            Some(&ai()),
            &[],
        )?;
        Ok(json!({
            "cursor": g.cursor,
            "floor": g.floor,
            "state": written(&*g.state),
            "refused": refused,
            "onField": g.state.on_field(),
            "names": (0..3).map(|seat| words::seat_name(&g.state, seat)).collect::<Vec<_>>(),
            "more": sha(&record_text(&more.game)),
            "problem": more.problem,
            "initial": sha(&text_of(&DuelSetup::initial(&r.header))),
            "opening": DuelSetup::opening(&r.header).iter().map(text_of).collect::<Vec<_>>(),
        }))
    };
    answer().unwrap_or_else(|_| json!({ "throws": true }))
}

/// `ParityDuelLog.ai`: Ai at seat 1, knowing its own, with a fingerprint and peeks a sealing must replace.
fn ai() -> Provenance {
    Provenance {
        by: Provenance::AI.to_string(),
        ai_seat: Some(1),
        ai_knows: Some(brief::AUTO.to_string()),
        eyes: Some("seat".to_string()),
        view: Some("ffffffffffffffff".to_string()),
        peeks: Some(9),
        peek: false,
        net: false,
        engine: None,
        via: None,
    }
}

fn folds_case(input: &Value) -> Value {
    let g = of_record(text(input, "game"));
    let entries = &g.entries;
    let read: Read<String> = Box::new(|e: &DuelEntry, before: &DuelState, after: &DuelState, applied: bool| {
        format!("{}:{applied}:{}:{}", e.i, before.turn, after.cards.len())
    });
    let mut folds = DuelFolds::new(&g.header, Some(read));
    let mut answers = Vec::new();
    for cut in field(input, "cuts").as_array().expect("cuts") {
        let cut = cut.as_i64().expect("a cut");
        let log: Vec<DuelEntry> = match cut {
            -1 => entries.clone(),
            c if c < -1 => {
                let k = usize::try_from(-c).expect("a place") - 1;
                entries[..k].iter().chain(&entries[k + 1..]).cloned().collect()
            }
            c => entries[..usize::try_from(c).expect("a place")].to_vec(),
        };
        folds.sync(&log).expect("syncs");
        let states: Vec<Value> =
            [0, 5, 31, 32, 33, 64, 999].iter().map(|n| sha(&text_of(&*folds.state_at(*n).expect("folds")))).collect();
        answers.push(json!({
            "size": folds.size(),
            "results": folds.results(usize::MAX),
            "states": states,
            "some": folds.results(5),
        }));
    }
    Value::Array(answers)
}

// ---------------------------------------------------------------------------------------------------------------
// duel-view
// ---------------------------------------------------------------------------------------------------------------

/// `duel-view`: what each seat sees and may do, and a fork of the table as one seat sees it.
pub fn duel_view(input: &Value) -> Value {
    match text(input, "op") {
        "walk" => view_walk(input),
        "veil" => {
            let secret = field(input, "secret").as_i64().expect("a secret");
            let mut out = Vec::new();
            for uid in [0, 1, 7, 1001, 100_000, -5, i32::MAX] {
                for epoch in [0, 1, 2, -1, i32::MAX] {
                    out.push(DuelView::veil(secret, uid, epoch));
                }
            }
            json!(out)
        }
        "fork" => {
            let g = of_record(text(input, "game"));
            let src = DuelFork::source(&g, int(input, "seat"), text(input, "knows")).expect("a view");
            let fork = DuelFork::table(
                &src,
                field(input, "seed").as_i64().expect("a seed"),
                &format!(
                    "fork-{}",
                    (field(input, "seed").as_i64().expect("a seed") - i64::from(int(input, "seat"))) / 13
                ),
            );
            json!({
                "view": sha(&text_of(&src.view)),
                "header": written(&DuelHeader { start: None, ..src.header.clone() }),
                "fork": sha(&record_text(&fork)),
            })
        }
        "table" => {
            let s: DuelState = read(field(input, "table"));
            let mut out: Vec<Value> = [None, Some(0), Some(1), Some(2)]
                .iter()
                .map(|viewer| DuelView::of(&s, *viewer, 5).map_or_else(|_| json!({ "throws": true }), |v| written(&v)))
                .collect();
            let sees: Vec<Vec<bool>> = s
                .cards
                .uids()
                .iter()
                .map(|u| [None, Some(0), Some(1)].iter().map(|viewer| DuelSight::sees(&s, *u, *viewer)).collect())
                .collect();
            out.push(json!(sees));
            Value::Array(out)
        }
        "reach" => reach_case(input),
        "hashOrder" => {
            let keys: Vec<i32> = field(input, "keys")
                .as_array()
                .expect("keys")
                .iter()
                .map(|k| i32::try_from(k.as_i64().expect("a key")).expect("an Int"))
                .collect();
            json!(fork::hash_map_order(&keys))
        }
        "seats" => {
            let mut out = Vec::new();
            for knowledge in ["all", "seat", "All", ""] {
                for networked in [false, true] {
                    for ai_seated in [false, true] {
                        let prefs = DuelPrefs { knowledge: knowledge.to_string(), ..prefs() };
                        out.push(DuelSeats::plays_both(&prefs, networked, ai_seated));
                    }
                }
            }
            for solo in [false, true] {
                for pile in 0..2 {
                    for bottom in 0..2 {
                        for both in [false, true] {
                            let mut s = DuelState::default();
                            s.solo = solo;
                            out.push(DuelSeats::strip_plays(&s, pile, bottom, both));
                        }
                    }
                }
            }
            json!(out)
        }
        other => panic!("no op {other:?}"),
    }
}

fn reach_case(input: &Value) -> Value {
    let s: Rc<DuelState> = Rc::new(read(field(input, "table")));
    let actions: Vec<DuelAction> = field(input, "actions").as_array().expect("actions").iter().map(read).collect();
    let mut refusals = Vec::new();
    for a in &actions {
        for seat in 0..2 {
            refusals.push(json!(DuelReach::refusal(&s, seat, a)));
        }
    }
    let mut checks = Vec::new();
    for k in 0..actions.len() {
        for seat in 0..2 {
            let mut list = vec![DuelAction::Draw(action::Draw { seat, n: 9 })];
            list.extend_from_slice(&actions[k..]);
            checks.push(json!(DuelReach::check(&s, seat, &list).expect("no throw")));
        }
        let mut list = vec![DuelAction::Phase(action::Phase { phase: neue_core::board::board_card::DuelPhase::Main1 })];
        list.extend_from_slice(&actions[k..]);
        checks.push(json!(DuelReach::check(&s, 0, &list).expect("no throw")));
    }
    let views: Vec<Value> =
        [None, Some(0), Some(1)].iter().map(|viewer| written(&DuelView::of(&s, *viewer, 9).expect("a view"))).collect();
    json!({ "refusals": refusals, "checks": checks, "views": views })
}

/// The settings of a duel as Kotlin's defaults have them.
fn prefs() -> DuelPrefs {
    kotlinx::decode("{}", &DuelCodec::JSON).expect("the defaults")
}

fn view_walk(input: &Value) -> Value {
    let header: DuelHeader = read(field(input, "game"));
    let start = DuelGame::start(&header, 0).expect("starts");
    let secret = header.seed;
    let steps: Vec<(DuelAction, Option<i32>)> = field(input, "steps")
        .as_array()
        .expect("steps")
        .iter()
        .map(|step| {
            (read(field(step, "a")), step.get("by").and_then(Value::as_i64).map(|b| i32::try_from(b).expect("an Int")))
        })
        .collect();
    let mut s = start.state.clone();
    let mut answers = Vec::new();
    for (a, by) in &steps {
        let hashes: Vec<String> = [None, Some(0), Some(1)]
            .iter()
            .map(|viewer| Provenance::view_hash(&s, *viewer, secret).expect("a view"))
            .collect();
        let refusals: Vec<Option<&str>> = (0..2).map(|seat| DuelReach::refusal(&s, seat, a)).collect();
        let hidden: Vec<String> = s
            .cards
            .uids()
            .iter()
            .map(|u| {
                let hidden = (0..2).filter(|seat| DuelReach::hidden(&s, *u, *seat)).count();
                (hidden + 10 * (0..2).filter(|seat| DuelReach::in_hand_or_deck(&s, *u, *seat)).count()).to_string()
            })
            .collect();
        let on_chain: Vec<i32> = s.cards.uids().iter().copied().filter(|u| DuelSight::on_chain(&s, *u)).collect();
        answers
            .push(json!({ "hashes": hashes, "refusals": refusals, "hidden": hidden.join(","), "onChain": on_chain }));
        if let Ok(Outcome::Ok(next)) = rules::apply(&s, a, *by) {
            s = next;
        }
    }
    let views: Vec<Value> = [None, Some(0), Some(1)]
        .iter()
        .map(|viewer| sha(&text_of(&DuelView::of(&s, *viewer, secret).expect("a view"))))
        .collect();
    let actions: Vec<DuelAction> = steps.iter().map(|(a, _)| a.clone()).collect();
    let check: Vec<Value> = (0..2)
        .map(|seat| match DuelReach::check(&start.state, seat, &actions) {
            Ok(why) => json!(why),
            Err(_) => json!("throws"),
        })
        .collect();
    json!({ "answers": answers, "views": views, "check": check })
}
