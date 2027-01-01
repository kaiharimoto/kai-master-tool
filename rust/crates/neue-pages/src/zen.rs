//! Zen (`zen/Zen.kt`, `ZenClockwork.kt`, `WindowPointer.kt`): the builder at rest in immersive mode. Three seconds idle and
//! everything but the cards fades; ten, and the deck comes to the middle of the window and floats over its own shadows,
//! each group a block that keeps its shape. **The cards are the garden**: the pointer picks any of them up and puts it down
//! anywhere, a picture alone, and only a key brings the builder back.
//!
//! What moves is [`ZenLayer`], read as the page is painted and nowhere else, so a deck that floats lays nothing out.
//! [`Zen`] is the clock and the hands. **Faded is not gone**: from the moment zen is deep nothing but the cards and the
//! corner answers the pointer, and chrome that has faded away is neither drawn, pressed nor read.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use neue_core::input::desk_mouse::DOUBLE_CLICK_MS;
use neue_core::kotlin::java_hash_map::JavaHash;
use neue_core::layout::group_pieces::PieceLayout;
use neue_core::model::deck::DeckSection;
use neue_core::motion::desk_lean::{self, LeanField};
use neue_core::motion::lean_pose::{LeanPose, MAX_DEGREES};
use neue_core::motion::zen::{self as motion, Homes, ZenArrangement, ZenHome, ZenMembership, ZenPhase, ZenStage};
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Fade, Layer, Modifier, Node, Painter, Rect, Same, Seen, Through, kotlin_round};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::{Canvas, M44, Picture};

use crate::desk::Outcome;
use crate::faces::Slot;
use crate::feel::{Event, felt};
use crate::fingers::FingerPhase;
use crate::foil;
use crate::groups::Placer;
use crate::light::Lights;
use crate::motion::{ease, gone};
use crate::shell::{App, PageId};

/// Zen's fades, in milliseconds: a breath in, a longer one for the deck to come forward, and back a little slower, the
/// chrome a moment after the deck.
const ZEN_IN: i64 = 1_400;
const ZEN_DEEP_IN: i64 = 2_600;
const ZEN_OUT: i64 = 1_600;
const OUT_WAITS: i64 = 400;

/// The pieces opening or closing (`ZEN_PIECES`), the names coming (`NuMotion.SLOW`), and the cards going home.
const PIECES: i64 = 900;
const SLOW: i64 = 320;
/// The corner's buttons coming out (`NuMotion.BASE`).
const BASE: i64 = 180;

/// How far the wheel may close and open zen's gaps, as multiples of the standard gap.
const GAP_LEAST: f32 = 0.3;
const GAP_MOST: f32 = 5.0;
/// What a notch of it does.
const GAP_STEP: f32 = 0.15;

/// How far toward the middle a deck with no place of its own is whole (`POOL_FADE`).
const POOL_FADE: f32 = 0.5;

/// How much higher a card being carried floats than its neighbours (`HELD_LIFT`).
const HELD_LIFT: f32 = 0.1;

/// How far a pointer goes, in pixels, before it is a hand and not a desk that shook.
const STIRS: f32 = 3.0;

/// How long the deck is given to be laid out full screen before Z measures it for the middle.
const SETTLES: i64 = 450;

/// How long after the last input the float holds still as well (`Ambient.isAway`).
const AWAY: i64 = 600_000;

/// The corner's words.
/// What each of them begins with.
pub(crate) const NAMES: &str = "zen:";
/// Their row, by its box.
pub(crate) const ROW: &str = "zen-row";
const LEAVE: &str = "zen:leave";
const LEAVE_FULL: &str = "zen:full-screen";
const GROUPS: &str = "zen:groups";
const LABELS: &str = "zen:labels";
const HOME: &str = "zen:home";

type At = (f32, f32);

/// One number on its way to another (`Animatable.animateTo` with a tween), after a wait.
#[derive(Debug, Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    at: f32,
    over: i64,
    waits: i64,
    since: Option<i64>,
}

impl Tween {
    fn still(at: f32) -> Self {
        Tween { from: at, to: at, at, over: 1, waits: 0, since: None }
    }

    fn aim(&mut self, to: f32, over: i64, waits: i64) {
        *self = Tween { from: self.at, to, at: self.at, over, waits, since: None };
    }

    fn moving(&self) -> bool {
        self.at.to_bits() != self.to.to_bits()
    }

    fn step(&mut self, time: i64) -> f32 {
        if self.moving() {
            let since = *self.since.get_or_insert(time);
            let gone = gone(time, since + self.waits, self.over);
            self.at = if gone >= 1.0 { self.to } else { self.from + (self.to - self.from) * ease(gone) };
        }
        self.at
    }
}

/// One card's part in where it stands, in zen and out of it (`PiecePlacer`'s terms for it).
#[derive(Debug, Clone, Copy, Default)]
struct Terms {
    col: f32,
    row: f32,
    /// How far it stands from its index's column and row in the builder's pieces, and in zen's.
    slides: (f32, f32),
    drops: (f32, f32),
    /// How many gaps it is moved in the builder's pieces, and in zen's.
    gaps: (f32, f32),
    zen_gaps: (f32, f32),
}

/// A section of the deck as zen takes it apart, in the pixels of its own grid.
pub(crate) struct Stone {
    /// Which section.
    pub section: DeckSection,
    /// Where its grid stands in the deck's column.
    pub at: At,
    /// How wide its grid is, and how tall.
    pub size: At,
    /// A card's width and height.
    pub card: At,
    cards: Vec<Terms>,
    /// Each card's block in its own slot, with zen's pieces out and without.
    homes: Vec<(ZenMembership, ZenMembership)>,
    reserved: At,
    gap: At,
    crack: f32,
    label_room: f32,
    /// Zen's own standard gap, and how far down this section's pieces start.
    zen_gap: f32,
    above: f32,
    /// Whether zen's cells hold with its pieces closed: a deck in bands keeps its blocks.
    bands: bool,
}

/// What a section is made of, for [`Stone::of`].
pub(crate) struct Hewn<'a> {
    pub section: DeckSection,
    pub at: At,
    pub size: At,
    pub placer: &'a Placer<'a>,
    /// Zen's pieces, which are always the groups the person draws, and each card's group; and each one's key in the builder.
    pub pieces: &'a PieceLayout,
    pub roles: &'a [Option<String>],
    pub keys: &'a [Option<String>],
    pub zen_gap: f32,
    pub above: f32,
}

