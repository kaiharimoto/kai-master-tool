//! `core/world/desk/AvatarStatus.kt`: what the avatar says it is doing, in a few words with a face and a sign, and where
//! the plate that says it stands.
//!
//! Parity lane: `world-status`.

use std::sync::LazyLock;

use crate::ai::avatar::Expression;
use crate::ai::{double_to_long, take, text_of, units};
use crate::json::Object;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::layout::narrow;

use super::app_ref::{AppRef, BuiltInApp};
use super::avatar_pilot::{self, AiDoes};
use super::geometry::{DeskPoint, DeskRect, at_least, at_most};
use super::tab_titles::{self, FLOOR};

/// `AvatarSign`: the small ink sign beside the avatar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarSign {
    /// A pen.
    Write,
    /// Play.
    Run,
    /// An open book.
    Read,
    /// A globe.
    Browse,
    /// A page.
    Show,
    /// The launcher's squares.
    App,
    /// A pointer pressing.
    Press,
    /// Three squares.
    Think,
    /// A speech bubble.
    Say,
    /// A question.
    Ask,
    /// A tick.
    Done,
    /// A cross.
    Failed,
}

/// `AiNow`: what Ai is up to apart from its avatar's place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AiNow {
    /// A turn is under way.
    pub running: bool,
    /// The tool running now.
    pub tool: Option<String>,
    /// A question or a confirmation waits on the person.
    pub asking: bool,
    /// Its reply is arriving.
    pub answering: bool,
}

/// `AvatarStatus.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Reasoning between tools.
    Thinking,
    /// Its reply streaming.
    Answering,
    /// Typing a file.
    Writing,
    /// Making an app.
    Making,
    /// A run or an instrument.
    Running,
    /// Reading a file, a card's text, a ruling.
    Reading,
    /// On the web, or reading a page.
    Browsing,
    /// A page opened for the person.
    Showing,
    /// Opening one of its apps.
    Opening,
    /// Pressing a widget of its app.
    Trying,
    /// Any other tool.
    Working,
    /// A question waits on the person.
    Waiting,
    /// A run that needs the person first.
    Blocked,
    /// A run finished well.
    Succeeded,
    /// A run failed.
    Failed,
    /// The turn ended.
    Done,
}

impl Kind {
    /// `expression`: its face.
    #[must_use]
    pub fn expression(self) -> Expression {
        match self {
            Self::Thinking => Expression::Thinking,
            Self::Answering => Expression::Speaking,
            Self::Writing | Self::Making | Self::Opening | Self::Working => Expression::Working,
            Self::Running | Self::Trying => Expression::Listening,
            Self::Reading | Self::Browsing => Expression::Reading,
            Self::Showing => Expression::Found,
            Self::Waiting | Self::Blocked => Expression::Waiting,
            Self::Succeeded | Self::Done => Expression::Done,
            Self::Failed => Expression::Oops,
        }
    }

    /// `sign`.
    #[must_use]
    pub fn sign(self) -> AvatarSign {
        match self {
            Self::Thinking | Self::Working => AvatarSign::Think,
            Self::Answering => AvatarSign::Say,
            Self::Writing => AvatarSign::Write,
            Self::Making | Self::Opening => AvatarSign::App,
            Self::Running => AvatarSign::Run,
            Self::Reading => AvatarSign::Read,
            Self::Browsing => AvatarSign::Browse,
            Self::Showing => AvatarSign::Show,
            Self::Trying => AvatarSign::Press,
            Self::Waiting | Self::Blocked => AvatarSign::Ask,
            Self::Succeeded | Self::Done => AvatarSign::Done,
            Self::Failed => AvatarSign::Failed,
        }
    }
}

/// `AvatarStatus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarStatus {
    /// The activity.
    pub kind: Kind,
    /// "Writing".
    pub verb: String,
    /// What.
    pub subject: Option<String>,
    /// It is a file's own name.
    pub named: bool,
}

