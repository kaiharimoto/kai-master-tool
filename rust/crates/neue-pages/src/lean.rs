//! The deck leaning under the pointer, a pressed card rising as its hold runs, and the card in the air trailing the pointer
//! (`DeckMotion.kt`, `CardPointer.kt`'s `Press`, over `core/motion/DeskLean`). Where everything is stands in [`Lean`], which the
//! cards read as they are painted and nothing else does: a frame of it is the page painted again and never laid out. [`Motion`]
//! moves it, a frame at a time, and asks for none once everything is where it is going. No springs.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::motion::desk_lean::{self, HOVER_LIFT, LeanField};
use neue_core::motion::lean_pose::{LeanPose, MAX_DEGREES};
use neue_kit::layout::{Chooses, Layered, Modifier, Node, Rect, View, turned};

use crate::faces::{SELECT_RAISE, Slot};
use crate::light::Lights;
use crate::motion::Glide;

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
/// A selected card stands up over this long (`raiseState`, `NuMotion.BASE`), and the one before it lies down.
const STAND_MS: i64 = 180;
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
    /// Each card laid out since this was last taken, and whether it is selected.
    laid: RefCell<HashMap<Slot, bool>>,
    /// How far up each card is that is on its way to standing out of the page, or back into it.
    standing: RefCell<Vec<(Slot, f32)>>,
    /// How each card of the deck leant as it was last painted, and where, by its name on the page.
    drawn: RefCell<HashMap<String, (Rect, LeanPose)>>,
}

impl Lean {
    /// Everything at rest, at once.
    pub fn lie_flat(&self) {
        self.bump.take();
        self.lag.take();
        self.held.set(false);
        self.risen.take();
        self.laid.take();
        self.standing.take();
        self.drawn.take();
    }

    /// How much larger than its cell the card in `slot` is now, which rests `at_rest` larger.
    fn stands(&self, slot: Slot, at_rest: f32) -> f32 {
        self.standing.borrow().iter().find(|(own, _)| *own == slot).map_or(at_rest, |(_, up)| *up)
    }

    /// The lean of the card called `name` as it is painted now, in `bounds`.
    fn draws(&self, name: &str, bounds: Rect) -> LeanPose {
        let pose = self.over(bounds);
        let mut drawn = self.drawn.borrow_mut();
        match drawn.get_mut(name) {
            Some(was) => *was = (bounds, pose),
            None => drop(drawn.insert(name.to_string(), (bounds, pose))),
        }
        pose
    }

