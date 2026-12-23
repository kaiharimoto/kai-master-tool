//! `core/duel/mapper/MapperReport.kt`: what Ai is told of a deck's mapper files, the library as a query ranks it, one
//! board in full, the starter table and a run's counts, in the Mapper's words. The starter table's file (`StarterRun`)
//! is the Mapper's store; its rows, side and whether it stopped are taken here as they are.
//!
//! Parity lane: `mapper-view`.

use crate::duel::effects::goldfish::words;
use crate::kotlin;

use super::board_library::{BoardEntry, BoardLibrary};
use super::board_query::{self, BoardPreset};
use super::mapper::MapperRun;
use super::mapper_words;
use super::starter_table::Row;

const STARTERS_SAID: usize = 6;
const ROWS_SAID: usize = 30;

fn side(first: bool) -> &'static str {
    if first { "going first" } else { "going second" }
}

fn count(n: usize) -> String {
    words::count(i32::try_from(n).expect("a count"))
}

/// `oneDecimal(x)`: a tenth at most, "2" or "0.5".
fn one_decimal(x: f64) -> String {
    let t = kotlin_long((x * 10.0).round_ties_even());
    if t % 10 == 0 {
        (t / 10).to_string()
    } else {
        let s = format!("{}.{}", t / 10, (t % 10).abs());
        if t < 0 && t / 10 == 0 { format!("-{s}") } else { s }
    }
}

/// `Double.toLong()`: towards zero, saturating, a NaN 0.
fn kotlin_long(x: f64) -> i64 {
    if x.is_nan() {
        0
    } else if x >= 9_223_372_036_854_775_807.0 {
        i64::MAX
    } else if x <= -9_223_372_036_854_775_808.0 {
        i64::MIN
    } else {
        kotlin::round_to_long(x.trunc())
    }
}

/// `Long.toDouble()` for a count of milliseconds, exact below 2^53.
fn long_to_double(x: i64) -> f64 {
    let hi = i32::try_from(x >> 32).unwrap_or(if x < 0 { i32::MIN } else { i32::MAX });
    let lo = u32::try_from(x & 0xffff_ffff).expect("32 bits");
    f64::from(hi) * 4_294_967_296.0 + f64::from(lo)
}

