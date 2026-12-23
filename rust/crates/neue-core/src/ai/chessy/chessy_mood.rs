//! `core/ai/chessy/ChessyMood.kt`: each of Ai's twenty moods in Chessy's parts, and Ai's own body language and manga marks
//! read onto her, placed round her features on her 1320 × 1740 sheet.
//!
//! Parity lane: `chessy-moods`.

use super::chessy::{FANGS, GRIN, TONGUE};
use super::chessy_rig::MAX_STEP;
use crate::ai::avatar::avatar_marks::{MarkShape, ring};
use crate::ai::avatar::avatar_rig::MarkList;
use crate::ai::avatar::expression::{BodyPose, Expression, Pose};
use crate::kotlin::floats::{PI, TAU, coerce, exp, fract, max, min, of, pow, sin};
use std::sync::LazyLock;

/// `ChessyEye`: one of her eyes, from her three sheet faces: the Grin's sly eye, the Fangs' wide one, the Tongue's happy
/// shut one, or a lid shut over the Grin's (asleep).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ChessyEye {
    Sly,
    Wide,
    Shut,
    Closed,
}

impl ChessyEye {
    /// `blinks`: only an open eye blinks, and only one that has a lid to swap in.
    fn blinks(self) -> bool {
        matches!(self, Self::Sly | Self::Wide)
    }
}

/// `ChessyLips`: her mouths: the Grin's teeth, the Fangs, the Tongue, the closed smile, or a small frown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ChessyLips {
    Grin,
    Fangs,
    Tongue,
    Smile,
    Frown,
}

/// `ChessyMood`: a mood as Chessy wears it, and how she carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChessyMood {
    /// Her left eye.
    pub eye_l: ChessyEye,
    /// Her right eye.
    pub eye_r: ChessyEye,
    /// Her mouth.
    pub lips: ChessyLips,
    /// The sheet face her brows come from.
    pub brows: &'static str,
    /// Their tilt in degrees: inner ends down is the anger's, up the worry's.
    pub brow_tilt: f32,
    /// How far the left one is lifted (sheet px, up is negative).
    pub brow_lift_l: f32,
    /// How far the right one is.
    pub brow_lift_r: f32,
    /// How far her ears are turned, in degrees: up pricked, down drooped.
    pub ears: f32,
    /// Whether she follows the pointer with her head.
    pub follows: bool,
    /// Where her head rests across when she does not.
    pub rest_x: f32,
    /// Where it rests down.
    pub rest_y: f32,
    /// How often she blinks, 1 her resting rate.
    pub blink_rate: f32,
    /// Her breath's length in seconds.
    pub breath_period: f32,
    /// Its depth.
    pub breath_depth: f32,
    /// How open her left eye is, drawn by her half-lids.
    pub open_l: f32,
    /// How open her right eye is.
    pub open_r: f32,
}

impl ChessyMood {
    /// `blinks`.
    #[must_use]
    pub fn blinks(&self) -> bool {
        self.eye_l.blinks() && self.eye_r.blinks()
    }

    /// `lidOf`: the sheet face whose blink lid covers `eye`.
    #[must_use]
    pub fn lid_of(&self, eye: ChessyEye) -> &'static str {
        if eye == ChessyEye::Wide { FANGS } else { GRIN }
    }

    /// `ChessyMoods.of`: `e` in her parts.
    #[must_use]
    pub fn of(e: Expression) -> Self {
        moods(e)
    }
}

fn mood(eye_l: ChessyEye, eye_r: ChessyEye, lips: ChessyLips) -> ChessyMood {
    ChessyMood {
        eye_l,
        eye_r,
        lips,
        brows: GRIN,
        brow_tilt: 0.0,
        brow_lift_l: 0.0,
        brow_lift_r: 0.0,
        ears: 0.0,
        follows: true,
        rest_x: 0.0,
        rest_y: 0.0,
        blink_rate: 1.0,
        breath_period: 4.0,
        breath_depth: 1.0,
        open_l: 1.0,
        open_r: 1.0,
    }
}

