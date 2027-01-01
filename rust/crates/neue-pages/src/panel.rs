//! The Groups panel in the side column (`GroupsPanel.kt` with `column = true`, `Questions.kt`'s `QuestionsStrip`): the
//! deck's questions with the column's Hide at the end of their line, then the groups' head with `1st` and `2nd`, each
//! group on a line of its square, its name where it is edited, its count over every section and its chance of opening
//! going first and second, the chosen group's actions under its line, then New group… and More….

use neue_core::deck::deck_groups::DeckGroup;
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::input::desk_shortcuts::kbd;
use neue_core::input::desk_words;
use neue_core::input::key_chord::KeyChord;
use neue_core::model::deck::DeckSection;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::{BuilderState, GROUPS_SCROLL, SCROLL_REACH};
use crate::drafting::{self, COLOURS};
use crate::groups::{DEFAULT_HAND, at_least_one, pct_bare};
use crate::{inspector, markers, questions, sets};

/// Groups' own menu in the side column: Share of the deck and the palettes.
pub const MORE: &str = "groups:more";

/// `FIGURE`: a figure's column under `1st` and `2nd`, wide enough for `>99`.
const FIGURE: f32 = 32.0;

/// The swatch beside a group's name on the desk.
const SQUARE: f32 = 16.0;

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

/// The Groups panel as the side column holds it (`GroupsPanel(column = true)`), the column's Hide on the questions' line.
pub fn groups(kit: &Kit, state: &BuilderState, hide: bool) -> Node {
    Node::column(0, Bias::START, parts(kit, state, Stands::Column { hide }))
        .with(Modifier::FillMaxWidth)
        .with(Modifier::VerticalScrolled(kit.px(SCROLL_REACH), state.scrolled.get().groups))
        .named(GROUPS_SCROLL)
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
        Modifier::VerticalScrolled(kit.px(SCROLL_REACH), state.scrolled.get().groups),
        Modifier::Padding(0, over, 0, over),
    ])
    .named(GROUPS_SCROLL)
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
    let mut children = Vec::new();
    if let Some(draft) = &state.draft {
        return drawn_up(kit, state, draft);
    }
    let trailing = (stands == Stands::Column { hide: true })
        .then(|| inspector::hidden(kit).outside(vec![Modifier::Padding(kit.px(unit * 2.0), 0, 0, 0)]));
    children.push(questions::strip(kit, state, trailing));
    let column = stands != Stands::Tab;
    let touch = state.form.touch();
    if column {
        children.push(Node::space().with(Modifier::Height(kit.px(grid.line as f32))));
    }
    let sets = &state.groups.sets;
    let title = if sets.is_plain() { "Groups".to_string() } else { format!("Groups \u{b7} {}", sets.current().name) };
    let mut head = vec![kit.section(&title).weighted(1.0, true)];
    if !groups.is_empty() {
        head.push(figure(kit, "1st", Role::Label, true));
        head.push(figure(kit, "2nd", Role::Label, true));
    }
    if column {
        children.push(Node::row(0, Bias::CENTER, head).outside(vec![Modifier::Padding(0, kit.px(unit * 3.0), 0, 0)]));
    } else {
        // A phone's row over the deck has no room for the set in use: it is here.
        let set = sets::button(kit, state, 160.0);
        children.push(Node::row(kit.px(unit * 2.0), Bias::CENTER, vec![kit.section("Groups"), set]));
    }
    if groups.is_empty() {
        children.push(kit.words(
            "No groups yet. Press N, or hold a card in the deck and choose New group from this card.",
            false,
            true,
        ));
    }
    // In the column the actions stand under the chosen group alone: the one seen alone, else the selected card's.
    let chosen = state.chosen_group();
    for (index, group) in groups.iter().enumerate() {
        let of = |odds: &[(String, f64)]| odds.iter().find(|(k, _)| *k == group.id).map(|(_, p)| pct_bare(*p));
        let row = Line {
            group,
            place: (index == 0, index + 1 == groups.len()),
            odds: [of(&first), of(&second)].map(Option::unwrap_or_default),
            actions: !column || chosen == Some(group.id.as_str()),
            lined: column && !touch,
        };
        children.push(row.draw(kit, state));
    }
    // New group…, and in the column More… at the line's end: Share of the deck and the palettes.
    let new = Press::new(drafting::NEW).tip("Name a group, then click its cards in the main deck", Some("N"));
    let mut last = vec![kit.action("New group", ActionStyle { opens: true, ..ActionStyle::default() }).pressing(new)];
    if column {
        last.push(Node::space().weighted(1.0, true));
        let more = kit.action("More", ActionStyle { opens: true, ..ActionStyle::default() });
        last.push(more.pressing(Press::new(MORE).caption("Share of the deck, the palettes")));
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

/// A field of the panel's, pressed by `press`, saying `kept` or what is being typed in it.
fn field(kit: &Kit, state: &BuilderState, press: Press, kept: &str) -> Node {
    let written = state.typing.borrow();
    let own = written.as_ref().filter(|(field, ..)| *field == press.name);
    let (said, caret) = own.map_or((kept, None), |(_, words, caret)| (words.as_str(), Some(*caret)));
    kit.dense_typed(said, "Name it", caret).pressing(press)
}

/// The six colours of the palette in use, each `size` dp and `gap` apart: `name` and its index when pressed.
fn colours(
    kit: &Kit,
    state: &BuilderState,
    (size, caption): (f32, &str),
    chosen: i32,
    name: impl Fn(i32) -> String,
) -> Vec<Node> {
    let palette = markers::palette(&state.prefs.group_palette);
    let one = |at: i32| {
        let press = Press::new(name(at)).caption(caption);
        let colour = markers::said(markers::hue(palette, at));
        let is = Is::a(What::Choice).called(format!("{colour}, colour {} of 6", at + 1)).on(at == chosen);
        markers::swatch_of(kit, markers::hue(palette, at), size, at == chosen).pressing(press).is(is)
    };
    (0..6).map(one).collect()
}

/// One group, edited where it stands (`GroupRow`).
struct Line<'a> {
    group: &'a DeckGroup,
    /// Whether it is the first of them, and the last.
    place: (bool, bool),
    /// Its chance of opening going first, and going second.
    odds: [String; 2],
    /// Its `Edit cards  ↑ ↓  Delete` under it.
    actions: bool,
    /// On lines of 24, the side column's on the desk.
    lined: bool,
}

