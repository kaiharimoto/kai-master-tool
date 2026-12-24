//! `core/operator/OperatorCodes.kt`: a refusal's code, said in front of its words. Codes are added, never renamed.
//!
//! Parity lane: `operator-lock`.

/// `LOCK`: the target lock, a message of Ai's that holds.
pub const LOCK: &str = "refused_lock";
/// `LAW`: a law of the operator's.
pub const LAW: &str = "refused_law";
/// `GOVERNOR`: the channel's governor.
pub const GOVERNOR: &str = "refused_governor";
/// `BUSY`: one speaker at a time.
pub const BUSY: &str = "busy";
/// `ALL`.
pub const ALL: &[&str] = &[LOCK, LAW, GOVERNOR, BUSY];

/// `say(code, words)`: `words` with `code` in front. Kotlin refuses a code that is not one of [`ALL`]; every caller here names
/// one of them.
#[must_use]
pub fn say(code: &str, words: &str) -> String {
    debug_assert!(ALL.contains(&code), "No operator code {code}");
    format!("[{code}] {words}")
}

/// `of(text)`: the code a refusal said in front of its words, or nothing when it said none.
#[must_use]
pub fn of(text: &str) -> &str {
    let code = text.strip_prefix('[').and_then(|rest| rest.split_once(']')).map_or("", |(code, _)| code);
    if ALL.contains(&code) { code } else { "" }
}