impl Stone {
    pub(crate) fn of(h: &Hewn<'_>) -> Self {
        let p = h.placer;
        let cards = (0..h.keys.len() as i32).map(|i| {
            let slide = |of: &PieceLayout| (of.col(i) - i % p.columns) as f32;
            let drop = |of: &PieceLayout| if of.row_of.is_none() { 0.0 } else { (of.row(i) - i / p.columns) as f32 };
            let shift = |of: &[i32]| of.get(i as usize).copied().unwrap_or(0) as f32;
            Terms {
                col: (i % p.columns) as f32,
                row: (i / p.columns) as f32,
                slides: (slide(p.pieces), slide(h.pieces)),
                drops: (drop(p.pieces), drop(h.pieces)),
                gaps: (
                    shift(&p.pieces.shift_x) - p.pieces.span_x() as f32 / 2.0,
                    shift(&p.pieces.shift_y) - p.pieces.span_y() as f32 / 2.0,
                ),
                zen_gaps: (shift(&h.pieces.shift_x) - h.pieces.span_x() as f32 / 2.0, shift(&h.pieces.shift_y)),
            }
        });
        // The block a card floats with in its own slot (`homeBlock`).
        let block = |i: i32, key: Option<&String>| ZenMembership {
            group: (ordinal(h.section) * 7_919).wrapping_add(key.map_or(0, |key| key.as_str().java_hash())),
            col: h.pieces.col(i),
            row: h.pieces.row(i),
        };
        let homes = (0..h.keys.len()).map(|i| {
            let of = |keys: &[Option<String>]| block(i as i32, keys.get(i).and_then(Option::as_ref));
            (of(h.roles), of(h.keys))
        });
        Stone {
            section: h.section,
            at: h.at,
            size: h.size,
            card: (p.card_width, p.card_height),
            cards: cards.collect(),
            homes: homes.collect(),
            reserved: (p.pieces.span_x() as f32 * p.gap * p.crack, p.pieces.span_y() as f32 * p.gap_y * p.crack),
            gap: (p.gap, p.gap_y),
            crack: p.crack,
            label_room: p.label_room,
            zen_gap: h.zen_gap,
            above: h.above,
            bands: h.pieces.row_of.is_some(),
        }
    }

    /// Where card `p` stands from the grid's corner, `deep` of the way into zen with its pieces `amount` open
    /// (`PiecePlacer.x`, `y`).
    fn stands(&self, p: usize, deep: f32, amount: f32) -> At {
        let Some(c) = self.cards.get(p) else { return (0.0, 0.0) };
        let cells = if self.bands { deep } else { amount * deep };
        let out = 1.0 - deep;
        let x = (c.col + c.slides.0 * self.crack * out + c.slides.1 * cells) * self.card.0
            + self.reserved.0 / 2.0
            + c.gaps.0 * self.gap.0 * self.crack * out
            + c.zen_gaps.0 * self.zen_gap * amount * deep;
        let y = (c.row + c.drops.0 * self.crack * out + c.drops.1 * cells) * self.card.1
            + self.reserved.1 / 2.0
            + self.label_room * self.crack * out
            + c.gaps.1 * self.gap.1 * self.crack * out
            + (c.zen_gaps.1 * self.zen_gap + self.above) * amount * deep;
        (x, y)
    }
}

fn ordinal(section: DeckSection) -> i32 {
    match section {
        DeckSection::Main => 0,
        DeckSection::Extra => 1,
        DeckSection::Side => 2,
    }
}

/// `ZenArrangement.key`: a card of the deck by its section and its place.
pub(crate) fn key(section: DeckSection, p: usize) -> i32 {
    motion::key(ordinal(section), i32::try_from(p).unwrap_or(0))
}

/// The deck as zen last had it laid out.
#[derive(Default)]
pub(crate) struct Garden {
    pub stones: Vec<Stone>,
    /// How much wider and taller the deck is with its pieces fully apart at one standard gap.
    pub growth: At,
}

/// Zen's amounts and the cards put down in it (`ZenLayer`), read in the page's painters.
#[derive(Default)]
pub struct ZenLayer {
    /// How far the chrome has faded, and how far the deck has come to the middle.
    quiet: Cell<f32>,
    deep: Cell<f32>,
    /// The float's seconds.
    time: Cell<f32>,
    /// Zen is deep: the phase, not the fade. From that moment nothing but the cards and the corner answers the pointer.
    asleep: Cell<bool>,
    groups: Cell<bool>,
    groups_amount: Cell<f32>,
    labels_amount: Cell<f32>,
    /// How wide the gaps are, as a multiple of the standard one; as it is made, 1 ([`ZenLayer::new`]).
    gap_scale: Cell<f32>,
    /// How far home the cards put down are drawn from: 1 where they were left, 0 back in the deck.
    gather: Cell<f32>,
    arrangement: RefCell<ZenArrangement>,
    carrying: RefCell<Vec<i32>>,
    selection: RefCell<Vec<i32>>,
    /// The box being dragged over the table: where it began and where it is.
    marquee: Cell<Option<(At, At)>>,
    /// How far out the corner's buttons are.
    corner: Cell<f32>,
    pub(crate) window: Cell<At>,
    /// Where the deck's column stands in the window.
    origin: Cell<At>,
    /// The bump the deck turns toward the pointer with (`DeckMotion`'s `dream`): where it is in the window, and how present.
    dream: Cell<(f32, f32, f32)>,
    garden: RefCell<Rc<Garden>>,
}

impl ZenLayer {
    pub(crate) fn new() -> Rc<Self> {
        let zen = ZenLayer::default();
        zen.gap_scale.set(1.0);
        zen.gather.set(1.0);
        zen.labels_amount.set(1.0);
        Rc::new(zen)
    }

    /// Whether zen is deep.
    pub fn asleep(&self) -> bool {
        self.asleep.get()
    }

    /// How far the deck has come to the middle.
    pub fn deep(&self) -> f32 {
        self.deep.get()
    }

    /// How long the cards have floated, in seconds.
    pub fn time(&self) -> f32 {
        self.time.get()
    }

    /// How much of the pieces' glow is seen, and how much of their names.
    pub fn glow(&self) -> (f32, f32) {
        let glow = self.groups_amount.get() * self.deep.get();
        (glow, glow * self.labels_amount.get())
    }

    /// How far apart the pieces are drawn: open or not, times how wide the gaps are.
    pub(crate) fn spread(&self) -> f32 {
        self.groups_amount.get() * self.gap_scale.get()
    }

