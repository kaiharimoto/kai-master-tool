//! The World's desktop (`WorldDeskState.kt`): the windows, the tabs and the icons of the world open, moved only through
//! core's reducer ([`WorldDesk::apply`]), so the page, its keys, Ai and the tests all move them the same way, and written to
//! `desk.json` a moment after each change. Beside them the notices, the apps Ai made, its avatar ([`Avatar`]), and what
//! only the screen needs.

use std::collections::HashMap;

use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_path::{self, AvatarPath};
use neue_core::world::desk::avatar_pilot::{self, ARRIVE_WAIT_MS, AiDoes, AvatarPilot, DWELL_MS};
use neue_core::world::desk::avatar_status::{self, AvatarStatus};
use neue_core::world::desk::avatar_target::{Anchor, AvatarTarget, AvatarTargets, stand};
use neue_core::world::desk::browser_tabs::Opening;
use neue_core::world::desk::desk_codec;
use neue_core::world::desk::desk_grid;
use neue_core::world::desk::desk_model::{Desk, DeskOp, Direction};
use neue_core::world::desk::desk_reducer;
use neue_core::world::desk::focus_policy::{self, FocusDecision, PersonState};
use neue_core::world::desk::geometry::{DeskArea, DeskPoint, DeskRect, DeskSize};
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::desk::world_notices::{self, Notice, WorldNotices};
use neue_core::world::terminal_command::TerminalHistory;
use neue_core::world::world::{AI, Board, YOU};
use neue_profile::DataRoot;
use neue_script::store::AppStore;

use super::Worlds;
use super::files::WorldFiles;
use crate::library;
use crate::shell::{App, PageId};

/// `SAVE_AFTER_MS`: `desk.json` is written this long after the last change.
pub const SAVE_AFTER_MS: i64 = 400;
/// What the disk refused of a world is still owed, and tried again this long after.
pub(super) const AGAIN_MS: i64 = 5_000;
/// `STRIP_AFTER_MS`: the strip of open windows shows once its key has been held this long.
pub const STRIP_AFTER_MS: i64 = 200;

/// `Switching`: the windows in the order walked, the one chosen, and when the walk began.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switching {
    /// By app.
    pub order: Vec<String>,
    /// The one chosen.
    pub at: usize,
    /// When it began, on the wall's clock.
    pub since: i64,
}

/// Ai on its way to a window that is not open yet, which opens as it gets there.
#[derive(Debug, Clone)]
struct Arriving {
    app: AppRef,
    decision: FocusDecision,
    until: i64,
}

/// `WorldDeskState`.
#[allow(clippy::struct_excessive_bools)] // What is open on it, each read alone.
pub struct WorldDesk {
    /// The windows, the tabs and the icons; an empty desktop before a world is open.
    pub desk: Desk,
    /// Where windows stand, as the page last measured it, in dp: between the bar and the taskbar.
    pub area: DeskArea,
    /// The terminal's lines, for its arrows.
    pub history: TerminalHistory,
    /// What the desk has to say.
    pub notices: WorldNotices,
    /// The apps Ai made in this world, the first made first.
    pub apps: Vec<AppManifest>,
    /// Ai on the desk.
    pub avatar: Avatar,
    /// The icon picked out, by its app.
    pub selected_icon: Option<String>,
    /// The launcher is open.
    pub launcher_open: bool,
    /// The notices' tray is open.
    pub tray_open: bool,
    /// The windows walked with the keys.
    pub switching: Option<Switching>,
    /// The phone's list of what is open.
    pub phone_switcher: bool,
    /// The person's hands were on the page while Ai worked: the windows stop receding until its next turn.
    pub recede_broken: bool,
    /// When Ai's turn began; 0 when none is under way.
    pub turn_since: i64,
    /// The taskbar's cells for windows that are not pinned, in the order they opened.
    pub opening: Vec<String>,
    /// When the person last pressed, typed or dragged here; 0 never.
    pub last_input: i64,
    /// The wall's clock.
    pub clock: fn() -> i64,
    /// Which version of each app the person has opened, in this run of the app.
    opened: HashMap<String, i32>,
    pinned: Vec<String>,
    root: Option<DataRoot>,
    /// The world whose desk it is.
    world: Option<String>,
    /// A desk that is there and does not read at all is never written over.
    kept: bool,
    save_at: Option<i64>,
    arriving: Option<Arriving>,
}

