//! The id of something kept under its moment, where two may be kept in one millisecond (`core/files/FreeId.kt`, B1269).

use neue_core::duel::ai::combos::{Combo, ComboBook};
use neue_core::duel::effects::goldfish::end_board::EndBoard;
use neue_core::duel::effects::goldfish::goldfish_result::GoldfishDoc;
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::mapper_files::MapperPresets;

/// `FreeId.at(now, taken, id)`: `id` of `now`; where `taken` says that something has it already, of the next moment that is free.
pub(crate) fn at(now: i64, taken: impl Fn(&str) -> bool, id: impl Fn(i64) -> String) -> String {
    let mut moment = now;
    loop {
        let own = id(moment);
        if !taken(&own) {
            return own;
        }
        moment = moment.wrapping_add(1);
    }
}

/// `ComboBook.fresh(c)`: `c` under an id nothing in `book` has.
pub(crate) fn combo(book: &ComboBook, c: Combo) -> Combo {
    let taken = |id: &str| book.combos.iter().any(|o| o.id == id);
    Combo { id: at(c.created, taken, |at| format!("c{at}")), ..c }
}

/// `putTarget(…, fresh = true)`: a new target of Ai's put in `doc`, under an id nothing there has.
pub(crate) fn target(doc: &GoldfishDoc, target: &EndBoard) -> GoldfishDoc {
    let taken = |id: &str| doc.targets.iter().any(|t| t.id == id);
    doc.put_target(&EndBoard { id: at(target.at, taken, |at| format!("ai-{at}")), ..target.clone() })
}

/// `putAiPreset(p)`'s own: `p` under an id none of `held` has, unless it has one.
pub(crate) fn preset(held: &MapperPresets, p: BoardPreset, now: i64) -> BoardPreset {
    if !p.id.is_empty() {
        return p;
    }
    BoardPreset { id: at(now, |id| held.by_id(id).is_some(), |at| format!("ai{at}")), ..p }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000;

    /// By the tools' own way in, a file is written between two and they seldom fall in one millisecond: `kept_at_once`.
    #[test]
    fn two_kept_in_one_millisecond_are_two() {
        let mut book = ComboBook::default();
        let mut doc = GoldfishDoc::default();
        let mut held = MapperPresets::default();
        for name in ["One", "Two", "Three"] {
            let line = Combo {
                id: String::new(),
                name: name.into(),
                deck_id: None,
                needs: Vec::new(),
                steps: vec!["d".into()],
                notes: String::new(),
                created: NOW,
            };
            book.combos.push(combo(&book, line));
            let board = EndBoard {
                id: String::new(),
                name: name.into(),
                deck: "d1".into(),
                all: Vec::new(),
                by: "ai".into(),
                at: NOW,
            };
            doc = target(&doc, &board);
            let query = BoardPreset { id: String::new(), name: name.into(), ..BoardPreset::default_preset() };
            held = held.put(preset(&held, query, NOW));
        }
        let combos: Vec<_> = book.combos.iter().map(|c| (c.name.as_str(), c.id.as_str())).collect();
        assert_eq!(combos, [("One", "c1000"), ("Two", "c1001"), ("Three", "c1002")]);
        let targets: Vec<_> = doc.targets.iter().map(|t| (t.name.as_str(), t.id.as_str())).collect();
        assert_eq!(targets, [("One", "ai-1000"), ("Two", "ai-1001"), ("Three", "ai-1002")]);
        let presets: Vec<_> = held.presets.iter().map(|p| (p.name.as_str(), p.id.as_str())).collect();
        assert_eq!(presets, [("One", "ai1000"), ("Two", "ai1001"), ("Three", "ai1002")]);
    }
}