/// `AvatarStatus.Words`: the verb, then the subject shortened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// The verb.
    pub verb: String,
    /// The subject, none for none.
    pub subject: Option<String>,
    /// The subject is a file's own name.
    pub named: bool,
}

impl Words {
    /// `text`.
    #[must_use]
    pub fn text(&self) -> String {
        said(&self.verb, self.subject.as_deref())
    }
}

/// `AvatarStatus.Plate`: how the status stands beside the avatar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plate {
    /// Nothing.
    None,
    /// The sign alone.
    Sign,
    /// The sign and its words.
    Full,
}

/// `AvatarStatus.Spot`: where the plate stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Its left edge.
    pub x: f64,
    /// Its top.
    pub y: f64,
    /// It is on the avatar's right.
    pub right: bool,
}

/// `AvatarStatus.CAPTION_DESK`.
pub const CAPTION_DESK: usize = 34;
/// `AvatarStatus.CAPTION_PHONE`.
pub const CAPTION_PHONE: usize = 26;
/// `AvatarStatus.SUCCEEDED_MS`.
pub const SUCCEEDED_MS: i64 = 2_500;
/// `AvatarStatus.FAILED_MS`.
pub const FAILED_MS: i64 = 8_000;
/// `AvatarStatus.BREATH_MS`.
pub const BREATH_MS: i64 = 2_400;
/// `AvatarStatus.GAP`.
pub const GAP: f64 = 6.0;
/// `AvatarStatus.MARGIN`.
pub const MARGIN: f64 = 4.0;
/// `AvatarStatus.OPENINGS_TRIALS`.
pub const OPENINGS_TRIALS: i64 = 50_000;
/// `PYTHON_OFF`: the run waits on the person, not on Ai.
const PYTHON_OFF: &str = "Python is off";

fn said(verb: &str, subject: Option<&str>) -> String {
    subject.map_or_else(|| verb.to_string(), |s| format!("{verb} {s}"))
}

fn status(kind: Kind, verb: &str, subject: Option<String>, named: bool) -> AvatarStatus {
    AvatarStatus { kind, verb: verb.to_string(), subject, named }
}

fn plain(kind: Kind, verb: &str) -> AvatarStatus {
    status(kind, verb, None, false)
}

/// `AvatarStatus.THINK`.
#[must_use]
pub fn think() -> AvatarStatus {
    plain(Kind::Thinking, "Thinking")
}

/// `AvatarStatus.ANSWER`.
#[must_use]
pub fn answer() -> AvatarStatus {
    plain(Kind::Answering, "Answering")
}

/// `AvatarStatus.WAITING`.
#[must_use]
pub fn waiting() -> AvatarStatus {
    plain(Kind::Waiting, avatar_pilot::WAITING)
}

/// `AvatarStatus.DONE`.
#[must_use]
pub fn done() -> AvatarStatus {
    plain(Kind::Done, "Done")
}

impl AvatarStatus {
    /// `text`: the words whole.
    #[must_use]
    pub fn text(&self) -> String {
        said(&self.verb, self.subject.as_deref())
    }

    /// `pulses`: it holds the waiting pose until the person answers.
    #[must_use]
    pub fn pulses(&self) -> bool {
        matches!(self.kind, Kind::Waiting | Kind::Blocked)
    }

    /// `speaksUp`: shown even while the person's hands are on the page.
    #[must_use]
    pub fn speaks_up(&self) -> bool {
        self.pulses() || matches!(self.kind, Kind::Failed | Kind::Succeeded | Kind::Done)
    }

    /// `words(max)`: in at most `max` characters, shortened by words.
    #[must_use]
    pub fn words(&self, max: usize) -> Words {
        let subject = self.subject.as_ref().map(|s| {
            let room = max.saturating_sub(kotlin::length(&self.verb) + 1).max(FLOOR);
            if kotlin::length(s) <= room {
                s.clone()
            } else if self.named {
                short_name(s, room)
            } else {
                tab_titles::short(s, room, &[])
            }
        });
        Words { verb: self.verb.clone(), named: self.named && subject.is_some(), subject }
    }
}