    pub(crate) fn garden(&self) -> Rc<Garden> {
        self.garden.borrow().clone()
    }

    pub(crate) fn lay(&self, garden: Garden) {
        *self.garden.borrow_mut() = Rc::new(garden);
    }

    /// Whether the card `key` is picked out.
    pub fn is_selected(&self, key: i32) -> bool {
        self.selection.borrow().contains(&key)
    }

    /// The cards picked out.
    pub fn selection(&self) -> Vec<i32> {
        self.selection.borrow().clone()
    }

    /// The cards being carried.
    pub fn carrying(&self) -> Vec<i32> {
        self.carrying.borrow().clone()
    }

    /// Whether the card `key` was taken out of its slot.
    pub fn is_moved(&self, key: i32) -> bool {
        self.arrangement.borrow().is_moved(key)
    }

    /// Where the card `key` was put, from its slot, in the deck's own pixels.
    pub fn put(&self, key: i32) -> (f32, f32) {
        self.arrangement.borrow().offset_of(key)
    }

    /// The block the card `key` floats with now.
    pub fn block(&self, key: i32) -> Option<i32> {
        let homes = self.homes();
        let home = homes.get(key)?;
        Some(self.arrangement.borrow().membership_of(key, home.membership).group)
    }

    /// How high a card sits among the cards (`layerOf`): the one carried, then those put down, the latest on top.
    pub(crate) fn layer_of(&self, key: i32) -> i64 {
        if self.deep.get() <= 0.0 && !self.asleep.get() {
            return 0;
        }
        let layer = i64::from(self.arrangement.borrow().layer_of(key));
        if self.carrying.borrow().contains(&key) { 1_000_000 + layer } else { layer }
    }

    /// Where a card is drawn from its place in the deck now (`offsetOf`).
    pub(crate) fn offset_of(&self, key: i32) -> At {
        let (x, y) = self.arrangement.borrow().offset_of(key);
        let k = self.deep.get() * self.gather.get();
        (x * k, y * k)
    }

    /// Every slot as it is in deep zen, with the pieces as open as they are now (`homesNow`).
    pub fn homes(&self) -> Homes {
        let garden = self.garden();
        let (left, top) = self.origin.get();
        let k = self.spread();
        let mut all = Vec::new();
        for stone in &garden.stones {
            for p in 0..stone.cards.len() {
                let rest = stone.stands(p, 0.0, 0.0);
                let shut = stone.stands(p, 1.0, 0.0);
                let open = stone.stands(p, 1.0, 1.0);
                let at = |corner: f32, grid: f32, rest: f32, shut: f32, open: f32| {
                    corner + grid + rest + (shut - rest) + (open - shut) * k
                };
                let home = ZenHome {
                    x: at(left, stone.at.0, rest.0, shut.0, open.0),
                    y: at(top, stone.at.1, rest.1, shut.1, open.1),
                    width: stone.card.0,
                    height: stone.card.1,
                    membership: stone.homes[p].1,
                };
                all.push((key(stone.section, p), home));
            }
        }
        Homes::in_java_order(all)
    }

    /// Where the deck is at rest in the window (`zen.deck`); none while it has no cards.
    fn deck_rect(&self) -> Option<[f32; 4]> {
        let garden = self.garden();
        let (x, y) = self.origin.get();
        let full = |s: &&Stone| !s.cards.is_empty() && s.size.0 > 0.0 && s.size.1 > 0.0;
        let grids = garden.stones.iter().filter(full);
        grids.fold(None, |found: Option<[f32; 4]>, s| {
            let (left, top) = (x + s.at.0, y + s.at.1);
            let own = [left, top, left + s.size.0, top + s.size.1];
            let was = found.unwrap_or(own);
            Some([was[0].min(own[0]), was[1].min(own[1]), was[2].max(own[2]), was[3].max(own[3])])
        })
    }

    /// The deck as zen fits it to the window (`stageRect`): where it is at rest, grown by its pieces.
    fn stage_rect(&self) -> [f32; 4] {
        let Some([left, top, right, bottom]) = self.deck_rect() else { return [0.0; 4] };
        let (garden, k) = (self.garden(), self.spread());
        let (wide, tall) = (garden.growth.0 * k, garden.growth.1 * k);
        [left - wide / 2.0, top, right + wide / 2.0, bottom + tall]
    }

    /// The point zen's transform scales about, and the transform.
    pub fn stage(&self) -> ((f32, f32), ZenStage) {
        let [left, top, right, bottom] = self.stage_rect();
        let (width, height) = (right - left, bottom - top);
        let fill = (motion::FILL_WIDTH, motion::FILL_HEIGHT);
        // A phone's enlarged deck scrolls, and is taller than the window: whole in it, however small that is (B1187).
        let past = self.deck_rect().is_some_and(|[_, top, _, bottom]| bottom - top > self.window.get().1);
        let (deck, window) = ([left, top, width, height], self.window.get());
        let stage = if past { ZenStage::at_least(deck, window, fill, 0.0) } else { ZenStage::of(deck, window, fill) };
        ((left + width / 2.0, top + height / 2.0), stage)
    }

    /// The card drawn on top at a place in the window, or none for the table.
    pub fn pick(&self, at: (f32, f32)) -> Option<i32> {
        let (about, stage) = self.stage();
        motion::card_at(at, &self.homes(), &self.arrangement.borrow(), &stage, about)
    }

    /// Where the card `key` is drawn in the window in full zen: left, top, right and bottom.
    pub fn rect_of(&self, key: i32) -> Option<[f32; 4]> {
        let (about, stage) = self.stage();
        motion::rect_of(key, &self.homes(), &self.arrangement.borrow(), &stage, about)
    }

    /// How a card floats now (`zenFloat`), with its block and a moment after the card before it.
    fn float(&self, stone: &Stone, p: usize) -> LeanPose {
        let (roles, own) = stone.homes[p];
        let home = if self.groups.get() { roles } else { own };
        let home = self.arrangement.borrow().membership_of(key(stone.section, p), home);
        motion::in_block(home, self.time.get())
    }

    /// Every card of a section as it is drawn now, from its grid's corner: its left and top, and how high it floats.
    pub(crate) fn afloat(&self, stone: &Stone) -> Vec<(At, f32)> {
        let (deep, spread) = (self.deep.get(), self.spread());
        let carrying = self.carrying.borrow();
        let one = |p: usize| {
            let key = key(stone.section, p);
            let (x, y) = stone.stands(p, deep, spread);
            let put = self.offset_of(key);
            let drift = self.float(stone, p);
            let lift = drift.lift + if carrying.contains(&key) { HELD_LIFT } else { 0.0 };
            let at = (x + put.0 + drift.dx * stone.card.0 * deep, y + put.1 + drift.dy * stone.card.0 * deep);
            (at, lift)
        };
        (0..stone.cards.len()).map(one).collect()
    }

