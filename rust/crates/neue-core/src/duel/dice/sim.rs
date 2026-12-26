//! `core/duel/dice/DiceSim.kt`: the dice and the coin, thrown for real. Rigid bodies falling, bouncing, sliding and
//! tumbling to rest on the seat's field: contacts of each corner with the table and the walls, solved by sequential
//! impulses at a fixed step of [`DT`], and the last frames blended into lying exactly flat.
//!
//! Plain `f64` arithmetic with no `sin` or `cos` in the loop, so the same throw gives the same frames in Kotlin and here, on
//! every machine: the host, the guest and a replay all see the same dice. A changed order of a sum is another run.
//!
//! Parity lane: `duel-dice`.
#![allow(clippy::many_single_char_names)] // Kotlin's own names for a body's place, turn, speed and spin.

use std::f64::consts::PI;
use std::sync::OnceLock;

use super::faces;
use super::math::{Quat, V3};
use super::throw::{DiceThrow, DieStart, coerce_in};
use crate::everywhere::{cos, sin};
use crate::layout::double_to_int;

/// `ARENA_W`: the seat's arena across, in die edges.
pub const ARENA_W: f64 = 20.0;
/// `ARENA_D`: the seat's arena deep, in die edges.
pub const ARENA_D: f64 = 8.0;
/// `INNER`: how far past the field's far edge the far wall stands for a throw from before 1.1.9.
pub const INNER: f64 = 4.5;
/// `ACROSS`: the far wall of a throw across a two-seat table.
pub const ACROSS: f64 = 12.3;
/// `DT`: the step.
pub const DT: f64 = 1.0 / 480.0;
/// `FRAME_EVERY`: one frame kept every this many steps, sixty a second.
pub const FRAME_EVERY: i32 = 8;
/// `FRAME_DT`.
pub const FRAME_DT: f64 = DT * 8.0;
/// `MAX_TIME`.
pub const MAX_TIME: f64 = 6.0;
/// `COIN_R`: a coin's radius, in die edges.
pub const COIN_R: f64 = 0.75;
/// `COIN_H`: half a coin's thickness.
pub const COIN_H: f64 = 0.06;

const GRAVITY: f64 = 80.0;
const TABLE_BOUNCE: f64 = 0.42;
const WALL_BOUNCE: f64 = 0.5;
const DICE_BOUNCE: f64 = 0.3;
const TABLE_FRICTION: f64 = 0.6;
const WALL_FRICTION: f64 = 0.2;
const DICE_FRICTION: f64 = 0.25;
/// Below this closing speed a contact does not bounce: resting dice do not chatter.
const BOUNCE_FLOOR: f64 = 1.2;
const INV_MASS: f64 = 1.0;
const PASSES: usize = 8;
const BIAS: f64 = 0.25;
const SLOP: f64 = 0.004;
const ROLL_DAMP: f64 = 0.7;
const SLIDE_DAMP: f64 = 0.25;
const AIR_DAMP: f64 = 0.08;
const QUIET_V: f64 = 0.08;
const QUIET_W: f64 = 0.25;
const QUIET_TILT: f64 = 0.004;
const QUIET_TIME: f64 = 0.2;
const BLEND_FRAMES: u32 = 8;
/// How far out from the walls a corner is met. Never the table: that would take the bounce out of the landing.
const AHEAD: f64 = 0.2;

/// `reachFor(solo)`: the far wall a table throw meets.
#[must_use]
pub fn reach_for(solo: bool) -> f64 {
    if solo { INNER } else { ACROSS }
}

/// `Shape`: what is thrown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// The die: a unit cube, its eight corners met.
    Die,
    /// The coin: a thin disc, met at points round both its rims.
    Coin,
}

impl Shape {
    fn inv_inertia(self) -> f64 {
        match self {
            Self::Die => 6.0,
            Self::Coin => 1.0 / (COIN_R * COIN_R / 3.0),
        }
    }

    fn rest_z(self) -> f64 {
        match self {
            Self::Die => 0.5,
            Self::Coin => COIN_H,
        }
    }

    fn points(self) -> &'static [V3] {
        match self {
            Self::Die => &CORNERS,
            Self::Coin => rim(),
        }
    }
}

/// `Pose`: a die's place and turn.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Pose {
    pub p: V3,
    pub q: Quat,
}

/// `Frame`: what was thrown, `t` seconds after it left the hand.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Frame {
    pub t: f64,
    pub dice: Vec<Pose>,
}

