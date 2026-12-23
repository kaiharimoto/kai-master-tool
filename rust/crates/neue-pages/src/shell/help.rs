//! The help (`HelpDialog`): every key and every gesture there is, drawn from the tables that do the work, so it cannot say
//! one that does nothing. With a mouse it is the keyboard and the mouse; for a finger it is the finger's.

use neue_core::duel::text::command_help::{self, Row as Said};
use neue_core::input::desk_mouse::{self, MouseTarget};
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskScope};
use neue_core::input::desk_touch::{self, TouchGesture};
use neue_core::input::desk_words;
use neue_core::input::duel_input::{self, DuelTarget};
use neue_core::input::mapper_input::{self, MapperTarget};
use neue_core::input::present_input::{self, PresentTarget};
use neue_core::input::shootout_input::{self, ShootoutTarget};
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use skia_safe::textlayout::TextAlign;

use super::app::App;
use super::dialog::Dialog;
use super::palette::keys;
use crate::builder::Form;

/// Its title with a mouse, and with a finger.
const TITLE: &str = "Keyboard and mouse";
pub(super) const TITLE_TOUCH: &str = "Fingers";
/// Its own scrolling box: its title and its sentence stay.
pub(super) const SCROLL: &str = "scroll:dialog:help";
/// How tall its tables may be, in dp, and the room between two of their columns.
const TALL: f32 = 520.0;
const APART: f32 = 40.0;

/// The help open.
pub(super) struct Help;

impl Dialog for Help {
    fn title(&self, app: &App) -> String {
        if app.builder.form.touch() { TITLE_TOUCH } else { TITLE }.to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(if app.builder.form.touch() {
            "What a finger does to a card, and the rest of the tablet's gestures.".to_string()
        } else {
            let palette = keys(DeskAction::Palette).unwrap_or_default();
            format!(
                "Every shortcut in Neue Master Tool, and what the mouse does to a card. The palette, {palette}, reaches \
                 every shortcut by name."
            )
        })
    }

    fn width(&self) -> f32 {
        896.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let form = app.builder.form;
        let (touch, narrow) = (form.touch(), form == Form::Phone { tall: true });
        let mut tables = Vec::new();
        if touch {
            tables.push(card_gestures(kit, form));
            tables.push(kit.words(desk_words::TOUCH_FOOTER, false, true));
        } else {
            tables.push(shortcuts(kit));
        }
        let rows = |of: &[(&'static str, &'static str, &'static str)]| -> Vec<Line> {
            of.iter().map(|(target, words, does)| Line { target, words, does }).collect()
        };
        macro_rules! table {
            ($module:ident, $target:ident) => {{
                let all = if touch { $module::TOUCH } else { $module::MOUSE };
                let said: Vec<_> = all.iter().map(|b| (b.target.name(), b.description, b.gesture)).collect();
                let targets: Vec<_> = $target::ENTRIES.iter().map(|t| (t.name(), t.heading())).collect();
                (targets, rows(&said))
            }};
        }
        let (targets, lines) = table!(present_input, PresentTarget);
        tables.push(gestures(kit, narrow, "Present: making and showing slides", &targets, &lines, true));
        let (targets, lines) = table!(duel_input, DuelTarget);
        tables.push(gestures(kit, narrow, "Duel: the table", &targets, &lines, true));
        let (targets, lines) = table!(shootout_input, ShootoutTarget);
        tables.push(gestures(kit, narrow, "Shootout: judging hands", &targets, &lines, false));
        let (targets, lines) = table!(mapper_input, MapperTarget);
        tables.push(gestures(kit, narrow, "Gameplay Mapper: the board library", &targets, &lines, false));
        tables.push(command_mode(kit, narrow));
        if !touch {
            tables.push(card_gestures(kit, form));
            tables.push(kit.words(
                "The index folds away: move to the left edge of the window to bring it out. F11 is immersive mode, where \
                 the top and bottom bars fold away too.",
                false,
                true,
            ));
        }
        Some(Node::column(kit.px(24.0), Bias::START, tables).outside(vec![
            Modifier::Named(SCROLL.into()),
            Modifier::HeightIn(0, kit.px(TALL)),
            Modifier::Padding(0, 0, kit.px(12.0), 0),
            Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(SCROLL)),
        ]))
    }
}

