//! Her copies at work (`ChessyCrew.kt`; kai, 2026-10): one for each of Ai's tools that touches something on screen, blinked
//! in beside it, looking at it, saying what she does in a box and then what came of it. She teleports: closed to a line and
//! opened again, never a journey across the window. Nothing of them takes a press.
//!
//! A copy goes to a place by its name, a box named `spot:` and one of `chessy_crew`'s words where it is drawn now. She asks
//! for a tick while she blinks and for her face's own steps; at rest only to be let go on time, so none pile up over a night.

use std::rc::Rc;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy_crew::{self as plan, Side};
use neue_core::json::Object;
use neue_core::kotlin::trim;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Constraints, INFINITY, Modifier, Node, Painter, Rect, kotlin_round, measure};
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, Color, Paint, PaintStyle, Point, Rect as Area};

use super::LiveChessy;
use super::pictures::Assets;
use crate::builder::{DECK_WHEEL, POOL};
use crate::menus::IMPORT;
use crate::pages::builder::{EXPORT, HISTORY};
use crate::shell::{Ambient, App, Drawn, Held, TURN};

/// A copy's size, in dp (`ChessySizes.copy`).
pub const COPY: f32 = 112.0;
/// What a place she can go to is named with.
pub const SPOT: &str = "spot:";
/// The chat box's own Chessy and the panel she lives in: copies stand clear of both.
pub const CHAT: &str = "chessy.chat";
/// The panel she lives in.
pub const PANEL: &str = "chessy.panel";

/// What a page's place in the index is called by ([`plan::page`]).
const PAGE: &str = "page.";

/// How far she stands from what she works on, in dp.
const GAP: f32 = 10.0;
/// Between two frames of a blink, in milliseconds.
const FRAME_MS: i64 = 17;

/// The name of the box she goes to for `place`, for whatever draws it ([`Node::named`]).
pub fn spot(place: &str) -> String {
    format!("{SPOT}{place}")
}

/// One of her, out.
struct Copy {
    id: i32,
    target: plan::Rect,
    at: plan::Rect,
    side: Side,
    came: i64,
    say: String,
    mood: Expression,
    goes: Option<i64>,
    her: LiveChessy,
}

/// All of them, the oldest first (`ChessyCrew`).
#[derive(Default)]
pub struct Crew {
    copies: Vec<Copy>,
    last: i32,
    /// The time they were last drawn at.
    drawn: i64,
    /// The one beside the tool Ai runs now.
    pub(crate) at_work: Option<i32>,
}

impl Held for Crew {
    fn make(_app: &App) -> Self {
        Crew::default()
    }
}

/// Where `place` is drawn on the window, none when it is not on show: the box named for it, or what of the app's own already
/// stands there under a name the window gave it.
fn stands(drawn: &Drawn<'_>, place: &str) -> Option<plan::Rect> {
    let there = |[l, t, r, b]: [f32; 4]| Some(plan::Rect { l, t, r, b }).filter(|at| at.w() > 0.0 && at.h() > 0.0);
    let named = |name: &str| {
        let boxes = drawn.placed.targets(name).into_iter().filter(|(called, _)| called == name);
        boxes.filter_map(|(_, at)| there(at)).next_back()
    };
    let pressed = |name: &str| drawn.placed.press_at(name).and_then(there);
    named(&spot(place)).or_else(|| match place {
        plan::DECK => named(DECK_WHEEL),
        plan::POOL => named(POOL),
        plan::UNDO => pressed(HISTORY),
        plan::IMPORT => pressed(IMPORT),
        plan::EXPORT => pressed(EXPORT),
        _ => place.strip_prefix(PAGE).and_then(|page| pressed(&format!("{TURN}{page}"))),
    })
}

impl Crew {
    /// Sends a copy to where `tool` works, saying `line` (`act`); none when its work has no place on screen, and the one in
    /// the chat box says it alone.
    pub fn act(
        &mut self,
        drawn: &Drawn<'_>,
        (tool, input): (&str, Option<&Object>),
        line: &str,
        time: i64,
    ) -> Option<i32> {
        let window = plan::Rect { l: 0.0, t: 0.0, r: drawn.size.0 as f32, b: drawn.size.1 as f32 };
        let known = plan::spots_for(tool, input);
        let target = known.iter().find_map(|name| stands(drawn, name).filter(|at| at.overlaps(&window)))?;
        // The oldest still here blinks out to make room.
        let here = |copy: &Copy| copy.goes.is_none_or(|goes| goes > time);
        if self.copies.iter().filter(|copy| here(copy)).count() >= plan::MAX as usize
            && let Some(oldest) = self.copies.iter_mut().filter(|copy| here(copy)).min_by_key(|copy| copy.came)
        {
            oldest.goes = Some(oldest.goes.unwrap_or(i64::MAX).min(time + plan::BLINK_MS));
        }
        let mut taken: Vec<_> = self.copies.iter().filter(|copy| here(copy)).map(|copy| copy.at).collect();
        taken.extend([CHAT, PANEL].into_iter().filter_map(|name| stands(drawn, name)));
        let placed = plan::place(&target, &window, COPY * drawn.density, GAP * drawn.density, &taken);
        self.last += 1;
        let mut her = LiveChessy::new(COPY, (time as i32).wrapping_add(self.last), false);
        her.stands(whole(&placed.at));
        self.copies.push(Copy {
            id: self.last,
            target,
            at: placed.at,
            side: placed.side,
            came: time,
            say: line.to_string(),
            mood: Expression::Working,
            goes: None,
            her,
        });
        Some(self.last)
    }

