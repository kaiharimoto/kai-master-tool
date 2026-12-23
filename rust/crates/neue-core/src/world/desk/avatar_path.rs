//! `core/world/desk/AvatarPath.kt`: how Ai's avatar moves on the desktop, over a clock the caller advances. A hop is an
//! arc on the family's easing; a caret is followed; a new target mid-hop leaves along the old arc's tangent.
//!
//! Parity lane: `world-path`.

use crate::ai::{double_to_long, long_to_double};
use crate::layout::narrow;
use crate::motion::{desk_lean, family_ease};

use super::geometry::{DeskPoint, at_least, at_most};

/// `AvatarPath.FOLLOW_HALF_LIFE_MS`.
pub const FOLLOW_HALF_LIFE_MS: f32 = 60.0;
/// `AvatarPath.SKIP_MS`.
pub const SKIP_MS: i64 = 120;
/// `AvatarPath.MAX_LEAN`, degrees.
pub const MAX_LEAN: f64 = 12.0;
/// `AvatarPath.MIN_MS`.
pub const MIN_MS: i64 = 280;
/// `AvatarPath.MAX_MS`.
pub const MAX_MS: i64 = 680;
/// `AvatarPath.MIN_LIFT`.
pub const MIN_LIFT: f64 = 12.0;
/// `AvatarPath.MAX_LIFT`.
pub const MAX_LIFT: f64 = 64.0;
/// `AvatarPath.SETTLED`: closer than this is there.
pub const SETTLED: f64 = 0.25;
/// `AvatarPath.FRAME_SLACK`: one more frame after a hop's end.
const FRAME_SLACK: i64 = 17;

/// `duration(distance)`: a hop's time, ms.
#[must_use]
pub fn duration(distance: f64) -> i64 {
    double_to_long(at_most(at_least(240.0 + 0.45 * distance, long_to_double(MIN_MS)), long_to_double(MAX_MS)))
}

/// `lift(distance)`: how high the arc's middle is lifted.
#[must_use]
pub fn lift(distance: f64) -> f64 {
    at_most(at_least(0.18 * distance, MIN_LIFT), MAX_LIFT)
}

/// `AvatarPath`.
#[derive(Debug, Clone)]
pub struct AvatarPath {
    /// `reduced`: no hop, a fade out and in.
    pub reduced: bool,
    from: DeskPoint,
    ctrl: DeskPoint,
    to: DeskPoint,
    start_ms: i64,
    duration_ms: i64,
    hopping: bool,
    follow_target: Option<DeskPoint>,
    last_step: Option<i64>,
    last_direction: DeskPoint,
    position: DeskPoint,
    landed_at: Option<i64>,
}

impl AvatarPath {
    /// `AvatarPath(start, reduced)`.
    #[must_use]
    pub fn new(start: DeskPoint, reduced: bool) -> Self {
        Self {
            reduced,
            from: start,
            ctrl: start,
            to: start,
            start_ms: 0,
            duration_ms: 0,
            hopping: false,
            follow_target: None,
            last_step: None,
            last_direction: DeskPoint::ZERO,
            position: start,
            landed_at: None,
        }
    }

    /// `position`: where the avatar is, as of the last step.
    #[must_use]
    pub fn position(&self) -> DeskPoint {
        self.position
    }

    /// `target`: the hop's end, or the point it follows.
    #[must_use]
    pub fn target(&self) -> DeskPoint {
        self.follow_target.unwrap_or(self.to)
    }

    /// `landedAt`: when the last hop ended; none while one is under way.
    #[must_use]
    pub fn landed_at(&self) -> Option<i64> {
        self.landed_at
    }

    /// `hopTo(point, now, durationOverride)`.
    pub fn hop_to(&mut self, point: DeskPoint, now: i64, duration_override: Option<i64>) {
        let here = self.step(now);
        self.follow_target = None;
        let d = here.distance_to(point);
        let heading = if self.hopping { self.direction(now) } else { DeskPoint::ZERO };
        self.from = here;
        self.to = point;
        self.ctrl = if heading.length() > 1e-9 {
            // Leave along the old tangent: the new arc's first direction is the old arc's last.
            here.plus(heading.times(d * 0.5))
        } else {
            let mid = here.plus(point).times(0.5);
            DeskPoint::new(mid.x, mid.y - 2.0 * lift(d))
        };
        self.start_ms = now;
        self.duration_ms = duration_override.unwrap_or_else(|| duration(d));
        self.hopping = d > SETTLED;
        self.landed_at = if self.hopping { None } else { Some(now) };
        if !self.hopping {
            self.position = point;
        }
    }

