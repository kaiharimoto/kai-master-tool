//! The deck leaning under the pointer, a pressed card rising as its hold runs, and the card in the air trailing the pointer
//! (`DeckMotion.kt`, `CardPointer.kt`'s `Press`, over `core/motion/DeskLean`). Where everything is stands in [`Lean`], which the
//! cards read as they are painted and nothing else does: a frame of it is the page painted again and never laid out. [`Motion`]
//! moves it, a frame at a time, and asks for none once everything is where it is going. No springs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use neue_core::motion::desk_lean::{self, HOVER_LIFT, LeanField};
use neue_core::motion::lean_pose::LeanPose;
use neue_kit::layout::{Layered, Modifier, Node, Rect, View, turned};

use crate::faces::SELECT_RAISE;

/// `EYE_WIDTHS`: how far the eye is off the page, in card widths.
const EYE: f32 = 2.2;
/// `NeueCard`'s own least for it, in Compose's inches of 72 pixels.
const EYE_LEAST: f32 = 36.0;
/// How present the bump is before the card under it stands over its neighbours.
const PRESENT: f32 = 0.05;
/// The half-lives of a carried card's trail and of its lift.
const TRAIL: f32 = 0.05;
const RAISE: f32 = 0.04;
/// What a press lifts a card by, of what the pointer does.
const PRESS_LIFT: f32 = 1.4;
/// A press let go settles over this long (`tween(120)`).
const SETTLE_MS: f32 = 120.0;
/// Under this many pixels, and this much of its lift, a carried card has caught up.
const CAUGHT_UP: f32 = 0.1;

/// Where everything stands this instant, read as the page is painted.
#[derive(Default)]
pub(crate) struct Lean {
    /// The bump under the pointer: where it is, in the window's pixels, and how present.
    bump: Cell<(f32, f32, f32)>,
    /// Whether a card is in the air: the deck lies flat meanwhile.
    held: Cell<bool>,
    /// How far the card in the air is behind the pointer, in pixels, and how far up it has come.
    lag: Cell<(f32, f32, f32)>,
    /// How far each pressed card has risen, by its name on the page.
    risen: RefCell<Vec<(String, f32)>>,
}

impl Lean {
    /// Everything at rest, at once.
    pub fn lie_flat(&self) {
        (self.bump.take(), self.lag.take());
        self.held.set(false);
        self.risen.take();
    }

    /// The lean of a card laid out in `bounds`.
    fn over(&self, bounds: Rect) -> LeanPose {
        let (x, y, presence) = self.bump.get();
        if self.held.get() || presence <= 0.0 {
            return LeanPose::REST;
        }
        let width = (bounds.width as f32).max(1.0);
        let middle = (bounds.x as f32 + width / 2.0, bounds.y as f32 + bounds.height as f32 / 2.0);
        desk_lean::toward((x - middle.0) / width, (y - middle.1) / width, presence)
    }

    fn pressed(&self, name: &str) -> LeanPose {
        let risen = self.risen.borrow();
        let rise = risen.iter().find(|(own, _)| own == name).map_or(0.0, |(_, rise)| *rise);
        LeanPose { lift: rise * HOVER_LIFT * PRESS_LIFT, ..LeanPose::REST }
    }

    /// The point the bump is at, while it is present: which card is drawn over its neighbours.
    fn point(&self) -> Option<(f32, f32)> {
        let (x, y, presence) = self.bump.get();
        (presence > PRESENT).then_some((x, y))
    }
}

/// How `pose` draws a card laid out in `bounds`, `raise` larger already; nothing for one at rest.
fn layer(pose: &LeanPose, bounds: Rect, raise: f32) -> Option<skia_safe::Matrix> {
    if *pose == LeanPose::REST {
        return None;
    }
    let width = bounds.width as f32;
    Some(turned(
        bounds,
        &View {
            // Compose turns a positive rotationY the right edge away; the pose is written the other way round.
            degrees: (pose.rotation_x, -pose.rotation_y, pose.spin),
            scale: (1.0 + pose.lift + raise) / (1.0 + raise),
            by: (pose.dx * width, pose.dy * width),
            eye: (width * EYE).max(EYE_LEAST),
        },
    ))
}

/// A card's `face`, called `name` on the page: rising under a press, and leaning with the deck where it is one of its.
pub(crate) fn leaning(face: Node, lean: &Rc<Lean>, name: &str, (deck, selected): (bool, bool)) -> Node {
    let (lean, name) = (Rc::clone(lean), name.to_string());
    let raise = if selected { SELECT_RAISE } else { 0.0 };
    let drawn = move |bounds: Rect| {
        let own = if deck { lean.over(bounds) } else { LeanPose::REST };
        layer(&own.plus(&lean.pressed(&name)), bounds, raise)
    };
    face.outside(vec![Modifier::Layered(Layered(Rc::new(drawn)))])
}

