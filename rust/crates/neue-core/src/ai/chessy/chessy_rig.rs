//! `core/ai/chessy/ChessyRig.kt`: Chessy's motion. Her head follows where she looks on a spring; her hair, ribbons, bell,
//! tongue and ears follow as damped pendulums; she breathes, blinks as people do, twitches an ear now and then, and talks
//! to the rhythm of the words she is saying. Everything is stepped in pieces of at most [`PIECE`] ms, so a long calm step
//! moves her as the same frames would have.
//!
//! Parity lane: `chessy-rig`.

use std::sync::LazyLock;

use super::speech_text::SpeechText;
use crate::kotlin::floats::{
    PI, at_least, coerce, cos, double_to_int, exp, float, float_to_int, hypot, ln, max, min, narrow, sin,
};
use crate::kotlin::random::Random;

/// `ChessyMouth`: the mouth a frame shows: the face's own, Chessy's closed smile, or her open mouth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ChessyMouth {
    Own,
    Closed,
    Open,
}

/// `SwingGroup`: what swings on her, each a damped pendulum. `Bow` is the ribbons' second stage, riding `Side` and thrown
/// by its swing; the ears are short stiff pendulums, an angle each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum SwingGroup {
    Side,
    Curl,
    Back,
    Bow,
    Bell,
    Tongue,
    EarL,
    EarR,
}

/// How many there are.
const GROUPS: usize = 8;

/// `SwingGroup`'s numbers: its stiffness, its damping, how far the head's motion throws it, how far it may go across and
/// down, and whether it is an angle.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Swing {
    pub k: f32,
    pub c: f32,
    pub g: f32,
    pub max_x: f32,
    pub max_y: f32,
    pub angle: bool,
}

impl SwingGroup {
    /// `entries`.
    pub const ENTRIES: [Self; GROUPS] =
        [Self::Side, Self::Curl, Self::Back, Self::Bow, Self::Bell, Self::Tongue, Self::EarL, Self::EarR];

    /// `ordinal`: its place in a frame's swings.
    #[must_use]
    pub fn ordinal(self) -> usize {
        match self {
            Self::Side => 0,
            Self::Curl => 1,
            Self::Back => 2,
            Self::Bow => 3,
            Self::Bell => 4,
            Self::Tongue => 5,
            Self::EarL => 6,
            Self::EarR => 7,
        }
    }

    /// Its numbers.
    #[must_use]
    pub fn swing(self) -> Swing {
        let of = |k, c, g, max_x, max_y| Swing { k, c, g, max_x, max_y, angle: false };
        let turns = |k, c, g, max_x| Swing { k, c, g, max_x, max_y: 0.0, angle: true };
        match self {
            Self::Side => of(60.0, 9.0, 26.0, 40.0, 20.0),
            Self::Curl => of(38.0, 6.0, 34.0, 40.0, 20.0),
            Self::Back => of(50.0, 8.0, 18.0, 40.0, 20.0),
            Self::Bow => of(90.0, 7.0, 7.0, 10.0, 6.0),
            Self::Bell => turns(30.0, 4.5, 0.5, 0.35),
            Self::Tongue => turns(55.0, 3.5, 0.5, 0.2),
            Self::EarL | Self::EarR => turns(220.0, 12.0, 0.5, 0.35),
        }
    }
}

/// `ChessyFrame`: one frame of her: where her head is turned, its tilt, her breath, each swing group's offset (sheet px, or
/// an angle for the bell, tongue and ears), the ears' turn, a blink and the mouth.
#[derive(Debug, Clone, PartialEq)]
pub struct ChessyFrame {
    yaw: f32,
    pitch: f32,
    cos_yaw: f32,
    sin_yaw: f32,
    cos_pitch: f32,
    sin_pitch: f32,
    /// Her head's tilt, in radians.
    pub roll: f32,
    /// The breath's rise in sheet px (each layer takes its share).
    pub bob: f32,
    /// Each group's swing across.
    pub swing_x: [f32; GROUPS],
    /// Each group's swing down.
    pub swing_y: [f32; GROUPS],
    /// Her left ear's turn in radians (its sign mirrored, so the same value turns both outward).
    pub ear_l: f32,
    /// Her right ear's.
    pub ear_r: f32,
    /// Whether a blink is under way.
    pub blink: bool,
    /// The blink's opening, 1 open to 0 shut.
    pub blink_open: f32,
    /// Her mouth.
    pub mouth: ChessyMouth,
    /// How far the swinging layers are from rest: past a pixel or two, layers under them show their filled rims.
    pub rim_mix: f32,
    /// Whether something quick is happening: every frame is drawn.
    pub lively: bool,
}

