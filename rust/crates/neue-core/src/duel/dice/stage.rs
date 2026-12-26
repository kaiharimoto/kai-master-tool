//! `core/duel/dice/DiceStage.kt`: where the dice and the coin stand on the drawn table, and how they are seen.
//!
//! Each seat's arena ([`super::sim`]) is laid over that seat's own field at one scale, the far seat's turned half round, so
//! a throw is the same throw drawn on either side. The camera ([`DiceStage::project`]) looks down from above the person's
//! own side: what lies on the table is drawn exactly where the table is, and what is above it larger and leaning away.
//!
//! Parity lane: `duel-dice-stage`.
#![allow(clippy::many_single_char_names)] // Kotlin's own names for a point and what turns it.

use super::math::V3;
use super::sim::{ARENA_D, ARENA_W, COIN_R, INNER};
use crate::duel::action::Zone;
use crate::duel::state::{PileKind, ZoneKind};
use crate::layout::duel_layout::{DuelLayout, DuelSpot};
use crate::layout::narrow;
use crate::layout::slot::Slot;

/// `Arena`: one seat's arena on the table: its corner, the scale (a die's edge on the table), whether it is turned round,
/// and where the opening roll's two dice rest.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Arena {
    pub seat: i32,
    pub left: f32,
    pub top: f32,
    pub scale: f32,
    pub turned: bool,
    pub rest: [V3; 2],
}

/// `Seen`: a point of the table drawn: where on the screen, and how much larger than on the table.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Seen {
    pub x: f32,
    pub y: f32,
    pub k: f32,
}

/// `Home`: where a seat's own die and coin are kept between throws: their middles, and a die's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Home {
    pub seat: i32,
    pub die: (f32, f32),
    pub coin: (f32, f32),
    pub size: f32,
}

impl Home {
    /// `coinRadius`, on the table.
    #[must_use]
    pub fn coin_radius(&self) -> f32 {
        narrow(COIN_R * f64::from(self.size))
    }

    /// `onDie(x, y)`: whether a press is on the die, a little grown to take a finger.
    #[must_use]
    pub fn on_die(&self, x: f32, y: f32) -> bool {
        (x - self.die.0).abs() <= self.size * 0.75 && (y - self.die.1).abs() <= self.size * 0.75
    }

    /// `onCoin(x, y)`.
    #[must_use]
    pub fn on_coin(&self, x: f32, y: f32) -> bool {
        let (dx, dy) = (x - self.coin.0, y - self.coin.1);
        let r = self.coin_radius() + self.size * 0.2;
        dx * dx + dy * dy <= r * r
    }

    /// `target(coin)`: where a carried die or coin is let go to put it back.
    #[must_use]
    pub fn target(&self, coin: bool) -> Slot {
        let (x, y) = if coin { self.coin } else { self.die };
        let half = if coin { self.coin_radius() + self.size * 0.2 } else { self.size * 0.8 };
        Slot { left: x - half, top: y - half, width: 2.0 * half, height: 2.0 * half }
    }

    /// `over(coin, x, y)`: whether a die or coin carried there is let go onto its home.
    #[must_use]
    pub fn over(&self, coin: bool, x: f32, y: f32) -> bool {
        self.target(coin).contains(x, y)
    }
}

/// `DiceStage`: the arenas, the homes and the eye over one laid table.
#[derive(Debug, Clone, PartialEq)]
pub struct DiceStage {
    eye: V3,
    arenas: [Option<Arena>; 2],
    homes: [Option<Home>; 2],
    /// `drawnAcross`: how deep the table is drawn past each seat's field, in its arena's die edges.
    across: [Option<f64>; 2],
}

/// The place of a seat's own field a spot is, its Extra Monster Zones and its banished cards aside.
fn on_field(spot: DuelSpot, of: impl Fn(i32) -> bool) -> bool {
    match spot {
        DuelSpot::Zone(z) => of(z.seat) && z.kind != ZoneKind::Emz,
        DuelSpot::Pile(seat, kind) => of(seat) && kind != PileKind::Banished,
        _ => false,
    }
}

fn edge(slots: &[Slot], of: impl Fn(&Slot) -> f32, better: fn(f32, f32) -> f32) -> f32 {
    slots.iter().map(of).reduce(better).unwrap_or_default()
}

