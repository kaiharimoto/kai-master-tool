//! `core/ai/chessy/ChessyWarp.kt`: where a point of Chessy's sheet lands this frame, and how it is lit, in plain
//! arithmetic, so a mesh of each picture can be bent on any canvas. The head turns as a sphere (each layer by its depth),
//! tilts about her neck and breathes; hair swings from its roots.
//!
//! Parity lane: `chessy-warp`.

use super::chessy_pack::{ChessyPack, Pic, Sphere};
use super::chessy_rig::{ChessyFrame, SwingGroup};
use crate::kotlin::floats::{coerce, cos, float, max, min, pow, sin};
use crate::layout::Thrown;

/// `LayerPose`: how one picture moves this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerPose {
    /// Its depth in front of the head's surface (its share of the turn).
    pub off: f32,
    /// Moves as one piece with its anchor instead of bending.
    pub rigid: bool,
    /// The anchor, across.
    pub ax: f32,
    /// The anchor, down.
    pub ay: f32,
    /// Its swing across (sheet px), from `root_start` down over `root_len`: tips swing, roots stay.
    pub swing_x: f32,
    /// Its swing down.
    pub swing_y: f32,
    /// Where its roots end.
    pub root_start: f32,
    /// How far below that it swings whole.
    pub root_len: f32,
    /// A turn of its own about (`rcx`, `rcy`): an ear's twitch, the bell's swing, the tongue's.
    pub rot: f32,
    /// What it turns about, across.
    pub rcx: f32,
    /// What it turns about, down.
    pub rcy: f32,
    /// Its share of the breath.
    pub bob_share: f32,
    /// Sized about this x by `size_k` and moved down `size_dy` first (the closed smile).
    pub size_x: f32,
    /// Its size.
    pub size_k: f32,
    /// How far it is moved down.
    pub size_dy: f32,
}

impl Default for LayerPose {
    /// `reset`.
    fn default() -> Self {
        Self {
            off: 0.0,
            rigid: false,
            ax: 0.0,
            ay: 0.0,
            swing_x: 0.0,
            swing_y: 0.0,
            root_start: -1e5,
            root_len: 1.0,
            rot: 0.0,
            rcx: 0.0,
            rcy: 0.0,
            bob_share: 0.4,
            size_x: 0.0,
            size_k: 1.0,
            size_dy: 0.0,
        }
    }
}

/// `GROW`: how much larger than the head its sphere is.
pub const GROW: f32 = 1.18;

/// `BOB`: the breath's share a layer takes (the head 0.4).
#[must_use]
pub fn bob_of(layer: &str) -> Option<f32> {
    match layer {
        "neck" | "bell" => Some(1.0),
        "lock-l" | "lock-r" => Some(0.8),
        "back" => Some(0.6),
        _ => None,
    }
}

/// `GROUP`: the pendulum a layer swings on.
#[must_use]
pub fn group_of(layer: &str) -> Option<SwingGroup> {
    match layer {
        "side-l" | "side-r" | "bow-lo" | "bow-up" => Some(SwingGroup::Side),
        "lock-l" | "lock-r" => Some(SwingGroup::Curl),
        "back" => Some(SwingGroup::Back),
        _ => None,
    }
}

/// `CLIPPED`: the ribbons are clipped to the left side lock: they bend, sit and swing with it.
#[must_use]
pub fn clipped_to(layer: &str) -> Option<&'static str> {
    matches!(layer, "bow-lo" | "bow-up").then_some("side-l")
}

/// The first two numbers of a point.
fn point(at: &[f32]) -> Result<(f32, f32), Thrown> {
    match at {
        [x, y, ..] => Ok((*x, *y)),
        _ => Err(Thrown::IndexOutOfBounds),
    }
}

/// `pose`: a layer's pose this frame (`pic` its picture's box; `face` the face shown, for the tongue's root).
///
/// # Errors
///
/// An anchor or a tongue's root of fewer than two numbers, where Kotlin throws.
pub fn pose(
    pack: &ChessyPack,
    layer_id: &str,
    pic: Option<&Pic>,
    f: &ChessyFrame,
    face: &str,
) -> Result<LayerPose, Thrown> {
    let mut out = LayerPose::default();
    let layer = pack.layer(layer_id);
    let host = clipped_to(layer_id).and_then(|id| pack.layer(id));
    out.off = host.or(layer).map_or(0.0, |l| l.z);
    out.rigid = host.is_none() && layer.is_some_and(|l| l.rig == "rigid");
    if let Some(anchor) = layer.and_then(|l| l.anchor.as_ref()) {
        (out.ax, out.ay) = point(anchor)?;
    }
    out.bob_share = bob_of(layer_id).unwrap_or(0.4);
    if let Some(g) = group_of(layer_id) {
        out.swing_x = f.swing_x[g.ordinal()];
        out.swing_y = f.swing_y[g.ordinal()];
        // the ribbons' own pendulum on top of the lock's (their follow-through)
        if host.is_some() {
            out.swing_x += f.swing_x[SwingGroup::Bow.ordinal()];
            out.swing_y += f.swing_y[SwingGroup::Bow.ordinal()];
        }
        if let Some(b) = host.and_then(|h| h.pic.as_ref()).or(pic) {
            let (y, h) = (float(b.y), float(b.h));
            (out.root_start, out.root_len) = match g {
                SwingGroup::Curl if host.is_none() => (y, h),
                SwingGroup::Back if host.is_none() => (y + h * 0.45, h * 0.55),
                _ => (y + h * 0.22, h * 0.78),
            };
        }
    }
    match layer_id {
        "bell" => {
            out.rot = f.swing_x[SwingGroup::Bell.ordinal()];
            out.rcx = out.ax;
            out.rcy = pic.map_or(0.0, |p| float(p.y));
        }
        "tongue" => {
            if let Some(root) = pack.face(face).and_then(|f| f.tongue_root.as_ref()) {
                out.rot = f.swing_x[SwingGroup::Tongue.ordinal()];
                (out.rcx, out.rcy) = point(root)?;
            }
        }
        "ear-l" => {
            out.rot = -f.ear_l;
            (out.rcx, out.rcy) = (out.ax, out.ay);
        }
        "ear-r" => {
            out.rot = f.ear_r;
            (out.rcx, out.rcy) = (out.ax, out.ay);
        }
        _ => {}
    }
    Ok(out)
}

