//! `WorldApps.kt`: the apps Ai makes in the world open: a live window each, whose calls run on threads of their own and one at
//! a time, and every change to them through [`AppStore`], logged. An app's screen is a tree it hands back and never anything it
//! draws, and what it reaches is what the World's scripts reach, less what an app may not.
//!
//! Where Kotlin suspends, a host says here what it wants next ([`Step`]), and [`Worlds::hear`] takes in what came of the last.
//! At most two apps are asked something at once, beside the world's own run.

use std::sync::Arc;

use neue_core::json::Element;
use neue_core::kotlin;
use neue_core::world::apps::app_codec::{self, StateRead};
use neue_core::world::apps::app_events::{AppEvents, LiveThrottle, Offered};
use neue_core::world::apps::app_limits::{BUSY_MS, INIT_MS, LIVE_PER_SECOND, ON_MS, SAVE_AFTER_MS, SHOWS, VIEW_MS};
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::apps::app_runner::{AppCall, AppCode, Failed};
use neue_core::world::apps::ui_node::{CHANGE, UiEvent};
use neue_core::world::apps::ui_tree::UiTree;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp, is_slug};
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::world::{AI, WorldEvent, YOU};
use neue_profile::DataRoot;
use neue_script::Host;
use neue_script::app::JsApp;
use neue_script::store::{AppStore, threw};

use super::desk::AGAIN_MS;
use super::files::WorldFiles;
use super::{NO_WORLD, Worlds, ui_words};
use crate::shell::App;
use crate::work::{Came, Work};

/// `SNAPSHOT_MS`: how long one read of the app is shared between the apps' calls.
const SNAPSHOT_MS: i64 = 2_000;
/// How many apps are asked something at once.
const AT_ONCE: usize = 2;
/// What went wrong and Ai has not heard of: this many are kept.
const UNHEARD: usize = 20;

/// Why a screen is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Draws {
    /// The window's first, or after a fresh start.
    First,
    /// After an event.
    Event,
    /// A new version's first on the state the old one left.
    Version,
}

/// What a live window asks its app next.
#[derive(Debug, Clone, PartialEq)]
enum Step {
    Init { fresh: bool },
    View(Draws),
    On(UiEvent, String),
    Migrate(i32),
}

/// What an app answered.
enum Answer {
    State(AppCall<String>),
    Screen(AppCall<UiTree>),
}

/// A call under way.
struct Call {
    step: Step,
    since: i64,
    work: Work<Answer>,
}

/// `AppHost`: one app's live window.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // What the window shows, each read alone.
pub struct AppHost {
    /// Which app.
    pub slug: String,
    /// Its manifest.
    pub manifest: Option<AppManifest>,
    /// The screen; none before the first.
    pub tree: Option<UiTree>,
    /// The last call that threw, stopped or ran past a limit.
    pub failure: Option<Failed>,
    /// The last screen could not be drawn: the one before it stays, faded.
    pub stale: bool,
    /// A line the window shows until it is dismissed.
    pub note: Option<String>,
    /// A new version could not go on from the old state: the window offers to start fresh.
    pub offer_fresh: bool,
    /// There is no such app.
    pub missing: bool,
    /// The events answered.
    pub answered: u32,
    /// How many calls went wrong.
    failed: u32,
    state: String,
    code: Option<AppCode>,
    events: AppEvents,
    live: LiveThrottle,
    /// The last change of a live widget that came too soon after the one before, by its id, and when it goes.
    owed: Vec<(String, Element, i64)>,
    by: String,
    save_at: Option<i64>,
    /// The disk refused it last: it is due when that says, on the page and off it.
    refused: bool,
    call: Option<Call>,
    next: Option<Step>,
    /// A new version came while a call was under way, and what it goes on from.
    newer: Option<i32>,
    /// The events waiting are to be answered.
    pumps: bool,
    /// It has had a window on the desktop.
    windowed: bool,
    /// Its window is closed, and what was pressed in it is answered out of sight, and its state kept, before it is let go.
    leaving: bool,
}

impl AppHost {
    /// `idle`: nothing is waiting or running.
    pub fn idle(&self) -> bool {
        self.call.is_none()
            && self.next.is_none()
            && self.newer.is_none()
            && self.events.size() == 0
            && self.owed.is_empty()
    }

    /// `busy`: an event has been at it for a while.
    pub fn busy(&self, now: i64) -> bool {
        self.busy_from().is_some_and(|at| at <= now)
    }

    fn busy_from(&self) -> Option<i64> {
        self.call.as_ref().filter(|call| matches!(call.step, Step::On(..))).map(|call| call.since + BUSY_MS)
    }

    /// Something pressed or changed in it is not answered yet.
    fn owes(&self) -> bool {
        self.call.as_ref().is_some_and(|call| matches!(call.step, Step::On(..))) || self.pumps && self.events.size() > 0
    }

