//! `core/ai/chessy/toys/PetToys.kt`: a yarn ball, a feather wand, a wind-up mouse and a bag of catnip, each a body in the
//! room she sits in. The room is pixels, x right, y down, z out of the screen toward the person; every speed and size is in
//! dp and scaled by the room's unit.
//!
//! Parity lanes: `chessy-toys` and `chessy-room`.

use super::chessy_play::{ChessyPlay, Playthings};
use crate::ai::chessy::gifts::gift_play::GiftPlay;
use crate::duel::dice::math::{Quat, V3};
use crate::kotlin::floats::{PI, coerce, coerce64, cos, exp, float, float_to_int, hypot, max, min, narrow, of, sin};
use crate::kotlin::random::Random;

/// `ToyKind`: her toys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ToyKind {
    Yarn,
    Feather,
    Mouse,
    Catnip,
}

impl ToyKind {
    /// `entries`.
    pub const ENTRIES: [Self; 4] = [Self::Yarn, Self::Feather, Self::Mouse, Self::Catnip];

    /// `title`, `short`, `verb` and `hint`: its words.
    #[must_use]
    pub fn words(self) -> [&'static str; 4] {
        match self {
            Self::Yarn => ["Yarn ball", "Yarn", "Throw", "Drag and throw"],
            Self::Feather => ["Feather wand", "Feather", "Wave", "Drag and wave"],
            Self::Mouse => ["Wind-up mouse", "Mouse", "Wind up", "Tap to wind"],
            Self::Catnip => ["Catnip", "Catnip", "Pour", "Hold up to pour"],
        }
    }
}

/// `PetRoom`: where the toys play, in pixels: the walls and the floor, and Chessy on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetRoom {
    /// The left wall.
    pub left: f32,
    /// The right wall.
    pub right: f32,
    /// The ceiling.
    pub top: f32,
    /// The floor.
    pub floor: f32,
    /// How high the middle of her head is over the floor.
    pub head_rise: f32,
    /// Its radius.
    pub head_r: f32,
    /// How high her mouth is over the floor.
    pub mouth_rise: f32,
    /// Half her drawn width: how near a wall her middle may come.
    pub half_w: f32,
    /// How far across her bite reaches.
    pub reach: f32,
    /// Where she is: her middle across.
    pub her_x: f32,
    /// How far she is off the floor (a hop).
    pub her_hop: f32,
    /// Pixels in a dp.
    pub unit: f32,
}

impl Default for PetRoom {
    fn default() -> Self {
        Self {
            left: 0.0,
            right: 1000.0,
            top: 0.0,
            floor: 800.0,
            head_rise: 400.0,
            head_r: 200.0,
            mouth_rise: 240.0,
            half_w: 300.0,
            reach: 120.0,
            her_x: 500.0,
            her_hop: 0.0,
            unit: 1.0,
        }
    }
}

impl PetRoom {
    /// `headX`, `mouthX` and `middle`: her middle across.
    #[must_use]
    pub fn middle(&self) -> f32 {
        self.her_x
    }

    /// `headY`.
    #[must_use]
    pub fn head_y(&self) -> f32 {
        self.floor - self.head_rise - self.her_hop
    }

    /// `mouthY`.
    #[must_use]
    pub fn mouth_y(&self) -> f32 {
        self.floor - self.mouth_rise - self.her_hop
    }
}

/// `ToyHit`: what a toy did, or she did with it, that she answers or that sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToyHit {
    /// It flew past her face, or she spotted it running.
    Near,
    /// It hit the floor or a wall: a sound.
    Bounce,
    /// She bit it and sent it flying.
    Bit,
    /// She caught the mouse: it bounced off her.
    Caught,
    /// Her bite or pounce missed.
    Missed,
    /// The feather swept through the air fast: a sound.
    Swish,
    /// She leapt.
    Pounce,
    /// She landed from a leap.
    Land,
    /// Catnip pouring out of the bag: a sound.
    Pour,
    /// She threw herself down and rolled in the catnip on the floor.
    Roll,
    /// A gift went back into the chest.
    Stored,
    /// She reached a hand held still and began rubbing against it.
    Snuggle,
}

/// `ToyEvent`: what happened, where and how hard; no kind is she alone, or a gift.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct ToyEvent {
    pub kind: Option<ToyKind>,
    pub hit: ToyHit,
    pub x: f32,
    pub y: f32,
    pub strength: f32,
}

impl ToyEvent {
    pub(crate) fn new(kind: impl Into<Option<ToyKind>>, hit: ToyHit, x: f32, y: f32, strength: f32) -> Self {
        Self { kind: kind.into(), hit, x, y, strength }
    }
}

/// `TOY_LIGHT`: the light, as the dice have it: from above the person's left shoulder.
#[must_use]
pub fn toy_light() -> V3 {
    V3::of(-0.45, -0.35, 1.0).normalized()
}

/// `toyShade`: a step of shade for a surface whose normal meets the light at `lit`: 0 none, then the faintest to the
/// darkest.
#[must_use]
pub fn toy_shade(lit: f64) -> i32 {
    if lit > 0.8 {
        0
    } else if lit > 0.45 {
        1
    } else if lit > 0.1 {
        2
    } else {
        3
    }
}