impl Default for ChessyFrame {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            cos_yaw: 1.0,
            sin_yaw: 0.0,
            cos_pitch: 1.0,
            sin_pitch: 0.0,
            roll: 0.0,
            bob: 0.0,
            swing_x: [0.0; GROUPS],
            swing_y: [0.0; GROUPS],
            ear_l: 0.0,
            ear_r: 0.0,
            blink: false,
            blink_open: 1.0,
            mouth: ChessyMouth::Own,
            rim_mix: 0.0,
            lively: false,
        }
    }
}

impl ChessyFrame {
    /// `yaw`: her head's turn across, in radians.
    #[must_use]
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// `pitch`: its turn down, in radians.
    #[must_use]
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// `cosYaw` and `sinYaw`, `cosPitch` and `sinPitch`: kept with the turns, as the warp reads them for every point.
    #[must_use]
    pub fn turns(&self) -> [f32; 4] {
        [self.cos_yaw, self.sin_yaw, self.cos_pitch, self.sin_pitch]
    }

    /// Turns her head to `yaw`.
    pub fn set_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
        self.cos_yaw = cos(yaw);
        self.sin_yaw = sin(yaw);
    }

    /// Turns her head to `pitch`.
    pub fn set_pitch(&mut self, pitch: f32) {
        self.pitch = pitch;
        self.cos_pitch = cos(pitch);
        self.sin_pitch = sin(pitch);
    }
}

/// What [`ChessyRig::step`] is told besides the time and her words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// Where she looks, -1 to 1 across her and down; none where nobody is near, or a mood looks inward.
    pub aim: Option<(f32, f32)>,
    /// Whether she is speaking.
    pub talking: bool,
    /// Whether her eyes can blink: a face with its eyes shut has no blink.
    pub blinks: bool,
    /// How often she blinks, of her resting rate.
    pub blink_rate: f32,
    /// Where her head rests across when nothing is looked at.
    pub rest_x: f32,
    /// Where it rests down.
    pub rest_y: f32,
    /// Her breath's length, in seconds.
    pub breath_period: f32,
    /// Its depth.
    pub breath_depth: f32,
    /// Where her body language has put her head across, in sheet px, so her hair feels a hop.
    pub body_x: f32,
    /// Where it has put it down.
    pub body_y: f32,
    /// Whether turning to where she is aimed counts as lively: where she answers a hand at once.
    pub aim_lively: bool,
}

impl Default for Moment {
    fn default() -> Self {
        Self {
            aim: None,
            talking: false,
            blinks: true,
            blink_rate: 1.0,
            rest_x: 0.0,
            rest_y: 0.0,
            breath_period: 4.0,
            breath_depth: 1.0,
            body_x: 0.0,
            body_y: 0.0,
            aim_lively: false,
        }
    }
}

/// `ChessyRig`: see the file. Reduced motion (`still`) holds every value at rest but the blink and the mouth.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct ChessyRig {
    frame: ChessyFrame,
    still: bool,
    depth: f32,
    random: Random,
    blink_dice: Random,
    ear_dice: Random,
    purpose_dice: Random,
    last_gx: f32,
    last_gy: f32,
    blink_ended: f32,
    asked: bool,
    tx: f32,
    ty: f32,
    tvx: f32,
    tvy: f32,
    nod: f32,
    vx: [f32; GROUPS],
    vy: [f32; GROUPS],
    clock: f32,
    next_blink: f32,
    blink_at: f32,
    blink_long: f32,
    double: bool,
    next_ear: f32,
    talk_at: f32,
    phase: [f32; 4],
    glance_from_x: f32,
    glance_from_y: f32,
    glance_x: f32,
    glance_y: f32,
    glance_at: f32,
    next_glance: f32,
    breath: f32,
    breath_depth: f32,
    body_x: f32,
    body_y: f32,
    carry_x: f32,
    carry_y: f32,
}