#[allow(clippy::too_many_lines)] // a mood an arm
fn moods(e: Expression) -> ChessyMood {
    match e {
        Expression::Idle => mood(ChessyEye::Sly, ChessyEye::Sly, ChessyLips::Smile),
        Expression::Listening => ChessyMood {
            brows: FANGS,
            brow_lift_l: -6.0,
            brow_lift_r: -6.0,
            ears: 7.0,
            ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Smile)
        },
        Expression::Thinking => ChessyMood {
            brow_lift_l: -16.0,
            brow_lift_r: 4.0,
            follows: false,
            rest_x: 0.24,
            rest_y: -0.3,
            blink_rate: 0.6,
            open_l: 0.75,
            open_r: 0.75,
            ..mood(ChessyEye::Sly, ChessyEye::Sly, ChessyLips::Smile)
        },
        Expression::Working => ChessyMood {
            brow_tilt: 7.0,
            follows: false,
            rest_y: 0.18,
            blink_rate: 0.6,
            open_l: 0.8,
            open_r: 0.8,
            ..mood(ChessyEye::Sly, ChessyEye::Sly, ChessyLips::Grin)
        },
        Expression::Reading => ChessyMood {
            brow_lift_l: 4.0,
            brow_lift_r: 4.0,
            follows: false,
            rest_x: -0.06,
            rest_y: 0.24,
            blink_rate: 0.55,
            open_l: 0.85,
            open_r: 0.85,
            ..mood(ChessyEye::Sly, ChessyEye::Sly, ChessyLips::Smile)
        },
        Expression::Speaking => {
            ChessyMood { brows: FANGS, ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Smile) }
        }
        Expression::Found => ChessyMood {
            brows: FANGS,
            brow_lift_l: -12.0,
            brow_lift_r: -12.0,
            ears: 10.0,
            breath_period: 3.2,
            breath_depth: 1.1,
            ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Fangs)
        },
        Expression::Done => ChessyMood { brows: TONGUE, ..mood(ChessyEye::Shut, ChessyEye::Shut, ChessyLips::Smile) },
        Expression::Waiting => ChessyMood {
            brows: FANGS,
            brow_lift_r: -16.0,
            ears: 4.0,
            ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Smile)
        },
        Expression::Oops => ChessyMood {
            brows: FANGS,
            brow_tilt: -8.0,
            ears: -8.0,
            ..mood(ChessyEye::Wide, ChessyEye::Shut, ChessyLips::Tongue)
        },
        Expression::Surprised => ChessyMood {
            brows: FANGS,
            brow_lift_l: -20.0,
            brow_lift_r: -20.0,
            ears: 14.0,
            breath_period: 3.0,
            breath_depth: 1.2,
            ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Fangs)
        },
        Expression::Wink => ChessyMood { open_l: 0.8, ..mood(ChessyEye::Sly, ChessyEye::Shut, ChessyLips::Grin) },
        Expression::Sad => ChessyMood {
            brows: FANGS,
            brow_tilt: -12.0,
            ears: -16.0,
            follows: false,
            rest_y: 0.26,
            breath_period: 4.8,
            open_l: 0.85,
            open_r: 0.85,
            ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Frown)
        },
        Expression::Sleeping => ChessyMood {
            brow_lift_l: 6.0,
            brow_lift_r: 6.0,
            ears: -12.0,
            follows: false,
            rest_y: 0.2,
            breath_period: 6.2,
            breath_depth: 1.5,
            ..mood(ChessyEye::Closed, ChessyEye::Closed, ChessyLips::Smile)
        },
        Expression::Waking => ChessyMood {
            brows: FANGS,
            brow_lift_l: -8.0,
            brow_lift_r: -8.0,
            ears: 8.0,
            open_l: 0.55,
            open_r: 0.55,
            ..mood(ChessyEye::Wide, ChessyEye::Wide, ChessyLips::Smile)
        },
        Expression::Delighted => ChessyMood {
            brows: TONGUE,
            brow_lift_l: -8.0,
            brow_lift_r: -8.0,
            ears: 10.0,
            breath_period: 3.2,
            breath_depth: 1.1,
            ..mood(ChessyEye::Shut, ChessyEye::Shut, ChessyLips::Fangs)
        },
        Expression::Love => ChessyMood { brows: TONGUE, ..mood(ChessyEye::Shut, ChessyEye::Shut, ChessyLips::Tongue) },
        Expression::Shy => ChessyMood {
            brows: TONGUE,
            brow_tilt: -8.0,
            ears: -10.0,
            follows: false,
            rest_x: -0.22,
            rest_y: 0.16,
            ..mood(ChessyEye::Shut, ChessyEye::Shut, ChessyLips::Smile)
        },
        Expression::Angry => ChessyMood {
            brow_tilt: 14.0,
            ears: -14.0,
            open_l: 0.6,
            open_r: 0.6,
            ..mood(ChessyEye::Sly, ChessyEye::Sly, ChessyLips::Fangs)
        },
        Expression::Crying => ChessyMood {
            brows: FANGS,
            brow_tilt: -14.0,
            ears: -18.0,
            follows: false,
            rest_y: 0.22,
            breath_period: 2.8,
            breath_depth: 1.3,
            ..mood(ChessyEye::Closed, ChessyEye::Closed, ChessyLips::Frown)
        },
    }
}

