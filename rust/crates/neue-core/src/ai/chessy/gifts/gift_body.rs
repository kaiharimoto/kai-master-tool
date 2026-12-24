//! `core/ai/chessy/gifts/GiftBody.kt`: a gift as a body in her room: thrown, it flies and tumbles, bounces, slides to a stop
//! and settles into the way it rests facing the person; held, it hangs from the hand. And the chest at the end of the room.
//!
//! Parity lane: `chessy-room`.

use std::f64::consts::PI;

use super::gift_catalog::{GiftItem, GiftKind};
use super::gift_meshes::{GiftModel, Solid, model};
use crate::ai::chessy::toys::pet_toys::{GRAVITY, PetRoom, THROW_CAP, ToyEvent, ToyHit, capped};
use crate::duel::dice::math::{Quat, V3};
use crate::kotlin::floats::{coerce, coerce64, exp, max, min, narrow};
use crate::kotlin::random::Random;

/// `GiftBody`: its solid, `size` pixels across, where it is and how it turns. No `item` is the box she makes, or its lid.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct GiftBody {
    pub item: Option<GiftItem>,
    pub solid: Solid,
    pub size: f32,
    pub rest: Quat,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub q: Quat,
    pub w: V3,
    pub held: bool,
    age: f32,
    hand_x: Option<f32>,
    hand_vx: f32,
    sway: f64,
    cool: f32,
}

/// The greatest of some numbers.
fn most(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::NEG_INFINITY, f64::max)
}

impl GiftBody {
    /// `GiftBody(item, model, size, rest)`.
    #[must_use]
    pub fn new(item: Option<GiftItem>, solid: Solid, size: f32, rest: Quat) -> Self {
        Self {
            item,
            solid,
            size,
            rest,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            q: rest,
            w: V3::ZERO,
            held: false,
            age: 0.0,
            hand_x: None,
            hand_vx: 0.0,
            sway: 0.0,
            cool: 0.0,
        }
    }

