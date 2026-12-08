//! Reading the trace `EngineTraceTest` writes: tables as `DuelCodec` encodes them (defaults left out) and actions by their
//! serial names (`"t"`). Not timed.

use crate::rules::Action;
use crate::state::*;
use serde_json::Value;
use std::rc::Rc;

fn int(v: &Value, k: &str, d: i32) -> i32 {
    v.get(k).and_then(|x| x.as_i64()).map(|x| x as i32).unwrap_or(d)
}

fn opt_int(v: &Value, k: &str) -> Option<i32> {
    v.get(k).and_then(|x| x.as_i64()).map(|x| x as i32)
}

fn boolean(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}

fn string(v: &Value, k: &str, d: &str) -> Rc<str> {
    Rc::from(v.get(k).and_then(|x| x.as_str()).unwrap_or(d))
}

fn ints(v: &Value, k: &str) -> Vec<i32> {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.iter().map(|x| x.as_i64().unwrap() as i32).collect()).unwrap_or_default()
}

fn opt_ints(v: &Value, k: &str, n: usize) -> Vec<Option<i32>> {
    v.get(k)
        .and_then(|x| x.as_array())
        .map(|a| a.iter().map(|x| x.as_i64().map(|i| i as i32)).collect())
        .unwrap_or_else(|| vec![None; n])
}

pub fn pos(s: &str) -> Pos {
    match s {
        "FACE_UP_ATK" => Pos::FaceUpAtk,
        "FACE_UP_DEF" => Pos::FaceUpDef,
        "FACE_DOWN_DEF" => Pos::FaceDownDef,
        "FACE_DOWN_ATK" => Pos::FaceDownAtk,
        _ => panic!("position {s}"),
    }
}

fn phase(s: &str) -> Phase {
    match s {
        "DRAW" => Phase::Draw,
        "STANDBY" => Phase::Standby,
        "MAIN1" => Phase::Main1,
        "BATTLE" => Phase::Battle,
        "MAIN2" => Phase::Main2,
        "END" => Phase::End,
        _ => panic!("phase {s}"),
    }
}

fn zone_kind(s: &str) -> ZoneKind {
    match s {
        "MONSTER" => ZoneKind::Monster,
        "SPELL" => ZoneKind::Spell,
        "FIELD" => ZoneKind::Field,
        "EMZ" => ZoneKind::Emz,
        _ => panic!("zone {s}"),
    }
}

fn pile_kind(s: &str) -> PileKind {
    match s {
        "HAND" => PileKind::Hand,
        "DECK" => PileKind::Deck,
        "EXTRA" => PileKind::Extra,
        "GY" => PileKind::Gy,
        "BANISHED" => PileKind::Banished,
        _ => panic!("pile {s}"),
    }
}

fn place(v: &Value) -> Place {
    // A field typed `Place.Zone` (a token's) is written without its discriminator.
    match v["t"].as_str().unwrap_or("zone") {
        "zone" => Place::Zone { seat: int(v, "seat", 0), kind: zone_kind(v["kind"].as_str().unwrap()), index: int(v, "index", 0) },
        "pile" => Place::Pile { seat: int(v, "seat", 0), kind: pile_kind(v["kind"].as_str().unwrap()), at: opt_int(v, "at") },
        "under" => Place::Under { host: int(v, "host", 0), index: int(v, "index", -1) },
        "void" => Place::Void,
        t => panic!("place {t}"),
    }
}

