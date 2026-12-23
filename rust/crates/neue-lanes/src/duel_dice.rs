//! The dice and the coin (R7.3d): the lanes `duel-dice`, `duel-die-faces`, `duel-dice-stage`, `duel-toss` and
//! `clear-of`, in the shapes `ParityDuelDice.kt` wrote Kotlin's answers. A line asked is words with spaces between, and so is an answer; a double is
//! its bits in hex, so a run's frames are held to the last place, and a float is written as Kotlin writes it.

use std::rc::Rc;

use neue_core::duel::dice::faces::{self, Label};
use neue_core::duel::dice::math::{Quat, V3};
use neue_core::duel::dice::runs::{self, DiceRuns, TossRuns};
use neue_core::duel::dice::sim::{self, Pose, Run, Shape};
use neue_core::duel::dice::stage::{DiceStage, Seen};
use neue_core::duel::dice::throw::{self, DiceThrow, DieStart, HELD};
use neue_core::duel::dice::toss::{self, Toss};
use neue_core::kotlin;
use neue_core::layout::clear_of;
use neue_core::layout::slot::Slot;
use serde_json::{Value, json};

use crate::duel_table::window;
use crate::duel_tables::words;

/// `toHexString` of `toBits`: every NaN is the one canonical NaN.
fn hex(v: f64) -> String {
    format!("{:x}", if v.is_nan() { 0x7ff8_0000_0000_0000 } else { v.to_bits() })
}

fn hexes(v: &[f64]) -> String {
    v.iter().map(|v| hex(*v)).collect::<Vec<_>>().join(" ")
}

fn p(v: V3) -> String {
    hexes(&[v.x, v.y, v.z])
}

fn q(v: Quat) -> String {
    hexes(&[v.w, v.x, v.y, v.z])
}

fn start(d: &DieStart) -> String {
    format!("{} {} {} {}", p(d.p), q(d.q), p(d.v), p(d.w))
}

fn pose(d: &Pose) -> String {
    format!("{} {}", p(d.p), q(d.q))
}

fn poses(d: &[Pose]) -> String {
    d.iter().map(pose).collect::<Vec<_>>().join(" ")
}

fn w(x: f32) -> String {
    kotlin::float_to_string(x)
}

fn floats(list: &[f32]) -> String {
    list.iter().map(|x| w(*x)).collect::<Vec<_>>().join(" ")
}

/// A line's words, read one after another.
struct Reader<'a>(std::str::Split<'a, char>);

impl<'a> Reader<'a> {
    fn of(line: &'a str) -> Self {
        Self(line.split(' '))
    }

    fn word(&mut self) -> &'a str {
        self.0.next().expect("the line is short of a word")
    }

    fn f(&mut self) -> f64 {
        f64::from_bits(u64::from_str_radix(self.word(), 16).expect("a double is its bits in hex"))
    }

    fn v(&mut self) -> V3 {
        V3 { x: self.f(), y: self.f(), z: self.f() }
    }

    fn q(&mut self) -> Quat {
        Quat { w: self.f(), x: self.f(), y: self.f(), z: self.f() }
    }

    fn start(&mut self) -> DieStart {
        DieStart { p: self.v(), q: self.q(), v: self.v(), w: self.v() }
    }

    fn pose(&mut self) -> Pose {
        Pose { p: self.v(), q: self.q() }
    }
}

fn thrown(line: &str) -> DiceThrow {
    let mut r = Reader::of(line);
    let many = if line == "-" { 0 } else { line.split(' ').count() / 13 };
    DiceThrow { dice: (0..many).map(|_| r.start()).collect() }
}

/// One answer a line asked.
fn each(input: &Value, answer: impl Fn(&str) -> String) -> Value {
    words(input, "asked").iter().map(|line| answer(line)).collect::<Vec<_>>().into()
}

// ---- duel-dice ------------------------------------------------------------------------------------------------------

fn run(r: &Run) -> String {
    let n = r.frames.len();
    let some: Vec<String> = r
        .frames
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 31 == 7 || *i == 1 || i + 3 >= n)
        .map(|(i, f)| format!("{i} {} {}", hex(f.t), poses(&f.dice)))
        .collect();
    let end = r.duration();
    let between: Vec<String> =
        [-1.0, 0.0, 0.004, 0.1, 0.35, 0.77, end - 0.05, end, 9.0].iter().map(|t| poses(&r.at(*t))).collect();
    let up: Vec<String> = r.up.iter().map(ToString::to_string).collect();
    format!(
        "{n} {} {} {};{};{};{}",
        r.settled,
        up.join(","),
        hex(end),
        some.join(";"),
        poses(r.rest()),
        between.join(";")
    )
}