impl WorldDesk {
    pub(super) fn new(root: Option<DataRoot>) -> Self {
        WorldDesk {
            desk: Desk::default(),
            area: DeskArea::LAPTOP,
            history: TerminalHistory::new(&[]),
            notices: WorldNotices::default(),
            apps: Vec::new(),
            avatar: Avatar::default(),
            selected_icon: None,
            launcher_open: false,
            tray_open: false,
            switching: None,
            phone_switcher: false,
            recede_broken: false,
            turn_since: 0,
            opening: Vec::new(),
            last_input: 0,
            clock: library::now,
            opened: HashMap::new(),
            pinned: Vec::new(),
            root,
            world: None,
            kept: true,
            save_at: None,
            arriving: None,
        }
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    // ---- The desk on disk ----

    /// `load(dir)`: the desk of world `id`; what could not be read is said.
    pub(super) fn load(&mut self, id: &str, pinned: &[String]) -> Option<String> {
        self.flush();
        // What was refused of the one before is not this one's to write.
        self.save_at = None;
        let files = WorldFiles::new(self.root.clone());
        let at = Self::file(id);
        let text = files.whole_text(&at);
        self.world = Some(id.to_string());
        self.pinned = pinned.to_vec();
        self.desk = desk_codec::decode(text.as_deref());
        self.kept =
            text.as_deref().is_none_or(|t| kotlin::is_blank(t) || matches!(json::parse(t), Ok(Element::Object(_))));
        // One that is there and gives no word at this moment is no empty one: the next save would take its place (B1103).
        let unread = text.is_none() && !files.is_none(&at);
        self.kept &= !unread;
        let aside = text.as_deref().filter(|_| self.kept).map_or(Ok(()), |there| {
            let count = |root: &json::Object, key: &str| match root.get(key) {
                Some(Element::Array(items)) => items.len(),
                _ => 0,
            };
            let desk = &self.desk;
            files.keep_aside(there, &at, |root| {
                count(root, "windows") <= desk.windows.len() && count(root, "icons") <= desk.icons.len()
            })
        });
        self.opening = self.desk.windows.iter().map(|w| w.app.clone()).filter(|a| !pinned.contains(a)).collect();
        self.notices = WorldNotices::default();
        self.launcher_open = false;
        self.tray_open = false;
        self.switching = None;
        self.selected_icon = None;
        self.arriving = None;
        self.history = TerminalHistory::new(&[]);
        self.refresh_apps();
        if unread {
            return Some(format!(
                "The desk in {at} could not be read just now: it is left as it is, and this one is not kept. Open the world \
                 again in a moment."
            ));
        }
        if !self.kept {
            return Some(format!(
                "The desk in {at} cannot be read by this version: it is left as it is, and this one is not kept."
            ));
        }
        aside.err().map(|why| format!("The desk in {at} was not kept beside itself: {why}"))
    }

    fn file(id: &str) -> String {
        format!("{}/{}", WorldFiles::folder(id), desk_codec::FILE)
    }

    /// `refreshApps()`: the apps' folder read again.
    pub fn refresh_apps(&mut self) {
        let (Some(root), Some(id)) = (&self.root, &self.world) else {
            self.apps = Vec::new();
            return;
        };
        self.apps = AppStore::new(root, &WorldFiles::folder(id)).list();
    }

    /// `isNew(app)`: Ai made or changed it and the person has not opened that version.
    pub fn is_new(&self, app: &AppManifest) -> bool {
        app.by == AI && self.opened.get(&app.slug).copied().unwrap_or(0) < app.version
    }

    /// What waits to be written, written now. Whether nothing was refused.
    pub fn flush(&mut self) -> bool {
        if self.save_at.take().is_none() || !self.kept {
            return true;
        }
        let (Some(id), Ok(text)) = (&self.world, desk_codec::encode(&self.desk)) else { return true };
        let kept = WorldFiles::new(self.root.clone()).write(&Self::file(id), &text).is_ok();
        self.save_at = (!kept).then(|| self.now() + AGAIN_MS);
        kept
    }

    /// What waits to be written let go of.
    pub(super) fn lets_go(&mut self) {
        self.save_at = None;
    }

    /// When a desk that changed is to be written, on the wall's clock.
    pub(crate) fn keeps_at(&self) -> Option<i64> {
        self.save_at
    }

    /// When it next wants to be looked at on the wall's clock: a desk to keep, a toast to put away, the strip to show, a
    /// window that waits for Ai to get there.
    pub fn wakes(&self) -> Option<i64> {
        let toast = self.notices.toast.as_ref().filter(|_| !self.notices.held);
        let strip = self.switching.as_ref().map(|s| s.since + STRIP_AFTER_MS).filter(|at| *at > self.now());
        let next = [
            self.save_at,
            toast.map(|_| self.notices.toast_since + world_notices::TOAST_MS),
            strip,
            self.arriving.as_ref().map(|a| a.until),
        ];
        next.into_iter().flatten().min()
    }

    // ---- Moving it ----

    /// `apply(op)`: through the reducer; what it closed to make room is said.
    pub fn apply(&mut self, op: &DeskOp) {
        let apps = i32::try_from(self.apps.len()).unwrap_or(i32::MAX);
        // The icons' columns as they stand now: an app Ai has just made has its column before its window opens.
        let Ok(step) = desk_reducer::step(&self.desk, op, &desk_grid::area(&self.area, apps)) else { return };
        let before = std::mem::replace(&mut self.desk, step.desk);
        // A window come to the front answers the notices it is the answer to.
        if let Some(front) = self.desk.front.as_ref().filter(|f| before.front.as_ref() != Some(f)) {
            self.notices = self.notices.looked(front);
        }
        for closed in &step.evicted {
            self.notify(Some(world_notices::window_closed(&self.title(closed))));
        }
        let open: Vec<&String> = self.desk.windows.iter().map(|w| &w.app).collect();
        let mut cells: Vec<String> = self.opening.iter().filter(|a| open.contains(a)).cloned().collect();
        cells.extend(open.into_iter().filter(|a| !self.opening.contains(a)).cloned());
        cells.retain(|a| !self.pinned.contains(a));
        self.opening = cells;
        if before != self.desk {
            self.save_at = Some(self.now() + SAVE_AFTER_MS);
        }
    }

    /// The apps the taskbar pins, as this device has them now.
    pub fn pin(&mut self, pinned: &[String]) {
        if self.pinned == pinned {
            return;
        }
        self.pinned = pinned.to_vec();
        let open = self.desk.windows.iter().map(|w| w.app.clone());
        let missing: Vec<String> = open.filter(|a| !self.opening.contains(a)).collect();
        self.opening.extend(missing);
        self.opening.retain(|a| !pinned.contains(a));
    }

    /// `touched()`: the person's own hands on the page.
    pub fn touched(&mut self) {
        self.last_input = self.now();
        if self.desk.working {
            self.recede_broken = true;
        }
    }

    /// `open(ref)`: opened for the person, or brought forward.
    pub fn open(&mut self, app: &AppRef) {
        self.touched();
        let size = self.size_of(app);
        self.apply(&DeskOp::Open { app: app.clone(), at: self.now(), by: YOU.to_string(), behind: false, size });
        self.launcher_open = false;
        if let AppRef::Made(slug) = app
            && let Some(m) = self.apps.iter().find(|a| a.slug == *slug)
        {
            self.opened.insert(m.slug.clone(), m.version);
        }
    }

    /// `toggle(ref)`: a taskbar cell's click, or an app's key: opened, brought forward, or the one in front put down.
    pub fn toggle(&mut self, app: &AppRef) {
        let key = app.key();
        let front = self.desk.front.as_deref() == Some(key.as_str());
        if front && self.desk.window(&key).is_some_and(|w| !w.minimised) {
            self.touched();
            self.apply(&DeskOp::Minimise(key));
        } else {
            self.open(app);
        }
    }

    /// `focus(app)`.
    pub fn focus(&mut self, app: &str) {
        self.touched();
        if self.desk.front.as_deref() != Some(app) {
            self.apply(&DeskOp::Focus { app: app.to_string(), at: self.now(), person: true });
        }
    }

    /// `close(app)`.
    pub fn close(&mut self, app: &str) {
        self.touched();
        self.apply(&DeskOp::Close { app: app.to_string(), person: true });
    }

    /// `sizeOf(ref)`: how large a made app's window likes to be.
    pub fn size_of(&self, app: &AppRef) -> Option<DeskSize> {
        match app {
            AppRef::Made(slug) => self.apps.iter().find(|a| a.slug == *slug).map(|a| a.size),
            AppRef::BuiltIn(_) => None,
        }
    }

    /// `title(key)`: an app's name, as its title bar says it.
    pub fn title(&self, key: &str) -> String {
        match AppRef::parse(key) {
            Some(AppRef::BuiltIn(app)) => app.title().to_string(),
            Some(AppRef::Made(slug)) => self.apps.iter().find(|a| a.slug == slug).map_or(slug, AppManifest::title),
            None => key.to_string(),
        }
    }

    // ---- Notices ----

    /// `notify(n)`.
    pub fn notify(&mut self, n: Option<Notice>) {
        if let Some(n) = n {
            self.notices = self.notices.post(&n, self.now());
        }
    }

    /// `ran(…)`: a run or a study ended, and whose it was.
    pub fn ran(&mut self, label: &str, ok: Result<(), &str>, ms: i64, pages: usize, at: i64, by: &str) {
        let front = self.desk.front.as_deref() == Some(BuiltInApp::Terminal.id());
        let pages = i32::try_from(pages).unwrap_or(i32::MAX);
        self.notify(match ok {
            Ok(()) => world_notices::run_finished(label, ms, pages, at, front),
            Err(error) => Some(world_notices::run_failed(label, error, at)),
        });
        if by == AI && self.desk.working {
            self.avatar.ran(label, ok, at);
        }
    }

    /// `aiRunFailed(label, error)`: Ai's run never began.
    pub(super) fn ai_run_failed(&mut self, label: &str, error: &str) {
        if self.desk.working {
            let now = self.now();
            self.avatar.ran(label, Err(error), now);
        }
    }

    // ---- Ai on it ----

    fn start_turn(&mut self) {
        if self.desk.working {
            return;
        }
        self.apply(&DeskOp::TurnStart);
        self.recede_broken = false;
        self.turn_since = self.now();
        self.avatar.on(&AiDoes::TurnStart, &self.desk, FocusDecision::Raise, self.now());
    }

    fn land(&mut self, app: &AppRef, decision: FocusDecision) {
        let size = self.size_of(app);
        self.apply(&DeskOp::Arrive { app: app.clone(), decision, at: self.now(), size });
        if decision == FocusDecision::Behind {
            let key = app.key();
            self.notify(Some(world_notices::ai_is_in(&key, &self.title(&key))));
        }
    }

    /// Ai's way to a window that waits for it: opened once its avatar stands there, or when it has waited long enough.
    /// Whether it was.
    pub(crate) fn arrived(&mut self) -> bool {
        let due = self.arriving.as_ref().is_some_and(|a| self.now() >= a.until || self.avatar.stands_at(&a.app.key()));
        let Some(a) = self.arriving.take_if(|_| due) else { return false };
        self.land(&a.app, a.decision);
        true
    }

    /// Whether a window of Ai's is still on its way.
    pub(crate) fn on_its_way(&self) -> bool {
        self.arriving.is_some()
    }

    /// `aiMadeApp(slug, name, made)`.
    pub fn ai_made_app(&mut self, slug: &str, name: &str, made: bool) {
        self.refresh_apps();
        self.apply(&DeskOp::AiMadeApp(slug.to_string()));
        if made {
            self.notify(Some(world_notices::app_made(name, slug)));
        }
    }

    /// `turnEnd()`: what Ai opened and nobody touched is put away, and it goes home.
    pub fn turn_end(&mut self) {
        if !self.desk.working {
            return;
        }
        if let Some(a) = self.arriving.take() {
            self.land(&a.app, a.decision);
        }
        self.apply(&DeskOp::TurnEnd);
        self.avatar.on(&AiDoes::TurnEnd, &self.desk, FocusDecision::Raise, self.now());
        self.turn_since = 0;
        self.recede_broken = false;
    }

    // ---- The windows walked by a key ----

    /// `cycle(forward, held)`.
    pub fn cycle(&mut self, forward: bool, held: bool) {
        if let Some(s) = &mut self.switching {
            let n = s.order.len();
            s.at = (s.at + if forward { 1 } else { n - 1 }) % n;
        } else {
            let order: Vec<String> = self.desk.recent().iter().map(|w| w.app.clone()).collect();
            let at = match (order.len(), &self.desk.front) {
                (0, _) => return,
                (n, Some(_)) if n > 1 => {
                    if forward {
                        1
                    } else {
                        n - 1
                    }
                }
                _ => 0,
            };
            self.switching = Some(Switching { order, at, since: self.now() });
        }
        if !held {
            self.commit_switch();
        }
    }

    /// `commitSwitch()`: its key let go: the one chosen comes forward.
    pub fn commit_switch(&mut self) {
        let Some(s) = self.switching.take() else { return };
        if let Some(app) = s.order.get(s.at).and_then(|key| AppRef::parse(key)) {
            self.open(&app);
        }
    }
}

impl Worlds {
    /// `Alt Shift` and an arrow, or the bar's own menu: a window to a half of the desktop, or as large as it is, and back.
    pub(crate) fn snap(&mut self, app: &str, direction: Direction) {
        let at = self.now();
        self.desk.apply(&DeskOp::SnapKey { app: app.to_string(), direction, at });
    }

