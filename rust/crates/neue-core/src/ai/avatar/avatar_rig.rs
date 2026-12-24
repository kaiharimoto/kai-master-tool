//! `core/ai/avatar/AvatarRig.kt`: Ai's face, alive, frame by frame: every eye point, the head's hop and lean and each
//! mark's fade ease toward the face it wears; it blinks at random, follows the pointer or lets the eyes drift. Seeded, so
//! the same blinks come every time.
//!
//! Parity lane: `avatar-rig`.

use super::avatar_geometry::{EYE_L, EYE_R};
use super::avatar_marks::{self as layout, MarkShape};
use super::expression::{BodyPose, Expression, Pose, sn};
use super::eye_shape::{Outline, POINTS, target};
use crate::kotlin::floats::{PI, TAU, at_most, coerce, cos, exp, fract, hypot, max, min, of, pow, sin};
use crate::kotlin::random::Random;

/// `Mark`: one mark as drawn this frame: its shape, where its origin sits, turned `rot` degrees, `scale` times its size.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Mark {
    pub shape: MarkShape,
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub scale: f32,
    pub alpha: f32,
}

/// `MarkList`: a reusable run of marks, drawn in order, never more than it was made for.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkList {
    marks: Vec<Mark>,
    capacity: usize,
}

impl MarkList {
    /// Room for `capacity` marks.
    pub(crate) fn new(capacity: usize) -> Self {
        Self { marks: Vec::with_capacity(capacity), capacity }
    }

    /// The marks, in the order they are drawn.
    #[must_use]
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub(crate) fn clear(&mut self) {
        self.marks.clear();
    }

    /// `add`: one more, unless it would not show or there is no more room.
    pub(crate) fn add(&mut self, shape: MarkShape, x: f32, y: f32, scale: f32, alpha: f32, rot: f32) {
        if alpha < 0.005 || scale <= 0.0 || self.marks.len() == self.capacity {
            return;
        }
        self.marks.push(Mark { shape, x, y, rot, scale, alpha: at_most(alpha, 1.0) });
    }
}

/// `AvatarFrame`: everything the drawing needs for one frame, in reference pixels. The head, its eyes and `fx` are drawn
/// inside the head's transform (translate by `bx`, `by`, lean `rot` degrees about the pivot, squash by `sx`, `sy` about
/// it); `behind`, `front` and `top` are drawn in the view as they are.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct AvatarFrame {
    pub bx: f32,
    pub by: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub eye_l: Outline,
    pub eye_r: Outline,
    pub stroke_l: f32,
    pub stroke_r: f32,
    pub veins: f32,
    /// The comet's dots on the far side of the head.
    pub behind: MarkList,
    pub fx: MarkList,
    pub front: MarkList,
    /// Sparkles and z's, above everything.
    pub top: MarkList,
}

/// `AvatarRig`: see the file. Its small form (`glyph`, under 40 dp) has no net and no marks, and eyes at 1.1 times;
/// `still` is reduced motion: each face's still pose, no blinking, no drift.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct AvatarRig {
    glyph: bool,
    /// Reduced motion.
    pub still: bool,
    expression: Expression,
    clock: f32,
    since: f32,
    random: Random,
    goal: Pose,
    now: Pose,
    begun: bool,
    eyes: [Outline; 2],
    strokes: [f32; 2],
    blinks: [f32; 4],
    next_blink: f32,
    comet: f32,
    drift_x: f32,
    drift_y: f32,
    drift_until: f32,
    pointer_x: f32,
    pointer_y: f32,
    pointer_at: f32,
    turned: f32,
    frame: AvatarFrame,
    lively: bool,
    blink_shut: f32,
}

impl AvatarRig {
    /// A rig for `seed`, wearing Idle.
    #[must_use]
    pub fn new(glyph: bool, seed: i32, still: bool) -> Self {
        let mut random = Random::new(i64::from(seed));
        let comet = random.next_float() * TAU;
        let next_blink = between(&mut random, 0.8, 4.0);
        let frame = AvatarFrame {
            bx: 0.0,
            by: 0.0,
            rot: 0.0,
            sx: 1.0,
            sy: 1.0,
            eye_l: [0.0; 2 * POINTS],
            eye_r: [0.0; 2 * POINTS],
            stroke_l: 0.0,
            stroke_r: 0.0,
            veins: 1.0,
            behind: MarkList::new(9),
            fx: MarkList::new(24),
            front: MarkList::new(9),
            top: MarkList::new(9),
        };
        Self {
            glyph,
            still,
            expression: Expression::Idle,
            clock: 0.0,
            since: 0.0,
            random,
            goal: Pose::default(),
            now: Pose::default(),
            begun: false,
            eyes: [[0.0; 2 * POINTS]; 2],
            strokes: [0.0; 2],
            blinks: [-99.0; 4],
            next_blink,
            comet,
            drift_x: 0.0,
            drift_y: 0.0,
            drift_until: 0.0,
            pointer_x: f32::NAN,
            pointer_y: f32::NAN,
            pointer_at: -99.0,
            turned: -99.0,
            frame,
            lively: true,
            blink_shut: 0.0,
        }
    }