    /// Whether the deck is on its way to the middle, there, or on its way back.
    pub(crate) fn floats(&self) -> bool {
        self.asleep.get() || self.deep.get() > 0.0
    }

    /// A deck under a phone's dock at Pool, which has no place to come back to: it goes as the pool comes, and comes as the pool
    /// goes.
    pub(crate) fn homeless(self: &Rc<Self>) -> Modifier {
        let zen = self.clone();
        Modifier::Fade(Fade(Rc::new(move || Seen::Drawn((zen.deep.get() / POOL_FADE).clamp(0.0, 1.0)))))
    }

    /// The cut at the top and the bottom of a deck that scrolls, `past` pixels of which are out of its box: it goes as the deck
    /// comes to the middle, and comes back with it.
    pub(crate) fn uncut(self: &Rc<Self>, past: i32) -> Modifier {
        let says = |(zen, _): &(Same<Self>, i32)| zen.deep.get();
        let retells = |canvas: &Canvas, bounds: Rect, own: &Picture, (made, deep): (&(Same<Self>, i32), &f32)| {
            let (past, deep) = (made.1, *deep);
            let saved = canvas.save();
            if deep < 1.0 {
                let (x, y) = (bounds.x as f32, bounds.y as f32);
                let (wide, tall) = (bounds.width as f32, bounds.height as f32);
                let past = past as f32 * deep / (1.0 - deep);
                let cut = skia_safe::Rect::new(x - wide, y - past, x + wide * 2.0, y + tall + past);
                canvas.clip_rect(cut, None, true);
            }
            canvas.draw_picture(own, None, None);
            canvas.restore_to_count(saved);
        };
        Modifier::Through(Through::made_telling((Same(self.clone()), past), says, retells))
    }

    /// The layer the whole deck comes to the middle in, a transform and never another fit, so nothing jumps on the way.
    pub(crate) fn deck_layer(self: &Rc<Self>) -> Modifier {
        let zen = self.clone();
        Modifier::Layer(Layer(Rc::new(move |bounds: Rect| {
            zen.origin.set((bounds.x as f32, bounds.y as f32));
            let deep = zen.deep.get();
            if deep <= 0.0 {
                return None;
            }
            let (about, stage) = zen.stage();
            let scale = 1.0 + (stage.scale - 1.0) * deep;
            let (x, y) = (about.0 * (1.0 - scale) + stage.dx * deep, about.1 * (1.0 - scale) + stage.dy * deep);
            Some(M44::concat(&M44::translate(x, y, 0.0), &M44::scale(scale, scale, 1.0)))
        })))
    }

    /// The layer one card floats in: `p` of the section `of`, which rests at `rest` in its grid.
    pub(crate) fn card_layer(self: &Rc<Self>, lights: Rc<Lights>, slot: Slot, (of, p): (usize, usize)) -> Modifier {
        let zen = self.clone();
        Modifier::Layer(Layer(Rc::new(move |bounds: Rect| {
            let deep = zen.deep.get();
            if deep <= 0.0 {
                lights.leans(slot, None);
                return None;
            }
            let garden = zen.garden();
            let stone = garden.stones.get(of).filter(|stone| p < stone.cards.len())?;
            let key = key(stone.section, p);
            let whole = |at: At| (at.0.round_ties_even(), at.1.round_ties_even());
            let rest = whole(stone.stands(p, 0.0, 0.0));
            let now = whole(stone.stands(p, deep, zen.spread()));
            let put = zen.offset_of(key);
            let x = now.0 - rest.0 + kotlin_round(put.0) as f32;
            let y = now.1 - rest.1 + kotlin_round(put.1) as f32;
            let held = if zen.carrying.borrow().contains(&key) { HELD_LIFT * deep } else { 0.0 };
            let float = zen.float(stone, p).times(deep);
            let turned = zen.turned(bounds, put);
            let pose = LeanPose { lift: float.lift + held, ..float }.plus(&turned);
            lights.leans(slot, Some(pose.light(MAX_DEGREES)));
            let there = M44::translate(x, y, 0.0);
            Some(foil::leaning(&pose, bounds).map_or_else(|| there.clone(), |lean| M44::concat(&there, &lean)))
        })))
    }

    /// How a card laid out in `bounds` and `put` that far from its slot turns toward the pointer: the bump is measured where
    /// the card is drawn, with the deck in the middle of the window, but about the middle of the deck at rest, as Kotlin's is
    /// (`DeckMotion.poseAt`): with its pieces apart it is that little off.
    fn turned(&self, bounds: Rect, put: At) -> LeanPose {
        let (x, y, presence) = self.dream.get();
        if presence <= 0.0 {
            return LeanPose::REST;
        }
        let Some([left, top, right, bottom]) = self.deck_rect() else { return LeanPose::REST };
        let (about, stage) = ((f32::midpoint(left, right), f32::midpoint(top, bottom)), self.stage().1);
        let deep = self.deep.get();
        let wide = (bounds.width as f32).max(1.0);
        let middle =
            (bounds.x as f32 + put.0 + bounds.width as f32 / 2.0, bounds.y as f32 + put.1 + bounds.height as f32 / 2.0);
        let at = stage.apply(middle, about, deep);
        let width = wide * (1.0 + (stage.scale - 1.0) * deep);
        desk_lean::dreamy((x - at.0) / width, (y - at.1) / width, presence)
    }

    /// Chrome that fades with the first stage and is then off the page (`zenQuiet`).
    pub(crate) fn quiet(self: &Rc<Self>) -> Modifier {
        let zen = self.clone();
        Modifier::Fade(Fade(Rc::new(move || {
            let quiet = zen.quiet.get();
            if zen.asleep.get() && quiet >= 0.99 { Seen::Gone } else { Seen::Drawn((1.0 - quiet).clamp(0.0, 1.0)) }
        })))
    }

    /// The pool and the side column, which fade with the second, cards and all (`zenDeep`).
    pub(crate) fn away(self: &Rc<Self>) -> Modifier {
        let zen = self.clone();
        Modifier::Fade(Fade(Rc::new(move || {
            let left = 1.0 - zen.deep.get();
            if left <= 0.0 { Seen::Unseen } else { Seen::Drawn(left) }
        })))
    }

