//! What stands where the command line does while a match of Ai's is watched (`AiVsAi.kt`'s `MatchStatus` and `PhoneMatchBar`):
//! who sits where, the turn and who is moving, what it has spent and Stop; over, how it ended and the way back.

use neue_core::ai::chat::Usage;
use neue_core::ai::providers::prices;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;

use super::chrome::key_of;
use super::duels::Duels;
use super::matches::Matches;
use super::table::line_of;
use crate::ai::hands;
use crate::shell::App;

const STOP: &str = "duel:match:stop";
const BACK: &str = "duel:match:back";
const READ: &str = "duel:match:read:";
/// What Stop does, said before it is pressed.
const STOP_TIP: &str = "Stop both players now. The replay is kept; no result is counted.";

/// `tokens(n)`: a count of tokens in words: 18k, 1.5M.
pub(super) fn tokens(n: i64) -> String {
    if n >= 1_000_000 {
        let whole = n / 1_000_000;
        if n % 1_000_000 == 0 {
            return format!("{whole}M");
        }
        return format!("{}M", crate::library::fixed(n as f64 / 1_000_000.0, 1));
    }
    if n >= 1_000 { format!("{}k", n / 1_000) } else { n.to_string() }
}

/// The seats as they are drawn, the bottom one first.
fn order(bottom: i32) -> [usize; 2] {
    if bottom == 1 { [1, 0] } else { [0, 1] }
}

fn player(m: &Matches, i: usize) -> String {
    m.engines.get(i).cloned().unwrap_or_else(|| format!("Seat {}", i + 1))
}

/// Who sits where, as the table shows them.
fn seats(m: &Matches, bottom: i32) -> String {
    let seat = |i: usize| match m.decks.get(i).filter(|d| !neue_core::kotlin::is_blank(d)) {
        Some(deck) => format!("{} with {deck}", player(m, i)),
        None => player(m, i),
    };
    let [near, far] = order(bottom);
    format!("\u{2193} {} \u{b7} \u{2191} {}", seat(near), seat(far))
}

/// What it has spent against its budget, and in money when every seat's model has a price; `short` for a phone's first line.
fn spend(m: &Matches, short: bool) -> String {
    let of = format!("\u{2248} {} of {}", tokens(m.spent), tokens(m.budget));
    if short {
        return of;
    }
    let money = m.dollars().map(|usd| format!(" \u{b7} \u{2248} {}", prices::dollars(usd))).unwrap_or_default();
    format!("{of} tokens{money}")
}

/// What each seat has spent, with the prices' date.
fn spend_tip(m: &Matches) -> String {
    let seats = m.models.iter().enumerate().map(|(i, name)| match m.prices.get(i).copied().flatten() {
        None => format!("{name} \u{2014} {}", prices::UNKNOWN),
        Some(price) => {
            let spent = m.usage.get(i).cloned().unwrap_or_else(Usage::default);
            format!("{name} \u{2248} {}", prices::dollars(prices::of_many(price, &spent)))
        }
    });
    let seats: Vec<String> = seats.collect();
    let seats = seats.join(" \u{b7} ");
    format!("At list prices, {}: {seats}. Tokens are both players' together, against the budget.", prices::AS_OF)
}

fn primary() -> ActionStyle {
    ActionStyle { primary: true, ..ActionStyle::default() }
}

fn stop(kit: &Kit) -> Node {
    let press = Press::new(STOP).tip(STOP_TIP, key_of(DeskAction::Dismiss).as_deref());
    kit.action("Stop", primary()).pressing(press)
}

fn back(kit: &Kit) -> Node {
    kit.action("Back to your duel", primary()).pressing(Press::new(BACK))
}

/// Each seat's conversation to read once it is over, the bottom one first; a search keeps none.
fn reads(kit: &Kit, m: &Matches, bottom: i32) -> Vec<Node> {
    let kept = |i: &usize| m.sessions.get(*i).is_some_and(|id| !id.is_empty());
    let goes = ActionStyle { goes: true, ..ActionStyle::default() };
    let read = |i: usize| {
        let words = format!("Read {}'s game", player(m, i));
        kit.action(&words, goes).pressing(Press::new(format!("{READ}{i}")))
    };
    order(bottom).into_iter().filter(kept).map(read).collect()
}

