//! `OperatorLife`: the operator kept alive by itself. With its switch on the server starts at every launch, never from a
//! window or Settings; with its door on too, and a tunnel token kept, the shared tunnel starts with it. A port that is in use
//! is tried again, and a tunnel that ended claimed again, after 5 s, 30 s, 2 min, then every 5 min, each written down.
//!
//! Pure of the app: [`Around`] opens the server, holds the tunnel, writes and waits. A wait that is over comes back through
//! [`Life::later`], and one something newer took the place of does nothing.

use std::collections::BTreeSet;

use neue_core::kotlin;
use neue_core::operator::tunnel_health::{self, REGISTERED};
use neue_core::stored::generated::OperatorPrefs;

use crate::words::take;

/// `BACKOFF`.
pub const BACKOFF: [u64; 4] = [5_000, 30_000, 120_000, 300_000];

/// A wait that is over, with what it was for: an older one does nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// The port tried again.
    Bind(u64),
    /// The tunnel claimed again.
    Tunnel(u64),
}

/// A server that is open. Letting go of it stops it.
pub trait Handle: Send {
    /// Its port.
    fn port(&self) -> u16;
}

/// What the operator's life stands on.
pub trait Around: Send {
    /// Opens the server on 127.0.0.1.
    ///
    /// # Errors
    ///
    /// Why it could not.
    fn open(&mut self, port: u16) -> Result<Box<dyn Handle>, String>;
    /// `hasTunnelToken()`.
    fn has_tunnel_token(&self) -> bool;
    /// `tunnel.want(OPERATOR)`. Its lines, what is up already among them, and its end come to [`Life::heard`] and
    /// [`Life::ended`] with `era`, once this has returned.
    ///
    /// # Errors
    ///
    /// Why there is no tunnel.
    fn want_tunnel(&mut self, era: u64) -> Result<(), String>;
    /// `tunnel.release(OPERATOR)`.
    fn release_tunnel(&mut self);
    /// `alive(port)`: the server opened.
    fn alive(&mut self, port: u16);
    /// A line of the app's log.
    fn note(&mut self, words: &str);
    /// `schedule(delayMs)`: `wait` handed to [`Life::later`] after so many milliseconds.
    fn schedule(&mut self, ms: u64, wait: Wait);
}

/// `OperatorLife`.
pub struct Life<A> {
    around: A,
    handle: Option<Box<dyn Handle>>,
    problem: Option<String>,
    tunnel_words: Option<String>,
    door: bool,
    /// The door is on and found no token to claim the tunnel with.
    tokenless: bool,
    /// Restarts since the tunnel last connected: the next wait is [`BACKOFF`] at this index, the last one after that.
    attempts: usize,
    era: u64,
    last: Option<OperatorPrefs>,
    bind_attempts: usize,
    bind_era: u64,
    /// The tunnel's connections up now, read off its lines.
    links: BTreeSet<i32>,
}

impl<A> std::fmt::Debug for Life<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Life")
            .field("running", &self.handle.is_some())
            .field("problem", &self.problem)
            .finish_non_exhaustive()
    }
}

fn words(ms: u64) -> String {
    if ms < 60_000 { format!("{} s", ms / 1_000) } else { format!("{} min", ms / 60_000) }
}

fn wait_of(attempts: usize) -> u64 {
    BACKOFF[attempts.min(BACKOFF.len() - 1)]
}

impl<A: Around> Life<A> {
    /// Nothing open yet.
    pub fn new(around: A) -> Self {
        Self {
            around,
            handle: None,
            problem: None,
            tunnel_words: None,
            door: false,
            tokenless: false,
            attempts: 0,
            era: 0,
            last: None,
            bind_attempts: 0,
            bind_era: 0,
            links: BTreeSet::new(),
        }
    }

    /// What it stands on.
    pub fn around(&mut self) -> &mut A {
        &mut self.around
    }

    /// `running`.
    pub fn running(&self) -> bool {
        self.handle.is_some()
    }

    /// The open server's port.
    pub fn port(&self) -> Option<u16> {
        self.handle.as_ref().map(|h| h.port())
    }

    /// `problem`.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// `tunnelWords`: what the tunnel said last, while the door wants it.
    pub fn tunnel_words(&self) -> Option<&str> {
        self.tunnel_words.as_deref()
    }

