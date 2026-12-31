//! `core/duel/lounge/LoungeAuth.kt`: the Lounge's passcode, kept as PBKDF2-HMAC-SHA256 of it, salted, never as itself; and
//! the address that keeps guessing made to wait ([`Lockout`], [`Lockouts`]).
//!
//! Kotlin writes the two functions out by hand, because `:core` has no platform to borrow one from. These are the `hmac`
//! and `pbkdf2` crates', beside `sha2`: the lane holds the two to the same bytes, which also checks Kotlin's against
//! audited ones. Secrets are compared by `subtle`.
//!
//! Parity lane: `lounge-auth`.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::kotlin::java_hash_map::bucket;

/// `LoungeAuth.ITERATIONS`.
pub const ITERATIONS: u32 = 60_000;
/// `LoungeAuth.MIN_LENGTH`: the shortest passcode the Lounge takes.
pub const MIN_LENGTH: usize = 8;
/// `LoungeAuth.NOT_LET_IN`: the code a socket is closed with when its browser is not let in.
pub const NOT_LET_IN: u16 = 1008;
/// `LoungeAuth.ASKED_AGAIN`: what a page says as it asks for a passcode that was given before.
pub const ASKED_AGAIN: &str =
    "The host's computer asks for the passcode again. If it does not fit, ask the host for the new one.";
const PREFIX: &str = "pbkdf2-sha256";
/// `HASH_BYTES`: a hash as it is kept; a shorter one is damaged, and one of none would let every passcode in (B100).
const HASH_BYTES: usize = 32;
const MOST_ITERATIONS: u32 = 10_000_000;

/// Whether two secrets are the same, in a time that does not depend on where they differ.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.ct_eq(b).into()
}

/// `LoungeAuth.ASKS`: what a page adds to its socket's address when it asks for the passcode again by itself ([`asks_again`]).
pub const ASKS: &str = "asks";

/// `LoungeAuth.RELOAD`: what a page that does not, which is one of before, is told as it is turned away: all it can do is be
/// fetched anew.
pub const RELOAD: &str =
    "The host's computer does not know this page any more. Reload it, and type the passcode again.";

/// `LoungeAuth.asksAgain(close, status)`: whether a page whose socket closed with `close` gives the passcode again, as `/api/me`
/// answered `status`. Anything else is a line that dropped, and is tried again.
#[must_use]
pub fn asks_again(close: u16, status: u16) -> bool {
    close == NOT_LET_IN && status == 401
}

/// `LoungeAuth.hash(passcode, salt, iterations)`: `pbkdf2-sha256$<iterations>$<salt hex>$<hash hex>`.
#[must_use]
pub fn hash(passcode: &str, salt: &[u8], iterations: u32) -> String {
    let made = pbkdf2(passcode.as_bytes(), salt, iterations, HASH_BYTES);
    format!("{PREFIX}${iterations}${}${}", hex(salt), hex(&made))
}

/// `LoungeAuth.verify(passcode, stored)`: whether `passcode` is the one `stored` was made from. Nothing is the one for a `stored`
/// that is not as [`hash`] writes it, whole and in plain digits.
#[must_use]
pub fn verify(passcode: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    let [PREFIX, iterations, salt, want] = parts[..] else { return false };
    let plain = iterations.bytes().all(|b| b.is_ascii_digit());
    let iterations = iterations.parse::<u32>().ok().filter(|_| plain);
    let Some(iterations) = iterations.filter(|n| (1..=MOST_ITERATIONS).contains(n)) else { return false };
    let (Some(salt), Some(want)) = (unhex(salt), unhex(want)) else { return false };
    // Against a whole hash whatever is kept: one of another length, none among them, is never the same.
    same(&want, &pbkdf2(passcode.as_bytes(), &salt, iterations, HASH_BYTES))
}

/// `LoungeAuth.hmacSha256(key, message)`.
#[must_use]
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> Vec<u8> {
    // HMAC takes a key of any length, so this never refuses one.
    Hmac::<Sha256>::new_from_slice(key)
        .map(|mac| mac.chain_update(message).finalize().into_bytes().to_vec())
        .unwrap_or_default()
}

/// `LoungeAuth.pbkdf2(password, salt, iterations, length)`: RFC 8018's, with HMAC-SHA256.
#[must_use]
pub fn pbkdf2(password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Vec<u8> {
    let mut out = vec![0; length];
    pbkdf2::pbkdf2_hmac::<Sha256>(password, salt, iterations, &mut out);
    out
}

/// Bytes in lower case hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let digit = |n: u8| char::from_digit(n.into(), 16).unwrap_or('0');
    bytes.iter().flat_map(|b| [digit(b >> 4), digit(b & 0xf)]).collect()
}