/// A turned point's parts as floats.
fn floats(v: V3) -> (f32, f32) {
    (narrow(v.x), narrow(v.y))
}

/// `Rope`: a string of links hung from its first point: Verlet, as a strand of yarn, a mouse's tail and the feather's
/// string are. Its first point is put where it hangs from each step; the floor holds the rest up.
#[derive(Debug, Clone, PartialEq)]
pub struct Rope {
    /// A link's length, in pixels.
    pub link: f32,
    x: Vec<f32>,
    y: Vec<f32>,
    px: Vec<f32>,
    py: Vec<f32>,
}

impl Rope {
    pub(crate) fn new(n: usize, link: f32) -> Self {
        let none = vec![0.0; n + 1];
        Self { link, x: none.clone(), y: none.clone(), px: none.clone(), py: none }
    }

    /// `x`: each point, across.
    #[must_use]
    pub fn x(&self) -> &[f32] {
        &self.x
    }

    /// `y`: each point, down.
    #[must_use]
    pub fn y(&self) -> &[f32] {
        &self.y
    }

    /// Where its end is.
    fn end(&self) -> (f32, f32) {
        let n = self.x.len() - 1;
        (self.x[n], self.y[n])
    }

    /// `hang`: laid out straight down from (`ax`, `ay`), at rest.
    fn hang(&mut self, ax: f32, ay: f32) {
        for i in 0..self.x.len() {
            self.x[i] = ax;
            self.y[i] = ay + of(i) * self.link;
        }
        self.px.clone_from(&self.x);
        self.py.clone_from(&self.y);
    }

    /// `kick`: its end kicked by (`vx`, `vy`) pixels a second, as of a step of `dt`.
    fn kick(&mut self, vx: f32, vy: f32, dt: f32) {
        let n = self.x.len() - 1;
        self.px[n] = self.x[n] - vx * dt;
        self.py[n] = self.y[n] - vy * dt;
    }

    /// `endSpeed`: how fast its end moves, pixels a second, over the last step of `dt`.
    fn end_speed(&self, dt: f32) -> f32 {
        let n = self.x.len() - 1;
        if dt <= 0.0 { 0.0 } else { hypot(self.x[n] - self.px[n], self.y[n] - self.py[n]) / dt }
    }

    fn step(&mut self, dt: f32, (ax, ay): (f32, f32), gravity: f32, floor: f32, damping: f32) {
        let Self { link, x, y, px, py } = self;
        let g = gravity * dt * dt;
        for i in 1..x.len() {
            let was = (std::mem::replace(&mut px[i], x[i]), std::mem::replace(&mut py[i], y[i]));
            let vx = (x[i] - was.0) * damping;
            let vy = (y[i] - was.1) * damping;
            x[i] += vx;
            y[i] += vy + g;
        }
        px[0] = x[0];
        py[0] = y[0];
        x[0] = ax;
        y[0] = ay;
        for _ in 0..6 {
            for i in 0..x.len() - 1 {
                let dx = x[i + 1] - x[i];
                let dy = y[i + 1] - y[i];
                let d = max(1e-4, (dx * dx + dy * dy).sqrt());
                let k = (d - *link) / d;
                if i == 0 {
                    x[1] -= dx * k;
                    y[1] -= dy * k;
                } else {
                    x[i] += dx * k * 0.5;
                    y[i] += dy * k * 0.5;
                    x[i + 1] -= dx * k * 0.5;
                    y[i + 1] -= dy * k * 0.5;
                }
            }
            for i in 1..x.len() {
                if y[i] > floor {
                    y[i] = floor;
                    px[i] = x[i] - (x[i] - px[i]) * 0.6;
                }
            }
        }
    }
}

/// How strongly everything falls, in dp a second a second.
pub const GRAVITY: f32 = 2600.0;
/// How fast a roll dies away.
pub const ROLL_DRAG: f32 = 1.1;
/// The fastest a throw is, in dp a second.
pub const THROW_CAP: f32 = 4200.0;

/// A hand's speed cut to `cap`.
pub(crate) fn capped(tvx: f32, tvy: f32, cap: f32) -> (f32, f32, f32) {
    let s = hypot(tvx, tvy);
    let k = if s > cap { cap / s } else { 1.0 };
    (tvx * k, tvy * k, s)
}

/// `Yarn`: a ball of yarn `radius` pixels across its middle: thrown, it flies, spins, bounces off the walls and the floor
/// and rolls to a stop with its spin matched to its roll; its loose end trails. A bite ([`Yarn::kick`]) sends it off again.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Yarn {
    pub radius: f32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub q: Quat,
    pub w: V3,
    pub held: bool,
    pub out: bool,
    pub strand: Rope,
    cool_near: f32,
    cool_bounce: f32,
}

impl Yarn {
    /// `Yarn(radius)`.
    #[must_use]
    pub fn new(radius: f32) -> Self {
        Self {
            radius,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            q: Quat::of(0.92, 0.2, 0.3, 0.1).normalized(),
            w: V3::ZERO,
            held: false,
            out: false,
            strand: Rope::new(7, radius * 0.42),
            cool_near: 0.0,
            cool_bounce: 0.0,
        }
    }