    /// What the person is doing as Ai arrives.
    fn decide(&self, app: &App, to: &AppRef) -> FocusDecision {
        let person = PersonState {
            typing: self.desk.desk.front.as_deref() == Some(BuiltInApp::Editor.id()) && self.edited,
            last_input: self.desk.last_input,
            overlay: app.covered(),
            now: self.now(),
        };
        let closed = self.desk.desk.closed_this_turn.contains(&to.key());
        focus_policy::decide(closed, &person, app.settings().world.follow)
    }

    /// `arrive(ref, does)`: Ai begins something in one of the desk's apps, as the focus policy lets it. A window that is not
    /// open yet waits for its avatar to get to the icon, when that is on show, and then opens: cause, and then effect.
    pub fn arrive(&mut self, app: &mut App, to: BuiltInApp, does: &AiDoes) {
        self.arrive_in(app, &to.app(), does, true);
    }

    /// The same, in an app that Ai made.
    pub(crate) fn arrive_at(&mut self, app: &mut App, to: &AppRef, does: &AiDoes) {
        self.arrive_in(app, to, does, true);
    }

    /// `arriveNow(ref, does)`: the same, with no wait.
    pub fn arrive_now(&mut self, app: &mut App, to: &AppRef, does: &AiDoes) {
        self.arrive_in(app, to, does, false);
    }