    /// Whether a card of the deck leans otherwise now than it was painted.
    fn stale(&self) -> bool {
        self.drawn.borrow().values().any(|(bounds, was)| self.over(*bounds) != *was)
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

/// How `pose` draws a card laid out in `bounds`, `raise` larger already and to be `up` larger; nothing for one at rest.
fn layer(pose: &LeanPose, bounds: Rect, (raise, up): (f32, f32)) -> Option<skia_safe::Matrix> {
    if *pose == LeanPose::REST && raise.to_bits() == up.to_bits() {
        return None;
    }
    let width = bounds.width as f32;
    Some(turned(
        bounds,
        &View {
            // Compose turns a positive rotationY the right edge away; the pose is written the other way round.
            degrees: (pose.rotation_x, -pose.rotation_y, pose.spin),
            scale: (1.0 + pose.lift + up) / (1.0 + raise),
            by: (pose.dx * width, pose.dy * width),
            eye: (width * EYE).max(EYE_LEAST),
        },
    ))
}

/// The light that falls on the cards, and the box one is drawn in: what leans catches it (`NeueCard`'s `leanPose`).
pub(crate) type Lit = (Rc<Lights>, Slot);

/// A card's `face`, called `name` on the page: rising under a press, standing up as it is selected, and leaning with the deck where it is one
/// of its. The face is laid out as large as it rests; what is between is the layer's, so nothing is laid out for it.
pub(crate) fn leaning(
    face: Node,
    lean: &Rc<Lean>,
    (lights, slot): Lit,
    name: &str,
    (deck, selected): (bool, bool),
) -> Node {
    let (lean, name) = (Rc::clone(lean), name.to_string());
    let raise = if selected { SELECT_RAISE } else { 0.0 };
    lean.laid.borrow_mut().insert(slot, selected);
    let drawn = move |bounds: Rect| {
        let own = if deck { lean.draws(&name, bounds) } else { LeanPose::REST };
        if own != LeanPose::REST {
            lights.tips(slot, own.light(MAX_DEGREES));
        } else if !deck {
            lights.leans(slot, None);
        }
        layer(&own.plus(&lean.pressed(&name)), bounds, (raise, lean.stands(slot, raise)))
    };
    face.outside(vec![Modifier::Layered(Layered(Rc::new(drawn)))])
}

/// The card in the air: tilted against the way it goes, and lifted.
pub(crate) fn carried(face: Node, lean: &Rc<Lean>, lights: Rc<Lights>) -> Node {
    let lean = Rc::clone(lean);
    let drawn = move |bounds: Rect| {
        let (x, y, raise) = lean.lag.get();
        let width = (bounds.width as f32).max(1.0);
        let pose = desk_lean::carried(x / width, y / width, raise);
        lights.leans(Slot::Carried, Some(pose.light(MAX_DEGREES)));
        layer(&pose, bounds, (0.0, 0.0))
    };
    face.outside(vec![Modifier::Layered(Layered(Rc::new(drawn)))])
}

/// Which of `cells`, each laid out in its rectangle, the bump is over, as the page is painted.
pub(crate) fn under_the_bump(lean: &Rc<Lean>) -> Chooses {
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

/// Where something is on the page, if it is anywhere.
type Point = Option<(f32, f32)>;

/// What moves it.
#[derive(Debug, Default)]
pub(crate) struct Motion {
    field: LeanField,
    /// The pointer of the card in the air, and where its trail has come to.
    carried: Option<((f32, f32), (f32, f32))>,
    raise: f32,
    rises: Vec<Rise>,
    /// Which cards the page has, and whether each is selected.
    laid: HashMap<Slot, bool>,
    /// The cards on their way up out of it, or down.
    stands: Vec<(Slot, Glide)>,
    /// The clock at the last frame, while there are frames.
    last: Option<i64>,
}

impl Motion {
    /// What the hands do now: the pointer over the deck, the card in the air, and the card pressed with how long its hold is.
    /// `still` where the person asked for no motion.
    pub fn follow(
        &mut self,
        lean: &Lean,
        (hover, carry, pressed): (Point, Point, Option<(String, i64)>),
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

    /// The page was laid out: a card selected since the last time sets off from where it lies, and one no longer is from where it stands. One
    /// that was not there before is where it belongs, and so is every one where `still`.
    pub fn laid_out(&mut self, lean: &Lean, still: bool) {
        let laid = lean.laid.take();
        if laid.is_empty() {
            return;
        }
        for (slot, selected) in &laid {
            if self.laid.get(slot).is_none_or(|was| was == selected) {
                continue;
            }
            let (from, to) = if *selected { (0.0, SELECT_RAISE) } else { (SELECT_RAISE, 0.0) };
            if let Some((_, glide)) = self.stands.iter_mut().find(|(own, _)| own == slot) {
                glide.aim(to);
            } else {
                let mut glide = Glide::still(from, STAND_MS);
                glide.aim(to);
                self.stands.push((*slot, glide));
            }
        }
        self.stands.retain(|(slot, glide)| !still && glide.moving() && laid.contains_key(slot));
        self.laid = laid;
        self.show_standing(lean);
    }

    fn show_standing(&self, lean: &Lean) {
        *lean.standing.borrow_mut() = self.stands.iter().map(|(slot, glide)| (*slot, glide.at())).collect();
    }

    /// Whether anything is on its way at `time`.
    pub fn moves(&self, time: i64) -> bool {
        let trails = self.carried.is_some_and(|(at, trail)| {
            (at.0 - trail.0).abs().max((at.1 - trail.1).abs()) > CAUGHT_UP || self.raise < 0.999
        });
        trails || !self.stands.is_empty() || !self.field.settled() || self.rises.iter().any(|rise| rise.moves(time))
    }

    /// A frame at `time`. Whether a card stands otherwise than it is painted, and the page is painted again: the bump follows the pointer
    /// all over the builder, and most of that is out of every card's reach.
    pub fn step(&mut self, lean: &Lean, time: i64) -> bool {
        // What has come to rest is where it was going, and the frame that brings it there is the last.
        if self.last.is_none() && !self.moves(time) {
            return false;
        }
        let goes = self.moves(time);
        let hands = self.carried.is_some() || !self.rises.is_empty() || !self.stands.is_empty();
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
        self.stands.retain_mut(|(_, glide)| {
            glide.step(time);
            glide.moving()
        });
        self.show_standing(lean);
        *lean.risen.borrow_mut() = self.rises.iter().map(|rise| (rise.name.clone(), rise.at(time))).collect();
        self.rises.retain(|rise| rise.down || rise.moves(time));
        hands || lean.stale()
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
    fn the_page_is_painted_again_only_while_a_card_leans_otherwise_than_it_is_painted() {
        let (mut motion, lean, mut time) = (Motion::default(), Lean::default(), 1_000);
        lean.draws("near", CARD);
        // Far from it the bump follows the pointer, and there is nothing to paint.
        for x in 0..20_u8 {
            motion.follow(&lean, (Some((900.0 + f32::from(x) * 9.0, 800.0)), None, None), false, time);
            time += 16;
            assert!(!motion.step(&lean, time), "{x}");
        }
        // Up to it, each frame is painted until it stands.
        motion.follow(&lean, (Some((190.0, 173.0)), None, None), false, time);
        let mut painted = 0;
        while motion.wakes(time).is_some() {
            time += 16;
            if motion.step(&lean, time) {
                lean.draws("near", CARD);
                painted += 1;
            }
        }
        assert!(painted > 5 && lean.over(CARD) != LeanPose::REST && !lean.stale(), "{painted}");
        // One in the air lays the deck flat, though the bump stands where it was.
        motion.follow(&lean, (Some((190.0, 173.0)), Some((190.0, 173.0)), None), false, time);
        assert!(motion.step(&lean, time + 16) && lean.stale());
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
    fn a_press_let_go_settles_on_compose_s_curve_over_an_eighth_of_a_second() {
        for (x, y) in
            [(0.0, 0.0), (0.1, 0.0259), (0.25, 0.2366), (0.5, 0.7756), (0.75, 0.9594), (0.9, 0.9944), (1.0, 1.0)]
        {
            assert!((fast_out_slow_in(x) - y).abs() < 5e-4, "{x}: {} for {y}", fast_out_slow_in(x));
        }
        let (mut motion, lean) = (Motion::default(), Lean::default());
        let press = |name: &str| Some((name.to_string(), 400));
        let risen = |motion: &mut Motion, time: i64| {
            motion.step(&lean, time);
            lean.pressed("card").lift / (HOVER_LIFT * PRESS_LIFT)
        };
        motion.follow(&lean, (None, None, press("card")), false, 0);
        for (time, up) in [(100, 0.25), (200, 0.5)] {
            assert!((risen(&mut motion, time) - up).abs() < 1e-5, "its rise is as long as its hold: {time}");
        }
        motion.follow(&lean, (None, None, None), false, 200);
        assert!((risen(&mut motion, 260) - 0.5 * (1.0 - 0.7756)).abs() < 5e-4, "half way down the curve");
        // Pressed again on its way down it goes up from there; another card's press is its own.
        motion.follow(&lean, (None, None, press("card")), false, 260);
        let from = 0.5 * (1.0 - 0.7756);
        assert!((risen(&mut motion, 460) - (from + (1.0 - from) * 0.5)).abs() < 5e-4);
        motion.follow(&lean, (None, None, press("other")), false, 460);
        risen(&mut motion, 560);
        assert!((lean.pressed("other").lift / (HOVER_LIFT * PRESS_LIFT) - 0.25).abs() < 1e-5);
        motion.follow(&lean, (None, None, None), false, 560);
        assert!(risen(&mut motion, 700).abs() < f32::EPSILON);
    }

    #[test]
    fn a_card_at_rest_is_not_turned_and_one_risen_is_drawn_larger_from_its_middle() {
        assert!(layer(&LeanPose::REST, CARD, (0.0, 0.0)).is_none());
        assert!(layer(&LeanPose::REST, CARD, (0.05, 0.05)).is_none(), "nor one that stands");
        let grown = |raise: f32| {
            let drawn = layer(&LeanPose { lift: 0.1, ..LeanPose::REST }, CARD, (raise, raise)).expect("a turn");
            let (a, b) = (drawn.map_point((100.0, 173.0)), drawn.map_point((200.0, 173.0)));
            assert!((a.x + b.x - 300.0).abs() < 1e-2, "about its middle");
            (b.x - a.x) / 100.0
        };
        assert!((grown(0.0) - 1.1).abs() < 1e-4);
        assert!((grown(0.25) - 1.35 / 1.25).abs() < 1e-4, "one raised already is drawn that much larger, not twice");
        let moved = layer(&LeanPose { dx: 0.5, dy: 0.1, ..LeanPose::REST }, CARD, (0.0, 0.0)).expect("a turn");
        let at = moved.map_point((150.0, 173.0));
        assert!((at.x - 200.0).abs() < 1e-2 && (at.y - 183.0).abs() < 1e-2, "{at:?}");
    }

    #[test]
    fn a_card_selected_stands_up_and_the_one_before_it_lies_down() {
        let (mut motion, lean, mut time) = (Motion::default(), Lean::default(), 1_000);
        let (one, two) = (Slot::Pool(900_000_001), Slot::Pool(900_000_002));
        let lay = |motion: &mut Motion, chosen: Option<Slot>, still: bool| {
            lean.laid.borrow_mut().extend([one, two].map(|slot| (slot, chosen == Some(slot))));
            motion.laid_out(&lean, still);
        };
        let up = |slot: Slot, selected: bool| lean.stands(slot, if selected { SELECT_RAISE } else { 0.0 });
        lay(&mut motion, Some(one), false);
        assert_eq!(motion.wakes(time), None, "one selected before the page was there stands already");
        assert!((up(one, true) - SELECT_RAISE).abs() < f32::EPSILON);
        lay(&mut motion, Some(two), false);
        assert!(motion.wakes(time).is_some());
        assert_eq!((up(one, false), up(two, true)), (SELECT_RAISE, 0.0), "each sets off from where it is");
        assert!(motion.step(&lean, time), "painted again though no card leans");
        time += STAND_MS / 2;
        assert!(motion.step(&lean, time));
        let half = crate::motion::ease(0.5) * SELECT_RAISE;
        assert!((up(two, true) - half).abs() < 1e-6 && (up(one, false) - (SELECT_RAISE - half)).abs() < 1e-6);
        // Back again half way: from where each is, and laid out meanwhile with nothing changed it goes on.
        lay(&mut motion, Some(one), false);
        lay(&mut motion, Some(one), false);
        assert!((up(two, false) - half).abs() < 1e-6);
        run(&mut motion, &lean, &mut time);
        assert!(lean.standing.borrow().is_empty() && motion.wakes(time).is_none());
        assert!(
            layer(&LeanPose::REST, CARD, (SELECT_RAISE, up(one, true))).is_none(),
            "it is drawn as it was laid out"
        );
        lay(&mut motion, None, true);
        assert_eq!(motion.wakes(time), None, "and at once where nothing is to move");
        assert!(up(one, false).abs() < f32::EPSILON);
    }

    #[test]
    fn a_card_carried_down_trails_up_the_page_and_everything_stops_at_once_when_the_page_is_left() {
        let (mut motion, lean, mut time) = (Motion::default(), Lean::default(), 0);
        motion.follow(&lean, (None, Some((150.0, 173.0)), None), false, time);
        run(&mut motion, &lean, &mut time);
        assert!(lean.lag.get().2 > 0.99, "it comes up though it is held still");
        motion.follow(&lean, (None, Some((150.0, 273.0)), None), false, time);
        assert!(motion.moves(time));
        time += 16;
        motion.step(&lean, time);
        let (x, y, _) = lean.lag.get();
        assert!(x == 0.0 && y > 50.0, "{x} {y}");
        // Put down and another picked up: it comes up from the page again.
        motion.follow(&lean, (None, None, None), false, time);
        motion.follow(&lean, (None, Some((150.0, 173.0)), None), false, time);
        time += 16;
        motion.step(&lean, time);
        assert!(lean.lag.get().2 < 0.5);
        motion.follow(&lean, (Some((190.0, 173.0)), None, Some(("card".into(), 400))), false, time);
        run(&mut motion, &lean, &mut time);
        motion.follow(&lean, (Some((190.0, 173.0)), Some((190.0, 173.0)), None), false, time);
        time += 16;
        motion.step(&lean, time);
        lean.lie_flat();
        assert_eq!(
            (lean.over(CARD), lean.pressed("card"), lean.lag.get()),
            (LeanPose::REST, LeanPose::REST, (0.0, 0.0, 0.0))
        );
        assert!(!lean.held.get() && lean.point().is_none());
    }

    #[test]
    fn the_card_the_bump_is_over_is_the_one_its_point_is_in() {
        let lean = Rc::new(Lean::default());
        let over = under_the_bump(&lean);
        let cells = [CARD, Rect { x: 200, ..CARD }, Rect { x: 200, ..CARD }];
        for ((x, y), at) in [
            ((100.0, 100.0), Some(0)),
            ((199.9, 245.9), Some(0)),
            ((200.0, 100.0), Some(1)),
            ((150.0, 246.0), None),
            ((150.0, 99.9), None),
            ((99.9, 150.0), None),
        ] {
            lean.bump.set((x, y, 0.5));
            assert_eq!(over(&cells), at, "{x} {y}");
        }
        lean.bump.set((150.0, 150.0, 0.01));
        assert_eq!(over(&cells), None, "hardly there, nothing stands over its neighbours");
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
