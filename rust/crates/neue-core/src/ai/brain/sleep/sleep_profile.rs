//! `core/ai/brain/sleep/SleepProfile.kt`: Sleep with Ai's own profile, the person's alone: how long it may run, what it may
//! spend, on which connection and how hard it thinks. The stored class and its `sanitised` are the settings' own
//! ([`crate::stored`]); here is what it allows and how it reads.
//!
//! Parity lane: `ai-sleep`.

use crate::kotlin;
use crate::stored::generated::SleepProfile;

/// `SleepProfile.MAX_MINUTES`.
pub const MAX_MINUTES: i32 = 240;
/// `SleepProfile.EFFORTS`.
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// `capReached(spent)`: the dollars spent reach the cap.
#[must_use]
pub fn cap_reached(profile: &SleepProfile, spent: f64) -> bool {
    profile.dollars > 0.0 && spent >= profile.dollars
}

/// `words(connectionName)`: for the brain's dialog and Settings.
#[must_use]
pub fn words(profile: &SleepProfile, connection_name: &str) -> String {
    let parts: Vec<&str> = [("merges", profile.merges), ("distils", profile.distils)]
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(w, _)| w)
        .collect();
    let cap = if profile.dollars > 0.0 {
        let cents = kotlin::round_to_long((profile.dollars * 100.0).round_ties_even());
        format!(", at most ${}.{:02}", cents / 100, cents % 100)
    } else {
        String::new()
    };
    let on = if kotlin::is_blank(&profile.connection) {
        "the panel's connection".to_string()
    } else if kotlin::is_blank(connection_name) {
        format!("connection '{}'", profile.connection)
    } else {
        connection_name.to_string()
    };
    format!("{} min{cap} · {} · on {on}, thinking {}", profile.minutes, parts.join(" and "), profile.effort)
}

/// `SleepProfile.refusal(profile, priced)`: a cap needs a price; none when it may start.
#[must_use]
pub fn refusal(profile: &SleepProfile, priced: bool) -> Option<&'static str> {
    (profile.dollars > 0.0 && !priced).then_some(
        "Sleep's spending cap needs a model the price list knows: lift the cap or choose a priced connection in \
         Settings › Assistant › Runs & usage › Sleep.",
    )
}
