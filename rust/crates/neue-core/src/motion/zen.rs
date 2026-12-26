//! `core/motion/Zen.kt`: the builder at rest. After three seconds of nothing the interface fades; after ten the deck comes to
//! the middle and floats over its own shadows, and its cards may be picked up and put down anywhere. Where they are put is
//! a picture alone: nothing here touches the deck's order.
//!
//! A card is named by a key, its section and its place ([`key`]). Kotlin's sets and maps here keep an order that reaches an
//! answer (which of two cards never moved is on top, which of two slots as near is taken), so a set is a list with no key
//! twice, and the cards' homes a list in the order the screen's own map gives them ([`Homes`]).
//!
//! Parity lanes: `zen` and `zen-cards`.

use super::lean_pose::LeanPose;
use crate::kotlin::hypot::hypot;
use crate::kotlin::java_hash_map::ints_in_java_order;
use crate::layout::{coerce, float_to_int, max, min, narrow};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// `ZenPhase`: how far into zen the builder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ZenPhase {
    /// Everything stands.
    #[default]
    Awake,
    /// Three seconds idle: everything but the cards fades.
    Quiet,
    /// Ten seconds idle: the deck floats in the middle, and the cards are free to arrange.
    Deep,
}

impl ZenPhase {
    /// The phase's name in Kotlin.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            ZenPhase::Awake => "AWAKE",
            ZenPhase::Quiet => "QUIET",
            ZenPhase::Deep => "DEEP",
        }
    }
}

/// `ZenClock.QUIET_MS`.
pub const QUIET_MS: i64 = 3_000;
/// `ZenClock.DEEP_MS`.
pub const DEEP_MS: i64 = 10_000;

/// `ZenClock.phase(idleMs)`: the phase after so long with nothing done.
#[must_use]
pub fn phase(idle: i64) -> ZenPhase {
    if idle >= DEEP_MS {
        ZenPhase::Deep
    } else if idle >= QUIET_MS {
        ZenPhase::Quiet
    } else {
        ZenPhase::Awake
    }
}

/// `ZenClock.untilNext(idleMs)`: how long until the phase deepens, or `None` once it is as deep as it goes.
#[must_use]
pub fn until_next(idle: i64) -> Option<i64> {
    if idle < QUIET_MS {
        Some(QUIET_MS - idle.max(0))
    } else if idle < DEEP_MS {
        Some(DEEP_MS - idle)
    } else {
        None
    }
}

/// `ZenStage`: what brings the deck front and centre, a scale about its own middle and a move that puts that middle in the
/// window's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZenStage {
    /// The scale.
    pub scale: f32,
    /// The move across.
    pub dx: f32,
    /// The move down.
    pub dy: f32,
}

/// `ZenStage.of`'s `fillWidth`: how much of the window's width the deck fills.
pub const FILL_WIDTH: f32 = 0.72;
/// `ZenStage.of`'s `fillHeight`.
pub const FILL_HEIGHT: f32 = 0.8;

impl ZenStage {
    /// `NONE`: the deck where it is.
    pub const NONE: ZenStage = ZenStage { scale: 1.0, dx: 0.0, dy: 0.0 };

    /// `of(…)`: for a deck of `[left, top, width, height]` in a window of `(width, height)`, filling as much of it as `fill`
    /// says, whichever way it is reached first.
    #[must_use]
    pub fn of(deck: [f32; 4], window: (f32, f32), fill: (f32, f32)) -> ZenStage {
        ZenStage::at_least(deck, window, fill, 0.6)
    }

    /// `of(…, least)`: drawn at no less than `least` of its size, so that wide gaps do not make the cards tiny; a deck that is
    /// itself past the window has no least.
    #[must_use]
    pub fn at_least(deck: [f32; 4], window: (f32, f32), fill: (f32, f32), least: f32) -> ZenStage {
        let [left, top, width, height] = deck;
        if width <= 0.0 || height <= 0.0 || window.0 <= 0.0 || window.1 <= 0.0 {
            return ZenStage::NONE;
        }
        let scale = coerce(min(window.0 * fill.0 / width, window.1 * fill.1 / height), least, 2.2);
        let (cx, cy) = (left + width / 2.0, top + height / 2.0);
        ZenStage { scale, dx: window.0 / 2.0 - cx, dy: window.1 / 2.0 - cy }
    }