    /// What waits written in the world at the place given. One the disk refuses is still owed, a while after `now`. Whether nothing
    /// was refused.
    fn keeps(&mut self, place: Option<(&DataRoot, &str)>, now: i64) -> bool {
        let Some((root, world)) = place.filter(|_| self.save_at.is_some()) else { return true };
        let store = AppStore::new(root, world);
        let kept = store.write_state(&self.slug, &self.state).is_ok();
        // One whose app is gone is not written, then or ever: its folder would come back with it.
        self.refused = !kept && store.manifest(&self.slug).is_some() && app_codec::state_problem(&self.state).is_none();
        self.save_at = self.refused.then_some(now + AGAIN_MS);
        kept
    }

    fn went_wrong(&mut self, why: Failed) {
        self.failure = Some(why);
        self.failed += 1;
    }

    /// What it asks next, when nothing is under way.
    fn wants(&mut self) -> Option<Step> {
        if self.call.is_some() {
            return None;
        }
        if let Some(step) = self.next.take() {
            return Some(step);
        }
        if let Some(from) = self.newer.take() {
            return Some(Step::Migrate(from));
        }
        if !self.pumps || self.code.is_none() || self.tree.is_none() && self.failure.is_none() {
            return None;
        }
        let event = self.events.take();
        self.pumps = event.is_some();
        event.map(|event| Step::On(event, self.by.clone()))
    }
}

/// An app of Ai's tried before it is written.
struct Trying {
    manifest: Option<AppManifest>,
    slug: String,
    code: String,
    makes: bool,
    work: Work<Option<Failed>>,
}

/// Ai's press on an app of its own, waited on.
struct Pressing {
    slug: String,
    event: (String, String, Element),
    /// How many events and faults there were as it was sent.
    sent: Option<(u32, u32)>,
    until: i64,
}

/// `WorldApps`: a part of [`Worlds`]. Which apps there are is the desktop's own list.
#[derive(Default)]
pub struct Apps {
    hosts: Vec<AppHost>,
    runner: Arc<JsApp>,
    /// The folder of the world they are in.
    world: Option<String>,
    /// What the disk still refused as another world was opened, each with its world's folder: tried again until it is taken (B1344).
    behind: Vec<(String, AppHost)>,
    read: Option<(i64, Host)>,
    unheard: Vec<String>,
    trying: Option<Trying>,
    pressing: Option<Pressing>,
    /// What came of an app Ai made or changed.
    pub made: Option<Result<AppManifest, String>>,
    /// What came of Ai's press.
    pub pressed: Option<Result<String, String>>,
}

impl Apps {
    /// `slug`'s live window, when it has one.
    pub fn live(&self, slug: &str) -> Option<&AppHost> {
        self.hosts.iter().find(|h| h.slug == slug && !h.leaving)
    }

    /// The same, to be changed.
    pub fn live_mut(&mut self, slug: &str) -> Option<&mut AppHost> {
        self.hosts.iter_mut().find(|h| h.slug == slug)
    }

    /// Whether an app of Ai's is being tried.
    pub fn is_trying(&self) -> bool {
        self.trying.is_some()
    }

    /// Whether a press of Ai's is waited on.
    pub fn is_pressing(&self) -> bool {
        self.pressing.is_some()
    }

    /// `takeUnheard()`: what threw since Ai last asked, said once.
    pub fn take_unheard(&mut self) -> Vec<String> {
        std::mem::take(&mut self.unheard)
    }

    /// `screen(slug)`: its screen in words, when its window is live.
    pub fn screen(&self, slug: &str) -> Option<String> {
        self.live(slug)?.tree.as_ref().map(|tree| ui_words::describe(&tree.root))
    }

    /// When it next wants to be looked at, on the wall's clock, `now` being that: a state to write, a change to send, an app
    /// that has become busy, a press that has waited long enough.
    pub(crate) fn wakes(&self, now: i64) -> Option<i64> {
        let behind = self.behind.iter().map(|(_, h)| h.save_at);
        let hosts = self.hosts.iter().flat_map(|h| [h.save_at, h.busy_from().filter(|at| *at > now)]);
        let owed = self.hosts.iter().flat_map(|h| h.owed.iter().map(|(.., at)| Some(*at)));
        hosts.chain(behind).chain(owed).chain([self.pressing.as_ref().map(|p| p.until)]).flatten().min()
    }

    /// Whether an app has become busy after `was` and by `now`: its bar says so from then on.
    pub(crate) fn became_busy(&self, was: i64, now: i64) -> bool {
        self.hosts.iter().filter_map(AppHost::busy_from).any(|at| was < at && at <= now)
    }

    fn let_go(&mut self, slug: &str) -> Option<AppHost> {
        let at = self.hosts.iter().position(|h| h.slug == slug)?;
        self.runner.stop(slug);
        Some(self.hosts.remove(at))
    }

    /// What was left behind of `slug` in the world open, let go of here.
    fn left(&mut self, slug: &str) -> Option<AppHost> {
        let at = self.behind.iter().position(|(world, h)| self.world.as_ref() == Some(world) && h.slug == slug)?;
        Some(self.behind.remove(at).1)
    }

