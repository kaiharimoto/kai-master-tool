//! An upright phone's pool dock as it moves (`TallBuilder.kt`): a thumb on its stops drags it, thrown or let go it goes to the
//! nearest one, and it glides there over the deck, which is laid out for the stop it is settled at and never on the way.

use neue_core::layout::pool_dock;

use crate::builder::{BuilderState, Dock};
use crate::motion::Glide;
use crate::phone::{DockMetrics, PoolStop};

/// `NuMotion.PANEL`: how long a panel takes to slide, in milliseconds.
const PANEL_MS: i64 = 220;
/// How far a thrown dock goes on, as a share of a second of its speed (`FLICK_SECONDS`).
const FLICK: f32 = 1.0 / 12.0;
/// How long back a finger's speed is read.
const SPEED_MS: i64 = 100;
/// The box a thumb drags it by.
pub(crate) const GRAB: &str = "swipe:dock";

/// The dock on its way.
#[derive(Debug, Clone, Default)]
pub struct Sliding {
    glide: Option<Glide>,
    drag: Option<Drag>,
}

/// A thumb on the dock's stops.
#[derive(Debug, Clone)]
struct Drag {
    finger: i32,
    /// Where it came down, and how high the dock was, in pixels.
    from: (f32, f32),
    /// Whether it has gone past the slop.
    moving: bool,
    /// Where it has been, for how fast it goes.
    path: Vec<(i64, f32)>,
}

impl Sliding {
    /// How high the dock is drawn, in pixels, settled at `height`.
    pub(crate) fn height(&self, height: i32) -> i32 {
        self.glide.filter(|glide| self.dragged() || glide.moving()).map_or(height, |glide| glide.at().round() as i32)
    }

    fn dragged(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.moving)
    }

    /// Whether it is on its way to its stop.
    pub(crate) fn moving(&self) -> bool {
        !self.dragged() && self.glide.is_some_and(|glide| glide.moving())
    }

    /// A frame at `time`. Whether it moved.
    pub(crate) fn step(&mut self, time: i64) -> bool {
        !self.dragged() && self.glide.as_mut().is_some_and(|glide| glide.step(time))
    }

    /// After the page was laid out with the dock settled at `dock`: it sets off when that is another height than it was
    /// going to. Whether it does.
    pub(crate) fn follow(&mut self, dock: Option<&Dock>) -> bool {
        let Some(dock) = dock else {
            *self = Sliding::default();
            return false;
        };
        let to = dock.height as f32;
        let glide = self.glide.get_or_insert(Glide::still(to, PANEL_MS));
        if self.drag.as_ref().is_some_and(|drag| drag.moving) || glide.to().to_bits() == to.to_bits() {
            return false;
        }
        glide.aim(to);
        true
    }

    /// A thumb down on the stops, at `y`.
    pub(crate) fn hold(&mut self, finger: i32, y: f32, time: i64, dock: &Dock) {
        self.drag = Some(Drag { finger, from: (y, dock.shown as f32), moving: false, path: vec![(time, y)] });
    }

    /// The thumb moved to `y`, once it is past `slop`. Whether it was the dock's, and whether the dock moved.
    pub(crate) fn drag(
        &mut self,
        (finger, y): (i32, f32),
        time: i64,
        slop: f32,
        metrics: &DockMetrics,
    ) -> Option<bool> {
        let drag = self.drag.as_mut().filter(|drag| drag.finger == finger)?;
        drag.path.push((time, y));
        let gone = y - drag.from.0;
        if !drag.moving && gone.abs() <= slop {
            return Some(false);
        }
        drag.moving = true;
        let (low, high) = (pool_dock::height(PoolStop::Peek, metrics), pool_dock::height(PoolStop::Full, metrics));
        let at = (drag.from.1 - (gone - slop.copysign(gone))).clamp(low.min(high), high);
        self.glide.get_or_insert(Glide::still(at, PANEL_MS)).snap(at);
        Some(true)
    }

    /// The thumb lifted at `time`: the stop the dock goes to, from where it was let go. None where it never moved it.
    pub(crate) fn release(&mut self, finger: i32, time: i64, metrics: &DockMetrics) -> Option<PoolStop> {
        let drag = self.drag.take_if(|drag| drag.finger == finger)?;
        if !drag.moving {
            return None;
        }
        let speed = speed(&drag.path, time);
        let at = self.glide.map_or(drag.from.1, |glide| glide.at());
        Some(pool_dock::nearest(at - speed * FLICK, metrics))
    }

    /// The thumb taken off by the system, or joined by another finger.
    pub(crate) fn let_go(&mut self) {
        self.drag = None;
    }

    /// Whether a thumb is on it.
    pub(crate) fn held(&self) -> bool {
        self.drag.is_some()
    }
}