impl DiceStage {
    /// The dice's places on a laid table.
    #[must_use]
    pub fn new(layout: &DuelLayout) -> Self {
        let eye =
            V3::of(f64::from(layout.field.center_x()), f64::from(layout.height * 1.3), f64::from(layout.height * 1.6));
        let arenas = [0, 1].map(|seat| arena_for(layout, seat));
        let homes = arenas.map(|a| a.and_then(|a| home_for(layout, &a)));
        let across = arenas.map(|a| a.map(|a| across_for(layout, &a)));
        Self { eye, arenas, homes, across }
    }

    /// `eye`: over the person's side, beyond the bottom edge, well above the table.
    #[must_use]
    pub fn eye(&self) -> V3 {
        self.eye
    }

    /// `arena(seat)`.
    #[must_use]
    pub fn arena(&self, seat: i32) -> Option<Arena> {
        of(&self.arenas, seat)
    }

    /// `home(seat)`.
    #[must_use]
    pub fn home(&self, seat: i32) -> Option<Home> {
        of(&self.homes, seat)
    }

    /// `shown(seat, p, reach)`: a table throw's point where this window draws it: on the thrower's field as it is, past it
    /// its depth folded onto the table drawn there.
    #[must_use]
    pub fn shown(&self, seat: i32, p: V3, reach: f64) -> V3 {
        if p.y >= 0.0 { p } else { V3 { y: p.y * self.fold(seat, reach), ..p } }
    }

    /// `unshown(seat, p, reach)`: [`Self::shown`] undone.
    #[must_use]
    pub fn unshown(&self, seat: i32, p: V3, reach: f64) -> V3 {
        if p.y >= 0.0 { p } else { V3 { y: p.y / self.fold(seat, reach), ..p } }
    }

    /// Only ever a squeeze: a throw that fits what is drawn is drawn where it lies.
    fn fold(&self, seat: i32, reach: f64) -> f64 {
        let Some(drawn) = of(&self.across, seat) else { return 1.0 };
        let k = drawn / if reach < 1.0 { 1.0 } else { reach };
        if k > 1.0 { 1.0 } else { k }
    }

    /// `toTable(seat, p)`: a point of the seat's arena on the table, its height with it.
    #[must_use]
    pub fn to_table(&self, seat: i32, p: V3) -> V3 {
        self.arena(seat).map_or(p, |a| to_table(&a, p))
    }

    /// `dirToTable(seat, d)`: a direction in the seat's arena, turned with it.
    #[must_use]
    pub fn dir_to_table(&self, seat: i32, d: V3) -> V3 {
        if self.arena(seat).is_some_and(|a| a.turned) { V3::of(-d.x, -d.y, d.z) } else { d }
    }

    /// `under(seat, x, y, height)`: where on the seat's arena, at that height, a die is that is drawn under the pointer.
    #[must_use]
    pub fn under(&self, seat: i32, x: f32, y: f32, height: f64) -> V3 {
        let Some(a) = self.arena(seat) else { return V3::default() };
        let z = height * f64::from(a.scale);
        // Unprojected: on the picture plane at that height, the table's point is pulled toward the eye.
        let f = (self.eye.z - z) / self.eye.z;
        let tx = self.eye.x + (f64::from(x) - self.eye.x) * f;
        let ty = self.eye.y + (f64::from(y) - self.eye.y) * f;
        V3 { z: height, ..to_arena(&a, narrow(tx), narrow(ty)) }
    }

    /// `velocity(seat, vx, vy, height)`: a pointer's speed on the screen as a speed in the seat's arena.
    #[must_use]
    pub fn velocity(&self, seat: i32, vx: f32, vy: f32, height: f64) -> V3 {
        let Some(a) = self.arena(seat) else { return V3::default() };
        let scale = f64::from(a.scale);
        let f = (self.eye.z - height * scale) / self.eye.z / scale;
        let v = V3::of(f64::from(vx) * f, f64::from(vy) * f, 0.0);
        if a.turned { V3::of(-v.x, -v.y, 0.0) } else { v }
    }

