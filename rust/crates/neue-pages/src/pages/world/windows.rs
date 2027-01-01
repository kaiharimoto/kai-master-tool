//! A window's frame (`WindowFrame.kt`, `docs/world/DESKTOP.md` §2.3): the ink bar with its name, its app's own tools and
//! `–  ↗  ×` in paper, the body on the ground held for it, and one ink line round the whole. The marks are [`super::marks`]'.
//! What a hand does to it is [`super::hands`]'s.

use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::desk_model::{DeskOp, DeskWindow, Direction, WindowMode};
use neue_core::world::desk::geometry::DeskArea;
use neue_core::world::world::AI;
use neue_kit::grounds::Ground;
use neue_kit::kit::{Role, action_words};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::view::{View, title_height};
use super::{CLOSE, EDGE, MAXIMISE, MINIMISE, TITLE, WINDOW, marks};
use crate::shell::{App, Row, WALL};
use crate::world::on_worlds;

/// The bands that resize a window, and their corners, dp; the top's is thin, so the bar's drag keeps the rest.
const BAND: f32 = 6.0;
const CORNER: f32 = 12.0;
const TOP_BAND: f32 = 3.0;
/// How much of a window shows while Ai works in the one in front.
const RECEDED: f32 = 0.45;

/// What a window's box is called, over every list under it.
pub(super) fn wall(app: &str) -> String {
    format!("{WALL}win:{app}")
}

impl View<'_> {
    /// Whether the windows Ai is not in step back.
    fn receding(&self) -> bool {
        let (desk, prefs) = (&self.worlds.desk, &self.app.settings().world);
        let d = &desk.desk;
        d.working && prefs.follow && prefs.recede && !desk.recede_broken && d.ai.is_some() && d.ai == d.front
    }

    /// `WindowFrame`: a window, and where it stands on the desktop, in pixels. None for an app this version does not know.
    pub(super) fn window(&self, w: &DeskWindow, area: &DeskArea) -> Option<(i32, i32, Node)> {
        let app = w.app_ref()?;
        let rect = w.rect(area).ok()?;
        let size = (self.px(rect.w as f32), self.px(rect.h as f32));
        let bar = self.px(title_height(self.finger()));
        let (kit, front) = (self.kit, self.worlds.desk.desk.front.as_deref() == Some(w.app.as_str()));
        let room = (size.0, (size.1 - bar).max(0));
        let mut body = vec![
            Modifier::Width(room.0),
            Modifier::Height(room.1),
            Modifier::Clip,
            Modifier::Named(format!("world:body:{}", w.app)),
        ];
        if self.receding() && !front {
            body.push(Modifier::Alpha(RECEDED));
        }
        let body = Node::stack((Bias::START, Bias::START), vec![self.content(&app, room)]).outside(body);
        let mut layers = vec![Node::column(0, Bias::START, vec![self.title_bar(w, &app, bar), body])];
        if !self.finger() && w.mode == WindowMode::Normal {
            layers.push(self.bands(&w.app, size));
        }
        let frame = Node::stack((Bias::START, Bias::START), layers).outside(vec![
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            marks::edge(kit.colors.ink, kit.density),
            Modifier::Ground(Ground::Over(kit.colors.paper)),
            Modifier::Named(wall(&w.app)),
            Modifier::Press(Press::new(format!("{WINDOW}{}", w.app)).dragged()),
        ]);
        let (dx, dy) = self.page.hands.window_drag(&w.app);
        Some((self.px(rect.x as f32 + dx), self.px(rect.y as f32 + dy), frame))
    }

    fn title_bar(&self, w: &DeskWindow, app: &AppRef, tall: i32) -> Node {
        let desk = &self.worlds.desk;
        let key = &w.app;
        let mut said = vec![self.bar_words(&desk.title(key))];
        if matches!(app, AppRef::Made(_)) {
            said.push(self.bar_words("by Ai"));
        }
        if let Some(context) = self.context(app) {
            let words = self.bar_words(&format!("\u{b7} {context}"));
            said.push(words.outside(vec![Modifier::WidthIn(0, self.px(360.0))]).weighted(1.0, false));
        }
        // With the avatar kept at home, the window Ai works in shows its still mark.
        if !self.app.settings().world.avatar && desk.desk.ai.as_ref() == Some(key) {
            said.push(self.mark(14.0));
        }
        let drag = Press::new(format!("{TITLE}{key}")).caption("Move").with_menu().dragged();
        let drag = Node::row(self.px(8.0), Bias::CENTER, said).outside(vec![
            Modifier::FillMaxHeight,
            Modifier::Press(drag),
            Modifier::Padding(self.px(16.0), 0, self.px(8.0), 0),
        ]);
        let maximised = w.mode == WindowMode::Maximised;
        let (glyph, words) = if maximised { ("\u{2199}", "Restore") } else { ("\u{2197}", "Maximise") };
        let row = vec![
            drag.weighted(1.0, true),
            Node::row(self.px(4.0), Bias::CENTER, self.tools(app)),
            self.bar_glyph("\u{2013}", "Minimise", format!("{MINIMISE}{key}"), tall),
            self.bar_glyph(glyph, words, format!("{MAXIMISE}{key}"), tall),
            self.bar_glyph("\u{d7}", "Close", format!("{CLOSE}{key}"), tall),
        ];
        Node::row(0, Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Height(tall),
            marks::bar(self.kit.colors.ink),
            Modifier::Named(format!("world:bar:{key}")),
        ])
    }

    /// `BarWords`: words on a window's bar, paper on its ink.
    pub(super) fn bar_words(&self, words: &str) -> Node {
        self.kit.nu_text(words, Role::Label, self.kit.colors.paper, Some(1), TextAlign::Left)
    }

    /// `BarAction`: an app's own tool on its bar.
    pub(super) fn bar_action(&self, words: &str, opens: bool, press: Press) -> Node {
        let pad = self.px(8.0);
        let said = self.bar_words(&action_words(words, opens, false));
        Node::stack((Bias::CENTER, Bias::CENTER), vec![said]).outside(vec![
            Modifier::FillMaxHeight,
            Modifier::HeightIn(self.px(24.0), INFINITY),
            Modifier::Press(Press { label: Some(words.into()), ..press }),
            Modifier::Padding(pad, 0, pad, 0),
        ])
    }

    /// `BarGlyph`: one of `–  ↗  ×`, a square as tall as the bar.
    fn bar_glyph(&self, glyph: &str, does: &str, name: String, side: i32) -> Node {
        let glyph = self.kit.nu_text(glyph, Role::Text, self.kit.colors.paper, Some(1), TextAlign::Left);
        Node::stack((Bias::CENTER, Bias::CENTER), vec![glyph]).outside(vec![
            Modifier::Width(side),
            Modifier::Height(side),
            Modifier::Press(Press::labelled(name, does).tip(does, None)),
        ])
    }

    /// `ResizeBands`: the edges and the corners, the last on top.
    fn bands(&self, app: &str, (w, h): (i32, i32)) -> Node {
        let (band, corner, top) = (self.px(BAND), self.px(CORNER), self.px(TOP_BAND));
        let (across, down) = ((w - 2 * corner).max(0), (h - 2 * corner).max(0));
        let bands = [
            ("LEFT", (0, corner), (band, down)),
            ("RIGHT", (w - band, corner), (band, down)),
            ("BOTTOM", (corner, h - band), (across, band)),
            ("TOP", (corner, 0), (across, top)),
            ("TOP_LEFT", (0, 0), (corner, top)),
            ("TOP_RIGHT", (w - corner, 0), (corner, top)),
            ("BOTTOM_LEFT", (0, h - corner), (corner, corner)),
            ("BOTTOM_RIGHT", (w - corner, h - corner), (corner, corner)),
        ];
        let one = |(edge, _, (w, h)): (&str, (i32, i32), (i32, i32))| {
            let press = Press::new(format!("{EDGE}{edge}:{app}")).caption("Resize").dragged();
            Node::space().outside(vec![Modifier::Width(w), Modifier::Height(h), Modifier::Press(press)])
        };
        Node::place(bands.iter().map(|band| band.1).collect(), bands.into_iter().map(one).collect())
    }
}