fn shape(word: &str) -> Shape {
    if word == "DIE" { Shape::Die } else { Shape::Coin }
}

fn flat(line: &str) -> String {
    let mut asked = Reader::of(line);
    let (a, b) = (asked.pose(), asked.pose());
    let laid = [Shape::Die, Shape::Coin].map(|s| format!("{} {}", pose(&sim::flatten_as(s, &a)), sim::up_of(s, a.q)));
    let (da, db) = (sim::flatten_as(Shape::Die, &a), sim::flatten_as(Shape::Die, &b));
    let (middle, u, v) = sim::footprint(&da);
    let over = sim::overlap(&da, &db).map_or("-".to_string(), |(depth, axis)| format!("{} {}", hex(depth), p(axis)));
    format!("{};{} {} {};{over}", laid.join(";"), p(middle), p(u), p(v))
}

fn turns(line: &str) -> String {
    let mut asked = Reader::of(line);
    let (a, b, t) = (asked.v(), asked.v(), asked.q());
    let onto = Quat::between(a.normalized(), b.normalized());
    [
        q(onto),
        q(onto.times(t)),
        p(t.rotate(a)),
        q(t.integrate(b, sim::DT)),
        hex(a.length()),
        hex(a.dot(b)),
        p(a.cross(b)),
        p(a.normalized()),
    ]
    .join(" ")
}

/// `duel-dice`.
pub fn duel_dice(input: &Value) -> Value {
    match input["op"].as_str() {
        Some("throws") => each(input, |line| run(&sim::run_throw(&thrown(line)))),
        Some("alone") => each(input, |line| {
            let mut r = Reader::of(line);
            let (s, reach) = (shape(r.word()), r.f());
            run(&sim::run(s, &r.start(), reach))
        }),
        Some("flat") => each(input, flat),
        Some("turns") => each(input, turns),
        other => panic!("no op {other:?}"),
    }
}

// ---- duel-die-faces -------------------------------------------------------------------------------------------------

fn label(l: &Label) -> String {
    l.iter().map(ToString::to_string).collect()
}

fn label_of(word: &str) -> Label {
    let digits: Vec<i32> = word.bytes().map(|b| i32::from(b - b'0')).collect();
    digits.try_into().expect("a label is six numbers")
}

fn the_faces() -> Value {
    let face = |f: usize| {
        let (u, v) = faces::axes(f);
        let points: Vec<String> = [faces::NORMALS[f], u, v].iter().chain(&faces::corners(f)).map(|v| p(*v)).collect();
        format!("{} {}", faces::opposite(f), points.join(" "))
    };
    let pips = |n: i32| {
        let on = usize::try_from((n + 3) % 6).unwrap_or(0);
        let all = faces::pips(n).iter();
        all.map(|(u, v)| format!("{} {}", hexes(&[*u, *v]), p(faces::pip_at(on, *u, *v)))).collect::<Vec<_>>().join(" ")
    };
    json!({
        "standard": label(&faces::STANDARD),
        "proper": faces::proper_labels().iter().map(label).collect::<Vec<_>>().join(" "),
        "constants": format!(
            "{} {} {} {} {} {} {}",
            faces::PX, faces::NX, faces::PY, faces::NY, faces::PZ, faces::NZ,
            hexes(&[faces::PIP_OFFSET, faces::PIP_RADIUS]),
        ),
        "faces": (0..6).map(face).collect::<Vec<_>>(),
        "pips": (0..8).map(pips).collect::<Vec<_>>(),
    })
}

fn relabelled(input: &Value) -> Value {
    let seen: Vec<Vec<usize>> =
        words(input, "seen").iter().map(|s| s.bytes().map(|b| usize::from(b - b'0')).collect()).collect();
    let shown: Vec<Label> = words(input, "shown").iter().map(|s| label_of(s)).collect();
    let made = |line: &String| {
        let n: Vec<i32> = line.split(' ').map(|n| n.parse().expect("a number")).collect();
        let at = |i: usize| usize::try_from(n[i]).expect("a place");
        faces::relabel(at(0), n[1], &shown[at(3)], &seen[at(2)], n[4]).map_or("throws".to_string(), |l| label(&l))
    };
    words(input, "asked").iter().map(made).collect::<Vec<_>>().join(" ").into()
}

/// `duel-die-faces`.
pub fn duel_die_faces(input: &Value) -> Value {
    match input["op"].as_str() {
        Some("faces") => the_faces(),
        Some("proper") => {
            words(input, "labels").iter().map(|l| faces::proper(&label_of(l)).to_string()).collect::<Vec<_>>().into()
        }
        Some("relabel") => relabelled(input),
        Some("up") => each(input, |line| {
            let turned = Reader::of(line).q();
            format!("{} {}", faces::up_face(turned), hex(faces::tilt(turned)))
        }),
        other => panic!("no op {other:?}"),
    }
}