    /// `expression`: the face it wears.
    #[must_use]
    pub fn expression(&self) -> Expression {
        self.expression
    }

    /// `clock`: seconds since the rig began.
    #[must_use]
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// `frame`: the last frame stepped.
    #[must_use]
    pub fn frame(&self) -> &AvatarFrame {
        &self.frame
    }

    /// `lively`: whether the next frame is wanted soon. Otherwise only a slow breath moves, and the face's loop may step it
    /// less often. The pointer never makes it lively.
    #[must_use]
    pub fn lively(&self) -> bool {
        self.lively
    }

    /// `blinkShut`: how shut the eyes are this frame with a blink, 0 open to 1 shut.
    #[must_use]
    pub fn blink_shut(&self) -> f32 {
        self.blink_shut
    }

    /// `show`: wear `e` from now; the same face again changes nothing, so its loop carries on.
    pub fn show(&mut self, e: Expression) {
        if e == self.expression {
            return;
        }
        self.expression = e;
        self.since = self.clock;
    }

    /// `worn`: how long the current face has been worn.
    #[must_use]
    pub fn worn(&self) -> f32 {
        self.clock - self.since
    }

    /// `step`: one frame, `dt` seconds after the last. The pointer, if there is one, is at (`px`, `py`) pixels from the
    /// avatar's middle, drawn `size` pixels wide; NaN when it is out of reach, and the eyes wander by themselves.
    pub fn step(&mut self, dt: f32, px: f32, py: f32, size: f32) -> &AvatarFrame {
        let d = coerce(dt, 0.0, 0.05);
        self.clock += d;
        let e = self.expression;
        let t = self.clock - self.since;
        self.goal = e.pose(if self.still { None } else { Some(t) });
        if !self.still && e.gazes() && !self.goal.no_gaze {
            self.gaze(px, py, size);
        }
        let snap = !self.begun || self.still || d == 0.0;
        let eye = 1.0 - exp(-d / TAU_EYE);
        if snap {
            self.now = self.goal;
            self.begun = true;
        } else {
            self.now.l.ease(&self.goal.l, eye);
            self.now.r.ease(&self.goal.r, eye);
            self.now.b.ease(&self.goal.b, 1.0 - exp(-d / TAU_MOVE), 1.0 - exp(-d / TAU_FADE));
        }
        let a = if snap { 1.0 } else { eye };
        let scale = if self.glyph { GLYPH_EYES } else { 1.0 };
        for (i, (base, pose)) in [(&EYE_L, self.goal.l), (&EYE_R, self.goal.r)].into_iter().enumerate() {
            let (aim, placed) = target(&pose, base, scale);
            for (p, to) in self.eyes[i].iter_mut().zip(aim) {
                *p += (to - *p) * a;
            }
            let (least, more): (f32, f32) = if self.glyph { (2.4, 3.0) } else { (1.6, 2.6) };
            let sw = K * (least + more * (1.0 - placed.open));
            self.strokes[i] += (sw - self.strokes[i]) * a;
        }
        let blink: f32 = if !self.still && e.blinks() {
            self.blink_amount()
        } else {
            self.blinks = [-99.0; 4];
            0.0
        };
        if !self.still {
            self.comet += d * TAU / layout::COMET_PERIOD;
        }
        self.render(blink, if self.still { 0.0 } else { t });
        self.blink_shut = blink;
        self.lively = self.clock - self.since < FACE_SETTLE
            || (!self.still
                && (!CALM.contains(&e) || self.clock - self.turned < TURN_SETTLE || (e.blinks() && self.blink_near())));
        &self.frame
    }

    /// `blinkNear`: a blink under way, or due before a calm step would come round.
    #[must_use]
    pub fn blink_near(&self) -> bool {
        if self.next_blink - self.clock < BLINK_LEAD {
            return true;
        }
        self.blinks.iter().any(|b| self.clock - b > -BLINK_LEAD && self.clock - b < BLINK_DURATION)
    }

