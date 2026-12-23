//! `core/operator/OperatorDoor.kt`: who may knock at the operator's door, decided whole before a byte of the body is read, and
//! the wait of an address that keeps giving a wrong token. The right token is never refused by a wait.
//!
//! Parity lane: `operator-door`.

use std::collections::VecDeque;

use crate::duel::lounge::lounge_gate::{self, Ip};
use crate::kotlin;
use crate::stored::generated::OperatorPrefs;

/// `CLAUDE_RANGE`: Anthropic's published range for Claude's connectors.
pub const CLAUDE_RANGE: &str = "160.79.104.0/21";
const CLAUDE_BASE: [u8; 4] = [160, 79, 104, 0];
const CLAUDE_BITS: i32 = 21;

/// `Way`: which door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// From this computer.
    Here,
    /// Through the tunnel.
    Tunnel,
}

impl Way {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Tunnel => "tunnel",
        }
    }
}

/// `Verdict`: what came of a knock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// 0 when it may go on, else the HTTP status to answer with.
    pub status: i32,
    /// Which door.
    pub way: Way,
    /// The address it is counted under.
    pub address: String,
    /// Why not.
    pub why: Option<String>,
}

impl Verdict {
    /// `open`.
    #[must_use]
    pub fn open(&self) -> bool {
        self.status == 0
    }

    /// `badToken`: the one refusal that counts toward the address's wait.
    #[must_use]
    pub fn bad_token(&self) -> bool {
        self.status == 401
    }
}

/// One knock: where from, what the tunnel, a page and the caller put in its headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Knock<'a> {
    /// The socket's own address.
    pub peer: &'a str,
    /// `CF-Connecting-IP`.
    pub forwarded: Option<&'a str>,
    /// `Origin`.
    pub origin: Option<&'a str>,
    /// `Authorization`.
    pub authorization: Option<&'a str>,
}

/// `knock(peer, forwarded, origin, authorization, token, prefs, lockedMs)`.
#[must_use]
pub fn knock(
    k: &Knock<'_>,
    token: Option<&str>,
    prefs: &OperatorPrefs,
    locked_ms: impl FnOnce(&str) -> i64,
) -> Verdict {
    let verdict = |status: i32, way: Way, address: String, why: &str| Verdict {
        status,
        way,
        address,
        why: Some(why.to_string()).filter(|w| !w.is_empty()),
    };
    let own = lounge_gate::parse(k.peer);
    let Some(own) = own.filter(|ip| ip.loopback()) else {
        let address = own.map_or_else(|| k.peer.to_string(), |ip| ip.key(false));
        return verdict(403, Way::Here, address, "Only this computer and its tunnel");
    };
    let (way, address) = if let Some(header) = k.forwarded.map(kotlin::trim).filter(|h| !h.is_empty()) {
        let Some(visitor) = lounge_gate::parse(header) else {
            return verdict(403, Way::Tunnel, "?".to_string(), "Not an address in CF-Connecting-IP");
        };
        // Counted by the visitor's /64 on IPv6, the block one household is given.
        let address = visitor.key(true);
        if !prefs.door {
            return verdict(403, Way::Tunnel, address, "The door is closed: Settings › Claude at your desk");
        }
        if prefs.only_claude && !claude(visitor) {
            return verdict(403, Way::Tunnel, address, &format!("Only Claude's servers ({CLAUDE_RANGE})"));
        }
        (Way::Tunnel, address)
    } else {
        let address = own.key(false);
        if !origin_allowed(k.origin) {
            return verdict(403, Way::Here, address, "A web page's Origin");
        }
        (Way::Here, address)
    };
    if token.is_some_and(|t| !t.is_empty() && bearer(k.authorization, t)) {
        return verdict(0, way, address, "");
    }
    let wait = locked_ms(&address);
    if wait > 0 {
        let minutes = wait.wrapping_add(59_999) / 60_000;
        return verdict(429, way, address, &format!("Too many wrong tokens: wait {minutes} min"));
    }
    verdict(401, way, address, "No token, or not this one")
}

/// `McpServerCore.originAllowed(origin)`: no origin, or a page of this computer's own, matched whole and never searched.
fn origin_allowed(origin: Option<&str>) -> bool {
    let Some(origin) = origin else { return true };
    let after = |text: &str, start: &str| {
        let head = text.get(..start.len()).filter(|h| h.eq_ignore_ascii_case(start))?;
        Some(text[head.len()..].to_string())
    };
    let Some(host) = after(origin, "http://").or_else(|| after(origin, "https://")) else { return false };
    let hosts = ["127.0.0.1", "localhost", "[::1]"];
    let Some(rest) = hosts.iter().find_map(|h| after(&host, h)) else { return false };
    let Some(port) = rest.strip_prefix(':') else { return rest.is_empty() };
    let digits = (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit());
    digits && port.parse::<u16>().is_ok_and(|p| p > 0)
}

/// `claude(ip)`: whether an address, an IPv4 one written as IPv6 too, is in [`CLAUDE_RANGE`].
#[must_use]
pub fn claude(ip: Ip) -> bool {
    match ip.mapped() {
        Ip::V4(bytes) => in_range(&bytes, &CLAUDE_BASE, CLAUDE_BITS),
        Ip::V6(_) => false,
    }
}