impl ChessyRig {
    /// `ChessyRig(seed, still, depth)`.
    #[must_use]
    pub fn new(seed: i32, still: bool, depth: f32) -> Self {
        let dice = |k: i32| Random::new(i64::from(seed.wrapping_mul(31).wrapping_add(k)));
        let mut random = Random::new(i64::from(seed));
        let mut blink_dice = dice(1);
        let mut ear_dice = dice(2);
        let next_blink = 1000.0 + blink_dice.next_float() * 2500.0;
        let next_ear = 2000.0 + ear_dice.next_float() * 4000.0;
        let phase = std::array::from_fn(|_| random.next_float() * 2.0 * PI);
        // she appears already looking where her drift is, rather than turning to it as she arrives
        let (tx, ty) =
            if still { (0.0, 0.0) } else { (sin(phase[0]) * 0.26 + sin(phase[1]) * 0.1, sin(phase[2]) * 0.16) };
        let next_glance = 2000.0 + random.next_float() * 3000.0;
        let breath = random.next_float();
        Self {
            frame: ChessyFrame::default(),
            still,
            depth,
            random,
            blink_dice,
            ear_dice,
            purpose_dice: dice(3),
            last_gx: f32::NAN,
            last_gy: f32::NAN,
            blink_ended: -1e9,
            asked: false,
            tx,
            ty,
            tvx: 0.0,
            tvy: 0.0,
            nod: 0.0,
            vx: [0.0; GROUPS],
            vy: [0.0; GROUPS],
            clock: 0.0,
            next_blink,
            blink_at: -1.0,
            blink_long: BLINK_CLOSE + BLINK_HOLD_MIN + BLINK_OPEN,
            double: false,
            next_ear,
            talk_at: -1.0,
            phase,
            glance_from_x: 0.0,
            glance_from_y: 0.0,
            glance_x: 0.0,
            glance_y: 0.0,
            glance_at: -1e9,
            next_glance,
            breath,
            breath_depth: 1.0,
            body_x: f32::NAN,
            body_y: 0.0,
            carry_x: 0.0,
            carry_y: 0.0,
        }
    }

    /// `frame`: the last frame stepped.
    #[must_use]
    pub fn frame(&self) -> &ChessyFrame {
        &self.frame
    }

    /// `twitch`: an ear twitches now: -1 her left, 1 her right. A flick, which settles.
    pub fn twitch(&mut self, side: i32) {
        if self.still {
            return;
        }
        let ear = if side < 0 { SwingGroup::EarL } else { SwingGroup::EarR };
        self.vx[ear.ordinal()] += EAR_FLICK;
    }

    /// `blinkNow`: she blinks now, unless she is mid-blink, blinked a moment ago ([`BLINK_REST`]), or wears a face with its
    /// eyes shut (the next step's `blinks`).
    pub fn blink_now(&mut self) {
        if self.blink_at >= 0.0 || self.clock - self.blink_ended < BLINK_REST {
            return;
        }
        self.asked = true;
    }

    /// `ring`: her bell swings as if flicked, by `strength` (1 a good flick), her tongue with it.
    pub fn ring(&mut self, strength: f32) {
        if self.still {
            return;
        }
        self.vx[SwingGroup::Bell.ordinal()] += 0.9 * strength;
        self.vx[SwingGroup::Tongue.ordinal()] += 0.4 * strength;
    }

    /// `carry`: something besides her own body language moves her whole figure (sheet px): her hair and bell feel it.
    pub fn carry(&mut self, x: f32, y: f32) {
        self.carry_x = x;
        self.carry_y = y;
    }