    fn gaze(&mut self, px: f32, py: f32, size: f32) {
        if !px.is_nan() && (px != self.pointer_x || py != self.pointer_y) {
            self.pointer_x = px;
            self.pointer_y = py;
            self.pointer_at = self.clock;
        }
        let (gx, gy) = if !px.is_nan() && self.clock - self.pointer_at < GAZE_STALE {
            let dist = hypot(px, py) + 140.0 + size * 0.4;
            (px / dist, py / dist)
        } else {
            if self.clock > self.drift_until {
                if self.random.next_float() < 0.35 {
                    self.drift_x = 0.0;
                    self.drift_y = 0.0;
                } else {
                    self.drift_x = between(&mut self.random, -0.8, 0.8);
                    self.drift_y = between(&mut self.random, -0.6, 0.6);
                }
                self.drift_until = self.clock + between(&mut self.random, GAZE_DRIFT_MIN, GAZE_DRIFT_MAX);
                self.turned = self.clock;
            }
            (self.drift_x, self.drift_y)
        };
        self.goal.both(|eye, _| {
            eye.dx += gx * GAZE_X;
            eye.dy += gy * GAZE_Y;
        });
        self.goal.b.rot += gx * GAZE_LEAN * self.expression.lean();
        self.goal.b.bx += gx * GAZE_SHIFT;
    }

    /// 0 open to 1 shut: a blink every 2.5 to 6 seconds, one in five of them doubled.
    fn blink_amount(&mut self) -> f32 {
        if self.clock >= self.next_blink {
            self.start(self.clock);
            if self.random.next_float() < BLINK_DOUBLE {
                self.start(self.clock + 0.28);
            }
            self.next_blink = self.clock + between(&mut self.random, BLINK_MIN, BLINK_MAX);
        }
        let mut amount = 0.0;
        for b in self.blinks {
            let u = (self.clock - b) / BLINK_DURATION;
            if (0.0..=1.0).contains(&u) {
                amount = max(amount, sin(PI * u));
            }
        }
        amount
    }

    fn start(&mut self, at: f32) {
        // The oldest slot, or one that has finished.
        let mut slot = 0;
        for i in 0..self.blinks.len() {
            if self.blinks[i] < self.blinks[slot] {
                slot = i;
            }
        }
        self.blinks[slot] = at;
    }

    fn render(&mut self, blink: f32, t: f32) {
        let b = self.now.b;
        let f = &mut self.frame;
        f.bx = K * b.bx;
        f.by = K * b.by;
        f.rot = b.rot;
        f.sx = b.sx * (1.0 + (1.0 - b.sy) * 0.8);
        f.sy = b.sy;
        // A blink squashes the outline toward the eye's own axis, whatever face it wears.
        let mut widths = [0.0_f32; 2];
        for (i, (pose, base, out)) in
            [(self.now.l, &EYE_L, &mut f.eye_l), (self.now.r, &EYE_R, &mut f.eye_r)].into_iter().enumerate()
        {
            let cx = base.cx + K * pose.dx;
            let cy = base.cy + K * pose.dy;
            let tl = (base.tilt + pose.tilt) * PI / 180.0;
            let ca = cos(tl);
            let sa = sin(tl);
            let s = 1.0 - BLINK_SQUASH * blink;
            for (at, p) in out.chunks_exact_mut(2).zip(self.eyes[i].chunks_exact(2)) {
                let mut x = p[0] - cx;
                let mut y = p[1] - cy;
                if blink > 0.0 {
                    let u = x * ca + y * sa;
                    let v = (-x * sa + y * ca) * s;
                    x = u * ca - v * sa;
                    y = u * sa + v * ca;
                }
                at[0] = cx + x;
                at[1] = cy + y;
            }
            widths[i] = self.strokes[i] + if blink > 0.5 { K * 2.0 * blink } else { 0.0 };
        }
        [f.stroke_l, f.stroke_r] = widths;
        f.veins = coerce(b.vein, 0.0, 1.0);
        // The comet: behind the head on the top of its orbit, in front on the bottom.
        f.behind.clear();
        f.front.clear();
        let op = coerce(b.comet, 0.0, 1.0);
        if op >= 0.01 {
            let cr = layout::COMET_ROT * PI / 180.0;
            let big: f32 = if self.glyph { 1.8 } else { 1.0 };
            for k in 0..9 {
                let k = of(k);
                let a = self.comet - k * 0.13;
                let lx = layout::COMET_RX * cos(a);
                let ly = layout::COMET_RY * sin(a);
                let x = layout::COMET_X + lx * cos(cr) - ly * sin(cr);
                let y = layout::COMET_Y + lx * sin(cr) + ly * cos(cr);
                let list = if sin(a) < 0.0 { &mut f.behind } else { &mut f.front };
                list.add(MarkShape::Dot, x, y, 11.0 * big * (1.0 - k / 10.0), op * (1.0 - k / 9.5), 0.0);
            }
        }
        f.top.clear();
        f.fx.clear();
        if self.glyph {
            return;
        }
        let spark = coerce(b.spark, 0.0, 1.0);
        if spark > 0.0 {
            for s in layout::sparks() {
                let u = fract(t * 0.7 + s[3]);
                let k = pow(sin(PI * u), 2.0) * spark;
                if k > 0.01 {
                    f.top.add(MarkShape::Star, s[0], s[1], s[2] * k, 1.0, 45.0 * u);
                }
            }
        }
        let zzz = coerce(b.zzz, 0.0, 1.0);
        if zzz > 0.0 {
            for i in 0..3 {
                let u = fract(t / 2.6 + of(i) / 3.0);
                let (x, y) = (165.0 - u * 70.0, 92.0 - u * 100.0);
                f.top.add(MarkShape::Zed, x, y, 32.0 + u * 40.0, zzz * sin(PI * u), 0.0);
            }
        }
        marks(&b, t, &mut f.fx);
    }
}