    /// The builder's own outlines round its pieces, which give way to zen's glow.
    pub(crate) fn outlines(self: &Rc<Self>) -> Modifier {
        let zen = self.clone();
        Modifier::Fade(Fade(Rc::new(move || {
            let left = (1.0 - zen.deep.get()).clamp(0.0, 1.0);
            if left <= 0.001 { Seen::Unseen } else { Seen::Drawn(left) }
        })))
    }

    /// A mark over the whole window: the box dragged over the cards (`ZenMarquee`), a line of ink a dp wide.
    fn marquee(self: &Rc<Self>, kit: &Kit) -> Painter {
        let zen = self.clone();
        crate::markers::boxed(kit, move || {
            let ((ax, ay), (bx, by)) = zen.marquee.get()?;
            Some([ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)])
        })
    }
}

/// What a hand does in deep zen.
enum Hand {
    /// It drags a box over the table, from where it was pressed: what was picked out before, and whether Shift adds to it.
    Box { from: At, base: Vec<i32>, shift: bool },
    /// It is on a card: where it was pressed, where it is, and the cards it carries once it is past the slop.
    Card { key: i32, from: At, at: At, shift: bool, slop: f32, carries: Option<Vec<i32>> },
    /// Two fingers open and close the gaps: how far apart they were, and the gaps then.
    Pinch { apart: f32, gaps: f32 },
    /// Its press is spent.
    Spent,
}

/// Zen's clock and its hands.
pub struct Zen {
    /// What is drawn.
    pub layer: Rc<ZenLayer>,
    phase: ZenPhase,
    /// When somebody last did something, on the hands' clock.
    last: i64,
    /// Whether idleness could deepen into zen when this was last looked at.
    waiting: bool,
    /// Where the pointer stood still.
    still: Option<At>,
    quiet: Tween,
    deep: Tween,
    pieces: Tween,
    labels: Tween,
    corner: Tween,
    /// The cards going home.
    home: Option<Tween>,
    /// When the frame before was, while the deck floats.
    frame: Option<i64>,
    /// Zen asked for now, and when it may come.
    asked: Option<i64>,
    hand: Option<Hand>,
    fingers: Vec<(i32, At)>,
    /// A finger is doing what is done now: it feels what a mouse does not.
    touched: bool,
    clicked: Option<(i32, i64)>,
    /// Where the pointer is in the window, and what turns the deck toward it.
    pointer: Option<At>,
    dream: LeanField,
    dreamt: Option<i64>,
}

impl Default for Zen {
    fn default() -> Self {
        Zen::on(ZenLayer::new())
    }
}

impl Zen {
    /// The clock and the hands of `layer`.
    pub(crate) fn on(layer: Rc<ZenLayer>) -> Self {
        Zen {
            layer,
            phase: ZenPhase::Awake,
            last: 0,
            waiting: false,
            still: None,
            quiet: Tween::still(0.0),
            deep: Tween::still(0.0),
            pieces: Tween::still(0.0),
            labels: Tween::still(1.0),
            corner: Tween::still(0.0),
            home: None,
            frame: None,
            asked: None,
            hand: None,
            fingers: Vec::new(),
            touched: false,
            clicked: None,
            pointer: None,
            dream: LeanField::dreamy(),
            dreamt: None,
        }
    }
}

/// Whether zen may come: immersive mode, on the builder, with a card to float.
fn eligible(app: &App, page: PageId) -> bool {
    app.immersive() && page == PageId::Builder && app.builder.deck.total_cards() > 0
}

/// Whether it comes when nobody does anything: where the person lets it, and never to one who hears the window, whose page
/// would fall silent under them.
fn by_itself(app: &App) -> bool {
    app.settings().auto_zen && !app.listened
}

/// Whether a hand or something open is somebody at work.
fn busy(app: &App) -> bool {
    app.builder.carry.is_some() || app.covered()
}

impl Zen {
    /// How far in it is.
    pub fn phase(&self) -> ZenPhase {
        self.phase
    }

    /// Whether the pointer is the cards' alone.
    pub fn deep(&self) -> bool {
        self.phase == ZenPhase::Deep
    }

    /// Whether anything of it is still on its way or stands.
    pub(crate) fn stands(&self) -> bool {
        self.phase != ZenPhase::Awake || self.layer.quiet.get() > 0.0 || self.layer.deep.get() > 0.0
    }

    fn moving(&self) -> bool {
        [&self.quiet, &self.deep, &self.pieces, &self.labels, &self.corner].iter().any(|tween| tween.moving())
            || self.home.is_some()
    }

    /// Zen asked for (`Z`), once the deck is laid out for a window that was `immersive` already or is only now.
    pub(crate) fn ask(&mut self, time: i64, immersive: bool) {
        self.asked = Some(time + if immersive { 0 } else { SETTLES });
    }

    /// Something was done at `time`: zen, if it had begun, ends (`wake`). Whether it woke from deep zen, whose first key does
    /// nothing else: nothing should happen to a deck nobody was looking at.
    pub(crate) fn wake(&mut self, time: i64) -> bool {
        self.last = time;
        let was = std::mem::take(&mut self.phase);
        if was == ZenPhase::Awake {
            return false;
        }
        let deep = was == ZenPhase::Deep;
        if deep {
            self.forget();
        }
        // The pieces close as the deck comes back.
        self.open_groups(false);
        self.enter();
        deep
    }

    /// Nothing is picked out any more, and no hand holds anything (`forget`).
    fn forget(&mut self) {
        self.let_go();
        self.layer.selection.replace(Vec::new());
    }

    /// Whatever is held is put down where it is: the window lost the focus, or another finger came.
    pub fn let_go(&mut self) {
        self.layer.marquee.set(None);
        if let Some(Hand::Card { key, carries: Some(group), .. }) = self.hand.take() {
            self.put_down(&group, key);
        }
        self.fingers = Vec::new();
    }

    fn put_down(&mut self, group: &[i32], key: i32) {
        self.layer.carrying.replace(Vec::new());
        let homes = self.layer.homes();
        let mut arrangement = self.layer.arrangement.borrow_mut();
        arrangement.drop_all(group, key, &homes);
        // Joining a block is felt by a finger. As in Kotlin, one carried out onto the table is of its own block still, and is felt
        // too.
        if self.touched && arrangement.block_of(key, &homes).len() > group.len() {
            felt(Event::Snapped);
        }
    }