/// How fast a finger was going down as it lifted at `time`, in pixels a second: over the last of its path.
fn speed(path: &[(i64, f32)], time: i64) -> f32 {
    let recent: Vec<&(i64, f32)> = path.iter().filter(|(at, _)| time - at <= SPEED_MS).collect();
    let (Some(first), Some(last)) = (recent.first(), recent.last()) else { return 0.0 };
    if last.0 <= first.0 { 0.0 } else { (last.1 - first.1) / (last.0 - first.0) as f32 * 1000.0 }
}

impl BuilderState {
    /// The dock's stop chosen (`choose`): the search lets go of the keys first, and wins nothing back from it.
    pub(crate) fn dock_to(&mut self, stop: PoolStop) {
        self.let_go_of_search();
        self.prefs.dock = stop;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics() -> DockMetrics {
        DockMetrics { window_height: 1000.0, chrome: 100.0, min_deck: 300.0, deck: None, half_results: 200.0 }
    }

    fn at(height: i32) -> Dock {
        Dock { stop: PoolStop::Half, height, deck: 1000 - height, shown: height, metrics: metrics() }
    }

    #[test]
    fn a_thumb_drags_the_dock_between_its_ends_and_it_goes_to_the_nearest_stop() {
        let mut dock = Sliding::default();
        assert!(!dock.follow(Some(&at(500))) && dock.height(500) == 500);
        dock.hold(3, 520.0, 0, &at(500));
        assert_eq!(dock.drag((3, 525.0), 10, 8.0, &metrics()), Some(false), "a thumb at rest is not a drag");
        assert_eq!(dock.drag((4, 900.0), 10, 8.0, &metrics()), None, "another finger");
        assert_eq!(dock.drag((3, 620.0), 200, 8.0, &metrics()), Some(true));
        assert_eq!(dock.height(500), 408, "past the slop, the thumb's own way");
        assert_eq!(dock.drag((3, 5000.0), 400, 8.0, &metrics()), Some(true));
        assert_eq!(dock.height(500), 100);
        assert_eq!(dock.drag((3, 640.0), 900, 8.0, &metrics()), Some(true));
        assert!(!dock.moving(), "it is the thumb's while it is held");
        // Let go at rest it goes to the nearest; thrown, to where it was going.
        let mut thrown = dock.clone();
        assert_eq!(dock.release(3, 2_000, &metrics()), Some(PoolStop::Half));
        assert_eq!(thrown.drag((3, 700.0), 910, 8.0, &metrics()), Some(true));
        assert_eq!(thrown.release(3, 915, &metrics()), Some(PoolStop::Peek));
        // From where it was let go, and not from the stop it came from.
        assert!(!dock.follow(None) && dock.height(77) == 77);
    }

    #[test]
    fn the_dock_glides_to_its_next_stop_and_rests() {
        let mut dock = Sliding::default();
        dock.follow(Some(&at(500)));
        assert!(dock.follow(Some(&at(100))) && dock.moving() && dock.height(100) == 500);
        assert!(dock.step(1_000) && dock.step(1_100));
        let half = dock.height(100);
        assert!(half > 100 && half < 500, "{half}");
        assert!(dock.step(1_000 + PANEL_MS) && !dock.moving() && dock.height(100) == 100);
        assert!(!dock.step(5_000));
    }
}