fn between(random: &mut Random, a: f32, b: f32) -> f32 {
    a + random.next_float() * (b - a)
}

/// The manga marks, in the head's own space, so they ride its hops.
fn marks(b: &BodyPose, t: f32, fx: &mut MarkList) {
    let o = |v: f32| coerce(v, 0.0, 1.0);
    let pop = |v: f32| 1.0 - exp(-6.0 * v);
    // … three dots fill in one by one.
    if b.dots > 0.0 {
        let u = fract(t / 1.8);
        for (i, (x, y)) in layout::DOTS.into_iter().enumerate() {
            if u > of(i) * 0.22 {
                fx.add(MarkShape::ThinkDot, x, y, 10.0, o(b.dots), 0.0);
            }
        }
    }
    // A sweat drop slides down the side of the head.
    if b.sweat > 0.0 {
        let u = fract(t / 1.6);
        let alpha = o(b.sweat * (1.0 - u * 0.5));
        fx.add(MarkShape::Drop, layout::SWEAT_X, layout::SWEAT_Y + 12.0 * u, 15.0, alpha, 0.0);
    }
    if b.blush > 0.0 {
        let a = o(b.blush * (0.85 + 0.15 * sin(TAU * t / 1.4)));
        for (x, y) in [layout::BLUSH_L, layout::BLUSH_R] {
            fx.add(MarkShape::Blush, x, y, 1.0, a, 0.0);
        }
    }
    // Tears fall from the bottom of each eye.
    if b.tears > 0.0 {
        for i in 0..6 {
            let (eye, dir) = if i < 3 { (&EYE_L, -1.0_f32) } else { (&EYE_R, 1.0) };
            let u = fract(t / 1.1 + of(i % 3) / 3.0);
            let x = eye.cx + dir * (10.0 + 14.0 * u);
            let y = eye.cy + eye.ry * 0.8 + 80.0 * u;
            fx.add(MarkShape::Drop, x, y, 8.0 + 3.0 * u, o(b.tears * (1.0 - u * 0.8)), 0.0);
        }
    }
    // The sleep bubble swells and shrinks with the breath, from the flat of the ring.
    if b.bubble > 0.0 {
        let breath = 0.5 + 0.5 * sn(t, 4.2, 0.0);
        let r = 6.0 + 30.0 * breath;
        let (x, y) = layout::mouth();
        fx.add(MarkShape::Bubble, x + r * 0.9, y + r * 0.35, r * o(b.bubble), o(b.bubble), 0.0);
    }
    // ! and ? pop in above the head, then bob.
    let bob = 4.0 * sin(TAU * t / 1.2);
    let (mark_x, mark_y) = (layout::MARK_X, layout::MARK_Y);
    if b.excl > 0.0 {
        fx.add(MarkShape::Exclaim, mark_x, mark_y + bob, 0.4 + 0.6 * pop(b.excl), o(b.excl), 8.0);
    }
    if b.quest > 0.0 {
        let rot = 8.0 * sin(TAU * t / 2.4);
        fx.add(MarkShape::Question, mark_x, mark_y + bob, 0.4 + 0.6 * pop(b.quest), o(b.quest), rot);
    }
    // The anger mark throbs.
    if b.anger > 0.0 {
        let scale = 3.6 * (1.0 + 0.18 * max(0.0, sin(TAU * t / 0.7)));
        fx.add(MarkShape::Anger, mark_x, mark_y - 10.0, scale, o(b.anger), 0.0);
    }
    // ♪ floats up and away.
    if b.note > 0.0 {
        let u = fract(t / 1.8);
        let alpha = o(b.note * min(1.0, 2.2 * sin(PI * u)));
        let (x, y) = (layout::NOTE_X - 16.0 * u, layout::NOTE_Y - 34.0 * u);
        fx.add(MarkShape::Note, x, y, 1.0, alpha, -12.0 + 10.0 * sin(TAU * u));
    }
    // ☆ flies out of the wink.
    let star = o(b.starpop);
    if star > 0.02 {
        let x = layout::STAR_FROM_X + (layout::STAR_TO_X - layout::STAR_FROM_X) * star;
        let y = layout::STAR_FROM_Y + (layout::STAR_TO_Y - layout::STAR_FROM_Y) * star;
        fx.add(MarkShape::Star, x, y, 8.0 + 16.0 * star, min(1.0, 1.6 - star), 90.0 * star);
    }
    // ♡ drift up.
    if b.hearts > 0.0 {
        for (i, (x, y)) in layout::HEARTS.into_iter().enumerate() {
            let u = fract(t / 2.2 + of(i) / 2.0);
            let alpha = o(b.hearts * min(1.0, 2.0 * sin(PI * u)));
            fx.add(MarkShape::Heart, x + 8.0 * sin(TAU * u * 2.0), y - 64.0 * u, 12.0 + 6.0 * u, alpha, 0.0);
        }
    }
}