    /// `onFloor`: whether it lies or rolls on the floor.
    #[must_use]
    pub fn on_floor(&self, room: &PetRoom) -> bool {
        !self.held && self.y >= room.floor - self.radius - 1.0 && self.vy.abs() < 60.0 * room.unit
    }

    /// `anchor`: where its loose end leaves the ball, on its surface.
    #[must_use]
    pub fn anchor(&self) -> V3 {
        self.q.rotate(V3::of(0.3, 0.95, 0.1).normalized())
    }

    fn tied(&self) -> (f32, f32) {
        let (ax, ay) = floats(self.anchor());
        (self.x + ax * self.radius, self.y + ay * self.radius)
    }

    /// `place`.
    pub fn place(&mut self, px: f32, py: f32) {
        self.x = px;
        self.y = py;
        self.vx = 0.0;
        self.vy = 0.0;
        self.w = V3::ZERO;
        let (ax, ay) = self.tied();
        self.strand.hang(ax, ay);
    }

    /// `moving`.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.held || self.vx.abs() > 2.0 || self.vy.abs() > 2.0 || self.w.length() > 0.05
    }

    fn step(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        if !self.out {
            return;
        }
        let u = room.unit;
        self.cool_near = max(0.0, self.cool_near - dt);
        self.cool_bounce = max(0.0, self.cool_bounce - dt);
        if !self.held {
            self.fly(dt, room, events);
        }
        self.q = self.q.integrate(self.w, f64::from(dt));
        self.strand.link = self.radius * 0.42;
        self.strand.step(dt, self.tied(), GRAVITY * u, room.floor, 0.985);
    }

    fn fly(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let r = self.radius;
        self.vy += GRAVITY * u * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        // the walls and the ceiling
        if self.x < room.left + r {
            self.x = room.left + r;
            if self.vx < 0.0 {
                self.bounced(-self.vx, u, events);
                self.vx = -self.vx * 0.7;
            }
        }
        if self.x > room.right - r {
            self.x = room.right - r;
            if self.vx > 0.0 {
                self.bounced(self.vx, u, events);
                self.vx = -self.vx * 0.7;
            }
        }
        if self.y < room.top + r {
            self.y = room.top + r;
            if self.vy < 0.0 {
                self.vy = -self.vy * 0.6;
            }
        }
        // the floor: a bounce that dies away, then a roll
        let on_floor = self.y >= room.floor - r - 0.5;
        if self.y > room.floor - r {
            self.y = room.floor - r;
            if self.vy > 0.0 {
                self.bounced(self.vy, u, events);
                self.vy = if self.vy > 60.0 * u { -self.vy * 0.48 } else { 0.0 };
            }
        }
        if on_floor && self.vy.abs() < 1.0 {
            self.vx *= exp(-ROLL_DRAG * dt);
            if self.vx.abs() < 3.0 * u {
                self.vx = 0.0;
            }
            // spin matched to the roll; the other turns die away
            let fade = (-6.0 * f64::from(dt)).exp();
            self.w = V3::of(self.w.x * fade, self.w.y * fade, f64::from(self.vx / r));
        } else {
            self.w = self.w.times((-0.3 * f64::from(dt)).exp());
        }
        // flying close past her face
        let d = hypot(self.x - room.middle(), self.y - room.head_y());
        if d < room.head_r * 1.7 && hypot(self.vx, self.vy) > 700.0 * u && self.cool_near <= 0.0 {
            self.cool_near = 2.5;
            events.push(ToyEvent::new(ToyKind::Yarn, ToyHit::Near, self.x, self.y, 1.0));
        }
    }

    fn bounced(&mut self, speed: f32, u: f32, events: &mut Vec<ToyEvent>) {
        if speed < 180.0 * u || self.cool_bounce > 0.0 {
            return;
        }
        self.cool_bounce = 0.07;
        let hard = coerce(speed / (1800.0 * u), 0.1, 1.0);
        events.push(ToyEvent::new(ToyKind::Yarn, ToyHit::Bounce, self.x, self.y, hard));
    }

    /// `kick`: bitten: off it goes at (`kvx`, `kvy`) pixels a second, spinning.
    pub fn kick(&mut self, kvx: f32, kvy: f32, random: &mut Random) {
        self.vx = kvx;
        self.vy = kvy;
        let x = random.next_double_range(-6.0, 6.0);
        let y = random.next_double_range(-6.0, 6.0);
        self.w = V3::of(x, y, f64::from(self.vx / self.radius));
    }

    /// `release`: thrown from the hand at (`tvx`, `tvy`) pixels a second, given a spin to match.
    pub fn release(&mut self, tvx: f32, tvy: f32, room: &PetRoom, random: &mut Random) {
        self.held = false;
        (self.vx, self.vy, _) = capped(tvx, tvy, THROW_CAP * room.unit);
        let x = f64::from(self.vy / self.radius) * 0.6 + random.next_double_range(-2.0, 2.0);
        let y = f64::from(-self.vx / self.radius) * 0.4 + random.next_double_range(-2.0, 2.0);
        self.w = V3::of(x, y, f64::from(self.vx / self.radius));
    }
}

