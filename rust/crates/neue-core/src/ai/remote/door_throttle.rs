//! `core/ai/remote/DoorThrottle.kt`: how many phones' connections the Lounge's door lets through to the desk: so many new ones a
//! minute from an address and from all, and so many open at once.
//!
//! Parity lane: `remote-door`.

use std::collections::{HashMap, VecDeque};

use crate::kotlin;

/// `DoorThrottle.MINUTE`.
pub const MINUTE: i64 = 60_000;
/// `DoorThrottle.PATH`: the door's path to the remote, never behind the Lounge's passcode.
pub const PATH: &str = "/remote";

/// `DoorThrottle`'s limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// New connections a minute from one address.
    pub per_address: usize,
    /// And from every address together.
    pub total: usize,
    /// Open at once.
    pub open: usize,
    /// And from one address.
    pub open_per_address: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { per_address: 10, total: 30, open: 8, open_per_address: 2 }
    }
}

/// `DoorThrottle`.
#[derive(Debug, Clone, Default)]
pub struct DoorThrottle {
    limits: Limits,
    by_address: HashMap<String, VecDeque<i64>>,
    all: VecDeque<i64>,
    live_by: HashMap<String, usize>,
    live: usize,
}

fn prune(times: &mut VecDeque<i64>, now: i64) {
    while times.front().is_some_and(|first| now.wrapping_sub(*first) >= MINUTE) {
        times.pop_front();
    }
}

impl DoorThrottle {
    /// `DoorThrottle(perAddress, total, open, openPerAddress)`.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self { limits, ..Self::default() }
    }

    /// `admit(who, now)`: why a new connection is refused; none, and it is let through until it is released.
    pub fn admit(&mut self, who: &str, now: i64) -> Option<&'static str> {
        prune(&mut self.all, now);
        self.by_address.retain(|_, times| {
            prune(times, now);
            !times.is_empty()
        });
        if self.live >= self.limits.open {
            return Some("too many connections at once");
        }
        if self.live_by.get(who).copied().unwrap_or(0) >= self.limits.open_per_address {
            return Some("too many connections at once from this address");
        }
        if self.all.len() >= self.limits.total {
            return Some("too many connections this minute");
        }
        let mine = self.by_address.entry(who.to_string()).or_default();
        if mine.len() >= self.limits.per_address {
            return Some("too many connections from this address this minute");
        }
        mine.push_back(now);
        self.all.push_back(now);
        self.live += 1;
        *self.live_by.entry(who.to_string()).or_insert(0) += 1;
        None
    }

    /// `release(who)`: one let through has ended.
    pub fn release(&mut self, who: &str) {
        self.live = self.live.saturating_sub(1);
        match self.live_by.get_mut(who) {
            Some(n) if *n > 1 => *n -= 1,
            _ => {
                self.live_by.remove(who);
            }
        }
    }
}

/// `DoorThrottle.url(address)`: the remote's address through a door at `address`.
#[must_use]
pub fn url(address: &str) -> Option<String> {
    let host = kotlin::trim(address);
    let host = host.strip_prefix("https://").unwrap_or(host);
    let host = host.strip_prefix("http://").unwrap_or(host).trim_end_matches('/');
    let odd = |c: char| kotlin::is_whitespace_char(c) || c == '/' || c == '@';
    (!kotlin::is_blank(host) && !host.contains(odd)).then(|| format!("wss://{host}{PATH}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The door is open to anybody: an address whose connections have ended leaves nothing behind but its last minute.
    #[test]
    fn an_address_that_is_gone_is_forgotten() {
        let mut door = DoorThrottle::new(Limits::default());
        for n in 0..50 {
            let who = format!("address-{n}");
            assert_eq!(door.admit(&who, n * MINUTE), None);
            door.release(&who);
        }
        assert_eq!((door.live, door.live_by.len(), door.by_address.len(), door.all.len()), (0, 0, 1, 1));
    }
}
