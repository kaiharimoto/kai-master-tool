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
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::app::App;
use super::dialog::Dialog;
use super::palette::keys;
use crate::ai::hands;
use crate::builder::Form;

/// Its title with a mouse, and with a finger.
const TITLE: &str = "Keyboard and mouse";
pub(super) const TITLE_TOUCH: &str = "Fingers";
/// Its own scrolling box: its title and its sentence stay.
pub(super) const SCROLL: &str = "scroll:dialog:help";
/// How tall its tables may be, in dp, and the room between two of their columns.
const TALL: f32 = 520.0;
const APART: f32 = 40.0;
/// The least a column is, at the letters' own size, in dp.
const COLUMN: f32 = 230.0;
/// How far down its tables stop short of its right edge, for the bar, in dp.
const BAR: f32 = 12.0;

/// The help open.
pub(super) struct Help;

impl Dialog for Help {
    fn title(&self, app: &App) -> String {
        if app.builder.form.touch() { TITLE_TOUCH } else { TITLE }.to_string()
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(if app.builder.form.touch() {
            let also = if app.keyboard { " A keyboard's shortcuts are below." } else { "" };
            format!("What a finger does to a card, and the rest of the tablet's gestures.{also}")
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

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let form = app.builder.form;
        let touch = form.touch();
        let room = room as f32 / kit.density - BAR;
        let mut tables = Vec::new();
        if touch {
            tables.push(card_gestures(kit, form, room));
            tables.push(kit.words(desk_words::TOUCH_FOOTER, false, true));
        }
        if kit.has_keys() {
            tables.push(shortcuts(kit, room, hands::enabled(app)));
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
        tables.push(gestures(kit, room, "Present: making and showing slides", &targets, &lines, true));
        let (targets, lines) = table!(duel_input, DuelTarget);
        tables.push(gestures(kit, room, "Duel: the table", &targets, &lines, true));
        let (targets, lines) = table!(shootout_input, ShootoutTarget);
        tables.push(gestures(kit, room, "Shootout: judging hands", &targets, &lines, false));
        let (targets, lines) = table!(mapper_input, MapperTarget);
        tables.push(gestures(kit, room, "Gameplay Mapper: the board library", &targets, &lines, false));
        tables.push(command_mode(kit, room));
        if !touch {
            tables.push(card_gestures(kit, form, room));
            tables.push(kit.words(
                "The index folds away: move to the left edge of the window to bring it out. F11 is immersive mode, where \
                 the top and bottom bars fold away too.",
                false,
                true,
            ));
        }
        // A list to be gone into: the dialog says what it is for, and not every key there is.
        let keys = Is::a(What::List).called("Keys and gestures").in_view();
        Some(
            Node::column(kit.px(24.0), Bias::START, tables)
                .outside(vec![
                    Modifier::Named(SCROLL.into()),
                    Modifier::HeightIn(0, kit.px(TALL)),
                    Modifier::Padding(0, 0, kit.px(BAR), 0),
                    Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(SCROLL)),
                ])
                .is(keys),
        )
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
    let words = kit.nu_text(words, Role::Label, kit.colors.ink, None, TextAlign::Left).is(Is::a(What::Heading));
    words.with(Modifier::Padding(0, kit.px(top), 0, kit.px(bottom)))
}

/// A heading as long as it is, over the rows of one thing.
fn over(kit: &Kit, words: &str) -> Node {
    kit.nu_text(words, Role::Label, kit.colors.ink, None, TextAlign::Left).with(Modifier::Padding(
        0,
        kit.px(12.0),
        0,
        kit.px(4.0),
    ))
}

/// What something does, whole, and the keys or the gesture that does it, `half` pixels wide at the most.
fn line(kit: &Kit, words: &str, does: &str, half: i32) -> Node {
    let does = kit.nu_text(does, Role::Label, kit.colors.quiet, None, TextAlign::Left);
    let does = does.outside(vec![Modifier::WidthIn(0, half)]);
    Node::row(kit.px(12.0), Bias::CENTER, vec![kit.words(words, false, false).weighted(1.0, true), does])
        .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, kit.px(6.0), 0, kit.px(6.0))])
}

/// Columns side by side in `room` dp: as many as fit, `most` at the most, and `of` shared between them in order
/// (`HelpColumns`). `column` is told half of its column in pixels, the most a gesture may take.
fn beside<T>(kit: &Kit, room: f32, of: &[T], most: usize, between: f32, column: impl Fn(&T, i32) -> Vec<Node>) -> Node {
    let fit = ((room + APART) / (COLUMN * kit.text_scale + APART)) as usize;
    let fit = fit.clamp(1, most);
    let half = kit.px(((room + APART) / fit as f32 - APART) / 2.0);
    let columns = of
        .chunks(of.len().div_ceil(fit))
        .map(|some| {
            let some = some.iter().map(|one| Node::column(0, Bias::START, column(one, half))).collect();
            Node::column(kit.px(between), Bias::START, some).weighted(1.0, true)
        })
        .collect();
    Node::row(kit.px(APART), Bias::START, columns).with(Modifier::FillMaxWidth)
}