    fn end_ms(&self) -> i64 {
        self.start_ms.wrapping_add(self.duration_ms)
    }

    /// `follow(point, now)`: rides a point that moves.
    pub fn follow(&mut self, point: DeskPoint, now: i64) {
        if self.hopping && now < self.end_ms() {
            // Still arriving: the hop's end moves with the point.
            self.to = point;
            return;
        }
        self.hopping = false;
        self.follow_target = Some(point);
        self.step(now);
    }

    /// `skip(now)`: the hop under way ends within [`SKIP_MS`].
    pub fn skip(&mut self, now: i64) {
        if self.hopping && now.wrapping_add(SKIP_MS) < self.end_ms() {
            self.hop_to(self.to, now, Some(SKIP_MS));
        }
    }

    /// `step(now)`: advances to `now` and answers where it is.
    pub fn step(&mut self, now: i64) -> DeskPoint {
        let dt = self.last_step.map_or(0, |last| now.wrapping_sub(last).max(0));
        self.last_step = Some(self.last_step.map_or(now, |last| last.max(now)));
        if self.hopping {
            let next = if !self.reduced {
                self.at(self.eased(now))
            } else if self.progress(now) < 0.5 {
                self.from
            } else {
                self.to
            };
            self.go(next);
            if now >= self.end_ms() {
                self.hopping = false;
                self.position = self.to;
                self.landed_at = Some(self.end_ms());
            }
        } else if let Some(f) = self.follow_target.filter(|_| dt > 0) {
            let s = narrow(long_to_double(dt)) / 1000.0;
            let h = FOLLOW_HALF_LIFE_MS / 1000.0;
            let toward = |a: f64, b: f64| f64::from(desk_lean::approach(narrow(a), narrow(b), s, h));
            let next = DeskPoint::new(toward(self.position.x, f.x), toward(self.position.y, f.y));
            self.go(if next.distance_to(f) < SETTLED { f } else { next });
        }
        self.position
    }

    fn go(&mut self, next: DeskPoint) {
        if next.distance_to(self.position) > 1e-9 {
            self.last_direction = next.minus(self.position);
        }
        self.position = next;
    }

    /// `wantsFrames(now)`: true while a hop or a follow is unsettled.
    #[must_use]
    pub fn wants_frames(&self, now: i64) -> bool {
        (self.hopping && now < self.end_ms().wrapping_add(FRAME_SLACK))
            || self.follow_target.is_some_and(|f| f.distance_to(self.position) >= SETTLED)
    }

    /// `progress(now)`: the hop's progress in time, 0 to 1.
    #[must_use]
    pub fn progress(&self, now: i64) -> f64 {
        if !self.hopping || self.duration_ms <= 0 {
            return 1.0;
        }
        (long_to_double(now.wrapping_sub(self.start_ms)) / long_to_double(self.duration_ms)).clamp(0.0, 1.0)
    }

    /// `alpha(now)`: 1, but mid-fade under reduced motion.
    #[must_use]
    pub fn alpha(&self, now: i64) -> f32 {
        if !self.reduced || !self.hopping {
            return 1.0;
        }
        narrow((self.progress(now) - 0.5).abs() * 2.0).clamp(0.0, 1.0)
    }

    /// `lean(now)`: the head's lean into its travel, degrees.
    #[must_use]
    pub fn lean(&self, now: i64) -> f32 {
        if !self.hopping || self.reduced {
            return 0.0;
        }
        let d = self.direction(now);
        let p = f64::from(self.eased(now));
        narrow(MAX_LEAN * d.x * 4.0 * p * (1.0 - p))
    }

    /// `direction(now)`: the unit direction of travel, nought at rest.
    #[must_use]
    pub fn direction(&self, now: i64) -> DeskPoint {
        let v = if self.hopping {
            let e = f64::from(self.eased(now));
            let out = self.ctrl.minus(self.from).times(2.0 * (1.0 - e));
            out.plus(self.to.minus(self.ctrl).times(2.0 * e))
        } else {
            self.last_direction
        };
        let l = v.length();
        // Kotlin turns the two about: at rest past 1e-9, on a hop not under it.
        let still = if self.hopping { l < 1e-9 } else { l <= 1e-9 };
        if still { DeskPoint::ZERO } else { v.times(1.0 / l) }
    }

    fn eased(&self, now: i64) -> f32 {
        family_ease::ease(narrow(self.progress(now)))
    }

    /// The arc at eased progress `e`.
    fn at(&self, e: f32) -> DeskPoint {
        let t = f64::from(e);
        let u = 1.0 - t;
        self.from.times(u * u).plus(self.ctrl.times(2.0 * u * t)).plus(self.to.times(t * t))
    }
}