    /// `apply(x, y, ox, oy, amount)`: where a point of the deck ends up, `amount` of the way, scaled about `about`.
    #[must_use]
    pub fn apply(&self, (x, y): (f32, f32), about: (f32, f32), amount: f32) -> (f32, f32) {
        let s = 1.0 + (self.scale - 1.0) * amount;
        (about.0 + (x - about.0) * s + self.dx * amount, about.1 + (y - about.1) * s + self.dy * amount)
    }
}

/// `ZenFloat.DRIFT`: the furthest a card drifts, in card widths.
pub const DRIFT: f32 = 0.045;
/// `ZenFloat.SPIN`: the most it turns in its own plane, in degrees.
pub const SPIN: f32 = 1.6;
/// `ZenFloat.LEAN`: the most it leans, in degrees.
pub const LEAN: f32 = 7.0;
/// `ZenFloat.SCALE_LEAN`: the most it leans in the scales' flutter.
pub const SCALE_LEAN: f32 = 3.5;
/// `ZenFloat.SCALE_PERIOD`: the seconds the flutter takes to run through a block.
pub const SCALE_PERIOD: f64 = 5.5;
/// `ZenFloat.SCALE_STEP`: how far behind its neighbour each diagonal lifts, in radians.
pub const SCALE_STEP: f64 = 0.55;

fn wave(seconds: f32, period: f64, at: f64) -> f32 {
    narrow((2.0 * PI * f64::from(seconds) / period + at).sin())
}

/// `ZenFloat.pose(index, seconds)`: a card resting on air by itself, each on its own slow clock, the same every time.
#[must_use]
pub fn pose(index: i32, seconds: f32) -> LeanPose {
    let [a, b, c, d] = [1, 2, 3, 4].map(|k| start(index, k));
    let wave = |period, at| wave(seconds, period, at);
    LeanPose {
        rotation_x: LEAN * 0.7 * wave(9.7, c) + LEAN * 0.3 * wave(5.9, a),
        rotation_y: LEAN * 0.7 * wave(11.3, d) + LEAN * 0.3 * wave(6.7, b),
        lift: 0.02 + 0.012 * wave(8.3, a + b),
        dx: DRIFT * (0.65 * wave(12.1, a) + 0.35 * wave(7.3, d)),
        dy: DRIFT * (0.65 * wave(10.4, b) + 0.35 * wave(6.1, c)),
        spin: SPIN * wave(13.3, c + d),
    }
}

/// `ZenFloat.group(group, seconds)`: a block's one drift, shared by its cards so it keeps its shape; no spin, which would open
/// its seams.
#[must_use]
pub fn group(group: i32, seconds: f32) -> LeanPose {
    let [a, b, c] = [11, 12, 13].map(|k| start(group, k));
    let wave = |period, at| wave(seconds, period, at);
    LeanPose {
        lift: 0.02 + 0.008 * wave(9.1, c),
        dx: DRIFT * (0.7 * wave(12.7, a) + 0.3 * wave(7.9, b)),
        dy: DRIFT * (0.7 * wave(10.9, b) + 0.3 * wave(6.3, c)),
        ..LeanPose::REST
    }
}

/// `ZenFloat.scales(col, row, seconds)`: a block's flutter, corner to corner like scales; the cards of one diagonal together.
#[must_use]
pub fn scales(col: i32, row: i32, seconds: f32) -> LeanPose {
    let w =
        narrow((2.0 * PI * f64::from(seconds) / SCALE_PERIOD - f64::from(col.wrapping_add(row)) * SCALE_STEP).sin());
    LeanPose { rotation_x: SCALE_LEAN * w, rotation_y: -SCALE_LEAN * w, lift: 0.006 * (w + 1.0), ..LeanPose::REST }
}

/// `ZenFloat.inBlock(group, col, row, seconds)`: a card still in its block, the block's drift and the flutter.
#[must_use]
pub fn in_block(home: ZenMembership, seconds: f32) -> LeanPose {
    group(home.group, seconds).plus(&scales(home.col, home.row, seconds))
}