// ---- duel-dice-stage ------------------------------------------------------------------------------------------------

fn rect(s: &Slot) -> String {
    floats(&[s.left, s.top, s.width, s.height])
}

fn seen(s: Seen) -> String {
    floats(&[s.x, s.y, s.k])
}

fn side(stage: &DiceStage, width: f32, height: f32, seat: i32) -> String {
    let arena = stage.arena(seat);
    let home = stage.home(seat);
    let points = [
        V3::of(0.0, 0.0, 0.0),
        V3::of(20.0, 8.0, 0.5),
        V3::of(7.5, 3.25, HELD),
        V3::of(10.0, -4.5, 0.06),
        V3::of(3.0, -12.3, 4.0),
        V3::of(16.0, -0.001, 0.0),
    ];
    let presses = home.map_or(String::new(), |h| {
        [0.0_f32, 0.7, 0.75, 0.76, 0.79, 0.9, 0.94, 0.96, 1.2]
            .iter()
            .flat_map(|k| {
                [
                    (h.die.0 + h.size * k, h.die.1),
                    (h.die.0 - h.size * 0.5, h.die.1 - h.size * k),
                    (h.coin.0 + h.size * k, h.coin.1),
                    (h.coin.0 - h.size * k * 0.7, h.coin.1 + h.size * k * 0.7),
                ]
            })
            .map(|(x, y)| {
                let on = [h.on_die(x, y), h.on_coin(x, y), h.over(false, x, y), h.over(true, x, y)];
                format!("{:02}", on.iter().rev().fold(0, |n, on| n * 2 + u8::from(*on)))
            })
            .collect::<Vec<_>>()
            .concat()
    });
    let point = |v: &V3| {
        let folds = [sim::INNER, sim::ACROSS, 0.25]
            .map(|r| format!("{} {}", hex(stage.shown(seat, *v, r).y), hex(stage.unshown(seat, *v, r).y)));
        let t = stage.to_table(seat, *v);
        let looks = [V3::of(0.0, 1.0, 0.0), V3::of(0.0, -1.0, 0.2), V3::of(1.0, 0.0, 0.0)]
            .map(|n| stage.faces(t, n).to_string());
        format!("{} {} {} {}", folds.join(" "), p(t), seen(stage.project(t)), looks.join(" "))
    };
    let under = |(x, y): &(f32, f32)| {
        format!("{} {}", p(stage.under(seat, *x, *y, HELD)), p(stage.velocity(seat, x - 300.0, 120.0 - y, HELD)))
    };
    [
        arena.map_or("-".to_string(), |a| {
            format!("{} {} {} {}", floats(&[a.left, a.top, a.scale]), a.turned, p(a.rest[0]), p(a.rest[1]))
        }),
        home.map_or("-".to_string(), |h| {
            let at = floats(&[h.die.0, h.die.1, h.coin.0, h.coin.1, h.size, h.coin_radius()]);
            format!("{at} {} {}", rect(&h.target(false)), rect(&h.target(true)))
        }),
        presses,
        points.iter().map(point).collect::<Vec<_>>().join(" "),
        p(stage.dir_to_table(seat, V3::of(0.25, -0.5, 0.75))),
        [(0.0, 0.0), (width * 0.4, height * 0.7), (width, height)].iter().map(under).collect::<Vec<_>>().join(" "),
    ]
    .join(";")
}

/// `duel-dice-stage`.
pub fn duel_dice_stage(input: &Value) -> Value {
    each(input, |line| {
        let l = window(&line.split(' ').collect::<Vec<_>>());
        let stage = DiceStage::new(&l);
        let sides: Vec<String> = (0..3).map(|seat| side(&stage, l.width, l.height, seat)).collect();
        let above = stage.project(V3::of(100.0, 50.0, f64::from(l.height) * 1.6));
        format!("{};{};{}", p(stage.eye()), sides.join(";"), seen(above))
    })
}

// ---- duel-toss ------------------------------------------------------------------------------------------------------

fn throw_words(t: &DiceThrow) -> String {
    if t.dice.is_empty() { "-".to_string() } else { t.dice.iter().map(start).collect::<Vec<_>>().join(" ") }
}

fn tossed(t: &Toss) -> String {
    let reach = t.reach.map_or("null".to_string(), hex);
    format!("{} {reach} {} {} {}", start(&t.start), hex(t.far()), t.from_corner(), t.valid())
}

