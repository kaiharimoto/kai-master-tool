//! A matchup's plan as a phone opens it from *The day*: what goes out and what comes in, going first and going second, by name and in
//! the largest letters, and nothing else (B1888). Nothing of it is pressed by mistake in a hall: the page it is changed on is one press away.

use neue_core::siding::deck_siding::{Turn, balance_words};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::{BODY, DAY, Sheet, WHOLE, holds, plans};
pub(super) fn page(sheet: &Sheet<'_>) -> Node {
    let (kit, pad) = (sheet.kit, sheet.px(16.0));
    let goes = |words: &str, name: &str| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
    let ways = vec![goes("\u{2190} The day", DAY), goes("Whole siding page", WHOLE)];
    let ways = Node::flow(sheet.px(12.0), Along::Start, 0, ways).outside(vec![kit.flush_start()]);
    let name = format!("vs {}", sheet.model.name());
    let name = kit.nu_text(&name, Role::Title, kit.colors.ink, Some(3), TextAlign::Left).is(Is::a(What::Heading));
    let mut parts = vec![ways, name];
    parts.extend(Turn::ENTRIES.map(|at| turn(sheet, at)));
    Node::column(sheet.px(20.0), Bias::START, parts)
        .with(Modifier::Padding(pad, sheet.px(8.0), pad, pad))
        .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(sheet.px(30.0), sheet.app.scrolled(BODY))])
        .named(BODY)
}

fn turn(sheet: &Sheet<'_>, turn: Turn) -> Node {
    let (kit, plan) = (sheet.kit, sheet.model.plan(turn));
    let head = kit.nu_text(turn.title(), Role::TextMedium, kit.colors.ink, Some(1), TextAlign::Left);
    let counts = format!("{} out \u{b7} {} in \u{b7} {}", plan.out.len(), plan.into.len(), balance_words(&plan));
    let mut lines = vec![Node::column(0, Bias::START, vec![head, kit.label(&counts, true)])];
    if !plan.sided() {
        lines.push(kit.words("Not sided yet", false, true));
    }
    for (title, into) in [("Out", false), ("In", true)] {
        let moved = plans::moved(&plan, into);
        if moved.is_empty() {
            continue;
        }
        let mut list = vec![kit.label(title, false)];
        for (id, n) in moved {
            let gone = n > holds(sheet.model.deck, id, into);
            let ink = if gone { kit.colors.quiet } else { kit.colors.ink };
            let words = format!("{n} \u{d7} {}", sheet.card_name(id));
            list.push(kit.nu_text(&words, Role::Title, ink, Some(3), TextAlign::Left));
            if gone {
                list.push(kit.label("No longer in the deck", true));
            }
        }
        lines.push(Node::column(sheet.px(4.0), Bias::START, list).with(Modifier::FillMaxWidth));
    }
    Node::column(sheet.px(10.0), Bias::START, lines).with(Modifier::FillMaxWidth)
}
