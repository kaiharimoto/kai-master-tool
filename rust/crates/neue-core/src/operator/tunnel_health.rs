//! `core/operator/TunnelHealth.kt`: which of the tunnel's connections are up, read off `cloudflared`'s own lines. A drop that
//! names no connection changes nothing.
//!
//! Parity lane: `operator-door`.

use std::collections::BTreeSet;

use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `REGISTERED`.
pub const REGISTERED: &str = "Registered tunnel connection";
/// `LOST`.
pub const LOST: &[&str] = &["Unregistered tunnel connection", "Connection terminated"];

/// `next(up, line)`: the connections up after a line; none when it says nothing about them.
#[must_use]
pub fn next(up: &BTreeSet<i32>, line: &str) -> Option<BTreeSet<i32>> {
    let index = Regex::new(r"connIndex=(\d+)", false).find(line).and_then(|m| kotlin::to_int_or_null(m.group(1)));
    let mut out = up.clone();
    if LOST.iter().any(|l| line.contains(l)) {
        out.remove(&index?);
    } else if line.contains(REGISTERED) {
        out.insert(index.unwrap_or(0));
    } else {
        return None;
    }
    Some(out)
}
