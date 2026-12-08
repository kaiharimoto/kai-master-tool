//! The language comparison's engine slice (docs/perf/LANGUAGE.md): Neue's duel physics (`DuelRules`) ported to Rust, faithful
//! to the Kotlin — the same immutable tables sharing what a move leaves alone, the same place index carried from table to
//! table — replaying the trace `EngineTraceTest` records from the engine's own walks over the reference table.
//!
//! `duel-physics <trace.jsonl> [warm seconds]`: every move's table checked against Kotlin's (the same canonical text and
//! hash), then the replay and the keys timed as the Kotlin test times them. Build with `--features count` for the bytes
//! allocated, `--features mimalloc` for mimalloc in place of the system allocator.

mod json;
mod random;
mod rules;
mod state;

use rules::Action;
use state::*;
use std::io::BufRead;
use std::rc::Rc;
use std::time::Instant;

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "count")]
mod counting {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering};
    pub static BYTES: AtomicU64 = AtomicU64::new(0);
    pub static CALLS: AtomicU64 = AtomicU64::new(0);
    pub struct Counting;
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            BYTES.fetch_add(l.size() as u64, Ordering::Relaxed);
            CALLS.fetch_add(1, Ordering::Relaxed);
            System.alloc(l)
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            System.dealloc(p, l)
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            BYTES.fetch_add(n as u64, Ordering::Relaxed);
            CALLS.fetch_add(1, Ordering::Relaxed);
            System.realloc(p, l, n)
        }
    }
    #[global_allocator]
    static GLOBAL: Counting = Counting;
}

fn allocated() -> (u64, u64) {
    #[cfg(feature = "count")]
    {
        use std::sync::atomic::Ordering;
        (counting::BYTES.load(Ordering::Relaxed), counting::CALLS.load(Ordering::Relaxed))
    }
    #[cfg(not(feature = "count"))]
    {
        (0, 0)
    }
}

struct Step {
    start: Option<Rc<DuelState>>,
    actions: Vec<Action>,
    canon: u64,
    structural: Option<u64>,
}

/// `EngineTraceTest.canon`, character for character.
fn canon(s: &DuelState) -> String {
    use std::fmt::Write;
    let mut b = String::with_capacity(4096);
    fn list(b: &mut String, xs: impl Iterator<Item = Option<i32>>) {
        for x in xs {
            let _ = write!(b, "{},", x.unwrap_or(-1));
        }
        b.push(';');
    }
    let _ = write!(b, "{}|{}|{}|", s.turn, s.active, s.phase as u8);
    for seat in s.seats.iter() {
        let _ = write!(b, "{}:", seat.lp);
        for k in PILES {
            list(&mut b, seat.pile(k).iter().map(|&u| Some(u)));
        }
        list(&mut b, seat.monsters.iter().copied());
        list(&mut b, seat.spells.iter().copied());
        let _ = write!(b, "{};", seat.field.unwrap_or(-1));
    }
    list(&mut b, s.emz.iter().copied());
    let mut uids: Vec<i32> = s.cards.uids.to_vec();
    uids.sort_unstable();
    for uid in uids {
        let c = s.cards.get(uid).unwrap();
        let _ = write!(b, "{}:{}:{}:{}:{}:{}:", uid, c.code, c.owner, c.controller, c.pos.ordinal(), if c.token { 1 } else { 0 });
        let mut counters: Vec<&(Rc<str>, i32)> = c.counters.iter().collect();
        counters.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, v) in counters {
            let _ = write!(b, "{k}={v},");
        }
        b.push(':');
        list(&mut b, c.under.iter().map(|&u| Some(u)));
    }
    for l in s.chain.iter() {
        let _ = write!(b, "{}:{}:{}:", l.seat, l.uid.unwrap_or(-1), if l.negated { 1 } else { 0 });
        list(&mut b, l.targets.iter().map(|&u| Some(u)));
    }
    b.push('|');
    let mut keys: Vec<i32> = s.seen.keys().copied().collect();
    keys.sort_unstable();
    for u in keys {
        let _ = write!(b, "{u}:");
        let mut v = (*s.seen[&u]).clone();
        v.sort_unstable();
        list(&mut b, v.into_iter().map(Some));
    }
    b.push('|');
    list(&mut b, s.resolved.iter().map(|&u| Some(u)));
    for a in s.attacks.iter() {
        let _ = write!(b, "{}:{}:{};", a.seat, a.attacker, a.target.unwrap_or(-1));
    }
    b
}