/// `of(does)`: what the avatar went to do; none for the walk home.
#[must_use]
pub fn of(does: &AiDoes) -> Option<AvatarStatus> {
    Some(match does {
        AiDoes::TurnStart => return None,
        AiDoes::Write(path) => status(Kind::Writing, "Writing", Some(file_name(path).to_string()), true),
        AiDoes::Run(label) => {
            let name = file_name(label);
            status(Kind::Running, "Running", Some(name.to_string()), looks_like_file(name))
        }
        AiDoes::Tool(name, detail) => {
            let what = detail.clone().unwrap_or_else(|| name.replace('_', " "));
            status(Kind::Running, "Running", Some(what), false)
        }
        AiDoes::Show(_, title) => {
            let title = title.as_deref().map(tab_titles::clean).filter(|t| !t.is_empty());
            status(Kind::Showing, "Showing", Some(title.unwrap_or_else(|| "a page".to_string())), false)
        }
        AiDoes::MakeApp(_, name) => status(Kind::Making, "Making", Some(name.clone()), false),
        AiDoes::OpenApp(_, name) => status(Kind::Opening, "Opening", Some(name.clone()), false),
        AiDoes::Press(_, name, _) => status(Kind::Trying, "Trying", Some(name.clone()), false),
        AiDoes::Read(app, what) => read(app, what),
        AiDoes::Question => waiting(),
        AiDoes::TurnEnd => done(),
    })
}

fn read(app: &AppRef, what: &str) -> AvatarStatus {
    let subject = match app {
        AppRef::BuiltIn(BuiltInApp::Browser) => return plain(Kind::Browsing, "Browsing"),
        // A built-in named by its own title is "the Library".
        AppRef::BuiltIn(kind) if kotlin::equals_ignore_case(what, kind.title()) => format!("the {}", kind.title()),
        _ => what.to_string(),
    };
    let named = looks_like_file(&subject);
    status(Kind::Reading, "Reading", Some(subject), named)
}

/// `ran(label, ok, error)`: a run's end: pleased, worried, or waiting on the person where Python is off.
#[must_use]
pub fn ran(label: &str, ok: bool, error: &str) -> AvatarStatus {
    let name = file_name(label);
    let ended = |kind, verb| status(kind, verb, Some(name.to_string()), looks_like_file(name));
    if ok {
        ended(Kind::Succeeded, "Ran")
    } else if kotlin::trim(error).starts_with(PYTHON_OFF) {
        plain(Kind::Blocked, "Needs Python allowed")
    } else {
        ended(Kind::Failed, "Failed")
    }
}

/// `tool.removePrefix("mcp__neue__")`.
fn own_name(tool: &str) -> &str {
    tool.strip_prefix("mcp__neue__").unwrap_or(tool)
}

/// `forTool(tool)`: any tool that is not the World's own, in a few words.
#[must_use]
pub fn for_tool(tool: &str) -> AvatarStatus {
    let (kind, verb, subject) = match own_name(tool) {
        "card_info" | "resolve_cards" => (Kind::Reading, "Reading", "cards"),
        "rulings" | "duel_ruling" => (Kind::Reading, "Reading", "rulings"),
        "banlist" => (Kind::Reading, "Reading", "the banlist"),
        "archetype_guide" => (Kind::Reading, "Reading", "an archetype guide"),
        "get_deck" | "get_web" | "get_siding" => (Kind::Reading, "Reading", "the deck"),
        "memory_read" | "recall" | "session_search" => (Kind::Reading, "Reading", "its notes"),
        "skill_view" => (Kind::Reading, "Reading", "a skill"),
        "search_cards" => (Kind::Reading, "Searching", "cards"),
        "web_search" => (Kind::Browsing, "Searching", "the web"),
        "web_fetch" => (Kind::Browsing, "Reading", "a web page"),
        "watch_video" => (Kind::Browsing, "Watching", "a video"),
        "ygopro_tournament_decks" | "ygopro_player" | "ygopro_deck" => (Kind::Browsing, "Reading", "decklists"),
        "calculate" | "hand_odds" => (Kind::Working, "Working out", "the odds"),
        _ => return plain(Kind::Working, "Working"),
    };
    status(kind, verb, Some(subject.to_string()), false)
}

