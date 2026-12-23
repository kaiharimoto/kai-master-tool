//! The Groups panel in the side column (`GroupsPanel.kt` with `column = true`, `Questions.kt`'s `QuestionsStrip`): the
//! deck's questions with the column's Hide at the end of their line, then the groups' head with `1st` and `2nd`, each
//! group on a line of its square, its name where it is edited, its count over every section and its chance of opening
//! going first and second, the chosen group's actions under its line, then New group… and More….

use neue_core::model::deck::DeckSection;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{BuilderState, Selection};
use crate::groups::{DEFAULT_HAND, at_least_one, count_in, group_of, pct_bare};
use crate::markers;

/// Groups' own menu in the side column: Share of the deck and the palettes.
pub const MORE: &str = "groups:more";

/// `FIGURE`: a figure's column under `1st` and `2nd`, wide enough for `>99`.
const FIGURE: f32 = 32.0;

/// The swatch beside a group's name on the desk.
const SQUARE: f32 = 16.0;

/// The questions over the groups (`QuestionsStrip`): its name, the column's Hide at the end of its line, what a question
/// is for while the deck has none, and New question….
fn questions(kit: &Kit, state: &BuilderState, hide: bool) -> Node {
    let unit = tokens().grid.unit as f32;
    let mut head = vec![kit.label("Questions", false).weighted(1.0, true)];
    if hide {
        head.push(kit.action("Hide", ActionStyle::default()).outside(vec![Modifier::Padding(
            kit.px(unit * 2.0),
            0,
            0,
            0,
        )]));
    }
    let head = Node::row(0, Bias::CENTER, head);
    let mut children = vec![head];
    if state.groups.goals.is_empty() {
        children.push(kit.words(
            "Ask what an opening hand must hold \u{2014} a starter and a hand trap, no more than one brick \u{2014} and it \
             is counted on every edit.",
            false,
            true,
        ));
    }
    children.push(kit.action("New question", ActionStyle { opens: true, ..ActionStyle::default() }));
    Node::column(0, Bias::START, children).with(Modifier::FillMaxWidth)
}

/// A figure in its column: `words` at the column's end, in Label or Text.
fn figure(kit: &Kit, words: &str, role: Role, quiet: bool) -> Node {
    let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(words, role, colour, Some(1), TextAlign::Right).with(Modifier::Width(kit.px(FIGURE)))
}

/// The Groups panel as the side column holds it (`GroupsPanel(column = true)`), the column's Hide on the questions' line.
pub fn groups(kit: &Kit, state: &BuilderState, hide: bool) -> Node {
    let grid = tokens().grid;
    let unit = grid.unit as f32;
    let groups = state.groups.groups.ordered();
    let keying = state.keying(DeckSection::Main);
    let size = state.deck.main.len() as i32;
    // Going first and going second, each over the Main Deck alone.
    let first = at_least_one(&keying, size, DEFAULT_HAND);
    let second = at_least_one(&keying, size, DEFAULT_HAND + 1);
    let odds =
        |of: &[(String, f64)], id: &str| of.iter().find(|(k, _)| k == id).map_or(String::new(), |(_, p)| pct_bare(*p));
    let mut children = Vec::new();
    children.push(questions(kit, state, hide));
    children.push(Node::space().with(Modifier::Height(kit.px(grid.line as f32))));
    let sets = &state.groups.sets;
    let title = if sets.is_plain() { "Groups".to_string() } else { format!("Groups \u{b7} {}", sets.current().name) };
    let mut head = vec![kit.label(&title, false).weighted(1.0, true)];
    if !groups.is_empty() {
        head.push(figure(kit, "1st", Role::Label, true));
        head.push(figure(kit, "2nd", Role::Label, true));
    }
    children.push(Node::row(0, Bias::CENTER, head).outside(vec![Modifier::Padding(0, kit.px(unit * 3.0), 0, 0)]));
    if groups.is_empty() {
        children.push(kit.words(
            "No groups yet. Press N, or hold a card in the deck and choose New group from this card.",
            false,
            true,
        ));
    }
    let palette = markers::palette(&state.prefs.group_palette);
    // The actions stand under the chosen group alone: the selected card's (`chosenKey`; no group is isolated here).
    let chosen = state.selection.and_then(|selection| {
        let (Selection::InDeck(id, ..) | Selection::InPool(id, _)) = selection;
        group_of(&state.groups.groups, id)
    });
    for (index, group) in groups.iter().enumerate() {
        // Every section's cards: a group may hold Extra and Side Deck cards.
        let count: usize = [DeckSection::Main, DeckSection::Extra, DeckSection::Side]
            .into_iter()
            .map(|section| count_in(&state.groups.groups, state.deck.section(section), &group.id))
            .sum();
        let line = Node::row(
            kit.px(unit * 2.0),
            Bias::CENTER,
            vec![
                markers::swatch(kit, markers::hue(palette, group.color), SQUARE),
                kit.dense_field(&group.name, "Name it").weighted(1.0, true),
                kit.words_line(&count.to_string(), true, TextAlign::Left),
                figure(kit, &odds(&first, &group.id), Role::Text, false),
                figure(kit, &odds(&second, &group.id), Role::Text, false),
            ],
        );
        let mut rows = vec![line];
        if chosen.as_deref() == Some(group.id.as_str()) {
            // Its actions under its name, as words, from the name's edge: `Edit cards  ↑ ↓  Delete`.
            let (first, last) = (index == 0, index + 1 == groups.len());
            let actions = vec![
                kit.action("Edit cards", ActionStyle::default()),
                kit.glyph("\u{2191}", first, false).with(Modifier::Describes("Move up".into())),
                kit.glyph("\u{2193}", last, false).with(Modifier::Describes("Move down".into())),
                kit.action("Delete", ActionStyle::default()),
            ];
            let start = kit.px(SQUARE) + kit.px(unit * 2.0);
            rows.push(Node::row(0, Bias::CENTER, actions).outside(vec![Modifier::Padding(start, 0, 0, 0)]));
        }
        children.push(Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth));
    }
    // New group…, and the column's More… at the line's end: Share of the deck and the palettes.
    let more = kit
        .action("More", ActionStyle { opens: true, ..ActionStyle::default() })
        .pressing(Press::new(MORE).caption("Share of the deck, the palettes"));
    children.push(
        Node::row(
            0,
            Bias::CENTER,
            vec![
                kit.action("New group", ActionStyle { opens: true, ..ActionStyle::default() }),
                Node::space().weighted(1.0, true),
                more,
            ],
        )
        .with(Modifier::FillMaxWidth),
    );
    Node::column(0, Bias::START, children).with(Modifier::FillMaxWidth)
}