    /// `step`: advance `dt_ms`. `words`, when given, is what she is saying.
    pub fn step(&mut self, dt_ms: f32, m: &Moment, mut words: Option<&mut SpeechText>) -> &ChessyFrame {
        // up to a calm step's length, never a pause's
        let dt = coerce(dt_ms, 0.0, MAX_STEP);
        // her body's velocity over this step (sheet px a second), the same through each of its pieces
        let bx = m.body_x + self.carry_x * CARRY_SHARE;
        let by = m.body_y + self.carry_y * CARRY_SHARE;
        let (bvx, bvy) = if m.body_x.is_nan() || self.body_x.is_nan() || dt <= 0.0 || self.still {
            (0.0, 0.0)
        } else {
            ((bx - self.body_x) / (dt / 1000.0), (by - self.body_y) / (dt / 1000.0))
        };
        self.body_x = bx;
        self.body_y = by;
        if !m.talking {
            self.talk_at = -1.0;
        }
        let pieces = float_to_int((dt / PIECE).ceil()).max(1);
        let h = dt / float(pieces);
        let mut looks = (0.0_f32, 0.0_f32);
        let mut moved = (0.0_f32, 0.0_f32);
        for _ in 0..pieces {
            self.clock += h;
            let s = h / 1000.0;
            looks = self.look(m);
            self.head(looks, s);
            self.breathe(m, s);
            moved = self.swing((bvx, bvy), s);
            self.blink(m, looks);
            // the ears: a flick every few seconds
            if !self.still && self.clock > self.next_ear {
                let side = if self.ear_dice.next_float() < 0.5 { -1 } else { 1 };
                self.twitch(side);
                self.next_ear = self.clock + 3000.0 + self.ear_dice.next_float() * 4000.0;
            }
            self.talk(m, h, words.as_deref_mut());
        }
        self.settle(m, looks, moved)
    }

    /// Where she is looking: the pointer, or her drift and the glance she holds.
    fn look(&mut self, m: &Moment) -> (f32, f32) {
        let t = self.clock / 1000.0;
        if !self.still && m.aim.is_none() && self.clock > self.next_glance {
            let g = self.glide();
            self.glance_from_x += (self.glance_x - self.glance_from_x) * g;
            self.glance_from_y += (self.glance_y - self.glance_from_y) * g;
            self.glance_x = (self.random.next_float() * 2.0 - 1.0) * GLANCE_X;
            self.glance_y = (self.random.next_float() * 2.0 - 1.0) * GLANCE_Y;
            self.glance_at = self.clock;
            self.next_glance = self.clock + GLANCE_MIN + self.random.next_float() * GLANCE_SPAN;
        }
        if self.still {
            return (0.0, 0.0);
        }
        if let Some((x, y)) = m.aim {
            return (coerce(x, -1.0, 1.0), coerce(y, -1.0, 1.0));
        }
        let g = self.glide();
        let look_x = self.glance_from_x + (self.glance_x - self.glance_from_x) * g;
        let look_y = self.glance_from_y + (self.glance_y - self.glance_from_y) * g;
        (
            m.rest_x + look_x + sin(t * 0.37 + self.phase[0]) * 0.26 + sin(t * 0.91 + self.phase[1]) * 0.1,
            m.rest_y + look_y + sin(t * 0.29 + self.phase[2]) * 0.16,
        )
    }

    /// The head: a spring a touch under critical damping, so a look lands and settles rather than easing in.
    fn head(&mut self, (gx, gy): (f32, f32), s: f32) {
        self.tvx += (HEAD_W * HEAD_W * (gx - self.tx) - 2.0 * HEAD_Z * HEAD_W * self.tvx) * s;
        self.tvy += (HEAD_W * HEAD_W * (gy - self.ty) - 2.0 * HEAD_Z * HEAD_W * self.tvy) * s;
        self.tx += self.tvx * s;
        self.ty += self.tvy * s;
    }

    /// The breath: in quickly, out slowly, at the mood's pace and depth (eased, so a new mood never jumps it).
    fn breathe(&mut self, m: &Moment, s: f32) {
        self.breath = (self.breath + s / coerce(m.breath_period, 1.5, 12.0)) % 1.0;
        self.breath_depth += (m.breath_depth - self.breath_depth) * (1.0 - exp(-s / 0.6));
        self.frame.bob = if self.still { 0.0 } else { breath_curve(self.breath) * BREATH * self.breath_depth };
    }