/// `ZenFloat.phase(index, k)`: where in its turn a clock starts, from a fixed hash.
fn start(index: i32, k: i32) -> f64 {
    let mut h = index.wrapping_mul(0x27D4_EB2D).wrapping_add(k.wrapping_mul(0x1656_67B1)).cast_unsigned();
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    f64::from((h >> 1) % 10_000) / 10_000.0 * 2.0 * PI
}

/// `ZenMembership`: a block to float with, and a card's cell in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZenMembership {
    /// The block.
    pub group: i32,
    /// The cell's column.
    pub col: i32,
    /// The cell's row.
    pub row: i32,
}

/// `ZenHome`: where a card stands in the deck at rest, in the window, and the block it floats with there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZenHome {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// Its block.
    pub membership: ZenMembership,
}

/// `Map<Int, ZenHome>`: every card's home, in the order the map is walked.
#[derive(Debug, Clone, Default)]
pub struct Homes {
    order: Vec<i32>,
    homes: BTreeMap<i32, ZenHome>,
}

impl Homes {
    /// The homes given, a key given twice kept where it first stood with the last home it was given.
    #[must_use]
    pub fn new(all: impl IntoIterator<Item = (i32, ZenHome)>) -> Self {
        let mut made = Homes::default();
        for (key, home) in all {
            if made.homes.insert(key, home).is_none() {
                made.order.push(key);
            }
        }
        made
    }

    /// The homes in the order a `HashMap` they were put in walks them.
    #[must_use]
    pub fn in_java_order(all: Vec<(i32, ZenHome)>) -> Self {
        Self::new(ints_in_java_order(all))
    }

    /// A card's home.
    #[must_use]
    pub fn get(&self, key: i32) -> Option<&ZenHome> {
        self.homes.get(&key)
    }

    /// Every card, in the map's order.
    pub fn iter(&self) -> impl Iterator<Item = (i32, &ZenHome)> {
        self.order.iter().filter_map(|key| Some((*key, self.homes.get(key)?)))
    }
}

/// `ZenArrangement`: where the cards have been put in deep zen, as offsets from their places in the deck, in the deck's own
/// pixels. Leaving zen draws every card home, and coming back puts them where they were left, until [`ZenArrangement::reset`].
#[derive(Debug, Clone, Default)]
pub struct ZenArrangement {
    moved: BTreeMap<i32, (f32, f32)>,
    order: BTreeMap<i32, i32>,
    joined: BTreeMap<i32, ZenMembership>,
    version: i32,
}

/// `ZenArrangement.key(section, index)`: a card's name, unique while a section holds under a thousand.
#[must_use]
pub fn key(section: i32, index: i32) -> i32 {
    section * 1_000 + index
}

impl ZenArrangement {
    /// `membershipOf(key, home)`: the block a card floats with: the one it was put down beside, else its own.
    #[must_use]
    pub fn membership_of(&self, key: i32, home: ZenMembership) -> ZenMembership {
        self.joined.get(&key).copied().unwrap_or(home)
    }

    fn forget(&mut self, key: i32) {
        self.moved.remove(&key);
        self.order.remove(&key);
        self.joined.remove(&key);
    }

    /// `drop(key, homes)`: a card let go: home if it is near its slot, flush beside another if it is near one's edge, else
    /// where it was left ([`snap`]).
    pub fn drop(&mut self, key: i32, homes: &Homes) -> Snap {
        let result = snap(key, self, homes);
        match result {
            Snap::Home => self.forget(key),
            Snap::Beside { dx, dy, membership, .. } => {
                self.moved.insert(key, (dx, dy));
                self.joined.insert(key, membership);
            }
            Snap::Free => {
                self.joined.remove(&key);
            }
        }
        self.version += 1;
        result
    }

    /// `isMoved(key)`: whether a card has been picked up and put down.
    #[must_use]
    pub fn is_moved(&self, key: i32) -> bool {
        self.moved.contains_key(&key)
    }

    /// `version`: how many times the arrangement has changed.
    #[must_use]
    pub fn version(&self) -> i32 {
        self.version
    }

