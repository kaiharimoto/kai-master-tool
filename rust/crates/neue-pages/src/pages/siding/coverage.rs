//! The Side Deck across the field (`SideCoveragePanel.kt`): each side card's share of the field it comes in against, the
//! copies the plans ask for against those held, what comes in against nothing, the cards moved against most of the field, the
//! field with no plan and any plan that leaves no legal deck; and a Side Deck chosen for it from the evidence there is
//! (`SideChoice.kt`).

use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::Turn;
use neue_core::siding::side_coverage::{SideCard, SideCoverage, pct, second_words};
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::choice::Choice;
use super::{BODY, LOOSE, Sheet, read};
use crate::faces::{self, Shown, Slot};
use crate::shell::App;
use crate::webs::Webs;

/// Opens "Choose for the field".
pub(super) const CHOOSE: &str = "siding:choose";
/// Goes to an opponent with no plan, by its place among them.
const PLAN: &str = "siding:plan:";
/// How many of those are offered, and a side card's face in dp.
const OFFERED: usize = 4;
const FACE: (f32, f32) = (22.0, 32.0);

/// A press on the panel's own. Whether it was one.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    let Some(at) = name.strip_prefix(PLAN).and_then(|at| at.parse::<usize>().ok()) else { return false };
    let to = read(app, |m| {
        let name = m.coverage().unplanned.get(at)?.clone();
        let deck = m.opponents.iter().find(|o| o.entry.name == name).map(|o| o.entry.id.clone());
        deck.or_else(|| m.loose.iter().find(|l| l.name == name).map(|l| format!("{LOOSE}{}", l.id)))
    });
    if to.is_some() {
        app.with(|webs: &mut Webs, _| webs.editor.selected = to);
    }
    true
}

pub(super) fn choose(app: &mut App) {
    if let Some(choice) = Choice::read(app) {
        app.open_dialog(choice);
    }
}

/// The panel, `width` pixels wide; on a phone under the matchups' tags.
pub(super) fn panel(sheet: &Sheet<'_>, width: i32, tagged: bool) -> Node {
    let kit = sheet.kit;
    let coverage = sheet.model.coverage();
    let tight = sheet.phone || (width as f32 / kit.density) < 640.0;
    let across = kit.px(if tight { 16.0 } else { 24.0 });
    let mut parts = vec![
        kit.title("Side Deck coverage", false),
        kit.action("Choose for the field\u{2026}", ActionStyle::default()).pressing(Press::new(CHOOSE)),
    ];
    let line = if coverage.equal_weights {
        "No deck of the web has a share yet, so every matchup weighs alike. Give the decks their shares on Format."
    } else {
        "By each opponent's share of the field: how much of the room each side card is brought in against, from \
         every saved plan."
    };
    parts.push(kit.words(line, false, true));
    parts.push(headline(kit, &coverage));
    parts.push(table(sheet, &coverage, tight));
    parts.extend(candidates(sheet, &coverage));
    if !coverage.unplanned.is_empty() {
        let offered = coverage.unplanned.iter().take(OFFERED).enumerate().map(|(i, name)| {
            kit.action(&format!("Plan {name}"), ActionStyle::default()).pressing(Press::new(format!("{PLAN}{i}")))
        });
        parts.push(Node::flow(kit.px(8.0), Along::Start, kit.px(8.0), offered.collect()));
    }
    let foot = format!(
        "A card is \"asked\" for as many copies as any one plan brings in; copies past that come in against nothing. \
         Turn: {} and {} are your turns in games 2 and 3.",
        Turn::First.title(),
        Turn::Second.words()
    );
    parts.push(kit.words(&foot, false, true));
    let down = kit.px(16.0);
    let panel = Node::column(kit.px(14.0), Bias::START, parts)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(across, down, across, down));
    // The tags scroll away with it: on a phone lying down they are taller than the page (B531).
    let side = kit.px(16.0);
    let tags = tagged.then(|| sheet.tags().outside(vec![Modifier::Padding(side, kit.px(12.0), side, 0)]));
    Node::column(0, Bias::START, tags.into_iter().chain([panel]).collect())
        .outside(vec![Modifier::FillMaxSize, Modifier::VerticalScrolled(kit.px(30.0), sheet.app.scrolled(BODY))])
        .named(BODY)
}

