//! `OperatorLifeTest`, by name: the operator comes back by itself, with a clock and a tunnel of the test's own.

mod desk;

use std::sync::{Arc, Mutex};

use neue_core::operator::tunnel_health::REGISTERED;
use neue_core::stored::generated::OperatorPrefs;
use neue_net::tunnel::{Ended, LOUNGE, Line, OPERATOR, Tunnel};
use neue_operator::center;
use neue_operator::life::{Around, Handle, Life, Wait};

#[derive(Default)]
struct Seen {
    starts: usize,
    stops: usize,
    alive: Vec<u16>,
    notes: Vec<String>,
    waits: Vec<(u64, Wait)>,
    /// What the program that runs now is told by, one for each that was started.
    programs: Vec<(Line, Ended)>,
    tunnel_stops: usize,
    no_token: bool,
    taken: bool,
    /// What the holder told this door and the life has not heard yet.
    said: Vec<(u64, Said)>,
}

enum Said {
    Line(String),
    Ended(i32),
}

type Shared = Arc<Mutex<Seen>>;

/// The app's one tunnel, over a program that opens nothing.
fn holder(seen: &Shared) -> Tunnel {
    let (starts, asked) = (Arc::clone(seen), Arc::clone(seen));
    let start = move |_: &str, line: Line, ended: Ended| {
        starts.lock().expect("seen").programs.push((line, ended));
        let stops = Arc::clone(&starts);
        let stop = move || stops.lock().expect("seen").tunnel_stops += 1;
        Ok(Box::new(stop) as Box<dyn FnOnce() + Send>)
    };
    let token = move || (!asked.lock().expect("seen").no_token).then(|| "a token".to_string());
    Tunnel::new(Box::new(start), Box::new(token))
}

/// Wanted by the Lounge, which hears nothing here.
fn lounge(tunnel: &Tunnel) {
    let (line, ended): (Line, Ended) = (Arc::new(|_| {}), Arc::new(|_| {}));
    tunnel.want(LOUNGE, &line, &ended).expect("up");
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
    tunnel: Tunnel,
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
    fn want_tunnel(&mut self, era: u64) -> Result<(), String> {
        let (lines, ends) = (Arc::clone(&self.seen), Arc::clone(&self.seen));
        let line: Line = Arc::new(move |line| {
            lines.lock().expect("seen").said.push((era, Said::Line(line.to_string())));
        });
        let ended: Ended = Arc::new(move |code| ends.lock().expect("seen").said.push((era, Said::Ended(code))));
        self.tunnel.want(OPERATOR, &line, &ended)
    }
    fn release_tunnel(&mut self) {
        self.tunnel.release(OPERATOR);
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
    tunnel: Tunnel,
}

impl Lives {
    fn new() -> Self {
        let seen = Shared::default();
        let tunnel = holder(&seen);
        let life = Life::new(World { seen: Arc::clone(&seen), tunnel: tunnel.clone() });
        Self { life, seen, tunnel }
    }

    fn apply(&mut self, on: bool, door: bool) {
        self.life.apply(&OperatorPrefs { on, door, ..center::off() });
        self.hear();
    }

    fn next_wait(&mut self) -> u64 {
        let (ms, wait) = self.seen.lock().expect("seen").waits.remove(0);
        self.life.later(wait);
        self.hear();
        ms
    }

    /// What the holder told this door handed to the life, as the app's own thread does.
    fn hear(&mut self) {
        let said = std::mem::take(&mut self.seen.lock().expect("seen").said);
        for (era, said) in said {
            match said {
                Said::Line(line) => self.life.heard(era, &line),
                Said::Ended(code) => self.life.ended(era, code),
            }
        }
    }

    fn program(&self, n: usize) -> (Line, Ended) {
        let seen = self.seen.lock().expect("seen");
        let (line, ended) = &seen.programs[n];
        (Arc::clone(line), Arc::clone(ended))
    }

    /// A line of the program running now, to every door that wants it.
    fn line(&mut self, line: &str) {
        self.program(self.tunnel_starts() - 1).0(line);
        self.hear();
    }

    fn end(&mut self) {
        self.program(self.tunnel_starts() - 1).1(1);
        self.hear();
    }

    fn tunnel_starts(&self) -> usize {
        self.of(|s| s.programs.len())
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
    assert_eq!((l.of(|s| s.starts), l.tunnel_starts()), (1, 0), "applying again changes nothing, and the door is off");
    l.apply(false, false);
    assert_eq!(l.of(|s| s.stops), 1);
    assert!(!l.life.running());
}

#[test]
fn the_door_starts_the_tunnel_at_launch_only_with_a_token() {
    let mut l = Lives::new();
    l.seen.lock().expect("seen").no_token = true;
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 0);
    assert!(l.words().contains("No tunnel token"));
    l.seen.lock().expect("seen").no_token = false;
    l.apply(true, false);
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 1, "a launch with the door on starts the tunnel, nobody clicking");
    l.apply(false, true);
    assert_eq!(l.of(|s| s.tunnel_stops), 1, "the switch off lets the tunnel go");
}