    /// The phase is another now: the fades sent on their way.
    fn enter(&mut self) {
        let layer = &self.layer;
        let deep = self.phase == ZenPhase::Deep;
        let begins = deep && !layer.asleep.get();
        layer.asleep.set(deep);
        if begins {
            // Every zen starts with the cards in their slots: the last one's are forgotten.
            layer.arrangement.borrow_mut().reset();
            layer.selection.replace(Vec::new());
            layer.gather.set(1.0);
            self.home = None;
        }
        if self.phase == ZenPhase::Awake {
            self.quiet.aim(0.0, ZEN_OUT, OUT_WAITS);
        } else {
            self.quiet.aim(1.0, ZEN_IN, 0);
        }
        self.deep.aim(if deep { 1.0 } else { 0.0 }, if deep { ZEN_DEEP_IN } else { ZEN_OUT }, 0);
    }

    fn open_groups(&mut self, on: bool) {
        if self.layer.groups.replace(on) != on {
            self.pieces.aim(if on { 1.0 } else { 0.0 }, PIECES, 0);
        }
    }

    fn deepen(&mut self, app: &App, to: ZenPhase) {
        self.phase = to;
        self.enter();
        if to == ZenPhase::Deep {
            // The pieces the person was looking at stay open.
            let on = app.builder.groups_on;
            self.layer.groups.set(on);
            self.pieces = Tween::still(if on { 1.0 } else { 0.0 });
            self.layer.groups_amount.set(self.pieces.at);
        } else {
            self.open_groups(false);
        }
    }

    /// Whether the float may move at `time`: the window looked at, and somebody there in the last ten minutes.
    fn may_float(app: &App, time: i64) -> bool {
        !crate::motion::still() && app.ambient.within(time, AWAY)
    }

    /// When it next wants a tick at `time`; none while nothing of it moves.
    pub(crate) fn wakes(app: &App, page: PageId, time: i64) -> Option<i64> {
        if crate::GUESTS_ALONE {
            return None;
        }
        let zen = &app.zen;
        let floats = zen.layer.deep.get() > 0.0 && Self::may_float(app, time);
        if zen.moving() || floats || zen.dreamt.is_some() || !zen.dream.settled() {
            return Some(i64::MIN);
        }
        let may = eligible(app, page);
        let waits = zen.waiting && may && !busy(app) && by_itself(app);
        let next = waits.then(|| motion::until_next(time - zen.last)).flatten().map(|wait| time + wait.max(50));
        let begins = (may && !zen.waiting) || (!may && zen.phase != ZenPhase::Awake);
        [next, zen.asked, begins.then_some(time)].into_iter().flatten().min()
    }
}

/// A tick at `time`. Whether the page is to be laid out again: a phase came or went. What only moves is painted again.
pub(crate) fn tick(app: &mut App, page: PageId, time: i64) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let mut zen = std::mem::take(&mut app.zen);
    let stood = zen.stands();
    let was = (zen.phase, zen.layer.groups.get(), zen.layer.deep.get() > 0.0);
    let (may, auto) = (eligible(app, page), by_itself(app));
    if may && !zen.waiting {
        zen.last = time;
    }
    zen.waiting = may;
    if !may && zen.phase != ZenPhase::Awake {
        zen.wake(time);
        zen.open_groups(false);
    }
    if busy(app) {
        zen.last = time;
    }
    if let Some(at) = zen.asked
        && time >= at
    {
        zen.asked = None;
        if may {
            zen.last = time;
            zen.deepen(app, ZenPhase::Deep);
        }
    } else if may && auto {
        let phase = motion::phase(time - zen.last);
        if phase > zen.phase {
            zen.deepen(app, phase);
        }
    }
    let labels: f32 = if app.settings().zen_labels { 1.0 } else { 0.0 };
    if zen.labels.to.to_bits() != labels.to_bits() {
        zen.labels.aim(labels, SLOW, 0);
    }
    let (moving, on_its_way) = (zen.moving(), zen.deep.moving());
    let layer = &zen.layer;
    layer.quiet.set(zen.quiet.step(time));
    layer.deep.set(zen.deep.step(time));
    layer.groups_amount.set(zen.pieces.step(time));
    layer.labels_amount.set(zen.labels.step(time));
    layer.corner.set(zen.corner.step(time));
    let mut home = false;
    if let Some(tween) = &mut zen.home {
        layer.gather.set(tween.step(time));
        if !tween.moving() {
            // Home: where they had been put is forgotten.
            layer.arrangement.borrow_mut().reset();
            layer.selection.replace(Vec::new());
            layer.gather.set(1.0);
            (zen.home, home) = (None, true);
        }
    }
    // The float starts a frame after the deck does.
    let floats = was.2 && layer.deep.get() > 0.0 && Zen::may_float(app, time);
    if floats {
        let gone = zen.frame.map_or(0.0, |was| (time - was) as f32 / 1_000.0).clamp(0.0, 0.1);
        layer.time.set(layer.time.get() + gone);
    }
    zen.frame = floats.then_some(time);
    let turns = zen.dreams(time);
    if moving || floats || turns {
        app.faces.lights().again();
    }
    // Come to rest, the deck stands somewhere else: laid out once more, it is found and read there.
    // And once the last of it has faded, its corner is there no more to be read or pressed.
    let changed = home
        || (stood && !zen.stands())
        || (on_its_way && !zen.deep.moving())
        || was != (zen.phase, zen.layer.groups.get(), zen.layer.deep.get() > 0.0);
    app.zen = zen;
    changed
}

/// The hands over the window in deep zen. Every press there is a card's, the table's or the corner's.
impl Zen {
    /// Whether the pointer is in the corner deep zen's buttons come out in; always on a touch screen, where nothing can
    /// reach for it. Whether that changed what is on its way.
    pub(crate) fn reach(&mut self, at: Option<At>, touch: bool, row: f32) -> bool {
        let window = self.layer.window.get();
        let out = self.deep() && (touch || at.is_some_and(|at| motion::corner_reaches(at, window, row)));
        let to = if out { 1.0 } else { 0.0 };
        let changed = self.corner.to.to_bits() != f32::to_bits(to);
        if changed {
            self.corner.aim(to, BASE, 0);
        }
        changed
    }

    /// Whether the corner's buttons are out, or on their way.
    pub(crate) fn corner_out(&self) -> bool {
        self.corner.to > 0.0
    }

    /// The pointer is there, or gone from the window (`zen.pointer`).
    pub(crate) fn points(&mut self, at: Option<At>) {
        self.pointer = at;
        let deep = self.layer.deep.get() > 0.0 && !crate::motion::still();
        match at.filter(|_| deep) {
            Some((x, y)) => self.dream.aim(x, y),
            None => self.dream.release(),
        }
    }