    fn arrive_in(&mut self, app: &mut App, to: &AppRef, does: &AiDoes, waits: bool) {
        self.desk.start_turn();
        let decision = self.decide(app, to);
        let now = self.now();
        let desk = &mut self.desk;
        // One that was on its way when the next begins has got there.
        if let Some(a) = desk.arriving.take() {
            desk.land(&a.app, a.decision);
        }
        desk.avatar.on(does, &desk.desk, decision, now);
        let prefs = &app.settings().world;
        let wait = avatar_pilot::arrive_wait(prefs.follow, prefs.avatar && desk.avatar.shown).min(ARRIVE_WAIT_MS);
        if decision == FocusDecision::Raise && prefs.follow {
            app.go(PageId::World, None);
        }
        if waits && wait > 0 && decision == FocusDecision::Raise && !desk.desk.is_open(&to.key()) {
            desk.arriving = Some(Arriving { app: to.clone(), decision, until: now + wait });
        } else {
            desk.land(to, decision);
        }
    }

    /// `showed(boards, by, group)`: each board pinned is a tab of the Browser.
    pub(super) fn showed(&mut self, app: &mut App, boards: &[Board], by: &str, group: &str) {
        let Some(last) = boards.last() else { return };
        let browser = BuiltInApp::Browser.app();
        let ai = by == AI;
        let front = self.desk.desk.front.as_deref() == Some(BuiltInApp::Browser.id());
        // Ai's pages come forward as the focus policy lets them; the person's own run's beside the tab in view.
        let raise = if ai { self.decide(app, &browser) == FocusDecision::Raise } else { front };
        let mut tabs = self.desk.desk.tabs.clone();
        let turn = self.desk.desk.turn;
        for b in boards {
            tabs = tabs.show(&b.id, &Opening { at: self.now(), by, turn, select: raise, group: Some(group) });
        }
        let address = WorldAddress::Board(last.id.clone()).format();
        let tab = tabs.showing(&address).map(|t| t.id.clone()).unwrap_or_default();
        self.desk.apply(&DeskOp::Tabs(tabs));
        let count = i32::try_from(boards.len()).unwrap_or(i32::MAX);
        self.desk.notify(world_notices::new_pages(count, front || raise, Some(&address)));
        if !ai {
            return;
        }
        self.desk.apply(&DeskOp::AiShowed);
        // At once, never later: an arrival after the turn ended would begin a turn nobody ends.
        self.arrive_now(app, &browser, &AiDoes::Show(tab, Some(last.title.clone())));
    }

