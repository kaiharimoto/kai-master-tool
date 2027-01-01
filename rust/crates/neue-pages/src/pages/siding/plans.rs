//! One turn of a matchup (`TurnColumn`, `PlanArt`, `PlanList`): its balance, what goes out, what comes in, and why. A press
//! on a card in its lists takes that copy back.

use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{SidePlan, Turn, balance_words, counted};
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, kotlin_round, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::{AGAIN, ASKED, IN, OUT, RULES, Sheet, TURN, WHY, holds};
use crate::builder::CARD_RATIO;
use crate::cursor;
use crate::faces::{self, Shown, Slot};
use crate::pages::board;
use crate::parts;

const WHY_SAYS: &str = "Why: what this turn is afraid of, what it is for.";
/// How wide a picture of a copy is at most, what is between two, and how many stand in a row.
pub(super) const MOST: f32 = 72.0;
const BETWEEN: f32 = 4.0;
const IN_A_ROW: f32 = 5.0;

/// One turn, `width` pixels wide, its cards as `pictures` or by name.
pub(super) fn turn(sheet: &Sheet<'_>, turn: Turn, width: i32, pictures: bool) -> Node {
    let (kit, plan) = (sheet.kit, sheet.model.plan(turn));
    let active = turn == sheet.model.turn;
    let at = usize::from(turn == Turn::Second);
    let press = Press::new(format!("{TURN}{at}"));
    let role = if active { Role::TextMedium } else { Role::Text };
    let ink = if active { kit.colors.ink } else { kit.colors.quiet };
    let counts = format!("{} out \u{b7} {} in \u{b7} {}", plan.out.len(), plan.into.len(), balance_words(&plan));
    let mark = cursor::focus_mark(kit, active).outside(vec![Modifier::Padding(0, 0, kit.px(8.0), 0)]);
    let title = kit.nu_text(turn.title(), role, ink, Some(1), TextAlign::Left);
    let counts = kit.label(&counts, !active);
    let across = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width;
    // Which turn it is, is read before its counts, which go under it where both have no room.
    let beside = [&mark, &title, &counts].into_iter().map(across).sum::<i32>() <= width;
    let head = if beside {
        Node::row(0, Bias::CENTER, vec![mark, title.weighted(1.0, true), counts])
    } else {
        Node::row(0, Bias::START, vec![mark, Node::column(0, Bias::START, vec![title, counts])])
    };
    let head = head.outside(vec![
        Modifier::FillMaxWidth,
        Modifier::HeightIn(kit.px(40.0), INFINITY),
        Modifier::Is(Box::new(Is::a(What::Choice).on(active))),
        Modifier::Press(if active { press } else { press.caption("Side this turn") }),
    ]);
    let mut parts = vec![head];
    // Over the cards: under the reason it would be out of sight.
    if sheet.model.is_refused(turn) {
        let see = kit.action("See the rules", ActionStyle::default()).pressing(Press::new(RULES));
        let row = vec![kit.label("A rule stands against this plan", true), see];
        parts.push(Node::row(kit.px(8.0), Bias::CENTER, row));
    } else if sheet.model.is_ais(turn) {
        let again = kit.action("Never again", ActionStyle::default()).pressing(Press::new(format!("{AGAIN}{at}")));
        let row = vec![kit.label(&format!("{} chose this", sheet.app.assistant()), true), again];
        parts.push(Node::row(kit.px(8.0), Bias::CENTER, row));
    }
    if sheet.model.asked(turn).is_some() {
        let show = kit.action("See both", ActionStyle::default()).pressing(Press::new(format!("{ASKED}{at}")));
        let row = vec![kit.label(&format!("{} asks to change this", sheet.app.assistant()), true), show];
        parts.push(Node::row(kit.px(8.0), Bias::CENTER, row));
    }
    parts.extend(sheet.effect(turn, &plan).map(|words| {
        let words = kit.nu_text(&words, Role::Text, kit.colors.ink, Some(2), TextAlign::Left);
        words.with(Modifier::Padding(0, kit.px(4.0), 0, 0))
    }));
    let (gutter, down) = (kit.px(16.0), kit.px(12.0));
    let each = (width - gutter) / 2;
    let lists = [("Out", false), ("In", true)].map(|(title, into)| {
        let list =
            if pictures { drawn(sheet, title, at, &plan, into, each) } else { names(sheet, title, at, &plan, into) };
        list.weighted(1.0, true)
    });
    parts.push(
        Node::row(gutter, Bias::START, lists.into())
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(0, down, 0, down)),
    );
    let name = format!("{WHY}{at}");
    let why = parts::written(sheet.page.writing.as_ref(), &name, &plan.note);
    let of = if at == 0 { "Why, going first" } else { "Why, going second" };
    let why = parts::called(parts::notes(kit, sheet.app, &name, why, WHY_SAYS), of);
    parts.push(why.outside(vec![Modifier::Padding(0, 0, 0, down)]));
    Node::column(0, Bias::START, parts)
}

