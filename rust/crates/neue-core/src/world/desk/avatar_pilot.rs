//! `core/world/desk/AvatarPilot.kt`: what Ai does, as the places its avatar goes, and the queue of them. Time is the
//! caller's.
//!
//! Parity lane: `world-avatar`.

use std::collections::VecDeque;

use super::app_ref::{AppRef, BuiltInApp};
use super::avatar_status::{self, AvatarStatus};
use super::avatar_target::{Anchor, AvatarTarget};
use super::desk_model::Desk;
use super::focus_policy::FocusDecision;

/// `AiDoes`: what Ai is doing in a world, one of these a tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiDoes {
    /// Its turn begins.
    TurnStart,
    /// It writes a file, by its path.
    Write(String),
    /// It runs a file, by its label.
    Run(String),
    /// An instrument, by its name, and a few words of detail.
    Tool(String, Option<String>),
    /// A page opened in a tab, and its title.
    Show(String, Option<String>),
    /// It makes an app: its slug and its name.
    MakeApp(String, String),
    /// It opens one.
    OpenApp(String, String),
    /// It presses a widget of one: its slug, its name and the widget.
    Press(String, String, String),
    /// It reads something in an app.
    Read(AppRef, String),
    /// A question to the person.
    Question,
    /// Its turn ends.
    TurnEnd,
}

/// `AvatarPilot.ASLEEP`.
pub const ASLEEP: &str = "Asleep";
/// `AvatarPilot.WAKING`.
pub const WAKING: &str = "Waking";
/// `AvatarPilot.DONE`.
pub const DONE: &str = "Done";
/// `AvatarPilot.WAITING`.
pub const WAITING: &str = "Waiting on you";
/// `AvatarPilot.DWELL_MS`: at least this long at a route's last target.
pub const DWELL_MS: i64 = 400;
/// `AvatarPilot.PASS_MS`: and at one on the way.
pub const PASS_MS: i64 = 120;
/// `AvatarPilot.DONE_MS`: "Done" stands this long before going home.
pub const DONE_MS: i64 = 2_500;
/// `AvatarPilot.ARRIVE_WAIT_MS`: the longest a window's open waits for the avatar.
pub const ARRIVE_WAIT_MS: i64 = 700;

/// `arriveWait(follow, shown)`.
#[must_use]
pub fn arrive_wait(follow: bool, shown: bool) -> i64 {
    if follow && shown { ARRIVE_WAIT_MS } else { 0 }
}

/// `AvatarPilot`.
#[derive(Debug, Clone)]
pub struct AvatarPilot {
    waiting: VecDeque<Vec<AvatarTarget>>,
    steps: VecDeque<AvatarTarget>,
    arrived_at: Option<i64>,
    current: Option<AvatarTarget>,
    gone: u64,
    status: String,
    doing: Option<AvatarStatus>,
    asleep: bool,
}

impl Default for AvatarPilot {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            steps: VecDeque::new(),
            arrived_at: None,
            current: None,
            gone: 0,
            status: ASLEEP.to_string(),
            doing: None,
            asleep: true,
        }
    }
}

impl AvatarPilot {
    /// `current`: the target it heads for or stands at now.
    #[must_use]
    pub fn current(&self) -> Option<&AvatarTarget> {
        self.current.as_ref()
    }

    /// How many targets it has set out for: another one now, though it be the same place, as Kotlin tells two apart by which
    /// object they are.
    #[must_use]
    pub fn gone(&self) -> u64 {
        self.gone
    }

    /// `status`: the taskbar's line.
    #[must_use]
    pub fn status(&self) -> &str {
        &self.status
    }

    /// `doing`: what it went to do there.
    #[must_use]
    pub fn doing(&self) -> Option<&AvatarStatus> {
        self.doing.as_ref()
    }

    /// `asleep`: at home, drawn still.
    #[must_use]
    pub fn asleep(&self) -> bool {
        self.asleep
    }

    /// `behind`: how many routes wait behind the one under way.
    #[must_use]
    pub fn behind(&self) -> usize {
        self.waiting.len()
    }

    /// `on(does, desk, decision)`: queues the route.
    pub fn on(&mut self, does: &AiDoes, desk: &Desk, decision: FocusDecision) {
        let route = route(does, desk, decision);
        self.asleep = false;
        if self.current.is_none() && self.steps.is_empty() {
            self.steps = route.into();
            self.advance();
            return;
        }
        self.waiting.push_back(route);
        if self.waiting.len() >= 2 {
            // Ai's tools outran it: straight to the newest, its last place only.
            let end = self.waiting.pop_back().and_then(|r| r.into_iter().last());
            self.waiting.clear();
            self.waiting.extend(end.map(|t| vec![t]));
            self.steps.clear();
        }
    }

    /// `skip()`: the waiting targets dropped, but the last.
    pub fn skip(&mut self) {
        let last = self.waiting.pop_back().and_then(|r| r.into_iter().last()).or_else(|| self.steps.pop_back());
        self.waiting.clear();
        self.steps.clear();
        self.steps.extend(last);
    }