/// `unhex(s)`: plain hex, two digits a byte; none for anything else.
pub(super) fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |unit: u8| char::from(unit).to_digit(16).and_then(|n| u8::try_from(n).ok());
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else { return None };
    pairs.iter().map(|[a, b]| Some(digit(*a)? << 4 | digit(*b)?)).collect()
}

/// `Lockout`: the wrong passcodes from one address, and until when it waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lockout {
    /// How many.
    pub failures: i32,
    /// When it may try again.
    pub until: i64,
}

/// `Lockout.FREE`: tries that cost nothing.
pub const FREE: i32 = 5;
/// `Lockout.FIRST_WAIT_MS`.
pub const FIRST_WAIT_MS: i64 = 30_000;
/// `Lockout.MAX_WAIT_MS`.
pub const MAX_WAIT_MS: i64 = 60 * 60_000;
/// `Lockouts.CAP`: the addresses kept at once.
pub const CAP: usize = 4096;

impl Lockout {
    /// `waiting(now)`.
    #[must_use]
    pub fn waiting(self, now: i64) -> bool {
        now < self.until
    }

    /// `failed(now, free, firstWaitMs, maxWaitMs)`: one more wrong try, its wait twice the last, up to the most.
    #[must_use]
    pub fn failed(self, now: i64, free: i32, first_wait_ms: i64, max_wait_ms: i64) -> Self {
        let failures = self.failures.wrapping_add(1);
        let wait = if failures <= free {
            0
        } else {
            let doubled = u32::try_from((failures - free - 1).min(12)).unwrap_or(0);
            max_wait_ms.min(first_wait_ms.wrapping_shl(doubled))
        };
        Self { failures, until: if wait > 0 { now.wrapping_add(wait) } else { 0 } }
    }
}

/// `Lockouts`: a [`Lockout`] for each address, kept to so many of them: past it, those no longer made to wait are let go
/// first, then those whose wait ends soonest.
///
/// Of two whose waits end at the same moment the one Java's hash table holds first goes, as in Kotlin: by its bucket, then
/// the older. Nothing here panics on addresses chosen to share a bucket, whose order Java itself changes past eight.
#[derive(Debug, Clone)]
pub struct Lockouts {
    free: i32,
    first_wait_ms: i64,
    max_wait_ms: i64,
    cap: usize,
    by: Vec<(String, Lockout)>,
    /// How many buckets Java's table has by now: it doubles past three quarters full and never shrinks.
    buckets: usize,
}

impl Default for Lockouts {
    fn default() -> Self {
        Self::new(FREE, FIRST_WAIT_MS, MAX_WAIT_MS, CAP)
    }
}

impl Lockouts {
    /// `Lockouts(free, firstWaitMs, maxWaitMs, cap)`.
    #[must_use]
    pub fn new(free: i32, first_wait_ms: i64, max_wait_ms: i64, cap: usize) -> Self {
        Self { free, first_wait_ms, max_wait_ms, cap, by: Vec::new(), buckets: 16 }
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.by.len()
    }

    /// `waitMs(address, now)`: how long it still waits; 0 when it may try.
    #[must_use]
    pub fn wait_ms(&self, address: &str, now: i64) -> i64 {
        self.by.iter().find(|(a, _)| a == address).map_or(0, |(_, l)| l.until.wrapping_sub(now).max(0))
    }

    /// `failed(address, now)`: a wrong try, and the lockout it leaves.
    pub fn failed(&mut self, address: &str, now: i64) -> Lockout {
        let at = self.by.iter().position(|(a, _)| a == address);
        let was = at.map_or_else(Lockout::default, |i| self.by[i].1);
        let next = was.failed(now, self.free, self.first_wait_ms, self.max_wait_ms);
        match at {
            Some(i) => self.by[i].1 = next,
            None => self.by.push((address.to_string(), next)),
        }
        if self.by.len() > self.buckets / 4 * 3 {
            self.buckets *= 2;
        }
        if self.by.len() > self.cap {
            self.trim(now);
        }
        next
    }

    /// `passed(address)`: a right one: it starts afresh.
    pub fn passed(&mut self, address: &str) {
        self.by.retain(|(a, _)| a != address);
    }

    fn trim(&mut self, now: i64) {
        self.by.retain(|(_, l)| l.waiting(now));
        let over = self.by.len().saturating_sub(self.cap);
        let place = |a: &String, l: &Lockout| (l.until, bucket(a.as_str(), self.buckets), a.clone());
        let mut soonest: Vec<(i64, usize, String)> = self.by.iter().map(|(a, l)| place(a, l)).collect();
        soonest.sort_by_key(|(until, at, _)| (*until, *at));
        soonest.truncate(over);
        self.by.retain(|(a, _)| !soonest.iter().any(|(_, _, gone)| gone == a));
    }
}