    /// `project(p)`: where a point of the table is drawn.
    #[must_use]
    pub fn project(&self, p: V3) -> Seen {
        let eye = self.eye;
        let down = eye.z - p.z;
        let k = eye.z / if down < 1.0 { 1.0 } else { down };
        Seen { x: narrow(eye.x + (p.x - eye.x) * k), y: narrow(eye.y + (p.y - eye.y) * k), k: narrow(k) }
    }

    /// `faces(at, n)`: whether a face at a point of the table, looking along `n`, looks to the eye.
    #[must_use]
    pub fn faces(&self, at: V3, n: V3) -> bool {
        n.dot(self.eye.minus(at)) > 0.0
    }
}

fn of<T: Copy>(seats: &[Option<T>; 2], seat: i32) -> Option<T> {
    usize::try_from(seat).ok().and_then(|i| seats.get(i).copied().flatten())
}

fn arena_for(layout: &DuelLayout, seat: i32) -> Option<Arena> {
    let slots: Vec<Slot> =
        layout.spots.iter().filter(|(spot, _)| on_field(*spot, |s| s == seat)).map(|(_, slot)| *slot).collect();
    if slots.is_empty() {
        return None;
    }
    let (left, top) = (edge(&slots, |s| s.left, f32::min), edge(&slots, |s| s.top, f32::min));
    let width = edge(&slots, Slot::right, f32::max) - left;
    let height = edge(&slots, Slot::bottom, f32::max) - top;
    let (across, deep) = (narrow(ARENA_W), narrow(ARENA_D));
    let scale = (width / across).min(height / deep);
    let base = Arena {
        seat,
        left: left + (width - scale * across) / 2.0,
        top: top + (height - scale * deep) / 2.0,
        scale,
        turned: layout.two_sided && seat != layout.bottom,
        rest: [V3::ZERO; 2],
    };
    // On the Spell & Trap row, in front of the hand, in its middle.
    let at = layout
        .zone(Zone { seat, kind: ZoneKind::Spell, index: 2 })
        .map_or(V3::of(ARENA_W / 2.0, ARENA_D * 0.75, 0.0), |m| to_arena(&base, m.center_x(), m.center_y()));
    Some(Arena { rest: [V3::of(at.x - 0.8, at.y, 0.5), V3::of(at.x + 0.8, at.y, 0.5)], ..base })
}

/// `homeFor`: beside the Extra Deck on its outer side, stacked, the coin nearer the middle; where the window leaves no room
/// there, in the hand's band at the Extra Deck's end.
fn home_for(layout: &DuelLayout, a: &Arena) -> Option<Home> {
    let (seat, size, far) = (a.seat, a.scale, a.turned);
    let ed = layout.pile(seat, PileKind::Extra)?;
    let coin_w = narrow(2.0 * COIN_R) * size;
    let pad = if layout.gap < 6.0 { 6.0 } else { layout.gap };
    let toward: f32 = if far { 1.0 } else { -1.0 };
    let step = size * 0.95;
    let beside = |x: f32| {
        let y = ed.center_y();
        Home { seat, die: (x, y - toward * step), coin: (x, y + toward * step), size }
    };
    if far {
        let score = layout.score.iter().flatten().map(Slot::right).reduce(f32::max).unwrap_or(0.0);
        let start = ed.right().max(layout.phases.right()).max(score);
        let bound = layout.log.filter(|l| l.left >= start).map_or(layout.width, |l| l.left);
        if bound - start >= coin_w + 2.0 * pad {
            return Some(beside(start + pad + coin_w / 2.0));
        }
    } else {
        let bound = layout.inspector.map(|i| i.right()).filter(|right| *right <= ed.left).unwrap_or(0.0);
        if ed.left - bound >= coin_w + 2.0 * pad {
            return Some(beside(ed.left - pad - coin_w / 2.0));
        }
    }
    let half = coin_w / 2.0;
    let y = if far {
        let y = ed.top - pad - half;
        if y < half { half } else { y }
    } else {
        let (y, most) = (ed.bottom() + pad + half, layout.height - half);
        if y > most { most } else { y }
    };
    let dx = size * 0.95;
    // Kept inside the window: on a phone the Extra Deck stands against its edge.
    let margin = half + pad;
    let low = dx + margin;
    let high = layout.width - dx - margin;
    let high = if high < low { low } else { high };
    let middle = ed.center_x();
    let centre = if middle < low {
        low
    } else if middle > high {
        high
    } else {
        middle
    };
    let turn: f32 = if far { -1.0 } else { 1.0 };
    Some(Home { seat, die: (centre + dx * turn, y), coin: (centre - dx * turn, y), size })
}