    /// What came of copy `id`'s work: her last words, a face for it, and she leaves a little later (`done`).
    pub fn done(&mut self, id: i32, summary: &str, failed: bool, time: i64) {
        let Some(copy) = self.copies.iter_mut().find(|copy| copy.id == id) else { return };
        if !trim(summary).is_empty() {
            copy.say = summary.to_string();
        }
        copy.mood = if failed { Expression::Oops } else { Expression::Done };
        copy.goes = Some(plan::leaves(time));
    }

    /// Steps them to `time`, letting go of those that have left. Whether they are to be drawn again.
    pub fn tick(&mut self, time: i64, ambient: &Ambient) -> bool {
        let before = self.copies.len();
        self.copies.retain(|copy| copy.goes.is_none_or(|goes| time < goes));
        let mut again = self.copies.len() != before;
        let awake = ambient.awake(time);
        if awake && self.stale(time) {
            self.drawn = time;
            again = true;
        }
        for copy in &mut self.copies {
            let due = copy.her.due();
            if time >= due && (awake || copy.her.settles(ambient).is_some()) {
                again |= copy.her.tick(time, ambient, copy.mood, Some((copy.target.cx(), copy.target.cy())));
            }
        }
        again
    }

    /// Whether any is drawn otherwise at `time` than she was last.
    fn stale(&self, time: i64) -> bool {
        self.copies.iter().any(|copy| {
            let shown = |at| plan::shown(at, copy.came, copy.goes).to_bits();
            shown(self.drawn) != shown(time)
        })
    }

    /// When they next want a tick, on the clock they are given (`crewClock`): every frame while one blinks, else when the
    /// next is to, and her face's steps; with nobody there, only when one is to be let go.
    pub fn wakes(&self, time: i64, ambient: &Ambient) -> Option<i64> {
        let awake = ambient.awake(time);
        let blinking = |copy: &Copy| awake && plan::blinking(time, copy.came, copy.goes);
        let mut next = self
            .copies
            .iter()
            .filter(|copy| !blinking(copy))
            .filter_map(|copy| plan::next_blink(time, copy.came, copy.goes, !awake))
            .min()
            .map(|wait| time + wait);
        let mut sooner = |at: i64| next = Some(next.map_or(at, |next| next.min(at)));
        if self.copies.iter().any(blinking) {
            // The first of a blink at once.
            sooner(if self.stale(time) { (self.drawn + FRAME_MS).max(time) } else { time + FRAME_MS });
        } else if awake && self.stale(time) {
            sooner(time);
        }
        for copy in &self.copies {
            let due = Some(copy.her.due()).filter(|due| ambient.awake(time.max(*due)));
            due.or_else(|| copy.her.settles(ambient)).into_iter().for_each(&mut sooner);
        }
        next
    }

    /// Where each is drawn, the oldest first.
    pub fn stands(&self) -> Vec<Rect> {
        self.copies.iter().map(|copy| whole(&copy.at)).collect()
    }

    /// Whether none is out.
    pub fn is_empty(&self) -> bool {
        self.copies.is_empty()
    }

