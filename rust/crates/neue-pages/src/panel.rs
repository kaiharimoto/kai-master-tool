//! The Groups panel in the side column (`GroupsPanel.kt` with `column = true`, `Questions.kt`'s `QuestionsStrip`): the
//! deck's questions with the column's Hide at the end of their line, then the groups' head with `1st` and `2nd`, each
//! group on a line of its square, its name where it is edited, its count over every section and its chance of opening
//! going first and second, the chosen group's actions under its line, then New group… and More….

use neue_core::input::desk_words;
use neue_core::model::deck::DeckSection;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{BuilderState, SCROLL_REACH, Selection};
use crate::groups::{DEFAULT_HAND, at_least_one, count_in, group_of, pct_bare};
use crate::markers;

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
        head.push(crate::inspector::hide_word(kit).outside(vec![Modifier::Padding(kit.px(unit * 2.0), 0, 0, 0)]));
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

/// Where the panel stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stands {
    /// In the side column, its Hide on the questions' line where it has one.
    Column { hide: bool },
    /// A phone's own tab, the width of the window.
    Tab,
}

/// What its scrolling box is called.
pub const SCROLL: &str = "scroll:groups";

/// The Groups panel as the side column holds it (`GroupsPanel(column = true)`), the column's Hide on the questions' line.
pub fn groups(kit: &Kit, state: &BuilderState, hide: bool) -> Node {
    Node::column(0, Bias::START, parts(kit, state, Stands::Column { hide }))
        .with(Modifier::FillMaxWidth)
        .with(Modifier::VerticalScrolled(kit.px(SCROLL_REACH), state.groups_scroll.get()))
        .named(SCROLL)
}

/// The panel as a phone's own tab (`GroupsPanel(fillWidth = true)`), `width` × `height` pixels: in the middle of its room
/// while it is shorter, and scrolled once it is not.
pub fn groups_tab(kit: &Kit, state: &BuilderState, width: i32, height: i32) -> Node {
    let grid = tokens().grid;
    let (across, down) = (kit.px(grid.gutter as f32), kit.px(grid.margin as f32));
    let said = Node::column(kit.px((grid.unit * 2) as f32), Bias::START, parts(kit, state, Stands::Tab))
        .outside(vec![Modifier::Padding(across, down, across, down), Modifier::FillMaxWidth]);
    let tall = measure(&said, Constraints::up_to(width, INFINITY)).bounds.height;
    let over = ((height - tall).max(0) as f32 / 2.0).round() as i32;
    said.outside(vec![
        Modifier::FillMaxWidth,
        Modifier::VerticalScrolled(kit.px(SCROLL_REACH), state.groups_scroll.get()),
        Modifier::Padding(0, over, 0, over),
    ])
    .named(SCROLL)
}

