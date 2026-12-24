//! The marks of Ai's scores (`ScoreCharts.kt`), content: a document's scores session by session, three bars a session on an
//! ink baseline, the squares its legend names them by, and a player's range on the ladder. Every word round them is the dialog's.

use neue_core::ai::report::session_report::SessionReport;
use neue_core::duel::search::ladder::ladder_ratings::{BASE, LadderRating};
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node};
use skia_safe::Color;

use super::chart::drawn;

/// How tall the bars' room is, in dp.
const TALL: f32 = 72.0;

/// The three scores' fills, in the legend's order: understanding, playing it, the mirror match.
fn fills(kit: &Kit) -> [Color; 3] {
    [kit.colors.ink, kit.colors.quiet, kit.colors.ink25]
}

/// `HistoryMarks`: the scores of `reports`, as wide as they may be.
pub(super) fn history(kit: &Kit, reports: &[SessionReport]) -> Node {
    let scores: Vec<[i32; 3]> = reports.iter().map(|r| [r.understanding, r.playing, r.mirror]).collect();
    let fills = fills(kit);
    let draw = drawn(kit, move |pen, (width, height)| {
        for half in 0..=2_u8 {
            let y = height * (1.0 - f32::from(half) / 2.0);
            let colour = if half == 0 { pen.kit.colors.ink } else { pen.kit.colors.ink12 };
            pen.line(colour, (0.0, y), (width, y));
        }
        let slot = width / scores.len() as f32;
        let bar = pen.dp(14.0).min((slot - pen.dp(16.0)) / 3.0);
        for (i, of) in scores.iter().enumerate() {
            let from = i as f32 * slot + (slot - 3.0 * bar - pen.dp(4.0)) / 2.0;
            for (k, (score, fill)) in of.iter().zip(fills).enumerate() {
                let tall = height * *score as f32 / 100.0;
                pen.rect((from + k as f32 * (bar + pen.dp(2.0)), height - tall, bar, tall), fill, None);
            }
        }
    });
    Node::space().outside(vec![Modifier::FillMaxWidth, Modifier::Height(kit.px(TALL)), draw])
}

/// `PuzzleScale`'s track: a line from none of the `of` puzzles to all, a tick and its number at each of `marks`, and `score` a
/// square on it.
pub(super) fn puzzles(kit: &Kit, marks: [usize; 3], of: usize, score: Option<usize>) -> Node {
    let mut ticks = marks.to_vec();
    ticks.dedup();
    let draw = drawn(kit, move |pen, (width, _)| {
        let at = |n: usize| width * n as f32 / of as f32;
        let y = pen.dp(23.0);
        for n in &ticks {
            pen.number(&n.to_string(), at(*n), width);
        }
        let ink = pen.kit.colors.ink;
        pen.line(ink, (0.0, y), (width, y));
        for n in &ticks {
            let x = at(*n).clamp(0.5, width - 0.5);
            pen.line(ink, (x, y - pen.dp(4.0)), (x, y + pen.dp(4.0)));
        }
        if let Some(score) = score {
            let side = pen.dp(6.0);
            let x = at(score).clamp(side / 2.0, width - side / 2.0);
            pen.rect((x - side / 2.0, y - side / 2.0, side, side), ink, None);
        }
    });
    Node::space().outside(vec![Modifier::FillMaxWidth, Modifier::Height(kit.px(30.0)), draw])
}

/// `HistorySwatch`: the legend's square for the score at `k`.
pub(super) fn swatch(kit: &Kit, k: usize) -> Node {
    let (side, fill) = (kit.px(8.0), fills(kit)[k % 3]);
    let draw = drawn(kit, move |pen, (width, height)| pen.rect((0.0, 0.0, width, height), fill, None));
    Node::space().outside(vec![Modifier::Width(side), Modifier::Height(side), draw])
}

/// `LadderBar`: a player's range on an axis from `ends.0` to `ends.1`, Greedy's 1,000 ticked on it and its Elo a square;
/// `wide` dp, or as wide as it may be.
pub(super) fn range(kit: &Kit, of: &LadderRating, ends: (f64, f64), wide: Option<f32>) -> Node {
    let share = |elo: f64| ((elo - ends.0) / (ends.1 - ends.0)) as f32;
    let [base, low, high, elo] = [BASE, of.low, of.high, of.elo].map(share);
    let draw = drawn(kit, move |pen, (width, height)| {
        let (y, x) = (height / 2.0, |of: f32| (width * of).clamp(0.0, width));
        let (thin, thick, side) = (pen.dp(1.0), pen.dp(2.0), pen.dp(6.0));
        let colours = &pen.kit.colors;
        pen.rect((0.0, y - thin / 2.0, width, thin), colours.ink25, None);
        pen.rect((x(base) - thin / 2.0, y - pen.dp(5.0), thin, pen.dp(10.0)), colours.quiet, None);
        pen.rect((x(low), y - thick / 2.0, x(high) - x(low), thick), colours.ink, None);
        let at = x(elo).clamp(side / 2.0, width - side / 2.0);
        pen.rect((at - side / 2.0, y - side / 2.0, side, side), colours.ink, None);
    });
    let width = wide.map_or(Modifier::FillMaxWidth, |wide| Modifier::Width(kit.px(wide)));
    Node::space().outside(vec![width, Modifier::Height(kit.px(12.0)), draw])
}
