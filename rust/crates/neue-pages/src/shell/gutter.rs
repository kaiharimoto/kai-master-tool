//! A long list moved by a drag in the last of its width (`Scrollbars.skiko.kt`, NEUE-UI §6.16): nothing is drawn there, and the
//! mouse over it is told *Scroll*. A finger moves a list anywhere on it, and has none of this.
//!
//! Kotlin's is the desktop's own scrollbar in no colour, whose thumb nobody sees: a press beside it goes a page that way. Here
//! a drag begins wherever the press is, and a press that goes nowhere moves nothing.

use neue_core::input::cursor_target::{CursorBox, CursorMode, CursorTarget};

use super::app::App;
use super::page::{Drawn, PageId};
use super::pointer::{flat, lists_at, scroll};
use super::{help, palette};
use crate::builder::POOL_WHEEL;
use crate::desk::{Outcome, View, Wheel};
use crate::{desk, fingers, panes, viewer};

/// How wide it is, in dp (`muScrollbarStyle`'s `thickness`).
const WIDE: f32 = 8.0;
/// The least its thumb is, in dp (`minimalHeight`): it says how far a list goes for how far the hand does.
const THUMB: f32 = 24.0;

/// The lists that have one: those `ScrollbarFor` stands beside in Kotlin, and no other. What is pressed at the right edge of any
/// other list is pressed there as ever.
const LISTS: [&str; 26] = [
    "scroll:column-card",
    "scroll:pool-filters",
    viewer::SCROLL,
    "scroll:dialog:studio:results",
    "scroll:dialog:studio:filters",
    "scroll:dialog:studio:card",
    "scroll:dialog:covers",
    "scroll:dialog:reader-contents",
    help::SCROLL,
    palette::LIST,
    "scroll:effects",
    "scroll:decks",
    "scroll:format",
    "scroll:format:event",
    "scroll:format:matchups",
    "scroll:settings:detail",
    "scroll:settings:results",
    "scroll:prep",
    "scroll:dialog:prep:list",
    "scroll:present:props",
    "scroll:world:thoughts",
    "scroll:world:page",
    "scroll:world:home",
    "scroll:world:files",
    "scroll:world:code",
    "scroll:world:terminal",
];
/// The same, for the pages whose every list has one.
const ALL_OF: [&str; 2] = ["scroll:siding:", "scroll:world:library:"];

/// A list under the hand: which, how much of it is in view, how far it may go and how far it has gone, in pixels.
struct List {
    name: String,
    edge: [f32; 4],
    most: f32,
    at: f32,
}

impl List {
    /// How far it goes for each pixel the hand does.
    fn goes(&self, density: f32) -> f32 {
        let tall = self.edge[3] - self.edge[1];
        let thumb = (tall * tall / (tall + self.most)).max(THUMB * density);
        self.most / (tall - thumb).max(1.0)
    }
}

/// A list held by its edge.
pub(super) struct Held {
    name: String,
    /// Where the hand came down, and where the list stood then.
    from: (f32, f32),
    /// Where the list was asked to be last, which may be a part of a pixel off where it is.
    asked: f32,
}

