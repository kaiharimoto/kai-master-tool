//! `duel-stores`: the files the Mapper and the ladder keep, each read, written again and read by what the pages ask of it, in
//! the shapes `ParityDuelStores.kt` wrote Kotlin's answers.

use neue_core::duel::mapper::puzzle::map_puzzle;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet};
use neue_core::duel::mapper::{board_library, mapper};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::ladder::{self, LadderGame};
use serde_json::{Value, json};

use crate::course::text;
use crate::learn::asked;

/// A document as a tree: a map in it is written in its keys' order here, and as it came there.
fn tree(written: &str) -> Value {
    serde_json::from_str(written).expect("what was written is JSON")
}

/// A double by its bits, as the exporter says one.
fn bits(x: f64) -> Value {
    json!({ "bits": format!("{:016x}", x.to_bits()) })
}

fn ladder_book(text: &str) -> Value {
    // Kotlin's reader answers a file that does not read with an empty book; here none is, and the page leaves the file alone.
    let b = ladder::decode(text).unwrap_or_default();
    let g = LadderGame {
        seed: 3,
        players: vec!["a".into(), "b".into()],
        winner: Some(1),
        how: "lp".into(),
        turns: 4,
        bench: bench::print(&bench::kit()),
        at: 9,
        pairing: 2,
    };
    let seeds = |of: Vec<LadderGame>| of.into_iter().map(|g| g.seed).collect::<Vec<_>>();
    json!([
        ladder::FILE,
        b.version,
        b.encode().expect("a book is written"),
        b.with(g).encode().expect("a book is written"),
        seeds(b.on("x")),
        seeds(b.earlier_pairing()),
        b.games.iter().map(|g| [g.score("a").map(bits), g.score("b").map(bits)]).collect::<Vec<_>>()
    ])
}

fn library(text: &str) -> Option<Value> {
    let l = board_library::decode(text)?;
    Some(json!([
        tree(&l.encode().expect("a library is written")),
        l.boards.iter().map(|b| &b.key).collect::<Vec<_>>(),
        l.boards.iter().filter(|b| !b.stale).count(),
        l.keys
    ]))
}

fn run(text: &str) -> Option<Value> {
    let r = mapper::decode_run(text)?;
    Some(json!([
        tree(&r.encode().expect("a run is written")),
        r.stale("p1", "l"),
        r.adopted(&["p1".to_string()], "p9").deck,
        r.incomplete(),
        r.parts.iter().map(|p| &p.ends).collect::<Vec<_>>()
    ]))
}

fn suite(text: &str) -> Option<Value> {
    let s = stress_suite::decode(text)?;
    let written = |s: &stress_suite::StressSuite| s.encode().expect("a suite is written");
    let set = StressSet {
        by: "ai".into(),
        why: "why".into(),
        share: Some(0.25),
        at: 3,
        ..StressSet::new(vec![900_000_009, 900_000_001])
    };
    let without: Vec<String> = s.sets.iter().map(|x| written(&s.remove(&x.key()))).collect();
    Some(json!([written(&s), written(&s.put(&set)), without]))
}

/// `duel-stores`.
pub fn duel_stores(input: &Value) -> Value {
    asked(input, |input| {
        let of = text(input, "text");
        match text(input, "op") {
            "ladder" => ladder_book(of),
            "puzzle" => json!(map_puzzle::decode(of).map(|p| {
                json!([
                    map_puzzle::encode(&p).expect("a puzzle is written"),
                    p.goal.words(&|c| format!("card {c}")),
                    p.record.entries.len(),
                    p.answer.as_ref().map(|a| &a.verdict)
                ])
            })),
            "library" => json!(library(of)),
            "run" => json!(run(of)),
            "suite" => json!(suite(of)),
            other => panic!("no such question: {other}"),
        }
    })
}