/// The card in the air: tilted against the way it goes, and lifted.
pub(crate) fn carried(face: Node, lean: &Rc<Lean>) -> Node {
    let lean = Rc::clone(lean);
    let drawn = move |bounds: Rect| {
        let (x, y, raise) = lean.lag.get();
        let width = (bounds.width as f32).max(1.0);
        layer(&desk_lean::carried(x / width, y / width, raise), bounds, 0.0)
    };
    face.outside(vec![Modifier::Layered(Layered(Rc::new(drawn)))])
}

/// Which of `cells`, each laid out in its rectangle, the bump is over, as the page is painted.
pub(crate) fn under_the_bump(lean: &Rc<Lean>) -> Rc<dyn Fn(&[Rect]) -> Option<usize>> {
    let lean = Rc::clone(lean);
    Rc::new(move |cells: &[Rect]| {
        let (x, y) = lean.point()?;
        let within = |r: &Rect| {
            let (left, top) = (r.x as f32, r.y as f32);
            x >= left && x < left + r.width as f32 && y >= top && y < top + r.height as f32
        };
        cells.iter().position(within)
    })
}

/// A pressed card's rise: up over the length of its hold, and back once it is let go.
#[derive(Debug)]
struct Rise {
    name: String,
    from: f32,
    down: bool,
    since: i64,
    hold: i64,
}

impl Rise {
    fn at(&self, time: i64) -> f32 {
        let gone = (time - self.since).max(0) as f32;
        if self.down {
            return self.from + (1.0 - self.from) * (gone / self.hold.max(1) as f32).min(1.0);
        }
        self.from * (1.0 - fast_out_slow_in((gone / SETTLE_MS).min(1.0)))
    }

    fn moves(&self, time: i64) -> bool {
        if self.down { self.at(time) < 1.0 } else { time - self.since < SETTLE_MS as i64 }
    }
}

/// Compose's own easing for a tween that names none: `cubic-bezier(0.4, 0, 0.2, 1)`.
fn fast_out_slow_in(x: f32) -> f32 {
    let curve = |a: f32, b: f32, t: f32| ((1.0 - 3.0 * b + 3.0 * a) * t + (3.0 * b - 6.0 * a)) * t * t + 3.0 * a * t;
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..20 {
        let middle = f32::midpoint(low, high);
        if curve(0.4, 0.2, middle) < x { low = middle } else { high = middle }
    }
    curve(0.0, 1.0, f32::midpoint(low, high))
}

/// What moves it.
#[derive(Debug, Default)]
pub(crate) struct Motion {
    field: LeanField,
    /// The pointer of the card in the air, and where its trail has come to.
    carried: Option<((f32, f32), (f32, f32))>,
    raise: f32,
    rises: Vec<Rise>,
    /// The clock at the last frame, while there are frames.
    last: Option<i64>,
}

impl Motion {
    /// What the hands do now: the pointer over the deck, the card in the air, and the card pressed with how long its hold is.
    /// `still` where the person asked for no motion.
    pub fn follow(
        &mut self,
        lean: &Lean,
        (hover, carry, pressed): (Option<(f32, f32)>, Option<(f32, f32)>, Option<(String, i64)>),
        still: bool,
        time: i64,
    ) {
        match hover.filter(|_| carry.is_none() && !still) {
            Some((x, y)) => self.field.aim(x, y),
            None => self.field.release(),
        }
        self.carried = match (carry.filter(|_| !still), self.carried) {
            (Some(at), Some((_, trail))) => Some((at, trail)),
            (Some(at), None) => {
                self.raise = 0.0;
                Some((at, at))
            }
            (None, _) => None,
        };
        lean.held.set(carry.is_some());
        if self.carried.is_none() {
            lean.lag.set((0.0, 0.0, 0.0));
        }
        let pressed = pressed.filter(|_| !still);
        for rise in &mut self.rises {
            let down = pressed.as_ref().is_some_and(|(name, _)| *name == rise.name);
            if down != rise.down {
                (rise.from, rise.since) = (rise.at(time), time);
                rise.down = down;
            }
        }
        if let Some((name, hold)) = pressed.filter(|(name, _)| !self.rises.iter().any(|rise| rise.name == *name)) {
            self.rises.push(Rise { name, from: 0.0, down: true, since: time, hold });
        }
    }

    /// Whether anything is on its way at `time`.
    pub fn moves(&self, time: i64) -> bool {
        let trails = self.carried.is_some_and(|(at, trail)| {
            (at.0 - trail.0).abs().max((at.1 - trail.1).abs()) > CAUGHT_UP || self.raise < 0.999
        });
        trails || !self.field.settled() || self.rises.iter().any(|rise| rise.moves(time))
    }

