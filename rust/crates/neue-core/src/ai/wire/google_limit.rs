//! Google's free limit, met by everybody on the free way in their first weeks, in a sentence (B1839). What Google answers is nine
//! lines of metrics, which stays in the run's trace.
//!
//! Rust's own.

use crate::kotlin;

/// What is said of `message`, a failed answer of Google's own models (`provider`); none where it is not the free limit.
#[must_use]
pub fn said(message: &str, provider: &str) -> Option<String> {
    let low = kotlin::lowercase(message);
    if provider != "gemini" || !low.starts_with("http 429") || !(low.contains("free_tier") || low.contains("freetier"))
    {
        return None;
    }
    Some(
        match (low.contains("perday"), low.contains("perminute")) {
            (true, false) => "Google's free limit for today is reached. Ask again tomorrow, or choose another model.",
            (false, true) => "Google's free limit for this minute is reached. Ask again in a minute, or choose another model.",
            _ => {
                "Google's free limit is reached, for this minute or for today. Ask again in a minute; if it says the same, \
                 tomorrow. Or choose another model."
            }
        }
        .to_string(),
    )
}
