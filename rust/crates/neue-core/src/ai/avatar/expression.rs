//! `core/ai/avatar/Expression.kt`: Ai's twenty faces: a base pose each, a loop that plays over it with time, and a still
//! pose for reduced motion.
//!
//! Parity lane: `avatar-faces`.

use super::eye_shape::{EyeGlyph, EyePose};
use crate::kotlin::floats::{PI, TAU, coerce, cos, exp, float, float_to_int, fract, max, sin, smooth};

/// `BodyPose`: the whole head: where it has hopped to (`bx`, `by` in rig units), how far it leans (`rot`, degrees about the
/// chin) and squashes (`sx`, `sy`), how bright its net is (`vein`), and how much of each manga mark shows, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct BodyPose {
    pub bx: f32,
    pub by: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub vein: f32,
    pub comet: f32,
    pub zzz: f32,
    pub spark: f32,
    pub dots: f32,
    pub excl: f32,
    pub quest: f32,
    pub note: f32,
    pub sweat: f32,
    pub anger: f32,
    pub blush: f32,
    pub tears: f32,
    pub bubble: f32,
    pub starpop: f32,
    pub hearts: f32,
}

impl Default for BodyPose {
    /// `reset`.
    fn default() -> Self {
        Self {
            bx: 0.0,
            by: 0.0,
            rot: 0.0,
            sx: 1.0,
            sy: 1.0,
            vein: 1.0,
            comet: 0.0,
            zzz: 0.0,
            spark: 0.0,
            dots: 0.0,
            excl: 0.0,
            quest: 0.0,
            note: 0.0,
            sweat: 0.0,
            anger: 0.0,
            blush: 0.0,
            tears: 0.0,
            bubble: 0.0,
            starpop: 0.0,
            hearts: 0.0,
        }
    }
}

impl BodyPose {
    /// `ease`: the head's motion eases by `move_by`, the marks and the net by the slower `fade`.
    pub fn ease(&mut self, o: &Self, move_by: f32, fade: f32) {
        for (now, to) in [
            (&mut self.bx, o.bx),
            (&mut self.by, o.by),
            (&mut self.rot, o.rot),
            (&mut self.sx, o.sx),
            (&mut self.sy, o.sy),
        ] {
            *now += (to - *now) * move_by;
        }
        for (now, to) in [
            (&mut self.vein, o.vein),
            (&mut self.comet, o.comet),
            (&mut self.zzz, o.zzz),
            (&mut self.spark, o.spark),
            (&mut self.dots, o.dots),
            (&mut self.excl, o.excl),
            (&mut self.quest, o.quest),
            (&mut self.note, o.note),
            (&mut self.sweat, o.sweat),
            (&mut self.anger, o.anger),
            (&mut self.blush, o.blush),
            (&mut self.tears, o.tears),
            (&mut self.bubble, o.bubble),
            (&mut self.starpop, o.starpop),
            (&mut self.hearts, o.hearts),
        ] {
            *now += (to - *now) * fade;
        }
    }
}

/// `Pose`: a whole face: both eyes and the head.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    /// The left eye.
    pub l: EyePose,
    /// The right eye.
    pub r: EyePose,
    /// The head.
    pub b: BodyPose,
    /// Set by an expression that must not follow the pointer this moment (Waking, still drowsy).
    pub no_gaze: bool,
}

impl Pose {
    /// `both`: both eyes, the left one first; the side is -1 for the left and 1 for the right.
    pub(crate) fn both(&mut self, mut f: impl FnMut(&mut EyePose, f32)) {
        f(&mut self.l, -1.0);
        f(&mut self.r, 1.0);
    }
}

/// `Expression`: one of Ai's twenty faces, each a kaomoji.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Expression {
    Idle,
    Listening,
    Thinking,
    Working,
    Reading,
    Speaking,
    Found,
    Done,
    Waiting,
    Oops,
    Surprised,
    Wink,
    Sad,
    Sleeping,
    Waking,
    Delighted,
    Love,
    Shy,
    Angry,
    Crying,
}

impl Expression {
    /// `entries`.
    pub const ENTRIES: [Self; 20] = [
        Self::Idle,
        Self::Listening,
        Self::Thinking,
        Self::Working,
        Self::Reading,
        Self::Speaking,
        Self::Found,
        Self::Done,
        Self::Waiting,
        Self::Oops,
        Self::Surprised,
        Self::Wink,
        Self::Sad,
        Self::Sleeping,
        Self::Waking,
        Self::Delighted,
        Self::Love,
        Self::Shy,
        Self::Angry,
        Self::Crying,
    ];