    /// The states that wait, written, and every window let go: another world is opened, or this one read again. What the disk
    /// refuses is left behind, and no more of its app than that.
    pub(super) fn load(&mut self, root: Option<&DataRoot>, id: &str, now: i64) {
        self.flush(root, now);
        for host in self.hosts.drain(..) {
            self.runner.stop(&host.slug);
            if let Some(world) = self.world.clone().filter(|_| host.refused) {
                let AppHost { slug, state, save_at, .. } = host;
                self.behind.push((world, AppHost { slug, state, save_at, refused: true, ..AppHost::default() }));
            }
        }
        self.world = Some(WorldFiles::folder(id));
        (self.trying, self.pressing, self.read) = (None, None, None);
    }

    /// Every state that waits to be written, written now. Whether nothing was refused.
    pub(super) fn flush(&mut self, root: Option<&DataRoot>, now: i64) -> bool {
        let mut kept = true;
        for host in &mut self.hosts {
            kept &= host.keeps(root.zip(self.world.as_deref()), now);
        }
        kept & self.keeps_behind(root, now, true)
    }

    /// What was left behind and is due written, or `all` of it, and what was let go of. Whether nothing was refused.
    fn keeps_behind(&mut self, root: Option<&DataRoot>, now: i64, all: bool) -> bool {
        let mut kept = true;
        self.behind.retain_mut(|(world, host)| {
            if all || host.save_at.is_none_or(|at| at <= now) {
                kept &= host.keeps(root.map(|root| (root, world.as_str())), now);
            }
            host.refused
        });
        kept
    }

    /// Whether any waits.
    pub(super) fn waits(&self) -> bool {
        !self.behind.is_empty() || self.hosts.iter().any(|host| host.save_at.is_some())
    }

    /// What the disk refused let go of, as other files are put in the place of those it was for.
    pub(super) fn lets_go_of_refused(&mut self) {
        self.behind.clear();
        self.hosts.retain(|host| !(host.leaving && host.refused));
        for host in self.hosts.iter_mut().filter(|host| host.refused) {
            (host.save_at, host.refused) = (None, false);
        }
    }

    /// The states due written, `now` being that; `soon` where nothing looks at a clock, and what waits its moment is due at once.
    fn write_due(&mut self, root: Option<&DataRoot>, now: i64, soon: bool) {
        let due = |host: &&mut AppHost| host.save_at.is_some_and(|at| at <= now || soon && !host.refused);
        for host in self.hosts.iter_mut().filter(due) {
            host.keeps(root.zip(self.world.as_deref()), now);
        }
        self.keeps_behind(root, now, false);
    }
}

impl Worlds {
    /// The states that wait, written: the page is left, or the app closes.
    pub(crate) fn keep_apps(&mut self) -> bool {
        let now = self.now();
        self.apps.flush(self.disk.root(), now)
    }

