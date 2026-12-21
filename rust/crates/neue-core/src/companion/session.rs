//! `CompanionSession.kt`: a match as it is kept on this device, its round clock, both totals and their history, and the
//! notes. The clock never ticks in storage: pausing banks the time run, and starting records one instant.

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// The minus sign the clock and the changes are written with.
const MINUS: &str = "\u{2212}";

/// Both players' life points when a game begins.
pub const START_LIFE: i32 = 8000;

/// The rounds the Time dialog offers, in minutes.
pub const ROUNDS: [i32; 4] = [40, 45, 50, 60];

/// The longest a round may be, in minutes.
pub const MOST_MINUTES: i32 = 999;

/// `Json { encodeDefaults = true }` (`CompanionFile`): every property written, a null too, and a key this build does not
/// know refused.
pub const FILE: Config = Config { encode_defaults: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `RoundInstant`: the device's elapsed time, which includes sleep, and the wall clock, both in milliseconds. The wall
    /// clock is only the fallback after a reboot.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct RoundInstant {
        /// Milliseconds since the device started, sleep included.
        "elapsed" => pub elapsed: i64,
        /// Milliseconds since 1970.
        "wall" => pub wall: i64,
    }
}

kotlinx_class! {
    /// `RoundTimer`: how long the round is, what was added to it, the time already run, and when it was last started.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct RoundTimer {
        /// The round, in minutes.
        "minutes" => pub minutes: i32 = 50,
        /// Minutes added.
        "extension" => pub extension: i32 = 0,
        /// Milliseconds run before it was last started.
        "bankedMs" => pub banked_ms: i64 = 0,
        /// When it was last started; none while it is paused.
        "started" => pub started: Option<RoundInstant> = None,
    }
}

impl RoundTimer {
    /// A round of `minutes`, not begun. Kotlin throws for a round that is not 1 to 999 minutes.
    #[must_use]
    pub fn new(minutes: i32) -> Option<Self> {
        let timer = RoundTimer { minutes, extension: 0, banked_ms: 0, started: None };
        timer.holds().then_some(timer)
    }

    /// What Kotlin's `init` requires of it.
    fn holds(&self) -> bool {
        (1..=MOST_MINUTES).contains(&self.minutes) && self.extension >= 0 && self.banked_ms >= 0
    }

    /// `elapsedAt`: how long it has run, in milliseconds. After a reboot the elapsed clock begins again, and the wall
    /// clock says how long it was; time that went backwards is no time.
    #[must_use]
    pub fn elapsed_at(&self, now: RoundInstant) -> i64 {
        let Some(from) = self.started else { return self.banked_ms };
        let span = if now.elapsed >= from.elapsed {
            now.elapsed.wrapping_sub(from.elapsed)
        } else {
            now.wall.wrapping_sub(from.wall)
        };
        self.banked_ms.wrapping_add(span.max(0))
    }

    /// `secondsAt`: the seconds left, below zero once the round is over.
    #[must_use]
    pub fn seconds_at(&self, now: RoundInstant) -> i64 {
        (i64::from(self.minutes) + i64::from(self.extension)) * 60 - self.elapsed_at(now) / 1000
    }

    /// `toggle`: started, or paused with the time it ran banked.
    #[must_use]
    pub fn toggle(&self, now: RoundInstant) -> RoundTimer {
        if self.started.is_none() {
            RoundTimer { started: Some(now), ..*self }
        } else {
            RoundTimer { banked_ms: self.elapsed_at(now), started: None, ..*self }
        }
    }

    /// `reset`: the same round, not begun.
    #[must_use]
    pub fn reset(&self) -> RoundTimer {
        RoundTimer { minutes: self.minutes, extension: 0, banked_ms: 0, started: None }
    }

    /// The round a minute longer.
    #[must_use]
    pub fn longer(&self) -> RoundTimer {
        RoundTimer { extension: self.extension.saturating_add(1), ..*self }
    }

    /// One added minute taken back, never the round's own.
    #[must_use]
    pub fn shorter(&self) -> RoundTimer {
        RoundTimer { extension: (self.extension - 1).max(0), ..*self }
    }

    /// `running`.
    #[must_use]
    pub fn running(&self) -> bool {
        self.started.is_some()
    }

