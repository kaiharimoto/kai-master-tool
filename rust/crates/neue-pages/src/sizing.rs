//! The deck as the wheel sizes it (`DeckColumn.kt`, `ZoomGlide`): the size the person chose is where it is going, and it is
//! fitted anew every frame at one closing on it. At rest, and for anything but the wheel, it is drawn at the size chosen.

use neue_core::layout::deck_zoom;

use crate::motion;

/// The first frame of a glide, and the longest one counted, in milliseconds.
const FRAME_MS: i64 = 16;
const LONGEST_MS: i64 = 64;

/// The size the deck is drawn at on its way.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sizing {
    shown: Option<f32>,
    /// When the last frame was: a notch turned on the way carries on at the same pace.
    frame: Option<i64>,
}

impl Sizing {
    /// The share the deck is drawn at, where `chosen` is the person's.
    pub(crate) fn share(&self, chosen: f32) -> f32 {
        self.shown.unwrap_or(chosen)
    }

    /// Whether it is on its way.
    pub(crate) fn moving(&self) -> bool {
        self.shown.is_some()
    }

    /// The wheel turned the size away from `from`: it sets off from there, or goes on from where it is.
    pub(crate) fn turned(&mut self, from: f32) {
        if !motion::still() {
            self.shown.get_or_insert(from);
        }
    }

    /// It is where it is going: for the fingers of a pinch, which are the size themselves, and for a page left.
    pub(crate) fn rest(&mut self) {
        *self = Sizing::default();
    }

    /// A frame at `time`, going to `chosen`. Whether it moved.
    pub(crate) fn step(&mut self, chosen: f32, time: i64) -> bool {
        let Some(shown) = self.shown else { return false };
        let since = self.frame.map_or(FRAME_MS, |last| (time - last).clamp(0, LONGEST_MS));
        let next = deck_zoom::approach(shown, chosen, since as f32);
        if motion::still() || next.to_bits() == chosen.to_bits() {
            self.rest();
        } else {
            *self = Sizing { shown: Some(next), frame: Some(time) };
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_deck_closes_on_the_size_chosen_and_rests_exactly_there() {
        let mut sizing = Sizing::default();
        assert!(!sizing.step(0.5, 0) && !sizing.moving());
        sizing.turned(1.0);
        assert_eq!(sizing.share(0.8).to_bits(), 1.0f32.to_bits());
        let mut last = 1.0;
        let mut frames = 0;
        for time in (1_000..).step_by(16) {
            // A notch on the way goes on from where it is.
            let chosen = if time < 1_040 { 0.8 } else { 0.7 };
            if time == 1_048 {
                sizing.turned(0.8);
                assert_eq!(sizing.share(chosen).to_bits(), f32::to_bits(last));
            }
            assert!(sizing.step(chosen, time));
            frames += 1;
            let now = sizing.share(chosen);
            assert!(now < last && now >= chosen, "{now}");
            last = now;
            if !sizing.moving() {
                break;
            }
        }
        assert_eq!(last.to_bits(), 0.7f32.to_bits());
        assert!((10..=20).contains(&frames), "{frames} frames");
        assert!(!sizing.step(0.7, 9_000), "and asks for no more");
    }

    #[test]
    fn a_frame_long_in_coming_counts_as_the_longest_and_the_first_as_one() {
        let (mut a, mut b) = (Sizing::default(), Sizing::default());
        for sizing in [&mut a, &mut b] {
            sizing.turned(1.0);
            assert!(sizing.step(0.4, 5_000));
            assert_eq!(sizing.share(0.4).to_bits(), deck_zoom::approach(1.0, 0.4, 16.0).to_bits());
        }
        assert!(a.step(0.4, 5_064) && b.step(0.4, 65_000));
        assert_eq!(a.share(0.4).to_bits(), b.share(0.4).to_bits());
    }

    #[test]
    fn where_nothing_is_to_move_it_is_there_at_once() {
        motion::stand_still(true);
        let mut sizing = Sizing::default();
        sizing.turned(1.0);
        assert!(!sizing.moving());
        motion::stand_still(false);
    }
}