    /// Each group: pulled to rest, pushed against the head's and the body's motion (lag) and by the turn (it hangs). What
    /// comes back is how far the farthest is from rest and how fast the fastest moves.
    fn swing(&mut self, (bvx, bvy): (f32, f32), s: f32) -> (f32, f32) {
        let t = self.clock / 1000.0;
        let (mut swing, mut sway) = (0.0_f32, 0.0_f32);
        let side = SwingGroup::Side.ordinal();
        let f = &mut self.frame;
        for group in SwingGroup::ENTRIES {
            let i = group.ordinal();
            if self.still {
                f.swing_x[i] = 0.0;
                f.swing_y[i] = 0.0;
                self.vx[i] = 0.0;
                self.vy[i] = 0.0;
                continue;
            }
            let g = group.swing();
            let target_x = match group {
                SwingGroup::Bell => -self.tx * 0.12 - bvx * BODY_ANGLE,
                SwingGroup::Tongue => -self.tx * 0.06 - self.tvx * 0.05 + sin(t * 2.3) * 0.025,
                // the ribbons ride the side lock: its swing throws them, their own small pendulum on top
                SwingGroup::Bow => -self.vx[side] * BOW_THROW,
                // the ears lag a turn in mirror (her left's sign is turned), and flop a little with a hop
                SwingGroup::EarL => self.tvx * EAR_LAG + bvy * EAR_HOP,
                SwingGroup::EarR => -self.tvx * EAR_LAG + bvy * EAR_HOP,
                _ => -self.tvx * g.g * 0.35 + self.tx * g.g * 0.25 - bvx * BODY_LAG * g.g,
            };
            let target_y = if group == SwingGroup::Bow {
                -self.vy[side] * BOW_THROW
            } else if g.angle {
                0.0
            } else {
                -self.tvy * g.g * 0.2 + f.bob * 0.4 - bvy * BODY_LAG * g.g
            };
            let (vx, vy) = (&mut self.vx[i], &mut self.vy[i]);
            *vx += (-g.k * (f.swing_x[i] - target_x) - g.c * *vx) * s;
            *vy += (-g.k * (f.swing_y[i] - target_y) - g.c * *vy) * s;
            f.swing_x[i] += *vx * s;
            f.swing_y[i] = if g.angle { 0.0 } else { f.swing_y[i] + *vy * s };
            // at its limit it stops there: velocity still pushing outward is spent, or it would cling to the limit
            hold(&mut f.swing_x[i], vx, g.max_x);
            if !g.angle {
                hold(&mut f.swing_y[i], vy, g.max_y);
            }
            let far = if group == SwingGroup::Bell {
                f.swing_x[i].abs() * 90.0
            } else if g.angle {
                0.0
            } else {
                hypot(f.swing_x[i], f.swing_y[i])
            };
            swing = max(swing, far);
            // how fast it moves (sheet px a second; the angles as the bell's offset counts them)
            let fast = if matches!(group, SwingGroup::EarL | SwingGroup::EarR) {
                vx.abs() * 15.0
            } else if g.angle {
                vx.abs() * 90.0
            } else {
                hypot(*vx, *vy)
            };
            sway = max(sway, fast);
        }
        (swing, sway)
    }

    /// The blink: shut at once, held, opened over its last [`BLINK_OPEN`] ms; now and then twice.
    fn blink(&mut self, m: &Moment, (gx, gy): (f32, f32)) {
        // a look that jumps takes a blink with it, as eyes do on a big shift of gaze (never a drift or a glance)
        if m.aim.is_some()
            && !self.still
            && !self.last_gx.is_nan()
            && hypot(gx - self.last_gx, gy - self.last_gy) > GLANCE_BLINK
            && self.blink_at < 0.0
            && self.clock - self.blink_ended > BLINK_REST
            && self.purpose_dice.next_float() < P_GLANCE_BLINK
        {
            self.asked = true;
        }
        self.last_gx = gx;
        self.last_gy = gy;
        if self.asked {
            self.asked = false;
            if m.blinks && self.blink_at < 0.0 {
                self.next_blink = self.clock;
            }
        }
        if m.blinks && self.clock >= self.next_blink && self.blink_at < 0.0 {
            self.blink_at = self.clock;
            let held = BLINK_CLOSE + BLINK_HOLD_MIN + self.blink_dice.next_float() * (BLINK_HOLD_MAX - BLINK_HOLD_MIN);
            self.blink_long = held + BLINK_OPEN;
        }
        if self.blink_at < 0.0 {
            self.frame.blink = false;
            self.frame.blink_open = 1.0;
            return;
        }
        let b = self.clock - self.blink_at;
        self.frame.blink = b < self.blink_long;
        self.frame.blink_open = if self.frame.blink { blink_curve(b, self.blink_long) } else { 1.0 };
        if b >= self.blink_long {
            self.blink_at = -1.0;
            self.blink_ended = self.clock;
            let wait = if self.double {
                DOUBLE_MIN + self.blink_dice.next_float() * DOUBLE_SPAN
            } else {
                self.blink_gap(m.blink_rate * if m.talking { TALK_BLINKS } else { 1.0 })
            };
            self.next_blink = self.clock + wait;
            self.double = !self.double && self.blink_dice.next_float() < DOUBLE;
        }
    }

