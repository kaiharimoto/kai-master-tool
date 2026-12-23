//! `core/duel/net/HelloGate.kt`: wrong codes at a table on the local network. Each address has a few free, then waits, and
//! while it waits its code is not read.
//!
//! Parity lane: `duel-wire`.

use super::duel_host;
use super::duel_wire::{Hello, PROTO};
use crate::duel::lounge::lounge_auth::{CAP, Lockouts, MAX_WAIT_MS};

/// `FREE`: wrong codes an address makes for free.
pub const FREE: i32 = 4;
/// `FIRST_WAIT_MS`.
pub const FIRST_WAIT_MS: i64 = 60_000;

/// `HelloGate`.
#[derive(Debug, Clone)]
pub struct HelloGate {
    lockouts: Lockouts,
}

impl Default for HelloGate {
    fn default() -> Self {
        Self { lockouts: Lockouts::new(FREE, FIRST_WAIT_MS, MAX_WAIT_MS, CAP) }
    }
}

impl HelloGate {
    /// `judge(hello, secret, from, now)`: why a guest is turned away, or none when it may sit.
    pub fn judge(&mut self, hello: &Hello, secret: i32, from: &str, now: i64) -> Option<String> {
        let wait = self.lockouts.wait_ms(from, now);
        if wait > 0 {
            let seconds = wait.wrapping_add(999) / 1000;
            return Some(format!("Too many wrong codes from this device. Try again in {seconds} seconds."));
        }
        // An app of another version is told so before its code is read: that is not a guess.
        if hello.proto == PROTO {
            if hello.secret == secret {
                self.lockouts.passed(from);
            } else {
                self.lockouts.failed(from, now);
            }
        }
        duel_host::knows(hello, secret)
    }
}