/// One row of a page's gestures: what the press is on, what it does, and the gesture's words.
struct Line {
    target: &'static str,
    words: &'static str,
    does: &'static str,
}

/// A heading in Label, `top` and `bottom` dp of paper round it.
fn heading(kit: &Kit, words: &str, top: f32, bottom: f32) -> Node {
    kit.label(words, false).with(Modifier::Padding(0, kit.px(top), 0, kit.px(bottom)))
}

/// What something does, on two lines at most, and the keys or the gesture that does it.
fn line(kit: &Kit, words: &str, does: &str) -> Node {
    Node::row(kit.px(12.0), Bias::CENTER, vec![two_lines(kit, words).weighted(1.0, true), kit.keys(does)])
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(6.0), 0, kit.px(6.0))])
}

fn two_lines(kit: &Kit, words: &str) -> Node {
    kit.nu_text(words, Role::Text, kit.colors.ink, Some(2), TextAlign::Left)
}

/// Columns side by side, sharing the width; on a phone (`narrow`) one under another, where a share of the width held a
/// letter or two of what a gesture does.
fn beside(kit: &Kit, narrow: bool, columns: Vec<Vec<Node>>, between: f32) -> Node {
    if narrow {
        let columns = columns.into_iter().map(|column| Node::column(kit.px(between), Bias::START, column));
        return Node::column(kit.px(APART), Bias::START, columns.collect()).with(Modifier::FillMaxWidth);
    }
    let columns = columns
        .into_iter()
        .map(|column| Node::column(kit.px(between), Bias::START, column).weighted(1.0, true))
        .collect();
    Node::row(kit.px(APART), Bias::START, columns).with(Modifier::FillMaxWidth)
}

/// The keyboard, from its own table: every scope, two columns of them (`KeyTable`).
fn shortcuts(kit: &Kit) -> Node {
    let narrow = false;
    let scopes = DeskScope::ENTRIES;
    let columns = scopes
        .chunks(scopes.len().div_ceil(2))
        .map(|scopes| {
            scopes
                .iter()
                .map(|scope| {
                    let mut rows = vec![heading(kit, scope.heading(), 0.0, 8.0)];
                    let mut seen: Vec<(DeskAction, &str)> = Vec::new();
                    // Ai is not here yet (R7.8), and off there is no trace of it, its keys included.
                    for row in
                        desk_shortcuts::ALL.iter().filter(|r| r.scope == *scope && !DeskAction::AI.contains(&r.action))
                    {
                        let said = (row.action, row.description);
                        if !seen.contains(&said) {
                            seen.push(said);
                            let chord = desk_shortcuts::kbd(&row.chord, cfg!(target_os = "macos"));
                            rows.push(line(kit, row.description, &chord));
                        }
                    }
                    Node::column(0, Bias::START, rows)
                })
                .collect()
        })
        .collect();
    beside(kit, narrow, columns, 24.0)
}

/// A page's gestures, from its own table: three things it can be done to a column (`DuelGestureTable` and its three
/// likes). `every` heads a thing with nothing to do to it too, as Kotlin's two older tables do.
fn gestures(kit: &Kit, narrow: bool, title: &str, targets: &[(&str, &str)], lines: &[Line], every: bool) -> Node {
    let columns = targets
        .chunks(3)
        .map(|targets| {
            let mut column = Vec::new();
            for (target, words) in targets {
                let mine: Vec<&Line> = lines.iter().filter(|line| line.target == *target).collect();
                if every || !mine.is_empty() {
                    column.push(heading(kit, words, 12.0, 4.0));
                }
                column.extend(mine.into_iter().map(|said| line(kit, said.words, said.does)));
            }
            column
        })
        .collect();
    Node::column(0, Bias::START, vec![heading(kit, title, 0.0, 8.0), beside(kit, narrow, columns, 0.0)])
}