    /// Talking: Flap on the rhythm of her words (or the mockup's), a nod on the stressed beats.
    fn talk(&mut self, m: &Moment, h: f32, words: Option<&mut SpeechText>) {
        if !m.talking {
            self.frame.mouth = ChessyMouth::Own;
            self.nod *= exp(-h / 100.0);
            return;
        }
        if self.talk_at < 0.0 {
            self.talk_at = self.clock;
        }
        let sp = if let Some(words) = words {
            words.advance(h);
            words.now()
        } else {
            speech_at(self.clock - self.talk_at)
        };
        self.frame.mouth = if sp.open > 0.38 { ChessyMouth::Open } else { ChessyMouth::Closed };
        let target = if self.still {
            0.0
        } else {
            (if sp.stress { 0.05 * sin(PI * min(1.0, sp.u * 1.4)) } else { 0.0 }) + sp.open * 0.012
        };
        self.nod += (target - self.nod) * (1.0 - exp(-h / 70.0));
    }

    fn settle(&mut self, m: &Moment, (gx, gy): (f32, f32), (swing, sway): (f32, f32)) -> &ChessyFrame {
        let blink_soon = self.blink_soon(m.blinks);
        let f = &mut self.frame;
        f.rim_mix = coerce((swing - 0.5) / 2.5, 0.0, 1.0);
        f.ear_l = f.swing_x[SwingGroup::EarL.ordinal()];
        f.ear_r = f.swing_x[SwingGroup::EarR.ordinal()];
        f.set_yaw(self.tx * YAW * self.depth);
        f.set_pitch(-(self.ty + self.nod) * PITCH * self.depth);
        // her tilt follows the turn, drifts a little of its own, and leans into a stressed word
        let t = self.clock / 1000.0;
        f.roll = if self.still {
            0.0
        } else {
            (-self.tx + sin(t * 0.23 + self.phase[3]) * ROLL_DRIFT + self.nod * ROLL_NOD) * ROLL * self.depth
        };
        // her idle drift keeps her head close behind where it is going; a look (or a glance) moves it further
        let turning = (gx - self.tx).abs() > LIVELY_TURN || (gy - self.ty).abs() > LIVELY_TURN || sway > LIVELY_SWAY;
        f.lively = m.talking
            || f.blink
            || blink_soon
            || self.nod.abs() > 1e-3
            || (turning && (m.aim.is_none() || m.aim_lively));
        &self.frame
    }

