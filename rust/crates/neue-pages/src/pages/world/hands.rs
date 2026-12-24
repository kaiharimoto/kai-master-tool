//! What a hand does to the desktop (`DeskGestures.kt`, `WindowFrame.kt`'s and `DeskIcon`'s drags, `docs/world/DESKTOP.md`
//! §9.2–§9.3): **one arbiter for every press the page is handed**. What it went down on is asked of the page as laid out, once,
//! and is that thing's until it comes up: a window's bar, an edge of it, an icon, a file, Ai, a row of the phone's switcher, or
//! the desktop itself. A window follows the hand with no easing, and everything it does goes through core's reducer.

use neue_core::input::desk_touch;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::desk_grid;
use neue_core::world::desk::desk_model::{DeskOp, Edge};
use neue_core::world::desk::geometry::{DeskPoint, DeskRect};
use neue_core::world::desk::snap_zones;

use super::{AVATAR, DESKTOP, EDGE, FILE, ICON, ROW, TITLE, desktop, files, phone, tabs};
use crate::desk::Outcome;
use crate::fingers::{LONG_PRESS_MS, SLOP_DP};
use crate::shell::{App, Drawn};
use crate::world::Worlds;

/// How far a mouse goes before it drags, dp (Compose's touch slop on a desk, which `deskPointer` reads).
const MOUSE_SLOP: f32 = 18.0;
/// How far a mouse goes before it scrubs an amount, dp (`pointerSlop` of a mouse).
const MOUSE_STRAY: f32 = 0.125;
/// Two clicks no further apart than this are a double-click, ms (Compose's `doubleTapTimeoutMillis`).
const DOUBLE_MS: i64 = 300;

/// What a hand is on.
#[derive(Debug, Clone, PartialEq)]
enum On {
    /// A window's bar.
    Title(String),
    /// An edge or a corner of a window.
    Edge(String, Edge),
    /// An icon.
    Icon(String),
    /// A file of Files.
    File(String),
    /// Ai.
    Avatar,
    /// A row of the phone's switcher, swiped.
    Row(String),
    /// The phone's dock, swiped.
    Dock,
    /// The figure of an amount in an app's window, scrubbed.
    Amount(String),
    /// A picture of a tab, among the others.
    Picture(String),
    /// Anything else of the page's.
    Nothing,
}

/// A press until it comes up.
#[derive(Debug, Clone)]
struct Press {
    on: On,
    /// What it is on, by name, for the second of two clicks.
    name: String,
    /// The finger; none for the mouse.
    finger: Option<i32>,
    time: i64,
    from: (f32, f32),
    last: (f32, f32),
    dragging: bool,
}

/// The picture of a tab under a hand: which, where it stood in its window, in pixels, and how far it has come, dp.
pub(super) struct Carried<'a> {
    pub id: &'a str,
    pub from: (f32, f32),
    pub by: (f32, f32),
}

/// The page's hands.
#[derive(Default)]
pub(super) struct Hands {
    press: Option<Press>,
    /// How far what is dragged has come, dp.
    by: (f32, f32),
    /// How far the hand strays before it drags, in pixels.
    slop: f32,
    /// Where the window held at an edge will land, dp.
    pub snap: Option<DeskRect>,
    /// The last click: on what, when and where.
    clicked: Option<(String, i64, (f32, f32))>,
    /// Where the pictures of the tabs stood as one was taken up, and the corner of the window they are in.
    pictures: Vec<(String, [f32; 4])>,
    pictures_in: (f32, f32),
}

/// The page's corner in the window and the pixels to a dp.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    pub corner: (f32, f32),
    pub density: f32,
}

impl Place {
    fn point(self, at: (f32, f32)) -> DeskPoint {
        let dp = |x: f32, corner: f32| f64::from((x - corner) / self.density);
        DeskPoint::new(dp(at.0, self.corner.0), dp(at.1, self.corner.1))
    }
}

impl Hands {
    fn dragged(&self, on: &On) -> (f32, f32) {
        self.press.as_ref().filter(|p| p.dragging && p.on == *on).map_or((0.0, 0.0), |_| self.by)
    }