/// `ChessyMarks`: Ai's own choreography read onto her: `bx`, `by` (sheet px), `rot` (degrees about her neck), `sx` and `sy`
/// move her whole head, and the marks stand in `fx` (riding the head) and `top` (over it).
#[derive(Debug, Clone)]
pub struct ChessyMarks {
    /// Reduced motion.
    pub still: bool,
    now: BodyPose,
    begun: bool,
    mood: Expression,
    clock: f32,
    since: f32,
    fx: MarkList,
    top: MarkList,
}

impl ChessyMarks {
    /// `ChessyMarks(still)`.
    #[must_use]
    pub fn new(still: bool) -> Self {
        Self {
            still,
            now: BodyPose::default(),
            begun: false,
            mood: Expression::Idle,
            clock: 0.0,
            since: 0.0,
            fx: MarkList::new(24),
            top: MarkList::new(12),
        }
    }

    /// `bx`, `by`, `rot`, `sx` and `sy`: how her head stands.
    #[must_use]
    pub fn body(&self) -> [f32; 5] {
        if !self.begun {
            return [0.0, 0.0, 0.0, 1.0, 1.0];
        }
        [self.now.bx * UNIT, self.now.by * UNIT, self.now.rot, self.now.sx, self.now.sy]
    }

    /// `fx`: the marks that ride her head.
    #[must_use]
    pub fn fx(&self) -> &MarkList {
        &self.fx
    }

    /// `top`: the marks over it.
    #[must_use]
    pub fn top(&self) -> &MarkList {
        &self.top
    }

    /// `busy`: whether a mood has just changed and her body is still easing into it: drawn every frame meanwhile.
    #[must_use]
    pub fn busy(&self) -> bool {
        !self.still && self.clock - self.since < 1.0
    }

    /// `show`: wear `e` from now; the same mood again changes nothing, so its loop carries on.
    pub fn show(&mut self, e: Expression) {
        if e == self.mood {
            return;
        }
        self.mood = e;
        self.since = self.clock;
    }

