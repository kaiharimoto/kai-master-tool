//! `core/duel/mapper/MapperLines.kt`: a board the Mapper found, taught to Ai as a line. The draft is here in the shape
//! the playbook's `PlaybookEdits.Draft` takes it; the playbook itself, and the proof a taught line carries (`check`,
//! which reads the playbook's `LinePrint`), are Ai's, R6.
//!
//! Parity lane: `mapper-view`.

use super::board_library::BoardEntry;
use super::map_line::{MapLine, MapStep};
use super::mapper_words;

/// `PlaybookEdits.Draft`, as the Mapper fills it: a line's title, body, needs, steps by card and action, the board it
/// ends on, the side of the turn, its source and its confidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// `kind`: always a line.
    pub kind: String,
    /// `title`.
    pub title: String,
    /// `body`.
    pub body: String,
    /// `needs`.
    pub needs: Vec<String>,
    /// `steps`: each card's name and what it does.
    pub steps: Vec<(String, String)>,
    /// `endBoard`.
    pub end_board: String,
    /// `going`: first or second.
    pub going: String,
    /// `sources`: each source's reference and label.
    pub sources: Vec<(String, String)>,
    /// `confidence`.
    pub confidence: String,
}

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
        kind: "LINE".to_string(),
        title: format!("From {}: {}", needs.join(" + "), take_units(field, 80)),
        body: format!(
            "Found by the Gameplay Mapper on the written effects, going {}. {capital}.",
            if first { "first" } else { "second" }
        ),
        needs,
        steps: moves
            .iter()
            .map(|s| {
                let said = mapper_words::step(s, name);
                let verb = said.split(' ').next().unwrap_or("").to_string();
                (name(s.card.expect("a card")), action_of(s, &verb))
            })
            .collect(),
        end_board: board.clone(),
        going: if first { "FIRST" } else { "SECOND" }.to_string(),
        sources: vec![(reference(&entry.key, first), format!("Gameplay Mapper, run {}", entry.run))],
        confidence: "VERIFIED".to_string(),
    })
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
