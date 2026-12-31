//! `core/ai/crew/CrewFailure.kt`: how a task's failure is worded when its backend said why in a typed way.
//!
//! Parity lane: `crew-words`.

use crate::ai::wire::provider_trouble;

/// `CrewFailure.KEY`.
pub const KEY: &str = "The connection refused its key: ";
/// `CrewFailure.BUSY`.
pub const BUSY: &str = "The connection stayed busy: ";
/// The account has nothing left (LATER 46): Rust's own, beside Kotlin's two.
const SPENT: &str = "The connection has no credit left: ";

/// `CrewFailure.word(message, auth, retryable)`: the typed reason in front, once.
#[must_use]
pub fn word(message: &str, auth: bool, retryable: bool) -> String {
    if auth && !key_refused(message) {
        format!("{KEY}{message}")
    } else if !auth && provider_trouble::says_no_credit(message) {
        if no_credit(message) { message.to_string() } else { format!("{SPENT}{message}") }
    } else if retryable && !auth && !busy(message) {
        format!("{BUSY}{message}")
    } else {
        message.to_string()
    }
}

/// `CrewFailure.keyRefused(why)`.
#[must_use]
pub fn key_refused(why: &str) -> bool {
    why.starts_with(KEY)
}

/// `CrewFailure.busy(why)`.
#[must_use]
pub fn busy(why: &str) -> bool {
    why.starts_with(BUSY)
}

/// Whether the account has nothing left: asked again later it is as empty, and another account can go on.
#[must_use]
pub fn no_credit(why: &str) -> bool {
    why.starts_with(SPENT)
}
