//! The duel's dice and coin on the table (`OpeningDice.kt`, `TableChance.kt`): the opening roll's two dice a seat, at rest
//! in front of its field, in the hand, or thrown and tumbling across it; and each seat's own die and coin beside its Extra
//! Deck. Drawn in paper and ink as content: faces turned from the light shaded in steps of ink, crisp edges and pips.
//!
//! What a throw reads is the log's, stamped with the throw. A throw is played out once, to rest, and drawn from there, its
//! faces numbered so that the face the physics leaves up reads the value: every frame shows one die. A frame is asked for
//! only while something is in the air.

use std::rc::Rc;

use neue_core::duel::dice::faces::{self, Label, NORMALS, PIP_RADIUS, STANDARD};
use neue_core::duel::dice::math::{Quat, V3};
use neue_core::duel::dice::runs::{DiceRuns, TossRuns};
use neue_core::duel::dice::sim::{COIN_H, COIN_R, Pose, Run, Shape, reach_for};
use neue_core::duel::dice::stage::DiceStage;
use neue_core::duel::dice::throw::{DiceThrow, HELD, SPREAD};
use neue_core::duel::dice::toss::Toss;
use neue_core::duel::state::{Chance, DuelState};
use neue_core::layout::slot::Slot;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use neue_kit::tokens::Colors;
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, Color, Paint, PaintStyle, Path, PathBuilder};

use super::duels::Duels;
use super::table::{Layers, View, boxed, tagged};
use crate::shell::App;

/// The layer the dice are drawn at: over the cards, the chain's well and the opening roll's panel, under a carried card and
/// the command line's box.
pub(super) const DICE_Z: f32 = 55.0;
/// A throw from the corner glides out of its home over its first moment, seconds, so it never jumps there.
const GLIDE: f64 = 0.14;
/// The marks round resting dice: how far off, each arm's length and the line's, dp; and the caption beside them.
const MARK_PAD: f32 = 6.0;
const MARK_ARM: f32 = 10.0;
const MARK_LINE: f32 = 1.5;
const CAPTION: (f32, f32) = (120.0, 16.0);
/// The marks round a carried die's home: the arms' share of it, and the line with the die over it, dp.
const HOME_ARM: f32 = 0.3;
const HOME_LINE_OVER: f32 = 2.5;
const PUT_BACK: (f32, f32) = (72.0, 16.0);

/// A turn about the table's upright.
fn yaw(a: f64) -> Quat {
    Quat { w: (a / 2.0).cos(), x: 0.0, y: 0.0, z: (a / 2.0).sin() }
}

/// How the dice lie in front of the field before they are thrown (`RESTING`): square to the table, a little turned.
#[allow(clippy::approx_constant)] // Kotlin's own figure, which a throw's start is stamped from.
pub fn resting() -> [Quat; 2] {
    let quarter = Quat { w: 0.707_106_78, x: 0.707_106_78, y: 0.0, z: 0.0 };
    [yaw(0.32), yaw(-0.27).times(quarter).normalized()]
}

/// How the table's own die lies at home (`DIE_HOME`).
pub fn die_home() -> Quat {
    yaw(0.42)
}

fn shape_of(coin: bool) -> Shape {
    if coin { Shape::Coin } else { Shape::Die }
}

/// A seat's two dice in the hand (`DiceCarry`): where on the table, dp, and how each is turned.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct DiceCarry {
    pub seat: i32,
    pub at: (f32, f32),
    pub held: Vec<Quat>,
}

/// The table's own die or coin in the hand (`ChanceCarry`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct ChanceCarry {
    pub seat: i32,
    pub coin: bool,
    pub at: (f32, f32),
    pub held: Quat,
}

/// How far into its throw something is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Since {
    /// It lay there when the table was first drawn: at rest.
    Ever,
    /// Just thrown: it sets off with the next frame, and until then stands where it left the hand.
    Due,
    At(i64),
}

/// Something thrown, as it is seen.
#[derive(Debug, Clone)]
struct Flight<K> {
    of: K,
    run: Rc<Run>,
    since: Since,
}

impl<K> Flight<K> {
    /// Seconds since it was thrown.
    fn elapsed(&self, now: i64) -> f64 {
        match self.since {
            Since::Ever => f64::MAX,
            Since::Due => 0.0,
            Since::At(since) => (now - since).max(0) as f64 / 1000.0,
        }
    }

    fn in_air(&self, now: i64) -> bool {
        self.elapsed(now) < self.run.duration()
    }
}

/// Everything thrown on the table, and how far each throw has come.
#[derive(Default)]
pub(super) struct Dice {
    runs: DiceRuns,
    tosses: TossRuns,
    /// Each seat's throw of the opening roll; none while no roll is in play, or before it was first drawn.
    opening: Option<[Option<Flight<DiceThrow>>; 2]>,
    /// The table's dice and coins lying out; none while the opening roll is in play, or before they were first drawn.
    lying: Option<Vec<Flight<Chance>>>,
    now: i64,
}

impl Dice {
    /// The table as it is now: what is new in it was thrown a moment ago; what was there when it was first drawn lies still.
    /// Over a replay an opening roll shows no dice, its own or the table's.
    pub fn see(&mut self, s: &DuelState, replayed: bool) {
        let rolled = s.opening.as_ref().filter(|o| !o.decided());
        let roll = rolled.filter(|_| !replayed);
        let first = self.opening.is_none();
        self.opening = roll.map(|o| {
            let mut was = self.opening.take().unwrap_or_default();
            [0, 1].map(|seat| {
                let of = o.throws.get(seat)?.as_ref()?;
                let known = was[seat].take();
                Some(known.filter(|f| f.of == *of).unwrap_or_else(|| Flight {
                    of: of.clone(),
                    run: self.runs.of(of),
                    since: if first { Since::Ever } else { Since::Due },
                }))
            })
        });
        let first = self.lying.is_none();
        self.lying = rolled.is_none().then(|| {
            let was = self.lying.take().unwrap_or_default();
            let fly = |c: &Chance| {
                was.iter().find(|f| f.of == *c).cloned().unwrap_or_else(|| Flight {
                    of: c.clone(),
                    run: self.tosses.of(shape_of(c.coin), &c.toss),
                    since: if first { Since::Ever } else { Since::Due },
                })
            };
            s.chance.iter().map(fly).collect()
        });
    }

