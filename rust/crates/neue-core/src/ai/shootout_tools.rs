//! `core/ai/ShootoutTools.kt`: Shootout's tools for Ai, the lists a judging request and a deck's reading offer, and how
//! sure Ai said it was ([`sure`]).
//!
//! Parity lane: `ai-catalogue`.

use crate::json::{Element, Object};
use crate::kotlin;

use super::tool_spec::{ToolGroup, ToolSpec, schema};

/// `ShootoutTools.JUDGING`: the tools a judging request offers.
pub const JUDGING: &[&str] = &["shootout_judge"];

/// `ShootoutTools.READING`: the tools the deck's reading offers.
pub const READING: &[&str] = &["shootout_priors"];

fn state() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "shootout_state",
        &["Shootout (09): the deck and the target the page is on (the deck alone, or an opponent of its web), the trials kept ", "(the person's blind answers, Ai's, the person's after seeing Ai's), the rubric, and the trust panel — per kind of hand ", "Ai's agreement with the person's blind answers and its range, which kinds it may judge alone, the audits, how much ", "of the data is Ai's and what Ai's answers moved. Read it before writing the rubric."].concat(),
        schema(|_| {}),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn judge() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "shootout_judge",
        &["Shootout (09): your answer to the hand you were asked to judge. A rating: answer 1–5 (1 clear win or plays through, ", "2 lean win, 3 coin flip, 4 lean loss, 5 clear loss or bricks). A comparison: prefer left or right. sure: 0–1, how likely ", "the person's own answer is within one step of yours — be honest, it is scored. why: one line. question: optional, one ", "short question you would ask the person if they answer differently. Call it once per hand."].concat(),
        schema(|b| {
            b.string("answer", "A rating: 1 to 5, or its words (clear win … clear loss)", false);
            b.enumeration("prefer", "A comparison: the hand the person would rather open with", &["left", "right"], false);
            b.any("sure", "How sure you are, 0 to 1", true);
            b.string("why", "One line: what decided it", true);
            b.string("question", "One short question for the person, if they answer differently", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn rubric() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "shootout_rubric",
        &["Shootout (09): the rubric for the matchup on the page — how the person judges it, in short entries (\"A starter and a hand ", "trap beats their turn one unless it is Ash-only\"). read; add {text}; replace {old_text, text}; remove {old_text}. Each ", "entry one rule in the person's terms. A number in it (a percentage, odds) must come from a tool in this conversation or ", "the person's words, else write it without the number or mark it (estimate). The person reviews every change at the end."].concat(),
        schema(|b| {
            b.enumeration("action", "What to do", &["read", "add", "replace", "remove"], true);
            b.string("text", "add, replace: the entry", false);
            b.string("old_text", "replace, remove: a unique part of the entry", false);
        }),
        ToolGroup::Memory,
    );
    spec.phase = 3;
    spec
}

fn results() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "shootout_results",
        &["Shootout (09): the results for the deck and target on the page, read from the person's own answers — each situation's ", "win rate over real hands, whether to go first or second when the roll is won, how much is settled, the calls (clear ", "of zero at 95 % with every card counted), and per card and situation its worth per copy in the opening hand, as the ", "turn's draw going second, and one more copy's, each with its 95 % range and the hands behind it; pairs that matter. ", "A card no hand has shown is unrated. Look-only."].concat(),
        schema(|_| {}),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn what_if() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "shootout_whatif",
        &["Shootout (09): what a change to the deck does to each situation's win rate, read off the model of the person's answers ", "on the same hands — one copy of `from` made `to` (a swap), one more `to` (from left out: in any other card's place), ", "or one fewer `from` (to left out). Both are cards Shootout has rated for this deck (a name or passcode). Look-only: ", "nothing in the deck changes."].concat(),
        schema(|b| {
            b.string("from", "The card a copy is taken from, or leave out for one more of `to`", false);
            b.string("to", "The card the copy becomes, or leave out for one fewer of `from`", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn priors() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "shootout_priors",
        &["Shootout (09): your reading of the deck before any hand, when Shootout asks for it — where the ratings start, which the ", "person's answers then move. roles: only for a deck with no groups, every card's role (2 to 8 roles). leans: each role's ", "lean, -2 hurts a lot … 2 helps a lot, against an average card of the deck, one line why. pairs: up to 12 pairs of the ", "deck's cards that likely work together or get in each other's way, one line why. summary: one line on how the deck ", "wins. Cards by name as listed. Call it once."].concat(),
        schema(|b| {
            b.objects("roles", "Only when the deck has no groups: every card and its role", false, |b| {
                b.string("card", "The card's name as listed", true);
                b.string("role", "Its role: a short name a player uses", true);
            });
            b.objects("leans", "Each role's lean", true, |b| {
                b.string("role", "The role", true);
                b.integer("step", "-2 hurts a lot, -1 hurts, 0 neither, 1 helps, 2 helps a lot", true, Some(-2), Some(2));
                b.string("why", "One line", true);
            });
            b.objects("pairs", "Pairs that likely work together or get in each other's way", false, |b| {
                b.string("a", "A card's name", true);
                b.string("b", "The other card's name", true);
                b.string("why", "One line", true);
            });
            b.string("summary", "One line: how the deck wins", true);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

/// `ShootoutTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![state(), judge(), rubric(), results(), what_if(), priors()]
}
/// `ShootoutTools.sure(input)`: how sure Ai said it was, read leniently ("0.8", 80, "80%"), held to 0..1; none when it
/// is not a number.
#[must_use]
pub fn sure(input: &Object) -> Option<f64> {
    let p = input.get("sure").filter(|e| matches!(e, Element::Primitive { .. } | Element::Null))?;
    let x = p.content().and_then(kotlin::to_double_or_null).or_else(|| match p {
        Element::Primitive { content, .. } => {
            let t = kotlin::trim(content);
            kotlin::to_double_or_null(kotlin::trim(t.strip_suffix('%').unwrap_or(t)))
        }
        _ => None,
    })?;
    let y = if x > 1.0 { x / 100.0 } else { x };
    // `coerceIn`: a NaN stays one, and so does -0.0, as `f64::clamp` keeps them.
    Some(y.clamp(0.0, 1.0))
}