    /// `step`: one frame, `dt` seconds after the last, up to a calm step's length.
    pub fn step(&mut self, dt: f32) {
        let d = coerce(dt, 0.0, MAX_STEP / 1000.0);
        self.clock += d;
        let t = self.clock - self.since;
        let goal: Pose = self.mood.pose(if self.still { None } else { Some(t) });
        if !self.begun || self.still || d == 0.0 {
            self.now = goal.b;
            self.begun = true;
        } else {
            self.now.ease(&goal.b, 1.0 - exp(-d / TAU_MOVE), 1.0 - exp(-d / TAU_FADE));
        }
        self.place(t);
    }

    fn place(&mut self, t: f32) {
        let b = self.now;
        let (fx, top) = (&mut self.fx, &mut self.top);
        fx.clear();
        top.clear();
        let o = |v: f32| coerce(v, 0.0, 1.0);
        let pop = |v: f32| 1.0 - exp(-6.0 * v);
        let spark = o(b.spark);
        if spark > 0.0 {
            for s in sparks() {
                let u = fract(t * 0.7 + s[3]);
                let k = pow(sin(PI * u), 2.0) * spark;
                if k > 0.01 {
                    top.add(MarkShape::Star, s[0], s[1], s[2] * k, 1.0, 45.0 * u);
                }
            }
        }
        let zzz = o(b.zzz);
        if zzz > 0.0 {
            for i in 0..3 {
                let u = fract(t / 2.6 + of(i) / 3.0);
                let (x, y) = (ZZZ_X - u * 220.0, ZZZ_Y - u * 300.0);
                top.add(MarkShape::Zed, x, y, 100.0 + u * 120.0, zzz * sin(PI * u), 0.0);
            }
        }
        if b.dots > 0.0 {
            let u = fract(t / 1.8);
            for (i, (x, y)) in DOTS.into_iter().enumerate() {
                if u > of(i) * 0.22 {
                    fx.add(MarkShape::ThinkDot, x, y, 30.0, o(b.dots), 0.0);
                }
            }
        }
        if b.sweat > 0.0 {
            let u = fract(t / 1.6);
            fx.add(MarkShape::Drop, SWEAT_X, SWEAT_Y + 40.0 * u, 46.0, o(b.sweat * (1.0 - u * 0.5)), 0.0);
        }
        if b.blush > 0.0 {
            let a = o(b.blush * (0.85 + 0.15 * sin(TAU * t / 1.4)));
            for (x, y) in [BLUSH_L, BLUSH_R] {
                fx.add(MarkShape::Blush, x, y, 3.0, a, 0.0);
            }
        }
        if b.tears > 0.0 {
            for i in 0..6 {
                let (eye, dir) = if i < 3 { (EYE_L, -1.0_f32) } else { (EYE_R, 1.0) };
                let u = fract(t / 1.1 + of(i % 3) / 3.0);
                let x = eye.0 + dir * (30.0 + 44.0 * u);
                let y = eye.1 + 60.0 + 250.0 * u;
                fx.add(MarkShape::Drop, x, y, 24.0 + 9.0 * u, o(b.tears * (1.0 - u * 0.8)), 0.0);
            }
        }
        if b.bubble > 0.0 {
            let breath = 0.5 + 0.5 * sin(TAU * t / 4.2);
            let r = 18.0 + 90.0 * breath;
            let (x, y) = (MOUTH_X + 120.0 + r * 0.9, MOUTH_Y + r * 0.35);
            fx.add(MarkShape::Bubble, x, y, r * o(b.bubble), o(b.bubble), 0.0);
        }
        let bob = 12.0 * sin(TAU * t / 1.2);
        if b.excl > 0.0 {
            let scale = 3.0 * (0.4 + 0.6 * pop(b.excl));
            fx.add(MarkShape::Exclaim, MARK_X, MARK_Y + bob, scale, o(b.excl), 8.0);
        }
        if b.quest > 0.0 {
            let scale = 3.0 * (0.4 + 0.6 * pop(b.quest));
            fx.add(MarkShape::Question, MARK_X, MARK_Y + bob, scale, o(b.quest), 8.0 * sin(TAU * t / 2.4));
        }
        if b.anger > 0.0 {
            let scale = 11.0 * (1.0 + 0.18 * max(0.0, sin(TAU * t / 0.7)));
            fx.add(MarkShape::Anger, MARK_X, MARK_Y - 60.0, scale, o(b.anger), 0.0);
        }
        if b.note > 0.0 {
            let u = fract(t / 1.8);
            let alpha = o(b.note * min(1.0, 2.2 * sin(PI * u)));
            let rot = -12.0 + 10.0 * sin(TAU * u);
            fx.add(MarkShape::Note, NOTE_X - 50.0 * u, NOTE_Y - 110.0 * u, 3.0, alpha, rot);
        }
        let star = o(b.starpop);
        if star > 0.02 {
            let x = STAR_FROM.0 + (STAR_TO.0 - STAR_FROM.0) * star;
            let y = STAR_FROM.1 + (STAR_TO.1 - STAR_FROM.1) * star;
            fx.add(MarkShape::Star, x, y, 24.0 + 48.0 * star, min(1.0, 1.6 - star), 90.0 * star);
        }
        if b.hearts > 0.0 {
            for (i, (x, y)) in HEARTS.into_iter().enumerate() {
                let u = fract(t / 2.2 + of(i) / 2.0);
                let alpha = o(b.hearts * min(1.0, 2.0 * sin(PI * u)));
                let x = x + 24.0 * sin(TAU * u * 2.0);
                fx.add(MarkShape::Heart, x, y - 200.0 * u, 38.0 + 18.0 * u, alpha, 0.0);
            }
        }
    }
}