/// The list whose edge is at `at`, where it has one and any way to go.
fn over(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<List> {
    if app.builder.form.touch() || app.menu.is_some() || app.zen.deep() || app.builder.carry.is_some() {
        return None;
    }
    let list = match lists_at(app, drawn, at).into_iter().find(|list| !flat(list)) {
        Some(name) => {
            if !LISTS.contains(&name.as_str()) && !ALL_OF.iter().any(|all| name.starts_with(all)) {
                return None;
            }
            let (now, most) = drawn.placed.scroll(&name)?;
            let (_, edge) = drawn.placed.targets(&name).into_iter().find(|(own, _)| *own == name)?;
            List { name, edge, most: most as f32, at: now as f32 }
        }
        None => pool(app, drawn, at)?,
    };
    let [left, top, right, foot] = list.edge;
    if list.most <= 0.0 || at.0 < right - WIDE * drawn.density || at.0 >= right || at.1 < top || at.1 >= foot {
        return None;
    }
    // What stands over the edge and is no part of the list is pressed: the rule Ai's panel is made wider by.
    let its = |b: [f32; 4]| {
        let holds = |a: [f32; 4], b: [f32; 4]| a[0] <= b[0] + 1.0 && a[2] >= b[2] - 1.0;
        holds([left, top, right, foot], b) || holds(b, [left, top, right, foot])
    };
    drawn.placed.pressed(at.0, at.1).is_none_or(|(_, bounds)| its(bounds)).then_some(list)
}

/// The pool's cards, which are the builder's own to move.
fn pool(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<List> {
    let clear = app.page() == PageId::Builder && !app.covered() && panes::past_layer(drawn.placed, at) != Some(true);
    if !clear || drawn.placed.hit(POOL_WHEEL, at.0, at.1).is_none() {
        return None;
    }
    let (name, edge) = drawn.placed.targets(POOL_WHEEL).into_iter().next()?;
    let frame = app.builder.frame()?;
    let grid = desk::pool_grid(&app.builder, &View { page: drawn.placed, frame: &frame })?;
    Some(List { name, edge, most: grid.most() as f32, at: grid.pixels(&app.builder.pool_scroll) as f32 })
}

/// What the pointer at `at` is told there: the list's name, and what a drag of it does.
pub(super) fn told(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<(String, CursorTarget)> {
    let List { name, edge: [_, top, right, foot], .. } = over(app, drawn, at)?;
    let wide = WIDE * drawn.density;
    let bounds = CursorBox { x: right - wide, y: top, w: wide, h: foot - top };
    let target = CursorTarget { caption: Some("Scroll".to_string()), ..CursorTarget::new(CursorMode::Drag, bounds) };
    Some((name, target))
}

/// The list whose edge is pressed at `at`, held.
pub(super) fn takes(app: &App, drawn: &Drawn<'_>, at: (f32, f32)) -> Option<Held> {
    over(app, drawn, at).map(|list| Held { name: list.name, from: (at.1, list.at), asked: list.at })
}

/// The wheel over the edge of the pool's cards, where the page is told of no pointer: it turns them as it does beside it.
pub(super) fn turned(app: &mut App, drawn: &Drawn<'_>, at: (f32, f32), wheel: Wheel) -> Option<Outcome> {
    over(app, drawn, at).filter(|list| list.name == POOL_WHEEL)?;
    let frame = app.builder.frame()?;
    let grid = desk::pool_grid(&app.builder, &View { page: drawn.placed, frame: &frame })?;
    let pixels = wheel.pixels(grid.viewport, drawn.density);
    let turns = !wheel.across() && pixels.abs() >= 0.5;
    Some(Outcome { redraw: turns && app.builder.run_pool(&grid, pixels), ..Outcome::taken() })
}

impl Held {
    /// The list as far as the hand, now `y` down the window, has taken it. Whether it moved.
    pub(super) fn moved(&mut self, app: &mut App, drawn: &Drawn<'_>, y: f32) -> bool {
        let list = if self.name == POOL_WHEEL {
            let Some(frame) = app.builder.frame() else { return false };
            let view = View { page: drawn.placed, frame: &frame };
            let edge = drawn.placed.targets(POOL_WHEEL).into_iter().next().map(|(_, r)| r);
            let grid = desk::pool_grid(&app.builder, &view);
            edge.zip(grid).map(|(edge, grid)| (edge, grid.most()))
        } else {
            let edge = drawn.placed.targets(&self.name).into_iter().find(|(own, _)| *own == self.name).map(|(_, r)| r);
            edge.zip(drawn.placed.scroll(&self.name).map(|(_, most)| most))
        };
        // It is not on the page any more.
        let Some((edge, most)) = list else { return false };
        let list = List { name: String::new(), edge, most: most as f32, at: 0.0 };
        let to = (self.from.1 + (y - self.from.0) * list.goes(drawn.density)).clamp(0.0, list.most.max(0.0));
        let by = to - std::mem::replace(&mut self.asked, to);
        if self.name == POOL_WHEEL {
            let Some(frame) = app.builder.frame() else { return false };
            return fingers::scroll(&mut app.builder, &View { page: drawn.placed, frame: &frame }, by).redraw;
        }
        scroll(app, drawn, &self.name, by)
    }
}