/// `isWorldTool(tool)`.
#[must_use]
pub fn is_world_tool(tool: &str) -> bool {
    own_name(tool).starts_with("world_")
}

/// `resolve(doing, doingSince, outcome, outcomeAt, ai, now)`: what the avatar says now. A question waiting, a run's end
/// for its while, another tool, the reply, thinking, then what it went to do.
#[must_use]
pub fn resolve(
    doing: Option<(&AvatarStatus, i64)>,
    outcome: Option<(&AvatarStatus, i64)>,
    ai: &AiNow,
    now: i64,
) -> Option<AvatarStatus> {
    if ai.asking {
        return Some(waiting());
    }
    if let Some((ended, at)) = outcome.filter(|(o, at)| now.wrapping_sub(*at) < hold(o)) {
        // That Python has to be allowed is hidden by nothing for its while: Ai arriving where the run was refused took it away.
        let superseded = ended.kind != Kind::Blocked
            && doing.is_some_and(|(d, since)| since > at && !(d.kind == Kind::Done && ended.kind != Kind::Succeeded));
        if !superseded {
            return Some(ended.clone());
        }
    }
    if ai.running {
        match ai.tool.as_deref() {
            Some(tool) if !is_world_tool(tool) => return Some(for_tool(tool)),
            None if ai.answering => return Some(answer()),
            _ => {}
        }
    }
    // A question answered is no longer waited on.
    let d = doing.map(|(d, _)| d).filter(|d| d.kind != Kind::Waiting);
    if ai.running && ai.tool.is_none() && d.is_none_or(|d| d.kind != Kind::Done) {
        return Some(think());
    }
    d.cloned()
}

/// `hold(outcome)`: how long it is shown at the most.
#[must_use]
pub fn hold(outcome: &AvatarStatus) -> i64 {
    if outcome.kind == Kind::Succeeded { SUCCEEDED_MS } else { FAILED_MS }
}

/// `expires(outcome, outcomeAt)`.
#[must_use]
pub fn expires(outcome: Option<&AvatarStatus>, outcome_at: i64) -> Option<i64> {
    outcome.map(|o| outcome_at.wrapping_add(hold(o)))
}

/// Where the avatar and the person stand, for [`plate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Standing {
    /// The avatar is shown.
    pub avatar_on: bool,
    /// It is asleep.
    pub asleep: bool,
    /// It is at home.
    pub at_home: bool,
    /// The windows it is not in step back.
    pub recede: bool,
    /// The person's own hands are on the page this turn.
    pub person_took_over: bool,
}

/// `plate(status, …)`: how the plate stands.
#[must_use]
pub fn plate(status: Option<&AvatarStatus>, at: Standing) -> Plate {
    match status {
        Some(s) if at.avatar_on && !at.asleep && !at.at_home => {
            if !s.speaks_up() && at.recede && at.person_took_over {
                Plate::Sign
            } else {
                Plate::Full
            }
        }
        _ => Plate::None,
    }
}

