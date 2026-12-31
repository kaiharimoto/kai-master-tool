//! `core/ai/exam/ExamBrief.kt`: what Ai is told when it sits the exam, and the one tool it answers with.
//!
//! Parity lane: `author-exam`.

use super::author_exam::Point;
use crate::ai::course::db_replay::or;
use crate::ai::tool_spec::{ToolGroup, ToolSpec, schema};
use crate::ai::web::one_line;
use crate::kotlin;

/// `ExamBrief.answer`.
#[must_use]
pub fn answer() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "exam_answer",
        &[
            "Your answer, once: the plays you would make this turn, in order — each the card's exact name and what you do with it ",
            "— and why, in a few lines. Name only the cards you would play: the cards you keep in hand count too. Graded by the ",
            "app against the plays the author made.",
        ]
        .concat(),
        schema(|b| {
            b.objects("plays", "Your plays this turn, in order", true, |b| {
                b.string("card", "The card's exact name", true);
                b.string("action", "What you do with it: Normal Summon, activate its first effect, set, attack…", false);
            });
            b.string("why", "Why, in a few lines", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

/// `ExamBrief.tools`: what a position may use besides the answer: never a table, and never the course itself.
pub const TOOLS: [&str; 4] = ["playbook_search", "playbook_read", "card_info", "rulings"];
/// `ExamBrief.controlTools`: the cards and the rules alone.
pub const CONTROL_TOOLS: [&str; 2] = ["card_info", "rulings"];

/// `ExamBrief.toolsFor(control)`.
#[must_use]
pub fn tools_for(control: bool) -> &'static [&'static str] {
    if control { &CONTROL_TOOLS } else { &TOOLS }
}

/// `ExamBrief.system(name, soul, deckName, guide, control)`: the control is told nothing learned and given no guide.
#[must_use]
pub fn system(name: &str, soul: &str, deck_name: &str, guide: &str, control: bool) -> String {
    let deck = one_line::joined(or(deck_name, "the deck"));
    let learned = if control {
        [
            "This sitting is the exam's control: you play it with nothing learned of the deck — no guide, no playbook — ",
            "from each card's text (card_info) and the rules (rulings) alone, as a strong player new to this deck would. ",
        ]
    } else {
        [
            "Use what you learned: your playbook (playbook_search, then playbook_read for the entries that fit) and your guide ",
            "below, each card's text (card_info) and the rules (rulings) — not the course itself, which you studied already. ",
        ]
    };
    let guide = if control || kotlin::is_blank(guide) {
        String::new()
    } else {
        format!("\n\n## Your guide\n{}", kotlin::trim(guide))
    };
    [
        kotlin::trim(soul),
        &format!("\n\nYou are {name}, sitting an exam on how to play {deck}. Each position is from a real duel "),
        "the guide's author played — one of the replays held out of your study, so you have never seen it. Say what you ",
        "would play this turn: what the author, who knows the deck best, would play.\n\n",
        &learned.concat(),
        "Each position ends with the table as the author saw it: your hand as far as the record shows it (cards it never ",
        "shows are counted, never named — you cannot know them), both fields, the graveyards and the life points. ",
        "Think it through as at the table: what you hold and what is on both fields, what this hand can do, what ",
        "the other player can do about it, then choose.\n\n",
        "Answer once with exam_answer: your plays in order, card by card, and why — only the cards you would play, not ",
        "your whole hand. You are graded by the app on your first play above all, then on the order of your plays and on ",
        "the cards you keep in hand, against the author's. No one is watching; say nothing else.",
        &guide,
    ]
    .concat()
}

/// `ExamBrief.ask(point)`.
#[must_use]
pub fn ask(point: &Point) -> String {
    format!(
        "Position (replay {}, game {}, turn {}). The duel so far, as you saw it:\n\n{}",
        point.replay, point.game, point.turn, point.context
    )
}
