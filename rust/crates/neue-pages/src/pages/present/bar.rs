//! The editor's bar (`EditorBar`): back, the name, the tools and the ways out. It folds at every width: what does not fit goes
//! into More, the least used first ([`tool_fold`]), and back, the name, Export and Present never do.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::tool_fold::{self, Tool as Width};
use neue_core::present::present_model::Presentation;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;

use super::menus::{self, key_of, named_or};
use super::{Start, cards, review, with_ai};
use crate::menus::Ask;
use crate::parts::{self, Writing};
use crate::present::actions;
use crate::present::holder::Presentations;
use crate::shell::{App, Drawn, Menu, Row};

const BACK: &str = "present:bar:back";
/// The field of its name.
pub(super) const NAME: &str = "present:name";
const TOOL: &str = "present:tool:";
const MORE: &str = "present:bar:more";
const EXPORT: &str = "present:bar:export";
const WAYS: &str = "present:bar:ways";
const PRESENT: &str = "present:bar:present";

/// How high the bar is, and how far down from an action's top its menu stands, in dp.
pub(super) const HIGH: f32 = 48.0;
const BELOW: f32 = 36.0;
/// Between two tools, and round the bar, in dp.
const GAP: f32 = 4.0;
const ROUND: f32 = 12.0;
/// How far left of an action its menu stands, so the menu's words start under the action's.
const WORDS: f32 = 8.0;

/// A tool of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Undo,
    Redo,
    Slide,
    Text,
    Shape,
    Picture,
    Card,
    Insert,
    Module,
    Check,
    Style,
    Build,
}

impl Tool {
    const ALL: [Tool; 12] = [
        Tool::Undo,
        Tool::Redo,
        Tool::Slide,
        Tool::Text,
        Tool::Shape,
        Tool::Picture,
        Tool::Card,
        Tool::Insert,
        Tool::Module,
        Tool::Check,
        Tool::Style,
        Tool::Build,
    ];

    fn words(self, app: &App) -> String {
        match self {
            Tool::Undo => "Undo",
            Tool::Redo => "Redo",
            Tool::Slide => "New slide",
            Tool::Text => "Text",
            Tool::Shape => "Shape",
            Tool::Picture => "Picture",
            Tool::Card => "Card",
            Tool::Insert => "Insert",
            Tool::Module => "Module",
            Tool::Check => "Check",
            Tool::Style => "Style",
            Tool::Build => return format!("Build with {}", app.assistant()),
        }
        .to_string()
    }

    /// How soon it goes into More.
    fn rank(self) -> i32 {
        match self {
            Tool::Slide | Tool::Check => 1,
            Tool::Undo | Tool::Redo | Tool::Text | Tool::Insert | Tool::Style => 2,
            Tool::Shape | Tool::Picture | Tool::Card | Tool::Module => 3,
            Tool::Build => 4,
        }
    }

    fn opens(self) -> bool {
        matches!(self, Tool::Slide | Tool::Shape | Tool::Insert | Tool::Module | Tool::Check | Tool::Style)
    }

    fn tip(self, app: &App) -> Option<String> {
        let words = match self {
            Tool::Undo => "Undo",
            Tool::Redo => "Redo",
            Tool::Slide => "A new slide, from a layout",
            Tool::Insert => "Cards in a row, the deck, the camera, a number, a table, a chart, the deck's code",
            Tool::Module => "Slides made from the app's data: siding, matchups, odds\u{2026}",
            Tool::Check => "Review the outline, guide sources, artwork, camera and sync",
            Tool::Style => "The look of every slide",
            Tool::Build => {
                let ai = app.assistant();
                return Some(format!("{ai} fills these slides in from the deck, and checks each one"));
            }
            Tool::Text | Tool::Shape | Tool::Picture | Tool::Card => return None,
        };
        Some(words.to_string())
    }

    fn keys(self) -> Option<String> {
        match self {
            Tool::Undo => key_of(DeskAction::Undo),
            Tool::Redo => key_of(DeskAction::Redo),
            _ => None,
        }
    }