    /// `id`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Thinking => "thinking",
            Self::Working => "working",
            Self::Reading => "reading",
            Self::Speaking => "speaking",
            Self::Found => "found",
            Self::Done => "done",
            Self::Waiting => "waiting",
            Self::Oops => "oops",
            Self::Surprised => "surprised",
            Self::Wink => "wink",
            Self::Sad => "sad",
            Self::Sleeping => "sleeping",
            Self::Waking => "waking",
            Self::Delighted => "delighted",
            Self::Love => "love",
            Self::Shy => "shy",
            Self::Angry => "angry",
            Self::Crying => "crying",
        }
    }

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Listening => "Listening",
            Self::Thinking => "Thinking",
            Self::Working => "Working",
            Self::Reading => "Reading",
            Self::Speaking => "Speaking",
            Self::Found => "Found it",
            Self::Done => "Done",
            Self::Waiting => "Waiting on you",
            Self::Oops => "Oops",
            Self::Surprised => "Surprised",
            Self::Wink => "Wink",
            Self::Sad => "Sad",
            Self::Sleeping => "Sleeping",
            Self::Waking => "Waking",
            Self::Delighted => "Delighted",
            Self::Love => "Love",
            Self::Shy => "Shy",
            Self::Angry => "Angry",
            Self::Crying => "Crying",
        }
    }

    /// `kaomoji`.
    #[must_use]
    pub fn kaomoji(self) -> &'static str {
        match self {
            Self::Idle => "(・_・)",
            Self::Listening => "(・ω・)",
            Self::Thinking => "(￣ヘ￣)…",
            Self::Working => "(｀・ω・´)ゞ",
            Self::Reading => "(・_・ )…",
            Self::Speaking => "(・o・)",
            Self::Found => "(ﾟ∀ﾟ)！",
            Self::Done => "(＾▽＾)♪",
            Self::Waiting => "(・・？)",
            Self::Oops => "(＞＜)",
            Self::Surprised => "(⊙_⊙)！",
            Self::Wink => "(＾_−)☆",
            Self::Sad => "(´・ω・｀)",
            Self::Sleeping => "(－_－)zzZ",
            Self::Waking => "(・_・)！",
            Self::Delighted => "(★▽★)",
            Self::Love => "(♡▽♡)",
            Self::Shy => "(〃▽〃)",
            Self::Angry => "(｀へ´)ﾑｶｯ",
            Self::Crying => "(T_T)",
        }
    }

    /// `blinks`: whether the eyes blink.
    #[must_use]
    pub fn blinks(self) -> bool {
        !matches!(
            self,
            Self::Done
                | Self::Surprised
                | Self::Wink
                | Self::Sleeping
                | Self::Waking
                | Self::Delighted
                | Self::Love
                | Self::Shy
                | Self::Crying
        )
    }

    /// `gazes`: whether the eyes follow the pointer.
    #[must_use]
    pub fn gazes(self) -> bool {
        !matches!(
            self,
            Self::Thinking
                | Self::Working
                | Self::Reading
                | Self::Waiting
                | Self::Oops
                | Self::Sad
                | Self::Sleeping
                | Self::Shy
                | Self::Angry
                | Self::Crying
        )
    }

    /// `lean`: how far the head leans after the pointer.
    #[must_use]
    pub fn lean(self) -> f32 {
        if self == Self::Listening { 2.0 } else { 1.0 }
    }

    /// `byId`.
    #[must_use]
    pub fn by_id(id: &str) -> Option<Self> {
        Self::ENTRIES.into_iter().find(|e| e.id() == id)
    }

    /// `pose`: this face at `t` seconds into it; none is the still pose, for reduced motion and for pictures.
    #[must_use]
    pub fn pose(self, t: Option<f32>) -> Pose {
        let mut p = Pose::default();
        self.base(&mut p);
        match t {
            None => self.still(&mut p),
            Some(t) => self.play(t, &mut p),
        }
        p
    }

    #[allow(clippy::too_many_lines)] // a face an arm
    fn base(self, p: &mut Pose) {
        match self {
            Self::Listening => {
                p.both(|e, _| {
                    e.rx = 14.2;
                    e.ry = 22.0;
                });
                p.b.by = -3.0;
            }
            Self::Thinking => {
                p.both(|e, _| {
                    e.ry = 18.0;
                    e.lid_top = 0.14;
                    e.lid_bot = 0.06;
                    e.dx = 5.0;
                    e.dy = -6.0;
                });
                p.r.ry = 19.0;
                p.b.rot = 4.0;
                p.b.dots = 1.0;
            }
            Self::Working => {
                p.both(|e, _| {
                    e.rx = 12.5;
                    e.ry = 18.5;
                    e.lid_top = 0.16;
                });
                p.l.slant = 0.4;
                p.r.slant = -0.4;
                p.b.rot = -2.0;
                p.b.comet = 1.0;
            }
            Self::Reading => {
                p.both(|e, _| {
                    e.lid_top = 0.22;
                    e.lid_bot = 0.05;
                    e.ry = 19.0;
                });
                p.b.rot = -3.0;
                p.b.by = 1.0;
            }
            Self::Done => {
                p.both(|e, _| {
                    e.lid_bot = 0.3;
                    e.curve = 0.95;
                    e.dy = -1.0;
                });
                p.b.note = 1.0;
            }
            Self::Waiting => {
                p.both(|e, _| {
                    e.rx = 13.6;
                    e.ry = 21.0;
                    e.dy = 1.0;
                });
                p.b.rot = 6.0;
                p.b.by = -1.0;
                p.b.quest = 1.0;
            }
            Self::Oops => {
                p.l.glyph = Some(EyeGlyph::ChevronRight);
                p.r.glyph = Some(EyeGlyph::ChevronLeft);
                p.both(|e, _| {
                    e.rx = 16.5;
                    e.ry = 19.5;
                });
                p.b.rot = 5.0;
                p.b.vein = 0.55;
                p.b.sweat = 1.0;
            }
            Self::Surprised => {
                p.both(|e, _| {
                    e.rx = 15.5;
                    e.ry = 23.0;
                });
                p.b.by = -5.0;
                p.b.sy = 1.045;
                p.b.excl = 1.0;
            }
            Self::Wink => p.b.rot = -2.0,
            Self::Sad => {
                p.both(|e, _| {
                    e.rx = 7.5;
                    e.ry = 9.0;
                    e.dy = 2.5;
                    e.lid_top = 0.2;
                });
                p.l.slant = -0.9;
                p.r.slant = 0.9;
                p.b.by = 4.0;
                p.b.sy = 0.965;
                p.b.rot = -3.0;
                p.b.vein = 0.6;
            }
            Self::Sleeping => asleep(p),
            Self::Delighted => {
                p.both(|e, _| {
                    e.n = 0.6;
                    e.rx = 21.0;
                    e.ry = 21.0;
                    e.dy = -1.0;
                });
                p.b.spark = 1.0;
            }
            Self::Love => {
                p.both(|e, _| {
                    e.glyph = Some(EyeGlyph::Heart);
                    e.rx = 20.5;
                    e.ry = 18.0;
                    e.dy = -1.0;
                });
                p.b.hearts = 1.0;
            }
            Self::Shy => {
                p.both(|e, _| {
                    e.lid_bot = 0.3;
                    e.curve = 0.95;
                    e.rx = 15.5;
                    e.ry = 21.5;
                    e.dx = -2.5;
                    e.dy = 2.0;
                });
                p.b.blush = 1.0;
                p.b.rot = -5.0;
                p.b.by = 2.0;
                p.b.sy = 0.985;
            }
            Self::Angry => {
                p.both(|e, _| {
                    e.ry = 15.0;
                    e.lid_top = 0.3;
                });
                p.l.slant = 0.95;
                p.r.slant = -0.95;
                p.b.anger = 1.0;
                p.b.rot = 2.0;
            }
            Self::Crying => {
                p.both(|e, _| {
                    e.glyph = Some(EyeGlyph::T);
                    e.rx = 13.0;
                    e.ry = 15.0;
                });
                p.b.tears = 1.0;
                p.b.by = 2.0;
                p.b.vein = 0.7;
            }
            Self::Idle | Self::Speaking | Self::Found | Self::Waking => {}
        }
    }

    /// `loop`: what plays over the base pose, `t` seconds into it.
    #[allow(clippy::too_many_lines)] // a face an arm
    fn play(self, t: f32, p: &mut Pose) {
        match self {
            Self::Idle => {
                let s = sn(t, 3.4, 0.0);
                p.b.sy += 0.014 * s;
                p.b.by -= 1.3 * s;
            }
            Self::Listening => {
                let u = fract(t / 1.9);
                let nod = if u < 0.3 { sin(PI * u / 0.3) } else { 0.0 };
                p.b.by += 2.4 * nod;
                p.b.rot -= 1.2 * nod;
                p.both(|e, _| e.dy += 1.2 * nod);
            }
            Self::Thinking => {
                let away = fract(t / 3.2) < 0.5;
                p.both(|e, _| {
                    e.dx = if away { 5.0 } else { 1.5 };
                    e.dy = if away { -6.0 } else { -4.5 };
                });
                p.b.rot += 1.6 * sn(t, 3.2, 0.0);
            }
            Self::Working => {
                let x = sin(TAU * t / 1.3);
                p.both(|e, _| {
                    e.dx = 5.0 * x;
                    e.dy = 1.0;
                });
                p.b.by += 1.4 * sn(t, 1.3, 0.0).abs() - 0.7;
            }
            Self::Reading => {
                let per = 1.3;
                let k = float(float_to_int((t / per).floor()) % 4);
                let u = fract(t / per);
                let x = if u < 0.84 { -5.5 + 11.0 * (u / 0.84) } else { 5.5 - 11.0 * ((u - 0.84) / 0.16) };
                p.both(|e, _| {
                    e.dx = x;
                    e.dy = -1.5 + k * 2.2;
                });
                p.b.rot += k * 0.5;
            }
            Self::Speaking => {
                let phrase = if fract(t / 3.8) < 0.8 { 1.0 } else { 0.0 };
                let s = phrase
                    * coerce(
                        max(0.0, sin(TAU * t * 2.6)) * (0.6 + 0.4 * sin(TAU * t * 0.7))
                            + 0.35 * max(0.0, sin(TAU * t * 5.1 + 1.0)),
                        0.0,
                        1.0,
                    );
                p.both(|e, _| {
                    e.ry += 2.6 * s;
                    e.rx -= 0.5 * s;
                    e.dy -= 1.4 * s;
                });
                p.b.sy += 0.025 * s;
                p.b.by -= 1.8 * s;
            }
            Self::Found => {
                let u = t % 2.8;
                let e = exp(-u * 5.0);
                p.both(|q, _| {
                    q.rx += 2.8 * e;
                    q.ry += 4.0 * e;
                    q.dy -= 2.0 * e;
                    q.n -= 0.9 * e;
                });
                p.b.by -= 7.0 * e;
                p.b.sy += 0.05 * e;
                p.b.rot += 2.5 * sin(u * 10.0) * exp(-u * 3.5);
                p.b.spark = exp(-u * 1.6);
                p.b.excl = if u < 1.6 { 1.0 } else { 0.0 };
            }
            Self::Done => {
                let u = t % 2.2;
                let hop = if u < 0.5 { sin(PI * u / 0.5) } else { 0.0 };
                let crouch = if u > 1.85 { sin(PI * (u - 1.85) / 0.35) } else { 0.0 };
                p.b.by -= 6.0 * hop - 1.5 * crouch;
                p.b.sy += 0.03 * hop - 0.045 * crouch;
                p.b.rot += 2.0 * sn(t, 1.8, 0.0);
            }
            Self::Waiting => {
                let w = 0.5 - 0.5 * cos(TAU * t / 2.4);
                p.both(|e, _| e.ry += 0.8 * w);
                let u = t % 2.4;
                let first = if u > 1.5 && u < 1.7 { sin(PI * (u - 1.5) / 0.2) } else { 0.0 };
                let second = if u > 1.8 && u < 2.0 { sin(PI * (u - 1.8) / 0.2) } else { 0.0 };
                p.b.by += 1.6 * (first + second);
            }
            Self::Oops => {
                let u = t % 3.0;
                let shake = sin(u * 38.0) * exp(-u * 4.5);
                p.b.rot += 3.0 * shake;
                p.b.bx += 1.6 * shake;
                let sq = exp(-u * 3.0);
                p.both(|e, _| {
                    e.ry -= 2.0 * sq;
                    e.rx += sq;
                });
            }
            _ => self.play_on(t, p),
        }
    }

    /// The other ten of `loop`.
    fn play_on(self, t: f32, p: &mut Pose) {
        match self {
            Self::Surprised => {
                let j = exp(-(t % 3.0) * 6.0);
                p.b.by -= 5.0 * j;
                p.b.sy += 0.03 * j;
                p.both(|e, _| {
                    e.ry += 2.5 * j;
                    e.rx += j;
                });
            }
            Self::Wink => {
                let u = t % 2.8;
                wink(p, smooth(0.2, 0.34, u) * (1.0 - smooth(1.35, 1.5, u)));
                p.b.starpop = if u > 0.28 && u < 1.1 { (u - 0.28) / 0.82 } else { 0.0 };
            }
            Self::Sad => {
                let s = sn(t, 5.0, 0.0);
                p.b.sy += 0.012 * s;
                p.b.by -= s;
                p.both(|e, _| e.dy += 0.5 * s);
            }
            Self::Sleeping => {
                let s = sn(t, 4.2, 0.0);
                p.b.sy += 0.03 * s;
                p.b.by -= 1.8 * s;
                p.b.vein += 0.08 * s;
            }
            Self::Waking => {
                let u = t % 5.2;
                waking(p, u);
                if u < 3.3 {
                    p.no_gaze = true;
                }
            }
            Self::Delighted => {
                p.both(|e, side| {
                    e.tilt = 18.0 * sn(t, 1.4, side * 0.1);
                    let k = sn(t, 0.8, 0.0).abs();
                    e.rx += 1.6 * k;
                    e.ry += 1.6 * k;
                });
                p.b.by -= 4.0 * sn(t, 1.8, 0.0).abs();
                p.b.rot += 3.0 * sn(t, 1.8, 0.0);
            }
            Self::Love => {
                let u = fract(t / 0.9);
                let beat = exp(-u * 7.0) + if u > 0.18 { 0.6 * exp(-(u - 0.18) * 7.0) } else { 0.0 };
                p.both(|e, _| {
                    e.rx += 1.8 * beat;
                    e.ry += 1.6 * beat;
                });
                p.b.by -= 1.5 * beat;
                p.b.rot += 2.0 * sn(t, 3.0, 0.0);
            }
            Self::Shy => {
                p.b.rot += 1.6 * sn(t, 2.6, 0.0);
                p.b.bx += 0.8 * sn(t, 2.6, 0.0);
            }
            Self::Angry => {
                p.b.bx += 0.5 * sin(TAU * t * 9.0);
                p.b.sy += 0.012 * max(0.0, sin(TAU * t / 0.7));
            }
            Self::Crying => {
                let s = max(0.0, sin(TAU * t / 1.1));
                p.b.sy -= 0.022 * s;
                p.b.by += 1.6 * s;
            }
            _ => {}
        }
    }

    fn still(self, p: &mut Pose) {
        match self {
            Self::Found => {
                p.b.spark = 0.7;
                p.b.excl = 1.0;
                p.both(|e, _| {
                    e.rx += 1.5;
                    e.ry += 2.0;
                });
            }
            Self::Wink => {
                wink(p, 1.0);
                p.b.starpop = 0.5;
            }
            Self::Waking => waking(p, 3.3),
            _ => {}
        }
    }
}