    /// `next(now, arrived)`: the target to head for; it moves on once it has dwelt there and something is next.
    pub fn next(&mut self, now: i64, arrived: bool) -> Option<&AvatarTarget> {
        let c = self.current.as_ref()?;
        if !arrived {
            self.arrived_at = None;
            return self.current.as_ref();
        }
        let at = *self.arrived_at.get_or_insert(now);
        let more = !self.steps.is_empty() || !self.waiting.is_empty();
        let dwell = c.dwell.unwrap_or(if self.steps.is_empty() { DWELL_MS } else { PASS_MS });
        if now.wrapping_sub(at) < dwell {
            return self.current.as_ref();
        }
        if !more {
            if c.anchor == Anchor::Home && self.status != WAKING {
                self.asleep = true;
                self.status = ASLEEP.to_string();
            }
            return self.current.as_ref();
        }
        if self.steps.is_empty() {
            self.steps = self.waiting.pop_front().unwrap_or_default().into();
        }
        self.advance();
        self.current.as_ref()
    }

    fn advance(&mut self) {
        let Some(n) = self.steps.pop_front() else { return };
        self.arrived_at = None;
        if !n.status.is_empty() {
            self.status.clone_from(&n.status);
        }
        self.doing.clone_from(&n.doing);
        self.asleep = false;
        self.current = Some(n);
        self.gone += 1;
    }
}

fn name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

/// The places in `app`'s window, from its icon when it is not open; its taskbar cell alone when it does not come forward.
fn into(
    app: &AppRef,
    desk: &Desk,
    decision: FocusDecision,
    status: &str,
    inner: Vec<AvatarTarget>,
) -> Vec<AvatarTarget> {
    let key = app.key();
    if decision != FocusDecision::Raise {
        return vec![AvatarTarget::new(Anchor::Cell, Some(&key), status)];
    }
    let mut out = Vec::new();
    if !desk.is_open(&key) {
        out.push(AvatarTarget { press: true, ..AvatarTarget::new(Anchor::Launch, Some(&key), status) });
    }
    out.push(AvatarTarget::new(Anchor::Title, Some(&key), status));
    out.extend(inner);
    out
}

/// `route(does, desk, decision)`: the targets for it, `decision` being the focus policy's for its window.
#[must_use]
pub fn route(does: &AiDoes, desk: &Desk, decision: FocusDecision) -> Vec<AvatarTarget> {
    let built_in =
        |app: BuiltInApp, status: &str, inner: Vec<AvatarTarget>| into(&app.app(), desk, decision, status, inner);
    let at = |anchor, app: &str, status: &str| AvatarTarget::new(anchor, Some(app), status);
    let followed = |anchor, app: BuiltInApp, status: &str| {
        built_in(app, status, vec![AvatarTarget { follow: true, ..at(anchor, app.id(), status) }])
    };
    let targets = match does {
        AiDoes::TurnStart => {
            vec![AvatarTarget { dwell: Some(PASS_MS), ..AvatarTarget::new(Anchor::Home, None, WAKING) }]
        }
        AiDoes::Write(path) => followed(Anchor::Caret, BuiltInApp::Editor, &format!("Writing {}", name(path))),
        AiDoes::Run(label) => followed(Anchor::Line, BuiltInApp::Terminal, &format!("Running {}", name(label))),
        AiDoes::Tool(name, _) => followed(Anchor::Line, BuiltInApp::Terminal, &format!("Running {name}")),
        AiDoes::Show(tab, _) => {
            let (browser, status) = (BuiltInApp::Browser, "Showing a page");
            let on = AvatarTarget { key: Some(tab.clone()), press: true, ..at(Anchor::Tab, browser.id(), status) };
            let inner = vec![at(Anchor::Tabs, browser.id(), status), on, at(Anchor::Head, browser.id(), status)];
            built_in(browser, status, inner)
        }
        AiDoes::MakeApp(slug, name) => {
            let (key, status) = (AppRef::Made(slug.clone()).key(), format!("Making {name}"));
            let icon = at(Anchor::Icon, &key, &status);
            if decision == FocusDecision::Raise {
                vec![AvatarTarget { press: true, ..icon }, at(Anchor::Title, &key, &status)]
            } else {
                vec![icon]
            }
        }
        AiDoes::OpenApp(slug, name) => {
            into(&AppRef::Made(slug.clone()), desk, decision, &format!("Opening {name}"), Vec::new())
        }
        AiDoes::Press(slug, name, widget) => {
            let (app, status) = (AppRef::Made(slug.clone()), format!("Trying {name}"));
            let on = at(Anchor::Widget, &app.key(), &status);
            let on = AvatarTarget { key: Some(widget.clone()), press: true, ..on };
            into(&app, desk, decision, &status, vec![on])
        }
        AiDoes::Read(app, what) => {
            let status = format!("Reading {what}");
            into(app, desk, decision, &status, vec![at(Anchor::Body, &app.key(), &status)])
        }
        AiDoes::Question => {
            let thoughts = BuiltInApp::Thoughts;
            built_in(thoughts, WAITING, vec![at(Anchor::Composer, thoughts.id(), WAITING)])
        }
        AiDoes::TurnEnd => vec![
            AvatarTarget { dwell: Some(DONE_MS), ..AvatarTarget::new(Anchor::Here, None, DONE) },
            AvatarTarget::new(Anchor::Home, None, "Going home"),
        ],
    };
    // Every place on the way carries what it went to do; home says nothing.
    let doing = avatar_status::of(does);
    let carried =
        |t: AvatarTarget| if t.anchor == Anchor::Home { t } else { AvatarTarget { doing: doing.clone(), ..t } };
    targets.into_iter().map(carried).collect()
}