    /// `isEmpty`: whether every card is at home.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.moved.is_empty()
    }

    /// `offsetOf(key)`.
    #[must_use]
    pub fn offset_of(&self, key: i32) -> (f32, f32) {
        self.moved.get(&key).copied().unwrap_or((0.0, 0.0))
    }

    /// `layerOf(key)`: where a card lies in the pile: 0 for one never moved, higher for one put down later.
    #[must_use]
    pub fn layer_of(&self, key: i32) -> i32 {
        self.order.get(&key).copied().unwrap_or(0)
    }

    /// `move(key, dx, dy)`: a card moved, and brought to the top.
    pub fn shift(&mut self, key: i32, dx: f32, dy: f32) {
        let (x, y) = self.offset_of(key);
        self.moved.insert(key, (x + dx, y + dy));
        self.version += 1;
        self.order.insert(key, self.version);
    }

    /// `moveAll(keys, dx, dy)`: cards moved as one, brought to the top in the order they already lay in.
    pub fn shift_all(&mut self, keys: &[i32], dx: f32, dy: f32) {
        let mut keys = keys.to_vec();
        keys.sort_by_key(|key| self.layer_of(*key));
        for key in keys {
            self.shift(key, dx, dy);
        }
    }

    /// `dropAll(keys, anchor, homes)`: cards carried as one by `anchor`, let go together ([`snap_all`]); one alone is let go
    /// as [`ZenArrangement::drop`] lets it go.
    pub fn drop_all(&mut self, keys: &[i32], anchor: i32, homes: &Homes) -> SnapAll {
        let group = distinct(keys);
        if group.len() <= 1 {
            let key = group.first().copied().unwrap_or(anchor);
            return match self.drop(key, homes) {
                Snap::Home => SnapAll::Home,
                Snap::Free => SnapAll::Free(Vec::new()),
                Snap::Beside { target, membership, .. } => {
                    SnapAll::Beside { target, dx: 0.0, dy: 0.0, memberships: vec![(key, membership)] }
                }
            };
        }
        let result = snap_all(&group, anchor, self, homes);
        match &result {
            SnapAll::Home => group.iter().for_each(|key| self.forget(*key)),
            SnapAll::Beside { dx, dy, memberships, .. } => {
                for key in &group {
                    let (x, y) = self.offset_of(*key);
                    self.moved.insert(*key, (x + dx, y + dy));
                }
                self.joined.extend(memberships.iter().copied());
            }
            SnapAll::Free(memberships) => self.joined.extend(memberships.iter().copied()),
        }
        self.version += 1;
        result
    }

    /// `blockOf(key, homes)`: every card floating in a card's block as it now stands, which a double-click picks out.
    #[must_use]
    pub fn block_of(&self, key: i32, homes: &Homes) -> Vec<i32> {
        let Some(home) = homes.get(key) else { return vec![key] };
        let group = self.membership_of(key, home.membership).group;
        let mut block: Vec<i32> =
            homes.iter().filter(|(k, h)| self.membership_of(*k, h.membership).group == group).map(|(k, _)| k).collect();
        if !block.contains(&key) {
            block.push(key);
        }
        block
    }

    /// `reset()`: every card back in its slot.
    pub fn reset(&mut self) {
        if self.moved.is_empty() {
            return;
        }
        self.moved.clear();
        self.order.clear();
        self.joined.clear();
        self.version += 1;
    }
}

fn distinct(keys: &[i32]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for key in keys {
        if !out.contains(key) {
            out.push(*key);
        }
    }
    out
}

/// `ZenSnap.RADIUS`: how near, as a fraction of the card's width, counts as reaching a slot.
pub const RADIUS: f32 = 0.35;

/// `ZenSnap.Result`: where a card let go settles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Snap {
    /// Back in its own slot.
    Home,
    /// Where it was put.
    Free,
    /// Flush against another card, and in its block from now on.
    Beside {
        /// The card it is against.
        target: i32,
        /// Its offset from its own slot, across.
        dx: f32,
        /// And down.
        dy: f32,
        /// Its cell in that card's block.
        membership: ZenMembership,
    },
}

