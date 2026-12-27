//! `core/ai/web/ReplyCache.kt`: what the rulings sources' week-long cache keeps and serves. A reply is kept only when it is
//! no error and, when the caller says how it reads one, only when it reads; a kept one is served while it is young and
//! still reads.
//!
//! Parity lane: `web-guard`.

use crate::ai::rules::yugipedia;

/// `ReplyCache.WEEK`, in milliseconds.
pub const WEEK: i64 = 7 * 24 * 60 * 60 * 1000;

/// `ReplyCache.SKEW`: how far ahead of the app's clock a disk's may stand.
const SKEW: i64 = 60 * 60 * 1000;

/// How a caller reads a reply: whether it could.
pub type Readable<'a> = &'a dyn Fn(&str) -> bool;

/// `ReplyCache.keep(body, readable)`: whether a reply just fetched is kept.
#[must_use]
pub fn keep(body: &str, readable: Option<Readable>) -> bool {
    !yugipedia::is_error(body) && readable.is_none_or(|r| r(body))
}

/// `ReplyCache.serve(body, age, readable)`: whether a kept reply `age` milliseconds old is served instead of asking again: never
/// one of a time still to come (B577).
#[must_use]
pub fn serve(body: &str, age: i64, readable: Option<Readable>) -> bool {
    (-SKEW..WEEK).contains(&age) && readable.is_none_or(|r| r(body))
}
