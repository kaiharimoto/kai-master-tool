//! What moves on the family's one easing (`NuMotion`): never sprung, and asking for a frame only while it is on its way.

use std::cell::Cell;

thread_local! {
    /// Whether the person asked their device for no motion.
    static STILL: Cell<bool> = const { Cell::new(false) };
}

/// The device's own switch for motion (Android's *Remove animations*, which Compose's clock reads as a scale of nought): off,
/// whatever was to glide or fade is where it is going at once, and zen's deck holds still. For this thread, the window's.
pub fn stand_still(still: bool) {
    STILL.set(still);
}

/// Whether nothing is to move.
pub(crate) fn still() -> bool {
    STILL.get()
}

/// How far along something that set off at `since` and takes `over` milliseconds is at `time`: 1 and more when it is there, as
/// it is at once where nothing is to move.
pub(crate) fn gone(time: i64, since: i64, over: i64) -> f32 {
    if still() { 1.0 } else { (time - since) as f32 / over.max(1) as f32 }
}

/// `NuMotion.ease`, `CubicBezierEasing(0.2, 0, 0, 1)`: how far along something is, `x` of its time gone.
pub(crate) fn ease(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let curve = |a: f32, b: f32, t: f32| 3.0 * a * t * (1.0 - t) * (1.0 - t) + 3.0 * b * t * t * (1.0 - t) + t * t * t;
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = f32::midpoint(low, high);
        if curve(0.2, 0.0, mid) < x { low = mid } else { high = mid }
    }
    curve(0.0, 1.0, f32::midpoint(low, high))
}

/// One number gliding to another over so many milliseconds (`animateFloatAsState` with a tween).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glide {
    from: f32,
    to: f32,
    at: f32,
    over: i64,
    /// When it set off; none until the next frame says the time.
    since: Option<i64>,
}

impl Glide {
    /// Still at `at`; whatever it is sent to it reaches over `over` milliseconds.
    pub(crate) fn still(at: f32, over: i64) -> Self {
        Glide { from: at, to: at, at, over, since: None }
    }

    /// Where it is now.
    pub(crate) fn at(&self) -> f32 {
        self.at
    }

    /// Where it is going.
    pub(crate) fn to(&self) -> f32 {
        self.to
    }

    /// Whether it is on its way.
    pub(crate) fn moving(&self) -> bool {
        self.at.to_bits() != self.to.to_bits()
    }

    /// Sent to `to`, from where it is.
    pub(crate) fn aim(&mut self, to: f32) {
        if to.to_bits() != self.to.to_bits() {
            *self = Glide { from: self.at, to, at: self.at, since: None, over: self.over };
        }
    }

    /// Put at `at` at once.
    pub(crate) fn snap(&mut self, at: f32) {
        *self = Glide::still(at, self.over);
    }

    /// A frame at `time`. Whether it moved.
    pub(crate) fn step(&mut self, time: i64) -> bool {
        if !self.moving() {
            return false;
        }
        let since = *self.since.get_or_insert(time);
        let gone = gone(time, since, self.over);
        self.at = if gone >= 1.0 { self.to } else { self.from + (self.to - self.from) * ease(gone) };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Glide;

    #[test]
    fn a_glide_begins_at_its_first_frame_and_is_there_when_its_time_is_gone() {
        let mut glide = Glide::still(10.0, 200);
        assert!(!glide.moving() && !glide.step(5));
        glide.aim(110.0);
        assert!(glide.step(1_000) && (glide.at() - 10.0).abs() < 1e-6);
        assert!(glide.step(1_100) && glide.at() > 60.0 && glide.at() < 110.0);
        // Sent back half way, it goes from where it is.
        let half = glide.at();
        glide.aim(10.0);
        assert!(glide.step(1_100) && (glide.at() - half).abs() < 1e-6);
        assert!(glide.step(1_300) && !glide.moving() && (glide.at() - 10.0).abs() < 1e-6);
    }
}
