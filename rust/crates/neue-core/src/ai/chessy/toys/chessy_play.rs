//! `core/ai/chessy/toys/ChessyPlay.kt`: Chessy in her room as a body: where she sits across the floor, how far off it she
//! is, her lean toward what she is after and her squash and stretch, all about her base. She roams, bites the yarn and the
//! feather, stalks and pounces on the mouse, rolls in catnip and rubs against a hand held still.
//!
//! Parity lane: `chessy-room`.

use super::pet_toys::{Catnip, FeatherWand, GRAVITY, PetRoom, ToyEvent, ToyHit, ToyKind, WindupMouse, Yarn, eased};
use crate::kotlin::floats::{PI, at_least, coerce, exp, hypot, max, min, sign, sin};
use crate::kotlin::random::Random;

/// `PlayState`: what she is doing in her room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    /// Sitting on the floor.
    Sit,
    /// Hopping along the floor: to a toy, or only to somewhere else.
    Walk,
    /// Crouched with her eyes on the mouse, wiggling, about to pounce.
    Stalk,
    /// In the air, jaws open, coming down on the mouse.
    Pounce,
    /// A bite: crouch, strike, chomp, recover.
    Lunge,
    /// She caught the mouse and it bounced off her: little hops, giggling.
    Amused,
    /// Catnip has her: she bounces about.
    Silly,
    /// Down in the catnip on the floor, rolling over in it and back.
    Roll,
    /// Gone to a hand held still, rubbing her cheek against it like a cat.
    Snuggle,
}

/// The toys as she is stepped with them.
pub(crate) struct Playthings<'a> {
    pub(crate) yarn: &'a mut Yarn,
    pub(crate) mouse: &'a mut WindupMouse,
    pub(crate) wand: &'a mut FeatherWand,
    pub(crate) catnip: &'a mut Catnip,
}

/// `ChessyPlay`: see the file.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ChessyPlay {
    x: f32,
    lean: f32,
    sx: f32,
    sy: f32,
    mouth_open: bool,
    spin: f32,
    sink: f32,
    state: PlayState,
    target: Option<ToyKind>,
    goal: f32,
    /// How much catnip has her, 0 to 1: set from outside each step.
    pub silly: f32,
    air: f32,
    bob: f32,
    vx: f32,
    vy: f32,
    t: f32,
    gait: f32,
    placed: bool,
    held: f32,
    cool: f32,
    wander_in: f32,
    spotted: f32,
    lean_to: f32,
    sx_to: f32,
    sy_to: f32,
    dir: f32,
    bitten: bool,
    hops_left: i32,
    roll_from: f32,
    roll_cool: f32,
    nuzzle_x: f32,
    nuzzle_side: f32,
    rubbing: bool,
}

impl Default for ChessyPlay {
    fn default() -> Self {
        Self {
            x: 0.0,
            lean: 0.0,
            sx: 1.0,
            sy: 1.0,
            mouth_open: false,
            spin: 0.0,
            sink: 0.0,
            state: PlayState::Sit,
            target: None,
            goal: 0.0,
            silly: 0.0,
            air: 0.0,
            bob: 0.0,
            vx: 0.0,
            vy: 0.0,
            t: 0.0,
            gait: 0.0,
            placed: false,
            held: 0.0,
            cool: 0.0,
            wander_in: 4.0,
            spotted: 0.0,
            lean_to: 0.0,
            sx_to: 1.0,
            sy_to: 1.0,
            dir: 1.0,
            bitten: false,
            hops_left: 0,
            roll_from: 0.0,
            roll_cool: 0.0,
            nuzzle_x: f32::NAN,
            nuzzle_side: 1.0,
            rubbing: false,
        }
    }
}

/// How far across her middle may go, either way.
fn walls(room: &PetRoom) -> (f32, f32) {
    let lo = room.left + room.half_w;
    (lo, max(lo, room.right - room.half_w))
}

/// Whether the feather hangs where she could get at it: not far across. Held high, she jumps for it.
fn feather_near(x: f32, room: &PetRoom, w: &FeatherWand) -> bool {
    (w.end().0 - x).abs() < room.reach * 6.0
}