/// `library(lib, run, preset, limit, name)`: the library ranked by `preset`, the first `limit` boards.
#[must_use]
pub fn library(
    lib: &BoardLibrary,
    run: Option<&MapperRun>,
    preset: &BoardPreset,
    limit: usize,
    name: &dyn Fn(i32) -> String,
) -> String {
    let side = side(lib.first);
    if lib.boards.is_empty() {
        return format!(
            "The library {side} is empty: map the starter table (mapper_starters run) or deal hands (mapper_map)."
        );
    }
    let ranked = board_query::rank(&lib.boards, preset);
    let stale = lib.boards.iter().filter(|b| b.stale).count();
    let mut out = format!("The library {side}: {} boards from {} runs", count(lib.boards.len()), lib.runs);
    if stale > 0 {
        out.push_str(&format!(
            ", {} stale since the deck or its effects changed (left out unless asked)",
            count(stale)
        ));
    }
    out.push_str(". ");
    out.push_str(&query(preset, name));
    out.push_str(": ");
    out.push_str(&format!(
        "{} pass, {} on the Pareto front.",
        count(ranked.len()),
        ranked.iter().filter(|r| r.front).count()
    ));
    let counted = run.filter(|r| r.hands > 0 && r.deck == lib.deck && r.library == lib.library);
    match counted {
        None => {
            out.push_str(" No run has counted this deck's hands as it is: deal some with mapper_map for the shares.");
        }
        Some(c) => {
            let inc = c.incomplete();
            out.push_str(&format!(
                " Shares are of {} hands dealt from seed {}{}; scripts library {}.",
                words::count(c.hands),
                c.seed,
                if inc > 0 {
                    format!(", {} of them not searched to the end (shares are at least)", words::count(inc))
                } else {
                    String::new()
                },
                lib.library
            ));
        }
    }
    for (i, r) in ranked.iter().take(limit).enumerate() {
        out.push_str(&format!("\n{}. [{}]", i + 1, r.entry.key));
        if r.front {
            out.push_str(" front");
        }
        out.push_str(&format!(
            " score {} \u{2014} {}",
            one_decimal(r.score),
            mapper_words::traits(&r.entry.traits, None)
        ));
        out.push_str(&format!("\n   {}", mapper_words::cards(&r.entry.cards, name)));
        if let Some(c) = counted {
            out.push_str(&format!("\n   At least this much: {}", mapper_words::share(&c.at_least(&r.entry.traits))));
        }
        if let Some(l) = r.entry.lines.first() {
            out.push_str(&format!("\n   Cheapest line: {}", mapper_words::line(l, name)));
        }
        if !r.unmeasured.is_empty() {
            out.push_str(&format!(
                "\n   Not measured: {}",
                r.unmeasured.iter().map(|h| mapper_words::head(h, None)).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if ranked.len() > limit {
        out.push_str(&format!("\n\u{2026} {} more pass.", ranked.len() - limit));
    }
    out
}

/// `query(preset, name)`: the query in words.
#[must_use]
pub fn query(preset: &BoardPreset, name: &dyn Fn(i32) -> String) -> String {
    let mut parts: Vec<String> = Vec::new();
    let w: Vec<&(String, f64)> = preset.weights.0.iter().filter(|(_, x)| *x != 0.0 && x.is_finite()).collect();
    if w.is_empty() {
        parts.push("no weights (the front reads interruptions, negates, removal and hand traps kept)".to_string());
    } else {
        parts.push(format!(
            "weights {}",
            w.iter()
                .map(|(h, x)| format!("{} \u{d7}{}", kotlin::lowercase(&mapper_words::head(h, None)), one_decimal(*x)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    for f in &preset.filters {
        let h = kotlin::lowercase(&mapper_words::head(&f.head, None));
        parts.push(match (f.min, f.max) {
            (Some(lo), Some(hi)) => format!("{h} {}\u{2013}{}", one_decimal(lo), one_decimal(hi)),
            (Some(lo), None) => format!("at least {} {h}", one_decimal(lo)),
            (None, Some(hi)) => format!("at most {} {h}", one_decimal(hi)),
            (None, None) => h,
        });
    }
    if !preset.uses.is_empty() {
        parts.push(format!("uses {}", preset.uses.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ")));
    }
    if !preset.avoids.is_empty() {
        parts.push(format!("avoids {}", preset.avoids.iter().map(|c| name(*c)).collect::<Vec<_>>().join(", ")));
    }
    if preset.stale {
        parts.push("stale boards included".to_string());
    }
    let lead = if kotlin::is_blank(&preset.name) {
        String::new()
    } else {
        format!("Preset \u{201c}{}\u{201d}, ", preset.name)
    };
    format!("{lead}{}", parts.join("; "))
}

/// `board(e, run, name)`: one board in full.
#[must_use]
pub fn board(e: &BoardEntry, run: Option<&MapperRun>, name: &dyn Fn(i32) -> String) -> String {
    let mut out = format!("Board [{}]", e.key);
    if e.stale {
        out.push_str(" (stale: the deck or its effects changed and no run has reached it since)");
    }
    out.push_str(&format!("\n{}", mapper_words::cards(&e.cards, name)));
    out.push_str(&format!(
        "\n{}; {} in the GY, {} banished",
        mapper_words::traits(&e.traits, None),
        e.traits.gy,
        e.traits.banished
    ));
    if let Some(r) = run.filter(|r| r.hands > 0) {
        out.push_str(&format!("\nAt least this much: {}", mapper_words::share(&r.at_least(&e.traits))));
    }
    out.push_str("\nLines (cheapest first):");
    for (i, l) in e.lines.iter().enumerate() {
        out.push_str(&format!("\n{}. {}", i + 1, mapper_words::line(l, name)));
    }
    if e.lines.is_empty() {
        out.push_str(" none play on the deck as it is.");
    }
    let starters: Vec<String> = e
        .starters
        .iter()
        .take(STARTERS_SAID)
        .map(|s| s.iter().map(|c| name(*c)).collect::<Vec<_>>().join(" + "))
        .collect();
    out.push_str(&format!("\nStarters that reach it: {}", starters.join("; ")));
    if e.starters.len() > STARTERS_SAID {
        out.push_str(&format!("; \u{2026} {} more", e.starters.len() - STARTERS_SAID));
    }
    out
}

/// `starters(t, lib, card, name)`: the starter table, its rows, side and whether it stopped given.
#[must_use]
pub fn starters(
    rows_all: &[Row],
    first: bool,
    stopped: bool,
    lib: &BoardLibrary,
    card: Option<i32>,
    name: &dyn Fn(i32) -> String,
) -> String {
    let rows: Vec<&Row> = rows_all.iter().filter(|r| card.is_none_or(|c| r.cards.contains(&c))).collect();
    let mut out = format!(
        "The starter table {}: {} cards alone and {} pairs",
        side(first),
        rows_all.iter().filter(|r| r.cards.len() == 1).count(),
        rows_all.iter().filter(|r| r.cards.len() == 2).count()
    );
    if stopped {
        out.push_str(" (stopped before the end)");
    }
    out.push('.');
    let best = |keys: &[String]| -> Option<&BoardEntry> {
        let mut top: Option<&BoardEntry> = None;
        for e in keys.iter().filter_map(|k| lib.by_key(k)) {
            let key = |x: &BoardEntry| (x.traits.interruptions, x.traits.negates, x.traits.hand);
            if top.is_none_or(|t| key(t) < key(e)) {
                top = Some(e);
            }
        }
        top
    };
    let text = |r: &Row| r.cards.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    let mut shown: Vec<&Row> = rows.clone();
    shown.sort_by(|a, b| {
        a.cards
            .len()
            .cmp(&b.cards.len())
            .then(
                (-best(&a.ends).map_or(-1, |e| e.traits.interruptions))
                    .cmp(&-best(&b.ends).map_or(-1, |e| e.traits.interruptions)),
            )
            .then_with(|| kotlin::compare(&text(a), &text(b)))
    });
    shown.retain(|r| r.cards.len() == 1 || !r.together.is_empty() || card.is_some());
    for r in shown.iter().take(ROWS_SAID) {
        out.push_str(&format!("\n- {}: ", r.cards.iter().map(|c| name(*c)).collect::<Vec<_>>().join(" + ")));
        out.push_str(&format!("{}{}", count(r.ends.len()), if r.ends.len() == 1 { " board" } else { " boards" }));
        if r.cards.len() == 2 {
            out.push_str(&format!(", {} neither card makes alone", r.together.len()));
        }
        out.push_str(&format!(", opened in {} of hands", words::pct(r.odds)));
        if !r.complete {
            out.push_str(", not searched to the end");
        }
        let keys = if r.cards.len() == 2 && !r.together.is_empty() { &r.together } else { &r.ends };
        if let Some(b) = best(keys) {
            out.push_str(&format!("; best: {}", mapper_words::traits(&b.traits, None)));
        }
    }
    if shown.len() > ROWS_SAID {
        out.push_str(&format!("\n\u{2026} {} more rows.", shown.len() - ROWS_SAID));
    }
    let idle = rows_all.iter().filter(|r| r.cards.len() == 2 && r.together.is_empty()).count();
    if card.is_none() && idle > 0 {
        out.push_str(&format!("\n{} pairs make nothing either card does not make alone.", count(idle)));
    }
    out
}

/// `run(r)`: a run in a few lines.
#[must_use]
pub fn run(r: &MapperRun) -> String {
    let mut out = format!("Dealt {} hands {} from seed {}", words::count(r.hands), side(r.first), r.seed);
    out.push_str(&format!(": {} maps, {} kinds of board, ", count(r.parts.len()), count(r.traits.len())));
    out.push_str(&format!("{} boards new to the library", count(r.added.len())));
    // `moves.toInt()`: the low 32 bits.
    let moves = u32::try_from(r.moves & 0xffff_ffff).expect("32 bits").cast_signed();
    let seconds = long_to_double(r.ms) / 1000.0;
    out.push_str(&format!(", {} engine moves in {} s.", words::count(moves), one_decimal(seconds)));
    if r.stopped {
        out.push_str(" Stopped before the end: the hands not mapped are left out.");
    }
    let inc = r.incomplete();
    if inc > 0 {
        out.push_str(&format!(
            " {} hands were not searched to the end: their shares are at least what they say.",
            words::count(inc)
        ));
    }
    out
}