/// `place(at, size, w, h, bounds)`: on the avatar's right, on its left when the right would pass the edge, and held
/// inside either way.
#[must_use]
pub fn place(at: DeskPoint, size: f64, w: f64, h: f64, bounds: Option<&DeskRect>) -> Spot {
    let half = size / 2.0;
    let right_x = at.x + half + GAP;
    let left_x = at.x - half - GAP - w;
    let y0 = at.y - h / 2.0;
    let Some(b) = bounds else { return Spot { x: right_x, y: y0, right: true } };
    let fits_right = right_x + w <= b.right() - MARGIN;
    let fits_left = left_x >= b.x + MARGIN;
    let right = fits_right || (!fits_left && b.right() - (at.x + half) >= (at.x - half) - b.x);
    let held = |v: f64, near: f64, far: f64| at_most(at_least(v, near), far.max(near));
    let x = held(if right { right_x } else { left_x }, b.x + MARGIN, b.right() - MARGIN - w);
    Spot { x, y: held(y0, b.y + MARGIN, b.bottom() - MARGIN - h), right }
}

/// `onPage(at, bounds, size)`: whether the avatar stands on the page, half over its edge included.
#[must_use]
pub fn on_page(at: DeskPoint, bounds: Option<&DeskRect>, size: f64) -> bool {
    let s = size / 2.0;
    bounds.is_none_or(|b| at.x >= b.x - s && at.x <= b.right() + s && at.y >= b.y - s && at.y <= b.bottom() + s)
}

/// `breath(ms)`: the waiting pulse, 0 drawn in and 1 breathed out.
#[must_use]
pub fn breath(ms: i64) -> f32 {
    let t = crate::ai::long_to_double(ms.rem_euclid(BREATH_MS)) / crate::ai::long_to_double(BREATH_MS);
    narrow((1.0 - (2.0 * std::f64::consts::PI * t).cos()) / 2.0)
}

/// `instrument(name, args)`: an instrument's few words.
#[must_use]
pub fn instrument(name: &str, args: Option<&Object>) -> String {
    let n = kotlin::lowercase(kotlin::trim(name)).replace('-', "_");
    if n != "openings" {
        return n.replace('_', " ");
    }
    let given = args
        .and_then(|a| a.get("trials"))
        .and_then(|e| e.long_or_null().or_else(|| e.content().and_then(kotlin::to_double_or_null).map(double_to_long)));
    let trials = given.unwrap_or(OPENINGS_TRIALS);
    if trials > 0 { format!("{} hands", grouped(trials)) } else { "the opening odds".to_string() }
}

/// `grouped(n)`: 50000 is "50,000".
#[must_use]
pub fn grouped(n: i64) -> String {
    let digits = n.wrapping_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

/// `looksLikeFile(s)`: one token with an extension.
#[must_use]
pub fn looks_like_file(s: &str) -> bool {
    let Some((stem, ending)) = s.rsplit_once('.') else { return false };
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-');
    !stem.is_empty()
        && stem.bytes().all(plain)
        && (1..=5).contains(&ending.len())
        && ending.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `shortName(name, room)`: the first parts and the last kept, the middle given as `…`, the extension always.
#[must_use]
pub fn short_name(name: &str, room: usize) -> String {
    static PARTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\-_. ]+", false));
    let r = room.max(FLOOR);
    let all = units(name);
    if all.len() <= r {
        return name.to_string();
    }
    let dot = all.iter().rposition(|u| *u == u16::from(b'.')).filter(|d| *d > 0);
    let dot = dot.filter(|d| (1..=5).contains(&(all.len() - d - 1))).unwrap_or(all.len());
    let (stem, ext) = (text_of(&all[..dot]), text_of(&all[dot..]));
    let parts: Vec<(usize, usize)> = PARTS.find_all(&stem).iter().map(|f| f.units(&stem)).collect();
    if let Some((last, before)) = parts.split_last()
        && !before.is_empty()
    {
        let tail = text_of(&all[last.0 - 1..]);
        for (_, end) in before.iter().rev().skip(1) {
            let candidate = format!("{}\u{2026}{tail}", text_of(&all[..=*end]));
            if kotlin::length(&candidate) <= r {
                return candidate;
            }
        }
    }
    let keep = r.saturating_sub(1 + (all.len() - dot)).max(FLOOR - 1).min(dot);
    format!("{}\u{2026}{ext}", take(&stem, keep))
}