fn let_go(line: &str) -> String {
    let mut r = Reader::of(line);
    let (at, held, v) = (r.v(), [r.q(), r.q()], r.v());
    let (wobble, reach) = (r.f(), r.f());
    format!(
        "{};{};{}",
        throw_words(&DiceThrow::from_drag(at, &held, v, wobble)),
        tossed(&Toss::die(at, held[0], v, wobble, reach)),
        tossed(&Toss::coin(at, held[1], v, wobble, reach))
    )
}

fn reaches(word: &str) -> String {
    let reach = (word != "-").then(|| Reader::of(word).f());
    let leaning = Quat { w: 0.9, x: 0.1, y: -0.3, z: 0.2 }.normalized();
    let still = DieStart::default();
    let from = DieStart { p: toss::CORNER, q: leaning, v: V3::of(1.23456, 2.0, 0.0), ..still };
    let beside = DieStart { p: V3::of(1.2, 6.8, 0.0), ..still };
    format!("{} {}", tossed(&Toss { start: from, reach }), tossed(&Toss { start: beside, reach }.rounded()))
}

/// Which earlier ask gave the same run: a run kept is the very one, not one like it.
fn first(runs: &[Rc<Run>], run: &Rc<Run>) -> usize {
    runs.iter().position(|r| Rc::ptr_eq(r, run)).expect("the run is one of them")
}

fn kept(input: &Value) -> Value {
    let throws: Vec<DiceThrow> = words(input, "throws").iter().map(|l| thrown(l)).collect();
    let tosses: Vec<Toss> = words(input, "tosses")
        .iter()
        .map(|l| Toss { start: Reader::of(l).start(), reach: Some(sim::ACROSS) })
        .collect();
    let asked: Vec<usize> = input["asked"]
        .as_str()
        .expect("the asks are a line")
        .split(' ')
        .map(|n| n.parse().expect("a throw's number"))
        .collect();
    let (mut dice, mut coins) = (DiceRuns::default(), TossRuns::default());
    let (mut runs, mut made) = (Vec::new(), Vec::new());
    for i in &asked {
        runs.push(dice.of(&throws[*i]));
        made.push(dice.simulated());
    }
    let alone: Vec<Rc<Run>> =
        asked.iter().map(|i| coins.of(if i % 2 == 0 { Shape::Die } else { Shape::Coin }, &tosses[*i])).collect();
    let dice = runs.iter().zip(&made).map(|(r, made)| format!("{}/{made}/{}", first(&runs, r), r.frames.len()));
    let tosses = alone.iter().map(|r| format!("{}/{}", first(&alone, r), r.frames.len()));
    json!({ "dice": dice.collect::<Vec<_>>().join(" "), "tosses": tosses.collect::<Vec<_>>().join(" ") })
}

/// `duel-toss`.
pub fn duel_toss(input: &Value) -> Value {
    match input["op"].as_str() {
        Some("let") => each(input, let_go),
        Some("reach") => each(input, reaches),
        Some("walls") => {
            let numbers = [
                sim::reach_for(true),
                sim::reach_for(false),
                sim::ARENA_W,
                sim::ARENA_D,
                sim::INNER,
                sim::ACROSS,
                sim::DT,
                sim::FRAME_DT,
                sim::MAX_TIME,
                sim::COIN_R,
                sim::COIN_H,
                throw::HELD,
                throw::SPREAD,
            ];
            let points = format!("{} {} {}", p(toss::CORNER), p(V3::UP), q(Quat::IDENTITY));
            format!("{} {} {points} {}", hexes(&numbers), sim::FRAME_EVERY, runs::DICE_KEPT).into()
        }
        Some("kept") => kept(input),
        other => panic!("no op {other:?}"),
    }
}

/// `clear-of`: a window placed clear of what lies on the table.
pub fn clear_of(input: &Value) -> Value {
    let asked = input["asked"].as_array().expect("lines");
    let answer = |line: &Value| {
        let read: Vec<f32> = line.as_str().expect("a line").split(' ').map(|n| n.parse().expect("a float")).collect();
        let (boxes, rest) = read.split_at(read.len() - 2);
        let slots: Vec<Slot> =
            boxes.chunks_exact(4).map(|b| Slot { left: b[0], top: b[1], width: b[2], height: b[3] }).collect();
        let [want, within, avoid @ ..] = slots.as_slice() else { panic!("{line} names no window") };
        // The page tells it neither the room nor the step, and has Kotlin's own.
        let told = rest != [8.0, 8.0];
        let at = if told {
            clear_of::place_by(*want, avoid, *within, rest[0], rest[1])
        } else {
            clear_of::place(*want, avoid, *within)
        };
        let over: String = avoid.iter().map(|b| if clear_of::overlaps(want, b) { '1' } else { '0' }).collect();
        json!(format!("{} {over}", floats(&[at.left, at.top, at.width, at.height])))
    };
    Value::Array(asked.iter().map(answer).collect())
}