/// [canon] with integers written by hand rather than through `write!` (Rust's formatting machinery is general and slow; this is
/// what a Rust programmer tuning it would write). The same text.
fn canon_fast(s: &DuelState) -> String {
    fn int(b: &mut String, x: i32) {
        let mut buf = [0u8; 12];
        let mut i = buf.len();
        let neg = x < 0;
        let mut v = (x as i64).unsigned_abs();
        loop {
            i -= 1;
            buf[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        if neg {
            i -= 1;
            buf[i] = b'-';
        }
        b.push_str(unsafe { std::str::from_utf8_unchecked(&buf[i..]) });
    }
    fn list(b: &mut String, xs: impl Iterator<Item = Option<i32>>) {
        for x in xs {
            int(b, x.unwrap_or(-1));
            b.push(',');
        }
        b.push(';');
    }
    let mut b = String::with_capacity(4096);
    int(&mut b, s.turn);
    b.push('|');
    int(&mut b, s.active);
    b.push('|');
    int(&mut b, s.phase as i32);
    b.push('|');
    for seat in s.seats.iter() {
        int(&mut b, seat.lp);
        b.push(':');
        for k in PILES {
            list(&mut b, seat.pile(k).iter().map(|&u| Some(u)));
        }
        list(&mut b, seat.monsters.iter().copied());
        list(&mut b, seat.spells.iter().copied());
        int(&mut b, seat.field.unwrap_or(-1));
        b.push(';');
    }
    list(&mut b, s.emz.iter().copied());
    let mut uids: Vec<i32> = s.cards.uids.to_vec();
    uids.sort_unstable();
    for uid in uids {
        let c = s.cards.get(uid).unwrap();
        for x in [uid, c.code, c.owner, c.controller, c.pos.ordinal() as i32, if c.token { 1 } else { 0 }] {
            int(&mut b, x);
            b.push(':');
        }
        let mut counters: Vec<&(Rc<str>, i32)> = c.counters.iter().collect();
        counters.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, v) in counters {
            b.push_str(k);
            b.push('=');
            int(&mut b, *v);
            b.push(',');
        }
        b.push(':');
        list(&mut b, c.under.iter().map(|&u| Some(u)));
    }
    for l in s.chain.iter() {
        for x in [l.seat, l.uid.unwrap_or(-1), if l.negated { 1 } else { 0 }] {
            int(&mut b, x);
            b.push(':');
        }
        list(&mut b, l.targets.iter().map(|&u| Some(u)));
    }
    b.push('|');
    let mut keys: Vec<i32> = s.seen.keys().copied().collect();
    keys.sort_unstable();
    for u in keys {
        int(&mut b, u);
        b.push(':');
        let mut v = (*s.seen[&u]).clone();
        v.sort_unstable();
        list(&mut b, v.into_iter().map(Some));
    }
    b.push('|');
    list(&mut b, s.resolved.iter().map(|&u| Some(u)));
    for a in s.attacks.iter() {
        int(&mut b, a.seat);
        b.push(':');
        int(&mut b, a.attacker);
        b.push(':');
        int(&mut b, a.target.unwrap_or(-1));
        b.push(';');
    }
    b
}

/// `EngineTraceTest.structural`: the same fields hashed as they are read, no text built.
fn structural(s: &DuelState) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |x: i32| {
        h = (h ^ (x as i64 as u64)).wrapping_mul(0x9e3779b97f4a7c15);
        h ^= h >> 32;
    };
    fn list(mix: &mut impl FnMut(i32), xs: impl ExactSizeIterator<Item = Option<i32>>) {
        mix(xs.len() as i32);
        for x in xs {
            mix(x.unwrap_or(-1))
        }
    }
    mix(s.turn);
    mix(s.active);
    mix(s.phase as i32);
    for seat in s.seats.iter() {
        mix(seat.lp);
        for k in PILES {
            list(&mut mix, seat.pile(k).iter().map(|&u| Some(u)));
        }
        list(&mut mix, seat.monsters.iter().copied());
        list(&mut mix, seat.spells.iter().copied());
        mix(seat.field.unwrap_or(-1));
    }
    list(&mut mix, s.emz.iter().copied());
    let mut uids: Vec<i32> = s.cards.uids.to_vec();
    uids.sort_unstable();
    mix(uids.len() as i32);
    for uid in uids {
        let c = s.cards.get(uid).unwrap();
        for x in [uid, c.code, c.owner, c.controller, c.pos.ordinal() as i32, if c.token { 1 } else { 0 }] {
            mix(x)
        }
        if !c.counters.is_empty() {
            let mut counters: Vec<&(Rc<str>, i32)> = c.counters.iter().collect();
            counters.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, v) in counters {
                // Kotlin's String.hashCode over UTF-16 units.
                let mut kh: i32 = 0;
                for u in k.encode_utf16() {
                    kh = kh.wrapping_mul(31).wrapping_add(u as i32)
                }
                mix(kh);
                mix(*v)
            }
        }
        mix(-7);
        list(&mut mix, c.under.iter().map(|&u| Some(u)));
    }
    mix(s.chain.len() as i32);
    for l in s.chain.iter() {
        mix(l.seat);
        mix(l.uid.unwrap_or(-1));
        mix(if l.negated { 1 } else { 0 });
        list(&mut mix, l.targets.iter().map(|&u| Some(u)));
    }
    let mut seen: Vec<i32> = s.seen.keys().copied().collect();
    seen.sort_unstable();
    mix(seen.len() as i32);
    for u in seen {
        mix(u);
        let mut v = (*s.seen[&u]).clone();
        v.sort_unstable();
        mix(v.len() as i32);
        for x in v {
            mix(x)
        }
    }
    list(&mut mix, s.resolved.iter().map(|&u| Some(u)));
    mix(s.attacks.len() as i32);
    for a in s.attacks.iter() {
        mix(a.seat);
        mix(a.attacker);
        mix(a.target.unwrap_or(-1));
    }
    h
}

