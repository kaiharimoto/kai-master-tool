//! `core/duel/mapper/MapperWords.kt`: only the words the Mapper's report, its view and the stress tests' words borrow:
//! a trait's name, a board's measures and cards, a share, a move and a line. The page's own words are R7's.
//!
//! Parity lanes: `mapper-stress`, `mapper-view`.

use crate::board::board_card::DuelPhase;
use crate::duel::effects::goldfish::words;
use crate::kotlin;

use super::board_read::{BoardCards, BoardTraits, THROUGH};
use super::map_line::{MapLine, MapStep};
use super::mapper::Share;
use super::stress::stress_suite;

/// `DuelPhase.label`.
pub(crate) fn phase_label(p: DuelPhase) -> &'static str {
    p.label()
}

/// `head(h, name)`: a trait's name as the page shows it; a stress key names its cards through `name` when given.
#[must_use]
pub fn head(h: &str, name: Option<&dyn Fn(i32) -> String>) -> String {
    match h {
        "interruptions" => "Interruptions".to_string(),
        "negates" => "Negates".to_string(),
        "removal" => "Removal".to_string(),
        "bodies" => "Bodies".to_string(),
        "set" => "Set".to_string(),
        "hand" => "Kept in hand".to_string(),
        "gy" => "In the GY".to_string(),
        "banished" => "Banished".to_string(),
        "handInterruptions" => "Hand traps kept".to_string(),
        _ => match h.strip_prefix(THROUGH) {
            Some(k) => format!("Through {}", through(k, name)),
            None => h.to_string(),
        },
    }
}

/// `short(h, name)`: a trait's name over a narrow column.
#[must_use]
pub fn short(h: &str, name: Option<&dyn Fn(i32) -> String>) -> String {
    let known = match h {
        "interruptions" => "Int",
        "negates" => "Neg",
        "removal" => "Rem",
        "bodies" => "Bod",
        "set" => "Set",
        "hand" => "Hand",
        "gy" => "GY",
        "banished" => "Ban",
        "handInterruptions" => "HT",
        _ => {
            let Some(key) = h.strip_prefix(THROUGH) else { return h.to_string() };
            return name.map_or_else(|| key.to_string(), |n| stress_suite::short(key, n));
        }
    };
    known.to_string()
}

/// `through(key, name)`: a stress key in words, through `name` when given.
#[must_use]
pub fn through(key: &str, name: Option<&dyn Fn(i32) -> String>) -> String {
    name.map_or_else(|| key.to_string(), |n| stress_suite::words(key, n))
}