/// What needs attention first: the copies that come in against nothing, the field with no plan, and what is not legal.
fn headline(kit: &Kit, c: &SideCoverage) -> Node {
    let mut lines: Vec<Node> = c.dead_words().map(|w| kit.words(&format!("{w}."), false, false)).into_iter().collect();
    if !c.unplanned.is_empty() {
        let words = format!(
            "No plan against {}: {} of the field going first, {} going second.",
            c.unplanned.join(", "),
            pct(c.unplanned_first),
            pct(c.unplanned_second)
        );
        lines.push(kit.words(&words, false, false));
    }
    lines.extend(second_words(&c.second).map(|words| kit.words(&words, false, false)));
    if c.illegal.is_empty() {
        let words = "Every saved plan leaves a legal deck: card for card, the Main Deck 40 to 60 (\u{a7}VII.C).";
        lines.push(kit.words(words, false, false));
    }
    lines.extend(
        c.illegal
            .iter()
            .map(|p| kit.words(&format!("Not legal: {}, {}: {}.", p.opponent, p.turn.words(), p.words), true, false)),
    );
    Node::column(kit.px(4.0), Bias::START, lines)
}

/// A row for each side card: its face, held and asked for, and the share of the field it meets each turn.
fn table(sheet: &Sheet<'_>, c: &SideCoverage, tight: bool) -> Node {
    let kit = sheet.kit;
    let (held, share) = if tight { (76.0, 64.0) } else { (104.0, 140.0) };
    let wide = |dp: f32| vec![Modifier::Width(kit.px(dp))];
    let named = |narrow: &'static str, whole: &'static str| if tight { narrow } else { whole };
    let gap = kit.px(12.0);
    let heads = vec![
        kit.label("Side card", true).weighted(1.0, true),
        kit.label(named("Held", "Held \u{b7} asked"), true).outside(wide(held)),
        kit.label(named("1st", "Going first"), true).outside(wide(share)),
        kit.label(named("2nd", "Going second"), true).outside(wide(share)),
    ];
    let mut rows = vec![Node::row(gap, Bias::CENTER, heads).with(Modifier::FillMaxWidth)];
    let share_of = |s: f64| {
        let words = if s > 0.0 { pct(s) } else { "--".to_string() };
        kit.words_line(&words, s <= 0.0, TextAlign::Left).outside(wide(share))
    };
    for s in &c.cards {
        let count = Node::column(0, Bias::START, counts(kit, s)).with(Modifier::Width(kit.px(held)));
        let cells = vec![card(sheet, s, tight).weighted(1.0, true), count, share_of(s.first), share_of(s.second)];
        rows.push(Node::row(gap, Bias::CENTER, cells).with(Modifier::FillMaxWidth));
    }
    Node::column(kit.px(8.0), Bias::START, rows)
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(gap, gap, gap, gap))
}

fn counts(kit: &Kit, s: &SideCard) -> Vec<Node> {
    let mut said = vec![kit.words(&format!("{} \u{b7} {}", s.held, s.needed), false, false)];
    if s.short() > 0 {
        said.push(kit.words(&format!("{} short", s.short()), false, false));
    } else if s.dead() > 0 {
        said.push(kit.words(&format!("{} dead", s.dead()), false, true));
    }
    said
}

fn card(sheet: &Sheet<'_>, s: &SideCard, tight: bool) -> Node {
    let (kit, app) = (sheet.kit, sheet.app);
    let unasked = s.needed == 0;
    let mut row = Vec::new();
    if let Some(card) = app.builder.cards.by_id(s.card) {
        let shown = Shown { dimmed: unasked, corner: app.builder.plainly(card), ..Shown::default() };
        let size = (kit.px(FACE.0), kit.px(FACE.1));
        row.push(faces::face(kit, &app.faces, Slot::Mark(card.id.0), card, size.0, size.1, shown));
    }
    let ink = if unasked { kit.colors.quiet } else { kit.colors.ink };
    let mut said = vec![kit.nu_text(&sheet.card_name(s.card), Role::Text, ink, Some(1), TextAlign::Left)];
    if !tight && !s.against.is_empty() {
        said.push(kit.words_line(&s.against.join(" \u{b7} "), true, TextAlign::Left));
    }
    row.push(Node::column(0, Bias::START, said).weighted(1.0, true));
    Node::row(kit.px(8.0), Bias::CENTER, row)
}

/// The cards moved against most of the field, which might change places.
fn candidates(sheet: &Sheet<'_>, c: &SideCoverage) -> Option<Node> {
    if c.out_against_most.is_empty() && c.in_against_most.is_empty() {
        return None;
    }
    let kit = sheet.kit;
    let mut lines = vec![kit.section("Moved against most of the field")];
    let name = |id: CardId| sheet.card_name(id);
    let ways = [("Out", "Side", &c.out_against_most), ("In", "Main", &c.in_against_most)];
    for (way, deck, moved) in ways {
        lines.extend(moved.iter().map(|m| {
            let (turn, share) = (m.turn.words(), pct(m.share));
            let words =
                format!("{way} {turn} against {share}: {} \u{2014} a candidate for the {deck} Deck.", name(m.card));
            kit.words(&words, false, false)
        }));
    }
    Some(Node::column(kit.px(4.0), Bias::START, lines))
}