    /// `model`.
    #[must_use]
    pub fn model(&self) -> &'static GiftModel {
        model(self.solid)
    }

    /// `age`: seconds since it came into the room.
    #[must_use]
    pub fn age(&self) -> f32 {
        self.age
    }

    /// `place`.
    pub fn place(&mut self, px: f32, py: f32) {
        self.x = px;
        self.y = py;
        self.vx = 0.0;
        self.vy = 0.0;
        self.w = V3::ZERO;
    }

    fn corners(&self) -> impl Iterator<Item = V3> + '_ {
        self.model().corners().iter().map(|c| self.q.rotate(*c))
    }

    /// `lowest`: how far below its middle its lowest turned corner reaches, pixels.
    #[must_use]
    pub fn lowest(&self) -> f32 {
        narrow(most(self.corners().map(|c| c.y))) * self.size
    }

    /// `highest`: how far above its middle its highest turned corner reaches, pixels (negative: above).
    #[must_use]
    pub fn highest(&self) -> f32 {
        narrow(-most(self.corners().map(|c| -c.y))) * self.size
    }

    /// `halfWidth`: half its width as turned now, pixels.
    #[must_use]
    pub fn half_width(&self) -> f32 {
        narrow(most(self.corners().map(|c| c.x.abs()))) * self.size
    }

    /// `hit`: whether a press at (`px`, `py`) lands on it: inside its turned box, a little generous.
    #[must_use]
    pub fn hit(&self, px: f32, py: f32) -> bool {
        let slack = self.size * 0.08;
        (px - self.x).abs() < self.half_width() + slack
            && py > self.y + self.highest() - slack
            && py < self.y + self.lowest() + slack
    }

    /// `moving`.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.held || self.vx.abs() > 2.0 || self.vy.abs() > 2.0 || self.w.length() > 0.03 || self.age < SETTLE
    }

    /// `onFloor`.
    #[must_use]
    pub fn on_floor(&self, room: &PetRoom) -> bool {
        self.y + self.lowest() >= room.floor - 1.0 * room.unit
    }

    /// `release`: thrown from the hand at (`tvx`, `tvy`) pixels a second, given a tumble to match.
    pub fn release(&mut self, tvx: f32, tvy: f32, room: &PetRoom, random: &mut Random) {
        self.held = false;
        self.hand_x = None;
        (self.vx, self.vy, _) = capped(tvx, tvy, THROW_CAP * room.unit);
        let r = f64::from(self.size) * 0.5;
        let (vx, vy) = (f64::from(self.vx), f64::from(self.vy));
        let x = vy / r * 0.5 + random.next_double_range(-1.5, 1.5);
        let y = -vx / r * 0.4 + random.next_double_range(-1.5, 1.5);
        self.w = V3::of(x, y, vx / r * 0.6);
    }

    pub(crate) fn step(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let dt64 = f64::from(dt);
        self.age += dt;
        self.cool = max(0.0, self.cool - dt);
        self.sway += dt64;
        if self.held {
            return self.hang(dt, u);
        }
        self.vy += GRAVITY * u * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.bound(room, events);
        if self.on_floor(room) && self.vy.abs() < 1.0 {
            self.vx *= exp(-5.0 * dt);
            if self.vx.abs() < 2.0 * u {
                self.vx = 0.0;
            }
            self.w = self.w.times((-7.0 * dt64).exp());
            // settling into the way it rests, with a breath of sway
            let s = (self.sway * 1.3).sin() * 0.03;
            let target = Quat::of((s / 2.0).cos(), 0.0, (s / 2.0).sin(), 0.0).times(self.rest);
            self.q = Quat::nlerp(self.q, target, 1.0 - (-dt64 * 4.0).exp());
        } else {
            self.w = self.w.times((-0.4 * dt64).exp());
        }
        self.q = self.q.integrate(self.w, dt64);
        // turning can swing a corner below the floor: it stands back on it
        let after = self.lowest();
        if self.y + after > room.floor {
            self.y = room.floor - after;
        }
    }

    /// Hanging from the hand: it swings toward the way the hand goes, and comes back to rest facing you.
    fn hang(&mut self, dt: f32, u: f32) {
        if let Some(hand_x) = self.hand_x
            && dt > 0.0
        {
            self.hand_vx += ((self.x - hand_x) / dt - self.hand_vx) * min(1.0, dt * 12.0);
        }
        self.hand_x = Some(self.x);
        let lean = coerce64(f64::from(self.hand_vx / u) * 0.0006, -0.6, 0.6);
        let target = Quat::of((lean / 2.0).cos(), 0.0, 0.0, (lean / 2.0).sin()).times(self.rest);
        self.q = Quat::nlerp(self.q, target, 1.0 - (-f64::from(dt) * 10.0).exp());
        self.w = V3::ZERO;
    }

    /// The walls, the ceiling and the floor.
    fn bound(&mut self, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let hw = self.half_width();
        if self.x < room.left + hw {
            self.x = room.left + hw;
            if self.vx < 0.0 {
                self.bounced(-self.vx, u, events);
                self.vx = -self.vx * 0.45;
            }
        }
        if self.x > room.right - hw {
            self.x = room.right - hw;
            if self.vx > 0.0 {
                self.bounced(self.vx, u, events);
                self.vx = -self.vx * 0.45;
            }
        }
        let top = self.highest();
        if self.y + top < room.top {
            self.y = room.top - top;
            if self.vy < 0.0 {
                self.vy = -self.vy * 0.4;
            }
        }
        let low = self.lowest();
        if self.y + low <= room.floor {
            return;
        }
        self.y = room.floor - low;
        if self.vy > 0.0 {
            self.bounced(self.vy, u, events);
            if self.vy > 160.0 * u {
                self.vy = -self.vy * 0.32;
                let spun = f64::from(self.vx) / (f64::from(self.size) * 0.5) * 0.3;
                self.w = V3::of(self.w.x * 0.6, self.w.y * 0.6, self.w.z * 0.6 + spun);
            } else {
                self.vy = 0.0;
            }
        }
    }

    fn bounced(&mut self, speed: f32, u: f32, events: &mut Vec<ToyEvent>) {
        if speed < 200.0 * u || self.cool > 0.0 {
            return;
        }
        self.cool = 0.08;
        let hard = coerce(speed / (2200.0 * u), 0.1, 0.8);
        events.push(ToyEvent::new(None, ToyHit::Bounce, self.x, self.y, hard));
    }
}

