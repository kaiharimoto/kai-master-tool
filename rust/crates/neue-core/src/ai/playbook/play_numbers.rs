//! The numbers of a playbook's entry, held to what computed them: the one rule for what Ai writes and for a unit's draft.

use super::playbook::Play;
use crate::ai::evidence::evidence::{self, LINE_REACH, Source, Verdict};
use crate::ai::evidence::numbers;
use crate::ai::swarm::keep::keep_gates::{self, text};
use crate::json;
use crate::kotlin;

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

/// The sentences of `now` from the first that does not stand in `was`, field by field: a sentence is about what was said before it, so its number
/// stands only where all of that stands too.
fn new_words(now: &Play, was: &Play) -> String {
    let (now, was) = (keep_gates::fields(now), keep_gates::fields(was));
    let new = now.iter().zip(&was).flat_map(|(now, was)| {
        let (now, was) = (evidence::sentences(now), evidence::sentences(was));
        let stand = now.iter().zip(&was).take_while(|(a, b)| a == b).count();
        now.into_iter().skip(stand)
    });
    new.collect::<Vec<_>>().join("\n")
}

/// Whether `s` may say something of `p`: the rate measured of one line is no other entry's.
fn is_of(s: &Source, p: &Play) -> bool {
    let item = || json::parse(&s.input).ok().and_then(|i| i.as_object()?.get("item")?.content().map(str::to_string));
    s.tool != LINE_REACH || item().is_some_and(|item| kotlin::equals_ignore_case(&item, &format!("p:{}", p.id)))
}

/// `p` judged against `sources` at `now`, `before` being the entry it takes the place of. A sentence that stood in that keeps its numbers while the
/// entry is about the same thing and nothing before it is another: they were computed when it was written, in a conversation that may be long over.
#[must_use]
pub fn judge(p: &Play, before: Option<&Play>, sources: &[Source], deck: &str, now: i64) -> Verdict {
    let (words, was) = (text(p), before.map(text).unwrap_or_default());
    if before.is_some() && was == words {
        return Verdict::Words;
    }
    // Whose number it is may stand in another sentence than the number: with that gone it is a number of nobody's.
    let said = |of: fn(&str) -> bool| !of(&was) || of(&words);
    let stands = |b: &&Play| same_subject(b, p) && said(numbers::is_estimate) && said(evidence::attributed);
    let new = before.filter(stands).map_or_else(|| words.clone(), |b| new_words(p, b));
    let sources: Vec<Source> = sources.iter().filter(|s| is_of(s, p)).cloned().collect();
    evidence::judged(&words, &new, &sources, deck, now, &[], &|_| false)
}