/// The head's turn moving a point: a sphere turning, the layer's depth adding to it below the eyes.
fn disp(px: f32, py: f32, off: f32, f: &ChessyFrame, s: &Sphere) -> (f32, f32) {
    let [cos_yaw, sin_yaw, cos_pitch, sin_pitch] = f.turns();
    let qx = (px - s.cx) / (s.rx * GROW);
    let qy = (py - s.cy) / (s.ry * GROW);
    let mut z = coerce(1.0 - (qx * qx + qy * qy), 0.0, 1.0);
    let t = coerce((py - 400.0) / 260.0, 0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    z *= 1.0 + off * t;
    (s.rx * sin_yaw * z + (px - s.cx) * (cos_yaw - 1.0), -s.ry * sin_pitch * z + (py - s.cy) * (cos_pitch - 1.0))
}

/// `place`: where sheet point (`x`, `y`) of a picture posed `p` lands this frame, her neck at `neck`.
#[must_use]
pub fn place((x, y): (f32, f32), p: &LayerPose, f: &ChessyFrame, s: &Sphere, neck: (f32, f32)) -> (f32, f32) {
    // sized and moved (the closed smile), then its own turn
    let mut px = p.size_x + (x - p.size_x) * p.size_k;
    let mut py = y + p.size_dy;
    if p.rot != 0.0 {
        (px, py) = turned((px, py), (p.rcx, p.rcy), p.rot);
    }
    // hair: tips swing, roots stay
    let w = coerce((y - p.root_start) / p.root_len, 0.0, 1.0);
    px += p.swing_x * w * w;
    py += p.swing_y * w * w;
    // the head's turn: a rigid piece moves with its anchor
    let d = if p.rigid { disp(p.ax, p.ay, p.off, f, s) } else { disp(px, py, p.off, f, s) };
    let mut q = (px + d.0, py + d.1);
    // its tilt about the neck, then the breath
    if f.roll != 0.0 {
        q = turned(q, neck, f.roll);
    }
    (q.0, q.1 + f.bob * p.bob_share)
}

fn turned((x, y): (f32, f32), (cx, cy): (f32, f32), by: f32) -> (f32, f32) {
    let dx = x - cx;
    let dy = y - cy;
    let c = cos(by);
    let sn = sin(by);
    (cx + dx * c - dy * sn, cy + dx * sn + dy * c)
}

/// `shade`: the light at sheet point (`x`, `y`): its normal on the head's sphere, turned with her, lit from the upper left;
/// a little darker on the side turned away. 1 is the picture as painted; it stays within about ±8 %.
#[must_use]
pub fn shade(x: f32, y: f32, f: &ChessyFrame, s: &Sphere) -> f32 {
    let qx = (x - s.cx) / (s.rx * GROW);
    let qy = (y - s.cy) / (s.ry * GROW);
    let r2 = qx * qx + qy * qy;
    let nz = max(0.0, 1.0 - min(r2, 1.0)).sqrt() + 0.15;
    let len = (qx * qx + qy * qy + nz * nz).sqrt();
    let (nx, ny, nz) = (qx / len, qy / len, nz / len);
    let [cy, sy, cp, sp] = f.turns();
    let x1 = nx * cy + nz * sy;
    let z1 = -nx * sy + nz * cy;
    let y2 = ny * cp - z1 * sp;
    let z2 = ny * sp + z1 * cp;
    let l = light();
    let lam = x1 * l[0] + y2 * l[1] + z2 * l[2];
    let rim = pow(1.0 - coerce(z2, 0.0, 1.0), 2.0) * if x1 >= 0.0 { 1.0 } else { 0.0 };
    1.0 + 0.10 * (lam - 0.62) - 0.05 * rim
}

fn light() -> [f32; 3] {
    let v = [-0.45_f32, -0.55, 0.70];
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|a| a / n)
}