/// `WindupMouse`: a clockwork mouse `length` pixels nose to tail: wound, it runs along the floor and turns at the walls;
/// caught, it bounces off her and lands on its feet, still running; run down, it stops.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct WindupMouse {
    pub length: f32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing: f32,
    pub q: Quat,
    pub w: V3,
    pub held: bool,
    pub out: bool,
    /// Seconds of running left in its spring.
    pub wound: f32,
    /// Its key's turn, radians: it turns while the spring runs.
    pub key: f32,
    /// Its gait: a little up-and-down as it runs, in pixels.
    pub hop: f32,
    pub tail: Rope,
    clock: f32,
}

/// How fast the mouse runs, in dp a second.
pub const RUN: f32 = 230.0;
/// Seconds one winding lasts.
pub const WIND: f32 = 4.5;

impl WindupMouse {
    /// `WindupMouse(length)`.
    #[must_use]
    pub fn new(length: f32) -> Self {
        Self {
            length,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            facing: 1.0,
            q: Quat::IDENTITY,
            w: V3::ZERO,
            held: false,
            out: false,
            wound: 0.0,
            key: 0.0,
            hop: 0.0,
            tail: Rope::new(6, length * 0.1),
            clock: 0.0,
        }
    }

    /// `height`.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.length * 0.42
    }

    /// `moving`.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.held || self.wound > 0.0 || self.vy.abs() > 2.0 || self.vx.abs() > 2.0 || self.w.length() > 0.05
    }

    /// `place`.
    pub fn place(&mut self, px: f32, py: f32) {
        self.x = px;
        self.y = py;
        self.vx = 0.0;
        self.vy = 0.0;
        self.w = V3::ZERO;
        self.q = self.upright();
        self.tail.hang(px - self.facing * self.length * 0.5, py);
    }

    /// `upright`: standing on its feet, facing its way: turned half round its upright axis to face left.
    #[must_use]
    pub fn upright(&self) -> Quat {
        if self.facing > 0.0 { Quat::IDENTITY } else { Quat::of(0.0, 0.0, 1.0, 0.0) }
    }

    /// `wind`.
    pub fn wind(&mut self, seconds: f32) {
        self.wound = seconds;
    }

    fn step(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        if !self.out {
            return;
        }
        let u = room.unit;
        self.clock += dt;
        if self.held {
            self.vx = 0.0;
            self.vy = 0.0;
            self.hop = 0.0;
        } else {
            self.run(dt, room, events);
        }
        let (bx, by) = floats(self.q.rotate(V3::of(-0.5, 0.05, 0.0)));
        self.tail.link = self.length * 0.1;
        let tied = (self.x + bx * self.length, self.y + by * self.length + self.hop);
        self.tail.step(dt, tied, GRAVITY * u * 0.4, room.floor, 0.985);
    }

    fn run(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let floor_y = room.floor - self.height() / 2.0;
        self.vy += GRAVITY * u * dt;
        self.y += self.vy * dt;
        let on_floor = self.y >= floor_y - 0.5;
        if self.y > floor_y {
            self.y = floor_y;
            if self.vy > 0.0 {
                if self.vy > 250.0 * u {
                    let hard = coerce(self.vy / (1800.0 * u), 0.1, 1.0);
                    events.push(ToyEvent::new(ToyKind::Mouse, ToyHit::Bounce, self.x, self.y, hard));
                }
                self.vy = if self.vy > 80.0 * u { -self.vy * 0.3 } else { 0.0 };
            }
        }
        if on_floor && self.vy.abs() < 1.0 {
            // on its feet again, it settles upright; then it runs while it is wound
            self.q = Quat::nlerp(self.q, self.upright(), (f64::from(dt) * 12.0).min(1.0));
            self.w = V3::ZERO;
            if self.wound > 0.0 {
                self.wound -= dt;
                self.vx = self.facing * RUN * u * if self.wound < 0.6 { self.wound / 0.6 } else { 1.0 };
                self.key += dt * 9.0;
                self.hop = sin(self.clock * 22.0).abs() * self.length * 0.025;
            } else {
                self.wound = 0.0;
                self.vx *= exp(-8.0 * dt);
                self.hop = 0.0;
            }
        } else {
            self.q = self.q.integrate(self.w, f64::from(dt));
            self.hop = 0.0;
        }
        self.x += self.vx * dt;
        let half = self.length * 0.5;
        if self.x < room.left + half {
            self.x = room.left + half;
            self.facing = 1.0;
            self.vx = self.vx.abs();
        }
        if self.x > room.right - half {
            self.x = room.right - half;
            self.facing = -1.0;
            self.vx = -self.vx.abs();
        }
    }

    /// `bounce`: caught by her: it bounces up off her nose and flips.
    pub fn bounce(&mut self, room: &PetRoom, random: &mut Random) {
        let u = room.unit;
        self.vy = -(950.0 + random.next_float() * 250.0) * u;
        self.vx = self.facing * (140.0 + random.next_float() * 120.0) * u;
        self.w = V3::of(0.0, 0.0, f64::from(self.facing) * (12.0 + random.next_double() * 4.0));
    }

    /// `release`: let go from the hand, moving (`tvx`, `tvy`) pixels a second: it falls, tumbling if it was thrown.
    pub fn release(&mut self, tvx: f32, tvy: f32, room: &PetRoom) {
        self.held = false;
        let (vx, vy, s) = capped(tvx, tvy, THROW_CAP * 0.6 * room.unit);
        self.vx = vx * 0.5;
        self.vy = vy;
        if tvx.abs() > 40.0 * room.unit {
            self.facing = if tvx > 0.0 { 1.0 } else { -1.0 };
        }
        self.w = if s > 400.0 * room.unit {
            V3::of(0.0, 0.0, coerce64(f64::from(tvx / self.length) * 0.4, -14.0, 14.0))
        } else {
            V3::ZERO
        };
    }
}