/// How high she can jump: [`JUMP`] of her own height, and never her head through the ceiling.
fn jump_max(room: &PetRoom) -> f32 {
    at_least(min(room.head_rise * JUMP, room.floor - room.head_rise - room.head_r * 0.8 - room.top), 0.0)
}

impl ChessyPlay {
    /// `x`: where she sits across the floor.
    #[must_use]
    pub fn x(&self) -> f32 {
        self.x
    }

    /// `hop`: how far off the floor she is: a leap's height and her gait's bounce.
    #[must_use]
    pub fn hop(&self) -> f32 {
        self.air + self.bob
    }

    /// `lean`, `sx` and `sy`: her lean toward what she is after, in degrees, and her squash and stretch.
    #[must_use]
    pub fn pose(&self) -> [f32; 3] {
        [self.lean, self.sx, self.sy]
    }

    /// `mouthOpen`: while she bites.
    #[must_use]
    pub fn mouth_open(&self) -> bool {
        self.mouth_open
    }

    /// `spin` and `sink`: how far she has rolled over, degrees (0 upright), and how far down she has thrown herself, pixels.
    #[must_use]
    pub fn rolled(&self) -> (f32, f32) {
        (self.spin, self.sink)
    }

    /// `state`.
    #[must_use]
    pub fn state(&self) -> PlayState {
        self.state
    }

    /// `target`: what she is after, if anything: what she watches.
    #[must_use]
    pub fn target(&self) -> Option<ToyKind> {
        self.target
    }

    /// `goal`: where she is walking to.
    #[must_use]
    pub fn goal(&self) -> f32 {
        self.goal
    }

    /// `rubbing`: whether she has reached the hand and is rubbing against it.
    #[must_use]
    pub fn rubbing(&self) -> bool {
        self.rubbing
    }

    /// `snuggle`: a hand held still at `x` in the room: she goes to it and rubs against it, until [`ChessyPlay::unsnuggle`].
    /// Not while she is mid-leap or rolling in catnip.
    pub fn snuggle(&mut self, x: f32) {
        if matches!(self.state, PlayState::Pounce | PlayState::Roll) {
            return;
        }
        if self.state != PlayState::Snuggle {
            self.nuzzle_side = if x >= self.x { 1.0 } else { -1.0 };
            self.enter(PlayState::Snuggle);
            self.target = None;
            self.mouth_open = false;
            self.rubbing = false;
        }
        self.nuzzle_x = x;
    }

    /// `unsnuggle`: the hand moved on or let go.
    pub fn unsnuggle(&mut self) {
        self.nuzzle_x = f32::NAN;
        self.rubbing = false;
        if self.state == PlayState::Snuggle {
            self.settle();
        }
    }