    /// `fresh`: not begun, nothing run and nothing added.
    #[must_use]
    pub fn fresh(&self) -> bool {
        self.started.is_none() && self.banked_ms == 0 && self.extension == 0
    }

    /// Milliseconds until the clock shows another second (`delay(1000L - timer.elapsedAt(now) % 1000L)`).
    #[must_use]
    pub fn next_second(&self, now: RoundInstant) -> i64 {
        1000 - self.elapsed_at(now) % 1000
    }
}

impl Default for RoundTimer {
    fn default() -> Self {
        RoundTimer { minutes: 50, extension: 0, banked_ms: 0, started: None }
    }
}

/// `roundTime`: `mm:ss`, with a minus sign once the round is over.
#[must_use]
pub fn round_time(seconds: i64) -> String {
    let total = seconds.unsigned_abs();
    let sign = if seconds < 0 { MINUS } else { "" };
    format!("{sign}{:02}:{:02}", total / 60, total % 60)
}

/// `Player`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Player {
    /// The person holding the phone.
    Me,
    /// The other player.
    Other,
}

impl Player {
    /// `entries`.
    pub const ENTRIES: [Player; 2] = [Player::Me, Player::Other];

    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Player::Me => "You",
            Player::Other => "Opponent",
        }
    }
}

/// `LifeChange`: what is done to a total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeChange {
    /// Taken off it, never below nothing.
    Subtract,
    /// Added to it.
    Add,
    /// Made it.
    Set,
    /// Halved, rounded down as the Duel table's `/2` rounds.
    Half,
}

impl LifeChange {
    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            LifeChange::Subtract => "Subtract",
            LifeChange::Add => "Add",
            LifeChange::Set => "Set",
            LifeChange::Half => "Half",
        }
    }

    /// `result`: the total after it. `amount` is never below nothing: Kotlin throws, and no control gives one.
    #[must_use]
    pub fn result(self, before: i32, amount: i32) -> i32 {
        match self {
            LifeChange::Subtract => before.saturating_sub(amount).max(0),
            LifeChange::Add => before.saturating_add(amount),
            LifeChange::Set => amount,
            LifeChange::Half => before / 2,
        }
    }
}

kotlinx_class! {
    /// `LifeTotals`: both totals, and which game of the match they are of.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct LifeTotals {
        /// Yours.
        "you" => pub you: i32 = START_LIFE,
        /// The other player's.
        "opponent" => pub opponent: i32 = START_LIFE,
        /// The game, from 1.
        "game" => pub game: i32 = 1,
    }
}

impl Default for LifeTotals {
    fn default() -> Self {
        LifeTotals { you: START_LIFE, opponent: START_LIFE, game: 1 }
    }
}

impl LifeTotals {
    /// `get`: a player's total.
    #[must_use]
    pub fn of(&self, player: Player) -> i32 {
        match player {
            Player::Me => self.you,
            Player::Other => self.opponent,
        }
    }

    /// What Kotlin's `init` requires of it.
    fn holds(&self) -> bool {
        self.you >= 0 && self.opponent >= 0 && self.game > 0
    }
}

kotlinx_class! {
    /// `LifeEntry`: the totals after a change, and what the round clock showed when it happened.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct LifeEntry {
        /// The totals after it.
        "totals" => pub totals: LifeTotals,
        /// The seconds the clock had left.
        "seconds" => pub seconds: i64,
    }
}

impl LifeEntry {
    /// `describe`: the change in words, from the totals before it.
    #[must_use]
    pub fn describe(&self, previous: &LifeTotals) -> String {
        if self.totals.game != previous.game {
            return format!("Game {} \u{b7} Both at {START_LIFE}", self.totals.game);
        }
        let who = if previous.you == self.totals.you { Player::Other } else { Player::Me };
        let (before, after) = (previous.of(who), self.totals.of(who));
        let change = after.wrapping_sub(before);
        let amount = if change < 0 { format!("{MINUS}{}", change.wrapping_neg()) } else { format!("+{change}") };
        format!("{}  {before}  {amount}  \u{2192}  {after}", who.label())
    }
}