    /// How far the current glance has carried her look, 0 to 1: eased, so it stays within her calm steps' reach.
    fn glide(&self) -> f32 {
        let u = coerce((self.clock - self.glance_at) / GLANCE_GLIDE, 0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }

    /// A blink about to start: stepped every frame just before, so it is never caught late. Where her mood has none (`blinks`) her
    /// last one stays due for as long as it lasts, and is no reason to draw her.
    fn blink_soon(&self, blinks: bool) -> bool {
        blinks && self.next_blink - self.clock < 70.0 || self.next_ear - self.clock < 70.0
    }

    /// The wait to the next blink, in ms: log-normal about [`BLINK_MEDIAN`], `rate` times as often, within [`GAP_MIN`] and
    /// [`GAP_MAX`].
    fn blink_gap(&mut self, rate: f32) -> f32 {
        // a standard normal, Box–Muller
        let u1 = at_least(self.blink_dice.next_float(), 1e-6);
        let u2 = self.blink_dice.next_float();
        let n = (-2.0 * ln(u1)).sqrt() * cos(2.0 * PI * u2);
        coerce(BLINK_MEDIAN / at_least(rate, 0.1) * exp(BLINK_SPREAD * n), GAP_MIN, GAP_MAX)
    }
}

fn hold(at: &mut f32, v: &mut f32, most: f32) {
    if *at > most {
        *at = most;
        if *v > 0.0 {
            *v = 0.0;
        }
    }
    if *at < -most {
        *at = -most;
        if *v < 0.0 {
            *v = 0.0;
        }
    }
}

/// How far her head may lag where it is going and still be calm.
pub const LIVELY_TURN: f32 = 0.045;
/// The longest step she takes in one go, in ms; a longer pause is cut to it.
pub const MAX_STEP: f32 = 160.0;
/// The longest piece a step is cut into, in ms, so long and short steps move her alike.
pub const PIECE: f32 = 20.0;
/// How fast a swinging layer may move and still be calm, in sheet px a second.
pub const LIVELY_SWAY: f32 = 12.0;
/// `(18 * PI / 180).toFloat()`: her head's turn across at a look of 1.
pub const YAW: f32 = 0.314_159_27;
/// `(10 * PI / 180).toFloat()`: its turn down.
pub const PITCH: f32 = 0.174_532_92;
/// `(4 * PI / 180).toFloat()`: its tilt.
pub const ROLL: f32 = 0.069_813_17;
/// The head's spring: its natural frequency (rad/s).
pub const HEAD_W: f32 = 17.0;
/// Its damping ratio.
pub const HEAD_Z: f32 = 0.8;
/// Her tilt's own drift, a share of [`ROLL`].
pub const ROLL_DRIFT: f32 = 0.25;
/// Its lean into a stressed word.
pub const ROLL_NOD: f32 = 3.0;
/// An idle glance: how far it may look across.
pub const GLANCE_X: f32 = 0.2;
/// How far it may look up and down.
pub const GLANCE_Y: f32 = 0.12;
/// The least wait between glances, in ms.
pub const GLANCE_MIN: f32 = 3000.0;
/// How much longer it may be.
pub const GLANCE_SPAN: f32 = 5000.0;
/// How long a glance takes to arrive, in ms.
pub const GLANCE_GLIDE: f32 = 900.0;
/// The breath's rise in sheet px at depth 1.
pub const BREATH: f32 = 2.2;
/// A blink closes over this many ms.
pub const BLINK_CLOSE: f32 = 45.0;
/// It stays shut this long at least.
pub const BLINK_HOLD_MIN: f32 = 40.0;
/// And this long at most.
pub const BLINK_HOLD_MAX: f32 = 80.0;
/// It opens over this many.
pub const BLINK_OPEN: f32 = 100.0;
/// The gap between blinks: its median, in ms.
pub const BLINK_MEDIAN: f32 = 3400.0;
/// Its spread.
pub const BLINK_SPREAD: f32 = 0.45;
/// The least gap.
pub const GAP_MIN: f32 = 1200.0;
/// The most.
pub const GAP_MAX: f32 = 9000.0;
/// Talking blinks this much as often.
pub const TALK_BLINKS: f32 = 1.45;
/// A look that jumps further than this may blink.
pub const GLANCE_BLINK: f32 = 0.35;
/// With this chance.
pub const P_GLANCE_BLINK: f32 = 0.6;
/// No blink with a purpose comes within this many ms of the last one's end.
pub const BLINK_REST: f32 = 600.0;
/// A double blink's chance.
pub const DOUBLE: f32 = 0.15;
/// The gap to its second, in ms.
pub const DOUBLE_MIN: f32 = 150.0;
/// And how much more it may be.
pub const DOUBLE_SPAN: f32 = 150.0;
/// An ear's flick (rad/s).
pub const EAR_FLICK: f32 = 2.4;
/// Its lag behind a turn.
pub const EAR_LAG: f32 = 0.012;
/// Its flop with a hop.
pub const EAR_HOP: f32 = 0.0004;
/// How much the body's motion throws the hair.
pub const BODY_LAG: f32 = 0.0016;
/// How much it throws the bell.
pub const BODY_ANGLE: f32 = 0.0005;
/// The share of a carry her hair feels: the pet room's leaps are far bigger than a hop.
pub const CARRY_SHARE: f32 = 0.4;
/// How much the side lock's swing throws the ribbons.
pub const BOW_THROW: f32 = 0.03;

/// `blinkCurve`: a blink `long` ms long, `b` ms in: its opening, 1 to 0 and back.
#[must_use]
pub fn blink_curve(b: f32, long: f32) -> f32 {
    if b < BLINK_CLOSE {
        1.0 - b / BLINK_CLOSE
    } else if b < long - BLINK_OPEN {
        0.0
    } else if b < long {
        let u = (b - (long - BLINK_OPEN)) / BLINK_OPEN;
        1.0 - (1.0 - u) * (1.0 - u)
    } else {
        1.0
    }
}

/// `breathCurve`: the breath's shape over one cycle `u` (0 to 1): a quick in over its first two fifths, a slow out.
#[must_use]
pub fn breath_curve(u: f32) -> f32 {
    if u < 0.4 { -cos(PI * u / 0.4) } else { cos(PI * (u - 0.4) / 0.6) }
}

/// `Speech.At`: how open the mouth is, whether on a stressed syllable, and how far through it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct SpeechAt {
    pub open: f32,
    pub stress: bool,
    pub u: f32,
}

