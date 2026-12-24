//! Made to hurt: the good samples of the parity lanes made bad, and the port asked all the same. A few of each lane that
//! reads what comes from outside run with the other tests; every lane, for as long as there is time, by hand:
//!
//! `NEUE_HURT_SEED=7 NEUE_HURT_CASES=20000 cargo test --release -p neue-lanes --test hurt -- --ignored --nocapture`
//!
//! What is found is said with its lane, its number and its seed, and `NEUE_HURT_LANES` and `NEUE_HURT_FROM` go straight to
//! it. A sample the lane's own reader refuses, before the port has it, is no finding.

use std::backtrace::Backtrace;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_lanes::{LANES, LaneRunner};
use neue_parity::hurt::{self, Dice};
use neue_parity::{committed_dir, load_lane, read_manifest};
use serde_json::Value;

/// The lanes that read files, messages and pages somebody else wrote.
const DOORS: &[&str] = &[
    "ai-mcp",
    "ai-pictures",
    "ai-video",
    "anthropic-stream",
    "backup-paths",
    "banlists",
    "course-replays",
    "deck-qr",
    "deck-web",
    "duel-replays",
    "duel-wire",
    "fx-codec",
    "guide-book",
    "guide-suggestions",
    "kotlinx-json",
    "lounge-wire",
    "pool-sync",
    "present-codec",
    "release-track",
    "remote-mail",
    "remote-messages",
    "replay-convert",
    "sync-files",
    "sync-guide-merge",
    "sync-merges",
    "sync-plan",
    "web-guard",
    "web-text",
    "ydk",
    "ydke",
];

/// How long one may take, and how long before the run is given up.
const LONG: Duration = Duration::from_secs(2);
const ENDLESS: Duration = Duration::from_mins(1);

thread_local! { static WHERE: RefCell<Option<String>> = const { RefCell::new(None) }; }
static NOW: Mutex<String> = Mutex::new(String::new());
/// When the one asked now was begun, in milliseconds; nought between two.
static BEGUN: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).ok().and_then(|d| u64::try_from(d.as_millis()).ok()).unwrap_or(0)
}

/// Every text in a lane's input, by its place and its length.
fn texts(v: &Value, at: &str, out: &mut Vec<(String, usize)>) {
    match v {
        Value::String(s) => out.push((at.to_string(), s.len())),
        Value::Array(all) => all.iter().enumerate().for_each(|(i, v)| texts(v, &format!("{at}/{i}"), out)),
        Value::Object(all) => all.iter().filter(|(k, _)| *k != "op").for_each(|(k, v)| {
            texts(v, &format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")), out);
        }),
        _ => {}
    }
}

/// The most memory this process has held, in megabytes, where the system tells it.
fn most_held() -> u64 {
    let told = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = told.lines().find(|l| l.starts_with("VmHWM")).unwrap_or_default();
    line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
}

/// Where a panic began, by the port's own calls: none when it was the lane's reader, not the port.
fn watch() {
    panic::set_hook(Box::new(|info| {
        let place = info.location().map(ToString::to_string).unwrap_or_default();
        let trace = Backtrace::force_capture().to_string();
        let calls = trace.lines().filter_map(|l| l.split_once(": ").map(|(_, call)| call));
        let calls: Vec<&str> = calls.filter(|c| c.starts_with("neue_") && !c.starts_with("neue_kit")).take(6).collect();
        let said = info.payload();
        let said =
            said.downcast_ref::<String>().cloned().or_else(|| said.downcast_ref::<&str>().map(|s| (*s).to_string()));
        let said: String = said.unwrap_or_default().chars().take(160).collect();
        let readers = place.contains("neue-lanes/src") || calls.first().is_some_and(|c| c.starts_with("neue_lanes"));
        if BEGUN.load(Ordering::SeqCst) == 0 {
            eprintln!("{place}: {said}");
        }
        WHERE.with(|at| *at.borrow_mut() = (!readers).then(|| format!("{place} {said} <- {}", calls.join(" < "))));
    }));
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let begun = BEGUN.load(Ordering::SeqCst);
            if begun > 0 && Duration::from_millis(now_ms().saturating_sub(begun)) > ENDLESS {
                println!("ENDLESS {}", NOW.lock().unwrap_or_else(PoisonError::into_inner));
                std::process::exit(3);
            }
        }
    });
}