/// `FeatherWand`: a feather on a string at the end of a wand: in the hand, the wand's handle follows the pointer and the
/// feather swings after it; a bite that lands knocks it flying.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct FeatherWand {
    pub stick: f32,
    pub hx: f32,
    pub hy: f32,
    pub held: bool,
    pub string: Rope,
    cool: f32,
    dt_last: f32,
}

impl FeatherWand {
    /// `FeatherWand(stick)`.
    #[must_use]
    pub fn new(stick: f32) -> Self {
        Self {
            stick,
            hx: 0.0,
            hy: 0.0,
            held: false,
            string: Rope::new(9, stick * 0.07),
            cool: 0.0,
            dt_last: 1.0 / 60.0,
        }
    }

    /// `tip`: the wand's tip, where the string hangs from: up from the handle and leaning toward her.
    #[must_use]
    pub fn tip(&self, room: &PetRoom) -> (f32, f32) {
        let lean = (if self.hx < room.middle() { 1.0_f32 } else { -1.0 }) * 0.42;
        let n = (1.0 + lean * lean).sqrt();
        (self.hx + lean / n * self.stick, self.hy - 1.0 / n * self.stick)
    }

    /// `take`.
    pub fn take(&mut self, x: f32, y: f32, room: &PetRoom) {
        self.held = true;
        self.hx = x;
        self.hy = y;
        let (tx, ty) = self.tip(room);
        self.string.link = self.stick * 0.07;
        self.string.hang(tx, ty);
    }

    /// `endX` and `endY`: where the feather is.
    #[must_use]
    pub fn end(&self) -> (f32, f32) {
        self.string.end()
    }

    /// `speed`: the feather's, pixels a second.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.string.end_speed(self.dt_last)
    }

    fn step(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        if !self.held {
            return;
        }
        self.dt_last = max(dt, 1e-3);
        self.cool = max(0.0, self.cool - dt);
        self.string.step(dt, self.tip(room), GRAVITY * room.unit * 0.35, room.floor, 0.97);
        if self.speed() > 1100.0 * room.unit && self.cool <= 0.0 {
            self.cool = 0.28;
            let (x, y) = self.end();
            let hard = coerce(self.speed() / (2600.0 * room.unit), 0.2, 1.0);
            events.push(ToyEvent::new(ToyKind::Feather, ToyHit::Swish, x, y, hard));
        }
    }

    /// `knock`: bitten: the feather knocked at (`vx`, `vy`) pixels a second.
    pub fn knock(&mut self, vx: f32, vy: f32) {
        self.string.kick(vx, vy, self.dt_last);
    }
}

/// `Catnip`: a bag of catnip. In the hand it hangs upright and swings with the hand's way across; held up a moment, it tips
/// over toward her and pours, a flake at a time, until it is empty; back in its slot it fills again.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Catnip {
    pub size: f32,
    pub x: f32,
    pub y: f32,
    pub held: bool,
    angle: f32,
    /// What is left in it, 0 to 1.
    pub fill: f32,
    pub flakes: Flakes,
    spin: f32,
    held_for: f32,
    last: Option<(f32, f32)>,
    hand_vx: f32,
    hand_vy: f32,
    owed: f32,
    heard: f32,
}

/// Degrees the bag tips to, held up.
pub const POUR: f32 = 125.0;
/// Past this many it pours.
pub const SPILL: f32 = 70.0;
/// How long it is held before it tips, seconds.
pub const TIP_AFTER: f32 = 0.25;
/// Flakes a second at full tip.
pub const FLOW: f32 = 42.0;
/// Flakes in a full bag.
pub const PER_BAG: f32 = 70.0;
/// Seconds to fill again, in its slot.
pub const REFILL: f32 = 40.0;
/// The most flakes in the room.
pub const MAX_FLAKES: usize = 260;
/// The bag's mouth from its middle, in its sizes.
pub const MOUTH: f32 = 0.55;

fn rad(degrees: f32) -> f32 {
    degrees * PI / 180.0
}

