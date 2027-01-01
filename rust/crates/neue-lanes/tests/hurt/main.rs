//! Made to hurt: the good samples of the parity lanes made bad, and the port asked all the same. A few of every lane run with
//! the other tests, and more of those that read what comes from outside, each held to a time and to a size; for as long as
//! there is time, by hand:
//!
//! `NEUE_HURT_SEED=7 NEUE_HURT_CASES=20000 cargo test --release -p neue-lanes --test hurt -- --ignored --nocapture`
//!
//! The share CI has, of every lane that reads what comes from outside and every reader with a writer (`again.rs`), fails on
//! what it finds. Its seed may be another each time, and is said with the find:
//!
//! `NEUE_HURT_SEED=7 NEUE_HURT_CASES=2000 cargo test --release -p neue-lanes --test hurt -- --ignored for_long --nocapture`
//!
//! What is found is said with its lane, its number and its seed, and `NEUE_HURT_LANES` and `NEUE_HURT_FROM` go straight to
//! it. A sample the lane's own reader refuses, before the port has it, is no finding.

mod again;

use std::backtrace::Backtrace;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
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
    "remote-door",
    "remote-feed",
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

/// The lanes left out of the quick share, each with why: what is made bad in them is the app's own number, never a reader's
/// text. Every other lane is asked, so a reader that is new is too, from the day its lane is (`coverage.rs`).
const SPARED: &[(&str, &str)] = &[
    ("ai-code", "Ai's own code, written out once for each mark in it that is changed"),
    ("chessy-speech", "how many milliseconds go by, counted one by one"),
    ("fx-book", "scripts handed over whole, past the 64 KB their reader takes"),
    ("group-pieces", "a drawing of a deck's groups, card by card: a deck opened has a thousand cards at most"),
    ("sounds", "how long a sound is"),
];

/// How long one may take, and how long before the run is given up. A build that is not optimised is some twenty times slower.
const LONG: Duration = Duration::from_secs(if cfg!(debug_assertions) { 20 } else { 2 });
/// How much memory one may take, in megabytes, or as many times its size, whichever is more: a small value of JSON takes more
/// than ten times its letters in either app.
const MOST_HELD: u64 = 128;
const TIMES: u64 = 10;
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

/// One test at a time: what a reader holds is told by what the whole process does.
static ALONE: Mutex<()> = Mutex::new(());