    /// Why it cannot be used now, when it cannot.
    fn off(self, present: &Presentations) -> Option<&'static str> {
        match (self, present.steps()) {
            (Tool::Undo, (None, _)) => Some("Nothing to undo"),
            (Tool::Redo, (_, None)) => Some("Nothing to redo"),
            _ => None,
        }
    }

    fn node(self, kit: &Kit, app: &App, present: &Presentations) -> Node {
        let off = self.off(present);
        let style = ActionStyle { opens: self.opens(), disabled: off.is_some(), ..ActionStyle::default() };
        let mut press = Press::new(format!("{TOOL}{}", self as u8)).unless(off.is_some(), off);
        if let Some(tip) = self.tip(app) {
            press = press.tip(&tip, self.keys().as_deref());
        }
        kit.action(&self.words(app), style).pressing(press)
    }

    /// What it does; the menu it opens stands `at`.
    fn act(self, app: &mut App, at: (f32, f32)) {
        match self {
            Tool::Undo => menus::with(app, |present| {
                present.undo();
                None
            }),
            Tool::Redo => menus::with(app, |present| {
                present.redo();
                None
            }),
            Tool::Text => menus::with(app, |present| {
                actions::insert_text(present);
                None
            }),
            Tool::Picture => super::ask_picture(app, super::Picks::New, Ask::ChoosePicture),
            Tool::Card => cards::open(app, &cards::For::New),
            Tool::Check => review::open(app),
            Tool::Build => with_ai::build(app),
            Tool::Slide | Tool::Shape | Tool::Insert | Tool::Module | Tool::Style => {
                app.menu = self.menu(app, at);
            }
        }
    }

    fn menu(self, app: &App, at: (f32, f32)) -> Option<Menu> {
        let present = app.held::<Presentations>()?;
        let p = present.open()?;
        Some(match self {
            Tool::Slide => menus::layouts(at),
            Tool::Shape => menus::shapes(at),
            Tool::Insert => menus::insert(p, at),
            Tool::Module => menus::modules(at),
            Tool::Style => menus::styles(app, present, p, at),
            _ => return None,
        })
    }
}

/// How wide a node is, in dp.
fn wide(kit: &Kit, node: &Node) -> f32 {
    measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width as f32 / kit.density
}

/// The bar's width, in dp, under which it says less, and the least of the presentation's name in it.
const TIGHT: f32 = 400.0;
const LEAST_NAME: f32 = 48.0;

/// The bar, `width` pixels wide.
pub(super) fn draw(
    kit: &Kit,
    (app, present, p): (&App, &Presentations, &Presentation),
    width: i32,
    writing: Option<&Writing>,
) -> Node {
    let phone = app.builder.form.phone();
    let room = width as f32 / kit.density;
    let named = if phone { 140.0 } else { (room * 0.235).clamp(140.0, 292.0) };
    let said = |words: &str, name: &str, tip: &str, keys: Option<DeskAction>, style: ActionStyle| {
        let keys = keys.and_then(key_of);
        kit.action(words, style).pressing(Press::new(name).tip(tip, keys.as_deref()))
    };
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let primary = ActionStyle { primary: true, ..ActionStyle::default() };
    let back = kit
        .glyph("\u{2190}", false, false)
        .pressing(Press::labelled(BACK, "All presentations").tip("All presentations", None));
    let out = "Export slides, a travel copy, a starting outline or an offline show";
    let tight = kit.large() && parts::under(kit, width, TIGHT);
    let ends = [
        said("Export", EXPORT, out, None, opens),
        said(
            if tight { "Ways" } else { "Ways to present" },
            WAYS,
            "From the start, rehearsing, the presenter view",
            None,
            opens,
        ),
        said("Present", PRESENT, "Present from this slide", Some(DeskAction::PresentFromHere), primary),
    ];
    let more = said("More", MORE, "More tools", None, opens);
    let tools: Vec<Tool> = offered(app);
    let nodes: Vec<Node> = tools.iter().map(|tool| tool.node(kit, app, present)).collect();
    let around = 2.0 * ROUND + wide(kit, &back) + GAP + 8.0 + GAP;
    let around = around + ends.iter().map(|end| wide(kit, end) + GAP).sum::<f32>();
    // Its name gives way to what is done with it: with large letters Present was off the bar's end.
    let named = if kit.large() { named.min(room - around - wide(kit, &more) - GAP).max(LEAST_NAME) } else { named };
    let fixed = around + named;
    let widths: Vec<Width> =
        tools.iter().zip(&nodes).map(|(tool, node)| Width { width: wide(kit, node), rank: tool.rank() }).collect();
    let fit = tool_fold::fit(&widths, room - fixed, GAP, wide(kit, &more) + GAP);
    let (said, caret) = parts::written(writing, NAME, &p.name);
    let name = kit.dense_typed(said, "Untitled presentation", caret).outside(vec![
        Modifier::Width(kit.px(named)),
        Modifier::Press(Press::field(NAME).tip(named_or(&p.name), None).told("Presentation title")),
    ]);
    let mut row = vec![back, name.named(NAME), Node::space().with(Modifier::Width(kit.px(8.0)))];
    row.extend(nodes.into_iter().enumerate().filter(|(i, _)| fit.shown.contains(i)).map(|(_, node)| node));
    row.push(Node::space().weighted(1.0, true));
    if fit.overflows() {
        row.push(more);
    }
    row.extend(ends);
    let round = kit.px(ROUND);
    Node::row(kit.px(GAP), Bias::CENTER, row)
        .with(Modifier::FillMaxSize)
        .with(Modifier::Padding(round, 0, round, 0))
        .outside(vec![Modifier::Width(width), Modifier::Height(kit.px(HIGH))])
}

