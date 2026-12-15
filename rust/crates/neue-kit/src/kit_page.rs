//! The kit's own specimen page, as the studio draws it (`tools/shoot.sh --kit=specimen`, `KitStudio.kt`): every component
//! on one page, on the grid, with each element named as the studio names it in `fixtures/ui/kit/bounds.json`, so the two
//! can be laid side by side element for element (`docs/rust/R3.md`).

use skia_safe::textlayout::TextAlign;

use crate::kit::{ActionStyle, Kit, MENU_MIN, MenuEntry};
use crate::layout::{Bias, INFINITY, Modifier, Node};
use crate::tokens::tokens;

/// The words the studio puts in the name field with `--kit-words=made-up`.
pub const MADE_UP_NAME: &str = "Made-up Name";

/// `NuGrid.span(n)`: n modules and the gutters between them, in dp.
fn span(n: i32) -> f32 {
    let grid = tokens().grid;
    (grid.module * n + grid.gutter * (n - 1).max(0)) as f32
}

/// A row of the specimen: its name in a label two modules and a gutter wide, then what it shows (`Line`).
fn line(kit: &Kit, name: &str, content: Vec<Node>) -> Node {
    let grid = tokens().grid;
    let label = kit.label(name, false).outside(vec![
        Modifier::Width(kit.px(span(2) + grid.gutter as f32)),
        Modifier::Named(format!("line {name} / name")),
    ]);
    let row = Node::row(kit.px((grid.unit * 2) as f32), Bias::CENTER, content).named(format!("line {name} / row"));
    Node::row(0, Bias::CENTER, vec![label, row]).named(format!("line {name}"))
}

/// A gap a pane wide, as the specimen's rows put between groups (`Box(Modifier.width(NuGrid.pane))`).
fn pane(kit: &Kit) -> Node {
    Node::space().with(Modifier::Width(kit.px(tokens().grid.pane as f32)))
}

/// What the page's controls show. The studio's is the default; another is how a test draws a control in a state the
/// studio's page does not show, to prove the comparison notices it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageState {
    /// The play chosen in the first row of choices: 0 is TCG.
    pub play: usize,
    /// Whether the Groups toggle is on.
    pub groups: bool,
}

impl Default for PageState {
    fn default() -> Self {
        PageState { play: 0, groups: true }
    }
}

/// The whole page as the studio draws it.
pub fn page(kit: &Kit) -> Node {
    page_with(kit, PageState::default())
}