/// `Run`: a throw played out.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Sixty a second, from the hand to rest. Never empty.
    pub frames: Vec<Frame>,
    /// Each die's face on top at rest; for the coin 0 when its first face is up and 1 when it is down.
    pub up: Vec<usize>,
    /// Whether they came to rest by themselves, rather than being stopped at [`MAX_TIME`].
    pub settled: bool,
}

impl Run {
    fn last(&self) -> &Frame {
        &self.frames[self.frames.len() - 1]
    }

    /// `rest`: the poses it ended in, flat.
    #[must_use]
    pub fn rest(&self) -> &[Pose] {
        &self.last().dice
    }

    /// `duration`, in seconds.
    #[must_use]
    pub fn duration(&self) -> f64 {
        self.last().t
    }

    /// `at(t)`: the dice at `t` seconds, between the two frames either side.
    #[must_use]
    pub fn at(&self, t: f64) -> Vec<Pose> {
        if t <= 0.0 {
            return self.frames[0].dice.clone();
        }
        if t >= self.duration() {
            return self.rest().to_vec();
        }
        let f = t / FRAME_DT;
        let whole = usize::try_from(double_to_int(f)).unwrap_or(0).min(self.frames.len().saturating_sub(2));
        let k = coerce_in(f - f64::from(u32::try_from(whole).unwrap_or(u32::MAX)), 0.0, 1.0);
        let (a, b) = (&self.frames[whole].dice, &self.frames[whole + 1].dice);
        a.iter()
            .zip(b)
            .map(|(a, b)| Pose { p: a.p.plus(b.p.minus(a.p).times(k)), q: Quat::nlerp(a.q, b.q, k) })
            .collect()
    }
}

struct Body {
    p: V3,
    q: Quat,
    v: V3,
    w: V3,
    shape: Shape,
    reach: f64,
    grounded: bool,
    quiet: f64,
}

impl Body {
    fn of(start: &DieStart, shape: Shape, reach: f64) -> Self {
        let DieStart { p, q, v, w } = *start;
        Self { p, q: q.normalized(), v, w, shape, reach, grounded: false, quiet: 0.0 }
    }

    fn pose(&self) -> Pose {
        Pose { p: self.p, q: self.q }
    }
}

struct Contact {
    a: usize,
    b: Option<usize>,
    ra: V3,
    rb: V3,
    n: V3,
    t1: V3,
    t2: V3,
    target: f64,
    mu: f64,
    kn: f64,
    k1: f64,
    k2: f64,
    jn: f64,
    j1: f64,
    j2: f64,
}

/// `CORNERS`: the eight corners of a unit cube, in its own frame.
const CORNERS: [V3; 8] = [
    V3::of(-0.5, -0.5, -0.5),
    V3::of(-0.5, -0.5, 0.5),
    V3::of(-0.5, 0.5, -0.5),
    V3::of(-0.5, 0.5, 0.5),
    V3::of(0.5, -0.5, -0.5),
    V3::of(0.5, -0.5, 0.5),
    V3::of(0.5, 0.5, -0.5),
    V3::of(0.5, 0.5, 0.5),
];

/// `RIM`: twenty-four points round each of a coin's two rims. Worked out once with `cos` and `sin` and rounded, so every
/// machine holds the same points.
fn rim() -> &'static [V3] {
    static RIM: OnceLock<Vec<V3>> = OnceLock::new();
    RIM.get_or_init(|| {
        [-COIN_H, COIN_H]
            .into_iter()
            .flat_map(|z| (0u32..24).map(move |i| (f64::from(i) * PI / 12.0, z)))
            .map(|(a, z)| V3::of(COIN_R * cos(a), COIN_R * sin(a), z).rounded_to(6))
            .collect()
    })
}

/// `run(toss)`: the opening roll's two dice played out to rest. A throw that is not usable lies where it was put.
#[must_use]
pub fn run_throw(toss: &DiceThrow) -> Run {
    if !toss.valid() {
        let poses = [0.0_f64, 1.0]
            .map(|i| Pose { p: V3::of(ARENA_W / 2.0 + (i - 0.5) * 1.6, ARENA_D / 2.0, 0.5), q: Quat::IDENTITY })
            .to_vec();
        return Run { frames: vec![Frame { t: 0.0, dice: poses }], up: vec![faces::PZ, faces::PZ], settled: true };
    }
    play(toss.dice.iter().map(|d| Body::of(d, Shape::Die, INNER)).collect())
}

