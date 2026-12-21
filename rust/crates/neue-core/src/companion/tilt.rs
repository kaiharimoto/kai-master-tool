//! `TiltCompanion.kt` and `CompanionCardsFace.kt`'s `companionPose`: how a card's face turns with the phone in the hand.

use crate::motion::device_tilt::{Tilt, TiltFilter};
use crate::motion::lean_pose::LeanPose;

/// The most a tilt turns the face, in degrees (`companionPose`).
pub const FACE_DEGREES: f32 = 8.0;

/// Below this much movement the face is left where it is (`rememberCompanionTilt`'s steady hand), so a resting phone asks
/// for no frames.
pub const STEADY: f32 = 0.012;

/// `companionPose`: the face's lean for a tilt. A fixed lamp catches the opposite edge when the hand dips one edge away.
#[must_use]
pub fn pose(tilt: Tilt) -> LeanPose {
    LeanPose { rotation_x: tilt.y * FACE_DEGREES, rotation_y: -tilt.x * FACE_DEGREES, ..LeanPose::REST }
}

/// Whether the tilt moved past a steady hand since the one shown; the first always has.
#[must_use]
pub fn moved(shown: Option<Tilt>, next: Tilt) -> bool {
    shown.is_none_or(|s| (s.x - next.x).abs() > STEADY || (s.y - next.y).abs() > STEADY)
}

/// `CompanionTilt`: the tilt from a row-major device-to-world rotation matrix, about the normal of the screen as it was held
/// when the card opened and not about the world's gravity, so a phone held upright answers a turn left or right too.
#[derive(Debug, Clone, Default)]
pub struct CompanionTilt {
    filter: TiltFilter,
    /// The display's turns when the normal was taken; none before the first sample.
    turns: Option<i32>,
    normal: (f32, f32, f32),
}

impl CompanionTilt {
    /// `sample`: one rotation, the display's quarter turns, and the seconds since the last. A turned display, a gap in the
    /// samples and a phone turned most of the way over each take a new normal.
    pub fn sample(&mut self, matrix: &[f32; 9], rotation: i32, seconds: f32) -> Tilt {
        let project = |normal: (f32, f32, f32), column: usize| {
            normal.0 * matrix[column] + normal.1 * matrix[column + 3] + normal.2 * matrix[column + 6]
        };
        if self.turns != Some(rotation) || seconds <= 0.0 || seconds > 0.5 || project(self.normal, 2) < 0.5 {
            self.turns = Some(rotation);
            self.normal = (matrix[2], matrix[5], matrix[8]);
            self.filter.reset();
        }
        let n = self.normal;
        self.filter.feed(project(n, 0), project(n, 1), project(n, 2), rotation, seconds)
    }
}