    fn lying(&self) -> &[Flight<Chance>] {
        self.lying.as_deref().unwrap_or_default()
    }

    fn thrown(&self, seat: i32) -> Option<&Flight<DiceThrow>> {
        self.opening.as_ref()?.get(usize::try_from(seat).ok()?)?.as_ref()
    }

    /// The time of a frame.
    pub fn step(&mut self, time: i64) {
        self.now = time;
        let set_off = |since: &mut Since| {
            if *since == Since::Due {
                *since = Since::At(time);
            }
        };
        self.opening.iter_mut().flatten().flatten().for_each(|f| set_off(&mut f.since));
        self.lying.iter_mut().flatten().for_each(|f| set_off(&mut f.since));
    }

    /// Whether anything is in the air: the table asks for frames only then.
    pub fn moving(&self) -> bool {
        self.opening.iter().flatten().flatten().any(|f| f.in_air(self.now))
            || self.lying().iter().any(|f| f.in_air(self.now))
    }

    /// Whether a seat's dice of the opening roll are still in the air (`diceRolling`): the log holds their numbers back.
    pub fn rolling(&self, seat: i32) -> bool {
        self.thrown(seat).is_some_and(|f| f.in_air(self.now))
    }

    /// Whether a seat's own die or coin is still in the air (`chanceRolling`).
    pub fn tossed(&self, seat: i32, coin: bool) -> bool {
        self.lying().iter().any(|f| f.of.seat == seat && f.of.coin == coin && f.in_air(self.now))
    }

    /// Everything as it lies: another duel, or the page come back to.
    pub fn forget(&mut self) {
        self.opening = None;
        self.lying = None;
    }

    /// Where each die and coin lying out is pressed.
    pub fn out(&self, stage: &DiceStage) -> Vec<Out> {
        let lies = |f: &Flight<Chance>| {
            let (seat, coin) = (f.of.seat, f.of.coin);
            let rest = *f.run.rest().first()?;
            let (home, seen) = (stage.home(seat)?, drawn_at(stage, seat, stage.shown(seat, rest.p, f.of.toss.far())));
            Some(Out { seat, coin, rest, at: seen, reach: reach_of(&home, coin) })
        };
        self.lying().iter().filter_map(lies).collect()
    }
}

/// A die or coin lying out: how it lies in its seat's arena, and where on the table it is pressed, dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Out {
    pub seat: i32,
    pub coin: bool,
    pub rest: Pose,
    pub at: (f32, f32),
    pub reach: f32,
}

/// How far from the middle of a die or coin a press is still on it, dp.
fn reach_of(home: &neue_core::duel::dice::stage::Home, coin: bool) -> f32 {
    if coin { home.coin_radius() + home.size * 0.2 } else { home.size * 0.75 }
}

/// `drawnAt`: where a die or coin lying at a point of a seat's arena is drawn, dp.
fn drawn_at(stage: &DiceStage, seat: i32, p: V3) -> (f32, f32) {
    let seen = stage.project(stage.to_table(seat, p));
    (seen.x, seen.y)
}

/// `homeIn`: where a seat's die or coin is kept, as a point of its arena.
fn home_in(stage: &DiceStage, seat: i32, coin: bool) -> Option<V3> {
    let home = stage.home(seat)?;
    let (x, y) = if coin { home.coin } else { home.die };
    Some(stage.under(seat, x, y, if coin { COIN_H } else { 0.5 }))
}

fn box_round(points: impl Iterator<Item = (f32, f32)>) -> Slot {
    let far = f32::INFINITY;
    let (l, t, r, b) =
        points.fold((far, far, -far, -far), |(l, t, r, b), (x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)));
    Slot { left: l, top: t, width: r - l, height: b - t }
}

/// `restBox`: where a seat's resting dice are drawn, grown a little to take a press.
pub(super) fn rest_box(stage: &DiceStage, seat: i32) -> Option<Slot> {
    let arena = stage.arena(seat)?;
    let corners = [(-0.75, -0.75), (-0.75, 0.75), (0.75, -0.75), (0.75, 0.75)];
    let round = arena.rest.iter().flat_map(|p| corners.map(|(dx, dy)| p.plus(V3::of(dx, dy, 0.0))));
    Some(box_round(round.map(|p| stage.to_table(seat, p)).map(|at| (at.x as f32, at.y as f32))))
}

/// `dieBox`: where a die is drawn: the box round its eight corners.
fn die_box(stage: &DiceStage, seat: i32, pose: Pose) -> Slot {
    let half = |bit: u32| move |i: u32| if i & bit == 0 { -0.5 } else { 0.5 };
    let corners = (0..8).map(|i| V3::of(half(1)(i), half(2)(i), half(4)(i)));
    box_round(corners.map(|c| drawn_at(stage, seat, pose.p.plus(pose.q.rotate(c)))))
}

