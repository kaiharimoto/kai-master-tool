//! `core/offline/Offline.kt`: what the card pool and the library of full-size pictures are said to be, how long the rest
//! takes, and whether this device is ready with no network.
//!
//! Parity lane: `offline-words`.

use crate::data::pool_sync::{PoolCheck, PoolProgress, disk, grouped};

/// How far the library of full-size pictures has got (`ArtCount`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ArtCount {
    /// Pictures here.
    pub have: i32,
    /// Cards there is no picture for: nothing more will come, so they count as settled.
    pub unavailable: i32,
    /// Cards in all.
    pub total: i32,
    /// What the pictures here come to.
    pub bytes: i64,
    /// Pictures arriving a second, lately; 0 when none are.
    pub per_second: f64,
}

/// `Int.toFloat()`: the nearest `Float`, ties to even, which is what `as` gives.
#[allow(clippy::as_conversions, clippy::cast_precision_loss, reason = "the JVM's i2f rounds the same way")]
fn to_float(n: i32) -> f32 {
    n as f32
}

/// `Float.toInt()`: towards nought, held to an `Int`, and nought for what is not a number.
#[allow(clippy::as_conversions, clippy::cast_possible_truncation, reason = "the JVM's f2i saturates the same way")]
fn to_int(x: f32) -> i32 {
    x as i32
}

/// `Double.toLong()`: towards nought, held to a `Long`, and nought for what is not a number.
#[allow(clippy::as_conversions, clippy::cast_possible_truncation, reason = "the JVM's d2l saturates the same way")]
fn to_long(x: f64) -> i64 {
    x as i64
}

/// `Long.toDouble()`.
#[allow(clippy::as_conversions, clippy::cast_precision_loss, reason = "the JVM's l2d rounds the same way")]
fn to_double(n: i64) -> f64 {
    n as f64
}

impl ArtCount {
    /// Cards with nothing more to fetch.
    #[must_use]
    pub fn settled(&self) -> i32 {
        self.have.wrapping_add(self.unavailable).clamp(0, self.total.max(0))
    }

    /// Cards still to fetch.
    #[must_use]
    pub fn remaining(&self) -> i32 {
        self.total.wrapping_sub(self.settled()).max(0)
    }

    /// Whether every card's picture is here, or known not to exist.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.total > 0 && self.remaining() == 0
    }

    /// 0 to 1.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if self.total <= 0 { 0.0 } else { to_float(self.settled()) / to_float(self.total) }
    }

    /// A whole percent that reads 100 only when it is: 14,589 of 14,590 is 99.
    #[must_use]
    pub fn percent(&self) -> i32 {
        if self.total <= 0 {
            0
        } else if self.complete() {
            100
        } else {
            let whole = i64::from(self.settled()) * 100 / i64::from(self.total);
            i32::try_from(whole).unwrap_or(99).min(99)
        }
    }
}

/// One piece of work in the background, as the bar and Settings read it out (`WorkReadout`).
#[derive(Debug, Clone, PartialEq)]
pub struct WorkReadout {
    /// What it is.
    pub label: &'static str,
    /// How far it has got, as it is written.
    pub figure: String,
    /// How far, 0 to 1.
    pub fraction: f32,
    /// The whole of it, in words.
    pub detail: String,
}

/// Whether this device can build decks with no network, and what is left if not (`Readiness`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    /// Whether it is ready.
    pub ready: bool,
    /// That, in words.
    pub words: String,
}

/// `Offline.poolLine`: the card pool's row in Settings. `clock` is when it was asked, written the device's way.
#[must_use]
pub fn pool_line(
    check: Option<&PoolCheck>,
    cards: i32,
    clock: Option<&str>,
    updating: Option<&PoolProgress>,
) -> String {
    if let Some(updating) = updating {
        return format!("Updating \u{b7} {}", updating.words());
    }
    let count = format!("{} cards", grouped(i64::from(cards)));
    let at = clock.map(|clock| format!(" \u{b7} checked {clock}")).unwrap_or_default();
    match check {
        None if cards == 0 => "No card pool yet".to_string(),
        None => format!("{count} \u{b7} not checked this session"),
        Some(PoolCheck::Current { .. }) => format!("Up to date \u{b7} {count}{at}"),
        Some(PoolCheck::Behind { remote, .. }) if cards == 0 => {
            format!("No card pool yet \u{b7} YGOPRODeck is at {remote}")
        }
        Some(PoolCheck::Behind { local: None, .. }) => format!("An update may be available \u{b7} {count}{at}"),
        Some(PoolCheck::Behind { local: Some(local), remote, .. }) => {
            format!("An update is available \u{b7} {remote}, this pool is {local}{at}")
        }
        Some(PoolCheck::Unreachable { .. }) => {
            format!("Couldn't reach YGOPRODeck \u{b7} {count} on this device{at}")
        }
    }
}

