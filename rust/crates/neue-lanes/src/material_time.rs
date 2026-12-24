//! Material's motion (R7.11): `material-time`, its clock and steps, the ladder that takes fewer of them on a slow machine, and
//! the ground passed whole between two pixels.

use neue_core::look::material::cadence::{self, MaterialCadence, MaterialLadder};
use neue_core::look::material::tables;
use neue_core::look::material::tile::{Hold, MaterialTile, Window};
use neue_core::stored::documents::default_preferences;
use neue_core::stored::generated::MaterialSettings;
use serde_json::{Value, json};

use crate::input::{field, text};

fn double(input: &Value, key: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(text(input, key), 16).expect("a double's bits"))
}

fn bits(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

fn long(v: &Value) -> i64 {
    v.as_str().and_then(|v| v.parse().ok()).expect("a long")
}

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().expect("a list")
}

/// `material-time`.
pub fn material_time(input: &Value) -> Value {
    match text(input, "op") {
        "clock" => clock(input),
        "dt" => {
            let settings = MaterialSettings { speed: double(input, "speed"), ..default_preferences().material };
            let steps = double(input, "steps");
            json!({ "ground": bits(cadence::ground_dt(&settings, double(input, "rate"), steps)), "awake": bits(cadence::awake_dt(steps)) })
        }
        "ladder" => ladder(input),
        "rung" => rung(input),
        op => panic!("material-time has no {op}"),
    }
}

fn clock(input: &Value) -> Value {
    let mut c = MaterialCadence::default();
    let told = list(input, "does").iter().zip(list(input, "at")).map(|(does, at)| {
        let (does, at) = (does.as_str().expect("a word"), long(at));
        match does {
            "start" => c.start(at),
            "rest" => c.rest(at),
            "wake" => c.wake(at),
            _ => {}
        }
        let due = c.due_in(at).map_or_else(|| "never".to_string(), |due| due.to_string());
        let taken = if does == "look" { c.take(at) } else { None };
        let before = at - 1_000_000_000;
        let taken = taken.map_or_else(|| "-".to_string(), bits);
        format!("{} {} {} {} {due} {taken}", c.resting(), c.awake(at), bits(c.now_ms(at)), bits(c.now_ms_at(before)))
    });
    json!({ "told": told.collect::<Vec<_>>() })
}

fn ladder(input: &Value) -> Value {
    let from = long(field(input, "from"));
    let mut l = match text(input, "hold") {
        "its own" => MaterialLadder::begun(from),
        hold => MaterialLadder::new(from, hold.parse().expect("nanoseconds")),
    };
    let (apart, mut wall) = (long(field(input, "apart")), 0);
    let told = list(input, "steps").iter().zip(list(input, "costs")).map(|(steps, cost)| {
        let mut last = String::new();
        let mut said = Vec::new();
        for i in 0..steps.as_i64().expect("a count") {
            wall += apart;
            l.record(long(cost), wall);
            let now = format!("{}/{}{}", l.rung, l.every(), if l.coarse() { "c" } else { "" });
            if now != last {
                said.push(format!("{i}:{now}"));
                last = now;
            }
        }
        said.join(" ")
    });
    json!({ "told": told.collect::<Vec<_>>() })
}

fn rung(input: &Value) -> Value {
    let int = |key: &str| i32::try_from(field(input, key).as_i64().expect("a number")).expect("an int");
    let window = Window::of(int("cw"), int("ch"), double(input, "k"));
    let tile = |pixel: f64| {
        MaterialTile::new(window, MaterialSettings { pixel, ..default_preferences().material }, Vec::new(), false)
    };
    let pixel = double(input, "pixel");
    let (mut fine, mut coarse) = (tile(pixel), tile(pixel * 2.0));
    let mut hashes = Vec::new();
    let mut step = |t: &mut MaterialTile, i: i32| {
        let i = f64::from(i);
        let now = i * 1000.0 / 15.0;
        t.pointer((20.0 + 9.0 * i, 30.0 + 4.0 * i), true, (-0.5 + i / 20.0, 0.25), now);
        t.ease(1.0 / 15.0, now);
        hashes.push(tables::fnv(t.step(0.146, now)));
    };
    (1..=5).for_each(|i| step(&mut fine, i));
    fine.set_holds(&[Hold { x: 30.0, y: 20.0, w: 60.0, h: 50.0 }]);
    fine.set_recede(true);
    step(&mut fine, 6);
    coarse.take_after(&fine);
    (7..=11).for_each(|i| step(&mut coarse, i));
    coarse.set_recede(false);
    coarse.set_holds(&[]);
    fine.take_after(&coarse);
    (12..=14).for_each(|i| step(&mut fine, i));
    json!({ "steps": hashes })
}
