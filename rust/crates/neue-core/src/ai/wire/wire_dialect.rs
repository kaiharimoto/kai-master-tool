//! `core/ai/wire/WireDialect.kt`: which OpenAI-compatible provider an endpoint is, where it matters on the wire, read
//! from the endpoint's host, never from a model's name.
//!
//! Parity lane: `ai-wire`.

use crate::kotlin;

/// `WireDialect.DEEPSEEK`: each assistant turn's `reasoning_content` must be sent back with tools.
pub const DEEPSEEK: &str = "deepseek";
/// `WireDialect.GEMINI`: each function call's thought signature must be sent back on its call.
pub const GEMINI: &str = "gemini";
/// `WireDialect.XAI`: Grok.
pub const XAI: &str = "xai";

/// `WireDialect.of(baseUrl)`: the dialect of an endpoint, or "" for every other.
#[must_use]
pub fn of(base_url: &str) -> &'static str {
    let trimmed = kotlin::trim(base_url);
    let after = trimmed.find("://").map_or(trimmed, |at| &trimmed[at + 3..]);
    let host = after.split('/').next().unwrap_or_default();
    let host = kotlin::lowercase(host.split(':').next().unwrap_or_default());
    let on = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if on("deepseek.com") {
        DEEPSEEK
    } else if on("generativelanguage.googleapis.com") {
        GEMINI
    } else if on("x.ai") {
        XAI
    } else {
        ""
    }
}