/// The keyboard, from its own table: every scope, in two columns where they fit (`KeyTable`).
fn shortcuts(kit: &Kit, room: f32, ai_on: bool) -> Node {
    beside(kit, room, DeskScope::ENTRIES, 2, 24.0, |scope, half| {
        let mut rows = vec![heading(kit, scope.heading(), 0.0, 8.0)];
        let mut seen: Vec<(DeskAction, &str)> = Vec::new();
        // Off, there is no trace of Ai, its keys included.
        let shown = |action: &DeskAction| ai_on || !DeskAction::AI.contains(action);
        for row in desk_shortcuts::ALL.iter().filter(|r| r.scope == *scope && shown(&r.action)) {
            let said = (row.action, row.description);
            if !seen.contains(&said) {
                seen.push(said);
                let chord = desk_shortcuts::kbd(&row.chord, cfg!(target_os = "macos"));
                rows.push(line(kit, row.description, &chord, half));
            }
        }
        for own in desk_shortcuts::OURS.iter().filter(|own| own.scope == *scope) {
            rows.push(line(kit, own.description, &desk_shortcuts::kbd(&own.chord, cfg!(target_os = "macos")), half));
        }
        rows
    })
}

/// A page's gestures, from its own table (`DuelGestureTable` and its three likes). `every` heads a thing with nothing to do
/// to it too, as Kotlin's two older tables do.
fn gestures(kit: &Kit, room: f32, title: &str, targets: &[(&str, &str)], lines: &[Line], every: bool) -> Node {
    let columns = beside(kit, room, targets, targets.len().div_ceil(3), 0.0, |(target, words), half| {
        let mine =
            lines.iter().filter(|line| line.target == *target).map(|said| line(kit, said.words, said.does, half));
        let mine: Vec<Node> = mine.collect();
        if every || !mine.is_empty() { std::iter::once(over(kit, words)).chain(mine).collect() } else { mine }
    });
    Node::column(0, Bias::START, vec![heading(kit, title, 0.0, 8.0), columns])
}

/// A card's two places side by side, from the finger's table or the mouse's (`GestureTable`), and on a touch screen the
/// window's own.
fn card_gestures(kit: &Kit, form: Form, room: f32) -> Node {
    let mut places: Vec<(&str, Vec<(&str, &str)>)> = Vec::new();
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
        places.push((target.heading(), rows));
    }
    if form.touch() {
        places.push(("Anywhere", desk_touch::WINDOW.iter().map(|w| (w.description, w.gesture.label())).collect()));
    }
    beside(kit, room, &places, places.len(), 24.0, |(title, rows), half| {
        let rows = rows.iter().map(|(words, does)| line(kit, words, does, half));
        std::iter::once(heading(kit, title, 0.0, 8.0)).chain(rows).collect()
    })
}

/// Command mode: the duel played by typing and by voice (`CommandModeTable`).
fn command_mode(kit: &Kit, room: f32) -> Node {
    let row = |left: &str, right: &str, half: i32, coordinates: bool| {
        let (role, inset) = (if coordinates { Role::Label } else { Role::Text }, kit.px(5.0));
        let left = kit.nu_text(left, role, kit.colors.ink, None, TextAlign::Left);
        let left = left.outside(vec![Modifier::WidthIn(0, half)]);
        Node::row(kit.px(12.0), Bias::CENTER, vec![left, kit.words(right, false, false).weighted(1.0, true)])
            .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, inset, 0, inset)])
    };
    let rows = |title: &str, rows: &[Said], half: i32, coordinates: bool| -> Vec<Node> {
        let rows = rows.iter().map(|said| row(said.left, said.right, half, coordinates));
        std::iter::once(over(kit, title)).chain(rows).collect()
    };
    let columns = beside(kit, room, &[true, false], 2, 0.0, |written, half| {
        if !written {
            let mut said = rows("Lines to type", command_help::EXAMPLES, half, true);
            said.extend(rows("Hold M and say", command_help::SPOKEN, half, false));
            return said;
        }
        let mut said = rows("The coordinates", command_help::NOTATION, half, true);
        said.extend(rows("Verb letters, before a coordinate", command_help::LETTERS, half, true));
        said.push(over(kit, "Opening the box"));
        for opens in command_help::opening() {
            let chord = desk_shortcuts::kbd(&opens.chord, cfg!(target_os = "macos"));
            said.push(row(&chord, opens.description, half, true));
        }
        said.extend(rows("In the box", command_help::KEYS, half, true));
        said
    });
    let said = "Type a move, or hold M and say it: the Spotlight shows what it will do, and Enter makes it. Places are \
                coordinates from your side of the table, as a chessboard's squares are.";
    Node::column(
        0,
        Bias::START,
        vec![heading(kit, "Duel: command mode", 0.0, 8.0), kit.words(said, false, true), columns],
    )
}