/// `ZenSnap.GroupResult`: where cards let go together settle.
#[derive(Debug, Clone, PartialEq)]
pub enum SnapAll {
    /// Every one of them back in its slot.
    Home,
    /// Where they were put, one block, each with its cell.
    Free(Vec<(i32, ZenMembership)>),
    /// Moved together until one of them stands flush against a card outside them, and in its block.
    Beside {
        /// The card they are against.
        target: i32,
        /// How far they moved, across.
        dx: f32,
        /// And down.
        dy: f32,
        /// Each one's cell in that card's block.
        memberships: Vec<(i32, ZenMembership)>,
    },
}

/// `kotlin.math.hypot` on two floats: the double's, narrowed.
fn distance(x: f32, y: f32) -> f32 {
    narrow(hypot(f64::from(x), f64::from(y)))
}

/// Where a card is drawn now, before zen's own transform.
fn drawn(key: i32, home: &ZenHome, arrangement: &ZenArrangement) -> (f32, f32) {
    let (dx, dy) = arrangement.offset_of(key);
    (home.x + dx, home.y + dy)
}

/// How many whole cards lie between two places.
fn cells(apart: f32, card: f32) -> i32 {
    float_to_int((apart / card).round_ties_even())
}

/// `ZenSnap.snapAll(keys, anchor, arrangement, homes)`: where cards let go together settle, asked of them as a whole.
#[must_use]
pub fn snap_all(keys: &[i32], anchor: i32, arrangement: &ZenArrangement, homes: &Homes) -> SnapAll {
    let members: Vec<(i32, &ZenHome)> = keys.iter().filter_map(|k| Some((*k, homes.get(*k)?))).collect();
    let Some(first) = members.first() else { return SnapAll::Free(Vec::new()) };
    let near_home = |(k, home): &(i32, &ZenHome)| {
        let (dx, dy) = arrangement.offset_of(*k);
        distance(dx, dy) < RADIUS * home.width
    };
    if members.iter().all(near_home) {
        return SnapAll::Home;
    }
    let others: Vec<(i32, &ZenHome, (f32, f32))> = homes
        .iter()
        .filter(|(k, _)| !keys.contains(k))
        .map(|(k, home)| (k, home, drawn(k, home, arrangement)))
        .collect();
    let mut nearest = RADIUS * members.iter().map(|(_, h)| h.width).fold(first.1.width, min);
    let mut best = None;
    for (m, mine) in &members {
        let (px, py) = drawn(*m, mine, arrangement);
        for (other, target, (qx, qy)) in &others {
            let slots =
                [(qx + target.width, *qy), (qx - mine.width, *qy), (*qx, qy + target.height), (*qx, qy - mine.height)];
            for (sx, sy) in slots {
                let d = distance(px - sx, py - sy);
                if d >= nearest {
                    continue;
                }
                let (dx, dy) = (sx - px, sy - py);
                // All of them, moved by that much, must lie on nothing outside them.
                let blocked = members.iter().any(|(k, h)| {
                    let (kx, ky) = drawn(*k, h, arrangement);
                    others.iter().any(|(_, _, (ox, oy))| {
                        (ox - (kx + dx)).abs() < h.width / 2.0 && (oy - (ky + dy)).abs() < h.height / 2.0
                    })
                });
                if blocked {
                    continue;
                }
                let their = arrangement.membership_of(*other, target.membership);
                let memberships = members.iter().map(|(k, h)| {
                    let (kx, ky) = drawn(*k, h, arrangement);
                    let col = their.col.wrapping_add(cells(kx + dx - qx, target.width));
                    let row = their.row.wrapping_add(cells(ky + dy - qy, target.height));
                    (*k, ZenMembership { group: their.group, col, row })
                });
                nearest = d;
                best = Some(SnapAll::Beside { target: *other, dx, dy, memberships: memberships.collect() });
            }
        }
    }
    if let Some(best) = best {
        return best;
    }
    // Free: one block, the carrying card's, with every cell measured from it.
    let (lead, home) = members.iter().find(|(k, _)| *k == anchor).unwrap_or(first);
    let theirs = arrangement.membership_of(*lead, home.membership);
    let (ax, ay) = drawn(*lead, home, arrangement);
    let cell = |(k, h): &(i32, &ZenHome)| {
        let (kx, ky) = drawn(*k, h, arrangement);
        let col = theirs.col.wrapping_add(cells(kx - ax, home.width));
        let row = theirs.row.wrapping_add(cells(ky - ay, home.height));
        (*k, ZenMembership { group: theirs.group, col, row })
    };
    SnapAll::Free(members.iter().map(cell).collect())
}

