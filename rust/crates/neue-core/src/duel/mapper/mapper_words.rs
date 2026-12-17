//! `core/duel/mapper/MapperWords.kt`: only the words the stress tests' words borrow: a trait's name and a move. The
//! page's own words are R7's.
//!
//! Parity lane: `mapper-stress`.

use crate::board::board_card::DuelPhase;

use super::board_read::THROUGH;
use super::map_line::MapStep;
use super::stress::stress_suite;

/// `DuelPhase.label`.
pub(crate) fn phase_label(p: DuelPhase) -> &'static str {
    match p {
        DuelPhase::Draw => "Draw",
        DuelPhase::Standby => "Standby",
        DuelPhase::Main1 => "Main 1",
        DuelPhase::Battle => "Battle",
        DuelPhase::Main2 => "Main 2",
        DuelPhase::End => "End",
    }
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

/// `through(key, name)`: a stress key in words, through `name` when given.
#[must_use]
pub fn through(key: &str, name: Option<&dyn Fn(i32) -> String>) -> String {
    name.map_or_else(|| key.to_string(), |n| stress_suite::words(key, n))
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