/// `run(shape, start, reach)`: one thing thrown on its own, the table's die or coin.
#[must_use]
pub fn run(shape: Shape, start: &DieStart, reach: f64) -> Run {
    if !start.numbers().iter().all(|n| n.is_finite()) {
        let pose = Pose { p: V3::of(ARENA_W / 2.0, ARENA_D / 2.0, shape.rest_z()), q: Quat::IDENTITY };
        return Run { frames: vec![Frame { t: 0.0, dice: vec![pose] }], up: vec![up_of(shape, pose.q)], settled: true };
    }
    let far = if reach.is_finite() { coerce_in(reach, INNER, ACROSS) } else { INNER };
    play(vec![Body::of(start, shape, far)])
}

fn play(mut bodies: Vec<Body>) -> Run {
    let mut frames = vec![Frame { t: 0.0, dice: bodies.iter().map(Body::pose).collect() }];
    let steps = double_to_int(MAX_TIME / DT);
    let mut settled = false;
    let mut step = 0;
    let mut contacts = Vec::new();
    while step < steps {
        one_step(&mut bodies, &mut contacts);
        step += 1;
        if step % FRAME_EVERY == 0 {
            frames.push(Frame { t: f64::from(step) * DT, dice: bodies.iter().map(Body::pose).collect() });
        }
        if bodies.iter().all(|b| b.quiet >= QUIET_TIME) {
            settled = true;
            break;
        }
    }
    let end = |frames: &[Frame]| frames[frames.len() - 1].t;
    if step % FRAME_EVERY != 0 {
        frames.push(Frame { t: end(&frames) + FRAME_DT, dice: bodies.iter().map(Body::pose).collect() });
    }
    // Exactly flat, apart, inside the walls; blended in over a few frames.
    let last = frames[frames.len() - 1].dice.clone();
    let shapes: Vec<Shape> = bodies.iter().map(|b| b.shape).collect();
    let laid: Vec<Pose> = last.iter().zip(&shapes).map(|(pose, shape)| flatten_as(*shape, pose)).collect();
    let flat = separate(&laid, &shapes, bodies[0].reach);
    for k in 1..=BLEND_FRAMES {
        let s = f64::from(k) / f64::from(BLEND_FRAMES);
        let dice = last
            .iter()
            .zip(&flat)
            .map(|(a, b)| Pose { p: a.p.plus(b.p.minus(a.p).times(s)), q: Quat::nlerp(a.q, b.q, s) })
            .collect();
        frames.push(Frame { t: end(&frames) + FRAME_DT, dice });
    }
    // The blend's last frame is the rest pose itself, bit for bit.
    let up = flat.iter().zip(&shapes).map(|(pose, shape)| up_of(*shape, pose.q)).collect();
    if let Some(frame) = frames.last_mut() {
        frame.dice = flat;
    }
    Run { frames, up, settled }
}

fn one_step(bodies: &mut [Body], contacts: &mut Vec<Contact>) {
    for b in bodies.iter_mut() {
        b.v = b.v.plus(V3::of(0.0, 0.0, -GRAVITY * DT));
        b.grounded = false;
    }
    contacts.clear();
    for i in 0..bodies.len() {
        boundaries(bodies, i, contacts);
    }
    if bodies.len() == 2 && bodies.iter().all(|b| b.shape == Shape::Die) {
        between(bodies, contacts);
    }
    for _ in 0..PASSES {
        for c in contacts.iter_mut() {
            solve(bodies, c);
        }
    }
    for b in bodies.iter_mut() {
        let mut w = b.w.times(1.0 - AIR_DAMP * DT);
        let mut v = b.v;
        if b.grounded {
            w = w.times(1.0 - ROLL_DAMP * DT);
            let slide = 1.0 - SLIDE_DAMP * DT;
            v = V3::of(v.x * slide, v.y * slide, v.z);
        }
        b.v = v;
        b.w = w;
        b.p = b.p.plus(b.v.times(DT));
        b.q = b.q.integrate(b.w, DT);
        let still =
            b.grounded && b.v.length() < QUIET_V && b.w.length() < QUIET_W && tilt_of(b.shape, b.q) < QUIET_TILT;
        b.quiet = if still { b.quiet + DT } else { 0.0 };
    }
}