/// The whole page with its controls in `state`, read top to bottom as `KitStudio.kt`'s is.
#[allow(clippy::too_many_lines)]
pub fn page_with(kit: &Kit, state: PageState) -> Node {
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let action = |label: &str, style: ActionStyle, name: &str| kit.action(label, style).named(format!("action {name}"));
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let glyphs = [
        ("\u{2190}", "Move left"),
        ("\u{2191}", "Move up"),
        ("\u{2192}", "Move right"),
        ("\u{2193}", "Move down"),
        ("\u{00d7}", "Close"),
        ("\u{2039}", "Previous"),
        ("\u{203a}", "Next"),
    ];
    let left = Node::column(
        px(grid.unit * 2),
        Bias::START,
        vec![
            kit.label("Neue UI", false).named("head label"),
            kit.title("The kit, in words", false).named("head title"),
            Node::space().with(Modifier::Padding(0, px(grid.line), 0, 0)),
            line(
                kit,
                "Text 14 / 20",
                vec![kit.words("Everything you read, and every action", false, false).named("text")],
            ),
            line(
                kit,
                "Medium",
                vec![kit.words("What is chosen, on, or the one to press", true, false).named("medium")],
            ),
            line(
                kit,
                "Label 12 / 16",
                vec![kit.label("Labels above what they name: 150 of 14,709 \u{00b7} Ctrl K", false).named("label")],
            ),
            line(kit, "Quiet", vec![kit.words("Off, not chosen, disabled, a placeholder", false, true).named("quiet")]),
            line(kit, "Title 20 / 28", vec![kit.title("lab \u{00b7} 8000 \u{00b7} 58%", false).named("title")]),
            Node::space().with(Modifier::Padding(0, kit.px(grid.line as f32 / 2.0), 0, 0)),
            line(
                kit,
                "Actions",
                vec![
                    action("Import", opens, "import"),
                    Node::stack((Bias::START, Bias::START), vec![action("Export", opens, "export")])
                        .named("action export tip"),
                    action("Picture", opens, "picture"),
                    action("Undo", ActionStyle::default(), "undo"),
                    action("Redo", ActionStyle { disabled: true, ..ActionStyle::default() }, "redo"),
                    action("All decks", ActionStyle { goes: true, ..ActionStyle::default() }, "all decks"),
                    action("Save", ActionStyle { primary: true, ..ActionStyle::default() }, "save"),
                ],
            ),
            line(
                kit,
                "Glyphs",
                glyphs.iter().map(|(g, l)| kit.glyph(g, false, false).named(format!("glyph {l}"))).collect(),
            ),
            line(
                kit,
                "Choice.row",
                vec![
                    kit.choice_row(state.play, &["TCG", "OCG", "Genesys"]).named("choice play"),
                    pane(kit),
                    kit.choice_row(1, &["As is", "Fitted", "Separate"]).named("choice arrangement"),
                ],
            ),
            line(kit, "Choice.menu", vec![kit.choice_menu("Prism").named("choice palette")]),
            line(
                kit,
                "Toggle",
                vec![
                    kit.toggle(true, "Auto save", false).named("toggle auto save"),
                    pane(kit),
                    kit.toggle(state.groups, "Groups", true).named("toggle groups"),
                    kit.toggle(false, "Side", true).named("toggle side"),
                ],
            ),
            line(
                kit,
                "Amount",
                vec![
                    kit.amount("12%", false, false).named("amount share"),
                    pane(kit),
                    kit.count(3, 0, 3).named("amount copies"),
                ],
            ),
            line(
                kit,
                "Field",
                vec![
                    kit.field(MADE_UP_NAME, Some("Name"), "")
                        .outside(vec![Modifier::Width(kit.px(span(3))), Modifier::Named("field name".into())]),
                    kit.field("", Some("Search"), "Search 14,709 cards")
                        .outside(vec![Modifier::Width(kit.px(span(3))), Modifier::Named("field search".into())]),
                ],
            ),
            line(
                kit,
                "Keys, busy, figure",
                vec![
                    kit.words("Search", false, false).named("keys words"),
                    kit.keys("Ctrl K").named("keys"),
                    pane(kit),
                    kit.working("Art", Some("13,880 of 14,709")).named("working"),
                    pane(kit),
                    kit.figure("Opens", "99").named("figure"),
                ],
            ),
            line(
                kit,
                "Tag",
                vec![
                    kit.tag("Hand traps", true, Some("6")).named("tag hand traps"),
                    kit.tag("Breakers", false, Some("8")).named("tag breakers"),
                ],
            ),
        ],
    )
    .with(Modifier::Width(kit.px(span(9))));
    let entry = |label: &str, hint: Option<&str>| MenuEntry {
        label: label.into(),
        hint: hint.map(Into::into),
        ..MenuEntry::default()
    };
    let entries = vec![
        entry("Open it large", Some("Hold")),
        entry("Add a copy", Some("Right-click the pool")),
        entry("Take a copy out", Some("Right-click")),
        MenuEntry { separator_before: true, ..entry("Move to the Side Deck", None) },
        entry("Put in a group", Some("\u{2192}")),
        entry("Artwork 1 / 2", Some("A")),
        MenuEntry { separator_before: true, disabled: true, ..entry("Write its effect\u{2026}", None) },
        MenuEntry { separator_before: true, ..entry("Take every copy out", None) },
    ];
    let right = Node::column(
        px(grid.line),
        Bias::START,
        vec![
            kit.label("A menu, on a ground", false).named("menu label"),
            kit.menu(
                &entries,
                vec![Modifier::WidthIn(kit.px(MENU_MIN), kit.px(320.0)), Modifier::Named("menu".into())],
            ),
            kit.label("A note", false).named("note label"),
            kit.notice("Saved lab", Some("Undo")).named("note"),
        ],
    );
    let _ = TextAlign::Left;
    let body = Node::row(px(grid.pane), Bias::START, vec![left, right]).with(Modifier::Padding(
        px(grid.margin),
        px(grid.margin),
        px(grid.margin),
        px(grid.margin),
    ));
    Node::stack((Bias::START, Bias::START), vec![body]).with(Modifier::FillMaxSize).with(Modifier::WidthIn(0, INFINITY))
}
