//! `drive <fixtures> <mistakes> <out> <share> <shares> [id…]`, with `LANES=a,b`: which cases reach each mistake, then each
//! mistake switched on in a process of its own against those cases, the quickest first, until one answers otherwise than
//! Kotlin. A line a mistake: K caught, and by which case; S got through; U never reached. `MOST` caps the cases tried for
//! one mistake, spread over those that reach it.
use neue_core::mutate::{ACTIVE, HIT, RECORD};
use serde_json::Value;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;

struct Case {
    lane: &'static str,
    name: String,
    input: Value,
    expect: Value,
    answer: fn(&Value) -> Value,
}

/// As the gate compares: a field held within a tolerance by its value, everything else exactly. A panic is a mistake
/// caught.
fn agrees(c: &Case) -> bool {
    std::panic::catch_unwind(|| (c.answer)(&c.input))
        .is_ok_and(|v| v == c.expect || neue_parity::diff(&c.expect, &v).is_empty())
}

/// `f` in a process of its own, so that a mistake that hangs, eats memory or leaves a cache wrong harms nothing else.
/// Whether it came to its end.
fn child(f: impl FnOnce()) -> bool {
    // SAFETY: the driver has one thread, so the child may run any code; it leaves by `_exit` and never returns here.
    unsafe {
        let p = libc::fork();
        assert!(p >= 0, "no process to be had");
        if p == 0 {
            let most = libc::rlimit { rlim_cur: 3 << 30, rlim_max: 3 << 30 };
            libc::setrlimit(libc::RLIMIT_AS, &raw const most);
            f();
            libc::_exit(0);
        }
        let mut status = 0;
        libc::waitpid(p, &raw mut status, 0);
        libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0
    }
}

/// The child is stopped when what it does next takes longer than this.
fn within(secs: u32) {
    // SAFETY: `alarm` only sets this process's own timer.
    unsafe { libc::alarm(secs) };
}

/// `n` numbers the child and its parent both see.
fn shared(n: usize) -> &'static [AtomicU32] {
    // SAFETY: a fresh map of zeroes of that size, never unmapped; an `AtomicU32` may be any four bytes.
    unsafe {
        let how = libc::MAP_SHARED | libc::MAP_ANONYMOUS;
        let at = libc::mmap(std::ptr::null_mut(), n * 4, libc::PROT_READ | libc::PROT_WRITE, how, -1, 0);
        assert!(at != libc::MAP_FAILED, "no memory to share");
        std::slice::from_raw_parts(at.cast(), n)
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = Path::new(&a[1]);
    let n: u32 = a[2].parse().unwrap();
    let (share, shares): (u32, u32) = (a[4].parse().unwrap(), a[5].parse().unwrap());
    let ids: std::collections::HashSet<u32> = a[6..].iter().map(|x| x.parse().unwrap()).collect();
    let most = std::env::var("MOST").map_or(usize::MAX, |v| v.parse().unwrap());
    let manifest = neue_parity::read_manifest(dir).unwrap();
    let only = std::env::var("LANES").expect("LANES=a,b");
    let mut cases: Vec<Case> = Vec::new();
    for name in only.split(',') {
        let l = neue_lanes::LANES.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no lane {name}"));
        for c in neue_parity::load_lane(dir, &manifest, l.name).unwrap().cases {
            cases.push(Case { lane: l.name, name: c.name, input: c.input, expect: c.expect, answer: l.answer });
        }
    }
    std::panic::set_hook(Box::new(|_| {}));
    // Which cases reach each mistake, a process a case: what is made once and kept is made again for each.
    let hits = shared(n as usize + 2);
    let words = n as usize / 64 + 1;
    let mut reach: Vec<Vec<u64>> = Vec::new();
    let mut took: Vec<f64> = Vec::new();
    for c in &cases {
        let t = Instant::now();
        hits.iter().for_each(|h| h.store(0, Relaxed));
        let ended = child(|| {
            RECORD.store(1, Relaxed);
            within(600);
            let ok = agrees(c);
            HIT[..=n as usize].iter().zip(hits).for_each(|(h, out)| out.store(h.load(Relaxed).into(), Relaxed));
            hits[n as usize + 1].store(u32::from(ok), Relaxed);
        });
        if share == 0 && !(ended && hits[n as usize + 1].load(Relaxed) == 1) {
            println!("differs with no mistake switched on: {} / {}", c.lane, c.name);
        }
        took.push(t.elapsed().as_secs_f64());
        let mut bits = vec![0; words];
        (0..=n as usize).filter(|i| hits[*i].load(Relaxed) == 1).for_each(|i| bits[i / 64] |= 1u64 << (i % 64));
        reach.push(bits);
    }
    let mut order: Vec<usize> = (0..cases.len()).collect();
    order.sort_by(|a, b| took[*a].total_cmp(&took[*b]));
    if share == 0 {
        println!("{} cases, {:.0} s with none switched on", cases.len(), took.iter().sum::<f64>());
    }
    let mut out = std::fs::File::create(format!("{}.{share}", a[3])).unwrap();
    // The case the child is at.
    let at = shared(1);
    for id in (1..=n).filter(|id| id % shares == share && (ids.is_empty() || ids.contains(id))) {
        let mut tries: Vec<usize> =
            order.iter().copied().filter(|i| reach[*i][id as usize / 64] >> (id % 64) & 1 == 1).collect();
        if tries.len() > most {
            tries = (0..most).map(|k| tries[k * tries.len() / most]).collect();
        }
        let passed = child(|| {
            ACTIVE.store(id, Relaxed);
            for (k, i) in tries.iter().enumerate() {
                at[0].store(k as u32, Relaxed);
                within(5 + (took[*i] * 20.0) as u32);
                if !agrees(&cases[*i]) {
                    // SAFETY: leaves the child at once, as a caught mistake.
                    unsafe { libc::_exit(1) };
                }
            }
        });
        if tries.is_empty() {
            writeln!(out, "{id}\tU\t0").unwrap();
        } else if passed {
            writeln!(out, "{id}\tS\t{}", tries.len()).unwrap();
        } else {
            let c = &cases[tries[at[0].load(Relaxed) as usize]];
            writeln!(out, "{id}\tK\t{} / {}", c.lane, c.name).unwrap();
        }
    }
}