    /// `moving`: whether anything of her is still moving: her loop may sleep when not.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.state != PlayState::Sit
            || self.spin.abs() > 0.2
            || self.sink > 0.2
            || self.air > 0.0
            || self.bob > 0.05
            || self.lean.abs() > 0.2
            || (self.sx - 1.0).abs() > 0.004
            || (self.sy - 1.0).abs() > 0.004
            || self.vx.abs() > 1.0
    }

    /// `touched`: a hand is on her: she holds still for a moment.
    pub fn touched(&mut self) {
        self.held = HOLD;
        if !matches!(self.state, PlayState::Sit | PlayState::Silly) {
            self.settle();
        }
    }

    fn enter(&mut self, state: PlayState) {
        self.state = state;
        self.t = 0.0;
    }

    fn toward(&mut self, lean: f32, sx: f32, sy: f32) {
        self.lean_to = lean;
        self.sx_to = sx;
        self.sy_to = sy;
    }

    pub(crate) fn step(
        &mut self,
        dt: f32,
        room: &mut PetRoom,
        toys: &mut Playthings<'_>,
        random: &mut Random,
        events: &mut Vec<ToyEvent>,
    ) {
        let u = room.unit;
        let (lo, hi) = walls(room);
        if !self.placed {
            self.x = (room.left + room.right) / 2.0;
            self.placed = true;
            self.wander_in = 3.0 + random.next_float() * 4.0;
        }
        self.x = coerce(self.x, lo, hi);
        self.t += dt;
        for left in [&mut self.held, &mut self.cool, &mut self.spotted, &mut self.roll_cool] {
            *left = max(0.0, *left - dt);
        }
        self.fall(dt, room, toys, random, events);
        let busy = matches!(self.state, PlayState::Silly | PlayState::Pounce | PlayState::Roll | PlayState::Snuggle);
        if self.silly > 0.0 && !busy {
            self.enter(PlayState::Silly);
            self.target = None;
            self.mouth_open = false;
        }
        match self.state {
            PlayState::Sit => {
                self.toward(0.0, 1.0, 1.0);
                self.bob *= exp(-dt * 12.0);
                if self.held <= 0.0 {
                    self.choose(dt, room, toys, random, events);
                }
            }
            PlayState::Walk => self.walk(dt, room, toys, events),
            PlayState::Stalk => self.stalk(room, toys.mouse, events),
            PlayState::Pounce => {
                self.toward(sign(self.vx) * 14.0, 0.94, 1.08);
                self.x = coerce(self.x + self.vx * dt, lo, hi);
            }
            PlayState::Lunge => self.lunge(dt, room, toys, random, events),
            PlayState::Roll => self.roll(dt, room, toys.catnip, random),
            PlayState::Snuggle => self.nuzzle(dt, room, events),
            PlayState::Amused => {
                // giggling: a few little hops, a wiggle
                self.toward(sin(self.t * 13.0) * 9.0, 1.0, 1.0);
                if self.air == 0.0 && self.hops_left > 0 && self.t > 0.12 {
                    self.vy = 380.0 * u;
                    self.air = 0.01;
                    self.hops_left -= 1;
                    self.t = 0.0;
                }
                if self.hops_left == 0 && self.air == 0.0 && self.t > 0.5 {
                    self.settle();
                }
            }
            PlayState::Silly => {
                // catnip: she bounces about, swaying, now this way, now that
                self.mouth_open = false;
                self.lean_to = sin(self.t * 3.1) * 14.0;
                if self.air == 0.0 && random.next_float() < dt * 1.6 {
                    self.vy = (260.0 + random.next_float() * 260.0) * u;
                    self.air = 0.01;
                    self.vx = (random.next_float() - 0.5) * 260.0 * u;
                }
                if self.air == 0.0 {
                    self.vx *= exp(-6.0 * dt);
                }
                self.x = coerce(self.x + self.vx * dt, lo, hi);
                if self.silly <= 0.0 {
                    self.settle();
                }
            }
        }
        self.ease(dt);
        room.her_x = self.x;
        room.her_hop = self.hop();
    }

    /// The air: a hop is up, and falls.
    fn fall(
        &mut self,
        dt: f32,
        room: &PetRoom,
        toys: &mut Playthings<'_>,
        random: &mut Random,
        events: &mut Vec<ToyEvent>,
    ) {
        if self.air <= 0.0 && self.vy <= 0.0 {
            return;
        }
        let u = room.unit;
        self.vy -= GRAVITY * u * dt;
        self.air += self.vy * dt;
        if self.air > 0.0 {
            return;
        }
        let hard = -self.vy;
        self.air = 0.0;
        self.vy = 0.0;
        if hard > 300.0 * u {
            // a landing squashes her, and is heard
            self.sx = 1.12;
            self.sy = 0.86;
            let strength = coerce(hard / (1400.0 * u), 0.1, 1.0);
            events.push(ToyEvent::new(None, ToyHit::Land, self.x, room.floor, strength));
        }
        if self.state == PlayState::Pounce {
            self.land(room, toys.mouse, random, events);
        }
    }

    /// Out of a roll she comes upright the short way round, and up off the floor; her pose eases toward what the moment
    /// asks.
    fn ease(&mut self, dt: f32) {
        if self.state != PlayState::Roll {
            let upright: f32 = if self.spin > 180.0 {
                360.0
            } else if self.spin < -180.0 {
                -360.0
            } else {
                0.0
            };
            self.spin += (upright - self.spin) * (1.0 - exp(-dt * 9.0));
            if (self.spin - upright).abs() < 0.2 {
                self.spin = 0.0;
            }
            self.sink *= exp(-dt * 9.0);
        }
        self.lean += (self.lean_to - self.lean) * (1.0 - exp(-dt * 14.0));
        self.sx += (self.sx_to - self.sx) * (1.0 - exp(-dt * 10.0));
        self.sy += (self.sy_to - self.sy) * (1.0 - exp(-dt * 10.0));
    }

    /// What to go after, if anything, else now and then somewhere else to sit.
    fn choose(
        &mut self,
        dt: f32,
        room: &PetRoom,
        toys: &Playthings<'_>,
        random: &mut Random,
        events: &mut Vec<ToyEvent>,
    ) {
        if self.cool > 0.0 {
            return;
        }
        let u = room.unit;
        let (m, y, w) = (&toys.mouse, &toys.yarn, &toys.wand);
        if m.out && !m.held && m.wound > 0.0 {
            if self.spotted <= 0.0 {
                events.push(ToyEvent::new(ToyKind::Mouse, ToyHit::Near, m.x, m.y, 1.0));
            }
            self.spotted = 8.0;
            self.go(ToyKind::Mouse, m.x);
            return;
        }
        // catnip on the floor: she has to roll in it
        let patch = toys.catnip.patch(room).filter(|(_, n)| self.roll_cool <= 0.0 && *n >= ROLL_MIN);
        if let Some((at, _)) = patch {
            self.go(ToyKind::Catnip, at);
        } else if w.held && feather_near(self.x, room, w) {
            self.go(ToyKind::Feather, w.end().0);
        } else if y.out && y.on_floor(room) && y.vx.abs() < 520.0 * u && (y.x - self.x).abs() < room.reach * 7.0 {
            self.go(ToyKind::Yarn, y.x);
        } else {
            self.wander_in -= dt;
            if self.wander_in <= 0.0 {
                self.wander_in = 5.0 + random.next_float() * 7.0;
                let (lo, hi) = walls(room);
                if hi - lo > room.reach {
                    self.target = None;
                    self.goal = lo + random.next_float() * (hi - lo);
                    self.enter(PlayState::Walk);
                }
            }
        }
    }

    fn go(&mut self, kind: ToyKind, at: f32) {
        self.target = Some(kind);
        self.goal = at;
        self.enter(PlayState::Walk);
    }

    fn walk(&mut self, dt: f32, room: &PetRoom, toys: &Playthings<'_>, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let (m, y, w) = (&toys.mouse, &toys.yarn, &toys.wand);
        // keep after a toy that moves; let it go when it is gone
        let after = match self.target {
            Some(ToyKind::Mouse) => (m.out && !m.held && m.wound > 0.0).then_some(m.x),
            Some(ToyKind::Yarn) => (y.out && !y.held && y.on_floor(room)).then_some(y.x),
            Some(ToyKind::Feather) => (w.held && feather_near(self.x, room, w)).then(|| w.end().0),
            Some(ToyKind::Catnip) => toys.catnip.patch(room).map(|(at, _)| at),
            None => Some(self.goal),
        };
        let Some(goal) = after else { return self.settle() };
        self.goal = goal;
        let (lo, hi) = walls(room);
        let dx = coerce(goal, lo, hi) - self.x;
        if dx != 0.0 {
            self.dir = sign(dx);
        }
        let near = (goal - self.x).abs();
        // close enough: a bite, a pounce, or only sitting down where she meant to be
        match self.target {
            Some(ToyKind::Mouse) => {
                if near < room.reach * 2.6 && self.cool <= 0.0 {
                    self.enter(PlayState::Stalk);
                    return;
                }
            }
            Some(ToyKind::Yarn | ToyKind::Feather) => {
                if near < room.reach && self.cool <= 0.0 {
                    return self.start_lunge();
                }
            }
            Some(ToyKind::Catnip) => {
                if near < room.reach * 0.8 || dx.abs() < 2.0 * u {
                    return self.start_roll(room, events);
                }
            }
            None => {
                if dx.abs() < 4.0 * u {
                    return self.settle();
                }
            }
        }
        // where she cannot go nearer (a wall), she bites from where she is
        let bites = matches!(self.target, Some(ToyKind::Yarn | ToyKind::Feather));
        if bites && dx.abs() < 2.0 * u && near < room.reach * 2.2 {
            return self.start_lunge();
        }
        let speed: f32 = match self.target {
            Some(ToyKind::Mouse) => 430.0,
            None => 170.0,
            _ => 300.0,
        };
        self.stride(dx, speed * u * dt, u);
        if dx.abs() < u && self.target.is_none() {
            self.settle();
        }
    }

    /// A hopping gait: a little bounce a stride, a lean the way she goes.
    fn stride(&mut self, dx: f32, most: f32, u: f32) {
        let step = min(dx.abs(), most) * self.dir;
        self.x += step;
        self.gait += step.abs() / (26.0 * u);
        self.bob = if self.air == 0.0 { sin(self.gait * PI).abs() * 9.0 * u } else { 0.0 };
        self.toward(self.dir * 7.0, 1.0, 1.0);
    }

    /// Crouched, her rump wiggling, eyes on it; then she leaps where it will be.
    fn stalk(&mut self, room: &PetRoom, m: &WindupMouse, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        self.toward(self.dir * 4.0 + sin(self.t * 26.0) * 3.0, 1.08, 0.9);
        self.vx = 0.0;
        if !m.out || m.held {
            self.settle();
        } else if self.t > STALK_FOR {
            let (lo, hi) = walls(room);
            let flight = 2.0 * POUNCE_UP * u / (GRAVITY * u);
            let lands = coerce(m.x + m.vx * flight, lo, hi);
            self.vx = (lands - self.x) / flight;
            self.vy = POUNCE_UP * u;
            self.air = 0.01;
            self.bob = 0.0;
            self.mouth_open = true;
            self.sx = 0.92;
            self.sy = 1.12;
            self.enter(PlayState::Pounce);
            events.push(ToyEvent::new(None, ToyHit::Pounce, self.x, room.floor, 1.0));
        }
    }

    fn start_roll(&mut self, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        self.enter(PlayState::Roll);
        self.bob = 0.0;
        self.roll_from = self.x;
        self.mouth_open = false;
        events.push(ToyEvent::new(ToyKind::Catnip, ToyHit::Roll, self.x, room.floor, 1.0));
    }

    /// Rolling in the catnip: down onto the floor, over the way she faces and back, squirming, kicking flakes up as she
    /// goes; then up again.
    fn roll(&mut self, dt: f32, room: &PetRoom, catnip: &mut Catnip, random: &mut Random) {
        let t = self.t;
        let u = coerce(t / ROLL_FOR, 0.0, 1.0);
        let over = if u < 0.5 { eased(u / 0.5) } else { 1.0 - eased((u - 0.5) / 0.5) };
        let before = self.x;
        self.spin = self.dir * 360.0 * over + sin(t * 11.0) * 7.0 * (1.0 - (2.0 * u - 1.0).abs());
        self.sink = room.head_r * 0.3 * eased(t / 0.2) * (1.0 - eased((t - ROLL_FOR + 0.25) / 0.25));
        let (lo, hi) = walls(room);
        // a ball's roll: as far across as her turn would carry her
        self.x = coerce(self.roll_from + self.dir * over * 2.0 * PI * room.head_r * 0.32, lo, hi);
        self.toward(0.0, 1.06, 0.92);
        catnip.flakes.kick(self.x, room.half_w * 0.7, (self.x - before) / max(dt, 1e-4), room, random);
        if t >= ROLL_FOR {
            self.spin = 0.0;
            self.roll_cool = ROLL_AGAIN;
            self.settle();
        }
    }

    /// To the hand, then her cheek against it: rubbing to and fro, leaning into it, a little squashed with pleasure.
    fn nuzzle(&mut self, dt: f32, room: &PetRoom, events: &mut Vec<ToyEvent>) {
        if self.nuzzle_x.is_nan() {
            return self.settle();
        }
        let u = room.unit;
        let (lo, hi) = walls(room);
        // she stands with her cheek at the hand: half her width off it, on the side she came from
        let spot = coerce(self.nuzzle_x - self.nuzzle_side * room.half_w * 0.55, lo, hi);
        let dx = spot - self.x;
        if !self.rubbing && dx.abs() > 8.0 * u {
            self.dir = sign(dx);
            return self.stride(dx, 300.0 * u * dt, u);
        }
        if !self.rubbing {
            self.rubbing = true;
            self.t = 0.0;
            events.push(ToyEvent::new(None, ToyHit::Snuggle, self.nuzzle_x, room.head_y(), 1.0));
        }
        self.bob *= exp(-dt * 12.0);
        // rubbing: her head to and fro against the hand, leaning into it
        let rub = sin(self.t * 8.5);
        self.toward(self.nuzzle_side * (11.0 + rub * 9.0), 1.03 + rub * 0.02, 0.97 - rub * 0.02);
        self.x += (spot + sin(self.t * 4.25) * room.reach * 0.12 - self.x) * min(1.0, dt * 6.0);
    }

    fn start_lunge(&mut self) {
        self.enter(PlayState::Lunge);
        self.bitten = false;
        self.bob = 0.0;
    }

    /// A bite: crouch, strike with her jaws open, chomp on whatever is there, recover.
    fn lunge(
        &mut self,
        dt: f32,
        room: &PetRoom,
        toys: &mut Playthings<'_>,
        random: &mut Random,
        events: &mut Vec<ToyEvent>,
    ) {
        let u = room.unit;
        let feather = self.target == Some(ToyKind::Feather);
        let (end_x, end_y) = toys.wand.end();
        let at = match self.target {
            Some(ToyKind::Feather) => end_x,
            Some(ToyKind::Yarn) => toys.yarn.x,
            _ => self.x,
        };
        if at != self.x {
            self.dir = sign(at - self.x);
        }
        if self.t < CROUCH {
            self.toward(-self.dir * 5.0, 1.1, 0.86);
        } else if self.t < CROUCH + STRIKE {
            self.toward(self.dir * 20.0, 0.95, 1.08);
            self.mouth_open = true;
            // she lunges a little toward it, and jumps for a feather above her
            let (lo, hi) = walls(room);
            self.x = coerce(self.x + coerce(at - self.x, -room.reach, room.reach) * min(1.0, dt * 9.0), lo, hi);
            // held high, she leaps for it, as high as it hangs, up to the most she can jump, and bites at the top
            let sitting = room.floor - room.mouth_rise;
            if feather && self.air == 0.0 && self.vy == 0.0 && end_y < sitting - room.reach * 0.3 {
                let up = min(sitting - end_y, jump_max(room));
                if up > 0.0 {
                    self.vy = (2.0 * GRAVITY * u * up).sqrt();
                    self.air = 0.01;
                    events.push(ToyEvent::new(None, ToyHit::Pounce, self.x, room.floor, 1.0));
                }
            }
        } else if !self.bitten && feather && self.air > 0.0 && self.vy > 0.0 {
            // still rising toward the feather: jaws open, stretched up, the bite waits for the top of the leap
            self.toward(self.dir * 10.0, 0.9, 1.14);
            self.mouth_open = true;
        } else if !self.bitten {
            self.bitten = true;
            self.mouth_open = false;
            self.sx = 1.08;
            self.sy = 0.9;
            self.bite(room, toys, random, events);
        } else if self.t < CROUCH + STRIKE + RECOVER || self.air > 0.0 {
            self.toward(0.0, 1.0, 1.0);
        } else {
            self.cool = if feather { 0.35 } else { 0.7 };
            self.settle();
        }
    }

    fn bite(&self, room: &PetRoom, toys: &mut Playthings<'_>, random: &mut Random, events: &mut Vec<ToyEvent>) {
        let u = room.unit;
        let missed = |kind: ToyKind| ToyEvent::new(kind, ToyHit::Missed, self.x, room.mouth_y(), 1.0);
        let (y, w) = (&mut *toys.yarn, &mut *toys.wand);
        match self.target {
            Some(ToyKind::Yarn) => {
                let there =
                    (y.x - self.x).abs() < room.reach * 1.5 && y.y > room.floor - room.mouth_rise - y.radius * 2.0;
                if !(y.out && !y.held && there) {
                    events.push(missed(ToyKind::Yarn));
                    return;
                }
                let away = if (y.x - self.x).abs() < 2.0 * u {
                    if random.next_boolean() { 1.0 } else { -1.0 }
                } else {
                    sign(y.x - self.x)
                };
                let vx = away * (620.0 + random.next_float() * 420.0) * u;
                let vy = -(420.0 + random.next_float() * 420.0) * u;
                y.kick(vx, vy, random);
                events.push(ToyEvent::new(ToyKind::Yarn, ToyHit::Bit, y.x, y.y, 1.0));
            }
            Some(ToyKind::Feather) => {
                let (end_x, end_y) = w.end();
                let there = hypot(end_x - room.middle(), end_y - room.mouth_y()) < room.reach * 1.9;
                if !(w.held && there && random.next_float() < 0.65) {
                    events.push(missed(ToyKind::Feather));
                    return;
                }
                let vx = sign(end_x - self.x + 0.01) * (700.0 + random.next_float() * 500.0) * u;
                let vy = -(500.0 + random.next_float() * 400.0) * u;
                w.knock(vx, vy);
                events.push(ToyEvent::new(ToyKind::Feather, ToyHit::Bit, end_x, end_y, 1.0));
            }
            _ => {}
        }
    }

    /// Down from a pounce: on the mouse (now and then a catch, and it bounces off her) or beside it.
    fn land(&mut self, room: &PetRoom, m: &mut WindupMouse, random: &mut Random, events: &mut Vec<ToyEvent>) {
        self.mouth_open = false;
        self.vx = 0.0;
        let on = m.out && !m.held && (m.x - self.x).abs() < room.reach * 1.1 && m.y > room.floor - m.height() * 1.5;
        if on && random.next_float() < CATCH {
            m.bounce(room, random);
            events.push(ToyEvent::new(ToyKind::Mouse, ToyHit::Caught, m.x, m.y, 1.0));
            self.enter(PlayState::Amused);
            self.hops_left = 3;
            self.cool = 1.5;
        } else {
            events.push(ToyEvent::new(ToyKind::Mouse, ToyHit::Missed, self.x, room.floor, 1.0));
            self.cool = 1.1;
            self.settle();
        }
    }

    fn settle(&mut self) {
        self.enter(PlayState::Sit);
        self.target = None;
        self.mouth_open = false;
        if self.air == 0.0 {
            self.vx = 0.0;
        }
        self.bob = 0.0;
    }
}

/// How long a hand on her holds her still, seconds.
pub const HOLD: f32 = 1.4;
/// Seconds she stalks before she leaps.
pub const STALK_FOR: f32 = 0.5;
/// How fast she leaps, in dp a second.
pub const POUNCE_UP: f32 = 640.0;
/// Seconds of a bite's crouch.
pub const CROUCH: f32 = 0.14;
/// Of its strike.
pub const STRIKE: f32 = 0.16;
/// Of its recovery.
pub const RECOVER: f32 = 0.3;
/// The highest she jumps for the feather, in her own heights.
pub const JUMP: f32 = 1.5;
/// Flakes lying together that she will roll in.
pub const ROLL_MIN: i32 = 12;
/// How long a roll takes, seconds.
pub const ROLL_FOR: f32 = 2.6;
/// How soon she rolls again.
pub const ROLL_AGAIN: f32 = 5.0;
/// How often a pounce on the mouse catches it.
pub const CATCH: f32 = 0.45;