    /// `waiting()`: Ai asked the person something.
    pub fn waiting(&mut self, app: &App) {
        if !self.desk.desk.working {
            return;
        }
        let decision = self.decide(app, &BuiltInApp::Thoughts.app());
        let now = self.now();
        self.desk.avatar.on(&AiDoes::Question, &self.desk.desk, decision, now);
        self.desk.notify(Some(world_notices::waiting()));
    }

    /// `leave()`: Ai's turn is over.
    pub fn leave(&mut self) {
        self.taken_over = false;
        self.desk.turn_end();
    }
}

// ---- Ai's avatar --------------------------------------------------------------------------------------------------

/// `DeskAvatarState.SIZE`: the avatar on the desk, in dp.
pub const SIZE: f64 = 28.0;
/// `DeskAvatarState.PHONE_SIZE`: and on a phone.
pub const PHONE_SIZE: f64 = 24.0;
/// The landing's squash.
const SQUASH_MS: i64 = 120;
const ARRIVED: f64 = 1.0;
/// A dwell is waited out in steps this long, with nothing drawn.
const REST_STEP_MS: i64 = 120;
/// About a frame.
const FRAME_MS: i64 = 17;

/// How the avatar is drawn now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Its middle, in dp from the page's top left.
    pub at: DeskPoint,
    /// Its lean, in degrees.
    pub lean: f32,
    /// How far through its landing it is, 0 to 1.
    pub squash: f32,
    /// How much of it shows.
    pub alpha: f32,
}