    /// The deck's turn toward the pointer a frame on at `time` (`DeckMotion.run`): over once the deck is home, where Kotlin's
    /// fades on, unseen. Whether it moved.
    fn dreams(&mut self, time: i64) -> bool {
        if self.layer.deep.get() <= 0.0 {
            (self.dream, self.dreamt) = (LeanField::dreamy(), None);
            self.layer.dream.take();
            return false;
        }
        self.points(self.pointer);
        if self.dream.settled() && self.dreamt.is_none() {
            return false;
        }
        let gone = self.dreamt.map_or(1.0 / 60.0, |was| ((time - was) as f32 / 1_000.0).clamp(0.0, 0.1));
        self.dream.step(gone);
        self.layer.dream.set((self.dream.x, self.dream.y, self.dream.presence));
        self.dreamt = (!self.dream.settled()).then_some(time);
        true
    }

    /// Whether the pointer has gone further than a desk that shook: it wakes the builder before zen is deep.
    pub(crate) fn stirred(&mut self, at: At) -> bool {
        let moved = self.still.is_none_or(|was| (at.0 - was.0).hypot(at.1 - was.1) > STIRS);
        if moved {
            self.still = Some(at);
        }
        moved
    }

    /// Whether a hand holds a card or drags a box.
    pub fn held(&self) -> bool {
        self.hand.is_some()
    }

    /// A press at `at`, on the card `on` as it is drawn: `primary` with Shift or not, its hand `slop` pixels sure. A button
    /// that is not the primary does nothing in deep zen.
    pub(crate) fn pressed(
        &mut self,
        (at, on): (At, Option<i32>),
        (primary, shift): (bool, bool),
        slop: f32,
        time: i64,
    ) -> Outcome {
        let layer = self.layer.clone();
        if !primary {
            // Another button takes nothing out of the hand.
            self.hand.get_or_insert(Hand::Spent);
            return Outcome::taken();
        }
        self.hand = Some(Hand::Spent);
        // The table is where no card has its slot, wherever one has fluttered to; between the two a press does nothing.
        if layer.pick(at).is_none() && !self.corner_out() {
            layer.marquee.set(Some((at, at)));
            self.hand = Some(Hand::Box { from: at, base: layer.selection(), shift });
            return Outcome::taken();
        }
        let Some(key) = on else { return Outcome::taken() };
        if self.clicked.take().is_some_and(|(on, then)| on == key && time - then < DOUBLE_CLICK_MS) {
            let block = layer.arrangement.borrow().block_of(key, &layer.homes());
            let picked = motion::double_click(&layer.selection.borrow(), &block, shift);
            layer.selection.replace(picked);
            return Outcome::done();
        }
        self.clicked = Some((key, time));
        self.hand = Some(Hand::Card { key, from: at, at, shift, slop, carries: None });
        Outcome::taken()
    }

    /// The hand is at `at` now.
    pub(crate) fn moved(&mut self, lights: &Lights, at: At) -> Outcome {
        let layer = self.layer.clone();
        match &mut self.hand {
            Some(Hand::Box { from, base, shift }) => {
                layer.marquee.set(Some((*from, at)));
                lights.again();
                if !past_a_click(*from, at) {
                    return Outcome::taken();
                }
                let (about, stage) = layer.stage();
                let homes = layer.homes();
                let hits = motion::within(*from, at, &homes, &layer.arrangement.borrow(), &stage, about);
                let picked = motion::combine(base, &hits, *shift);
                let changed = layer.selection.replace(picked.clone()) != picked;
                Outcome { redraw: changed, ..Outcome::taken() }
            }
            Some(Hand::Card { key, from, at: was, shift, slop, carries }) => {
                let begins = carries.is_none();
                if begins {
                    if (at.0 - from.0).hypot(at.1 - from.1) <= *slop {
                        return Outcome::taken();
                    }
                    self.clicked = None;
                    let selection = layer.selection();
                    let group = motion::carried(&selection, *key, *shift);
                    layer.selection.replace(motion::selection_while_carrying(&selection, *key, *shift));
                    layer.carrying.replace(group.clone());
                    *carries = Some(group);
                }
                // The deck is drawn larger or smaller than it is, and the move at how far zen has come: what is stored is
                // divided by both, so the card stays under the pointer while zen is still arriving.
                let deep = layer.deep.get();
                let scale = 1.0 + (layer.stage().1.scale - 1.0) * deep;
                let k = (deep * layer.gather.get()).max(0.2) * scale;
                let by = ((at.0 - was.0) / k, (at.1 - was.1) / k);
                *was = at;
                let group = carries.clone().unwrap_or_default();
                layer.arrangement.borrow_mut().shift_all(&group, by.0, by.1);
                lights.again();
                Outcome { redraw: begins, ..Outcome::taken() }
            }
            _ => Outcome::taken(),
        }
    }

    /// A button let go at `at`, the first or another. A card is held until its own is; a box dragged ends with any.
    pub(crate) fn released(&mut self, at: At, primary: bool) -> Outcome {
        let layer = self.layer.clone();
        if !primary && matches!(self.hand, Some(Hand::Card { .. })) {
            return Outcome::taken();
        }
        match self.hand.take() {
            Some(Hand::Box { from, base, shift }) => {
                layer.marquee.set(None);
                if !past_a_click(from, at) {
                    layer.selection.replace(motion::table_click(&base, shift));
                }
                Outcome::done()
            }
            Some(Hand::Card { key, shift, carries, .. }) => {
                let Some(group) = carries else {
                    let picked = motion::click(&layer.selection.borrow(), key, shift);
                    layer.selection.replace(picked);
                    return Outcome::done();
                };
                self.put_down(&group, key);
                Outcome::done()
            }
            _ => Outcome::taken(),
        }
    }

    /// The wheel in deep zen, `notches` down: the gaps between the groups wider or closer, opened by a turn up when they are
    /// shut; nothing for a deck with none.
    pub(crate) fn wheel(&mut self, notches: f32, groups: bool) -> Outcome {
        if notches == 0.0 || !groups {
            return Outcome::taken();
        }
        if !self.layer.groups.get() {
            if notches < 0.0 {
                self.open_groups(true);
                return Outcome::done();
            }
            return Outcome::taken();
        }
        let gaps = (self.layer.gap_scale.get() - notches * GAP_STEP).clamp(GAP_LEAST, GAP_MOST);
        self.layer.gap_scale.set(gaps);
        Outcome::done()
    }

