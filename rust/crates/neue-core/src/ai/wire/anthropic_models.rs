//! `core/ai/wire/AnthropicModels.kt`: what each Claude model accepts, read off its id
//! (`claude-<family>-<major>[-<minor>][-<date>]`), so a request never earns a 400 for a field the model does not take.
//!
//! The ids it names are Kotlin's own fixed list ([`DEFAULT`], the models with server-side fallbacks); every other id a
//! lane asks is made up.
//!
//! Parity lane: `ai-wire`.

use crate::kotlin;

/// `AnthropicModels.DEFAULT`.
pub const DEFAULT: &str = "claude-opus-5-5";

/// `AnthropicModels.FALLBACK_BETA`.
pub const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

const FALLBACKS: &[&str] = &["claude-fable-5-1", "claude-opus-5-5", "claude-opus-5", "claude-sonnet-5-5"];

/// `AnthropicModels.Id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id {
    /// `family`.
    pub family: String,
    /// `major`.
    pub major: i32,
    /// `minor`, 0 when unsaid.
    pub minor: i32,
}

/// A major version past an `Int`: Kotlin's `toInt()` throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooLarge;

/// Whether `s` is what `(?:-\d{8})?$` matches.
fn dated_end(s: &str) -> bool {
    s.is_empty() || (s.len() == 9 && s.starts_with('-') && s[1..].bytes().all(|b| b.is_ascii_digit()))
}

/// `^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?$` as Java matches it: the family, the major and the minor.
fn groups(model: &str) -> Option<(&str, &str, &str)> {
    let rest = model.strip_prefix("claude-")?;
    let family_len = rest.bytes().take_while(u8::is_ascii_lowercase).count();
    if family_len == 0 || rest.as_bytes().get(family_len) != Some(&b'-') {
        return None;
    }
    let (family, rest) = (&rest[..family_len], &rest[family_len + 1..]);
    // `\d+` is greedy, and a shorter run leaves a digit where only `-` or the end may stand.
    let major_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if major_len == 0 {
        return None;
    }
    let (major, after) = rest.split_at(major_len);
    if let Some(minor_run) = after.strip_prefix('-') {
        let digits = minor_run.bytes().take_while(u8::is_ascii_digit).count();
        for n in [2, 1] {
            if digits >= n && dated_end(&minor_run[n..]) {
                return Some((family, major, &minor_run[..n]));
            }
        }
    }
    dated_end(after).then_some((family, major, ""))
}

/// `AnthropicModels.parse(model)`: none when the id is not one; an error where Kotlin's `toInt()` throws.
///
/// Java's `$` also matches before a final line terminator, and of those only U+0085 survives Kotlin's `trim`.
///
/// # Errors
///
/// The major version does not fit an `Int`.
pub fn parse(model: &str) -> Result<Option<Id>, TooLarge> {
    let trimmed = kotlin::trim(model);
    let trimmed = trimmed.strip_suffix('\u{85}').unwrap_or(trimmed);
    let Some((family, major, minor)) = groups(trimmed) else { return Ok(None) };
    let major = kotlin::to_int_or_null(major).ok_or(TooLarge)?;
    Ok(Some(Id { family: family.to_string(), major, minor: kotlin::to_int_or_null(minor).unwrap_or(0) }))
}

fn at_least(id: &Id, major: i32, minor: i32) -> bool {
    id.major > major || (id.major == major && id.minor >= minor)
}

/// `AnthropicModels.adaptive(model)`: sends adaptive thinking; an unknown id is assumed current.
///
/// # Errors
///
/// As [`parse`].
pub fn adaptive(model: &str) -> Result<bool, TooLarge> {
    let Some(id) = parse(model)? else { return Ok(true) };
    if id.family == "haiku" {
        return Ok(false);
    }
    Ok(at_least(&id, 4, 6))
}

/// `AnthropicModels.effort(model, wanted)`: the effort to send, clamped to what the model takes; none sends none.
///
/// # Errors
///
/// As [`parse`].
pub fn effort(model: &str, wanted: &str) -> Result<Option<String>, TooLarge> {
    if kotlin::is_blank(wanted) {
        return Ok(None);
    }
    let id = parse(model)?;
    if id.as_ref().is_some_and(|id| id.family == "haiku" || !at_least(id, 4, 6)) {
        return Ok(None);
    }
    if wanted == "xhigh" && id.as_ref().is_some_and(|id| !at_least(id, 4, 7)) {
        return Ok(Some("high".to_string()));
    }
    Ok(Some(wanted.to_string()))
}

/// `AnthropicModels.fallbacks(model)`: the models Anthropic lists with server-side refusal fallbacks.
#[must_use]
pub fn fallbacks(model: &str) -> bool {
    FALLBACKS.contains(&kotlin::trim(model))
}

/// `AnthropicModels.status(status, type)`: what went wrong in the middle of an answer, which began with a 200, by the status
/// its kind would have had at the start.
#[must_use]
pub fn status(status: u16, kind: &str) -> u16 {
    if !(200..300).contains(&status) {
        return status;
    }
    match kind {
        "overloaded_error" => 529,
        "api_error" => 500,
        "timeout_error" => 504,
        "rate_limit_error" => 429,
        "invalid_request_error" => 400,
        "authentication_error" => 401,
        "billing_error" => 402,
        "permission_error" => 403,
        "not_found_error" => 404,
        "request_too_large" => 413,
        _ => status,
    }
}

/// `AnthropicModels.maxTokens(model)`: room for an answer.
///
/// # Errors
///
/// As [`parse`].
pub fn max_tokens(model: &str) -> Result<i64, TooLarge> {
    Ok(if parse(model)?.is_some_and(|id| id.family == "haiku") { 16_000 } else { 32_000 })
}