/// When its loop wants to be asked again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// At the next frame.
    Frame,
    /// After so many milliseconds, with nothing drawn till then.
    After(i64),
    /// Not until something happens.
    Asleep,
}

/// `DeskAvatarState`: where Ai is on the desk, where it is going and what it says. Its loop ([`Avatar::frame`]) runs only
/// while a hop or a follow is unsettled or a dwell is counted down, and then ends.
#[allow(clippy::struct_excessive_bools)] // What is so of it now, each read alone.
pub struct Avatar {
    pilot: AvatarPilot,
    /// Where each thing it may go to is, in dp from the page's top left.
    pub targets: AvatarTargets,
    path: Option<AvatarPath>,
    /// How it is drawn.
    pub pose: Pose,
    /// What it went to do where it stands, and since when on the wall's clock.
    pub doing: Option<AvatarStatus>,
    /// Since when.
    pub doing_since: i64,
    /// A run's end, said beside it for a while.
    pub outcome: Option<AvatarStatus>,
    /// When it ended.
    pub outcome_at: i64,
    /// Its page is on show: it walks, and its arrivals wait for it, only then.
    pub shown: bool,
    /// The system asks for less motion.
    pub reduced: bool,
    /// In the person's hand.
    pub held: bool,
    /// A picture's: its pose is set by hand.
    pub frozen: bool,
    /// The page it stands on, in dp.
    pub bounds: Option<DeskRect>,
    /// Something happened that its loop has not been told of.
    woken: bool,
    /// When its loop wants to be asked again, on the window's clock.
    due: Option<i64>,
    current: Option<AvatarTarget>,
    /// Which of its pilot's targets that is.
    going: u64,
    point: Option<DeskPoint>,
    since: Option<i64>,
    squash_from: Option<i64>,
    last: i64,
    launched_at: Option<String>,
    /// What is said of it, set by hand for a picture.
    said: Option<(String, Option<String>)>,
}

impl Default for Avatar {
    fn default() -> Self {
        Avatar {
            pilot: AvatarPilot::default(),
            targets: AvatarTargets::default(),
            path: None,
            pose: Pose { at: DeskPoint::ZERO, lean: 0.0, squash: 0.0, alpha: 1.0 },
            doing: None,
            doing_since: 0,
            outcome: None,
            outcome_at: 0,
            shown: false,
            reduced: false,
            held: false,
            frozen: false,
            bounds: None,
            woken: false,
            due: None,
            current: None,
            going: 0,
            point: None,
            since: None,
            squash_from: None,
            last: 0,
            launched_at: None,
            said: None,
        }
    }
}