/// `boundaries`: the table and the four walls against each corner, the walls reaching [`AHEAD`] out, so a corner flung at
/// one is met before it crosses.
fn boundaries(bodies: &mut [Body], i: usize, out: &mut Vec<Contact>) {
    let (p, q, reach) = (bodies[i].p, bodies[i].q, bodies[i].reach);
    for corner in bodies[i].shape.points() {
        let r = q.rotate(*corner);
        let at = p.plus(r);
        if at.z < 0.0 {
            bodies[i].grounded = true;
            out.push(contact(bodies, (i, None), (r, V3::ZERO), V3::UP, -at.z, (TABLE_BOUNCE, TABLE_FRICTION)));
        }
        let mut wall = |n: V3, depth: f64| {
            out.push(contact(bodies, (i, None), (r, V3::ZERO), n, depth, (WALL_BOUNCE, WALL_FRICTION)));
        };
        if at.x < AHEAD {
            wall(V3::of(1.0, 0.0, 0.0), -at.x);
        }
        if at.x > ARENA_W - AHEAD {
            wall(V3::of(-1.0, 0.0, 0.0), at.x - ARENA_W);
        }
        if at.y < -reach + AHEAD {
            wall(V3::of(0.0, 1.0, 0.0), -reach - at.y);
        }
        if at.y > ARENA_D - AHEAD {
            wall(V3::of(0.0, -1.0, 0.0), at.y - ARENA_D);
        }
    }
}

/// `between`: the two dice against each other, corners inside the other cube and the inscribed spheres.
fn between(bodies: &[Body], out: &mut Vec<Contact>) {
    let d = bodies[0].p.minus(bodies[1].p);
    let dist = d.length();
    if dist > 1.8 {
        return;
    }
    corners(bodies, 0, 1, out);
    corners(bodies, 1, 0, out);
    if dist < 1.0 {
        let n = if dist > 1e-9 { d.times(1.0 / dist) } else { V3::UP };
        let mid = bodies[1].p.plus(n.times(dist / 2.0));
        let arms = (mid.minus(bodies[0].p), mid.minus(bodies[1].p));
        out.push(contact(bodies, (0, Some(1)), arms, n, 1.0 - dist, (DICE_BOUNCE, DICE_FRICTION)));
    }
}

/// `corners(a, b)`: `a`'s corners inside `b`, each pushed out through `b`'s nearest face.
fn corners(bodies: &[Body], a: usize, b: usize, out: &mut Vec<Contact>) {
    for corner in &CORNERS {
        let ra = bodies[a].q.rotate(*corner);
        let at = bodies[a].p.plus(ra);
        let rb = at.minus(bodies[b].p);
        let local = bodies[b].q.unrotate(rb);
        let (px, py, pz) = (0.5 - local.x.abs(), 0.5 - local.y.abs(), 0.5 - local.z.abs());
        if px <= 0.0 || py <= 0.0 || pz <= 0.0 {
            continue;
        }
        let side = |v: f64| if v >= 0.0 { 1.0 } else { -1.0 };
        let (depth, normal) = if px <= py && px <= pz {
            (px, V3::of(side(local.x), 0.0, 0.0))
        } else if py <= pz {
            (py, V3::of(0.0, side(local.y), 0.0))
        } else {
            (pz, V3::of(0.0, 0.0, side(local.z)))
        };
        let n = bodies[b].q.rotate(normal);
        out.push(contact(bodies, (a, Some(b)), (ra, rb), n, depth, (DICE_BOUNCE, DICE_FRICTION)));
    }
}

fn relative(bodies: &[Body], a: usize, b: Option<usize>, ra: V3, rb: V3) -> V3 {
    let speed = |i: usize, r: V3| bodies[i].v.plus(bodies[i].w.cross(r));
    speed(a, ra).minus(b.map_or(V3::ZERO, |b| speed(b, rb)))
}

fn mass(bodies: &[Body], a: usize, b: Option<usize>, ra: V3, rb: V3, d: V3) -> f64 {
    let of = |i: usize, r: V3| {
        let arm = r.cross(d);
        (bodies[i].shape.inv_inertia(), arm.dot(arm))
    };
    let (inertia, square) = of(a, ra);
    let mut k = INV_MASS + inertia * square;
    if let Some(b) = b {
        let (inertia, square) = of(b, rb);
        k += INV_MASS + inertia * square;
    }
    k
}

