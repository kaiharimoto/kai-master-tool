//! The numbers of a playbook's entry, held to what computed them: the one rule for what Ai writes and for a unit's draft.

use super::playbook::Play;
use crate::ai::evidence::evidence::{self, Source, Verdict};
use crate::ai::evidence::numbers;
use crate::ai::swarm::keep::keep_gates::text;

/// Whether both are about the same thing: a number said of a line is none of another line's.
fn same_subject(a: &Play, b: &Play) -> bool {
    let bare = |p: &Play| {
        let empty = Play::new(&p.id, p.kind, &p.title);
        Play {
            cards: p.cards.clone(),
            needs: p.needs.clone(),
            steps: p.steps.clone(),
            end_board: p.end_board.clone(),
            situation: p.situation.clone(),
            choice: p.choice.clone(),
            against: p.against.clone(),
            against_id: p.against_id.clone(),
            going: p.going,
            ..empty
        }
    };
    bare(a) == bare(b)
}

/// `p` judged against `sources` at `now`, `before` being the entry it takes the place of. A sentence that stood in that keeps its numbers
/// while the entry is about the same thing: they were computed when it was written, in a conversation that may be long over.
#[must_use]
pub fn judge(p: &Play, before: Option<&Play>, sources: &[Source], deck: &str, now: i64) -> Verdict {
    let (words, was) = (text(p), before.map(text).unwrap_or_default());
    if before.is_some() && was == words {
        return Verdict::Words;
    }
    // Whose number it is may stand in another sentence than the number: with that gone it is a number of nobody's.
    let said = |of: fn(&str) -> bool| !of(&was) || of(&words);
    let stands = before.is_some_and(|b| same_subject(b, p)) && said(numbers::is_estimate) && said(evidence::attributed);
    let stood = if stands { was } else { String::new() };
    evidence::judged(&words, &stood, sources, deck, now, &[], &|_| false)
}