impl Avatar {
    /// `on(does, desk, decision)`: what Ai does, and its way queued. `wall` is the wall's clock.
    pub fn on(&mut self, does: &AiDoes, desk: &Desk, decision: FocusDecision, wall: i64) {
        self.pilot.on(does, desk, decision);
        self.launched_at = None;
        self.refresh(wall);
        self.woken = true;
    }

    /// `skip()`: what it was still to visit let go, and the hop under way ended soon.
    pub fn skip(&mut self) {
        self.pilot.skip();
        if let Some(path) = &mut self.path {
            path.skip(self.last);
        }
        self.woken = true;
    }

    /// `report(…)`: where a thing is, from the layout; the loop is woken only when the one it heads for moved.
    pub fn report(&mut self, app: Option<&str>, anchor: Anchor, rect: DeskRect, key: Option<&str>) {
        if self.targets.rect(app, anchor, key) == Some(rect) {
            return;
        }
        self.targets.report(app, anchor, rect, key);
        let heads = self.current.as_ref().is_some_and(|c| {
            c.app.as_deref() == app && (c.anchor == anchor || c.anchor == Anchor::Launch) && c.key.as_deref() == key
        });
        self.woken |= heads;
    }

    /// `standsAt(app)`: it stands at that app's icon or cell.
    pub fn stands_at(&self, app: &str) -> bool {
        self.launched_at.as_deref() == Some(app)
    }

    /// `ran(…)`: Ai's run ended.
    pub fn ran(&mut self, label: &str, ok: Result<(), &str>, at: i64) {
        self.outcome = Some(avatar_status::ran(label, ok.is_ok(), ok.err().unwrap_or_default()));
        self.outcome_at = at;
    }

    /// `asleep`: at home with nothing to do: the taskbar's cell shows the still mark.
    pub fn asleep(&self) -> bool {
        !self.frozen && self.pilot.asleep()
    }

    /// `status`: the taskbar's line.
    pub fn status(&self) -> &str {
        self.said.as_ref().map_or_else(|| self.pilot.status(), |(status, _)| status)
    }

    /// `at`: the app it is at, or on its way to.
    pub fn at(&self) -> Option<&str> {
        match &self.said {
            Some((_, app)) => app.as_deref(),
            None => self.pilot.current().and_then(|c| c.app.as_deref()),
        }
    }

    /// `home`: at home, or on its way there.
    pub fn home(&self) -> bool {
        !self.frozen && self.pilot.current().is_none_or(|c| c.anchor == Anchor::Home)
    }

    fn refresh(&mut self, wall: i64) {
        if self.pilot.doing() != self.doing.as_ref() {
            self.doing = self.pilot.doing().cloned();
            self.doing_since = wall;
        }
    }

    /// Where a target is now: its own place, else its window's cell, else its title bar; none to stay.
    fn point_for(&self, t: &AvatarTarget, here: DeskPoint) -> Option<DeskPoint> {
        let other = |anchor: Anchor| {
            let app = t.app.as_deref()?;
            self.targets.rect(Some(app), anchor, None).map(|r| stand(&r, anchor, SIZE))
        };
        let own = self.targets.point(t, here, SIZE);
        let p = own.or_else(|| other(Anchor::Cell)).or_else(|| other(Anchor::Title))?;
        let Some(b) = &self.bounds else { return Some(p) };
        let least = b.x + SIZE / 2.0;
        Some(DeskPoint::new(p.x.max(least).min(least.max(b.right() - SIZE / 2.0)), p.y))
    }

    fn home_point(&self) -> Option<DeskPoint> {
        self.targets.rect(None, Anchor::Home, None).map(|r| r.center())
    }

    /// When its loop next wants [`Avatar::tick`], on the window's clock.
    pub fn wakes(&self) -> Option<i64> {
        if self.frozen || self.held || !self.shown {
            return None;
        }
        if self.woken { Some(i64::MIN) } else { self.due }
    }

    /// The loop taken as far as `now` has it, on the window's clock; `wall` is the wall's. Whether anything drawn changed.
    pub fn tick(&mut self, now: i64, wall: i64) -> bool {
        if self.wakes().is_none_or(|due| due > now) {
            return false;
        }
        self.woken = false;
        let before = (self.pose, self.pilot.status().to_string());
        self.due = match self.frame(now, wall) {
            Next::Frame => Some(now + FRAME_MS - 1),
            Next::After(ms) => Some(now + ms.min(REST_STEP_MS)),
            Next::Asleep => None,
        };
        before != (self.pose, self.pilot.status().to_string())
    }