/// `sn`: a sine of this period, this far through it.
pub(crate) fn sn(t: f32, period: f32, phase: f32) -> f32 {
    sin(TAU * (t / period + phase))
}

/// The right eye closes into Done's arc as `w` goes to 1, and the head tips into it.
fn wink(p: &mut Pose, w: f32) {
    p.r.lid_bot = 0.3 * w;
    p.r.curve = 0.95 * w;
    p.b.rot -= 5.0 * w;
    p.b.by -= 1.5 * w;
}

fn asleep(p: &mut Pose) {
    p.both(|e, _| {
        e.lid_top = 0.5;
        e.lid_bot = 0.5;
        e.ry = 18.0;
        e.dy = 4.0;
    });
    p.b.by = 3.0;
    p.b.rot = -6.0;
    p.b.vein = 0.55;
    p.b.zzz = 1.0;
    p.b.bubble = 1.0;
}

/// Waking's keyframes: one drowsy look, two blinks, a stretch, then it notices you.
fn waking(p: &mut Pose, u: f32) {
    if u < 1.1 {
        asleep(p);
    } else if u < 1.9 {
        p.both(|e, _| {
            e.lid_top = 0.38;
            e.ry = 18.0;
            e.dy = 2.0;
        });
        p.b.by = 2.0;
        p.b.rot = -3.0;
    } else if u < 2.05 || (2.2..2.35).contains(&u) {
        p.both(|e, _| {
            e.lid_top = 0.5;
            e.lid_bot = 0.5;
            e.ry = 18.0;
        });
        p.b.by = 1.0;
    } else if u < 2.55 {
        p.both(|e, _| e.ry = 20.0);
    } else if u < 3.3 {
        p.both(|e, _| {
            e.lid_bot = 0.4;
            e.curve = 0.9;
            e.ry = 19.0;
        });
        p.b.by = -6.0;
        p.b.sy = 1.07;
    } else {
        p.both(|e, _| {
            e.rx = 14.0;
            e.ry = 21.0;
        });
        p.b.excl = 1.0;
    }
}