impl Line<'_> {
    /// The line in words: whose it is, its colour, its cards and its chances, which stand in columns of their own.
    fn aloud(&self, cards: usize, colour: &str) -> String {
        let [first, second] = &self.odds;
        let opens = if first.is_empty() && second.is_empty() {
            String::new()
        } else {
            format!(", opens {first}% going first, {second}% going second")
        };
        let cards = drafting::counted(cards);
        format!("{}, {}, {cards}{opens}", self.group.name, neue_core::kotlin::lowercase(colour))
    }

    fn draw(&self, kit: &Kit, state: &BuilderState) -> Node {
        let unit = tokens().grid.unit as f32;
        let (group, id, touch) = (self.group, &self.group.id, state.form.touch());
        let alone = state.alone.as_deref() == Some(id.as_str());
        let named = |what: &str| format!("{what}{id}");
        // A finger's square.
        let size = if touch { 32.0 } else { SQUARE };
        let palette = markers::palette(&state.prefs.group_palette);
        let hue = markers::hue(palette, group.color);
        let press = Press::new(named(drafting::SQUARE)).caption(if alone { "Show all" } else { "Isolate" }).with_menu();
        let square = markers::swatch(kit, hue, size)
            .pressing(press.told(self.aloud(state.held_by(id), markers::said(hue))))
            .outside(vec![Modifier::Named(named(COLOURS))]);
        let role = if alone { Role::TextMedium } else { Role::Text };
        let name = Press::field(named(drafting::NAME)).told(format!("Name it, {}", group.name));
        let line = Node::row(
            kit.px(unit * 2.0),
            Bias::CENTER,
            vec![
                square,
                field(kit, state, name, &group.name).weighted(1.0, true),
                kit.words_line(&state.held_by(id).to_string(), true, TextAlign::Left),
                figure(kit, &self.odds[0], role, false),
                figure(kit, &self.odds[1], role, false),
            ],
        );
        let mut rows = vec![line];
        // Its colours stay out while the pointer is on them or its square.
        let hues = || {
            let (size, gap) = if touch { (32.0, 8.0) } else { (14.0, 3.0) };
            let hue = |at| format!("{}{at}:{id}", drafting::HUE);
            Node::row(kit.px(gap), Bias::START, colours(kit, state, (size, "Colour"), group.color, hue))
                .outside(vec![Modifier::Named(named(COLOURS))])
        };
        let out = state.swatches.out(id);
        if touch && out {
            rows.push(hues());
        }
        if self.actions {
            // Its actions under its name, as words, from the name's edge: `Edit cards  ↑ ↓  Delete`.
            let whose = |press: Press, words: &str| press.told(format!("{words}, {}", group.name));
            let word = |words: &str, what: &str| {
                kit.action(words, ActionStyle::default()).pressing(whose(Press::new(named(what)), words))
            };
            let arrow = |glyph: &str, what: &str, label: &str, (off, why): (bool, &str)| {
                let press = Press::labelled(named(what), label).unless(off, Some(why));
                kit.glyph(glyph, off, false).pressing(whose(press, label))
            };
            let mut actions = if out && !touch {
                vec![hues()]
            } else {
                vec![
                    word("Edit cards", drafting::CARDS),
                    arrow("\u{2191}", drafting::UP, "Move up", (self.place.0, "Already first")),
                    arrow("\u{2193}", drafting::DOWN, "Move down", (self.place.1, "Already last")),
                ]
            };
            // Beside Move down a thumb could delete a group: a finger's is in the row's menu.
            if !touch && !out {
                actions.push(word("Delete", drafting::DELETE));
            }
            let start = kit.px(size) + kit.px(unit * 2.0);
            let gap = if touch { kit.px(unit * 2.0) } else { 0 };
            rows.push(Node::row(gap, Bias::CENTER, actions).outside(vec![Modifier::Padding(start, 0, 0, 0)]));
        }
        let pad = if self.lined { 0 } else { kit.px(unit) };
        // The whole line has a menu, and no press of its own.
        let own = Press { hands: true, ..Press::new(named(drafting::ROW)).with_menu() };
        Node::column(0, Bias::START, rows)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(0, pad, 0, pad))
            .outside(vec![Modifier::Press(own)])
    }
}