    /// `frame(now)`: one frame of the loop: the pilot asked, the path stepped, the pose set.
    fn frame(&mut self, now: i64, wall: i64) -> Next {
        self.last = now;
        if self.held || self.frozen {
            return Next::Asleep;
        }
        let start = self.home_point().unwrap_or(DeskPoint::ZERO);
        let reduced = self.reduced;
        let mut path = self.path.take().unwrap_or_else(|| {
            let mut path = AvatarPath::new(start, reduced);
            path.step(now);
            path
        });
        path.reduced = reduced;
        let here = path.position();
        let to = self.current.as_ref().and_then(|c| self.point_for(c, here));
        let arrived = to.is_none_or(|to| !path.wants_frames(now) && here.distance_to(to) < ARRIVED);
        let next = self.pilot.next(now, arrived).cloned();
        if let Some(t) = next {
            let there = self.point_for(&t, here);
            if self.current.is_some() && self.going == self.pilot.gone() {
                if let Some(there) = there.filter(|p| self.point != Some(*p)) {
                    self.point = Some(there);
                    if t.follow {
                        path.follow(there, now);
                    } else if there.distance_to(path.target()) > ARRIVED {
                        path.hop_to(there, now, None);
                    }
                }
            } else {
                self.current = Some(t);
                self.going = self.pilot.gone();
                self.since = None;
                self.point = there;
                if let Some(there) = there {
                    path.hop_to(there, now, None);
                }
            }
        }
        let at = path.step(now);
        let moving = path.wants_frames(now);
        if let Some(c) = self.current.as_ref().filter(|_| !moving && self.since.is_none()) {
            self.since = Some(now);
            if c.press {
                self.squash_from = Some(now);
            }
            if matches!(c.anchor, Anchor::Launch | Anchor::Icon | Anchor::Cell) {
                self.launched_at.clone_from(&c.app);
            }
        }
        let squashing = self.squash_from.map(|from| now - from).filter(|ms| *ms < SQUASH_MS);
        let squash = squashing.map_or(0.0, |ms| ms as f32 / SQUASH_MS as f32);
        self.pose = Pose { at, lean: path.lean(now), squash, alpha: path.alpha(now) };
        self.path = Some(path);
        self.refresh(wall);
        if moving || squashing.is_some() {
            return Next::Frame;
        }
        // The pilot counts its dwell from the frame after it saw the avatar arrive: that is waited out too, and it never
        // rests while there is somewhere still to go.
        let dwell = self.current.as_ref().and_then(|c| c.dwell).unwrap_or(DWELL_MS) + REST_STEP_MS + FRAME_MS;
        let left = self.current.as_ref().map_or(0, |_| dwell - (now - self.since.unwrap_or(now)));
        if left > 0 {
            return Next::After(left);
        }
        if self.pilot.behind() > 0 {
            return Next::After(FRAME_MS);
        }
        self.pilot.next(now, true);
        if self.current.is_none() || self.going == self.pilot.gone() {
            self.refresh(wall);
            Next::Asleep
        } else {
            Next::Frame
        }
    }

    /// `hold(x, y)`: picked up: it rides the pointer.
    pub fn hold(&mut self, at: DeskPoint) {
        self.held = true;
        self.pose.at = at;
    }

    /// `letGo()`: it hops back to its work, or home, from where it was let go.
    pub fn let_go(&mut self) {
        self.held = false;
        self.path = Some(AvatarPath::new(self.pose.at, self.reduced));
        self.point = None;
        self.since = None;
        self.current = None;
        self.woken = true;
    }

    /// `pose(from, to, t, …)`: a picture's hop, `t` of the way through its time.
    pub fn freeze(
        &mut self,
        from: DeskPoint,
        to: DeskPoint,
        t: f64,
        says: (&str, Option<&str>),
        doing: Option<AvatarStatus>,
    ) {
        self.frozen = true;
        self.doing = doing;
        self.doing_since = 0;
        let mut path = AvatarPath::new(from, false);
        path.hop_to(to, 0, None);
        let ms = (avatar_path::duration(from.distance_to(to)) as f64 * t) as i64;
        let at = path.step(ms);
        self.pose = Pose { at, lean: path.lean(ms), squash: 0.0, alpha: 1.0 };
        self.said = Some((says.0.to_string(), says.1.map(str::to_string)));
    }
}