kotlinx_class! {
    /// `CompanionSession`: the match kept on this device.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CompanionSession {
        /// The document's shape: only 1 is read.
        "version" => pub version: i32 = 1,
        /// The round clock.
        "timer" => pub timer: RoundTimer = RoundTimer::default(),
        /// Every change of the match, oldest first.
        "history" => pub history: Vec<LifeEntry> = Vec::new(),
        /// The notes.
        "notes" => pub notes: String = String::new(),
        /// The saved deck Cards shows, by its id and never its name; none follows the builder, unsaved changes included.
        "savedDeckId" => pub saved_deck_id: Option<String> = None,
        /// The companion's own look, by its stored word; none follows the app's.
        "look" => pub look: Option<String> = None,
    }
}

impl Default for CompanionSession {
    fn default() -> Self {
        CompanionSession {
            version: 1,
            timer: RoundTimer::default(),
            history: Vec::new(),
            notes: String::new(),
            saved_deck_id: None,
            look: None,
        }
    }
}

impl CompanionSession {
    /// `CompanionFile.read`'s reading of the stored document.
    ///
    /// # Errors
    ///
    /// The text is not a match this build reads: not JSON, a key it does not know, a value Kotlin's classes refuse, or a
    /// newer version. The file is then left as it is.
    pub fn read(text: &str) -> Result<Self, Failure> {
        let session: CompanionSession = kotlinx::decode(text, &FILE)?;
        // Kotlin's `init` blocks, which run as the document is read, then `require(it.version == 1)`.
        if !session.timer.holds() || !session.history.iter().all(|entry| entry.totals.holds()) {
            return Err(Failure::new("Failed requirement."));
        }
        if session.version != 1 {
            return Err(Failure::new(format!("a match of version {}", session.version)));
        }
        Ok(session)
    }

    /// `CompanionFile.write`'s text.
    ///
    /// # Errors
    ///
    /// Never: nothing in a match is a float.
    pub fn write(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &FILE)
    }

    /// `totals`: both totals now.
    #[must_use]
    pub fn totals(&self) -> LifeTotals {
        self.history.last().map(|entry| entry.totals).unwrap_or_default()
    }

    /// `description`: the change at `i`, in words.
    #[must_use]
    pub fn description(&self, i: usize) -> String {
        let before = i.checked_sub(1).and_then(|p| self.history.get(p)).map(|entry| entry.totals).unwrap_or_default();
        self.history.get(i).map(|entry| entry.describe(&before)).unwrap_or_default()
    }

    /// `change`: a player's total changed, with the clock's time beside it; one that changes nothing is no change.
    #[must_use]
    pub fn change(&self, player: Player, operation: LifeChange, amount: i32, now: RoundInstant) -> Self {
        let totals = self.totals();
        let life = operation.result(totals.of(player), amount);
        if life == totals.of(player) {
            return self.clone();
        }
        let next = match player {
            Player::Me => LifeTotals { you: life, ..totals },
            Player::Other => LifeTotals { opponent: life, ..totals },
        };
        self.with(next, now)
    }

    /// `nextGame`: both at 8000 again, the clock, the notes and the history kept.
    #[must_use]
    pub fn next_game(&self, now: RoundInstant) -> Self {
        let game = self.totals().game.saturating_add(1);
        self.with(LifeTotals { game, ..LifeTotals::default() }, now)
    }

    fn with(&self, totals: LifeTotals, now: RoundInstant) -> Self {
        let mut after = self.clone();
        after.history.push(LifeEntry { totals, seconds: self.timer.seconds_at(now) });
        after
    }

    /// `undo`: the last change taken back, a new game among them.
    #[must_use]
    pub fn undo(&self) -> Self {
        let mut after = self.clone();
        after.history.pop();
        after
    }

    /// `newMatch`: the clock reset to its round and the history cleared; the notes, the deck and the look kept.
    #[must_use]
    pub fn new_match(&self) -> Self {
        CompanionSession { timer: self.timer.reset(), history: Vec::new(), ..self.clone() }
    }
}

/// The digits a field takes: the text as typed when it is digits alone and at most `most` of them, else none, and the
/// field stays as it was (`it.length <= most && it.all { c -> c in '0'..'9' }`).
#[must_use]
pub fn digits(typed: &str, most: usize) -> Option<&str> {
    (typed.len() <= most && typed.bytes().all(|b| b.is_ascii_digit())).then_some(typed)
}

/// The whole number a field of digits holds: none for nothing, and for more than an `Int` holds (`toIntOrNull`).
#[must_use]
pub fn amount(digits: &str) -> Option<i32> {
    kotlin::to_int_or_null(digits)
}