/// A card's two places side by side, from the finger's table or the mouse's (`GestureTable`), and on a touch screen the
/// window's own.
fn card_gestures(kit: &Kit, form: Form) -> Node {
    let narrow = form == Form::Phone { tall: true };
    let column = |title: &str, rows: Vec<(&str, &str)>| -> Vec<Node> {
        std::iter::once(heading(kit, title, 0.0, 8.0))
            .chain(rows.into_iter().map(|(words, does)| line(kit, words, does)))
            .collect()
    };
    let mut columns = Vec::new();
    for target in MouseTarget::ENTRIES {
        let rows = if form.touch() {
            // Upright on a phone the deck is above the pool, and the pool's drag is a hold, then up.
            let upright = form == Form::Phone { tall: true };
            let words = |b: &desk_touch::TouchBinding| {
                let drag = b.target == MouseTarget::Pool && b.gesture == TouchGesture::Drag;
                if drag { desk_words::pool_drag(upright) } else { b.description }
            };
            desk_touch::ALL.iter().filter(|b| b.target == *target).map(|b| (words(b), b.gesture.label())).collect()
        } else {
            desk_mouse::ALL.iter().filter(|b| b.target == *target).map(|b| (b.description, b.gesture.label())).collect()
        };
        columns.push(column(target.heading(), rows));
    }
    if form.touch() {
        let rows = desk_touch::WINDOW.iter().map(|w| (w.description, w.gesture.label())).collect();
        columns.push(column("Anywhere", rows));
    }
    beside(kit, narrow, columns, 0.0)
}

/// Command mode: the duel played by typing and by voice (`CommandModeTable`).
fn command_mode(kit: &Kit, narrow: bool) -> Node {
    let rows = |title: &str, rows: &[Said], coordinates: bool| -> Vec<Node> {
        let inset = kit.px(5.0);
        std::iter::once(heading(kit, title, 12.0, 4.0))
            .chain(rows.iter().map(|row| {
                let left = if coordinates { kit.label(row.left, false) } else { kit.words(row.left, false, false) };
                Node::row(kit.px(12.0), Bias::CENTER, vec![left, two_lines(kit, row.right).weighted(1.0, true)])
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, inset, 0, inset)])
            }))
            .collect()
    };
    let mut first = rows("The coordinates", command_help::NOTATION, true);
    first.extend(rows("Verb letters, before a coordinate", command_help::LETTERS, true));
    first.push(heading(kit, "Opening the box", 12.0, 4.0));
    for row in command_help::opening() {
        let chord = desk_shortcuts::kbd(&row.chord, cfg!(target_os = "macos"));
        let inset = kit.px(5.0);
        let words = two_lines(kit, row.description).weighted(1.0, true);
        first.push(
            Node::row(kit.px(12.0), Bias::CENTER, vec![kit.label(&chord, false), words])
                .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, inset, 0, inset)]),
        );
    }
    first.extend(rows("In the box", command_help::KEYS, true));
    let mut second = rows("Lines to type", command_help::EXAMPLES, true);
    second.extend(rows("Hold M and say", command_help::SPOKEN, false));
    let said = "Type a move, or hold M and say it: the Spotlight shows what it will do, and Enter makes it. Places are \
                coordinates from your side of the table, as a chessboard's squares are.";
    Node::column(
        0,
        Bias::START,
        vec![
            heading(kit, "Duel: command mode", 0.0, 8.0),
            kit.words(said, false, true),
            beside(kit, narrow, vec![first, second], 0.0),
        ],
    )
}