/// Reference pixels per rig unit, so every pose number keeps the first mockup's scale.
pub const K: f32 = 2.0;
/// Seconds an eye's ease takes.
pub const TAU_EYE: f32 = 0.075;
/// Seconds the head's ease takes.
pub const TAU_MOVE: f32 = 0.15;
/// Seconds a mark's fade takes.
pub const TAU_FADE: f32 = 0.3;
/// A blink's length.
pub const BLINK_DURATION: f32 = 0.17;
/// The least wait between blinks.
pub const BLINK_MIN: f32 = 2.5;
/// The most.
pub const BLINK_MAX: f32 = 6.0;
/// How often a blink is doubled.
pub const BLINK_DOUBLE: f32 = 0.2;
/// How far a blink squashes the eye.
pub const BLINK_SQUASH: f32 = 0.94;
/// How far a look moves the eyes across, in rig units.
pub const GAZE_X: f32 = 4.5;
/// How far it moves them down.
pub const GAZE_Y: f32 = 4.0;
/// How far a look leans the head, in degrees.
pub const GAZE_LEAN: f32 = 2.5;
/// How far it shifts the head.
pub const GAZE_SHIFT: f32 = 1.5;
/// Seconds a pointer that rests is looked at.
pub const GAZE_STALE: f32 = 3.0;
/// The least a drift holds.
pub const GAZE_DRIFT_MIN: f32 = 1.2;
/// The most.
pub const GAZE_DRIFT_MAX: f32 = 3.2;
/// The small form's eyes, times their size.
pub const GLYPH_EYES: f32 = 1.1;

/// `CALM`: the faces whose own motion is a slow breath: worn at rest, so stepped less often once settled.
pub const CALM: [Expression; 3] = [Expression::Idle, Expression::Sad, Expression::Sleeping];

/// Seconds a new face takes to ease in: five of its slowest fade.
pub const FACE_SETTLE: f32 = 5.0 * TAU_FADE;

/// Seconds the eyes and head take to reach a new place to look: about five of the head's own ease.
pub const TURN_SETTLE: f32 = 0.7;

/// How far ahead of a blink the face wakes to every frame: more than a calm step and its frame.
pub const BLINK_LEAD: f32 = 0.12;

/// Below this many dp the avatar is its glyph.
pub const GLYPH_BELOW_DP: f32 = 40.0;

/// `borders`: the sticker border's two widths in screen pixels for an avatar drawn at `u` pixels per reference pixel, dark
/// inside and white outside, and the white outline round the head. Each is a whole stroke width, half of it outside.
#[must_use]
pub fn borders(u: f32) -> (f32, f32, f32) {
    (2.0 * coerce(3.2 * u, 1.1, 3.5), 2.0 * coerce(6.4 * u, 2.2, 6.5), 2.0 * coerce(2.6 * u, 1.4, 3.0))
}