/// `faceSeen`: whether a face of a die is turned to the eye.
fn face_seen(stage: &DiceStage, seat: i32, pose: Pose, face: usize) -> bool {
    let normal = NORMALS[face];
    let at = stage.to_table(seat, pose.p.plus(pose.q.rotate(normal.times(0.5))));
    stage.faces(at, stage.dir_to_table(seat, pose.q.rotate(normal)))
}

/// The numbers on a thrown die: the face left up reads `value`, and those in view as it left the hand keep theirs where
/// they can.
fn numbered(stage: &DiceStage, seat: i32, (run, die): (&Run, usize), value: i32, variety: i32) -> Label {
    let first = run.frames.first().and_then(|f| f.dice.get(die)).copied();
    let seen: Vec<usize> =
        (0..6).filter(|face| first.is_some_and(|pose| face_seen(stage, seat, pose, *face))).collect();
    let up = run.up.get(die).copied().unwrap_or(faces::PZ);
    faces::relabel(up, value, &STANDARD, &seen, variety).unwrap_or(STANDARD)
}

/// Something to draw.
#[derive(Debug, Clone, Copy)]
enum Thing {
    Die(Label),
    /// Heads on its upper face, 1, or its lower, -1.
    Coin(i32),
}

/// A die or coin to draw: whose arena it is in, how it lies there, and what it is.
struct Shot {
    seat: i32,
    pose: Pose,
    thing: Thing,
}

/// The dice of the opening roll, as they are now.
fn opening_shots(v: &View<'_>, dice: &Dice, stage: &DiceStage) -> Vec<Shot> {
    let mut out = Vec::new();
    let Some(o) = &v.state().opening else { return out };
    for seat in 0..2 {
        let Some(arena) = stage.arena(seat) else { continue };
        let values = usize::try_from(seat).ok().and_then(|i| o.dice.get(i)).cloned().unwrap_or_default();
        let mut add = |pose: Pose, label: Label| out.push(Shot { seat, pose, thing: Thing::Die(label) });
        if let Some(carry) = v.duels.dice_carry.as_ref().filter(|c| c.seat == seat) {
            let at = stage.under(seat, carry.at.0, carry.at.1, HELD);
            for (d, q) in carry.held.iter().enumerate() {
                let side = if d == 0 { -SPREAD / 2.0 } else { SPREAD / 2.0 };
                add(Pose { p: at.plus(V3::of(side, 0.0, 0.0)), q: *q }, STANDARD);
            }
        } else if let Some(f) = dice.thrown(seat).filter(|_| values.len() == 2) {
            for ((d, pose), value) in f.run.at(f.elapsed(dice.now)).into_iter().enumerate().zip(&values) {
                let variety = o.round.wrapping_add(i32::from(d == 1));
                add(pose, numbered(stage, seat, (&f.run, d), *value, variety));
            }
        } else {
            for (p, q) in arena.rest.into_iter().zip(resting()) {
                add(Pose { p, q }, STANDARD);
            }
        }
    }
    out
}

/// Each seat's own die and coin, as they are now.
fn chance_shots(v: &View<'_>, dice: &Dice, stage: &DiceStage) -> Vec<Shot> {
    let mut out = Vec::new();
    let coin_or = |coin: bool, label: Label| if coin { Thing::Coin(1) } else { Thing::Die(label) };
    for seat in 0..2 {
        for coin in [false, true] {
            let Some(home) = home_in(stage, seat, coin) else { continue };
            if let Some(carry) = v.duels.chance_carry.filter(|c| c.seat == seat && c.coin == coin) {
                let p = stage.under(seat, carry.at.0, carry.at.1, HELD);
                out.push(Shot { seat, pose: Pose { p, q: carry.held }, thing: coin_or(coin, STANDARD) });
                continue;
            }
            let Some(f) = dice.lying().iter().find(|f| f.of.seat == seat && f.of.coin == coin) else {
                let q = if coin { Quat::IDENTITY } else { die_home() };
                out.push(Shot { seat, pose: Pose { p: home, q }, thing: coin_or(coin, STANDARD) });
                continue;
            };
            let elapsed = f.elapsed(dice.now);
            let Some(pose) = f.run.at(elapsed).first().copied() else { continue };
            // Past the middle row, folded onto the table this window draws: never off it.
            let mut p = stage.shown(seat, pose.p, f.of.toss.far());
            if f.of.toss.from_corner() && elapsed < GLIDE {
                p = home.plus(p.minus(home).times(elapsed / GLIDE));
            }
            let thing = if coin {
                // The face the physics leaves up reads the stamped side.
                Thing::Coin(if (f.run.up.first() == Some(&0)) == f.of.heads() { 1 } else { -1 })
            } else {
                Thing::Die(numbered(stage, seat, (&f.run, 0), f.of.value, f.of.value))
            };
            out.push(Shot { seat, pose: Pose { p, q: pose.q }, thing });
        }
    }
    out
}