/// How a card is put in the group being drawn up, by the hand and by the keys where there are any.
fn chosen_by(kit: &Kit) -> String {
    let click = "Click cards in the deck \u{2014} main, extra or side \u{2014} to add or remove them";
    if kit.touch || !kit.has_keys() {
        return click.to_string();
    }
    let chord = KeyChord { key: "space", ctrl: false, shift: true, alt: false };
    format!("{click}, or {} on the card picked", kbd(&chord, cfg!(target_os = "macos")))
}

/// The group being drawn up, in the panel's place: its name, its colour, how many cards it has, and Save.
fn drawn_up(kit: &Kit, state: &BuilderState, draft: &GroupDraft) -> Vec<Node> {
    let hue = |at| format!("{}{at}", drafting::DRAFT_HUE);
    let hues = colours(kit, state, (20.0, "Pick"), draft.color, hue);
    let word = |words: &str, name: &str, primary: bool| {
        kit.action(words, ActionStyle { primary, ..ActionStyle::default() }).pressing(Press::new(name))
    };
    let mut last = Vec::new();
    if !draft.is_new() {
        let press = Press::new(drafting::DRAFT_DELETE).tip("Delete the group. Its cards stay in the deck", None);
        last.push(kit.action("Delete group", ActionStyle::default()).pressing(press));
    }
    last.push(Node::space().weighted(1.0, true));
    last.push(word("Cancel", drafting::DRAFT_CANCEL, false));
    last.push(word("Save group", drafting::DRAFT_SAVE, true));
    vec![
        kit.label(if draft.is_new() { "New group" } else { "Edit group" }, false),
        field(kit, state, Press::field(drafting::DRAFT_NAME), &draft.name).with(Modifier::FillMaxWidth),
        Node::row(kit.px(4.0), Bias::START, hues),
        kit.words(&drafting::counted(draft.selection.len()), false, false),
        kit.words(&chosen_by(kit), false, true),
        Node::row(kit.px(tokens().grid.gutter as f32), Bias::CENTER, last).with(Modifier::FillMaxWidth),
    ]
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
            kit.section("Palette"),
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
