//! `OperatorLifeTest`, by name: the operator comes back by itself, with a clock and a tunnel of the test's own.

mod desk;

use std::sync::{Arc, Mutex};

use neue_core::stored::generated::OperatorPrefs;
use neue_operator::center;
use neue_operator::life::{Around, Handle, Life, Wait};
use neue_operator::tunnel::{CONNECTED, Process, TunnelHolder, Wants};

#[derive(Default)]
struct Seen {
    starts: usize,
    stops: usize,
    alive: Vec<u16>,
    notes: Vec<String>,
    waits: Vec<(u64, Wait)>,
    tunnel_starts: usize,
    tunnel_stops: usize,
    generation: u64,
    era: u64,
    no_token: bool,
    taken: bool,
}

type Shared = Arc<Mutex<Seen>>;

struct Fake(Shared);

impl Process for Fake {
    fn start(&mut self, _token: &str, generation: u64) -> Result<(), String> {
        let mut seen = self.0.lock().expect("seen");
        seen.tunnel_starts += 1;
        seen.generation = generation;
        Ok(())
    }
    fn stop(&mut self) {
        self.0.lock().expect("seen").tunnel_stops += 1;
    }
    fn token(&self) -> Option<String> {
        (!self.0.lock().expect("seen").no_token).then(|| "a token".to_string())
    }
}

struct Opened(u16, Shared);

impl Handle for Opened {
    fn port(&self) -> u16 {
        self.0
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.1.lock().expect("seen").stops += 1;
    }
}

struct World {
    seen: Shared,
    tunnel: Arc<Mutex<TunnelHolder<Fake>>>,
}

impl Around for World {
    fn open(&mut self, port: u16) -> Result<Box<dyn Handle>, String> {
        let mut seen = self.seen.lock().expect("seen");
        seen.starts += 1;
        if seen.taken {
            return Err("Address already in use".to_string());
        }
        Ok(Box::new(Opened(port, Arc::clone(&self.seen))))
    }
    fn has_tunnel_token(&self) -> bool {
        !self.seen.lock().expect("seen").no_token
    }
    fn want_tunnel(&mut self, era: u64) -> Result<Vec<String>, String> {
        self.seen.lock().expect("seen").era = era;
        self.tunnel.lock().expect("the tunnel").want(Wants::Operator)
    }
    fn release_tunnel(&mut self) {
        self.tunnel.lock().expect("the tunnel").release(Wants::Operator);
    }
    fn alive(&mut self, port: u16) {
        self.seen.lock().expect("seen").alive.push(port);
    }
    fn note(&mut self, words: &str) {
        self.seen.lock().expect("seen").notes.push(words.to_string());
    }
    fn schedule(&mut self, ms: u64, wait: Wait) {
        self.seen.lock().expect("seen").waits.push((ms, wait));
    }
}

struct Lives {
    life: Life<World>,
    seen: Shared,
    tunnel: Arc<Mutex<TunnelHolder<Fake>>>,
}

impl Lives {
    fn new() -> Self {
        let seen = Shared::default();
        let tunnel = Arc::new(Mutex::new(TunnelHolder::new(Fake(Arc::clone(&seen)))));
        let life = Life::new(World { seen: Arc::clone(&seen), tunnel: Arc::clone(&tunnel) });
        Self { life, seen, tunnel }
    }

    fn apply(&mut self, on: bool, door: bool) {
        self.life.apply(&OperatorPrefs { on, door, ..center::off() });
    }

    fn next_wait(&mut self) -> u64 {
        let (ms, wait) = self.seen.lock().expect("seen").waits.remove(0);
        self.life.later(wait);
        ms
    }

    /// A line of the process running now, to every door that wants it.
    fn line(&mut self, line: &str) {
        let (generation, era) = self.now();
        if self.tunnel.lock().expect("the tunnel").heard(generation, line).contains(&Wants::Operator) {
            self.life.heard(era, line);
        }
    }

    fn end(&mut self) {
        let (generation, era) = self.now();
        if self.tunnel.lock().expect("the tunnel").over(generation).contains(&Wants::Operator) {
            self.life.ended(era, 1);
        }
    }

