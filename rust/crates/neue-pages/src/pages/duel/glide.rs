//! How a card gets from one place to another (`NuMotion`, `TableCard`): on the family's one easing, over 180 ms, and never
//! sprung. A frame is asked for only while a card is on its way.

use std::collections::HashMap;

use neue_core::layout::duel_frames::CardFrame;
use neue_kit::tokens::tokens;

/// How long a card lifts as it goes on the chain, and how far.
const GLINT_MS: i64 = 900;
const GLINT_LIFT: f32 = 0.08;

/// `NuMotion.ease`, `CubicBezierEasing(0.2, 0, 0, 1)`: how far along something is, `x` of its time gone.
pub(super) fn ease(x: f32) -> f32 {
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

/// One number on its way to another.
#[derive(Debug, Clone, Copy)]
struct Track {
    from: f32,
    to: f32,
    /// When it set off; none until the next frame says the time.
    since: Option<i64>,
    at: f32,
}

impl Track {
    fn still(at: f32) -> Self {
        Track { from: at, to: at, since: None, at }
    }

    fn aim(&mut self, to: f32, snap: bool) {
        if snap {
            *self = Track::still(to);
        } else if to.to_bits() != self.to.to_bits() {
            *self = Track { from: self.at, to, since: None, at: self.at };
        }
    }

    fn moving(&self) -> bool {
        self.at.to_bits() != self.to.to_bits()
    }

    fn step(&mut self, time: i64, over: i64) {
        if !self.moving() {
            return;
        }
        let since = *self.since.get_or_insert(time);
        let gone = (time - since) as f32 / over as f32;
        self.at = if gone >= 1.0 { self.to } else { self.from + (self.to - self.from) * ease(gone) };
    }
}

/// How a card is drawn now: its place and width in dp, how it is turned, how far it has shrunk out of a Deck's way, and how
/// far it is raised as it activates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Drawn {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub turned: f32,
    pub small: f32,
    pub raised: f32,
}

/// A card standing up a little as it becomes a Chain Link (`GLINT`), and down again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lift {
    Down,
    /// From the next frame.
    Due,
    Since(i64),
}

#[derive(Debug, Clone, Copy)]
struct Glide {
    x: Track,
    y: Track,
    w: Track,
    turned: Track,
    small: Track,
    /// The link of the chain it was last seen as, and its lift as it became one.
    link: Option<usize>,
    lift: Lift,
    lifted: f32,
}

/// Every card's glide, by its number.
#[derive(Debug, Default)]
pub(super) struct Glides {
    cards: HashMap<i32, Glide>,
}

impl Glides {
    /// Where a card is drawn on its way to `f`: at once while it is `carried`, or drawn for the first time. `link` is the
    /// Chain Link it is, `small` whether it is held over a Deck's three places.
    pub fn aim(&mut self, f: &CardFrame, carried: bool, small: bool, link: Option<usize>) -> Drawn {
        let small = if small { 1.0 } else { 0.0 };
        let g = self.cards.entry(f.uid).or_insert_with(|| Glide {
            x: Track::still(f.x),
            y: Track::still(f.y),
            w: Track::still(f.w),
            turned: Track::still(f.rotation),
            small: Track::still(small),
            link,
            lift: Lift::Down,
            lifted: 0.0,
        });
        g.x.aim(f.x, carried);
        g.y.aim(f.y, carried);
        g.w.aim(f.w, carried);
        g.turned.aim(f.rotation, false);
        g.small.aim(small, false);
        if g.link != link {
            // A card already on a chain when the table is first drawn does not lift: only an activation seen happening.
            g.lift = if link.is_some() { Lift::Due } else { Lift::Down };
            g.lifted = 0.0;
            g.link = link;
        }
        Drawn { x: g.x.at, y: g.y.at, w: g.w.at, turned: g.turned.at, small: g.small.at, raised: g.lifted }
    }

    /// The time of a frame: every card a step on.
    pub fn step(&mut self, time: i64) {
        let motion = &tokens().motion;
        let (base, fast) = (i64::from(motion.base), i64::from(motion.fast));
        for g in self.cards.values_mut() {
            for track in [&mut g.x, &mut g.y, &mut g.w, &mut g.turned] {
                track.step(time, base);
            }
            g.small.step(time, fast);
            let since = match g.lift {
                Lift::Down => continue,
                Lift::Due => time,
                Lift::Since(since) => since,
            };
            let gone = (time - since) as f32 / GLINT_MS as f32;
            (g.lift, g.lifted) = if gone >= 1.0 {
                (Lift::Down, 0.0)
            } else {
                (Lift::Since(since), GLINT_LIFT * (std::f32::consts::PI * gone).sin())
            };
        }
    }

    /// Whether any card is still on its way: the table asks for frames only then.
    pub fn moving(&self) -> bool {
        self.cards
            .values()
            .any(|g| g.lift != Lift::Down || [&g.x, &g.y, &g.w, &g.turned, &g.small].iter().any(|t| t.moving()))
    }

    /// Every card where it is going: another duel, or the page come back to.
    pub fn forget(&mut self) {
        self.cards = HashMap::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::layout::duel_frames::CardLook;

    fn at(x: f32) -> CardFrame {
        CardFrame {
            uid: 4,
            x,
            y: 0.0,
            w: 60.0,
            h: 87.0,
            rotation: 0.0,
            look: CardLook::Face,
            z: 1.0,
            shown: true,
            in_strip: false,
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    /// A card first drawn stands where it is; sent elsewhere it glides there on the easing and stops, and nothing asks for
    /// a frame once it has.
    #[test]
    fn a_card_glides_to_its_new_place_and_stops() {
        let mut g = Glides::default();
        assert!(near(g.aim(&at(10.0), false, false, None).x, 10.0));
        assert!(!g.moving());
        assert!(near(g.aim(&at(110.0), false, false, None).x, 10.0));
        assert!(g.moving());
        g.step(1_000);
        assert!(near(g.aim(&at(110.0), false, false, None).x, 10.0));
        g.step(1_090);
        let half = g.aim(&at(110.0), false, false, None).x;
        assert!((half - (10.0 + 100.0 * ease(0.5))).abs() < 0.001 && half > 60.0 && half < 110.0, "{half}");
        g.step(1_180);
        assert!(near(g.aim(&at(110.0), false, false, None).x, 110.0));
        assert!(!g.moving());
    }

    /// A card in the hand is where the pointer holds it.
    #[test]
    fn a_carried_card_never_glides() {
        let mut g = Glides::default();
        g.aim(&at(10.0), false, false, None);
        assert!(near(g.aim(&at(300.0), true, false, None).x, 300.0));
        assert!(!g.moving());
    }

    /// A card lifts as it goes on the chain and settles; one already there when the table is drawn does not.
    #[test]
    fn a_card_lifts_as_it_activates() {
        let mut g = Glides::default();
        g.aim(&at(10.0), false, false, Some(0));
        assert!(!g.moving());
        g.aim(&at(10.0), false, false, Some(1));
        assert!(g.moving());
        g.step(0);
        g.step(450);
        assert!((g.aim(&at(10.0), false, false, Some(1)).raised - 0.08).abs() < 0.0001);
        g.step(900);
        assert!(!g.moving() && g.aim(&at(10.0), false, false, Some(1)).raised == 0.0);
    }
}