const TAU_MOVE: f32 = 0.15;
const TAU_FADE: f32 = 0.3;

/// Sheet px per Ai rig unit.
pub const UNIT: f32 = 6.3;
/// Her left eye's middle, on the sheet.
pub const EYE_L: (f32, f32) = (443.0, 966.0);
/// Her right eye's.
pub const EYE_R: (f32, f32) = (820.0, 966.0);
/// Her mouth, across.
pub const MOUTH_X: f32 = 630.0;
/// Her mouth, down.
pub const MOUTH_Y: f32 = 1215.0;
/// Where `!`, `?` and the anger mark stand, across.
pub const MARK_X: f32 = 1110.0;
/// Where they stand, down.
pub const MARK_Y: f32 = 330.0;
/// Where the note starts, across.
pub const NOTE_X: f32 = 250.0;
/// Where it starts, down.
pub const NOTE_Y: f32 = 360.0;
/// Where the sweat drop starts, across.
pub const SWEAT_X: f32 = 215.0;
/// Where it starts, down.
pub const SWEAT_Y: f32 = 640.0;
/// Where the z's start, across.
pub const ZZZ_X: f32 = 380.0;
/// Where they start, down.
pub const ZZZ_Y: f32 = 380.0;
/// The blush under her left eye.
pub const BLUSH_L: (f32, f32) = (380.0, 1085.0);
/// The blush under her right eye.
pub const BLUSH_R: (f32, f32) = (790.0, 1085.0);
/// Where the wink's star leaves from.
pub const STAR_FROM: (f32, f32) = (900.0, 960.0);
/// Where it flies to.
pub const STAR_TO: (f32, f32) = (1110.0, 760.0);
/// The thinking dots.
pub const DOTS: [(f32, f32); 3] = [(300.0, 360.0), (390.0, 320.0), (480.0, 280.0)];
/// Where the hearts rise from.
pub const HEARTS: [(f32, f32); 2] = [(1090.0, 420.0), (200.0, 450.0)];

/// `SPARKS`: six sparkles round her head: x, y, size, phase.
#[must_use]
pub fn sparks() -> &'static [[f32; 4]; 6] {
    static SPARKS: LazyLock<[[f32; 4]; 6]> = LazyLock::new(|| ring([630.0, 640.0, 760.0, 600.0, 46.0, 18.0]));
    &SPARKS
}