    /// A finger down, moved or lifted in deep zen; two open and close the gaps.
    pub(crate) fn finger(
        &mut self,
        lights: &Lights,
        (id, at, on): (i32, At, Option<i32>),
        what: FingerPhase,
        slop: f32,
        time: i64,
    ) -> Outcome {
        self.touched = true;
        let outcome = self.fingered(lights, (id, at, on), what, slop, time);
        self.touched = false;
        outcome
    }

    fn fingered(
        &mut self,
        lights: &Lights,
        (id, at, on): (i32, At, Option<i32>),
        what: FingerPhase,
        slop: f32,
        time: i64,
    ) -> Outcome {
        match what {
            FingerPhase::Down => {
                self.fingers.push((id, at));
                if let [(_, a), (_, b)] = self.fingers[..] {
                    let fingers = std::mem::take(&mut self.fingers);
                    self.let_go();
                    self.fingers = fingers;
                    let gaps = self.layer.gap_scale.get();
                    self.hand = Some(Hand::Pinch { apart: (a.0 - b.0).hypot(a.1 - b.1), gaps });
                    return Outcome::done();
                }
                if self.fingers.len() > 2 {
                    Outcome::taken()
                } else {
                    self.pressed((at, on), (true, false), slop, time)
                }
            }
            FingerPhase::Moved => {
                if let Some(finger) = self.fingers.iter_mut().find(|(own, _)| *own == id) {
                    finger.1 = at;
                }
                let Some(Hand::Pinch { apart, gaps }) = self.hand else { return self.moved(lights, at) };
                let [(_, a), (_, b), ..] = self.fingers[..] else { return Outcome::taken() };
                if apart > 0.0 {
                    let now = (a.0 - b.0).hypot(a.1 - b.1);
                    self.layer.gap_scale.set((gaps * now / apart).clamp(GAP_LEAST, GAP_MOST));
                    self.open_groups(true);
                }
                Outcome::done()
            }
            FingerPhase::Up => {
                self.fingers.retain(|(own, _)| *own != id);
                if matches!(self.hand, Some(Hand::Pinch { .. })) {
                    if self.fingers.is_empty() {
                        self.hand = None;
                    }
                    return Outcome::taken();
                }
                self.released(at, true)
            }
            FingerPhase::Cancelled => {
                self.let_go();
                Outcome::done()
            }
        }
    }

    /// What a pointer over the card `on` is told: the verb, and how many it moves.
    pub(crate) fn caption(&self, on: Option<i32>) -> Option<(i32, String)> {
        // The cursor stays on the card it is carrying.
        let held = match &self.hand {
            Some(Hand::Card { key, .. }) => Some(*key),
            Some(_) => return None,
            None => None,
        };
        let key = held.or(on)?;
        let picked = self.layer.selection.borrow();
        let many = picked.len() > 1 && picked.contains(&key);
        Some((key, if many { format!("Move {}", picked.len()) } else { "Move".to_string() }))
    }
}

/// Whether a drag from one place to another is a box, and not a click on the table (`BOX_SLOP`).
fn past_a_click(from: At, to: At) -> bool {
    (to.0 - from.0).abs() > motion::BOX_SLOP || (to.1 - from.1).abs() > motion::BOX_SLOP
}

/// The corner's words (`ZenReset`): the ways out, the groups and their names, and the cards put back.
fn row(kit: &Kit, app: &App) -> Node {
    let layer = &app.zen.layer;
    let plain = ActionStyle::default();
    let action = |words: &str, name: &str| kit.action(words, plain).pressing(Press::new(name));
    let mut words = vec![action("Leave zen", LEAVE)];
    if app.builder.form.touch() {
        // A key is not there to leave full screen with, and the bars that hold its button are folded away.
        words.push(action("Leave full screen", LEAVE_FULL));
    }
    if !app.builder.groups.groups.groups.is_empty() {
        let out = layer.groups.get();
        words.push(kit.toggle(out, "Groups", true).pressing(Press::new(GROUPS)));
        // Always beside Groups, so pressing Groups never slides it out from under the pointer.
        let named = Press::new(LABELS).unless(!out, Some("Open the groups first"));
        words.push(kit.toggle(app.settings().zen_labels && out, "Labels", true).pressing(named));
    }
    if !layer.arrangement.borrow().is_empty() {
        words.push(action("Put the cards back", HOME));
    }
    let round = kit.px(tokens().grid.pane as f32);
    // A phone has no room for all the words on one line, so they go on to another, against the same edge (B966).
    Node::flow(kit.px(tokens().grid.gutter as f32), Along::At(Bias::END), 0, words)
        .outside(vec![Modifier::Named(ROW.into()), Modifier::Padding(round, round, round, round)])
}

/// What zen puts over the whole window: the box being dragged, and the corner's buttons.
pub(crate) fn over(kit: &Kit, app: &App) -> Vec<Node> {
    if crate::GUESTS_ALONE {
        return Vec::new();
    }
    let zen = &app.zen;
    if !zen.stands() {
        return Vec::new();
    }
    let layer = zen.layer.clone();
    let mark = Node::space().with(Modifier::FillMaxSize).with(Modifier::Draw(layer.marquee(kit)));
    let faint = Fade(Rc::new(move || {
        let shown = layer.corner.get();
        let seen = shown * layer.deep.get();
        if seen <= 0.001 { Seen::Gone } else { Seen::Drawn(seen * 0.7) }
    }));
    let corner = Node::stack((Bias::END, Bias::END), vec![row(kit, app).outside(vec![Modifier::Fade(faint)])]);
    vec![corner.with(Modifier::FillMaxSize), mark]
}

/// One of the corner's words pressed, by its name. Whether it was one.
pub(crate) fn chose(app: &mut App, name: &str, time: i64) -> bool {
    match name {
        LEAVE => {
            app.zen.wake(time);
        }
        LEAVE_FULL => {
            app.zen.wake(time);
            app.run(neue_core::input::desk_shortcuts::DeskAction::Immersive);
        }
        GROUPS => {
            let on = !app.zen.layer.groups.get();
            app.zen.open_groups(on);
        }
        LABELS => app.update_settings(|s| s.zen_labels = !s.zen_labels),
        HOME => {
            let mut home = Tween::still(1.0);
            home.aim(0.0, SLOW * 2, 0);
            app.zen.home = Some(home);
        }
        _ => return false,
    }
    true
}