/// `ZenSnap.snap(key, arrangement, homes)`: where one card let go settles: home, flush beside another, or where it is.
#[must_use]
pub fn snap(key: i32, arrangement: &ZenArrangement, homes: &Homes) -> Snap {
    let Some(home) = homes.get(key) else { return Snap::Free };
    let (ox, oy) = arrangement.offset_of(key);
    let mut nearest = RADIUS * home.width;
    if distance(ox, oy) < nearest {
        return Snap::Home;
    }
    let (px, py) = (home.x + ox, home.y + oy);
    let others: Vec<(i32, &ZenHome, (f32, f32))> =
        homes.iter().filter(|(k, _)| *k != key).map(|(k, h)| (k, h, drawn(k, h, arrangement))).collect();
    let mut best = Snap::Free;
    for (other, target, (qx, qy)) in &others {
        let slots = [
            (qx + target.width, *qy, (1, 0)),
            (qx - home.width, *qy, (-1, 0)),
            (*qx, qy + target.height, (0, 1)),
            (*qx, qy - home.height, (0, -1)),
        ];
        for (sx, sy, step) in slots {
            let d = distance(px - sx, py - sy);
            if d >= nearest {
                continue;
            }
            // A slot another card already fills is not a slot.
            let taken = others.iter().any(|(k, _, (x, y))| {
                k != other && (x - sx).abs() < home.width / 2.0 && (y - sy).abs() < home.height / 2.0
            });
            if taken {
                continue;
            }
            let their = arrangement.membership_of(*other, target.membership);
            nearest = d;
            best = Snap::Beside {
                target: *other,
                dx: sx - home.x,
                dy: sy - home.y,
                membership: ZenMembership {
                    group: their.group,
                    col: their.col.wrapping_add(step.0),
                    row: their.row.wrapping_add(step.1),
                },
            };
        }
    }
    best
}

/// `ZenPick.rectOf(…)`: a card's rectangle on the screen in full zen, as left, top, right, bottom. The float's drift is left
/// out: it is never the difference between two cards.
#[must_use]
pub fn rect_of(
    key: i32,
    homes: &Homes,
    arrangement: &ZenArrangement,
    stage: &ZenStage,
    about: (f32, f32),
) -> Option<[f32; 4]> {
    let home = homes.get(key)?;
    let at = drawn(key, home, arrangement);
    let first = stage.apply(at, about, 1.0);
    let last = stage.apply((at.0 + home.width, at.1 + home.height), about, 1.0);
    Some([first.0, first.1, last.0, last.1])
}

/// `ZenPick.at(…)`: the card drawn on top at a point, or `None` for the table.
#[must_use]
pub fn card_at(
    (x, y): (f32, f32),
    homes: &Homes,
    arrangement: &ZenArrangement,
    stage: &ZenStage,
    about: (f32, f32),
) -> Option<i32> {
    let under = |k: &i32| {
        rect_of(*k, homes, arrangement, stage, about).is_some_and(|[l, t, r, b]| x >= l && x < r && y >= t && y < b)
    };
    homes.iter().map(|(k, _)| k).filter(under).max_by_key(|k| (arrangement.layer_of(*k), *k))
}

/// `ZenPick.within(…)`: every card a box from one point to another touches, dragged either way.
#[must_use]
pub fn within(
    from: (f32, f32),
    to: (f32, f32),
    homes: &Homes,
    arrangement: &ZenArrangement,
    stage: &ZenStage,
    about: (f32, f32),
) -> Vec<i32> {
    let (l, r) = (min(from.0, to.0), max(from.0, to.0));
    let (t, b) = (min(from.1, to.1), max(from.1, to.1));
    let touched = |k: &i32| {
        rect_of(*k, homes, arrangement, stage, about).is_some_and(|c| c[0] < r && c[2] > l && c[1] < b && c[3] > t)
    };
    homes.iter().map(|(k, _)| k).filter(touched).collect()
}

