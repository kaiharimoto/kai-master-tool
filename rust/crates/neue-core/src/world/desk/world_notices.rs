//! `core/world/desk/WorldNotices.kt`: the World's notices, one toast at a time and the rest in the tray's count.
//!
//! Parity lane: `world-notices`.

use crate::ai::take;
use crate::kotlin;

use super::app_ref::{AppRef, BuiltInApp};
use super::desk_model::MAX_WINDOWS;
use super::world_address::{self, HOME, WorldAddress};

/// `NoticeKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// Ai made an app.
    AppMade,
    /// A run ended well.
    RunFinished,
    /// A run failed.
    RunFailed,
    /// Pages Ai opened behind the person.
    NewPages,
    /// Where Ai is.
    AiIsIn,
    /// Ai asked the person something.
    Waiting,
    /// An app's call threw.
    AppFailed,
    /// A window closed to make room.
    WindowClosed,
}

impl NoticeKind {
    /// `action`: its one action's words.
    #[must_use]
    pub fn action(self) -> &'static str {
        match self {
            Self::AppMade | Self::NewPages => "Open",
            Self::RunFinished | Self::AiIsIn | Self::WindowClosed => "Show",
            Self::RunFailed => "Show in Terminal",
            Self::Waiting => "Answer",
            Self::AppFailed => "Show code",
        }
    }
}

/// `Notice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Its id, given when it is posted.
    pub id: i64,
    /// Its kind.
    pub kind: NoticeKind,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// What its action opens: an address, or an app's key.
    pub address: Option<String>,
    /// When it was posted.
    pub at: i64,
    /// How many it stands for.
    pub count: i32,
    /// Whether it was read.
    pub read: bool,
}

/// `Notice(0, kind, title, text, address)`.
fn notice(kind: NoticeKind, title: String, text: String, address: Option<String>) -> Notice {
    Notice { id: 0, kind, title, text, address, at: 0, count: 1, read: false }
}

/// `WorldNotices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldNotices {
    /// The tray, newest first.
    pub tray: Vec<Notice>,
    /// The toast on screen.
    pub toast: Option<Notice>,
    /// Since when.
    pub toast_since: i64,
    /// The pointer is on the toast: it stays.
    pub held: bool,
    /// When the last toast was shown.
    pub last_toast: i64,
    /// The next notice's id.
    pub next_id: i64,
}

impl Default for WorldNotices {
    fn default() -> Self {
        Self { tray: Vec::new(), toast: None, toast_since: 0, held: false, last_toast: i64::MIN / 2, next_id: 1 }
    }
}

/// `WorldNotices.TOAST_MS`.
pub const TOAST_MS: i64 = 5_000;
/// `WorldNotices.GAP_MS`: at most one toast every this long.
pub const GAP_MS: i64 = 2_000;
/// `WorldNotices.MAX_TRAY`.
pub const MAX_TRAY: usize = 50;
/// `WorldNotices.LONG_RUN_MS`: a run over this earns a notice even with the Terminal in front.
pub const LONG_RUN_MS: i64 = 3_000;

fn pages(n: i32) -> String {
    if n == 1 { "1 new page".to_string() } else { format!("{n} new pages") }
}

impl WorldNotices {
    /// `unread`.
    #[must_use]
    pub fn unread(&self) -> usize {
        self.tray.iter().filter(|n| !n.read).count()
    }

    /// `post(n, now)`: into the tray, and shown as the toast unless one is up or was a moment ago. New pages join the
    /// notice of them that is unread.
    #[must_use]
    pub fn post(&self, n: &Notice, now: i64) -> Self {
        let mut out = self.clone();
        let mut stamped = n.clone();
        if n.kind == NoticeKind::NewPages {
            if let Some(i) = self.tray.iter().position(|x| x.kind == NoticeKind::NewPages && !x.read) {
                let mut merged = out.tray.remove(i);
                merged.count = merged.count.wrapping_add(n.count);
                merged.title = pages(merged.count);
                merged.at = now;
                merged.address = n.address.clone().or(merged.address);
                if self.toast.as_ref().is_some_and(|t| t.id == merged.id) {
                    out.toast = Some(merged.clone());
                }
                out.tray.insert(0, merged);
                return out;
            }
            stamped.title = pages(n.count);
        }
        stamped.id = self.next_id;
        stamped.at = now;
        out.tray.insert(0, stamped.clone());
        out.tray.truncate(MAX_TRAY);
        out.next_id = self.next_id.wrapping_add(1);
        if self.toast.is_none() && now.wrapping_sub(self.last_toast) >= GAP_MS {
            out.toast = Some(stamped);
            out.toast_since = now;
            out.last_toast = now;
        }
        out
    }

    /// `tick(now)`: a toast past [`TOAST_MS`] and not held goes.
    #[must_use]
    pub fn tick(&self, now: i64) -> Self {
        let goes = self.toast.is_some() && !self.held && now.wrapping_sub(self.toast_since) >= TOAST_MS;
        if goes { Self { toast: None, ..self.clone() } } else { self.clone() }
    }

    /// `hold(on, now)`: the pointer came onto the toast or left it.
    #[must_use]
    pub fn hold(&self, on: bool, now: i64) -> Self {
        let toast_since = if on { self.toast_since } else { now };
        Self { held: on, toast_since, ..self.clone() }
    }

    /// `dismiss()`.
    #[must_use]
    pub fn dismiss(&self) -> Self {
        Self { toast: None, held: false, ..self.clone() }
    }