/// `Offline.artLine`: the picture library's row in Settings, `6,210 of 14,590 · 1.1 GB · about 12 min left`. `on` is the
/// person's own switch: turned off, or never agreed to, it is off and not paused, which is a download that goes on by itself.
#[must_use]
pub fn art_line(art: &ArtCount, enabled: bool, problem: Option<&str>, on: bool) -> String {
    let tail = if art.total == 0 {
        String::new()
    } else if art.complete() {
        " \u{b7} every card".to_string()
    } else if !on {
        " \u{b7} off".to_string()
    } else if !enabled {
        " \u{b7} paused".to_string()
    } else {
        let left = problem.map(str::to_string).or_else(|| eta(art.remaining(), art.per_second));
        left.map(|left| format!(" \u{b7} {left}")).unwrap_or_default()
    };
    format!(
        "{} of {} \u{b7} {}{tail}",
        grouped(i64::from(art.settled())),
        grouped(i64::from(art.total)),
        disk(art.bytes)
    )
}

/// `Offline.eta`: how long `remaining` takes at `per_second`, in words a person plans by; none when nothing arrives to
/// measure it by.
#[must_use]
pub fn eta(remaining: i32, per_second: f64) -> Option<String> {
    if remaining <= 0 || per_second <= 0.0 {
        return None;
    }
    let seconds = f64::from(remaining) / per_second;
    let minutes = to_long((seconds / 60.0).ceil());
    Some(if seconds < 60.0 {
        "under a minute left".to_string()
    } else if minutes < 90 {
        format!("about {minutes} min left")
    } else {
        let halves = to_long((to_double(minutes) / 30.0).round_ties_even());
        format!("about {}{} h left", halves / 2, if halves % 2 == 1 { "\u{bd}" } else { "" })
    })
}

/// `Offline.readiness`: ready with no network when the pool is known current and every card's picture is here or known not
/// to exist; what is left, otherwise.
#[must_use]
pub fn readiness(check: Option<&PoolCheck>, cards: i32, art: &ArtCount, art_enabled: bool) -> Readiness {
    let pool = matches!(check, Some(PoolCheck::Current { .. })) && cards > 0;
    if pool && art.complete() {
        return Readiness { ready: true, words: "Ready for offline".to_string() };
    }
    let mut missing: Vec<String> = Vec::new();
    match check {
        _ if cards == 0 => missing.push("download the card pool".to_string()),
        None | Some(PoolCheck::Unreachable { .. }) => missing.push("check the card pool".to_string()),
        Some(PoolCheck::Behind { .. }) => missing.push("update the card pool".to_string()),
        Some(PoolCheck::Current { .. }) => {}
    }
    if !art.complete() {
        missing.push(if art_enabled && art.remaining() > 0 {
            format!("wait for {} more pictures", grouped(i64::from(art.remaining())))
        } else {
            "download the art".to_string()
        });
    }
    Readiness { ready: false, words: format!("Not ready for offline yet: {}", missing.join(", then ")) }
}

/// `Offline.readout`: what the bar shows while something is fetched, the pool's update over the pictures', since the pool is
/// the one that changes what a search finds; none when nothing is.
#[must_use]
pub fn readout(
    pool: Option<&PoolProgress>,
    art: Option<&ArtCount>,
    art_running: bool,
    problem: Option<&str>,
) -> Option<WorkReadout> {
    if let Some(pool) = pool {
        let fraction = pool.fraction();
        return Some(WorkReadout {
            label: "Card pool",
            figure: format!("{}%", to_int(fraction * 100.0)),
            fraction,
            detail: format!("Updating the card pool: {}", pool.words()),
        });
    }
    let art = art.filter(|art| art_running && !art.complete() && art.total > 0)?;
    let tail = match problem {
        Some(problem) => format!(". {problem}"),
        None => eta(art.remaining(), art.per_second).map(|left| format!(", {left}")).unwrap_or_default(),
    };
    Some(WorkReadout {
        label: "Card art",
        figure: format!("{}%", art.percent()),
        fraction: art.fraction(),
        detail: format!(
            "Downloading every card's full-size picture for offline use: {} of {}{tail}",
            grouped(i64::from(art.settled())),
            grouped(i64::from(art.total))
        ),
    })
}