/// An ease from 0 to 1.
pub(crate) fn eased(v: f32) -> f32 {
    let c = coerce(v, 0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

impl Catnip {
    /// `Catnip(size)`.
    #[must_use]
    pub fn new(size: f32) -> Self {
        Self {
            size,
            x: 0.0,
            y: 0.0,
            held: false,
            angle: 0.0,
            fill: 1.0,
            flakes: Flakes::new(MAX_FLAKES),
            spin: 0.0,
            held_for: 0.0,
            last: None,
            hand_vx: 0.0,
            hand_vy: 0.0,
            owed: 0.0,
            heard: 0.0,
        }
    }

    /// `angle`: the bag's tip, degrees: 0 upright, positive leaning right.
    #[must_use]
    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// `mouthX` and `mouthY`: the bag's mouth, room pixels.
    #[must_use]
    pub fn mouth(&self) -> (f32, f32) {
        let a = rad(self.angle);
        (self.x + sin(a) * self.size * MOUTH, self.y - cos(a) * self.size * MOUTH)
    }

    /// `over`: whether it is over her: her head, or as near it as a sniff reaches.
    #[must_use]
    pub fn over(&self, room: &PetRoom) -> bool {
        hypot(self.x - room.middle(), self.y - room.head_y()) < room.head_r * 1.15
    }

    /// `moving`: the bag swinging or flakes in the air.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.held || self.angle.abs() > 0.3 || self.spin.abs() > 0.3 || !self.flakes.all().is_empty()
    }

    fn step(&mut self, dt: f32, room: &PetRoom, random: &mut Random, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let target = if self.held {
            self.held_for += dt;
            if let Some((last_x, last_y)) = self.last
                && dt > 0.0
            {
                let k = min(1.0, dt * 12.0);
                self.hand_vx += ((self.x - last_x) / dt - self.hand_vx) * k;
                self.hand_vy += ((self.y - last_y) / dt - self.hand_vy) * k;
            }
            self.last = Some((self.x, self.y));
            // held up a moment it tips toward her; the hand's way across swings it
            let toward = if self.x < room.her_x { 1.0 } else { -1.0 };
            let tip = POUR * toward * eased((self.held_for - TIP_AFTER) / 0.45);
            tip + coerce(self.hand_vx / u * 0.05, -70.0, 70.0)
        } else {
            self.held_for = 0.0;
            self.last = None;
            self.hand_vx = 0.0;
            self.hand_vy = 0.0;
            0.0
        };
        self.spin += ((target - self.angle) * 60.0 - self.spin * 11.0) * dt;
        self.angle += self.spin * dt;
        // tipped past the spill, it pours, faster the further over
        let over = self.angle.abs() - SPILL;
        if self.held && self.fill > 0.0 && over > 0.0 {
            let rate = coerce(over / (POUR - SPILL), 0.0, 1.2);
            self.owed += dt * FLOW * rate;
            while self.owed >= 1.0 && self.fill > 0.0 {
                self.owed -= 1.0;
                self.fill = max(0.0, self.fill - 1.0 / PER_BAG);
                self.spill(u, random);
            }
            self.heard -= dt;
            if self.heard <= 0.0 {
                let (x, y) = self.mouth();
                events.push(ToyEvent::new(ToyKind::Catnip, ToyHit::Pour, x, y, coerce(rate, 0.3, 1.0)));
                self.heard = 0.3;
            }
        } else {
            self.owed = 0.0;
        }
        if !self.held {
            self.fill = min(1.0, self.fill + dt / REFILL);
        }
        self.flakes.step(dt, room, random);
    }

    fn spill(&mut self, u: f32, random: &mut Random) {
        let a = rad(self.angle);
        let mut coin = || random.next_float();
        let speed = (50.0 + coin() * 90.0) * u;
        let (mouth_x, mouth_y) = self.mouth();
        let x = mouth_x + (coin() - 0.5) * self.size * 0.25;
        let y = mouth_y + (coin() - 0.5) * self.size * 0.1;
        let vx = self.hand_vx * 0.4 + sin(a) * speed + (coin() - 0.5) * 60.0 * u;
        let vy = self.hand_vy * 0.4 - cos(a) * speed + (coin() - 0.5) * 40.0 * u;
        self.flakes.add(x, y, vx, vy, random);
    }

    /// `sprinkle`: a pinch shaken out at `at_x` from `from_y` (a tap on the bag in its slot): `n` flakes, as much as the bag
    /// holds.
    pub fn sprinkle(&mut self, at_x: f32, from_y: f32, n: i32, room: &PetRoom, random: &mut Random) -> i32 {
        let u = room.unit;
        let k = n.min(float_to_int(self.fill * PER_BAG));
        for _ in 0..k {
            let x = at_x + (random.next_float() - 0.5) * room.reach * 2.2;
            let y = from_y - random.next_float() * 60.0 * u;
            let vx = (random.next_float() - 0.5) * 120.0 * u;
            let vy = random.next_float() * 60.0 * u;
            self.flakes.add(x, y, vx, vy, random);
        }
        self.fill = max(0.0, self.fill - float(k) / PER_BAG);
        k
    }

    /// `patch`: where catnip lies thickest on the floor: its middle and how many flakes, or none when there is too little.
    #[must_use]
    pub fn patch(&self, room: &PetRoom) -> Option<(f32, i32)> {
        self.flakes.patch(room)
    }
}

/// One of [`Flakes`]: where it is, how fast it goes, its turn in degrees, its age and whether it lies on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Flake {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub turn: f32,
    pub age: f32,
    pub down: bool,
    spin_rate: f32,
}