/// Where a panic began, by the port's own calls: none when it was the lane's reader, not the port. Until what comes back is let
/// go, no other test here goes on.
fn watch() -> MutexGuard<'static, ()> {
    let alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    panic::set_hook(Box::new(|info| {
        // Windows writes a file's place with the other stroke.
        let place = info.location().map(ToString::to_string).unwrap_or_default().replace('\\', "/");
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
    alone
}

type Found = BTreeMap<String, (usize, String)>;

/// `lane` asked `input`, whose text is so long, and what is wrong with how it went put with what was `found`.
fn ask(lane: &LaneRunner, input: &Value, size: usize, called: &str, found: &mut Found) {
    NOW.lock().unwrap_or_else(PoisonError::into_inner).clone_from(&called.to_string());
    // For what no hook hears: a stack or a memory that ran out.
    if let Ok(to) = std::env::var("NEUE_HURT_NOW") {
        let _ = std::fs::write(to, called);
    }
    let op = input.get("op").map(ToString::to_string).unwrap_or_default();
    BEGUN.store(now_ms(), Ordering::SeqCst);
    WHERE.with(|at| *at.borrow_mut() = None);
    let (ended, took, more) = hurt::weighed(|| panic::catch_unwind(AssertUnwindSafe(|| (lane.answer)(input))));
    BEGUN.store(0, Ordering::SeqCst);
    let mut find = |what: String| found.entry(what).or_insert((0, called.to_string())).0 += 1;
    if ended.is_err()
        && let Some(at) = WHERE.with(|at| at.borrow_mut().take())
    {
        find(format!("PANIC {at}"));
    }
    if took > LONG {
        find(format!("SLOW {op}"));
    }
    if more > MOST_HELD.max(TIMES * (u64::try_from(size).unwrap_or(0) >> 20)) {
        find(format!("MEMORY {op} {more} MB"));
    }
}

/// Every kind of number told in the documents `lane` reads, told as something else: as far more than is there, and as `all` else.
fn numbers(lane: &LaneRunner, all: bool) -> Found {
    let (mut found, mut known) = (Found::new(), std::collections::BTreeSet::new());
    for (i, input) in inputs(lane).iter().enumerate() {
        let mut places = Vec::new();
        texts(input, "", &mut places);
        for (at, _) in places.into_iter().filter(|(at, _)| !own_count(lane, input, at)) {
            let text = input.pointer(&at).and_then(Value::as_str).unwrap_or_default();
            for (kind, text) in hurt::told(text) {
                let op = input.get("op").map(ToString::to_string).unwrap_or_default();
                let mut input = input.clone();
                let far = kind.ends_with(" 10000000") || kind.ends_with(" 2147483647");
                if !(all || far) || !known.insert(format!("{op} {kind}")) {
                    continue;
                }
                let called = format!("{} case {i} op {op} at {at}: {kind}", lane.name);
                let size = text.len();
                if let Some(place) = input.pointer_mut(&at) {
                    *place = Value::from(text);
                }
                ask(lane, &input, size, &called, &mut found);
            }
        }
    }
    found
}

fn inputs(lane: &LaneRunner) -> Vec<Value> {
    let dir = committed_dir();
    let manifest = read_manifest(&dir).expect("the fixtures' list");
    load_lane(&dir, &manifest, lane.name).expect("a lane").cases.into_iter().map(|c| c.input).collect()
}

/// Whether the text at `at` of `input` is a count of a lane's own and nobody's words: how many sessions `ai-mcp` is to make up for its
/// crowd. Told as a quarter of a million, the lane writes that many questions, which no server of the app's keeps (`SESSIONS`).
fn own_count(lane: &LaneRunner, input: &Value, at: &str) -> bool {
    lane.name == "ai-mcp" && at == "/of" && input.get("op").and_then(Value::as_str) == Some("crowd")
}

/// No whole replay the lane of replays keeps is as long, in bytes.
const WHOLE_REPLAY: usize = 10_000;

/// The lane of replays deletes, puts in, notes and branches at every place it is given, four hundred steps with one replay, which is
/// written out again after each: with one that damage made many times as long that sum is slow and no step of it is (B1609). It is given
/// as many times fewer places then, evenly apart, and one at the least, so that a step of each kind is always asked. What is said of it
/// beside the seed; nothing where every place is asked.
fn fewer(lane: &LaneRunner, input: &mut Value, was: usize, size: usize) -> String {
    if lane.name != "duel-replays" || size <= WHOLE_REPLAY {
        return String::new();
    }
    let Some(Value::Array(places)) = input.get_mut("at") else { return String::new() };
    let all = places.len();
    let kept = (all * was / size).clamp(1, all.max(1));
    *places = (0..kept).filter_map(|i| places.get((2 * i + 1) * all / (2 * kept)).cloned()).collect();
    format!(", asked at {} of {all} places", places.len())
}

#[test]
fn a_replay_that_damage_made_long_is_asked_at_fewer_places_and_at_one_at_the_least() {
    let lane = LANES.iter().find(|lane| lane.name == "duel-replays").expect("the lane of replays");
    let asked = |lane: &LaneRunner, was: usize, size: usize| {
        let mut input = serde_json::json!({ "at": [-1, 0, 1, 2, 4, 6, 8, 10] });
        let said = fewer(lane, &mut input, was, size);
        (input["at"].to_string(), said)
    };
    let every = ("[-1,0,1,2,4,6,8,10]".to_string(), String::new());
    assert_eq!(asked(lane, 2_500, 10_000), every, "as long as a whole one");
    assert_eq!(asked(lane, 5_000, 20_000), ("[1,8]".into(), ", asked at 2 of 8 places".into()));
    assert_eq!(asked(lane, 2_500, 200_000), ("[4]".into(), ", asked at 1 of 8 places".into()));
    let other = LANES.iter().find(|lane| lane.name != "duel-replays").expect("another");
    assert_eq!(asked(other, 2_500, 200_000), every, "and no other lane");
}

/// `cases` bad ones asked of `lane`: what was found, each once, with how often and the first.
fn asked(lane: &LaneRunner, seed: u64, cases: usize) -> Found {
    let inputs = inputs(lane);
    let places: Vec<(usize, String, usize)> = inputs
        .iter()
        .enumerate()
        .flat_map(|(i, v)| {
            let mut of = Vec::new();
            texts(v, "", &mut of);
            of.into_iter().map(move |(at, long)| (i, at, long))
        })
        .collect();
    let mut found = Found::new();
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
        if own_count(lane, &inputs[at.0], &at.1) {
            continue;
        }
        let mut input = inputs[at.0].clone();
        let Some(Value::String(text)) = input.pointer_mut(&at.1) else { continue };
        *text = if dice.of(12) == 0 { hurt::large(&mut dice, text) } else { hurt::bad(&mut dice, text, other) };
        // A lane's own shorthand for a long text is nobody's.
        if n < from || text.contains('\u{27e6}') {
            continue;
        }
        let head: String = text.chars().take(200).collect();
        let size = text.len();
        let fewer = fewer(lane, &mut input, at.2, size);
        let called = format!("{} seed {seed} n {n} case {} at {}{fewer} :: {head:?}", lane.name, at.0, at.1);
        ask(lane, &input, size, &called, &mut found);
    }
    found
}

/// Whether a long run is of `lane`: of every one, or of those `NEUE_HURT_LANES` names.
fn wanted(lane: &LaneRunner) -> bool {
    std::env::var("NEUE_HURT_LANES").map_or(true, |only| only.split(',').any(|o| o == lane.name))
}

fn told(found: &Found) -> String {
    let lines = found.iter().map(|(what, (times, first))| format!("{what}\n    {times} times, first {first}\n"));
    lines.collect::<Vec<_>>().concat()
}

/// The quick share: the same few on every machine. No reader ends what it was asked in, takes long, or takes more memory than
/// its text warrants.
#[test]
fn what_is_broken_ends_no_reader() {
    let _alone = watch();
    for of in DOORS.iter().chain(SPARED.iter().map(|(of, _)| of)) {
        assert!(LANES.iter().any(|l| l.name == *of), "there is no lane {of}");
    }
    // A reader that ends on what it is asked, and one that takes far more than that warrants, are both found.
    let ends = LaneRunner { name: "ydk", at_least: 1, answer: |_| panic!("made to end") };
    let takes = LaneRunner { name: "ydk", at_least: 1, answer: |_| Value::from(vec![1_u8; 200 << 20].len()) };
    assert!(asked(&ends, 1, 1).keys().all(|what| what.starts_with("PANIC") && what.contains("made to end")));
    assert_eq!(asked(&ends, 1, 1).len(), 1);
    if hurt::weighs() {
        assert!(asked(&takes, 1, 1).keys().any(|what| what.starts_with("MEMORY")));
    }
    let mut found = Found::new();
    for lane in LANES.iter().filter(|l| !SPARED.iter().any(|(of, _)| *of == l.name)) {
        let few = if DOORS.contains(&lane.name) { 60 } else { 8 };
        let begun = Instant::now();
        found.extend(asked(lane, hurt::seed(), hurt::cases(few)));
        // The lane of what a model asks has a tool of its own, which says as many words as it is asked for.
        if DOORS.contains(&lane.name) && lane.name != "ai-mcp" {
            found.extend(numbers(lane, false));
        }
        if std::env::var("NEUE_HURT_SAYS").is_ok() {
            println!("{:>8.1?} {}", begun.elapsed(), lane.name);
        }
    }
    assert!(found.is_empty(), "{}", told(&found));
}

/// CI's share of the lanes that read what comes from outside, as many of each as `NEUE_HURT_CASES` says. The others hold the app's
/// own numbers too, a card's name of a hundred thousand letters or a window without an end, so a long run of those is read by a
/// person (`hunt`).
#[test]
#[ignore = "it is long: CI runs it, and whoever has the time"]
fn doors_for_long() {
    let _alone = watch();
    let mut found = Found::new();
    for lane in LANES.iter().filter(|l| wanted(l) && DOORS.contains(&l.name)) {
        found.extend(asked(lane, hurt::seed(), hurt::cases(2_000)));
    }
    print!("{}", told(&found));
    assert!(found.is_empty(), "what is said above");
}

/// The long one. A lane's own samples may ask for a window a million points wide, and what is found is read by a person.
#[test]
#[ignore = "by hand: it is long, and says what it finds"]
fn hunt() {
    let _alone = watch();
    for lane in LANES.iter().filter(|l| wanted(l)) {
        print!("{}", told(&asked(lane, hurt::seed(), hurt::cases(2_000))));
        print!("{}", told(&numbers(lane, true)));
        println!("done {}", lane.name);
    }
}