/// The dice and the coin over the table, with the marks that ask for them. While the opening roll is in play its dice are
/// the table's; after it, each seat's own.
pub(super) fn draw(v: &View<'_>, out: &mut Layers<'_>) {
    let (kit, l) = (v.kit, v.layout());
    let (dice, stage) = (v.dice.borrow(), &v.scene.stage);
    let roll = v.state().opening.as_ref().filter(|o| !o.decided());
    let mut shots = match roll {
        None => chance_shots(v, &dice, stage),
        Some(_) if v.duels.replay.is_none() => opening_shots(v, &dice, stage),
        Some(_) => Vec::new(),
    };
    // Back to front: the farthest from the eye first.
    let eye = stage.eye();
    let away = |shot: &Shot| stage.to_table(shot.seat, shot.pose.p).minus(eye).length();
    shots.sort_by(|a, b| away(b).total_cmp(&away(a)));
    let inked = Inked::of(kit);
    let mut strokes = Vec::new();
    for shot in &shots {
        match shot.thing {
            Thing::Die(label) => die(stage, shot, &label, &inked, &mut strokes),
            Thing::Coin(heads) => coin(stage, shot, heads, &inked, &mut strokes),
        }
    }
    let size = vec![Modifier::Width(kit.px(l.width)), Modifier::Height(kit.px(l.height))];
    out.put(DICE_Z, (0.0, 0.0), Node::space().with(Modifier::Draw(painter(strokes))).outside(size));
    if let Some(o) = roll.filter(|_| v.duels.dice_carry.is_none()) {
        for seat in (0..2).filter(|seat| o.waits_on(*seat) && v.duels.may_roll(v.app, *seat, v.scene.both)) {
            if let Some(at) = rest_box(stage, seat) {
                rest_marks(kit, out, at, seat, seat == l.bottom || !l.two_sided);
            }
        }
    }
    if let Some((carry, home)) = v.duels.chance_carry.and_then(|c| Some((c, stage.home(c.seat)?))) {
        let below = !stage.arena(carry.seat).is_some_and(|a| a.turned);
        home_marks(kit, out, home.target(carry.coin), home.over(carry.coin, carry.at.0, carry.at.1), below);
    }
}

/// Where every die of the opening roll lies once still: a thrown one where its run ends, another at rest.
pub(super) fn come_to_rest(v: &View<'_>) -> Vec<Slot> {
    let (dice, stage) = (v.dice.borrow(), &v.scene.stage);
    let mut out = Vec::new();
    for seat in 0..2 {
        if let Some(f) = dice.thrown(seat) {
            out.extend(f.run.at(f.run.duration()).into_iter().map(|pose| die_box(stage, seat, pose)));
        } else if let Some(arena) = stage.arena(seat) {
            out.extend(arena.rest.into_iter().zip(resting()).map(|(p, q)| die_box(stage, seat, Pose { p, q })));
        }
    }
    out
}

/// `RestMarks`: the resting dice asking to be thrown: crop marks round them, and a caption toward the middle of the table,
/// where the hand is not.
fn rest_marks(kit: &Kit, out: &mut Layers<'_>, at: Slot, seat: i32, above: bool) {
    let round = at.inflated(MARK_PAD);
    let least = kit.px(round.width).min(kit.px(round.height)) as f32;
    let arm = (MARK_ARM * kit.density).min(least / 3.0);
    let marks = Modifier::Draw(crop(kit, arm, MARK_LINE));
    let named = boxed(kit, round, Vec::new()).with(marks).outside(vec![Modifier::Named(format!("duel:dice:{seat}"))]);
    out.put(DICE_Z, (round.left, round.top), named);
    let (width, height) = CAPTION;
    let top = if above { round.top - height } else { round.bottom() };
    let at = Slot { left: round.center_x() - width / 2.0, top, width, height };
    out.put(DICE_Z, (at.left, at.top), boxed(kit, at, vec![tagged(kit, "Drag to throw", false, 4.0, 0.0)]));
}

/// `HomeMarks`: a carried die's or coin's home asking for it back, heavier where letting go puts it back.
fn home_marks(kit: &Kit, out: &mut Layers<'_>, at: Slot, over: bool, below: bool) {
    let z = DICE_Z - 0.5;
    let line = if over { HOME_LINE_OVER } else { MARK_LINE };
    let marks = Modifier::Draw(crop(kit, at.width * HOME_ARM * kit.density, line));
    out.put(z, (at.left, at.top), boxed(kit, at, Vec::new()).with(marks));
    let (width, height) = PUT_BACK;
    let top = if below { at.bottom() + 2.0 } else { at.top - height - 2.0 };
    let word = Slot { left: at.center_x() - width / 2.0, top, width, height };
    let (ground, words) = if over { (kit.colors.ink, kit.colors.paper) } else { (kit.colors.paper, kit.colors.ink) };
    let inset = kit.px(4.0);
    let said = kit
        .nu_text("Put back", Role::Label, words, Some(1), TextAlign::Left)
        .outside(vec![super::marks::block(ground), Modifier::Padding(inset, 0, inset, 0)]);
    out.put(z, (word.left, word.top), boxed(kit, word, vec![said]));
}

/// Crop marks at the four corners of a box, each arm `arm` pixels long and `line` dp wide.
fn crop(kit: &Kit, arm: f32, line: f32) -> Painter {
    let (ink, wide) = (kit.colors.ink, line * kit.density);
    Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        let paint = Stroke { wide, ink }.paint();
        let (x, y, h) = (at.x as f32, at.y as f32, wide / 2.0);
        let (right, foot) = (at.width as f32 - h, at.height as f32 - h);
        for (cx, cy, dx, dy) in
            [(h, h, 1.0, 1.0), (right, h, -1.0, 1.0), (h, foot, 1.0, -1.0), (right, foot, -1.0, -1.0)]
        {
            canvas.draw_line((x + cx, y + cy), (x + cx + dx * arm, y + cy), &paint);
            canvas.draw_line((x + cx, y + cy), (x + cx, y + cy + dy * arm), &paint);
        }
    }))
}

// ---- drawn --------------------------------------------------------------------------------------------------------------

/// The light, from above the person's left shoulder (`LIGHT`): a face's shade in ink is how far it turns from it.
fn light() -> V3 {
    V3::of(-0.45, 0.35, 1.0).normalized()
}

/// What a die and a coin are drawn with, and how many pixels a dp is.
struct Inked {
    ink: Color,
    paper: Color,
    /// The steps of ink over a face as it turns from the light.
    steps: [Color; 3],
    density: f32,
    light: V3,
}