fn plural(n: i32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `traits(t, name)`: what a board measures in a sentence.
#[must_use]
pub fn traits(t: &BoardTraits, name: Option<&dyn Fn(i32) -> String>) -> String {
    let mut out = plural(t.interruptions, "interruption", "interruptions");
    if t.interruptions > 0 {
        let mut parts: Vec<String> = Vec::new();
        if t.negates > 0 {
            parts.push(plural(t.negates, "negate", "negates"));
        }
        if t.removal > 0 {
            parts.push(format!("{} removal", t.removal));
        }
        if !parts.is_empty() {
            out.push_str(&format!(" ({})", parts.join(", ")));
        }
    }
    out.push_str(&format!(", {}", plural(t.bodies, "body", "bodies")));
    if t.set > 0 {
        out.push_str(&format!(", {} set", t.set));
    }
    out.push_str(&format!(", {} kept in hand", t.hand));
    if t.hand_interruptions > 0 {
        out.push_str(&format!(" ({})", plural(t.hand_interruptions, "hand trap", "hand traps")));
    }
    let mut keys: Vec<(&String, &i32)> = t.through.iter().collect();
    keys.sort_by(|a, b| kotlin::compare(a.0, b.0));
    for (k, n) in keys {
        out.push_str(&format!("; through {}: {}", through(k, name), plural(*n, "interruption", "interruptions")));
    }
    out
}

/// `cards(c, name)`: "Field: A, B (under it: C), Token ×2 · Set: 2 · Hand: D · GY: E".
#[must_use]
pub fn cards(c: &BoardCards, name: &dyn Fn(i32) -> String) -> String {
    let under: Vec<(Option<i32>, Vec<i32>)> = c
        .under
        .iter()
        .map(|s| {
            let (host, mats) = s.split_once(':').map_or((s.as_str(), ""), |(h, m)| (h, m));
            let mats: Vec<i32> = kotlin::split(mats, '+').filter_map(kotlin::to_int_or_null).collect();
            (kotlin::to_int_or_null(host), mats)
        })
        .collect();
    let under_of = |m: i32| under.iter().rev().find(|(h, _)| *h == Some(m)).map(|(_, v)| v.clone()).unwrap_or_default();
    let mut field: Vec<String> = c
        .monsters
        .iter()
        .filter(|m| **m != 0)
        .map(|m| {
            let mats = under_of(*m);
            if mats.is_empty() {
                name(*m)
            } else {
                format!("{} (under it: {})", name(*m), mats.iter().map(|x| name(*x)).collect::<Vec<_>>().join(", "))
            }
        })
        .collect();
    let mut tokens: Vec<(String, i32)> = Vec::new();
    for t in &c.tokens {
        match tokens.iter_mut().find(|(k, _)| k == t) {
            Some(e) => e.1 += 1,
            None => tokens.push((t.clone(), 1)),
        }
    }
    field.extend(tokens.into_iter().map(|(t, n)| if n > 1 { format!("{t} \u{d7}{n}") } else { t }));
    field.extend(c.set_monsters.iter().map(|_| "a set monster".to_string()));
    field.extend(c.spells.iter().map(|x| name(*x)));
    let names = |v: &[i32]| v.iter().map(|x| name(*x)).collect::<Vec<_>>().join(", ");
    let mut out = vec![format!("Field: {}", if field.is_empty() { "nothing".to_string() } else { field.join(", ") })];
    if !c.set.is_empty() {
        out.push(format!("Set: {}", names(&c.set)));
    }
    if !c.hand.is_empty() {
        out.push(format!("Hand: {}", names(&c.hand)));
    }
    if !c.gy.is_empty() {
        out.push(format!("GY: {}", names(&c.gy)));
    }
    if !c.banished.is_empty() {
        out.push(format!("Banished: {}", names(&c.banished)));
    }
    out.join(" \u{b7} ")
}

/// `share(s)`: "41.2 % of 1,000 hands (95 %: 38.2–44.3 %)"; "no run has counted it" for none.
#[must_use]
pub fn share(s: &Share) -> String {
    if s.of == 0 {
        "no run has counted it".to_string()
    } else {
        format!("{} of {} hands (95 %: {})", words::pct(s.share()), words::count(s.of), words::interval(s.hits, s.of))
    }
}

/// `step(s, name)`: one move in words.
#[must_use]
pub fn step(s: &MapStep, name: &dyn Fn(i32) -> String) -> String {
    let card = s.card.map_or_else(|| "a card".to_string(), name);
    match s.kind.as_str() {
        "a" => format!("Activate {card}"),
        "n" => format!("Normal Summon {card}"),
        "s" => format!("Set {card}"),
        "p" => format!("Summon {card} by its procedure"),
        "f" => DuelPhase::ENTRIES.iter().copied().find(|p| p.serial_name() == s.what).map_or_else(
            || "To another phase".to_string(),
            |p| {
                let label = phase_label(p);
                if label.starts_with("Main") { format!("To {label}") } else { format!("To the {label} Phase") }
            },
        ),
        "x" => "Pass".to_string(),
        "r" => "Resolve the chain".to_string(),
        _ => "A move this version cannot read".to_string(),
    }
}

/// `line(l, name)`: "From A + B: Normal Summon A, Activate A, …; 1 card Set at the end".
#[must_use]
pub fn line(l: &MapLine, name: &dyn Fn(i32) -> String) -> String {
    let starter: Vec<String> = l.starter().iter().map(|c| name(*c)).collect();
    let moves: Vec<String> = l.steps.iter().filter(|s| s.kind != "x" && s.kind != "r").map(|s| step(s, name)).collect();
    let mut out = format!(
        "From {}: {}",
        starter.join(" + "),
        if moves.is_empty() { "nothing played".to_string() } else { moves.join(", ") }
    );
    if !l.sets.is_empty() {
        let n = i32::try_from(l.sets.len()).expect("a few");
        out.push_str(&format!("; {} Set at the end", plural(n, "card", "cards")));
    }
    out
}
