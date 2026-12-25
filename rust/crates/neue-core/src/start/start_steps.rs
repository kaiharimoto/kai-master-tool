//! `core/start/StartSteps.kt`: the steps offered as the app opens, everything to someone new and only what arrived since to
//! someone updating, and never one already done or skipped.
//!
//! Parity lane: `start-steps`.

use std::cmp::Ordering;

use crate::kotlin;
use crate::stored::generated::StartPrefs;
use crate::update::AppVersion;

/// A step of the setup, in the order they are offered (`StartStep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartStep {
    /// The look and the foil.
    Look,
    /// What is played: TCG, OCG or Genesys.
    Play,
    /// A deck file to begin with.
    Decks,
    /// Sync across devices.
    Sync,
    /// The assistant.
    Ai,
    /// Every card's full-size picture.
    Art,
    /// Duel by keys and voice.
    Voice,
    /// Ai World, and whether Python may run there.
    World,
    /// The camera and microphone a take is recorded with.
    Record,
    /// The Lounge's passcode.
    Lounge,
    /// Seminars and the speech model they need.
    Seminar,
}

impl StartStep {
    /// Every step, in order (`StartStep.entries`).
    pub const ENTRIES: [StartStep; 11] = [
        Self::Look,
        Self::Play,
        Self::Decks,
        Self::Sync,
        Self::Ai,
        Self::Art,
        Self::Voice,
        Self::World,
        Self::Record,
        Self::Lounge,
        Self::Seminar,
    ];

    /// The step's id, as it is kept in `StartPrefs.done`.
    #[must_use]
    pub fn id(self) -> &'static str {
        self.row().0
    }

    /// The desktop release it arrived in.
    #[must_use]
    pub fn desk(self) -> &'static str {
        self.row().1
    }

    /// The APK release it arrived in.
    #[must_use]
    pub fn apk(self) -> &'static str {
        self.row().2
    }

    /// Whether it is offered to a new person only: someone updating has already made these choices.
    #[must_use]
    pub fn new_only(self) -> bool {
        matches!(self, Self::Look | Self::Decks)
    }

    fn row(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Look => ("look", "1.0.0", "1.3.0"),
            Self::Play => ("play", "1.1.8", "1.3.86"),
            Self::Decks => ("decks", "1.0.0", "1.3.0"),
            Self::Sync => ("sync", "1.0.68", "1.3.45"),
            Self::Ai => ("ai", "1.0.43", "1.3.20"),
            Self::Art => ("art", "1.0.10", "1.3.0"),
            Self::Voice => ("voice", "1.0.87", "1.3.64"),
            Self::World => ("world", "1.0.97", "1.3.75"),
            Self::Record => ("record", "1.1.13", "1.4.76"),
            Self::Lounge => ("lounge", "1.1.45", "1.4.23"),
            Self::Seminar => ("seminar", "1.2.14", "1.4.91"),
        }
    }

    /// `StartStep.of`: the step of this id.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ENTRIES.into_iter().find(|step| step.id() == id)
    }
}

/// What is set up on this device already, so a step that is done is never offered (`StartState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "Kotlin's own fields, one a step")]
pub struct StartState {
    /// There are decks here.
    pub has_decks: bool,
    /// Sync is on.
    pub sync_on: bool,
    /// The assistant is not turned off.
    pub ai_enabled: bool,
    /// The assistant has a connection.
    pub ai_connected: bool,
    /// Every card's picture is here, or the download is turned off.
    pub art_settled: bool,
    /// Speaking commands needs nothing more here.
    pub voice_ready: bool,
    /// Ai World needs nothing more here.
    pub world_ready: bool,
    /// What the deck is checked against was chosen already.
    pub rules_chosen: bool,
    /// Recording needs nothing more here.
    pub record_ready: bool,
    /// The Lounge needs nothing more here.
    pub lounge_ready: bool,
    /// Seminars need nothing more here.
    pub seminar_ready: bool,
}

impl Default for StartState {
    /// Kotlin's defaults, with nothing set up where Kotlin has none: a device is ready for what it was not asked about.
    fn default() -> Self {
        Self {
            has_decks: false,
            sync_on: false,
            ai_enabled: false,
            ai_connected: false,
            art_settled: false,
            voice_ready: true,
            world_ready: true,
            rules_chosen: false,
            record_ready: true,
            lounge_ready: true,
            seminar_ready: true,
        }
    }
}

/// `StartSteps.pending`: the steps to offer now.
///
/// `current` is this build's version on its track (`android` says which). A new install, nothing seen and no decks, gets
/// everything that is not done; an update gets what arrived after `prefs.seen`, everything when that is empty. Opening the
/// same version again offers nothing.
#[must_use]
pub fn pending(current: &str, prefs: &StartPrefs, state: &StartState, android: bool) -> Vec<StartStep> {
    pending_in(current, prefs, state, |step| Some(if android { step.apk() } else { step.desk() }))
}

/// [`pending`] on a track of its own: `arrived` says which of its versions brought a step, and none for one it has not got
/// yet, which only somebody new is told of. The preview's versions are not Kotlin's, so its steps arrive in others.
#[must_use]
pub fn pending_in(
    current: &str,
    prefs: &StartPrefs,
    state: &StartState,
    arrived: impl Fn(StartStep) -> Option<&'static str>,
) -> Vec<StartStep> {
    let now = AppVersion::parse(current);
    let seen = AppVersion::parse(&prefs.seen);
    let never_seen = kotlin::is_blank(&prefs.seen);
    if !never_seen && seen.compare(&now) != Ordering::Less {
        return Vec::new();
    }
    let new = is_new(prefs, state);
    let mut steps = Vec::new();
    for step in StartStep::ENTRIES {
        let offered = match arrived(step) {
            None => new,
            Some(arrived) => {
                let arrived = AppVersion::parse(arrived);
                let since = never_seen || arrived.compare(&seen) == Ordering::Greater;
                new || (!step.new_only() && since && arrived.compare(&now) != Ordering::Greater)
            }
        };
        if offered && !prefs.done.iter().any(|done| done == step.id()) && !settled(step, state) {
            steps.push(step);
        }
    }
    steps
}

/// `StartSteps.seen`: what the version last seen becomes once `current` has opened: it only rises, so that an older version
/// opened over newer settings leaves the newer one's setup as it was (B110).
#[must_use]
pub fn seen(kept: &str, current: &str) -> String {
    let newer =
        !kotlin::is_blank(kept) && AppVersion::parse(kept).compare(&AppVersion::parse(current)) == Ordering::Greater;
    if newer { kept } else { current }.to_string()
}

/// `StartSteps.isNew`: whether this is a new install: no version ever opened here, and no decks.
#[must_use]
pub fn is_new(prefs: &StartPrefs, state: &StartState) -> bool {
    kotlin::is_blank(&prefs.seen) && !state.has_decks
}

fn settled(step: StartStep, s: &StartState) -> bool {
    match step {
        StartStep::Look => false,
        StartStep::Play => s.rules_chosen,
        StartStep::Decks => s.has_decks,
        StartStep::Sync => s.sync_on,
        StartStep::Ai => s.ai_connected || !s.ai_enabled,
        StartStep::Art => s.art_settled,
        StartStep::Voice => s.voice_ready,
        StartStep::World => s.world_ready || !s.ai_enabled,
        StartStep::Record => s.record_ready,
        StartStep::Lounge => s.lounge_ready,
        StartStep::Seminar => s.seminar_ready,
    }
}