/// `acrossFor`: to the other seat's far edge when both sides are drawn, else to the shared row's.
fn across_for(layout: &DuelLayout, a: &Arena) -> f64 {
    let boxes = |wanted: &dyn Fn(DuelSpot) -> bool| -> Vec<Slot> {
        layout.spots.iter().filter(|(spot, _)| wanted(*spot)).map(|(_, slot)| *slot).collect()
    };
    let theirs = boxes(&|spot| on_field(spot, |s| s != a.seat));
    let beyond = if layout.two_sided && !theirs.is_empty() {
        theirs
    } else {
        boxes(&|spot| spot == DuelSpot::Chain || matches!(spot, DuelSpot::Zone(z) if z.kind == ZoneKind::Emz))
    };
    let far = beyond
        .iter()
        .flat_map(|s| [s.top, s.bottom()].map(|y| to_arena(a, s.center_x(), y).y))
        .reduce(f64::min)
        .map(|y| -y);
    far.map_or(INNER, |far| if far < 1.0 { 1.0 } else { far })
}

fn to_table(a: &Arena, p: V3) -> V3 {
    let s = f64::from(a.scale);
    let x = if a.turned { ARENA_W - p.x } else { p.x };
    let y = if a.turned { ARENA_D - p.y } else { p.y };
    V3::of(f64::from(a.left) + x * s, f64::from(a.top) + y * s, p.z * s)
}

fn to_arena(a: &Arena, x: f32, y: f32) -> V3 {
    let s = f64::from(a.scale);
    let (ax, ay) = (f64::from(x - a.left) / s, f64::from(y - a.top) / s);
    if a.turned { V3::of(ARENA_W - ax, ARENA_D - ay, 0.0) } else { V3::of(ax, ay, 0.0) }
}

/// The room a two-seat table's throw is folded onto is never more than it can cross.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::dice::sim::ACROSS;
    use crate::layout::duel_frames::held;
    use crate::layout::duel_layout::{Asked, HAND_CUT, solve};
    use crate::layout::form_factor::FormFactor;

    #[test]
    fn a_throw_across_never_leaves_the_table_drawn() {
        for (width, height, form) in [(1920.0, 1080.0, FormFactor::Desk), (411.0, 830.0, FormFactor::Phone)] {
            let l = solve(&Asked {
                width,
                height,
                two_sided: true,
                form,
                bottom: 0,
                want_rails: true,
                column: false,
                cut: HAND_CUT,
            });
            let stage = DiceStage::new(&l);
            for seat in 0..2 {
                let at = stage.to_table(seat, stage.shown(seat, V3::of(10.0, -ACROSS, 0.0), ACROSS));
                assert!(at.y >= -0.5 && at.y <= f64::from(l.height) + 0.5, "{at:?} is off a table {height} high");
            }
        }
    }

    /// On a phone the die and the coin lie at the hand's own end, and a hand standing whole there leaves them their room.
    #[test]
    fn a_whole_hand_is_clear_of_the_die_and_the_coin() {
        for (width, height) in
            [(360.0, 640.0), (390.0, 600.0), (411.0, 760.0), (360.0, 560.0), (744.0, 256.0), (858.0, 280.0)]
        {
            let form = FormFactor::Phone;
            let asked =
                Asked { width, height, two_sided: false, form, bottom: 0, want_rails: true, column: false, cut: 0.0 };
            let l = solve(&asked);
            let home = DiceStage::new(&l).home(0).expect("a home");
            if home.die.1 < l.field.bottom() {
                continue; // Beside the field, and nowhere near the hand.
            }
            let band = l.pile(0, PileKind::Hand).expect("a hand");
            for n in 1..=7 {
                let first = held(n, band, l.hand_card, None, false)[0].0;
                let die = home.die.0 + home.size / 2.0;
                assert!(
                    first.left >= die && band.right() <= l.width,
                    "{n} at {width} by {height}: {} {die}",
                    first.left
                );
            }
        }
    }
}