/// `cases` bad ones asked of `lane`: what was found, each once, with how often and the first.
fn asked(lane: &LaneRunner, seed: u64, cases: usize) -> BTreeMap<String, (usize, String)> {
    let dir = committed_dir();
    let manifest = read_manifest(&dir).expect("the fixtures' list");
    let inputs: Vec<Value> =
        load_lane(&dir, &manifest, lane.name).expect("a lane").cases.into_iter().map(|c| c.input).collect();
    let places: Vec<(usize, String, usize)> = inputs
        .iter()
        .enumerate()
        .flat_map(|(i, v)| {
            let mut of = Vec::new();
            texts(v, "", &mut of);
            of.into_iter().map(move |(at, long)| (i, at, long))
        })
        .collect();
    let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut dice = Dice(lane.name.bytes().fold(seed, |a, b| a.wrapping_mul(31).wrapping_add(u64::from(b))));
    let from = std::env::var("NEUE_HURT_FROM").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    for n in 0..if places.is_empty() { 0 } else { cases } {
        // The long ones hold documents: three of four come from those.
        let mut at = dice.pick(&places);
        for _ in 0..3 {
            if at.2 < 30 {
                at = dice.pick(&places);
            }
        }
        let other = dice.pick(&places);
        let other = inputs[other.0].pointer(&other.1).and_then(Value::as_str).unwrap_or_default();
        let mut input = inputs[at.0].clone();
        let Some(Value::String(text)) = input.pointer_mut(&at.1) else { continue };
        *text = if dice.of(12) == 0 { hurt::large(&mut dice, text) } else { hurt::bad(&mut dice, text, other) };
        // A lane's own shorthand for a long text is nobody's.
        if n < from || text.contains('\u{27e6}') {
            continue;
        }
        let head: String = text.chars().take(200).collect();
        let op = input.get("op").map(ToString::to_string).unwrap_or_default();
        let called = format!("{} seed {seed} n {n} case {} op {op} at {} :: {head:?}", lane.name, at.0, at.1);
        NOW.lock().unwrap_or_else(PoisonError::into_inner).clone_from(&called);
        // For what no hook hears: a stack or a memory that ran out.
        if let Ok(to) = std::env::var("NEUE_HURT_NOW") {
            let _ = std::fs::write(to, n.to_string());
        }
        let before = most_held();
        BEGUN.store(now_ms(), Ordering::SeqCst);
        let begun = Instant::now();
        WHERE.with(|at| *at.borrow_mut() = None);
        let ended = panic::catch_unwind(AssertUnwindSafe(|| (lane.answer)(&input)));
        let took = begun.elapsed();
        BEGUN.store(0, Ordering::SeqCst);
        let mut find = |what: String| found.entry(what).or_insert((0, called.clone())).0 += 1;
        if ended.is_err()
            && let Some(at) = WHERE.with(|at| at.borrow_mut().take())
        {
            find(format!("PANIC {at}"));
        }
        if took > LONG {
            find(format!("SLOW {op}"));
        }
        let more = most_held().saturating_sub(before);
        if more > 300 {
            find(format!("MEMORY {op} {more} MB"));
        }
    }
    found
}

fn told(found: &BTreeMap<String, (usize, String)>) -> String {
    let lines = found.iter().map(|(what, (times, first))| format!("{what}\n    {times} times, first {first}\n"));
    lines.collect::<Vec<_>>().concat()
}

/// The quick share. How long each takes is another build's to say: this one is not optimised.
#[test]
fn what_comes_from_outside_ends_nothing() {
    watch();
    let mut found = BTreeMap::new();
    for name in DOORS {
        let lane = LANES.iter().find(|l| l.name == *name).unwrap_or_else(|| panic!("no lane {name}"));
        found.extend(asked(lane, hurt::seed(), hurt::cases(60)));
    }
    found.retain(|what, _| what.starts_with("PANIC"));
    assert!(found.is_empty(), "{}", told(&found));
}

/// The long one. A lane's own samples may ask for a window a million points wide, and what is found is read by a person.
#[test]
#[ignore = "by hand: it is long, and says what it finds"]
fn hunt() {
    watch();
    let only = std::env::var("NEUE_HURT_LANES").unwrap_or_default();
    for lane in LANES.iter().filter(|l| only.is_empty() || only.split(',').any(|o| o == l.name)) {
        print!("{}", told(&asked(lane, hurt::seed(), hurt::cases(2_000))));
        println!("done {}", lane.name);
    }
}