/// FNV-1a over UTF-16 units, as Kotlin hashes a `String`'s chars.
fn hash(text: &str) -> u64 {
    let mut a: u64 = 0xcbf29ce484222325;
    for ch in text.encode_utf16() {
        a = (a ^ ch as u64).wrapping_mul(0x100000001b3);
    }
    a
}

fn replay(steps: &[Step]) -> i64 {
    let mut sum = 0i64;
    let mut st: Option<Rc<DuelState>> = None;
    for s in steps {
        let mut at = s.start.clone().unwrap_or_else(|| st.clone().unwrap());
        for a in &s.actions {
            at = rules::apply(&at, a).expect("the trace's actions are legal");
        }
        sum += at.turn as i64;
        st = Some(at);
    }
    sum
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

fn resident_kb() -> (u64, u64) {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let get = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|x| x.parse().ok()).unwrap_or(0);
    (get("VmRSS:"), get("VmHWM:"))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("the trace");
    let warm: f64 = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(20.0);
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut steps = Vec::new();
    for line in file.lines() {
        let v: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let start = if v["start"].is_null() { None } else { Some(Rc::new(json::state(&v["start"]))) };
        let actions = v["actions"].as_array().unwrap().iter().map(json::action).collect();
        let canon: u64 = v["canon"].as_str().unwrap().parse().unwrap();
        let structural: Option<u64> = v.get("structural").and_then(|x| x.as_str()).map(|x| x.parse().unwrap());
        steps.push(Step { start, actions, canon, structural });
    }
    let actions: usize = steps.iter().map(|s| s.actions.len()).sum();

    // Every move's table checked against Kotlin's.
    let mut tables: Vec<Rc<DuelState>> = Vec::with_capacity(steps.len());
    let mut st: Option<Rc<DuelState>> = None;
    let mut wrong = 0;
    for (i, s) in steps.iter().enumerate() {
        let mut at = s.start.clone().unwrap_or_else(|| st.clone().unwrap());
        for a in &s.actions {
            at = match rules::apply(&at, a) {
                Ok(n) => n,
                Err(why) => panic!("move {i}: {a:?} refused: {why}"),
            };
        }
        if hash(&canon(&at)) != s.canon || s.structural.map_or(false, |k| k != structural(&at)) {
            if wrong < 3 {
                eprintln!("move {i}: the table differs from Kotlin's after {:?}", s.actions);
            }
            wrong += 1;
        }
        tables.push(at.clone());
        st = Some(at);
    }
    println!("moves {}, actions {actions}, tables differing from Kotlin's: {wrong}", steps.len());
    assert_eq!(wrong, 0, "the port is not faithful");

    // Timed as the Kotlin test times them: warm, then 20 passes.
    let keys = |tables: &[Rc<DuelState>]| -> u64 { tables.iter().map(|t| hash(&canon(t))).fold(0u64, |a, b| a.wrapping_add(b)) };
    let keys_fast = |tables: &[Rc<DuelState>]| -> u64 { tables.iter().map(|t| hash(&canon_fast(t))).fold(0u64, |a, b| a.wrapping_add(b)) };
    assert_eq!(keys(&tables), keys_fast(&tables), "the hand-formatted text is the same text");
    let keys_structural = |tables: &[Rc<DuelState>]| -> u64 { tables.iter().map(|t| structural(t)).fold(0u64, |a, b| a.wrapping_add(b)) };
    for label in ["physics", "keys", "keys (hand-formatted)", "keys (structural)"] {
        let unit = if label == "physics" { actions } else { tables.len() };
        let w0 = Instant::now();
        while w0.elapsed().as_secs_f64() < warm {
            match label {
                "physics" => std::hint::black_box(replay(&steps)) as u64,
                "keys" => std::hint::black_box(keys(&tables)),
                "keys (structural)" => std::hint::black_box(keys_structural(&tables)),
                _ => std::hint::black_box(keys_fast(&tables)),
            };
        }
        let mut rates = Vec::new();
        let (b0, c0) = allocated();
        for _ in 0..20 {
            let t0 = Instant::now();
            match label {
                "physics" => std::hint::black_box(replay(&steps)) as u64,
                "keys" => std::hint::black_box(keys(&tables)),
                "keys (structural)" => std::hint::black_box(keys_structural(&tables)),
                _ => std::hint::black_box(keys_fast(&tables)),
            };
            rates.push(unit as f64 / t0.elapsed().as_secs_f64());
        }
        let (b1, c1) = allocated();
        rates.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let counted = if cfg!(feature = "count") {
            format!(", {} bytes allocated each in {:.1} allocations", (b1 - b0) / (20 * unit as u64), (c1 - c0) as f64 / (20.0 * unit as f64))
        } else {
            String::new()
        };
        println!("{label}: median {:.0} a second (best {:.0}){counted}", rates[10], rates[19]);
    }

    // Each move's time, every move of 20 passes: the tail is where a pause would show.
    let mut each: Vec<f64> = Vec::with_capacity(steps.len() * 20);
    for _ in 0..20 {
        let mut st: Option<Rc<DuelState>> = None;
        for s in &steps {
            let t0 = Instant::now();
            let mut at = s.start.clone().unwrap_or_else(|| st.clone().unwrap());
            for a in &s.actions {
                at = rules::apply(&at, a).unwrap();
            }
            each.push(t0.elapsed().as_nanos() as f64 / 1000.0);
            st = Some(at);
        }
    }
    each.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "a move (µs): median {:.2}, p99 {:.2}, p99.9 {:.2}, worst {:.1}",
        percentile(&each, 0.5),
        percentile(&each, 0.99),
        percentile(&each, 0.999),
        each.last().unwrap()
    );
    let (rss, hwm) = resident_kb();
    println!("resident {} MB now, {} MB at most", rss / 1024, hwm / 1024);
}