    /// `readAll()`: the tray opened.
    #[must_use]
    pub fn read_all(&self) -> Self {
        let mut out = self.clone();
        out.tray.iter_mut().for_each(|n| n.read = true);
        out
    }

    /// `acted(id)`: one notice acted on: read, and its toast gone.
    #[must_use]
    pub fn acted(&self, id: i64) -> Self {
        let mut out = self.clone();
        out.tray.iter_mut().filter(|n| n.id == id).for_each(|n| n.read = true);
        out.toast = out.toast.filter(|t| t.id != id);
        out
    }

    /// `clear()`.
    #[must_use]
    pub fn clear(&self) -> Self {
        Self { tray: Vec::new(), ..self.dismiss() }
    }

    /// `looked(app)`: it came to the front, so the notices it answers by being looked at are read and their toast goes.
    #[must_use]
    pub fn looked(&self, app: &str) -> Self {
        let mut out = self.clone();
        out.tray.iter_mut().filter(|n| !n.read && answers(n, app)).for_each(|n| n.read = true);
        if self.toast.as_ref().is_some_and(|t| answers(t, app)) { out.dismiss() } else { out }
    }
}

/// `answers(n, app)`: whether `app` in front answers `n`.
#[must_use]
pub fn answers(n: &Notice, app: &str) -> bool {
    match n.kind {
        NoticeKind::NewPages => app == BuiltInApp::Browser.id(),
        NoticeKind::RunFinished | NoticeKind::RunFailed => app == BuiltInApp::Terminal.id(),
        NoticeKind::Waiting => app == BuiltInApp::Thoughts.id(),
        NoticeKind::AiIsIn => n.address.as_deref() == Some(app),
        NoticeKind::AppMade => match n.address.as_deref().map(world_address::parse) {
            Some(WorldAddress::App(slug)) => AppRef::Made(slug).key() == app,
            _ => false,
        },
        NoticeKind::AppFailed | NoticeKind::WindowClosed => false,
    }
}

fn app_page(slug: &str) -> String {
    WorldAddress::App(slug.to_string()).format()
}

/// `appMade(name, slug)`.
#[must_use]
pub fn app_made(name: &str, slug: &str) -> Notice {
    notice(NoticeKind::AppMade, "Ai made an app".to_string(), format!("\u{201c}{name}\u{201d}"), Some(app_page(slug)))
}

/// `runFinished(label, ms, pages, runAt, terminalInFront)`: none when the Terminal is in front and the run was short.
#[must_use]
pub fn run_finished(label: &str, ms: i64, pages: i32, run_at: i64, terminal_in_front: bool) -> Option<Notice> {
    if terminal_in_front && ms <= LONG_RUN_MS {
        return None;
    }
    let mut words = format!("{label} \u{b7} {}", seconds(ms));
    if pages > 0 {
        words.push_str(&if pages == 1 { " \u{b7} 1 page".to_string() } else { format!(" \u{b7} {pages} pages") });
    }
    let address = Some(WorldAddress::Run(run_at).format());
    Some(notice(NoticeKind::RunFinished, "Run finished".to_string(), words, address))
}

/// `runFailed(label, error, runAt)`: the error's first line.
#[must_use]
pub fn run_failed(label: &str, error: &str, run_at: i64) -> Notice {
    let first = kotlin::lines(error).first().map(|l| take(l, 160)).unwrap_or_default();
    let address = Some(WorldAddress::Run(run_at).format());
    notice(NoticeKind::RunFailed, "Run failed".to_string(), format!("{label}: {first}"), address)
}

/// `newPages(count, browserInFront, address)`.
#[must_use]
pub fn new_pages(count: i32, browser_in_front: bool, address: Option<&str>) -> Option<Notice> {
    if browser_in_front || count <= 0 {
        return None;
    }
    let address = Some(address.unwrap_or(HOME).to_string());
    Some(Notice { count, ..notice(NoticeKind::NewPages, pages(count), String::new(), address) })
}

/// `aiIsIn(app, title)`.
#[must_use]
pub fn ai_is_in(app: &str, title: &str) -> Notice {
    notice(NoticeKind::AiIsIn, format!("Ai is in the {title}"), String::new(), Some(app.to_string()))
}

/// `waiting()`.
#[must_use]
pub fn waiting() -> Notice {
    let thoughts = Some(BuiltInApp::Thoughts.id().to_string());
    notice(NoticeKind::Waiting, "Ai is waiting on you".to_string(), String::new(), thoughts)
}

/// `appFailed(name, slug, call, line)`.
#[must_use]
pub fn app_failed(name: &str, slug: &str, call: &str, line: Option<i32>) -> Notice {
    let at = line.map(|l| format!(" at line {l}")).unwrap_or_default();
    let words = format!("{name}: {call} failed{at}");
    notice(NoticeKind::AppFailed, "An app could not run".to_string(), words, Some(app_page(slug)))
}

/// `windowClosed(title)`.
#[must_use]
pub fn window_closed(title: &str) -> Notice {
    let words = format!("At most {MAX_WINDOWS} windows are open at once.");
    notice(NoticeKind::WindowClosed, format!("Closed {title} to make room"), words, None)
}

/// `seconds(ms)`: `1.2 s`, `412 ms`.
#[must_use]
pub fn seconds(ms: i64) -> String {
    if ms < 1_000 { format!("{ms} ms") } else { format!("{}.{} s", ms / 1000, (ms % 1000) / 100) }
}
