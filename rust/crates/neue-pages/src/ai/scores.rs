//! The marks of Ai's scores (`ScoreCharts.kt`), content: a document's scores session by session, three bars a session on an
//! ink baseline, and the squares its legend names them by. Every word round them is the dialog's.

use neue_core::ai::report::session_report::SessionReport;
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

/// `HistorySwatch`: the legend's square for the score at `k`.
pub(super) fn swatch(kit: &Kit, k: usize) -> Node {
    let (side, fill) = (kit.px(8.0), fills(kit)[k % 3]);
    let draw = drawn(kit, move |pen, (width, height)| pen.rect((0.0, 0.0, width, height), fill, None));
    Node::space().outside(vec![Modifier::Width(side), Modifier::Height(side), draw])
}
