//! `core/world/desk/PageLead.kt`: the card a page is about, whose art stands on its tab. Only where the page says that it
//! holds cards, never guessed from a title.
//!
//! Parity lane: `world-home`.

use std::sync::LazyLock;

use crate::ai::first_max;
use crate::ai::text::chat_markdown::{self, Block};
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::world::world_graph::WorldGraph;
use crate::world::world_show::{WorldChart, WorldTable};

use super::super::world::{Board, BoardKind};

/// `card(board)`: the card it is led by, by its name or passcode.
#[must_use]
pub fn card(board: &Board) -> Option<String> {
    let body = board.payload.as_str();
    match board.draws()? {
        BoardKind::Chart => {
            let Ok(WorldChart::Bars(c)) = WorldChart::parse(body) else { return None };
            // The card the chart puts first is its largest bar's.
            let first = c.cards.then(|| c.series.first().map(|s| s.values.as_slice()))?.unwrap_or_default();
            c.labels.get(largest(first)).cloned()
        }
        BoardKind::Table => {
            let t = WorldTable::parse(body).ok()?;
            let col = usize::try_from(*t.cards.first()?).ok()?;
            t.rows.iter().filter_map(|r| r.get(col)).find(|c| !kotlin::is_blank(c)).cloned()
        }
        BoardKind::Graph | BoardKind::Flow => {
            let g = WorldGraph::parse(body).ok()?;
            // The web's hub: the card most edges touch, one from itself to itself twice.
            let touches =
                |id: &str| g.edges.iter().map(|e| u32::from(e.from == id) + u32::from(e.to == id)).sum::<u32>();
            first_max(g.nodes.iter().filter(|n| n.card), |n| touches(&n.id)).map(|n| n.label.clone())
        }
        BoardKind::Cards => fenced("cards", body),
        BoardKind::Line => fenced("line", body),
        BoardKind::Board => fenced("board", body),
        BoardKind::Markdown => linked(body),
        BoardKind::Stat | BoardKind::Image => None,
    }
}

/// Where the first of the largest stands, by `Double.compareTo`; the first place of none.
fn largest(xs: &[f64]) -> usize {
    (1..xs.len()).fold(0, |best, i| if xs[i].total_cmp(&xs[best]).is_gt() { i } else { best })
}

/// The first card of a block of `fence` holding `body`, as the chat's painters read it.
fn fenced(fence: &str, body: &str) -> Option<String> {
    let block = chat_markdown::parse(&format!("```{fence}\n{body}\n```"), false).into_iter().next();
    let first = match block {
        Some(Block::Cards(lines, _)) => lines.into_iter().next().map(|l| l.name),
        Some(Block::Line(steps)) => steps.into_iter().find_map(|s| s.card),
        Some(Block::Board(b)) => {
            let slots = b.monsters.into_iter().chain(b.extra_monsters).flatten().map(|s| s.name);
            slots.chain(b.hand.into_iter().map(|l| l.name)).next()
        }
        _ => None,
    };
    first.or_else(|| linked(body))
}

/// `linked(text)`: the first `[[Card]]` in it.
#[must_use]
pub fn linked(text: &str) -> Option<String> {
    static LINKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]]{1,80})]]", false));
    let found = LINKED.find(text)?;
    Some(kotlin::trim(found.group(1)).to_string()).filter(|c| !c.is_empty())
}
