//! What a phone's sensors make of the card shown alone (R5.3, `rememberCompanionTilt` and its fallback `rememberDeviceTilt`):
//! each reading of the rotation vector, or of gravity where a phone has no such sensor, made into how the face leans, and
//! told only when it moved past a steady hand. Pure, so the host's tests hold it; the listener is the Java layer's
//! (`Tilt.java`), which listens only while such a face is on show and the activity is in front.

use neue_core::companion::tilt::{self, CompanionTilt};
use neue_core::motion::device_tilt::{Tilt, TiltFilter};
use neue_core::motion::lean_pose::LeanPose;

/// The tilt read so far: one listening of the sensors, from its start to its end.
#[derive(Debug, Default)]
pub struct Lean {
    turned: CompanionTilt,
    gravity: TiltFilter,
    last: Option<i64>,
    shown: Option<Tilt>,
}

impl Lean {
    /// The sensors listen anew: no reading before, and nothing shown.
    pub fn begin(&mut self) {
        *self = Lean::default();
    }

    /// Seconds since the last reading, none for the first (`dt`).
    fn since(&mut self, nanos: i64) -> f32 {
        let last = self.last.replace(nanos);
        last.map_or(0.0, |last| nanos.saturating_sub(last) as f32 / 1_000_000_000.0)
    }

    /// A device-to-world rotation (`SensorManager.getRotationMatrixFromVector`), the display's quarter turns and the
    /// event's time: how the face leans now, when that moved.
    pub fn rotation(&mut self, matrix: &[f32; 9], turns: i32, nanos: i64) -> Option<LeanPose> {
        let seconds = self.since(nanos);
        let next = self.turned.sample(matrix, turns, seconds);
        self.show(next)
    }

    /// Gravity in the device's axes, as [`Lean::rotation`] reads a rotation.
    pub fn gravity(&mut self, (x, y, z): (f32, f32, f32), turns: i32, nanos: i64) -> Option<LeanPose> {
        let seconds = self.since(nanos);
        let next = self.gravity.feed(x, y, z, turns, seconds);
        self.show(next)
    }

    /// The tilt shown, -1 to 1 each way: what the light on the cards goes by.
    pub fn shown(&self) -> Option<(f32, f32)> {
        self.shown.map(|tilt| (tilt.x, tilt.y))
    }

    fn show(&mut self, next: Tilt) -> Option<LeanPose> {
        tilt::moved(self.shown, next).then(|| {
            self.shown = Some(next);
            tilt::pose(next)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upright(yaw: f32) -> [f32; 9] {
        let (sin, cos) = yaw.sin_cos();
        [cos, 0.0, sin, sin, 0.0, -cos, 0.0, 1.0, 0.0]
    }

    #[test]
    fn a_turn_leans_the_face_and_a_steady_hand_asks_for_nothing() {
        let mut lean = Lean::default();
        let ms = |n: i64| n * 20_000_000;
        assert_eq!(lean.rotation(&upright(0.0), 0, ms(1)), Some(LeanPose { rotation_y: -0.0, ..LeanPose::REST }));
        for n in 2..12 {
            assert_eq!(lean.rotation(&upright(0.000_1), 0, ms(n)), None, "a tremor");
        }
        let leaned: Vec<LeanPose> = (12..24).filter_map(|n| lean.rotation(&upright(0.2), 0, ms(n))).collect();
        assert!(leaned.len() > 3 && leaned.last().expect("leaned").rotation_y < -2.0, "{leaned:?}");
        // Held there, it settles and says nothing more until the hand moves on.
        let still = (24..60).filter(|n| lean.rotation(&upright(0.2), 0, ms(*n)).is_some()).count();
        assert!(still < 20, "{still}");
        lean.begin();
        let level = lean.rotation(&upright(0.2), 0, ms(900)).expect("the first");
        assert!(level.rotation_y.abs() < 1e-6, "a new listening begins level");
    }

    #[test]
    fn gravity_answers_where_there_is_no_rotation_vector() {
        let mut lean = Lean::default();
        assert!(lean.gravity((0.0, 0.0, 9.81), 0, 0).is_some());
        let tipped = (1..12).filter_map(|n| lean.gravity((-2.0, 0.0, 9.6), 0, n * 20_000_000)).last();
        assert!(tipped.expect("tipped").rotation_y < -2.0);
    }
}