impl Inked {
    fn of(kit: &Kit) -> Self {
        let c: &Colors = &kit.colors;
        Inked { ink: c.ink, paper: c.paper, steps: [c.ink06, c.ink12, c.ink25], density: kit.density, light: light() }
    }

    /// `shade`: none on top, the faintest to the darkest down the sides.
    fn shade(&self, normal: V3) -> Option<Color> {
        let lit = normal.dot(self.light);
        match lit {
            _ if lit > 0.8 => None,
            _ if lit > 0.45 => Some(self.steps[0]),
            _ if lit > 0.1 => Some(self.steps[1]),
            _ => Some(self.steps[2]),
        }
    }

    /// How wide an edge is drawn at a seat's side of the table, pixels.
    fn edge(&self, stage: &DiceStage, seat: i32) -> f32 {
        let scale = stage.arena(seat).map_or(40.0, |a| a.scale);
        (scale * 0.028).clamp(1.0, 1.75) * self.density
    }
}

/// One thing the pen does, in pixels from the table's corner.
enum Mark {
    Fill(Path, Color),
    Outline(Path, Stroke),
    Line((f32, f32), (f32, f32), Stroke),
}

#[derive(Debug, Clone, Copy)]
struct Stroke {
    wide: f32,
    ink: Color,
}

impl Stroke {
    fn paint(self) -> Paint {
        let mut paint = Paint::default();
        paint.set_color(self.ink);
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(self.wide);
        paint
    }
}

fn painter(marks: Vec<Mark>) -> Painter {
    Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        canvas.save();
        canvas.translate((at.x as f32, at.y as f32));
        for mark in &marks {
            match mark {
                Mark::Fill(path, colour) => {
                    let mut paint = Paint::default();
                    paint.set_color(*colour);
                    paint.set_anti_alias(true);
                    canvas.draw_path(path, &paint);
                }
                Mark::Outline(path, stroke) => {
                    canvas.draw_path(path, &stroke.paint());
                }
                Mark::Line(a, b, stroke) => {
                    canvas.draw_line(*a, *b, &stroke.paint());
                }
            }
        }
        canvas.restore();
    }))
}

fn closed(points: impl Iterator<Item = (f32, f32)>) -> Path {
    let mut path = PathBuilder::new();
    for (i, at) in points.enumerate() {
        if i == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    path.close();
    path.detach()
}

/// `n` points round a circle, for a round edge in any plane.
fn ring(n: u32, step: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
    (0..n).map(|i| step(f64::from(i))).map(|a| (a.cos(), a.sin())).collect()
}

/// A shot's own points, as they are seen.
struct Eye<'a> {
    stage: &'a DiceStage,
    shot: &'a Shot,
    density: f32,
}

impl Eye<'_> {
    fn screen(&self, body: V3) -> (f32, f32) {
        let (x, y) = drawn_at(self.stage, self.shot.seat, self.on_arena(body));
        (x * self.density, y * self.density)
    }

    fn on_arena(&self, body: V3) -> V3 {
        self.shot.pose.p.plus(self.shot.pose.q.rotate(body))
    }

    fn normal(&self, body: V3) -> V3 {
        self.stage.dir_to_table(self.shot.seat, self.shot.pose.q.rotate(body))
    }

    /// Whether what is at a point of the body, facing `normal` on the table, is turned to the eye.
    fn faces(&self, body: V3, normal: V3) -> bool {
        self.stage.faces(self.stage.to_table(self.shot.seat, self.on_arena(body)), normal)
    }
}

/// `drawDie`: the faces turned to the eye, each its paper, its shade, its pips in its own perspective and its edge.
fn die(stage: &DiceStage, shot: &Shot, label: &Label, inked: &Inked, out: &mut Vec<Mark>) {
    let eye = Eye { stage, shot, density: inked.density };
    let edge = Stroke { wide: inked.edge(stage, shot.seat), ink: inked.ink };
    let pip_ring = ring(12, |i| i * std::f64::consts::PI / 6.0);
    for (face, middle) in NORMALS.iter().enumerate() {
        let normal = eye.normal(*middle);
        if !eye.faces(middle.times(0.5), normal) {
            continue;
        }
        let outline = closed(faces::corners(face).into_iter().map(|b| eye.screen(b)));
        out.push(Mark::Fill(outline.clone(), inked.paper));
        out.extend(inked.shade(normal).map(|ink| Mark::Fill(outline.clone(), ink)));
        let (across, up) = faces::axes(face);
        for (u, v) in faces::pips(label[face]) {
            let centre = faces::pip_at(face, *u, *v);
            let round = pip_ring
                .iter()
                .map(|(cu, sv)| eye.screen(centre.plus(across.times(cu * PIP_RADIUS)).plus(up.times(sv * PIP_RADIUS))));
            out.push(Mark::Fill(closed(round), inked.ink));
        }
        out.push(Mark::Outline(outline, edge));
    }
}