    fn now(&self) -> (u64, u64) {
        let seen = self.seen.lock().expect("seen");
        (seen.generation, seen.era)
    }

    fn of<T>(&self, what: impl FnOnce(&Seen) -> T) -> T {
        what(&self.seen.lock().expect("seen"))
    }

    fn words(&self) -> String {
        self.life.tunnel_words().unwrap_or_default().to_string()
    }
}

#[test]
fn the_server_starts_at_launch_with_the_switch_on_and_not_with_it_off() {
    let mut l = Lives::new();
    l.life.apply(&center::off());
    assert_eq!(l.of(|s| s.starts), 0, "off by default: nothing starts");
    assert!(!l.life.running());
    l.apply(true, false);
    assert_eq!(l.of(|s| (s.starts, s.alive.clone())), (1, vec![47_617]), "alive.json written at each start");
    l.apply(true, false);
    assert_eq!(l.of(|s| (s.starts, s.tunnel_starts)), (1, 0), "applying again changes nothing, and the door is off");
    l.apply(false, false);
    assert_eq!(l.of(|s| s.stops), 1);
    assert!(!l.life.running());
}

#[test]
fn the_door_starts_the_tunnel_at_launch_only_with_a_token() {
    let mut l = Lives::new();
    l.seen.lock().expect("seen").no_token = true;
    l.apply(true, true);
    assert_eq!(l.of(|s| s.tunnel_starts), 0);
    assert!(l.words().contains("No tunnel token"));
    l.seen.lock().expect("seen").no_token = false;
    l.apply(true, false);
    l.apply(true, true);
    assert_eq!(l.of(|s| s.tunnel_starts), 1, "a launch with the door on starts the tunnel, nobody clicking");
    l.apply(false, true);
    assert_eq!(l.of(|s| s.tunnel_stops), 1, "the switch off lets the tunnel go");
}

#[test]
fn an_ended_tunnel_is_started_again_with_backoff() {
    let mut l = Lives::new();
    l.apply(true, true);
    assert_eq!(l.of(|s| s.tunnel_starts), 1);
    let mut waited = Vec::new();
    for n in 0..6 {
        l.end();
        waited.push(l.next_wait());
        assert_eq!(l.of(|s| s.tunnel_starts), 2 + n, "restart {}", n + 1);
    }
    assert_eq!(waited, [5_000, 30_000, 120_000, 300_000, 300_000, 300_000]);
    assert_eq!(l.of(|s| s.notes.iter().filter(|n| n.contains("restarting the tunnel")).count()), 6);
    // Connected again: the next wait is back to 5 s.
    l.line(&format!("INF {CONNECTED} connIndex=0"));
    assert!(l.words().starts_with("Connected"));
    l.end();
    assert!(l.words().contains("starting it again in 5 s"), "{}", l.words());
    assert_eq!(l.next_wait(), 5_000);
}

#[test]
fn a_waiting_restart_is_dropped_when_the_door_closes() {
    let mut l = Lives::new();
    l.apply(true, true);
    l.end();
    l.apply(true, false);
    l.next_wait();
    assert_eq!(l.of(|s| s.tunnel_starts), 1, "the door was closed while it waited: not started again");
    assert_eq!(l.life.tunnel_words(), None);
}

#[test]
fn the_lounge_closing_never_cuts_the_door_off() {
    let mut l = Lives::new();
    l.tunnel.lock().expect("the tunnel").want(Wants::Lounge).expect("up");
    l.apply(true, true);
    assert_eq!(l.of(|s| s.tunnel_starts), 1, "the door joins the Lounge's tunnel");
    l.tunnel.lock().expect("the tunnel").release(Wants::Lounge);
    assert_eq!(l.of(|s| s.tunnel_stops), 0);
}