#[test]
fn an_ended_tunnel_is_started_again_with_backoff() {
    let mut l = Lives::new();
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 1);
    let mut waited = Vec::new();
    for n in 0..6 {
        l.end();
        waited.push(l.next_wait());
        assert_eq!(l.tunnel_starts(), 2 + n, "restart {}", n + 1);
    }
    assert_eq!(waited, [5_000, 30_000, 120_000, 300_000, 300_000, 300_000]);
    assert_eq!(l.of(|s| s.notes.iter().filter(|n| n.contains("restarting the tunnel")).count()), 6);
    // Connected again: the next wait is back to 5 s.
    l.line(&format!("INF {REGISTERED} connIndex=0"));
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
    assert_eq!(l.tunnel_starts(), 1, "the door was closed while it waited: not started again");
    assert_eq!(l.life.tunnel_words(), None);
}

#[test]
fn the_lounge_closing_never_cuts_the_door_off() {
    let mut l = Lives::new();
    lounge(&l.tunnel);
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 1, "the door joins the Lounge's tunnel");
    l.tunnel.release(LOUNGE);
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
    let told: Arc<Mutex<Vec<String>>> = Arc::default();
    let hears = Arc::clone(&told);
    let line: Line = Arc::new(move |line| hears.lock().expect("told").push(line.to_string()));
    let ended: Ended = Arc::new(|_| {});
    l.tunnel.want(LOUNGE, &line, &ended).expect("joined");
    assert!(told.lock().expect("told").is_empty(), "{told:?}");
    l.line("INF Registered tunnel connection connIndex=1 connection=def");
    assert!(l.words().starts_with("Connected"));
}

#[test]
fn a_door_that_joins_a_running_tunnel_knows_every_connection() {
    let mut l = Lives::new();
    lounge(&l.tunnel);
    l.line("INF Registered tunnel connection connIndex=0 connection=abc");
    l.line("INF Registered tunnel connection connIndex=1 connection=def");
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 1, "joined, never started again");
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
    assert_eq!(l.tunnel_starts(), 0, "nor a tunnel to nothing");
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

#[test]
fn a_token_pasted_while_the_door_waits_for_one_starts_the_tunnel() {
    let mut l = Lives::new();
    l.seen.lock().expect("seen").no_token = true;
    l.apply(true, true);
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 0, "there is none yet");
    l.seen.lock().expect("seen").no_token = false;
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 1, "the switch was not touched");
    l.apply(true, true);
    assert_eq!((l.tunnel_starts(), l.of(|s| s.waits.len())), (1, 0), "and only once");
}

#[test]
fn what_an_earlier_claim_is_told_changes_nothing() {
    let mut l = Lives::new();
    l.apply(true, true);
    let first = l.program(0);
    l.apply(true, false);
    l.apply(true, true);
    assert_eq!(l.tunnel_starts(), 2);
    first.0(&format!("INF {REGISTERED} connIndex=0"));
    first.1(1);
    l.hear();
    assert_eq!((l.words().as_str(), l.of(|s| s.waits.len())), ("Connecting\u{2026}", 0));
}
