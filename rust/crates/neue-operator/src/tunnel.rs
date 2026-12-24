//! `TunnelHolder`: the person's one Cloudflare tunnel, shared by every door that wants it. One `cloudflared` runs while any
//! does, with the one token; a door that lets go never cuts the others off, and the process stops when the last has gone.
//!
//! The process itself is a seam ([`Process`]). What Kotlin says by callbacks is handed back here: whoever hears a line or an
//! end of the process gives it to the holder, and tells the doors it names.

use std::collections::{BTreeMap, BTreeSet};

use neue_core::kotlin;
use neue_core::operator::tunnel_health::{self, REGISTERED};

/// `TunnelHolder.CONNECTED`: what `cloudflared` logs once a connection to Cloudflare is up.
pub const CONNECTED: &str = REGISTERED;

/// A door that may want the tunnel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wants {
    /// `LOUNGE`.
    Lounge,
    /// `OPERATOR`.
    Operator,
}

impl Wants {
    /// Its name, as `desk_status` says it.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Lounge => "lounge",
            Self::Operator => "operator",
        }
    }
}

/// `cloudflared`, or a test's stand-in.
pub trait Process: Send {
    /// Starts it with `token`; its lines and its end are said to the holder with `generation`.
    ///
    /// # Errors
    ///
    /// Why it could not start.
    fn start(&mut self, token: &str, generation: u64) -> Result<(), String>;
    /// Ends it.
    fn stop(&mut self);
    /// The tunnel's token, read each time a process starts.
    fn token(&self) -> Option<String>;
}

/// `TunnelHolder`.
#[derive(Debug)]
pub struct TunnelHolder<P> {
    process: P,
    wanting: Vec<Wants>,
    running: bool,
    /// Which process is the current one: an old one's end, heard late, is not this one's.
    generation: u64,
    links: BTreeSet<i32>,
    /// Each connection's own registration line, said again to a door that joins.
    registered: BTreeMap<i32, String>,
}

impl<P: Process> TunnelHolder<P> {
    /// Nobody wants it yet.
    pub fn new(process: P) -> Self {
        Self {
            process,
            wanting: Vec::new(),
            running: false,
            generation: 0,
            links: BTreeSet::new(),
            registered: BTreeMap::new(),
        }
    }

    /// `wanting`.
    pub fn wanting(&self) -> &[Wants] {
        &self.wanting
    }

    /// `isRunning`.
    pub fn is_running(&self) -> bool {
        self.running
    }

    fn up(&mut self, links: BTreeSet<i32>) {
        self.registered.retain(|index, _| links.contains(index));
        self.links = links;
    }

    fn halt(&mut self) {
        self.running = false;
        self.generation += 1;
        self.up(BTreeSet::new());
        self.process.stop();
    }

    /// `want(who)`: started if it is not running, else joined; the lines that say each connection that is up already.
    ///
    /// # Errors
    ///
    /// Why there is no tunnel, in words. Who asked wants it all the same.
    pub fn want(&mut self, who: Wants) -> Result<Vec<String>, String> {
        if !self.wanting.contains(&who) {
            self.wanting.push(who);
        }
        if self.running {
            let said =
                |i: &i32| self.registered.get(i).cloned().unwrap_or_else(|| format!("{CONNECTED} connIndex={i}"));
            return Ok(self.links.iter().map(said).collect());
        }
        let token = self.process.token().ok_or("No tunnel token yet: paste it in Settings \u{203a} Lounge")?;
        self.generation += 1;
        self.up(BTreeSet::new());
        self.process.start(&token, self.generation)?;
        self.running = true;
        Ok(Vec::new())
    }

    /// `release(who)`.
    pub fn release(&mut self, who: Wants) {
        self.wanting.retain(|w| *w != who);
        if self.wanting.is_empty() && self.running {
            self.halt();
        }
    }

    /// `restart()`: the process started again for everyone who wants it, with the token read afresh.
    ///
    /// # Errors
    ///
    /// Why it could not.
    pub fn restart(&mut self) -> Result<(), String> {
        if self.running {
            self.halt();
        }
        let mut came = Ok(());
        for who in self.wanting.clone() {
            if let Err(why) = self.want(who) {
                came = Err(why);
            }
        }
        came
    }

    /// `heard(mine, line)`: a line of the process of `generation`; the doors to tell it to.
    pub fn heard(&mut self, generation: u64, line: &str) -> Vec<Wants> {
        if generation != self.generation {
            return Vec::new();
        }
        if let Some(up) = tunnel_health::next(&self.links, line) {
            self.up(up);
            if line.contains(CONNECTED)
                && let Some(index) = index(line).filter(|i| self.links.contains(i))
            {
                self.registered.insert(index, line.to_string());
            }
        }
        self.wanting.clone()
    }

    /// `over(mine)`: the process of `generation` ended; the doors to tell.
    pub fn over(&mut self, generation: u64) -> Vec<Wants> {
        if generation != self.generation {
            return Vec::new();
        }
        self.running = false;
        self.up(BTreeSet::new());
        self.wanting.clone()
    }
}

/// `connIndex=(\d+)`.
fn index(line: &str) -> Option<i32> {
    let digits = line.split_once("connIndex=")?.1;
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    kotlin::to_int_or_null(&digits[..end])
}