fn offered(app: &App) -> Vec<Tool> {
    Tool::ALL.into_iter().filter(|tool| *tool != Tool::Build || app.settings().ai.enabled).collect()
}

/// Where the menu of the thing called `name` stands; `out` for one at the bar's end, whose words start under its own.
fn under(drawn: &Drawn<'_>, name: &str, out: bool) -> (f32, f32) {
    let at = drawn.placed.press_at(name).unwrap_or_default();
    let across = if out { WORDS * drawn.density } else { 0.0 };
    (at[0] - across, at[1] + BELOW * drawn.density)
}

/// Something of the bar's pressed. Whether it was.
pub(super) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    if let Some(tool) = name.strip_prefix(TOOL).and_then(|at| at.parse::<usize>().ok()) {
        if let Some(tool) = Tool::ALL.get(tool) {
            tool.act(app, under(drawn, name, false));
        }
        return true;
    }
    let of = |app: &App, menu: fn(&Presentations, &Presentation, (f32, f32)) -> Menu| {
        let present = app.held::<Presentations>()?;
        Some(menu(present, present.open()?, under(drawn, name, true)))
    };
    match name {
        BACK => app.with(|present: &mut Presentations, _| present.close()),
        EXPORT => app.menu = of(app, menus::export),
        WAYS => {
            app.menu = app.held::<Presentations>().map(|present| menus::ways(app, present, under(drawn, name, true)));
        }
        PRESENT => {
            let at = app.held::<Presentations>().map_or(0, Presentations::slide_index);
            super::present(app, Start { at, ..Start::default() });
        }
        MORE => app.menu = app.held::<Presentations>().map(|present| folded(app, present, drawn)),
        _ => return false,
    }
    true
}

/// What did not fit, in the bar's order.
fn folded(app: &App, present: &Presentations, drawn: &Drawn<'_>) -> Menu {
    let at = under(drawn, MORE, false);
    let away = |tool: &Tool| drawn.placed.press_at(&format!("{TOOL}{}", *tool as u8)).is_none();
    let rows = offered(app).into_iter().filter(away).map(|tool| {
        let words = neue_kit::kit::action_words(&tool.words(app), tool.opens(), false);
        let off = tool.off(present);
        let row = Row::new((tool as u8).to_string(), words, move |app: &mut App| tool.act(app, at));
        let row = row.unless(off.is_some(), off.unwrap_or_default());
        match tool.keys() {
            Some(keys) => row.hint(keys),
            None => row,
        }
    });
    Menu::new("tools", at, rows.collect())
}