/// `drawCoin`: its rim's band where it faces the eye, then the face toward the eye with a ring and its letter, H on the side
/// `heads` says and T on the other.
fn coin(stage: &DiceStage, shot: &Shot, heads: i32, inked: &Inked, out: &mut Vec<Mark>) {
    let eye = Eye { stage, shot, density: inked.density };
    let edge = Stroke { wide: inked.edge(stage, shot.seat), ink: inked.ink };
    let rim = ring(32, |i| i * 2.0 * std::f64::consts::PI / 32.0);
    let up = eye.normal(V3::UP);
    let turned = |side: i32| eye.faces(V3::of(0.0, 0.0, f64::from(side) * COIN_H), up.times(f64::from(side)));
    let face = |side: i32| {
        closed(rim.iter().map(|(cu, sv)| eye.screen(V3::of(COIN_R * cu, COIN_R * sv, f64::from(side) * COIN_H))))
    };
    let near = if turned(1) { 1 } else { -i32::from(turned(-1)) };
    // The far face first, its outline the edge of the coin where the band does not cover it.
    let far = face(if near == 0 { -1 } else { -near });
    out.push(Mark::Fill(far.clone(), inked.paper));
    out.push(Mark::Outline(far, edge));
    for (i, (c0, s0)) in rim.iter().enumerate() {
        let (c1, s1) = rim[(i + 1) % rim.len()];
        let middle = V3::of(COIN_R * (c0 + c1) / 2.0, COIN_R * (s0 + s1) / 2.0, 0.0);
        let normal = eye.normal(middle.normalized());
        if !eye.faces(middle, normal) {
            continue;
        }
        let on = |c: f64, s: f64, h: f64| eye.screen(V3::of(COIN_R * c, COIN_R * s, h));
        let (a, b) = (on(*c0, *s0, COIN_H), on(c1, s1, COIN_H));
        let (d, e) = (on(c1, s1, -COIN_H), on(*c0, *s0, -COIN_H));
        let band = closed([a, b, d, e].into_iter());
        out.push(Mark::Fill(band.clone(), inked.paper));
        out.push(Mark::Fill(band, inked.shade(normal).unwrap_or(inked.steps[0])));
        out.push(if near >= 0 { Mark::Line(e, d, edge) } else { Mark::Line(a, b, edge) });
    }
    if near == 0 {
        return;
    }
    let toward = face(near);
    out.push(Mark::Fill(toward.clone(), inked.paper));
    out.extend(inked.shade(up.times(f64::from(near))).map(|ink| Mark::Fill(toward.clone(), ink)));
    out.push(Mark::Outline(toward, edge));
    // Its ring and its letter, read the right way round from outside the face, upright to the seat that threw it.
    let (z, mirror) = (f64::from(near) * COIN_H, if near > 0 { 1.0 } else { -1.0 });
    let on = |u: f64, v: f64| eye.screen(V3::of(COIN_R * u * mirror, -COIN_R * v, z));
    let inner = closed(rim.iter().map(|(cu, sv)| on(0.78 * cu, 0.78 * sv)));
    out.push(Mark::Outline(inner, Stroke { wide: edge.wide * 0.8, ..edge }));
    let letter: &[[f64; 4]] = if near == heads {
        &[[-0.26, -0.34, -0.26, 0.34], [0.26, -0.34, 0.26, 0.34], [-0.26, 0.0, 0.26, 0.0]]
    } else {
        &[[-0.3, 0.34, 0.3, 0.34], [0.0, 0.34, 0.0, -0.34]]
    };
    let pen = Stroke { wide: edge.wide * 2.2, ..edge };
    out.extend(letter.iter().map(|[u0, v0, u1, v1]| Mark::Line(on(*u0, *v0), on(*u1, *v1), pen)));
}

// ---- pressed ------------------------------------------------------------------------------------------------------------

/// What of the dice a press is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Piece {
    /// A seat's two dice of the opening roll, at rest.
    Opening(i32),
    /// A seat's own die or coin, and how it lies where it is out.
    Own { seat: i32, coin: bool, lying: Option<Pose> },
}

impl super::scene::Scene {
    /// The dice or coin under a point of the table that may be thrown now: the opening roll's while it is in play
    /// (`diceAt`); after it (`chanceAt`) one lying where it landed first, then those kept beside each Extra Deck.
    pub fn piece_at(&self, app: &App, duels: &Duels, (x, y): (f32, f32)) -> Option<Piece> {
        let may = |seat: i32| duels.may_roll(app, seat, self.both);
        let stage = &self.stage;
        if let Some(o) = self.state.opening.as_ref().filter(|o| !o.decided()) {
            let on = |seat: &i32| {
                o.waits_on(*seat) && may(*seat) && rest_box(stage, *seat).is_some_and(|b| b.contains(x, y))
            };
            return (0..2).find(on).map(Piece::Opening);
        }
        let seats: Vec<i32> = (0..2).filter(|seat| may(*seat) && stage.home(*seat).is_some()).collect();
        for seat in &seats {
            let on = |o: &&Out| o.seat == *seat && (x - o.at.0).abs() <= o.reach && (y - o.at.1).abs() <= o.reach;
            if let Some(o) = self.out.iter().find(on) {
                return Some(Piece::Own { seat: *seat, coin: o.coin, lying: Some(o.rest) });
            }
        }
        seats.iter().find_map(|seat| {
            let home = stage.home(*seat)?;
            let out = |coin: bool| self.out.iter().any(|o| o.seat == *seat && o.coin == coin);
            let on = |coin: bool| if coin { home.on_coin(x, y) } else { home.on_die(x, y) };
            let coin = [false, true].into_iter().find(|coin| !out(*coin) && on(*coin))?;
            Some(Piece::Own { seat: *seat, coin, lying: None })
        })
    }

    /// The dice or coin the pointer is on, where they stand, dp, and what a press on them does, in words.
    pub fn piece_words(&self, app: &App, duels: &Duels, at: (f32, f32)) -> Option<(String, Slot, String)> {
        let square = |(x, y): (f32, f32), r: f32| Slot { left: x - r, top: y - r, width: 2.0 * r, height: 2.0 * r };
        Some(match self.piece_at(app, duels, at)? {
            Piece::Opening(seat) => (format!("duel:dice:{seat}"), rest_box(&self.stage, seat)?, "Throw".to_string()),
            Piece::Own { seat, coin, lying } => {
                let verb = if coin { "Flip" } else { "Roll" };
                let home = self.stage.home(seat)?;
                let out = self.out.iter().find(|o| lying.is_some() && o.seat == seat && o.coin == coin);
                let middle = out.map_or(if coin { home.coin } else { home.die }, |o| o.at);
                let words = if out.is_some() {
                    format!("{verb} again \u{b7} double-click puts it back")
                } else {
                    verb.to_string()
                };
                (format!("duel:chance:{seat}:{coin}"), square(middle, reach_of(&home, coin)), words)
            }
        })
    }
}