/// `Flakes`: catnip flakes: each falls, fluttering, settles on the floor and stays a while, then fades.
#[derive(Debug, Clone, PartialEq)]
pub struct Flakes {
    most: usize,
    all: Vec<Flake>,
}

/// Seconds a flake stays.
pub const LIFE: f32 = 24.0;
/// The last of them it fades over.
pub const FADE: f32 = 4.0;
/// How fast a flake falls at most, in dp a second.
pub const FALL: f32 = 420.0;

impl Flakes {
    /// `Flakes(max)`.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self { most, all: Vec::new() }
    }

    /// The flakes there are.
    #[must_use]
    pub fn all(&self) -> &[Flake] {
        &self.all
    }

    /// `falling`: how many are still in the air.
    #[must_use]
    pub fn falling(&self) -> usize {
        self.all.iter().filter(|f| !f.down).count()
    }

    /// `lying`: how many lie on the floor.
    #[must_use]
    pub fn lying(&self) -> usize {
        self.all.len() - self.falling()
    }

    /// `add`: one more; past the most there may be, in the oldest one's place.
    pub fn add(&mut self, x: f32, y: f32, vx: f32, vy: f32, random: &mut Random) {
        let turn = random.next_float() * 360.0;
        let spin_rate = (random.next_float() - 0.5) * 900.0;
        let flake = Flake { x, y, vx, vy, turn, age: 0.0, down: false, spin_rate };
        if self.all.len() < self.most {
            self.all.push(flake);
            return;
        }
        let mut oldest = 0;
        for i in 1..self.all.len() {
            if self.all[i].age > self.all[oldest].age {
                oldest = i;
            }
        }
        self.all[oldest] = flake;
    }

    /// `step`.
    pub fn step(&mut self, dt: f32, room: &PetRoom, random: &mut Random) {
        let u = room.unit;
        let mut i = 0;
        while i < self.all.len() {
            let f = &mut self.all[i];
            f.age += dt;
            if f.age > LIFE {
                // the last one takes its place, and is stepped there
                self.all.swap_remove(i);
                continue;
            }
            if !f.down {
                f.vy = min(f.vy + GRAVITY * 0.5 * u * dt, FALL * u);
                f.vx *= exp(-dt * 2.5);
                f.x += f.vx * dt + sin(f.age * 8.0 + of(i)) * 24.0 * u * dt;
                f.y += f.vy * dt;
                f.turn += f.spin_rate * dt;
                if f.x < room.left {
                    f.x = room.left;
                    f.vx = f.vx.abs() * 0.3;
                }
                if f.x > room.right {
                    f.x = room.right;
                    f.vx = -f.vx.abs() * 0.3;
                }
                let floor = room.floor - (1.0 + random.next_float() * 4.0) * u;
                if f.y >= floor {
                    f.y = floor;
                    f.vx = 0.0;
                    f.vy = 0.0;
                    f.down = true;
                }
            }
            i += 1;
        }
    }

    /// `alpha`: how visible flake `i` is: whole, then fading over its last seconds.
    #[must_use]
    pub fn alpha(&self, i: usize) -> f32 {
        coerce(1.0 - (self.all[i].age - (LIFE - FADE)) / FADE, 0.0, 1.0)
    }

    /// `kick`: she rolls through flakes within `half` of `cx`: they jump up and aside, the way she pushes (`push`, pixels a
    /// second).
    pub fn kick(&mut self, cx: f32, half: f32, push: f32, room: &PetRoom, random: &mut Random) {
        let u = room.unit;
        for f in &mut self.all {
            if !f.down || (f.x - cx).abs() > half || random.next_float() > 0.25 {
                continue;
            }
            let side: f32 = if f.x >= cx { 1.0 } else { -1.0 };
            f.down = false;
            f.vx = side * (40.0 + random.next_float() * 120.0) * u + push * 0.15;
            f.vy = -(80.0 + random.next_float() * 200.0) * u;
        }
    }

    /// `patch`: where the flakes on the floor lie thickest, three of her reaches across: its middle and its count.
    #[must_use]
    pub fn patch(&self, room: &PetRoom) -> Option<(f32, i32)> {
        let bin = max(1.0, room.reach * 1.2);
        let place = |x: f32| float_to_int((x - room.left) / bin);
        let bins = usize::try_from(place(room.right).wrapping_add(1)).unwrap_or_default().max(1);
        let mut n = vec![0; bins];
        let mut sx = vec![0.0_f32; bins];
        for f in self.all.iter().filter(|f| f.down) {
            let b = usize::try_from(place(f.x)).unwrap_or_default().min(bins - 1);
            n[b] += 1;
            sx[b] += f.x;
        }
        let around = |b: usize| b.saturating_sub(1)..(b + 2).min(bins);
        let mut best = None;
        let mut best_n = 0;
        for b in 0..bins {
            let k: i32 = n[around(b)].iter().sum();
            if k > best_n {
                best_n = k;
                best = Some(b);
            }
        }
        let best = best?;
        let sum = sx[around(best)].iter().fold(0.0, |sum, x| sum + x);
        Some((sum / float(best_n), best_n))
    }
}