    /// Does `ask` with the store of the open world's apps.
    fn in_store<T>(&self, ask: impl FnOnce(&AppStore<'_>) -> T) -> Option<T> {
        Some(ask(&AppStore::new(self.disk.root()?, self.apps.world.as_deref()?)))
    }

    /// `host(slug)`: its live window, started the first time it is asked for.
    pub fn app_host(&mut self, app: &mut App, slug: &str) -> &mut AppHost {
        if let Some(host) = self.apps.live_mut(slug).filter(|h| h.leaving) {
            // Opened again before what was pressed in it was answered: it goes on.
            (host.leaving, host.windowed) = (false, false);
        }
        if self.apps.live(slug).is_none() {
            let mut host = AppHost { slug: slug.to_string(), state: "{}".into(), by: YOU.into(), ..AppHost::default() };
            self.start_app(&mut host);
            if !host.missing
                && let Some(left) = self.apps.left(slug)
            {
                // What it held as another world was opened, which its file has not yet.
                (host.state, host.save_at, host.refused) = (left.state, left.save_at, true);
                (host.next, host.failure, host.note) = (Some(Step::View(Draws::First)), None, None);
            }
            self.apps.hosts.push(host);
            self.ask_apps(app);
        }
        let at = self.apps.hosts.iter().position(|h| h.slug == slug).unwrap_or(0);
        &mut self.apps.hosts[at]
    }

    fn start_app(&self, host: &mut AppHost) {
        let slug = host.slug.as_str();
        let read = self.in_store(|s| Some((s.manifest(slug)?, s.app_code(slug)?, s.read_state(slug)))).flatten();
        let Some((manifest, code, state)) = read else {
            host.missing = true;
            return;
        };
        (host.manifest, host.code) = (Some(manifest), Some(code));
        let state = match state {
            Ok(state) => state,
            // It is left where it is: begun afresh, the app would write over it.
            Err(why) => {
                let error = format!("the saved state could not be read or set aside: {why}");
                return host.went_wrong(Failed { call: "init".into(), error, line: None, ms: 0, stopped: false });
            }
        };
        host.next = Some(match state {
            StateRead::Ok(state) => {
                host.state = state;
                Step::View(Draws::First)
            }
            StateRead::Fresh => Step::Init { fresh: false },
            StateRead::Broken(why) => {
                host.note = Some(format!(
                    "The saved state would not read ({why}): it is kept as state.broken.json, and the app started afresh."
                ));
                Step::Init { fresh: false }
            }
        });
    }

    /// `closed(slug)`: its window is closed: its state is written now, and what was live let go. What was pressed in it and
    /// not answered yet is answered first, out of sight and within a call's own limits, or a game logged and closed would be
    /// lost.
    pub fn close_app(&mut self, slug: &str) {
        let now = self.now();
        let place = self.disk.root().zip(self.apps.world.as_deref());
        let Some(host) = self.apps.hosts.iter_mut().find(|h| h.slug == slug) else { return };
        // What it had till now is kept at once: the answer may never come. What the disk refuses is kept once it takes it (B1299).
        host.keeps(place, now);
        host.leaving = host.owes() || host.refused;
        if !host.leaving {
            self.apps.let_go(slug);
        }
    }

    /// `send(h, id, type, value, by)`: a press, a change or a pick, answered when the app is free.
    pub fn send_app(&mut self, app: &mut App, slug: &str, (id, kind, value): (&str, &str, Element), by: &str) {
        let host = self.app_host(app, slug);
        host.by = by.to_string();
        if kind == CHANGE {
            host.owed.retain(|(of, ..)| of != id);
        }
        if host.events.offer(id, kind, value) == Offered::Dropped {
            let many = host.events.dropped();
            host.note = Some(format!("Events came faster than the app could answer: {many} were dropped."));
        }
        host.pumps = true;
        self.ask_apps(app);
    }

    /// `sendLive(h, id, value, done)`: a widget that sends as it is changed: at most eight a second. The last always goes: at
    /// once when the widget is `done` with, else as soon as the next may.
    pub fn send_app_live(&mut self, app: &mut App, slug: &str, (id, value): (&str, Element), done: bool) {
        let now = self.now();
        let Some(host) = self.apps.live_mut(slug) else { return };
        let goes = if done {
            host.live.release(id);
            true
        } else {
            host.live.admit(id, now)
        };
        if goes {
            self.send_app(app, slug, (id, CHANGE, value), YOU);
        } else if let Some((_, last, _)) = host.owed.iter_mut().find(|(of, ..)| of == id) {
            *last = value;
        } else {
            host.owed.push((id.to_string(), value, now + 1_000 / LIVE_PER_SECOND));
        }
    }

    /// The changes of live widgets whose moment has come, sent.
    fn send_owed(&mut self, app: &mut App) {
        let now = self.now();
        let of = |h: &AppHost| -> Vec<(String, String, Element)> {
            let due = h.owed.iter().filter(|(.., at)| *at <= now);
            due.map(|(id, value, _)| (h.slug.clone(), id.clone(), value.clone())).collect()
        };
        for (slug, id, value) in self.apps.hosts.iter().flat_map(of).collect::<Vec<_>>() {
            self.send_app_live(app, &slug, (&id, value), false);
        }
    }

    /// The app as the apps' calls read it, read again when it is two seconds old.
    fn host_for_apps(&mut self, app: &mut App) -> Host {
        let now = self.now();
        if let Some((_, host)) = self.apps.read.as_ref().filter(|(at, _)| (0..SNAPSHOT_MS).contains(&(now - at))) {
            return Host::clone(host);
        }
        let host = self.host_now(app);
        self.apps.read = Some((now, Host::clone(&host)));
        host
    }

    /// Whatever the live windows want next, asked, as far as there is room.
    pub(super) fn ask_apps(&mut self, app: &mut App) {
        for at in 0..self.apps.hosts.len() {
            if self.apps.hosts.iter().filter(|h| h.call.is_some()).count() >= AT_ONCE {
                return;
            }
            let Some(step) = self.apps.hosts[at].wants() else { continue };
            let host = self.host_for_apps(app);
            let (since, runner) = (self.now(), Arc::clone(&self.apps.runner));
            let h = &mut self.apps.hosts[at];
            let Some(code) = h.code.clone() else { continue };
            let (state, asked) = (h.state.clone(), step.clone());
            let work = Work::begin("Ai World's app", app.waker.clone(), move |_, tell| {
                tell.say(match &asked {
                    Step::Init { .. } => Answer::State(runner.init(&code, &host)),
                    Step::View(_) => Answer::Screen(runner.view(&code, &state, &host)),
                    Step::On(event, _) => Answer::State(runner.on(&code, &state, event, &host)),
                    Step::Migrate(from) => Answer::State(runner.migrate(&code, &state, *from, &host)),
                });
            });
            match work {
                Ok(work) => h.call = Some(Call { step, since, work }),
                Err(why) => {
                    let slug = h.slug.clone();
                    self.app_threw(app, &slug, broke(&step, why));
                }
            }
        }
    }

    /// What the apps answered since this was last asked, what is due, and what is asked next. Whether anything did.
    pub(super) fn hear_apps(&mut self, app: &mut App) -> bool {
        let mut heard = self.hear_trying(app);
        self.send_owed(app);
        let slugs: Vec<String> = self.apps.hosts.iter().map(|h| h.slug.clone()).collect();
        for slug in slugs {
            let Some(host) = self.apps.live_mut(&slug) else { continue };
            let Some(came) = host.call.as_ref().and_then(|call| call.work.next()) else { continue };
            let Some(Call { step, .. }) = host.call.take() else { continue };
            heard = true;
            match came {
                Came::Found(answer) => self.app_answered(app, &slug, &step, answer),
                Came::Died(why) => self.app_threw(app, &slug, broke(&step, why)),
                Came::Over => self.app_threw(app, &slug, broke(&step, "The app did not answer.".to_string())),
            }
        }
        let now = self.now();
        let left = |h: &&AppHost| h.leaving && !h.owes() && (!h.refused || h.save_at.is_none_or(|at| at <= now));
        let left: Vec<String> = self.apps.hosts.iter().filter(left).map(|h| h.slug.clone()).collect();
        for slug in &left {
            self.close_app(slug);
        }
        // Off the page nothing looks at a clock: what is to be kept is kept at once, and what was refused as it is due.
        self.apps.write_due(self.disk.root(), now, !self.desk.avatar.shown);
        self.ask_apps(app);
        heard | self.hear_press(app)
    }

    fn app_answered(&mut self, app: &mut App, slug: &str, step: &Step, answer: Answer) {
        let now = self.now();
        let Some(host) = self.apps.live_mut(slug) else { return };
        match (step, answer) {
            (Step::View(why), Answer::Screen(AppCall::Ok { value, .. })) => {
                (host.tree, host.stale) = (Some(value), false);
                host.drawn(*why);
            }
            (Step::View(why), Answer::Screen(AppCall::Failed(failed))) => {
                host.stale = host.tree.is_some();
                host.offer_fresh |= *why == Draws::Version;
                host.drawn(*why);
                self.app_threw(app, slug, failed);
            }
            (Step::Init { fresh }, Answer::State(AppCall::Ok { value, .. })) => {
                host.state = value;
                host.next = Some(Step::View(Draws::First));
                if *fresh {
                    host.save_at = Some(now);
                }
            }
            (Step::Migrate(_), Answer::State(AppCall::Ok { value, .. })) => {
                host.state = value;
                host.next = Some(Step::View(Draws::Version));
            }
            (Step::On(event, by), Answer::State(AppCall::Ok { value, shown, .. })) => {
                if let Some(problem) = app_codec::state_problem(&value) {
                    let call = format!("on({} {})", event.kind, event.id);
                    let why = Failed { call, error: problem, line: None, ms: 0, stopped: false };
                    return self.app_threw(app, slug, why);
                }
                (host.state, host.failure) = (value, None);
                host.save_at = Some(now + SAVE_AFTER_MS);
                host.next = Some(Step::View(Draws::Event));
                if !shown.is_empty() {
                    let from = app_codec::dir(slug);
                    self.pin(app, &shown[..shown.len().min(SHOWS)], Some(&from), by, true);
                }
            }
            (Step::Migrate(_), Answer::State(AppCall::Failed(failed))) => {
                host.offer_fresh = true;
                self.app_threw(app, slug, failed);
            }
            (Step::Init { .. }, Answer::State(AppCall::Failed(failed))) => {
                host.pumps = false;
                self.app_threw(app, slug, failed);
            }
            (_, Answer::State(AppCall::Failed(failed)) | Answer::Screen(AppCall::Failed(failed))) => {
                self.app_threw(app, slug, failed);
            }
            (_, Answer::State(_) | Answer::Screen(_)) => {}
        }
    }

    /// `threw(h, f)`: said over the app, in the log, and to Ai when it next looks.
    fn app_threw(&mut self, app: &App, slug: &str, failed: Failed) {
        let now = self.now();
        let Some(host) = self.apps.live_mut(slug) else { return };
        let told = host
            .manifest
            .as_ref()
            .map(|m| (threw(m, &failed, now), format!("{} ({}): {}", m.title(), m.slug, failed.words())));
        host.went_wrong(failed);
        let Some((event, words)) = told else { return };
        self.log(app, event);
        self.apps.unheard.push(words);
        let over = self.apps.unheard.len().saturating_sub(UNHEARD);
        self.apps.unheard.drain(..over);
    }

    /// `reloadCode(h, from)`: a new version of an app whose window is live: it goes on from the state the last one left.
    fn app_changed(&mut self, slug: &str, from: i32) {
        let read = self.in_store(|s| Some((s.manifest(slug)?, s.app_code(slug)?))).flatten();
        let Some(host) = self.apps.live_mut(slug) else { return };
        let Some((manifest, code)) = read else {
            host.missing = true;
            return;
        };
        (host.manifest, host.code) = (Some(manifest), Some(code));
        (host.failure, host.offer_fresh) = (None, false);
        host.newer.get_or_insert(from);
    }

    /// `reload()`: after a sync or a restore, the windows whose app is another now.
    pub(super) fn reload_apps(&mut self) {
        let live: Vec<_> =
            self.apps.hosts.iter().map(|h| (h.slug.clone(), h.manifest.as_ref().map(|m| m.version))).collect();
        for (slug, had) in live {
            match self.desk.apps.iter().find(|a| a.slug == slug).map(|a| a.version) {
                None => {
                    if let Some(host) = self.apps.live_mut(&slug) {
                        host.missing = true;
                    }
                }
                Some(now) if had != Some(now) => self.app_changed(&slug, had.unwrap_or(now)),
                Some(_) => {}
            }
        }
    }

    /// `startFresh(slug)`: the state kept as the one before, and the app from its beginning.
    pub fn start_app_fresh(&mut self, app: &mut App, slug: &str) {
        if self.apps.live(slug).is_none() {
            return;
        }
        self.apps.runner.stop(slug);
        if let Err(why) = self.in_store(|s| s.start_fresh(slug)).unwrap_or(Ok(())) {
            if let Some(host) = self.apps.live_mut(slug) {
                host.note = Some(format!("It could not be started afresh, and its state is as it was: {why}"));
            }
            return;
        }
        if let Some(host) = self.apps.live_mut(slug) {
            (host.call, host.newer, host.save_at, host.refused) = (None, None, None, false);
            (host.failure, host.offer_fresh, host.stale) = (None, false, false);
            host.next = Some(Step::Init { fresh: true });
        }
        self.ask_apps(app);
    }

    // ---- Making and changing ----

    fn try_app(
        &mut self,
        app: &mut App,
        (manifest, slug, code): (Option<AppManifest>, &str, &str),
        makes: bool,
    ) -> Result<(), String> {
        let host = self.host_for_apps(app);
        let runner = Arc::clone(&self.apps.runner);
        let (slug, code) = (slug.to_string(), code.to_string());
        let asked = AppCode { slug: slug.clone(), version: 0, source: code.clone() };
        let work = Work::begin("Ai World's app, tried", app.waker.clone(), move |_, tell| {
            tell.say(match runner.check(&asked, &host) {
                AppCall::Ok { .. } => None,
                AppCall::Failed(why) => Some(why),
            });
        })?;
        self.apps.trying = Some(Trying { manifest, slug, code, makes, work });
        Ok(())
    }

    /// `make(m, code, AI)`: a new app of Ai's, tried first: nothing is written when it does not begin. What comes of it is in
    /// [`Apps::made`].
    ///
    /// # Errors
    ///
    /// Why it was not begun.
    pub fn make_app(&mut self, app: &mut App, m: &AppManifest, code: &str) -> Result<(), String> {
        if self.in_store(|_| ()).is_none() {
            return Err(NO_WORLD.to_string());
        }
        if !is_slug(&m.slug) {
            return Err(format!("an app's slug is a-z, 0-9 and -, at most 32: \u{201c}{}\u{201d}", m.slug));
        }
        self.may_try(code)?;
        let made = AppManifest { by: AI.to_string(), ..m.clone() };
        self.try_app(app, (Some(made), &m.slug, code), true)
    }

    fn may_try(&self, code: &str) -> Result<(), String> {
        if let Some(why) = app_codec::code_problem(code) {
            return Err(why);
        }
        if self.apps.trying.is_some() { Err("Another app is being tried: wait for it.".to_string()) } else { Ok(()) }
    }

    /// `change(slug, code, manifest, AI)`: new code of Ai's for an app, tried first.
    ///
    /// # Errors
    ///
    /// Why it was not begun.
    pub fn change_app(
        &mut self,
        app: &mut App,
        slug: &str,
        code: &str,
        manifest: Option<AppManifest>,
    ) -> Result<(), String> {
        let known = self.in_store(|s| s.manifest(slug)).ok_or("No world is open.")?;
        known.ok_or_else(|| format!("There is no app \u{201c}{slug}\u{201d}. world_state lists the apps."))?;
        self.may_try(code)?;
        self.try_app(app, (manifest, slug, code), false)
    }

    fn hear_trying(&mut self, app: &mut App) -> bool {
        let Some(came) = self.apps.trying.as_ref().and_then(|t| t.work.next()) else { return false };
        let Some(tried) = self.apps.trying.take() else { return false };
        let why = match came {
            Came::Found(why) => why.map(|why| why.words()),
            Came::Died(why) => Some(why),
            Came::Over => Some("The app did not answer.".to_string()),
        };
        self.apps.made = Some(match (why, tried.makes) {
            (Some(why), true) => {
                Err(format!("The app did not run: {why}. Nothing was made; fix it and make it again."))
            }
            (Some(why), false) => Err(format!("The new code did not run: {why}. The app is unchanged.")),
            (None, true) => self.put_new_app(app, &tried),
            (None, false) => self.put_app(app, &tried.slug, &tried.code, tried.manifest.as_ref(), AI),
        });
        true
    }

    fn put_new_app(&mut self, app: &App, tried: &Trying) -> Result<AppManifest, String> {
        let now = self.now();
        let m = tried.manifest.as_ref().ok_or(NO_WORLD)?;
        let (made, event) = self.in_store(|s| s.make(m, &tried.code, now)).ok_or(NO_WORLD)??;
        self.log(app, event);
        self.desk.ai_made_app(&made.slug, &made.title(), true);
        Ok(made)
    }

    /// `change(…)` once it may be written: the next version of an app, whose window goes on with it.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn put_app(
        &mut self,
        app: &App,
        slug: &str,
        code: &str,
        manifest: Option<&AppManifest>,
        by: &str,
    ) -> Result<AppManifest, String> {
        let now = self.now();
        let had = self.in_store(|s| s.manifest(slug)).ok_or("No world is open.")?;
        let (next, event) = self.in_store(|s| s.change(slug, code, now, by, manifest)).ok_or("No world is open.")??;
        self.new_version(app, had.map_or(next.version, |m| m.version), &next, event, by);
        Ok(next)
    }