/// How long a hand's speed is read over as it lets go, ms, and the least of it that is a speed.
const TRAIL_MS: i64 = 100;
const STILL_MS: i64 = 8;

/// Dice or a coin in the hand (`fling`): they tumble a little as the pointer goes, a roll about the line square to its way.
#[derive(Debug, Clone)]
pub(super) struct Fling {
    pub piece: Piece,
    /// Where they were picked up, and where they are, dp.
    from: (f32, f32),
    at: (f32, f32),
    held: Vec<Quat>,
    /// They went past the slop: a throw, no click.
    pub moved: bool,
    /// How the path curved: a twist for the throw.
    wobble: f64,
    heading: Option<(f32, f32)>,
    /// Where the pointer was over the last of its way, and when.
    trail: Vec<(i64, f32, f32)>,
}

impl Fling {
    /// A press on `piece` picks it up as it lies.
    pub fn pick(duels: &mut Duels, piece: Piece, at: (f32, f32), time: i64) -> Self {
        let held = match piece {
            Piece::Opening(_) => resting().to_vec(),
            Piece::Own { lying: Some(rest), .. } => vec![rest.q],
            Piece::Own { coin, .. } => vec![if coin { Quat::IDENTITY } else { die_home() }],
        };
        let trail = vec![(time, at.0, at.1)];
        let fling = Fling { piece, from: at, at, held, moved: false, wobble: 0.0, heading: None, trail };
        duels.carrying = true;
        fling.shown(duels);
        fling
    }

    /// What is in the hand, where the table draws it.
    fn shown(&self, duels: &mut Duels) {
        match self.piece {
            Piece::Opening(seat) => {
                duels.dice_carry = Some(DiceCarry { seat, at: self.at, held: self.held.clone() });
            }
            Piece::Own { seat, coin, .. } => {
                duels.chance_carry = Some(ChanceCarry { seat, coin, at: self.at, held: self.held[0] });
            }
        }
    }

    fn seat(&self) -> i32 {
        match self.piece {
            Piece::Opening(seat) | Piece::Own { seat, .. } => seat,
        }
    }

    fn passes(&mut self, at: (f32, f32), time: i64) {
        self.trail.push((time, at.0, at.1));
        while self.trail.len() > 2 && time - self.trail[0].0 > TRAIL_MS {
            self.trail.remove(0);
        }
    }

    /// The hand goes to a point.
    pub fn goes(&mut self, duels: &mut Duels, stage: &DiceStage, at: (f32, f32), time: i64) {
        self.passes(at, time);
        self.moved |= (at.0 - self.from.0).hypot(at.1 - self.from.1) > crate::fingers::SLOP_DP;
        let step = (at.0 - self.at.0, at.1 - self.at.1);
        let far = step.0.hypot(step.1);
        if far > 0.01 {
            let v = stage.velocity(self.seat(), step.0, step.1, HELD);
            let axis = V3::UP.cross(v);
            let half = axis.length() * 0.5 / 2.0;
            if half * 2.0 > 1e-6 {
                let n = axis.normalized().times(half.sin());
                let turn = Quat { w: half.cos(), x: n.x, y: n.y, z: n.z };
                self.held.iter_mut().for_each(|q| *q = turn.times(*q).normalized());
            }
            let dir = (step.0 / far, step.1 / far);
            if let Some(was) = self.heading {
                let curve = f64::from(was.0 * dir.1 - was.1 * dir.0);
                self.wobble = (self.wobble + curve * 3.0).clamp(-24.0, 24.0);
            }
            self.heading = Some(dir);
        }
        self.at = at;
        self.shown(duels);
    }

    /// The hand lets go: how fast it went over the last of its way, dp a second.
    fn speed(&self) -> (f32, f32) {
        let (Some(first), Some(last)) = (self.trail.first(), self.trail.last()) else { return (0.0, 0.0) };
        let ms = last.0 - first.0;
        if ms <= STILL_MS {
            return (0.0, 0.0);
        }
        let dt = ms as f32 / 1000.0;
        ((last.1 - first.1) / dt, (last.2 - first.2) / dt)
    }

    /// The hand comes up at a point: thrown as it went, put back where it was let go over its home, and with a click thrown
    /// with no hand behind it. A click on one lying out is not yet a throw: it is given back, to wait on a second.
    pub fn let_go(
        mut self,
        app: &App,
        duels: &mut Duels,
        scene: &super::scene::Scene,
        at: (f32, f32),
        time: i64,
    ) -> Option<Lying> {
        self.passes(at, time);
        empty_handed(duels);
        let (stage, seat) = (&scene.stage, self.seat());
        let (x, y) = self.at;
        let v = || {
            let (vx, vy) = self.speed();
            stage.velocity(seat, vx, vy, HELD)
        };
        match self.piece {
            Piece::Opening(_) => {
                let from = stage.under(seat, x, y, HELD);
                let toss = self.moved.then(|| DiceThrow::from_drag(from, &self.held, v(), self.wobble));
                duels.throw_dice(app, seat, toss);
            }
            Piece::Own { coin, lying, .. } => {
                if self.moved && stage.home(seat).is_some_and(|home| home.over(coin, x, y)) {
                    // One picked up from home is only set down again.
                    if lying.is_some() {
                        duels.stow_chance(app, seat, Some(coin));
                    }
                    return None;
                }
                if let Some(rest) = lying.filter(|_| !self.moved) {
                    return Some(Lying { seat, coin, rest });
                }
                let reach = reach_for(scene.state.solo);
                let toss = self.moved.then(|| {
                    // Back into the throw's own arena: past the middle row the table drawn here may be folded.
                    let from = stage.unshown(seat, stage.under(seat, x, y, HELD), reach);
                    toss_of(coin, from, self.held[0], v(), self.wobble, reach)
                });
                duels.throw_chance(app, seat, coin, toss);
            }
        }
        None
    }
}