    /// A frame at `time`. Whether anything moved: the page is painted again.
    pub fn step(&mut self, lean: &Lean, time: i64) -> bool {
        // What has come to rest is where it was going, and the frame that brings it there is the last.
        if self.last.is_none() && !self.moves(time) {
            return false;
        }
        let goes = self.moves(time);
        let dt = self.last.map_or(1.0 / 60.0, |last| ((time - last) as f32 / 1000.0).clamp(0.0, 0.1));
        self.last = goes.then_some(time);
        self.field.step(dt);
        lean.bump.set((self.field.x, self.field.y, self.field.presence));
        if let Some((at, trail)) = &mut self.carried {
            trail.0 = desk_lean::approach(trail.0, at.0, dt, TRAIL);
            trail.1 = desk_lean::approach(trail.1, at.1, dt, TRAIL);
            self.raise = desk_lean::approach(self.raise, 1.0, dt, RAISE);
            lean.lag.set((at.0 - trail.0, at.1 - trail.1, self.raise));
        }
        *lean.risen.borrow_mut() = self.rises.iter().map(|rise| (rise.name.clone(), rise.at(time))).collect();
        self.rises.retain(|rise| rise.down || rise.moves(time));
        true
    }

    /// When the next frame is wanted: at once while anything moves, or has just stopped.
    pub fn wakes(&self, time: i64) -> Option<i64> {
        (self.last.is_some() || self.moves(time)).then_some(i64::MIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: Rect = Rect { x: 100, y: 100, width: 100, height: 146 };

    /// Frames at sixty a second until nothing asks for one; how many there were.
    fn run(motion: &mut Motion, lean: &Lean, time: &mut i64) -> usize {
        for frames in 0..2_000 {
            if motion.wakes(*time).is_none() {
                return frames;
            }
            *time += 16;
            motion.step(lean, *time);
        }
        panic!("it never came to rest");
    }

    #[test]
    fn the_card_under_the_pointer_leans_up_to_it_and_lies_flat_once_it_has_gone() {
        let (mut motion, lean, mut time) = (Motion::default(), Lean::default(), 1_000);
        assert_eq!(motion.wakes(time), None, "nothing moves until the pointer does");
        motion.follow(&lean, (Some((190.0, 173.0)), None, None), false, time);
        assert!(run(&mut motion, &lean, &mut time) > 5);
        let pose = lean.over(CARD);
        assert!(pose.rotation_y > 5.0 && pose.rotation_x.abs() < 0.01 && pose.lift > 0.03, "{pose:?}");
        assert_eq!(lean.over(Rect { x: 1_100, ..CARD }), LeanPose::REST, "a card far off is flat");
        let under = under_the_bump(&Rc::new(lean));
        assert_eq!(under(&[Rect { x: 0, ..CARD }, CARD]), Some(1));
    }

    #[test]
    fn it_comes_to_rest_where_it_began() {
        let (mut motion, lean, mut time) = (Motion::default(), Lean::default(), 0);
        motion.follow(&lean, (Some((190.0, 173.0)), None, Some(("card".into(), 400))), false, time);
        run(&mut motion, &lean, &mut time);
        assert!((lean.pressed("card").lift - HOVER_LIFT * PRESS_LIFT).abs() < 1e-6, "risen at the end of its hold");
        motion.follow(&lean, (None, None, None), false, time);
        run(&mut motion, &lean, &mut time);
        assert_eq!((lean.over(CARD), lean.pressed("card")), (LeanPose::REST, LeanPose::REST));
        assert!(motion.rises.is_empty() && lean.point().is_none());
    }

    #[test]
    fn a_card_in_the_air_trails_its_pointer_and_the_deck_lies_flat() {
        let (mut motion, lean, mut time) = (Motion::default(), Lean::default(), 0);
        motion.follow(&lean, (Some((150.0, 173.0)), None, None), false, time);
        run(&mut motion, &lean, &mut time);
        motion.follow(&lean, (Some((150.0, 173.0)), Some((150.0, 173.0)), None), false, time);
        motion.follow(&lean, (Some((250.0, 173.0)), Some((250.0, 173.0)), None), false, time);
        assert_eq!(lean.over(CARD), LeanPose::REST);
        time += 16;
        motion.step(&lean, time);
        let (x, y, raise) = lean.lag.get();
        assert!(x > 50.0 && y == 0.0 && raise > 0.0 && raise < 1.0, "{x} {y} {raise}");
        run(&mut motion, &lean, &mut time);
        let (x, _, raise) = lean.lag.get();
        assert!(x < 1.0 && raise > 0.99, "it catches up, and stays lifted");
        motion.follow(&lean, (None, None, None), false, time);
        assert_eq!(lean.lag.get(), (0.0, 0.0, 0.0));
    }

    #[test]
    fn where_no_motion_is_asked_for_nothing_moves() {
        let (mut motion, lean, time) = (Motion::default(), Lean::default(), 0);
        motion.follow(&lean, (Some((190.0, 173.0)), None, Some(("card".into(), 400))), true, time);
        assert_eq!(motion.wakes(time), None);
        motion.follow(&lean, (None, Some((190.0, 173.0)), None), true, time);
        assert_eq!((motion.wakes(time), lean.lag.get()), (None, (0.0, 0.0, 0.0)));
        assert_eq!(lean.over(CARD), LeanPose::REST);
    }
}