/// A just-made thing counts as moving this long, so the room's clock runs while it lands.
pub const SETTLE: f32 = 1.5;

/// `pose`: how a gift rests: rolled by `roll`, turned about its own upright by `yaw`, then leaned by `degrees` about the
/// screen's x axis (negative: its top toward you). Turned first and leaned after, so a box keeps its uprights upright.
#[must_use]
pub fn pose(degrees: f64, yaw: f64, roll: f64) -> Quat {
    let half = |d: f64| d * PI / 180.0 / 2.0;
    let (a, b, c) = (half(degrees), half(yaw), half(roll));
    Quat::of(a.cos(), a.sin(), 0.0, 0.0).times(Quat::of(b.cos(), 0.0, b.sin(), 0.0)).times(Quat::of(
        c.cos(),
        0.0,
        0.0,
        c.sin(),
    ))
}

/// `restOf`: how each kind of gift rests facing the person.
#[must_use]
pub fn rest_of(kind: GiftKind) -> Quat {
    match kind {
        GiftKind::Card => pose(12.0, 14.0, 0.0),
        GiftKind::Photo => pose(12.0, -12.0, 3.0),
        GiftKind::Note => pose(6.0, 18.0, 0.0),
        GiftKind::Heart => pose(0.0, 0.0, 0.0),
        GiftKind::Cupcake => pose(-20.0, 10.0, 0.0),
    }
}

/// `BOX_REST`: how the box she makes rests: tipped to show its lid, turned to show two sides.
#[must_use]
pub fn box_rest() -> Quat {
    pose(-16.0, 32.0, 0.0)
}

/// `CHEST_REST`: how the chest stands at the end of the room.
#[must_use]
pub fn chest_rest() -> Quat {
    pose(-10.0, -28.0, 0.0)
}

/// `Chest`: where the chest stands at the end of her room (its middle `x` and its `w` and `h` in pixels, its foot on the
/// floor), and how far its top drawer is out: open while a gift is held over it, and as one goes in.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[allow(missing_docs)]
pub struct Chest {
    pub x: f32,
    pub w: f32,
    pub h: f32,
    drawer: f32,
    want: f32,
    open_for: f32,
}

impl Chest {
    /// `drawer`: how far its top drawer is out, 0 to 1.
    #[must_use]
    pub fn drawer(&self) -> f32 {
        self.drawer
    }

    /// `over`: whether (`px`, `py`) is over it.
    #[must_use]
    pub fn over(&self, px: f32, py: f32, room: &PetRoom) -> bool {
        self.w > 0.0
            && (px - self.x).abs() < self.w * 0.62
            && py > room.floor - self.h * 1.6
            && py < room.floor + self.h * 0.1
    }

    /// `took`: a gift just went in: the drawer stays out a moment.
    pub fn took(&mut self) {
        self.open_for = 0.7;
    }

    pub(crate) fn step(&mut self, dt: f32, hovering: bool) {
        self.open_for = max(0.0, self.open_for - dt);
        self.want = if hovering || self.open_for > 0.0 { 1.0 } else { 0.0 };
        self.drawer += (self.want - self.drawer) * (1.0 - exp(-dt * 9.0));
        if (self.want - self.drawer).abs() < 0.002 {
            self.drawer = self.want;
        }
    }

    /// `moving`.
    #[must_use]
    pub fn moving(&self) -> bool {
        (self.want - self.drawer).abs() > 0.0 || self.open_for > 0.0
    }
}