/// One contact made: which bodies, their arms to it, the way out, how deep, its bounce and its friction.
fn contact(
    bodies: &[Body],
    (a, b): (usize, Option<usize>),
    (ra, rb): (V3, V3),
    n: V3,
    depth: f64,
    (bounce, mu): (f64, f64),
) -> Contact {
    let vn = relative(bodies, a, b, ra, rb).dot(n);
    let bouncing = if vn < -BOUNCE_FLOOR { -bounce * vn } else { 0.0 };
    // Apart by -depth: it may close that gap this step and no more, unless it would cross it this step, when it is an
    // impact now and bounces as one. Touching: the bounce, or the push out.
    let arriving = depth < 0.0 && vn * DT < depth;
    let target = if depth >= 0.0 {
        greater(bouncing, BIAS / DT * at_least(depth - SLOP, 0.0))
    } else if arriving {
        greater(bouncing, depth / DT)
    } else {
        depth / DT
    };
    let t1 = (if n.z.abs() < 0.9 { V3::UP } else { V3::of(1.0, 0.0, 0.0) }).cross(n).normalized();
    let t2 = n.cross(t1);
    let along = |d: V3| mass(bodies, a, b, ra, rb, d);
    Contact {
        a,
        b,
        ra,
        rb,
        n,
        t1,
        t2,
        target,
        mu: if depth < 0.0 && !arriving { 0.0 } else { mu },
        kn: along(n),
        k1: along(t1),
        k2: along(t2),
        jn: 0.0,
        j1: 0.0,
        j2: 0.0,
    }
}

/// `coerceAtLeast`: what is no number stays none.
fn at_least(x: f64, low: f64) -> f64 {
    if x < low { low } else { x }
}

/// `maxOf` of two: what is no number wins, where `f64::max` would let it go.
fn greater(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) }
}

fn apply(bodies: &mut [Body], c: &Contact, j: V3) {
    let a = &mut bodies[c.a];
    a.v = a.v.plus(j.times(INV_MASS));
    a.w = a.w.plus(c.ra.cross(j).times(a.shape.inv_inertia()));
    let Some(b) = c.b else { return };
    let b = &mut bodies[b];
    b.v = b.v.minus(j.times(INV_MASS));
    b.w = b.w.minus(c.rb.cross(j).times(b.shape.inv_inertia()));
}

#[allow(clippy::float_cmp)] // Kotlin's own test: an impulse that did not change is not applied.
fn solve(bodies: &mut [Body], c: &mut Contact) {
    // Along the normal: never pulling, at least the bounce or the push out.
    let vn = relative(bodies, c.a, c.b, c.ra, c.rb).dot(c.n);
    let old = c.jn;
    c.jn = at_least(old + (c.target - vn) / c.kn, 0.0);
    let dn = c.jn - old;
    if dn != 0.0 {
        apply(bodies, c, c.n.times(dn));
    }
    // Along the surface: friction, bounded by the normal impulse.
    let limit = c.mu * c.jn;
    let v1 = relative(bodies, c.a, c.b, c.ra, c.rb).dot(c.t1);
    let o1 = c.j1;
    c.j1 = coerce_in(o1 - v1 / c.k1, -limit, limit);
    if c.j1 != o1 {
        apply(bodies, c, c.t1.times(c.j1 - o1));
    }
    let v2 = relative(bodies, c.a, c.b, c.ra, c.rb).dot(c.t2);
    let o2 = c.j2;
    c.j2 = coerce_in(o2 - v2 / c.k2, -limit, limit);
    if c.j2 != o2 {
        apply(bodies, c, c.t2.times(c.j2 - o2));
    }
}

/// `upOf(shape, q)`: the die's face on top; the coin's 0 when its first face is up, 1 when it is down.
#[must_use]
pub fn up_of(shape: Shape, q: Quat) -> usize {
    match shape {
        Shape::Die => faces::up_face(q),
        Shape::Coin => usize::from(q.rotate(V3::UP).z < 0.0),
    }
}

fn tilt_of(shape: Shape, q: Quat) -> f64 {
    match shape {
        Shape::Die => faces::tilt(q),
        Shape::Coin => 1.0 - q.rotate(V3::UP).z.abs(),
    }
}

/// `flatten(shape, pose)`: set down flat, the die on its nearest face and the coin on whichever face is down.
#[must_use]
pub fn flatten_as(shape: Shape, pose: &Pose) -> Pose {
    match shape {
        Shape::Die => flatten(pose),
        Shape::Coin => {
            let axis = pose.q.rotate(V3::UP).normalized();
            let turn = Quat::between(axis, if axis.z >= 0.0 { V3::UP } else { V3::UP.neg() });
            Pose { p: V3::of(pose.p.x, pose.p.y, COIN_H), q: turn.times(pose.q).normalized() }
        }
    }
}