/// Nothing is in the hand any more.
pub(super) fn empty_handed(duels: &mut Duels) {
    duels.carrying = false;
    duels.dice_carry = None;
    duels.chance_carry = None;
}

fn toss_of(coin: bool, at: V3, held: Quat, v: V3, wobble: f64, reach: f64) -> Toss {
    if coin { Toss::coin(at, held, v, wobble, reach) } else { Toss::die(at, held, v, wobble, reach) }
}

/// A die or coin lying out that was clicked: thrown again from where it lies unless a second click puts it back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Lying {
    pub seat: i32,
    pub coin: bool,
    rest: Pose,
}

impl Lying {
    /// Thrown again from where it lies: a short hop any way.
    pub fn hop(self, app: &App, duels: &mut Duels, solo: bool) {
        let bits = crate::library::new_id().replace('-', "");
        // Each from -1/2 to 1/2: a hop reads nothing, it only looks as a hop does.
        let any = |at: usize| {
            let part = bits.get(at..at + 6).and_then(|b| u32::from_str_radix(b, 16).ok()).unwrap_or(0);
            f64::from(part) / f64::from(0x0100_0000) - 0.5
        };
        let v = V3::of(any(0) * 10.0, any(6) * 10.0, 0.0);
        let wobble = any(20) * if self.coin { 8.0 } else { 16.0 };
        let toss = toss_of(self.coin, self.rest.p, self.rest.q, v, wobble, reach_for(solo));
        duels.throw_chance(app, self.seat, self.coin, Some(toss));
    }
}

#[cfg(test)]
mod tests {
    use neue_core::duel::dice::sim::ACROSS;
    use neue_core::duel::opening::Opening;

    use super::*;

    fn rolled(throws: [Option<DiceThrow>; 2]) -> DuelState {
        let mut s = DuelState::default();
        s.opening = Some(Opening { throws: throws.into(), ..Opening::default() });
        s
    }

    fn thrown(speed: f64) -> DiceThrow {
        DiceThrow::from_drag(V3::of(8.0, 7.0, HELD), &resting(), V3::of(3.0, -speed, 0.0), 1.0)
    }

    /// A table with the near seat's die lying out.
    fn out(value: i32) -> DuelState {
        let toss = Toss::die(V3::of(5.0, 6.0, HELD), die_home(), V3::of(4.0, -16.0, 0.0), 2.0, ACROSS);
        let mut s = DuelState::default();
        s.chance = vec![Chance { seat: 0, coin: false, value, toss }].into();
        s
    }

    #[test]
    fn a_throw_sets_off_with_its_first_frame_and_asks_for_frames_until_it_lands() {
        let mut dice = Dice::default();
        dice.see(&rolled([None, None]), false);
        dice.step(900);
        assert!(!dice.moving(), "dice at rest ask for nothing");
        let s = rolled([Some(thrown(20.0)), None]);
        dice.see(&s, false);
        assert!(dice.moving() && dice.rolling(0) && !dice.rolling(1));
        let flight = |dice: &Dice| dice.thrown(0).expect("a throw").elapsed(dice.now);
        dice.step(1_000);
        assert!(flight(&dice).abs() < 1e-9, "the frame it is first seen in");
        dice.see(&s, false);
        dice.step(1_250);
        assert!((flight(&dice) - 0.25).abs() < 1e-9);
        let long = dice.thrown(0).expect("a throw").run.duration();
        dice.step(1_000 + (long * 1_000.0) as i64 - 5);
        assert!(dice.moving());
        dice.step(1_000 + (long * 1_000.0) as i64 + 5);
        assert!(!dice.moving() && !dice.rolling(0));
    }

    #[test]
    fn what_lay_there_when_the_table_was_first_drawn_lies_still_and_is_not_thrown_again() {
        let mut dice = Dice::default();
        let s = out(3);
        dice.see(&s, false);
        dice.step(10);
        assert!(!dice.moving() && !dice.tossed(0, false));
        // The next throw plays, and one no longer there is forgotten.
        dice.see(&out(5), false);
        dice.step(20);
        assert!(dice.tossed(0, false) && !dice.tossed(0, true) && !dice.tossed(1, false));
        dice.see(&DuelState::default(), false);
        assert!(!dice.moving());
        dice.forget();
        dice.see(&s, false);
        assert!(!dice.moving());
    }

    #[test]
    fn a_face_turned_from_the_light_is_darker() {
        let steps = [Color::from_rgb(1, 1, 1), Color::from_rgb(2, 2, 2), Color::from_rgb(3, 3, 3)];
        let inked = Inked { ink: Color::BLACK, paper: Color::WHITE, steps, density: 2.0, light: light() };
        assert_eq!(inked.shade(V3::UP), None);
        assert_eq!(inked.shade(V3::of(0.0, 1.0, 0.0)), Some(steps[1]));
        assert_eq!(inked.shade(V3::of(0.0, -0.6, 0.8)), Some(steps[0]));
        assert_eq!(inked.shade(V3::of(1.0, 0.0, 0.0)), Some(steps[2]));
    }
}