/// `PetToys`: every toy in the room, stepped together, with her gifts and her.
#[derive(Debug, Clone)]
pub struct PetToys {
    /// The room.
    pub room: PetRoom,
    /// The dice everything in it draws from.
    pub random: Random,
    /// The yarn.
    pub yarn: Yarn,
    /// The mouse.
    pub mouse: WindupMouse,
    /// The feather's wand.
    pub wand: FeatherWand,
    /// The catnip.
    pub catnip: Catnip,
    /// Her gifts: the box she makes, the gifts out, the chest.
    pub gifts: GiftPlay,
    /// Her, playing with them.
    pub her: ChessyPlay,
    last_moving: Option<ToyKind>,
}

/// The yarn's size across its middle, in dp.
pub const YARN_R: f32 = 44.0;
/// The mouse's length.
pub const MOUSE_L: f32 = 124.0;
/// The wand's.
pub const WAND_L: f32 = 230.0;
/// The bag's size.
pub const NIP_S: f32 = 78.0;

impl PetToys {
    /// `PetToys(room, seed)`.
    #[must_use]
    pub fn new(room: PetRoom, seed: i32) -> Self {
        Self {
            room,
            random: Random::new(i64::from(seed)),
            yarn: Yarn::new(YARN_R),
            mouse: WindupMouse::new(MOUSE_L),
            wand: FeatherWand::new(WAND_L),
            catnip: Catnip::new(NIP_S),
            gifts: GiftPlay::default(),
            her: ChessyPlay::default(),
            last_moving: None,
        }
    }

    /// `scale`: sizes from the room's unit, times `k`.
    pub fn scale(&mut self, k: f32) {
        let u = self.room.unit * k;
        self.yarn.radius = YARN_R * u;
        self.mouse.length = MOUSE_L * u;
        self.wand.stick = WAND_L * u;
        self.catnip.size = NIP_S * u;
    }

    /// `moving`.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.yarn.out && self.yarn.moving()
            || self.mouse.out && self.mouse.moving()
            || self.wand.held
            || self.yarn.held
            || self.mouse.held
            || self.catnip.moving()
            || self.her.moving()
            || self.gifts.moving()
    }

    /// `step`: advance `dt` seconds (cut into steps of at most 1/120 s); what happened, for her to answer.
    pub fn step(&mut self, dt: f32) -> Vec<ToyEvent> {
        let mut events = Vec::new();
        let d = coerce(dt, 0.0, 0.1);
        let pieces = float_to_int((d * 120.0).ceil()).max(1);
        let h = d / float(pieces);
        for _ in 0..pieces {
            let Self { room, random, yarn, mouse, wand, catnip, gifts, her, .. } = self;
            yarn.step(h, room, &mut events);
            mouse.step(h, room, &mut events);
            wand.step(h, room, &mut events);
            catnip.step(h, room, random, &mut events);
            gifts.step(h, room, &mut events);
            her.step(h, room, &mut Playthings { yarn, mouse, wand, catnip }, random, &mut events);
        }
        self.watch();
        events
    }

    /// Which toy moved last, if it still does.
    fn watch(&mut self) {
        let (yarn, mouse) = (&self.yarn, &self.mouse);
        if yarn.held || yarn.out && yarn.moving() && hypot(yarn.vx, yarn.vy) > 60.0 * self.room.unit {
            self.last_moving = Some(ToyKind::Yarn);
        }
        if mouse.held || mouse.out && mouse.wound > 0.0 {
            self.last_moving = Some(ToyKind::Mouse);
        }
        if self.wand.held {
            self.last_moving = Some(ToyKind::Feather);
        }
        if self.catnip.held {
            self.last_moving = Some(ToyKind::Catnip);
        }
        let still = match self.last_moving {
            Some(ToyKind::Yarn) => !yarn.moving(),
            Some(ToyKind::Mouse) => !mouse.moving(),
            Some(ToyKind::Feather) => !self.wand.held,
            Some(ToyKind::Catnip) => !self.catnip.held,
            None => false,
        };
        if still {
            self.last_moving = None;
        }
    }

    /// `focus`: what she is watching, in room pixels: the toy in play, or none for the person's hand. A gift in the hand or
    /// in the air, or the box she is making, comes before anything else.
    #[must_use]
    pub fn focus(&self) -> Option<(f32, f32)> {
        let gift = self.gifts.out().iter().find(|g| g.held || !g.on_floor(&self.room)).or(self.gifts.made_box());
        if let Some(g) = gift {
            return Some((g.x, g.y));
        }
        Some(match self.her.target().or(self.last_moving)? {
            ToyKind::Yarn => (self.yarn.x, self.yarn.y),
            ToyKind::Mouse => (self.mouse.x, self.mouse.y),
            ToyKind::Feather => self.wand.end(),
            ToyKind::Catnip if self.catnip.held => self.catnip.mouth(),
            ToyKind::Catnip => {
                let patch = self.catnip.patch(&self.room);
                patch.map_or((self.catnip.x, self.catnip.y), |(x, _)| (x, self.room.floor))
            }
        })
    }
}
