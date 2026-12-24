//! `core/duel/mapper/MapperLines.kt`: a board the Mapper found, taught to Ai as a line of the deck's playbook, with the proof
//! it carries.
//!
//! Parity lane: `mapper-view`.

use crate::ai::playbook::playbook::{Check, Confidence, Going, Kind, MAPPER, Play, Source, Step, line_print};
use crate::ai::playbook::playbook_edits::Draft;

use super::board_library::BoardEntry;
use super::map_line::{MapLine, MapStep};
use super::mapper_words;

/// `ref(key, first)`: what a taught board is known by.
#[must_use]
pub fn reference(key: &str, first: bool) -> String {
    format!("mapper:{}:{key}", if first { "1st" } else { "2nd" })
}

fn take_units(s: &str, n: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(n).collect::<Vec<u16>>())
}

/// `draft(entry, line, name)`: the line as a playbook line, or none for a stale board or a line of no moves.
#[must_use]
pub fn draft(entry: &BoardEntry, line: &MapLine, name: &dyn Fn(i32) -> String) -> Option<Draft> {
    if entry.stale {
        return None;
    }
    let moves: Vec<&MapStep> =
        line.steps.iter().filter(|s| s.kind != "x" && s.kind != "r" && s.kind != "f" && s.card.is_some()).collect();
    if moves.is_empty() {
        return None;
    }
    let mut needs: Vec<String> = Vec::new();
    for c in line.starter() {
        let n = name(c);
        if !needs.contains(&n) {
            needs.push(n);
        }
    }
    let board = mapper_words::cards(&entry.cards, name);
    let field = board.split_once("Field: ").map_or(board.as_str(), |(_, rest)| rest);
    let field = field.split_once(" \u{b7}").map_or(field, |(before, _)| before);
    let traits = mapper_words::traits(&entry.traits, Some(name));
    let mut chars = traits.chars();
    let capital = chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect());
    let first = line.deal.first;
    Some(Draft {
        kind: Some(Kind::Line),
        title: Some(format!("From {}: {}", needs.join(" + "), take_units(field, 80))),
        body: Some(format!(
            "Found by the Gameplay Mapper on the written effects, going {}. {capital}.",
            if first { "first" } else { "second" }
        )),
        needs: Some(needs),
        steps: Some(moves.iter().map(|s| taught(s, name)).collect()),
        end_board: Some(board.clone()),
        going: Some(if first { Going::First } else { Going::Second }),
        sources: Some(vec![Source {
            ref_: reference(&entry.key, first),
            note: format!("Gameplay Mapper, run {}", entry.run),
        }]),
        confidence: Some(Confidence::Verified),
        ..Draft::default()
    })
}

/// A move as a step of the playbook's.
fn taught(s: &MapStep, name: &dyn Fn(i32) -> String) -> Step {
    let said = mapper_words::step(s, name);
    let verb = said.split(' ').next().unwrap_or("");
    Step { card: s.card.map(name).unwrap_or_default(), action: action_of(s, verb), result: String::new() }
}

/// `check(play, line, library, at, deck)`: the proof a taught line carries: the engine made it from the line's deal, on the
/// scripts of `library`, when `at`, on `deck`'s print as the deck was when the line was played again.
#[must_use]
pub fn check(play: &Play, line: &MapLine, library: &str, at: i64, deck: &str) -> Check {
    Check {
        tool: MAPPER.to_string(),
        at,
        seed: Some(line.deal.seed),
        note: "made by the engine from this hand on the written effects (untested scripts count as written)"
            .to_string(),
        entry: line_print(play),
        deck: deck.to_string(),
        library: library.to_string(),
        first: Some(line.deal.first),
        cards: Vec::new(),
    }
}

fn action_of(s: &MapStep, verb: &str) -> String {
    match s.kind.as_str() {
        "a" => "activate its effect".to_string(),
        "n" => "Normal Summon".to_string(),
        "s" => "Set".to_string(),
        "p" => "Summon it by its procedure".to_string(),
        _ => verb.to_string(),
    }
}
