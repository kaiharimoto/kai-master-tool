//! How far the port drifts from Kotlin where a runner lets it: every field held within a tolerance
//! (`neue_parity::Within`, `docs/rust/R4.md`), lane by lane and field by field, with the largest difference seen.
//!
//! The comparison itself is `rust_answers_as_kotlin_does`; this says how close the answers came, which a lane's
//! record reports. Run with `--nocapture` to read it.

use std::collections::BTreeMap;

use neue_lanes::LANES;
use neue_parity::{dir, drift, load_lane, verify};

/// A path with each list's place taken out: `$.theta[3]` is the field `$.theta[]`.
fn field(path: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in path.chars() {
        match c {
            '[' => {
                inside = true;
                out.push('[');
            }
            ']' => {
                inside = false;
                out.push(']');
            }
            _ if inside => {}
            _ => out.push(c),
        }
    }
    out
}

#[derive(Default)]
struct Largest {
    compared: usize,
    absolute: f64,
    relative: f64,
    ulps: u64,
}

#[test]
fn every_field_held_within_a_tolerance_stays_within_it() {
    let folder = dir();
    let manifest = verify(&folder).expect("the fixtures are whole");
    let mut seen: BTreeMap<(String, String), Largest> = BTreeMap::new();
    for lane in LANES {
        let Ok(loaded) = load_lane(&folder, &manifest, lane.name) else { continue };
        for case in &loaded.cases {
            let answer = (lane.answer)(&case.input);
            let op = case.name.split('/').next().unwrap_or("").to_string();
            for d in drift(&case.expect, &answer) {
                let largest = seen.entry((lane.name.to_string(), format!("{op} {}", field(&d.path)))).or_default();
                largest.compared += 1;
                if d.kotlin.is_finite() && d.rust.is_finite() {
                    let gap = (d.kotlin - d.rust).abs();
                    largest.absolute = largest.absolute.max(gap);
                    let size = d.kotlin.abs().max(d.rust.abs());
                    if size > 0.0 {
                        largest.relative = largest.relative.max(gap / size);
                    }
                    let (a, b) = (d.kotlin.to_bits() as i64, d.rust.to_bits() as i64);
                    if (a < 0) == (b < 0) {
                        largest.ulps = largest.ulps.max(a.abs_diff(b));
                    }
                }
                assert!(d.within.holds(d.kotlin, d.rust), "{} {}: {} at {}", lane.name, case.name, d.rust, d.path);
            }
        }
    }
    println!("lane | field | compared | largest absolute | largest relative | largest ulps");
    for ((lane, path), l) in &seen {
        println!("{lane} | {path} | {} | {:e} | {:e} | {}", l.compared, l.absolute, l.relative, l.ulps);
    }
}