/// One syllable of a rhythm: when it starts, how long it is, how wide it opens, and whether the lips meet round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Syllable {
    pub(crate) t0: f32,
    pub(crate) d: f32,
    pub(crate) peak: f32,
    pub(crate) stress: bool,
    pub(crate) close: bool,
}

impl Syllable {
    /// The mouth `u` of the way through it.
    pub(crate) fn at(&self, u: f32) -> SpeechAt {
        let floor = if self.close { 0.0 } else { 0.15 };
        let wide = narrow(f64::from(sin(PI * u)).powf(1.1));
        SpeechAt { open: floor + (self.peak - floor) * wide, stress: self.stress, u }
    }
}

/// `Speech`: one speech rhythm (the mockup's, from a fixed seed, a twelve-second loop): phrases of three to eight
/// syllables, the first and now and then another stressed.
static SPEECH: LazyLock<(Vec<Syllable>, f32)> = LazyLock::new(|| {
    let mut r = mulberry32(11);
    let mut out = Vec::new();
    let mut t = 0.0_f32;
    while t < 12_000.0 {
        let n = 3 + double_to_int(r() * 6.0);
        for i in 0..n {
            let stress = i == 0 || r() < 0.25;
            let d = narrow((130.0 + r() * 110.0) * if stress { 1.3 } else { 1.0 });
            let peak = narrow(if stress { 0.85 + r() * 0.15 } else { 0.4 + r() * 0.45 });
            out.push(Syllable { t0: t, d, peak, stress, close: r() < 0.55 });
            t += d;
        }
        t += narrow(280.0 + r() * 480.0);
    }
    (out, t)
});

/// `Speech.length`: the loop's length, in ms.
#[must_use]
pub fn speech_length() -> f32 {
    SPEECH.1
}

/// `Speech.at`: the mouth `ms` into the loop.
#[must_use]
pub fn speech_at(ms: f32) -> SpeechAt {
    let (syllables, length) = &*SPEECH;
    let tt = ((ms % length) + length) % length;
    let said = syllables.iter().find(|s| tt >= s.t0 && tt < s.t0 + s.d);
    said.map_or(SpeechAt { open: 0.0, stress: false, u: 0.0 }, |s| s.at((tt - s.t0) / s.d))
}

/// One draw of the mockup's generator, bit for bit, so the rhythm is the one approved.
pub(crate) fn mulberry(a: i32) -> f64 {
    let ushr = |x: i32, by: u32| (x.cast_unsigned() >> by).cast_signed();
    let mut t = (a ^ ushr(a, 15)).wrapping_mul(0x01 | a);
    t = t.wrapping_add((t ^ ushr(t, 7)).wrapping_mul(0x3D | t)) ^ t;
    f64::from((t ^ ushr(t, 14)).cast_unsigned()) / 4_294_967_296.0
}

/// `mulberry32(seed)`.
fn mulberry32(seed: i32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6D2B_79F5);
        mulberry(a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_turns_are_whole_degrees() {
        let radians = |degrees: f64| narrow(degrees * std::f64::consts::PI / 180.0).to_bits();
        assert_eq!([YAW, PITCH, ROLL].map(f32::to_bits), [radians(18.0), radians(10.0), radians(4.0)]);
    }
}