    /// Them over a window `width` pixels wide (`ChessyCrewLayer`): what each points at, then each with her words.
    pub fn draw(&self, kit: &Kit, all: Option<&Rc<Assets>>, width: i32) -> Option<Node> {
        if self.copies.is_empty() {
            return None;
        }
        let marks: Vec<_> = self
            .copies
            .iter()
            .map(|copy| (copy.target, copy.at, copy.side, plan::shown(self.drawn, copy.came, copy.goes)))
            .collect();
        let (ink, density) = (kit.colors.ink, kit.density);
        let points = Painter::unknown(Rc::new(move |canvas: &Canvas, _: Rect| {
            for (target, at, side, k) in marks.iter().filter(|(.., k)| *k > 0.0) {
                points_at(canvas, (target, at, *side), density, (ink, *k));
            }
        }));
        let mut layers = vec![((0, 0), Node::space().with(Modifier::Draw(points)))];
        for copy in &self.copies {
            let k = plan::shown(self.drawn, copy.came, copy.goes);
            let at = whole(&copy.at);
            if let Some(all) = all {
                let her = copy.her.paints(all);
                let blinks = Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| {
                    let saved = canvas.save();
                    let middle = Point::new(r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0);
                    canvas.translate(middle).scale((1.0 + (1.0 - k) * 0.5, k * k)).translate((-middle.x, -middle.y));
                    if k < 1.0 {
                        let own = Area::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32);
                        canvas.save_layer_alpha_f(own, k);
                    }
                    her(canvas, r);
                    canvas.restore_to_count(saved);
                }));
                let own = vec![Modifier::Width(at.width), Modifier::Height(at.height), Modifier::Draw(blinks)];
                layers.push(((at.x, at.y), Node::space().outside(own)));
            }
            layers.push(words(kit, copy, k, width));
        }
        let (places, nodes) = layers.into_iter().unzip();
        Some(Node::place(places, nodes).with(Modifier::FillMaxSize))
    }
}

/// A copy's square in whole pixels, as it is laid out.
fn whole(at: &plan::Rect) -> Rect {
    let side = kotlin_round(at.w());
    Rect { x: kotlin_round(at.l), y: kotlin_round(at.t), width: side, height: side }
}

/// What she says, in a box above her, or under her where there is no room (`Words`).
fn words(kit: &Kit, copy: &Copy, k: f32, width: i32) -> ((i32, i32), Node) {
    let (paper, ink) = (kit.colors.paper, kit.colors.ink);
    let edge = kit.density.ceil();
    let boxed = Painter::unknown(Rc::new(move |canvas: &Canvas, r: Rect| {
        let own = Area::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32);
        canvas.draw_rect(own, &filled(paper));
        let mut line = filled(ink);
        line.set_style(PaintStyle::Stroke).set_stroke_width(edge);
        canvas.draw_rect(own.with_inset((edge / 2.0, edge / 2.0)), &line);
    }));
    let (across, down) = (kit.px(10.0), kit.px(6.0));
    let node = kit.nu_text(&copy.say, Role::Text, ink, Some(3), TextAlign::Left).outside(vec![
        Modifier::Alpha(k),
        Modifier::WidthIn(0, kit.px(240.0)),
        Modifier::Draw(boxed),
        Modifier::Padding(across, down, across, down),
    ]);
    let size = measure(&node, Constraints::up_to(width, INFINITY)).bounds;
    let gap = 6.0 * kit.density;
    let x = kotlin_round(copy.at.l.min(width as f32 - size.width as f32 - gap).max(0.0));
    let y = if copy.at.t > size.height as f32 + gap {
        kotlin_round(copy.at.t - size.height as f32 - gap)
    } else {
        kotlin_round(copy.at.b + gap)
    };
    ((x, y), node)
}

/// The marks round what she works on, and a line from her edge to its nearest, with a head.
fn points_at(
    canvas: &Canvas,
    (target, her, side): (&plan::Rect, &plan::Rect, Side),
    density: f32,
    (ink, k): (Color, f32),
) {
    let mut paint = filled(ink);
    paint.set_style(PaintStyle::Stroke).set_stroke_width(1.5 * density).set_alpha_f(k);
    let line = |from: Point, to: Point| {
        canvas.draw_line(from, to, &paint);
    };
    let (arm, round) = (10.0 * density, target.grown(4.0 * density));
    for (corner, right, down) in [
        (Point::new(round.l, round.t), 1.0, 1.0),
        (Point::new(round.r, round.t), -1.0, 1.0),
        (Point::new(round.l, round.b), 1.0, -1.0),
        (Point::new(round.r, round.b), -1.0, -1.0),
    ] {
        line(corner, corner + Point::new(right * arm, 0.0));
        line(corner, corner + Point::new(0.0, down * arm));
    }
    let from = match side {
        Side::Over => return,
        Side::Right => Point::new(her.l, her.cy()),
        Side::Left => Point::new(her.r, her.cy()),
        Side::Below => Point::new(her.cx(), her.t),
        Side::Above => Point::new(her.cx(), her.b),
    };
    let toward = Point::new(from.x.clamp(target.l, target.r), from.y.clamp(target.t, target.b)) - from;
    let long = toward.length();
    if long < 4.0 {
        return;
    }
    let step = Point::new(toward.x / long, toward.y / long);
    let tip = from + toward - step * (6.0 * density);
    line(from, tip);
    let out = Point::new(-step.y, step.x) * (4.0 * density);
    line(tip, tip - step * (7.0 * density) + out);
    line(tip, tip - step * (7.0 * density) - out);
}

fn filled(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour);
    paint
}