/// `flatten(pose)`: set down exactly on its nearest face, keeping which way it faces.
fn flatten(pose: &Pose) -> Pose {
    let up = faces::up_face(pose.q);
    let turn = Quat::between(pose.q.rotate(faces::NORMALS[up]).normalized(), V3::UP);
    Pose { p: V3::of(pose.p.x, pose.p.y, 0.5), q: turn.times(pose.q).normalized() }
}

/// `footprint(pose)`: a flat die's middle and its two half-edges along the table.
#[must_use]
pub fn footprint(pose: &Pose) -> (V3, V3, V3) {
    let (u, v) = faces::axes(faces::up_face(pose.q));
    let (hu, hv) = (pose.q.rotate(u).times(0.5), pose.q.rotate(v).times(0.5));
    (V3::of(pose.p.x, pose.p.y, 0.0), V3::of(hu.x, hu.y, 0.0), V3::of(hv.x, hv.y, 0.0))
}

/// `overlap(a, b)`: how deep two flat dice's footprints overlap, and the direction to part them; `None` when they do not.
#[must_use]
pub fn overlap(a: &Pose, b: &Pose) -> Option<(f64, V3)> {
    let (ca, ua, va) = footprint(a);
    let (cb, ub, vb) = footprint(b);
    let mut best = f64::MAX;
    let mut axis = V3::ZERO;
    for raw in [ua, va, ub, vb] {
        let n = raw.normalized();
        let ha = ua.dot(n).abs() + va.dot(n).abs();
        let hb = ub.dot(n).abs() + vb.dot(n).abs();
        let d = cb.minus(ca).dot(n);
        let o = ha + hb - d.abs();
        if o <= 0.0 {
            return None;
        }
        if o < best {
            best = o;
            axis = if d >= 0.0 { n } else { n.neg() };
        }
    }
    Some((best, axis))
}

#[allow(clippy::manual_midpoint)] // Kotlin's own sum: half the depth and a hair, not a middle.
/// `separate`: flat dice moved apart, and inside the walls, until neither footprint overlaps the other.
fn separate(poses: &[Pose], shapes: &[Shape], reach: f64) -> Vec<Pose> {
    if shapes.iter().any(|s| *s != Shape::Die) {
        return poses
            .iter()
            .zip(shapes)
            .map(|(p, s)| if *s == Shape::Coin { inside_coin(p, reach) } else { inside(p, reach) })
            .collect();
    }
    let mut ps: Vec<Pose> = poses.iter().map(|p| inside(p, reach)).collect();
    if ps.len() != 2 {
        return ps;
    }
    let moved = |p: &Pose, to: V3| inside(&Pose { p: to, q: p.q }, reach);
    for _ in 0..12 {
        let Some((depth, axis)) = overlap(&ps[0], &ps[1]) else { return ps };
        let half = axis.times((depth + 0.02) / 2.0);
        ps = vec![moved(&ps[0], ps[0].p.minus(half)), moved(&ps[1], ps[1].p.plus(half))];
    }
    // Against a wall both may be pushed back together: part them along the wall instead.
    let dx = if ps[0].p.x <= ps[1].p.x { -1.0 } else { 1.0 };
    let by = V3::of(dx * 0.8, 0.0, 0.0);
    vec![moved(&ps[0], ps[0].p.plus(by)), moved(&ps[1], ps[1].p.minus(by))]
}

fn inside_coin(pose: &Pose, reach: f64) -> Pose {
    let x = coerce_in(pose.p.x, COIN_R, ARENA_W - COIN_R);
    Pose { p: V3::of(x, coerce_in(pose.p.y, -reach + COIN_R, ARENA_D - COIN_R), COIN_H), q: pose.q }
}

fn inside(pose: &Pose, reach: f64) -> Pose {
    let (_, u, v) = footprint(pose);
    let hx = u.x.abs() + v.x.abs();
    let hy = u.y.abs() + v.y.abs();
    let x = coerce_in(pose.p.x, hx, ARENA_W - hx);
    Pose { p: V3::of(x, coerce_in(pose.p.y, -reach + hy, ARENA_D - hy), 0.5), q: pose.q }
}