/// What the plan moves one way, a card once with its copies.
pub(super) fn moved(plan: &SidePlan, into: bool) -> Vec<(CardId, usize)> {
    counted(if into { &plan.into } else { &plan.out })
}

fn press(at: usize, card: CardId, copy: usize, into: bool, caption: &str) -> Press {
    let way = if into { IN } else { OUT };
    Press::new(format!("{way}{at}:{}:{copy}", card.0)).caption(caption)
}

/// The list in words, a row a card.
fn names(sheet: &Sheet<'_>, title: &str, at: usize, plan: &SidePlan, into: bool) -> Node {
    let kit = sheet.kit;
    let mut lines = vec![kit.label(title, false)];
    let moved = moved(plan, into);
    if moved.is_empty() {
        lines.push(kit.words("Nothing yet", false, true));
    }
    let least = if sheet.app.builder.form.touch() { 40.0 } else { 30.0 };
    let (across, down) = (kit.px(8.0), kit.px(4.0));
    for (id, n) in moved {
        // A copy the deck no longer holds: the plan is older than the deck.
        let gone = n > holds(sheet.model.deck, id, into);
        let after = if gone { " \u{b7} no longer in the deck" } else { "" };
        let ink = if gone { kit.colors.quiet } else { kit.colors.ink };
        let name = format!("{}{after}", sheet.card_name(id));
        let row = vec![
            kit.nu_text(&name, Role::Text, ink, Some(2), TextAlign::Left).weighted(1.0, true),
            kit.label(&format!("\u{d7}{n}"), false),
        ];
        lines.push(Node::row(kit.px(6.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.px(least), INFINITY),
            Modifier::Press(press(at, id, 0, into, "Take back")),
            Modifier::Padding(across, down, across, down),
        ]));
    }
    Node::column(kit.px(6.0), Bias::START, lines)
}

/// The list as pictures, a card for every copy, five to a row; one the deck no longer holds dimmed, and counted in words.
fn drawn(sheet: &Sheet<'_>, title: &str, at: usize, plan: &SidePlan, into: bool, room: i32) -> Node {
    let (kit, app) = (sheet.kit, sheet.app);
    let moved = moved(plan, into);
    let gone: usize = moved.iter().map(|(id, n)| n.saturating_sub(holds(sheet.model.deck, *id, into))).sum();
    let mut head =
        vec![kit.label(title, false), kit.label(&moved.iter().map(|(_, n)| n).sum::<usize>().to_string(), true)];
    if gone > 0 {
        head.push(kit.label(&format!("{gone} no longer in the deck"), true));
    }
    let mut lines = vec![Node::row(kit.px(8.0), Bias::CENTER, head)];
    let width = ((room as f32 / kit.density - BETWEEN * (IN_A_ROW - 1.0)) / IN_A_ROW).min(MOST);
    let width = kit.px(width.max(0.0));
    let height = kotlin_round(width as f32 / CARD_RATIO);
    // One row's room at any number, kept from the start: the deck under the plan never moves from under the pointer as cards go
    // in and out, and more than a row's worth lie over one another. Not Kotlin's (`docs/usability/siding.md`).
    if moved.is_empty() {
        lines.push(kit.words("Nothing yet", false, true).outside(vec![Modifier::HeightIn(height, INFINITY)]));
        return Node::column(kit.px(6.0), Bias::START, lines);
    }
    let mut copies = Vec::new();
    for (id, n) in moved {
        let has = holds(sheet.model.deck, id, into);
        for copy in 0..n {
            let gone = copy >= has;
            let caption = if gone { "Take back \u{b7} no longer in the deck" } else { "Take back" };
            let shown = Shown { dimmed: gone || !into, corner: board::corner(app, id), ..Shown::default() };
            let face = match app.builder.cards.by_id(id) {
                Some(card) => faces::face(kit, &app.faces, Slot::Side(card.id.0), card, width, height, shown),
                None => board::unknown(kit, id, (width, height)),
            };
            // Paper behind each: a card out is dimmed, and the ones it lies over would show through it.
            let paper = Modifier::Ground(Ground::Paper(kit.colors.paper));
            copies.push(face.outside(vec![Modifier::Press(press(at, id, copy, into, caption)), paper]));
        }
    }
    let whole = width + kit.px(BETWEEN);
    let last = i32::try_from(copies.len()).unwrap_or(i32::MAX) - 1;
    let places = (0..=last).map(|i| (if last < 5 { i * whole } else { i * 4 * whole / last }, 0)).collect();
    let row = Node::place(places, copies).outside(vec![Modifier::FillMaxWidth, Modifier::Height(height)]);
    lines.push(row);
    Node::column(kit.px(6.0), Bias::START, lines)
}
