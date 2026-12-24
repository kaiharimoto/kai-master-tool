//! `core/duel/lounge/LoungeGate.kt`: where a request at the Lounge's door came from ([`counted_as`]), who may try its
//! passcode now ([`PasscodeGate`]), and the sessions given ([`LoungeSessions`]).
//!
//! The tunnel runs beside the door and names its visitor in [`HEADER`], which anyone else could write too: so it is
//! believed only from a socket of this computer, and only when it is an IP address.
//!
//! Parity lane: `lounge-gate`.

use std::collections::VecDeque;

use super::lounge_auth::Lockouts;
use crate::kotlin;

/// `LoungeAddress.HEADER`.
pub const HEADER: &str = "CF-Connecting-IP";
/// `MAX_LITERAL`: the longest IPv6 address.
const MAX_LITERAL: usize = 45;

/// An IP address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ip {
    /// Four bytes.
    V4([u8; 4]),
    /// Sixteen.
    V6([u8; 16]),
}

impl Ip {
    /// The IPv4 address inside an IPv4-mapped IPv6 one.
    pub(crate) fn mapped(self) -> Self {
        match self {
            Self::V6([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, a, b, c, d]) => Self::V4([a, b, c, d]),
            other => other,
        }
    }

    /// `loopback(ip)`: this computer.
    #[must_use]
    pub fn loopback(self) -> bool {
        match self.mapped() {
            Self::V4([first, ..]) => first == 127,
            Self::V6(bytes) => u128::from_be_bytes(bytes) == 1,
        }
    }

    /// `key(ip, block)`: written one way only; with `block`, an IPv6 address as the /64 one household is given.
    #[must_use]
    pub fn key(self, block: bool) -> String {
        match self.mapped() {
            Self::V4(bytes) => bytes.map(|b| b.to_string()).join("."),
            Self::V6(bytes) => {
                let (pairs, _) = bytes.as_chunks::<2>();
                let words: Vec<String> = pairs.iter().map(|p| format!("{:x}", u16::from_be_bytes(*p))).collect();
                if block { format!("{}::/64", words[..4].join(":")) } else { words.join(":") }
            }
        }
    }
}

/// `LoungeAddress.of(socket, forwarded)`: the key a request is counted under.
#[must_use]
pub fn counted_as(socket: &str, forwarded: Option<&str>) -> String {
    let own = parse(socket);
    let visitor = forwarded.filter(|_| own.is_some_and(Ip::loopback)).and_then(parse);
    match (visitor, own) {
        (Some(visitor), _) => visitor.key(true),
        (None, Some(own)) => own.key(false),
        (None, None) => socket.to_string(),
    }
}

/// `LoungeAddress.parse(text)`: an IP address, its brackets and an IPv6 zone let go, or none.
#[must_use]
pub fn parse(text: &str) -> Option<Ip> {
    let t = kotlin::trim(text);
    let t = t.strip_prefix('[').and_then(|t| t.strip_suffix(']')).unwrap_or(t);
    let t = t.split('%').next().unwrap_or(t);
    if t.is_empty() || kotlin::length(t) > MAX_LITERAL {
        None
    } else if t.contains(':') {
        v6(t).map(Ip::V6)
    } else {
        v4(t).map(Ip::V4)
    }
}

fn v4(t: &str) -> Option<[u8; 4]> {
    let byte = |p: &str| {
        let digits = (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| p.parse().ok()).flatten()
    };
    t.split('.').map(byte).collect::<Option<Vec<u8>>>()?.try_into().ok()
}

fn v6(t: &str) -> Option<[u8; 16]> {
    let halves: Vec<&str> = t.split("::").collect();
    let all = match halves[..] {
        [whole] => words(whole, true)?,
        [head, tail] => {
            let (mut head, tail) = (words(head, false)?, words(tail, true)?);
            let missing = 8_usize.checked_sub(head.len() + tail.len()).filter(|n| *n > 0)?;
            head.extend(std::iter::repeat_n(0, missing));
            head.extend(tail);
            head
        }
        _ => return None,
    };
    let all: [u16; 8] = all.try_into().ok()?;
    let mut out = [0; 16];
    for (pair, word) in out.as_chunks_mut::<2>().0.iter_mut().zip(all) {
        *pair = word.to_be_bytes();
    }
    Some(out)
}