/// `inRange(ip, base, bits)`.
#[must_use]
pub fn in_range(ip: &[u8], base: &[u8], bits: i32) -> bool {
    let mut left = bits;
    ip.len() == base.len()
        && ip.iter().zip(base).all(|(a, b)| {
            let kept = u32::try_from(left.clamp(0, 8)).unwrap_or(0);
            left = left.saturating_sub(8);
            // The byte's first `kept` bits.
            (a ^ b).checked_shr(8 - kept).unwrap_or(0) == 0
        })
}

/// `bearer(authorization, token)`: whether it is `Bearer <token>`, in time that does not say where they differ.
#[must_use]
pub fn bearer(authorization: Option<&str>, token: &str) -> bool {
    let given = authorization.map(kotlin::trim).and_then(|a| {
        let (head, rest) = a.split_at_checked(BEARER.len())?;
        head.eq_ignore_ascii_case(BEARER).then(|| kotlin::trim(rest))
    });
    given.is_some_and(|given| same(given, token))
}

const BEARER: &str = "Bearer ";

/// `same(a, b)`: compared to the end of the longer, whatever was found on the way.
#[must_use]
pub fn same(a: &str, b: &str) -> bool {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let byte = |bytes: &[u8], i: usize| bytes.get(i).copied().unwrap_or(0);
    let mut diff = x.len() ^ y.len();
    for i in 0..x.len().max(y.len()) {
        diff |= usize::from(byte(x, i) ^ byte(y, i));
    }
    diff == 0
}

/// `host(typed)`: a host name typed with or without its scheme and path, in lower case; none for one that is empty, longer than
/// 253 units, or holds anything but letters, digits, dots and hyphens.
#[must_use]
pub fn host(typed: &str) -> Option<String> {
    let bare = kotlin::trim(typed);
    let bare = bare.strip_prefix("https://").unwrap_or(bare);
    let bare = bare.strip_prefix("http://").unwrap_or(bare);
    let h = kotlin::lowercase(bare.split('/').next().unwrap_or_default());
    let allowed = |u: u16| kotlin::is_letter_or_digit(u) || u == u16::from(b'.') || u == u16::from(b'-');
    ((1..=253).contains(&kotlin::length(&h)) && h.encode_utf16().all(allowed)).then_some(h)
}

/// `connectorUrl(hostname)`: the connector's address on claude.ai.
#[must_use]
pub fn connector_url(hostname: &str) -> Option<String> {
    host(hostname).map(|h| format!("https://{h}/mcp"))
}

/// `localUrl(port)`.
#[must_use]
pub fn local_url(port: i32) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}

/// `addCommand(port, token)`: the line Claude Code on this computer adds the operator with.
#[must_use]
pub fn add_command(port: i32, token: &str) -> String {
    format!("claude mcp add --transport http neue-desk {} --header \"Authorization: Bearer {token}\"", local_url(port))
}

/// `TokenLockout`: so many wrong tokens from one address in a window, and it waits. Bounded: past [`Self::MAX`] addresses the
/// oldest is forgotten.
#[derive(Debug, Clone)]
pub struct TokenLockout {
    limit: usize,
    window_ms: i64,
    wait_ms: i64,
    wrong: Vec<(String, VecDeque<i64>)>,
    until: Vec<(String, i64)>,
}

impl Default for TokenLockout {
    fn default() -> Self {
        Self::new(5, 10 * 60_000, 10 * 60_000)
    }
}

impl TokenLockout {
    /// `MAX`.
    pub const MAX: usize = 4096;

    /// `TokenLockout(limit, windowMs, waitMs)`.
    #[must_use]
    pub fn new(limit: usize, window_ms: i64, wait_ms: i64) -> Self {
        Self { limit, window_ms, wait_ms, wrong: Vec::new(), until: Vec::new() }
    }

    /// `waitMs(address, now)`: how long the address still waits.
    pub fn wait_ms(&mut self, address: &str, now: i64) -> i64 {
        let Some(at) = self.until.iter().position(|(a, _)| a == address) else { return 0 };
        let until = self.until[at].1;
        if now >= until {
            self.until.remove(at);
            return 0;
        }
        until.wrapping_sub(now)
    }

    /// `failed(address, now)`: a wrong token from it.
    pub fn failed(&mut self, address: &str, now: i64) {
        let at = self.wrong.iter().position(|(a, _)| a == address).unwrap_or_else(|| {
            self.wrong.push((address.to_string(), VecDeque::new()));
            self.wrong.len() - 1
        });
        let times = &mut self.wrong[at].1;
        times.push_back(now);
        while times.front().is_some_and(|t| now.wrapping_sub(*t) >= self.window_ms) {
            times.pop_front();
        }
        if times.len() >= self.limit {
            times.clear();
            let until = now.wrapping_add(self.wait_ms);
            match self.until.iter_mut().find(|(a, _)| a == address) {
                Some(entry) => entry.1 = until,
                None => self.until.push((address.to_string(), until)),
            }
        }
        self.wrong.drain(..self.wrong.len().saturating_sub(Self::MAX));
        if self.until.len() > Self::MAX {
            self.until.retain(|(_, until)| *until > now);
        }
    }
}
