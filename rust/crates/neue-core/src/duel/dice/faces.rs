//! `core/duel/dice/DieFaces.kt`: a die's six faces and what is written on them.
//!
//! A face is its outward normal in the body's frame, and a *labelling* gives each face its number. The roll is decided
//! before the dice are thrown (the stamped values) and the throw is real physics; [`relabel`] joins them: once the
//! simulation has come to rest, the die is written on so that the face left on top carries the stamped number, and every
//! frame is drawn with that one labelling.
//!
//! Parity lane: `duel-die-faces`.

use super::math::{Quat, V3};

/// `PX`, and the five after it: each face's number in [`NORMALS`].
pub const PX: usize = 0;
/// `NX`.
pub const NX: usize = 1;
/// `PY`.
pub const PY: usize = 2;
/// `NY`.
pub const NY: usize = 3;
/// `PZ`.
pub const PZ: usize = 4;
/// `NZ`.
pub const NZ: usize = 5;

/// What is written on each of a die's faces.
pub type Label = [i32; 6];

/// `NORMALS`: each face's outward normal in the body's frame.
pub const NORMALS: [V3; 6] = [
    V3::of(1.0, 0.0, 0.0),
    V3::of(-1.0, 0.0, 0.0),
    V3::of(0.0, 1.0, 0.0),
    V3::of(0.0, -1.0, 0.0),
    V3::of(0.0, 0.0, 1.0),
    V3::of(0.0, 0.0, -1.0),
];

/// `STANDARD`: the die as it comes out of the box, 1 on top, 2 to the right, 3 away.
pub const STANDARD: Label = [2, 5, 3, 4, 1, 6];

/// `PIP_OFFSET`: how far from a face's middle its pips stand.
pub const PIP_OFFSET: f64 = 0.25;
/// `PIP_RADIUS`.
pub const PIP_RADIUS: f64 = 0.085;

/// `opposite(face)`.
#[must_use]
pub fn opposite(face: usize) -> usize {
    face ^ 1
}

/// `PROPER`: every proper labelling, the 24 turns of [`STANDARD`], in a fixed order.
#[must_use]
pub fn proper_labels() -> Vec<Label> {
    let mut out: Vec<Label> = Vec::with_capacity(24);
    for p in [[0usize, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        for sx in [1, -1] {
            for sy in [1, -1] {
                for sz in [1, -1] {
                    let signs = [sx, sy, sz];
                    // The matrix taking body axis i to signs[i] times axis p[i]: a turn only when its determinant is 1.
                    if parity(&p) * sx * sy * sz != 1 {
                        continue;
                    }
                    let mut label = [0; 6];
                    for (face, number) in STANDARD.iter().enumerate() {
                        let axis = face / 2;
                        let sign = if face % 2 == 0 { 1 } else { -1 };
                        let to = p[axis] * 2 + usize::from(sign * signs[axis] <= 0);
                        label[to] = *number;
                    }
                    if !out.contains(&label) {
                        out.push(label);
                    }
                }
            }
        }
    }
    out
}

fn parity(p: &[usize; 3]) -> i32 {
    let turned = [(0, 1), (0, 2), (1, 2)].iter().filter(|(i, j)| p[*i] > p[*j]).count();
    if turned % 2 == 0 { 1 } else { -1 }
}

/// `upFace(q)`: the face whose normal points most nearly up, for a die turned `q`; the first of two alike.
#[must_use]
pub fn up_face(q: Quat) -> usize {
    let mut best = (0, q.rotate(NORMALS[0]).z);
    for (face, n) in NORMALS.iter().enumerate().skip(1) {
        let z = q.rotate(*n).z;
        if z > best.1 {
            best = (face, z);
        }
    }
    best.0
}

/// `tilt(q)`: how far from flat a die turned `q` lies, 0 when it lies flat.
#[must_use]
pub fn tilt(q: Quat) -> f64 {
    1.0 - q.rotate(NORMALS[up_face(q)]).z
}

/// `proper(label)`: whether it is a proper die.
#[must_use]
pub fn proper(label: &Label) -> bool {
    proper_labels().contains(label)
}

/// `relabel(up, value, shown, seen, variety)`: the proper labelling that writes `value` on `up`, the face physics left on
/// top. Of the four that do, the one that keeps most of `shown`'s numbers on the faces in `seen`; ties go to the first after
/// `variety`. `None` where Kotlin refuses: a die shows 1 to 6.
#[must_use]
pub fn relabel(up: usize, value: i32, shown: &Label, seen: &[usize], variety: i32) -> Option<Label> {
    if !(1..=6).contains(&value) {
        return None;
    }
    let fits: Vec<Label> = proper_labels().into_iter().filter(|l| l.get(up) == Some(&value)).collect();
    let start = usize::try_from(variety.rem_euclid(i32::try_from(fits.len()).ok().filter(|n| *n > 0)?)).ok()?;
    let mut best: Option<(usize, Label)> = None;
    for i in 0..fits.len() {
        let label = fits[(start + i) % fits.len()];
        let kept = (0..6).filter(|f| seen.contains(f) && label[*f] == shown[*f]).count();
        if best.is_none_or(|(most, _)| kept > most) {
            best = Some((kept, label));
        }
    }
    best.map(|(_, label)| label)
}

/// `axes(face)`: the two axes along a face, in the body's frame.
#[must_use]
pub fn axes(face: usize) -> (V3, V3) {
    let (x, y, z) = (V3::of(1.0, 0.0, 0.0), V3::of(0.0, 1.0, 0.0), V3::of(0.0, 0.0, 1.0));
    match face {
        PX => (y, z),
        NX => (z, y),
        PY => (z, x),
        NY => (x, z),
        PZ => (x, y),
        _ => (y, x),
    }
}

/// `corners(face)`: a face's four corners in the body's frame, going round it.
#[must_use]
pub fn corners(face: usize) -> [V3; 4] {
    let n = NORMALS[face].times(0.5);
    let (u, v) = axes(face);
    let (hu, hv) = (u.times(0.5), v.times(0.5));
    [n.minus(hu).minus(hv), n.plus(hu).minus(hv), n.plus(hu).plus(hv), n.minus(hu).plus(hv)]
}

/// `pips(value)`: where the pips of a number sit on a face, in its two axes from -1/2 to 1/2.
#[must_use]
pub fn pips(value: i32) -> &'static [(f64, f64)] {
    const K: f64 = PIP_OFFSET;
    match value {
        1 => &[(0.0, 0.0)],
        2 => &[(-K, -K), (K, K)],
        3 => &[(-K, -K), (0.0, 0.0), (K, K)],
        4 => &[(-K, -K), (K, -K), (-K, K), (K, K)],
        5 => &[(-K, -K), (K, -K), (0.0, 0.0), (-K, K), (K, K)],
        6 => &[(-K, -K), (-K, 0.0), (-K, K), (K, -K), (K, 0.0), (K, K)],
        _ => &[],
    }
}

/// `pipAt(face, u, v)`: a pip's middle in the body's frame.
#[must_use]
pub fn pip_at(face: usize, u: f64, v: f64) -> V3 {
    let (au, av) = axes(face);
    NORMALS[face].times(0.5).plus(au.times(u)).plus(av.times(v))
}