    fn new_version(&mut self, app: &App, had: i32, next: &AppManifest, event: WorldEvent, by: &str) {
        self.log(app, event);
        if by == AI {
            self.desk.ai_made_app(&next.slug, &next.title(), false);
        } else {
            self.desk.refresh_apps();
        }
        self.app_changed(&next.slug, had);
    }

    /// `back(slug, to, by)`: an earlier version's code as the next version.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn app_back(&mut self, app: &App, slug: &str, to: i32, by: &str) -> Result<AppManifest, String> {
        let now = self.now();
        let had = self.in_store(|s| s.manifest(slug)).ok_or("No world is open.")?;
        let had = had.ok_or_else(|| format!("There is no app \u{201c}{slug}\u{201d}."))?;
        let (next, event) = self.in_store(|s| s.back(slug, to, now, by)).ok_or("No world is open.")??;
        self.new_version(app, had.version, &next, event, by);
        Ok(next)
    }

    /// `versions(slug)`: the versions kept, the newest first.
    pub fn app_versions(&self, slug: &str) -> Vec<i32> {
        self.in_store(|s| s.versions(slug)).unwrap_or_default()
    }

    /// `delete(slug, by)`: the app and everything of it, once the person said so.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn delete_app(&mut self, app: &App, slug: &str, by: &str) -> Result<String, String> {
        let now = self.now();
        // What it had not written yet goes with it.
        self.apps.let_go(slug);
        self.apps.left(slug);
        let key = AppRef::Made(slug.to_string()).key();
        if self.desk.desk.is_open(&key) {
            self.desk.close(&key);
        }
        let event = self.in_store(|s| s.delete(slug, now, by)).ok_or("No world is open.")??;
        self.log(app, event);
        self.desk.refresh_apps();
        Ok(format!("Deleted {slug}."))
    }

    // ---- As Ai reads and presses them ----

    /// `stateForAi(slug)`: the state in the envelope words from outside come in: it holds what the person typed.
    pub fn app_state_for_ai(&self, slug: &str) -> Option<String> {
        let m = self.desk.apps.iter().find(|a| a.slug == slug)?;
        let live = self.apps.live(slug).filter(|h| !h.missing).map(|h| h.state.clone());
        let kept = || match self.in_store(|s| s.read_state(slug)) {
            Some(Ok(StateRead::Ok(state))) => state,
            _ => "(no state yet: the app has not been opened)".to_string(),
        };
        Some(app_codec::for_ai(m, &live.unwrap_or_else(kept)))
    }

    /// `press(slug, id, type, value)`: Ai presses its own app; what the screen says then is in [`Apps::pressed`].
    ///
    /// # Errors
    ///
    /// There is no such app.
    pub fn press_app(&mut self, app: &mut App, slug: &str, id: &str, kind: &str, value: Element) -> Result<(), String> {
        if !self.desk.apps.iter().any(|a| a.slug == slug) {
            return Err(format!("There is no app \u{201c}{slug}\u{201d}."));
        }
        let until = self.now() + INIT_MS + VIEW_MS + 2_000;
        let event = (id.to_string(), kind.to_string(), value);
        self.apps.pressing = Some(Pressing { slug: slug.to_string(), event, sent: None, until });
        self.app_host(app, slug);
        self.hear_press(app);
        Ok(())
    }

    fn hear_press(&mut self, app: &mut App) -> bool {
        let now = self.now();
        let Some(mut p) = self.apps.pressing.take() else { return false };
        let slug = p.slug.clone();
        let Some(host) = self.apps.live(&slug) else {
            self.apps.pressed = Some(Err(format!("There is no app \u{201c}{slug}\u{201d}.")));
            return true;
        };
        let Some((answered, failed)) = p.sent else {
            let up = host.tree.is_some() || host.missing || host.failure.is_some();
            if !up && now < p.until {
                self.apps.pressing = Some(p);
                return false;
            }
            if host.missing {
                self.apps.pressed = Some(Err(format!("There is no app \u{201c}{slug}\u{201d}.")));
                return true;
            }
            if let Some(why) = host.failure.as_ref().filter(|_| host.tree.is_none()) {
                self.apps.pressed = Some(Err(format!("The app could not start: {}", why.words())));
                return true;
            }
            p.sent = Some((host.answered, host.failed));
            p.until = now + ON_MS + VIEW_MS + 2_000;
            let (id, kind, value) = p.event.clone();
            self.apps.pressing = Some(p);
            self.send_app(app, &slug, (&id, &kind, value), AI);
            return true;
        };
        if (!host.idle() || host.answered == answered && host.failed == failed) && now < p.until {
            self.apps.pressing = Some(p);
            return false;
        }
        let wrong = host.failure.as_ref().filter(|_| host.failed != failed);
        self.apps.pressed = Some(Ok(if let Some(why) = wrong {
            format!("It went wrong: {}. The state is as it was before the call that failed.", why.words())
        } else {
            let screen = self.apps.screen(&slug);
            format!("Pressed. The screen now:\n{}", screen.as_deref().unwrap_or("(nothing drawn yet)"))
        }));
        true
    }

    /// `screenNow(slug)`: what its window shows, in words; none while it is still to come.
    pub fn app_screen_now(&mut self, app: &mut App, slug: &str) -> Option<String> {
        let host = self.app_host(app, slug);
        if host.missing {
            return Some(format!("There is no app \u{201c}{slug}\u{201d}."));
        }
        let wrong = host.failure.as_ref().map(Failed::words);
        match (&host.tree, wrong) {
            (None, Some(why)) => Some(format!("It did not start: {why}")),
            (None, None) => None,
            (Some(tree), wrong) => {
                let wrong = wrong.map(|why| format!("The last call failed: {why}\n")).unwrap_or_default();
                Some(format!("{wrong}Its screen:\n{}", ui_words::describe(&tree.root)))
            }
        }
    }

    /// `describeDesk()`: what `world_state` adds for the desktop: the apps, the Browser's tabs, the windows open, and what threw
    /// since Ai last looked, once.
    pub fn describe_desk(&mut self) -> String {
        let mut out = String::from("\n");
        let mut say = |line: &str| {
            out.push_str(line);
            out.push('\n');
        };
        if self.desk.apps.is_empty() {
            say("Apps: none yet. world_app make builds one when the person will use it again.");
        } else {
            say("Apps (world://apps/<slug> opens one):");
        }
        for m in &self.desk.apps {
            let words =
                if kotlin::is_blank(&m.description) { String::new() } else { format!(" \u{2014} {}", m.description) };
            let open = if self.apps.live(&m.slug).is_some() { " | open" } else { "" };
            say(&format!("- {} | {} | {} | v{}{words}{open}", m.slug, m.title(), m.kind, m.version));
        }
        let tabs = &self.desk.desk.tabs;
        if !tabs.tabs.is_empty() {
            say("Browser tabs:");
        }
        for t in &tabs.tabs {
            let board = match t.parsed() {
                WorldAddress::Board(id) => self.open.as_ref().and_then(|w| w.board(&id)).map(|b| b.title.clone()),
                _ => None,
            };
            let board = board.map(|title| format!(" \u{201c}{title}\u{201d}")).unwrap_or_default();
            let selected = if tabs.selected.as_ref() == Some(&t.id) { " (selected)" } else { "" };
            say(&format!("- {}{board}{selected}{}", t.address, if t.kept { " (kept)" } else { "" }));
        }
        let made = self.desk.apps.iter().map(|m| AppRef::Made(m.slug.clone()).key());
        let all = BuiltInApp::ENTRIES.iter().map(|a| a.id().to_string()).chain(made);
        let open: Vec<String> = all.filter(|key| self.desk.desk.is_open(key)).collect();
        if !open.is_empty() {
            say(&format!("Windows open: {}", open.join(", ")));
        }
        let threw = self.apps.take_unheard();
        if !threw.is_empty() {
            say("Apps that threw since you last looked (fix them with world_app change):");
            for words in &threw {
                say(&format!("- {words}"));
            }
        }
        out
    }

    /// What the desktop's windows mean for the apps in them: one that is shown is live, and one that was closed is let go.
    pub(super) fn follow_apps(&mut self, app: &mut App) {
        if !self.desk.avatar.shown {
            return self.ask_apps(app);
        }
        let windows = self.desk.desk.windows.iter().filter(|w| !w.minimised);
        let shown: Vec<String> = windows
            .filter_map(|w| match w.app_ref() {
                Some(AppRef::Made(slug)) => Some(slug),
                _ => None,
            })
            .collect();
        for slug in shown {
            self.app_host(app, &slug).windowed = true;
        }
        let open = |slug: &str| self.desk.desk.is_open(&AppRef::Made(slug.to_string()).key());
        let closed: Vec<String> = self
            .apps
            .hosts
            .iter()
            .filter(|h| h.windowed && !h.leaving && !open(&h.slug))
            .map(|h| h.slug.clone())
            .collect();
        for slug in closed {
            self.close_app(&slug);
        }
        self.ask_apps(app);
    }
}

impl AppHost {
    /// A screen came, or could not: after an event, that event is answered.
    fn drawn(&mut self, why: Draws) {
        if why == Draws::Event {
            self.answered += 1;
        }
    }
}

/// A call that never came to an answer, as one that failed.
fn broke(step: &Step, why: String) -> Failed {
    let call = match step {
        Step::Init { .. } => "init()".to_string(),
        Step::View(_) => "view(state)".to_string(),
        Step::On(event, _) => format!("on({} {})", event.kind, event.id),
        Step::Migrate(from) => format!("migrate(state, {from})"),
    };
    Failed { call, error: why, line: None, ms: 0, stopped: false }
}