/// `MatchStatus`: the match in the window's bar, its words taking what room there is.
pub(super) fn status(kit: &Kit, duels: &Duels) -> Vec<Node> {
    let (m, bottom) = (&duels.matches, duels.bottom);
    let Some(g) = m.live() else { return Vec::new() };
    let line = |words: &str| line_of(kit, words, false, false, 1).weighted(1.0, true);
    if m.running() {
        let doing = m.status.as_deref().unwrap_or("Dealing");
        let spent = kit.label(&spend(m, false), true).with(Modifier::Press(Press::hold().tip(&spend_tip(m), None)));
        return vec![
            kit.label("Watching Ai vs Ai", false),
            line(&format!("{} \u{b7} turn {} \u{b7} {doing}", seats(m, bottom), g.state.turn)),
            spent,
            stop(kit),
        ];
    }
    // The result first: on a narrow bar it is the part that stays.
    let ended = format!("{} {}", m.ended.as_deref().unwrap_or_default(), seats(m, bottom));
    let mut row = vec![kit.label("Ai vs Ai is over", false), line(neue_core::kotlin::trim(&ended))];
    // The way back before the two to read: what a narrow bar has no room for is cut from the end.
    row.push(back(kit));
    row.extend(reads(kit, m, bottom));
    row
}

/// `PhoneMatchBar`: the same on a phone and in a crowded window, `side` in from its edges, in words that wrap and are never cut.
pub(super) fn phone(kit: &Kit, duels: &Duels, side: i32) -> Option<Node> {
    let (m, bottom) = (&duels.matches, duels.bottom);
    let g = m.live()?;
    let gap = kit.px(8.0);
    let mut head = vec![kit.label(&format!("Ai vs Ai \u{b7} Turn {}", g.state.turn), false).weighted(1.0, true)];
    if m.running() {
        head.extend([kit.label(&spend(m, true), true), stop(kit)]);
    } else {
        head.push(back(kit));
    }
    let said =
        if m.running() { m.status.as_deref().unwrap_or("Dealing") } else { m.ended.as_deref().unwrap_or_default() };
    let mut rows = vec![
        Node::row(gap, Bias::CENTER, head).with(Modifier::FillMaxWidth),
        kit.words(said, false, false),
        kit.words(&seats(m, bottom), false, true),
    ];
    if m.running() {
        let money = m.dollars().map_or_else(|| format!("Cost: {}", prices::UNKNOWN), |usd| prices::words(Some(usd)));
        rows.push(kit.words(&money, false, true));
    } else if !m.sessions.is_empty() {
        rows.push(Node::flow(gap, Along::Start, kit.px(6.0), reads(kit, m, bottom)));
    }
    let (x, y) = (side, kit.px(6.0));
    Some(Node::column(0, Bias::START, rows).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(x, y, x, y)]))
}

/// What is pressed in it is done; whether it was any of it.
pub(super) fn chose(app: &mut App, duels: &mut Duels, name: &str) -> bool {
    match name {
        STOP => duels.matches.stop(),
        BACK => duels.close_match(),
        _ => {
            let Some(at) = name.strip_prefix(READ).and_then(|at| at.parse::<usize>().ok()) else { return false };
            if let Some(id) = duels.matches.sessions.get(at).filter(|id| !id.is_empty()) {
                hands::open_kept(app, id);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::matches::Matches;
    use super::{seats, tokens};

    #[test]
    fn a_count_of_tokens_is_said_short() {
        let said = [999, 1_000, 18_400, 900_000, 1_000_000, 1_500_000].map(tokens);
        assert_eq!(said, ["999", "1k", "18k", "900k", "1M", "1.5M"]);
    }

    #[test]
    fn a_seat_with_no_name_is_said_by_its_number() {
        assert_eq!(seats(&Matches::default(), 0), "\u{2193} Seat 1 \u{b7} \u{2191} Seat 2");
        assert_eq!(seats(&Matches::default(), 1), "\u{2193} Seat 2 \u{b7} \u{2191} Seat 1");
    }
}