    /// `apply(p)`: the server and the door made to match `p`. Run at launch and after every change; the same again changes
    /// nothing.
    pub fn apply(&mut self, p: &OperatorPrefs) {
        self.last = Some(p.clone());
        // One no port can be is no port that is open, so it is asked for and refused in words.
        let port = u16::try_from(p.port).unwrap_or(0);
        if p.on && (self.handle.is_none() || self.port() != Some(port)) {
            self.handle = None;
            let opened = if port == 0 { Err("no port has that number".to_string()) } else { self.around.open(port) };
            match opened {
                Ok(handle) => {
                    let port = handle.port();
                    self.handle = Some(handle);
                    self.problem = None;
                    self.bind_attempts = 0;
                    self.bind_era += 1;
                    self.around.alive(port);
                    self.around
                        .note(&format!("Claude at your desk: the operator's server started on 127.0.0.1:{port}"));
                }
                Err(why) => self.bind_again(p.port, &why),
            }
        } else if !p.on {
            self.bind_era += 1;
            self.bind_attempts = 0;
            self.handle = None;
            // Kotlin leaves the words of a port it no longer tries under a switch that is off.
            self.problem = None;
        }
        let wants = p.on && p.door && self.running();
        // Kotlin waits for the switch to be turned off and on again once a token is pasted.
        let pasted = self.tokenless && self.around.has_tunnel_token();
        if wants && (!self.door || pasted) {
            self.door = true;
            self.attempts = 0;
            self.claim();
        } else if !wants && self.door {
            (self.door, self.tokenless) = (false, false);
            self.era += 1;
            self.around.release_tunnel();
            self.tunnel_words = None;
        }
    }

    /// The port could not be opened: said, and tried again while the switch stays on, since nobody may be there to choose
    /// another.
    fn bind_again(&mut self, port: i32, why: &str) {
        let wait = wait_of(self.bind_attempts);
        self.bind_attempts += 1;
        self.bind_era += 1;
        let (in_words, next) = (words(wait), self.bind_attempts + 1);
        self.problem = Some(format!(
            "The server could not open on port {port}: {why}. Trying again in {in_words}; or choose another port."
        ));
        self.around.note(&format!(
            "Claude at your desk: the server could not open on port {port} ({why}); try {next} in {in_words}"
        ));
        self.around.schedule(wait, Wait::Bind(self.bind_era));
    }

    /// The door claims the tunnel: started if nobody runs it, joined if the Lounge does.
    fn claim(&mut self) {
        self.links.clear();
        self.tokenless = !self.around.has_tunnel_token();
        if self.tokenless {
            self.tunnel_words = Some(
                "No tunnel token yet: paste it in Settings \u{203a} Sharing & integrations \u{203a} Lounge hosting \u{203a} Cloudflare tunnel".to_string(),
            );
            return;
        }
        self.era += 1;
        self.tunnel_words = Some("Connecting\u{2026}".to_string());
        // The process could not start (cloudflared busy, a file locked): tried again as an ended one is.
        if let Err(why) = self.around.want_tunnel(self.era) {
            self.again(&format!("could not start: {why}"));
        }
    }

    /// `heard(mine, line)`: a line of the tunnel's, claimed in `era`.
    pub fn heard(&mut self, era: u64, line: &str) {
        if era != self.era || !self.door {
            return;
        }
        let Some(up) = tunnel_health::next(&self.links, line) else { return };
        let was = !self.links.is_empty();
        self.links = up;
        if !self.links.is_empty() && line.contains(REGISTERED) {
            self.attempts = 0;
            let host = self.last.as_ref().map(|p| p.hostname.as_str()).filter(|h| !kotlin::is_blank(h));
            self.tunnel_words =
                Some(format!("Connected: Claude can knock at https://{}/mcp", host.unwrap_or("your hostname")));
        } else if self.links.is_empty() && was {
            // Every connection dropped while the process runs: said, never left showing Connected.
            self.tunnel_words = Some(
                "The tunnel lost its connections to Cloudflare; cloudflared is reconnecting by itself".to_string(),
            );
            self.around.note(&format!("Claude at your desk: the tunnel lost its connections ({})", take(line, 160)));
        }
    }

    /// `ended(mine, code)`: the tunnel's process ended.
    pub fn ended(&mut self, era: u64, code: i32) {
        if era == self.era && self.door {
            self.again(&format!("stopped ({code})"));
        }
    }

    fn again(&mut self, why: &str) {
        let wait = wait_of(self.attempts);
        self.attempts += 1;
        let in_words = words(wait);
        self.tunnel_words = Some(format!("The tunnel {why}: starting it again in {in_words}"));
        let n = self.attempts;
        self.around.note(&format!("Claude at your desk: the tunnel {why}; restart {n} in {in_words}"));
        self.around.schedule(wait, Wait::Tunnel(self.era));
    }

    /// A wait asked for by [`Around::schedule`] is over.
    pub fn later(&mut self, wait: Wait) {
        match wait {
            Wait::Bind(era) if era == self.bind_era && self.handle.is_none() => {
                if let Some(p) = self.last.clone().filter(|p| p.on) {
                    self.apply(&p);
                }
            }
            Wait::Tunnel(era) if era == self.era && self.door => {
                let n = self.attempts;
                self.around.note(&format!("Claude at your desk: restarting the tunnel (restart {n})"));
                self.claim();
            }
            _ => {}
        }
    }
}