    /// How far a window has been dragged from where it stands, dp.
    pub(super) fn window_drag(&self, app: &str) -> (f32, f32) {
        self.dragged(&On::Title(app.to_string()))
    }

    /// The same of an icon.
    pub(super) fn icon_drag(&self, app: &str) -> (f32, f32) {
        self.dragged(&On::Icon(app.to_string()))
    }

    /// The picture of a tab that is carried.
    pub(super) fn picture(&self) -> Option<Carried<'_>> {
        let p = self.press.as_ref().filter(|p| p.dragging)?;
        let On::Picture(id) = &p.on else { return None };
        let (_, r) = self.pictures.iter().find(|(there, _)| there == id)?;
        let from = (r[0] - self.pictures_in.0, r[1] - self.pictures_in.1);
        Some(Carried { id, from, by: self.by })
    }

    /// The amount a hand is on, and how far across it has scrubbed it, pixels, once it has.
    pub(super) fn amount(&self) -> Option<(&str, Option<f32>)> {
        let p = self.press.as_ref()?;
        let On::Amount(name) = &p.on else { return None };
        Some((name, p.dragging.then_some(p.last.0 - p.from.0 - self.slop)))
    }

    /// How far across a row of the phone's switcher has been swiped, pixels.
    pub(super) fn row_drag(&self, app: &str) -> f32 {
        let p = self.press.as_ref().filter(|p| p.on == On::Row(app.to_string()));
        p.map_or(0.0, |p| past((p.last.0 - p.from.0, 0.0), self.slop).0)
    }

    /// A press came down at `at`: the mouse's, or a finger's.
    pub(super) fn down(
        &mut self,
        w: &mut Worlds,
        drawn: &Drawn<'_>,
        (at, finger, time): ((f32, f32), Option<i32>, i64),
    ) {
        if self.press.is_some() {
            return;
        }
        let name = drawn.placed.pressed(at.0, at.1).map(|(press, _)| press.name.clone()).unwrap_or_default();
        let on = if let Some(app) = name.strip_prefix(TITLE) {
            On::Title(app.into())
        } else if let Some((edge, app)) = name.strip_prefix(EDGE).and_then(|rest| rest.split_once(':')) {
            On::Edge(app.into(), Edge::of(edge))
        } else if let Some(app) = name.strip_prefix(ICON) {
            On::Icon(app.into())
        } else if let Some(path) = name.strip_prefix(FILE) {
            On::File(path.into())
        } else if let Some(id) = name.strip_prefix(tabs::PICTURE) {
            let all = drawn.placed.presses().into_iter();
            let all = all.filter_map(|(p, r)| Some((p.name.strip_prefix(tabs::PICTURE)?.to_string(), r)));
            let window = format!("world:body:{}", BuiltInApp::Browser.id());
            let window = drawn.placed.targets(&window).first().map_or((0.0, 0.0), |(_, r)| (r[0], r[1]));
            (self.pictures, self.pictures_in) = (all.collect(), window);
            On::Picture(id.into())
        } else if name == AVATAR {
            On::Avatar
        } else if let Some(app) = name.strip_prefix(ROW) {
            On::Row(app.into())
        } else if name.starts_with(super::app_hands::MADE) {
            On::Amount(name.clone())
        } else if name.starts_with(super::DOCK) {
            On::Dock
        } else {
            On::Nothing
        };
        if name == DESKTOP {
            // The desktop itself: nothing is in front any more, and what stood over it goes.
            w.desk.touched();
            w.desk.selected_icon = None;
            if w.desk.desk.front.is_some() {
                w.desk.apply(&DeskOp::Unfocus);
            }
            w.desk.launcher_open = false;
            w.desk.tray_open = false;
        }
        self.press = Some(Press { on, name, finger, time, from: at, last: at, dragging: false });
        self.by = (0.0, 0.0);
    }

    /// Whether `finger` (the mouse for none) is the hand down.
    fn mine(&self, finger: Option<i32>) -> bool {
        self.press.as_ref().is_some_and(|p| p.finger == finger)
    }

    /// The hand moved to `at`. Whether anything drawn changed.
    pub(super) fn moved(&mut self, w: &mut Worlds, place: Place, at: (f32, f32), finger: Option<i32>) -> bool {
        if !self.mine(finger) {
            return false;
        }
        let Some(p) = &mut self.press else { return false };
        let step = ((at.0 - p.last.0) / place.density, (at.1 - p.last.1) / place.density);
        p.last = at;
        let from = p.from;
        if !p.dragging {
            let slop = slop(p.finger) * place.density;
            if let On::Amount(_) = p.on {
                // Only what is across counts, and what it took to be a drag is no part of it (`detectHorizontalDragGestures`).
                let slop = if p.finger.is_some() { slop } else { MOUSE_STRAY * place.density };
                let far = at.0 - from.0;
                p.dragging = far.abs() > slop;
                self.slop = slop * far.signum();
                return p.dragging;
            }
            // A finger moves a window by its bar, and Ai; an icon and an edge are the mouse's.
            let drags = match p.on {
                On::Title(_) | On::Avatar | On::Picture(_) => true,
                On::Icon(_) | On::Edge(..) => p.finger.is_none(),
                On::Row(_) => {
                    self.slop = slop;
                    return true;
                }
                On::File(_) | On::Dock | On::Amount(_) | On::Nothing => false,
            };
            if !drags || (at.0 - from.0).hypot(at.1 - from.1) <= slop {
                return false;
            }
            p.dragging = true;
            match &p.on {
                On::Title(app) => {
                    w.desk.touched();
                    let (app, at) = (app.clone(), w.now());
                    w.desk.apply(&DeskOp::DragStart { app, pointer: place.point(from), at });
                }
                On::Icon(app) => {
                    w.desk.touched();
                    w.desk.selected_icon = Some(app.clone());
                }
                On::Edge(..) => w.desk.touched(),
                _ => {}
            }
        }
        match &p.on {
            On::Title(_) => {
                self.by = (self.by.0 + step.0, self.by.1 + step.1);
                let full = w.desk.area.full;
                self.snap = snap_zones::zone(place.point(at), &full).map(|zone| snap_zones::frame(zone, &full));
            }
            On::Icon(_) | On::Picture(_) => self.by = (self.by.0 + step.0, self.by.1 + step.1),
            On::Edge(app, edge) => {
                let (dx, dy) = (f64::from(step.0), f64::from(step.1));
                w.desk.apply(&DeskOp::Resize { app: app.clone(), edge: *edge, dx, dy });
            }
            On::Avatar => {
                let now = w.desk.avatar.pose.at;
                w.desk.avatar.hold(DeskPoint::new(now.x + f64::from(step.0), now.y + f64::from(step.1)));
            }
            On::File(_) | On::Row(_) | On::Dock | On::Amount(_) | On::Nothing => {}
        }
        true
    }

    /// The hand came up at `at`.
    pub(super) fn up(
        &mut self,
        app: &mut App,
        w: &mut Worlds,
        place: Place,
        (at, finger, time): ((f32, f32), Option<i32>, i64),
    ) -> Outcome {
        if !self.mine(finger) {
            return Outcome::default();
        }
        let Some(p) = self.press.take() else { return Outcome::default() };
        self.snap = None;
        if p.dragging {
            self.dropped(w, place, p.on, at);
            return Outcome::done();
        }
        let by = ((at.0 - p.from.0) / place.density, (at.1 - p.from.1) / place.density);
        match p.on {
            On::Row(key) => {
                if past((by.0, 0.0), slop(finger)).0 < -96.0 {
                    w.desk.close(&key);
                }
                return Outcome::done();
            }
            On::Dock => {
                phone::swiped(w, past(by, slop(finger)));
                return Outcome::done();
            }
            _ => {}
        }
        // A finger held is not a tap, nor is one that strayed.
        let held = finger.is_some() && time - p.time > desk_touch::hold_ms(LONG_PRESS_MS);
        if by.0.hypot(by.1) > slop(finger) || held {
            return Outcome::done();
        }
        let twice = self.clicked.take().is_some_and(|(name, then, there)| {
            let near = (at.0 - there.0).hypot(at.1 - there.1) < slop(finger) * place.density * 2.0;
            name == p.name && time - then < DOUBLE_MS && near
        });
        if !twice {
            self.clicked = Some((p.name, time, at));
        }
        Self::clicked_on(app, w, &p.on, twice, finger.is_some());
        Outcome::done()
    }

    /// A click, a double-click or a finger's tap on something.
    fn clicked_on(app: &mut App, w: &mut Worlds, on: &On, twice: bool, finger: bool) {
        match on {
            On::Title(app) if twice => {
                w.desk.touched();
                let at = w.now();
                w.desk.apply(&DeskOp::ToggleMaximise { app: app.clone(), at });
            }
            On::Icon(key) => {
                // A tap opens at once, a launcher's habit; a click picks it out.
                if let Some(to) = AppRef::parse(key).filter(|_| twice || finger) {
                    w.desk.open(&to);
                } else {
                    w.desk.touched();
                    w.desk.selected_icon = Some(key.clone());
                }
            }
            On::File(path) => files::clicked(app, w, path, twice || finger),
            On::Avatar => w.desk.open(&BuiltInApp::Thoughts.app()),
            On::Picture(id) => w.show_tab(id),
            _ => {}
        }
    }

    /// What was dragged let go.
    fn dropped(&mut self, w: &mut Worlds, place: Place, on: On, at: (f32, f32)) {
        let (dx, dy) = std::mem::take(&mut self.by);
        match on {
            On::Title(app) => {
                w.desk.apply(&DeskOp::Drag { app: app.clone(), dx: f64::from(dx), dy: f64::from(dy) });
                w.desk.apply(&DeskOp::DragEnd { app, pointer: place.point(at) });
            }
            On::Icon(app) => {
                let rows = desk_grid::rows(w.desk.area.full.h);
                let own = w.desk.desk.icons.iter().find(|c| c.app == app).map(|c| (c.col, c.row));
                let cells = desktop::default_cells(&w.desk.apps, rows);
                let Some(cell) = own.or_else(|| cells.iter().find(|(a, _)| *a == app).map(|(_, cell)| *cell)) else {
                    return;
                };
                let (x, y) = desktop::cell_at(cell);
                let (col, row) = desktop::cell_under(x + dx, y + dy);
                w.desk.apply(&DeskOp::MoveIcon { app, col, row });
            }
            On::Avatar => w.desk.avatar.let_go(),
            On::Picture(id) => {
                // It takes the place of the one it was let go nearest to, itself among them.
                let middle = |r: &[f32; 4]| (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
                let stood = &self.pictures;
                let Some(from) = stood.iter().find(|(there, _)| *there == id).map(|(_, r)| middle(r)) else { return };
                let let_go = (from.0 + dx * place.density, from.1 + dy * place.density);
                let far = |r: &[f32; 4]| (middle(r).0 - let_go.0).hypot(middle(r).1 - let_go.1);
                let near = stood.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))).map(|(there, _)| there);
                let to = near.filter(|there| **there != id);
                let to = to.and_then(|there| w.tabs().tabs.iter().position(|t| t.id == *there));
                if let Some(to) = to.and_then(|to| i32::try_from(to).ok()) {
                    let next = w.tabs().move_to(&id, to);
                    w.set_tabs(next);
                }
            }
            _ => {}
        }
    }

    /// What was held let go of where it was: the page was turned from, or the hand is somebody else's now.
    pub(super) fn cancel(&mut self, w: &mut Worlds) {
        self.snap = None;
        self.by = (0.0, 0.0);
        if self.press.take().is_some_and(|p| p.dragging && p.on == On::Avatar) {
            w.desk.avatar.let_go();
        }
    }
}

/// How far a hand strays before it drags, dp.
fn slop(finger: Option<i32>) -> f32 {
    if finger.is_some() { SLOP_DP } else { MOUSE_SLOP }
}

/// What of a drag is past its slop: Compose begins a drag there, and what it took to get there is never dragged.
fn past((x, y): (f32, f32), slop: f32) -> (f32, f32) {
    let far = x.hypot(y);
    let left = if far > slop { 1.0 - slop / far } else { 0.0 };
    (x * left, y * left)
}