pub fn state(v: &Value) -> DuelState {
    for k in ["opening", "chance", "window", "thinking", "proposal", "seen", "epoch", "chain", "arrows", "locks", "resolved", "attacks"] {
        if let Some(x) = v.get(k) {
            let empty = x.is_null() || x.as_array().map_or(false, |a| a.is_empty()) || x.as_object().map_or(false, |o| o.is_empty());
            assert!(empty, "a starting table with {k}: the port reads only dealt tables");
        }
    }
    let mut held: Vec<Rc<CardInst>> = Vec::new();
    for (_, c) in v["cards"].as_object().unwrap() {
        let owner = int(c, "owner", 0);
        let counters: Vec<(Rc<str>, i32)> =
            c.get("counters").and_then(|x| x.as_object()).map(|o| o.iter().map(|(k, n)| (Rc::from(k.as_str()), n.as_i64().unwrap() as i32)).collect()).unwrap_or_default();
        held.push(Rc::new(CardInst {
            uid: int(c, "uid", 0),
            code: int(c, "code", 0),
            owner,
            controller: int(c, "controller", owner),
            pos: c.get("pos").and_then(|x| x.as_str()).map(pos).unwrap_or(Pos::FaceDownDef),
            counters: Rc::new(counters),
            token: boolean(c, "token", false),
            name: c.get("name").and_then(|x| x.as_str()).map(Rc::from),
            under: Rc::new(ints(c, "under")),
            atk: opt_int(c, "atk"),
            def: opt_int(c, "def"),
            extra_deck: boolean(c, "extraDeck", false),
        }));
    }
    let seats: Vec<SeatState> = v
        .get("seats")
        .and_then(|x| x.as_array())
        .map(|a| a.to_vec())
        .unwrap_or_else(|| vec![Value::Object(Default::default()), Value::Object(Default::default())])
        .iter()
        .map(|s| SeatState {
            name: string(s, "name", ""),
            lp: int(s, "lp", 8000),
            hand: Rc::new(ints(s, "hand")),
            deck: Rc::new(ints(s, "deck")),
            extra: Rc::new(ints(s, "extra")),
            gy: Rc::new(ints(s, "gy")),
            banished: Rc::new(ints(s, "banished")),
            monsters: Rc::new(opt_ints(s, "monsters", ZONES)),
            spells: Rc::new(opt_ints(s, "spells", ZONES)),
            field: opt_int(s, "field"),
        })
        .collect();
    DuelState::new(
        CardMap::of(held),
        seats,
        opt_ints(v, "emz", 2),
        int(v, "turn", 1),
        int(v, "active", 0),
        v.get("phase").and_then(|x| x.as_str()).map(phase).unwrap_or(Phase::Draw),
        int(v, "nextUid", TOKEN_UIDS),
    )
}

pub fn action(v: &Value) -> Action {
    match v["t"].as_str().unwrap() {
        "move" => Action::Move { uid: int(v, "uid", 0), to: place(&v["to"]), pos: v.get("pos").and_then(|x| x.as_str()).map(pos), over: boolean(v, "over", false) },
        "draw" => Action::Draw { seat: int(v, "seat", 0), n: int(v, "n", 1) },
        "shuffle" => Action::Shuffle {
            seat: int(v, "seat", 0),
            pile: v.get("pile").and_then(|x| x.as_str()).map(pile_kind).unwrap_or(PileKind::Deck),
            salt: v.get("salt").and_then(|x| x.as_i64()).unwrap_or(0),
        },
        "pos" => Action::Position { uid: int(v, "uid", 0), pos: pos(v["pos"].as_str().unwrap()) },
        "counter" => Action::Counter { uid: int(v, "uid", 0), delta: int(v, "delta", 0), kind: string(v, "kind", "") },
        "token" => Action::Token {
            seat: int(v, "seat", 0),
            to: place(&v["to"]),
            pos: v.get("pos").and_then(|x| x.as_str()).map(pos).unwrap_or(Pos::FaceUpDef),
            code: int(v, "code", 0),
            name: string(v, "name", "Token"),
            atk: opt_int(v, "atk"),
            def: opt_int(v, "def"),
            uid: opt_int(v, "uid"),
        },
        "lp" => Action::Lp { seat: int(v, "seat", 0), delta: int(v, "delta", 0), set: opt_int(v, "set") },
        "phase" => Action::Phase(phase(v["phase"].as_str().unwrap())),
        "end" => Action::EndTurn,
        "lock" => Action::Lock { seat: int(v, "seat", 0), text: string(v, "text", ""), until: string(v, "until", "turn"), id: opt_int(v, "id") },
        "unlock" => Action::Unlock { id: int(v, "id", 0) },
        "chain" => Action::ChainAdd { seat: int(v, "seat", 0), uid: opt_int(v, "uid"), note: string(v, "note", ""), targets: Rc::new(ints(v, "targets")) },
        "resolve" => Action::ChainResolve,
        "clear" => Action::ChainClear,
        "negate" => Action::Negate { seat: int(v, "seat", 0), link: int(v, "link", 0) },
        "keep" => Action::Keep { uid: int(v, "uid", 0) },
        "target" => Action::Target { seat: int(v, "seat", 0), from: opt_int(v, "from"), to: Rc::new(ints(v, "to")), on: boolean(v, "on", true) },
        "attack" => Action::Attack { seat: int(v, "seat", 0), attacker: int(v, "attacker", 0), target: opt_int(v, "target") },
        "reveal" => Action::Reveal { seat: int(v, "seat", 0), uids: Rc::new(ints(v, "uids")), to: opt_int(v, "to") },
        "answer" => Action::Answer,
        "note" | "chat" | "ping" => Action::Social,
        t => panic!("action {t} is not in the port"),
    }
}