/// What the panel holds, from its top.
fn parts(kit: &Kit, state: &BuilderState, stands: Stands) -> Vec<Node> {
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
    children.push(questions(kit, state, stands == Stands::Column { hide: true }));
    let column = stands != Stands::Tab;
    let touch = state.form.touch();
    if column {
        children.push(Node::space().with(Modifier::Height(kit.px(grid.line as f32))));
    }
    let sets = &state.groups.sets;
    let title = if sets.is_plain() { "Groups".to_string() } else { format!("Groups \u{b7} {}", sets.current().name) };
    let mut head = vec![kit.label(&title, false).weighted(1.0, true)];
    if !groups.is_empty() {
        head.push(figure(kit, "1st", Role::Label, true));
        head.push(figure(kit, "2nd", Role::Label, true));
    }
    if column {
        children.push(Node::row(0, Bias::CENTER, head).outside(vec![Modifier::Padding(0, kit.px(unit * 3.0), 0, 0)]));
    } else {
        // A phone's row over the deck has no room for the set in use: it is here.
        let style = ActionStyle { opens: true, ..ActionStyle::default() };
        let set = Node::stack((Bias::START, Bias::START), vec![kit.action(&sets.current().name, style)])
            .with(Modifier::WidthIn(0, kit.px(160.0 + grid.gutter as f32)));
        children.push(Node::row(kit.px(unit * 2.0), Bias::CENTER, vec![kit.label("Groups", false), set]));
    }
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
    // A finger's square.
    let square = if touch { 32.0 } else { SQUARE };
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
                markers::swatch(kit, markers::hue(palette, group.color), square),
                kit.dense_field(&group.name, "Name it").weighted(1.0, true),
                kit.words_line(&count.to_string(), true, TextAlign::Left),
                figure(kit, &odds(&first, &group.id), Role::Text, false),
                figure(kit, &odds(&second, &group.id), Role::Text, false),
            ],
        );
        let mut rows = vec![line];
        if !column || chosen.as_deref() == Some(group.id.as_str()) {
            // Its actions under its name, as words, from the name's edge: `Edit cards  ↑ ↓  Delete`.
            let (first, last) = (index == 0, index + 1 == groups.len());
            let mut actions = vec![
                kit.action("Edit cards", ActionStyle::default()),
                kit.glyph("\u{2191}", first, false).with(Modifier::Describes("Move up".into())),
                kit.glyph("\u{2193}", last, false).with(Modifier::Describes("Move down".into())),
            ];
            // Beside Move down a thumb could delete a group.
            if !touch {
                actions.push(kit.action("Delete", ActionStyle::default()));
            }
            let start = kit.px(square) + kit.px(unit * 2.0);
            let gap = if touch { kit.px(unit * 2.0) } else { 0 };
            rows.push(Node::row(gap, Bias::CENTER, actions).outside(vec![Modifier::Padding(start, 0, 0, 0)]));
        }
        let pad = if column && !touch { 0 } else { kit.px(unit) };
        children.push(
            Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth).with(Modifier::Padding(0, pad, 0, pad)),
        );
    }
    // New group…, and in the column More… at the line's end: Share of the deck and the palettes.
    let mut last = vec![kit.action("New group", ActionStyle { opens: true, ..ActionStyle::default() })];
    if column {
        last.push(Node::space().weighted(1.0, true));
        last.push(kit.action("More", ActionStyle { opens: true, ..ActionStyle::default() }));
    }
    children.push(Node::row(0, Bias::CENTER, last).with(Modifier::FillMaxWidth));
    if !column {
        if !groups.is_empty() {
            children.push(kit.words(desk_words::groups_help(touch), false, true));
        }
        children.push(palettes(kit, state));
    }
    children
}

/// The groups' palette (`PalettePicker`): its name, which opens the others, and its six colours; open, each palette a line of
/// its own.
fn palettes(kit: &Kit, state: &BuilderState) -> Node {
    let grid = tokens().grid;
    let gap = kit.px((grid.unit * 2) as f32);
    let open = state.palettes_open;
    let now = markers::palette(&state.prefs.group_palette);
    let colours = |palette: &markers::Palette| {
        let one = |at: i32| markers::swatch(kit, markers::hue(palette, at), 10.0);
        Node::row(kit.px(2.0), Bias::CENTER, (0..6).map(one).collect())
    };
    let press = Press::new(PALETTES).caption(if open { "Fold" } else { "Palettes" });
    let head = Node::row(
        gap,
        Bias::CENTER,
        vec![
            kit.label("Palette", false),
            kit.action(now.name, ActionStyle { opens: !open, ..ActionStyle::default() }).pressing(press),
            Node::space().weighted(1.0, true),
            colours(now),
        ],
    )
    .with(Modifier::FillMaxWidth);
    let mut lines = vec![head];
    if open {
        lines.extend(markers::PALETTES.iter().map(|palette| {
            let chosen = palette.id == now.id;
            let press = Press::new(format!("{PALETTE}{}", palette.id)).caption(if chosen { "In use" } else { "Use" });
            let name = kit.words(palette.name, chosen, !chosen).weighted(1.0, true);
            Node::row(gap, Bias::CENTER, vec![name, colours(palette)])
                .with(Modifier::FillMaxWidth)
                .with(Modifier::HeightIn(kit.px(grid.line as f32), INFINITY))
                .pressing(press)
        }));
    }
    Node::column(0, Bias::START, lines).with(Modifier::FillMaxWidth).with(Modifier::Padding(0, gap, 0, 0))
}

/// The palettes' own word, which opens and folds them.
pub const PALETTES: &str = "groups:palettes";
/// A palette chosen, by its id.
pub const PALETTE: &str = "groups:palette:";