/// The words of one side of `::`; the address's last group may be an IPv4 address, two words.
fn words(part: &str, ends_address: bool) -> Option<Vec<u16>> {
    if part.is_empty() {
        return Some(Vec::new());
    }
    let groups: Vec<&str> = part.split(':').collect();
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        if ends_address && i + 1 == groups.len() && g.contains('.') {
            let [a, b, c, d] = v4(g)?;
            out.extend([u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d])]);
        } else {
            let hex = (1..=4).contains(&g.len()) && g.bytes().all(|b| b.is_ascii_hexdigit());
            out.push(hex.then(|| u16::from_str_radix(g, 16).ok()).flatten()?);
        }
    }
    Some(out)
}

/// `PasscodeGate.FAILURES`: wrong passcodes from every address together in a window.
pub const FAILURES: usize = 30;
/// `PasscodeGate.WINDOW_MS`.
pub const WINDOW_MS: i64 = 60_000;

/// `PasscodeGate`: each address its own waits, and every address together so many wrong passcodes a minute, so that no
/// number of them, forged or real, keeps kai's computer hashing.
#[derive(Debug, Clone)]
pub struct PasscodeGate {
    addresses: Lockouts,
    limit: usize,
    window_ms: i64,
    recent: VecDeque<i64>,
}

impl Default for PasscodeGate {
    fn default() -> Self {
        Self::new(Lockouts::default(), FAILURES, WINDOW_MS)
    }
}

impl PasscodeGate {
    /// `PasscodeGate(addresses, limit, windowMs)`.
    #[must_use]
    pub fn new(addresses: Lockouts, limit: usize, window_ms: i64) -> Self {
        Self { addresses, limit, window_ms, recent: VecDeque::new() }
    }

    /// `waitMs(address, now)`: how long before its next try: its own wait, or everyone's.
    pub fn wait_ms(&mut self, address: &str, now: i64) -> i64 {
        self.addresses.wait_ms(address, now).max(self.everyone_wait_ms(now))
    }

    /// `everyoneWaitMs(now)`.
    pub fn everyone_wait_ms(&mut self, now: i64) -> i64 {
        self.forget(now);
        match self.recent.front() {
            Some(first) if self.recent.len() >= self.limit => {
                first.wrapping_add(self.window_ms).wrapping_sub(now).max(1)
            }
            _ => 0,
        }
    }

    /// `failed(address, now)`: a wrong passcode.
    pub fn failed(&mut self, address: &str, now: i64) {
        self.addresses.failed(address, now);
        self.forget(now);
        self.recent.push_back(now);
        while self.recent.len() > self.limit {
            self.recent.pop_front();
        }
    }

    /// `passed(address)`: the right one: its own count starts afresh, everyone's stays.
    pub fn passed(&mut self, address: &str) {
        self.addresses.passed(address);
    }

    /// `addressesKept`.
    #[must_use]
    pub fn addresses_kept(&self) -> usize {
        self.addresses.size()
    }

    fn forget(&mut self, now: i64) {
        while self.recent.front().is_some_and(|first| first.wrapping_add(self.window_ms) <= now) {
            self.recent.pop_front();
        }
    }
}

/// `LoungeSessions.MAX`: sessions kept at once.
pub const MAX_SESSIONS: usize = 500;
/// `LoungeSessions.MAX_AGE_MS`.
pub const MAX_AGE_MS: i64 = 30 * 24 * 60 * 60_000;

/// `LoungeSessions`: each cookie's hash with when it was given, so many of them and no older than the cookie.
#[derive(Debug, Clone)]
pub struct LoungeSessions {
    max: usize,
    max_age_ms: i64,
    given: Vec<(String, i64)>,
}

impl Default for LoungeSessions {
    fn default() -> Self {
        Self::new(MAX_SESSIONS, MAX_AGE_MS)
    }
}

impl LoungeSessions {
    /// `LoungeSessions(max, maxAgeMs)`.
    #[must_use]
    pub fn new(max: usize, max_age_ms: i64) -> Self {
        Self { max, max_age_ms, given: Vec::new() }
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.given.len()
    }

    /// `add(hash, now)`: given now, the oldest let go past the most.
    pub fn add(&mut self, hash: &str, now: i64) {
        self.given.retain(|(h, _)| h != hash);
        self.given.push((hash.to_string(), now));
        self.given.drain(..self.given.len().saturating_sub(self.max));
    }

    /// `has(hash, now)`: whether it is a session; one past its age is let go as it is asked about.
    pub fn has(&mut self, hash: &str, now: i64) -> bool {
        let Some(at) = self.given.iter().position(|(h, _)| h == hash) else { return false };
        let young = now.wrapping_sub(self.given[at].1) < self.max_age_ms;
        if !young {
            self.given.remove(at);
        }
        young
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.given.clear();
    }
}