#[test]
fn a_port_in_use_is_tried_again_with_backoff_until_it_opens() {
    let mut l = Lives::new();
    l.seen.lock().expect("seen").taken = true;
    l.apply(true, false);
    assert!(!l.life.running());
    let problem = l.life.problem().unwrap_or_default().to_string();
    assert!(problem.contains("on port 47617: Address already in use. Trying again in 5 s"), "{problem}");
    assert_eq!((l.next_wait(), l.next_wait()), (5_000, 30_000));
    assert_eq!(l.of(|s| s.starts), 3);
    l.seen.lock().expect("seen").taken = false;
    l.next_wait();
    assert!(l.life.running(), "it opens once the port is free");
    assert_eq!(l.life.problem(), None);
    assert!(l.of(|s| s.waits.is_empty()), "no retry after it opened");
    // Turned off while a retry waits: the retry does nothing.
    l.apply(false, false);
    l.seen.lock().expect("seen").taken = true;
    l.apply(true, false);
    assert_eq!(l.of(|s| s.waits[0].0), 5_000, "and the wait began again");
    l.apply(false, false);
    assert_eq!(l.life.problem(), None, "nothing is wrong with what is off");
    let before = l.of(|s| s.starts);
    l.next_wait();
    assert_eq!(l.of(|s| s.starts), before, "a retry after the switch went off opens nothing");
}

#[test]
fn a_tunnel_that_lost_its_connections_never_shows_connected() {
    let mut l = Lives::new();
    l.apply(true, true);
    l.line("INF Registered tunnel connection connIndex=0 connection=abc");
    assert!(l.words().starts_with("Connected: Claude can knock at https://your hostname/mcp"), "{}", l.words());
    l.line("WRN Unregistered tunnel connection connIndex=0");
    assert!(l.words().contains("lost its connections"), "{}", l.words());
    assert!(l.of(|s| s.notes.iter().any(|n| n.contains("lost its connections"))));
    // A door that joins now is not told the tunnel is connected.
    let told = l.tunnel.lock().expect("the tunnel").want(Wants::Lounge).expect("joined");
    assert!(told.is_empty(), "{told:?}");
    l.line("INF Registered tunnel connection connIndex=1 connection=def");
    assert!(l.words().starts_with("Connected"));
}

#[test]
fn a_door_that_joins_a_running_tunnel_knows_every_connection() {
    let mut l = Lives::new();
    l.tunnel.lock().expect("the tunnel").want(Wants::Lounge).expect("up");
    l.line("INF Registered tunnel connection connIndex=0 connection=abc");
    l.line("INF Registered tunnel connection connIndex=1 connection=def");
    l.apply(true, true);
    assert_eq!(l.of(|s| s.tunnel_starts), 1, "joined, never started again");
    assert!(l.words().starts_with("Connected"), "{}", l.words());
    l.line("WRN Unregistered tunnel connection connIndex=0 event=0");
    assert!(l.words().starts_with("Connected"), "one of two is still up: {}", l.words());
    assert!(l.of(|s| s.notes.iter().all(|n| !n.contains("lost its connections"))));
    // A drop that names no connection changes nothing.
    l.line("ERR Connection terminated error=context canceled");
    assert!(l.words().starts_with("Connected"), "{}", l.words());
    l.line("WRN Unregistered tunnel connection connIndex=1 event=0");
    assert!(l.words().contains("lost its connections"), "{}", l.words());
}

#[test]
fn a_server_that_cannot_open_never_says_it_is_alive() {
    let mut l = Lives::new();
    l.seen.lock().expect("seen").taken = true;
    l.apply(true, true);
    assert!(l.of(|s| s.alive.is_empty()), "no server, no stamp: the check puts the update back");
    assert!(!l.life.running());
    assert_eq!(l.of(|s| s.tunnel_starts), 0, "nor a tunnel to nothing");
}

// ---- Rust's own ------------------------------------------------------------------------------------------------------

#[test]
fn another_port_shuts_the_first_and_no_port_is_said() {
    let mut l = Lives::new();
    l.apply(true, false);
    l.life.apply(&OperatorPrefs { on: true, port: 50_000, ..center::off() });
    assert_eq!(l.of(|s| (s.starts, s.stops)), (2, 1));
    assert_eq!(l.life.port(), Some(50_000));
    for port in [0, -1, 70_000] {
        l.life.apply(&OperatorPrefs { on: true, port, ..center::off() });
        assert!(!l.life.running(), "{port}");
        assert!(l.life.problem().is_some_and(|p| p.contains("no port has that number")));
    }
    assert_eq!(l.of(|s| s.starts), 2, "none of them was asked for");
}