/// `titleMenu`.
pub(super) fn menu(w: &DeskWindow) -> Vec<Row> {
    let app = &w.app;
    let op = |make: fn(String, i64) -> DeskOp| {
        let app = app.clone();
        move |on: &mut App| {
            on_worlds(on, |worlds, _| {
                let op = make(app.clone(), worlds.now());
                worlds.desk.apply(&op);
            });
        }
    };
    let snap = |direction: Direction| {
        let app = app.clone();
        move |on: &mut App| on_worlds(on, |worlds, _| worlds.snap(&app, direction))
    };
    let closes = app.clone();
    let keep = if w.kept {
        Row::new("keep", "Don't keep", op(|app, _| DeskOp::Keep { app, kept: false })).hint("Ai may put it away")
    } else {
        Row::new("keep", "Keep", op(|app, _| DeskOp::Keep { app, kept: true })).hint("Never put away")
    };
    let restore = if w.mode == WindowMode::Maximised { "Restore" } else { "Maximise" };
    let close = if w.by == AI && !w.touched { "Close (Ai opened it)" } else { "Close" };
    vec![
        Row::new("minimise", "Minimise", op(|app, _| DeskOp::Minimise(app))),
        Row::new("maximise", restore, op(|app, at| DeskOp::ToggleMaximise { app, at })),
        Row::new("left", "Snap left", snap(Direction::Left)).hint("Alt Shift \u{2190}"),
        Row::new("right", "Snap right", snap(Direction::Right)).hint("Alt Shift \u{2192}"),
        keep.apart(true),
        Row::new("close", close, move |on: &mut App| on_worlds(on, |worlds, _| worlds.desk.close(&closes))).apart(true),
    ]
}