/// `ZenPick.combine(current, hits, additive)`: a box let go over cards: added to what is picked out, or in its place.
#[must_use]
pub fn combine(current: &[i32], hits: &[i32], additive: bool) -> Vec<i32> {
    if additive { distinct(&[current, hits].concat()) } else { distinct(hits) }
}

/// `ZenPick.toggle(current, key)`: a card put in if it was out, and taken out if it was in.
#[must_use]
pub fn toggle(current: &[i32], key: i32) -> Vec<i32> {
    if current.contains(&key) { current.iter().copied().filter(|k| *k != key).collect() } else { with(current, key) }
}

fn with(current: &[i32], key: i32) -> Vec<i32> {
    distinct(&[current, &[key]].concat())
}

/// `ZenPick.BOX_SLOP`: a box smaller than this, in pixels, was a click on the table.
pub const BOX_SLOP: f32 = 4.0;

/// `ZenGestures.click(selection, key, shift)`: a card pressed: picked out alone, or, again, nothing; with Shift, put in or
/// taken out.
#[must_use]
pub fn click(selection: &[i32], key: i32, shift: bool) -> Vec<i32> {
    if shift {
        toggle(selection, key)
    } else if selection == [key] {
        Vec::new()
    } else {
        vec![key]
    }
}

/// `ZenGestures.doubleClick(selection, block, shift)`: a card's whole block picked out, or with Shift added.
#[must_use]
pub fn double_click(selection: &[i32], block: &[i32], shift: bool) -> Vec<i32> {
    combine(selection, block, shift)
}

/// `ZenGestures.carried(selection, key, shift)`: what a press that becomes a carry takes with it.
#[must_use]
pub fn carried(selection: &[i32], key: i32, shift: bool) -> Vec<i32> {
    if shift {
        with(selection, key)
    } else if selection.contains(&key) {
        selection.to_vec()
    } else {
        vec![key]
    }
}

/// `ZenGestures.selectionWhileCarrying(selection, key, shift)`: what stays picked out while it is carried and after.
#[must_use]
pub fn selection_while_carrying(selection: &[i32], key: i32, shift: bool) -> Vec<i32> {
    if shift {
        with(selection, key)
    } else if selection.contains(&key) {
        selection.to_vec()
    } else {
        Vec::new()
    }
}

/// `ZenGestures.tableClick(selection, shift)`: a click on the table lets go of everything, unless Shift is held.
#[must_use]
pub fn table_click(selection: &[i32], shift: bool) -> Vec<i32> {
    if shift { selection.to_vec() } else { Vec::new() }
}

/// `ZenShadow`: the shadow a floating card casts on the table, from a light up and to the left, in card widths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZenShadow {
    /// How far it falls to the right.
    pub dx: f32,
    /// And down.
    pub dy: f32,
    /// How soft its edge is.
    pub blur: f32,
    /// How dark it is.
    pub alpha: f32,
}

/// `ZenShadow.REST_LIFT`: a card resting at the float's own height.
pub const REST_LIFT: f32 = 0.02;

impl ZenShadow {
    /// `of(lift)`: the higher the card, the further its shadow falls, the softer and the fainter.
    #[must_use]
    pub fn of(lift: f32) -> ZenShadow {
        let h = coerce(0.10 + lift * 3.2, 0.06, 0.6);
        ZenShadow { dx: h * 0.35, dy: h * 0.55, blur: 0.04 + h * 0.35, alpha: coerce(0.34 - h * 0.28, 0.12, 0.34) }
    }
}

/// `ZenCorner.WIDTH`: the corner deep zen's buttons come out in, a reach and not a pixel hunt.
pub const CORNER_WIDTH: f32 = 440.0;
/// `ZenCorner.HEIGHT`.
pub const CORNER_HEIGHT: f32 = 180.0;

/// `ZenCorner.reaches(x, y, windowWidth, windowHeight, row)`: whether a pointer is in the window's bottom right corner, which
/// is at least as wide as the `row` of buttons once they are out.
#[must_use]
pub fn corner_reaches((x, y): (f32, f32), window: (f32, f32), row: f32) -> bool {
    let width = max(CORNER_WIDTH, row);
    window.0 > 0.0
        && window.1 > 0.0
        && x >= window.0 - width
        && y >= window.1 - CORNER_HEIGHT
        && x <= window.0
        && y <= window.1
}
