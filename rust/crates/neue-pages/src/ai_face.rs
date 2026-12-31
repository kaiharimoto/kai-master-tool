//! Ai's face, drawn (`ai/avatar/AiAvatar.kt`): a magatama head in flat colour with its net, two yellow eyes that melt from
//! face to face, and the manga marks round it, each with a sticker border so it reads on paper and on ink. Everything that
//! moves is [`AvatarRig`]'s; this file draws its [`AvatarFrame`], and says when the next step of it is wanted. Its five
//! colours are the reference's own, and Neue UI's law names this file for them.
//!
//! - [`mark`]: the face once and still, beside every place Ai is named (`AiMark`).
//! - [`LiveFace`]: the face alive. Whoever shows one gives it a tick at [`LiveFace::due`] and no other, so while nothing of
//!   it moves the window sleeps.
//!
//! Below 40 dp it is the glyph: the head and the eyes alone, drawn tighter.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::ai::avatar::avatar_geometry::{BODY, CHEEKS, PIVOT_X, PIVOT_Y, VEINS};
use neue_core::ai::avatar::avatar_marks::{FULL, GLYPH, MarkInk, MarkShape};
use neue_core::ai::avatar::avatar_rig::{self, AvatarFrame, AvatarRig, GLYPH_BELOW_DP, MarkList};
use neue_core::ai::avatar::expression::Expression;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use skia_safe::{Canvas, ClipOp, Color, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, Point};

use crate::shell::Ambient;

/// `AvatarSizes.bar`, in dp.
pub const BAR: f32 = 28.0;
/// `AvatarSizes.composer`.
pub const COMPOSER: f32 = 44.0;
/// `AvatarSizes.composerPhone`.
pub const COMPOSER_PHONE: f32 = 40.0;
/// `AvatarSizes.greeting`.
pub const GREETING: f32 = 120.0;

const HEAD: Color = Color::from_rgb(0x36, 0x2E, 0x42);
const VEIN: Color = Color::from_rgb(0x87, 0x47, 0xC2);
const EYE: Color = Color::from_rgb(0xFB, 0xF5, 0x39);
const LIGHT: Color = Color::from_rgb(0xB9, 0x8C, 0xF0);
const RING: Color = Color::WHITE;

/// The paths that never change, in reference pixels, built once.
struct Paths {
    body: Path,
    veins: Vec<(Path, f32)>,
    marks: Vec<Vec<(Path, f32)>>,
}

thread_local! {
    static PATHS: Paths = Paths {
        body: cubics(BODY, true),
        veins: VEINS.iter().map(|v| (cubics(v.path, v.closed), v.width)).collect(),
        marks: MarkShape::ENTRIES.map(parts).into(),
    };
}

/// A run of cubic curves: where it begins, then three points a curve.
fn cubics(p: &[f32], close: bool) -> Path {
    let mut path = PathBuilder::new();
    path.move_to((p[0], p[1]));
    for c in p[2..].chunks_exact(6) {
        path.cubic_to((c[0], c[1]), (c[2], c[3]), (c[4], c[5]));
    }
    if close {
        path.close();
    }
    path.detach()
}

fn parts(shape: MarkShape) -> Vec<(Path, f32)> {
    let read = |d: &str| Path::from_svg(d).expect("a mark's own path");
    shape.parts().iter().map(|p| (read(&p.d), p.stroke)).collect()
}

fn fill(colour: Color, alpha: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour).set_alpha_f(alpha);
    paint
}

/// A line `width` wide with round joins, its ends round too where `ends`.
fn line(colour: Color, alpha: f32, width: f32, ends: bool) -> Paint {
    let mut paint = fill(colour, alpha);
    paint.set_style(PaintStyle::Stroke).set_stroke_width(width).set_stroke_join(PaintJoin::Round);
    if ends {
        paint.set_stroke_cap(PaintCap::Round);
    }
    paint
}

/// `drawAvatar`: `f` in the middle of a box `w` × `h` pixels at the canvas' corner.
pub fn draw(canvas: &Canvas, (w, h): (f32, f32), f: &AvatarFrame, glyph: bool) {
    let view = if glyph { GLYPH } else { FULL };
    let u = w.min(h) / view.size;
    if u <= 0.0 {
        return;
    }
    let (dark, white, outline) = avatar_rig::borders(u);
    let pivot = Point::new(PIVOT_X, PIVOT_Y);
    PATHS.with(|paths| {
        let saved = canvas.save();
        canvas.translate(((w - view.size * u) / 2.0, (h - view.size * u) / 2.0));
        canvas.scale((u, u));
        canvas.translate((-view.x, -view.y));
        let marks = |list: &MarkList| marks(canvas, &paths.marks, list, u, (dark, white));
        marks(&f.behind);
        let head = canvas.save();
        canvas.translate((f.bx, f.by));
        canvas.rotate(f.rot, Some(pivot));
        canvas.translate(pivot);
        canvas.scale((f.sx, f.sy));
        canvas.translate(-pivot);
        // The white ring round the head: half of it shows outside the body.
        canvas.draw_path(&paths.body, &line(RING, 1.0, outline / u, false));
        canvas.draw_path(&paths.body, &fill(HEAD, 1.0));
        if !glyph && f.veins > 0.0 {
            net(canvas, paths, f.veins);
        }
        for (outline, width) in [(&f.eye_l, f.stroke_l), (&f.eye_r, f.stroke_r)] {
            let points: Vec<Point> = outline.chunks_exact(2).map(|p| Point::new(p[0], p[1])).collect();
            let eye = Path::polygon(&points, true, None, None);
            canvas.draw_path(&eye, &fill(EYE, 1.0));
            canvas.draw_path(&eye, &line(EYE, 1.0, width, true));
        }
        marks(&f.fx);
        canvas.restore_to_count(head);
        marks(&f.front);
        marks(&f.top);
        canvas.restore_to_count(saved);
    });
}

/// The net over the head and the cheeks in it, `alpha` strong.
fn net(canvas: &Canvas, paths: &Paths, alpha: f32) {
    let saved = canvas.save();
    canvas.clip_path(&paths.body, ClipOp::Intersect, true);
    for (path, width) in &paths.veins {
        canvas.draw_path(path, &line(VEIN, alpha, *width, true));
    }
    for o in &CHEEKS {
        let turned = canvas.save();
        canvas.rotate(o.tilt, Some(Point::new(o.cx, o.cy)));
        canvas.draw_oval(
            skia_safe::Rect::from_xywh(o.cx - o.rx, o.cy - o.ry, 2.0 * o.rx, 2.0 * o.ry),
            &fill(VEIN, alpha),
        );
        canvas.restore_to_count(turned);
    }
    canvas.restore_to_count(saved);
}

/// A run of marks with its sticker border: all of them white and wide, then dark, then in their colours.
fn marks(canvas: &Canvas, shapes: &[Vec<(Path, f32)>], list: &MarkList, u: f32, (dark, white): (f32, f32)) {
    for (border, over) in [(white, Some(RING)), (dark, Some(HEAD)), (0.0, None)] {
        for m in list.marks() {
            let own = if m.shape.ink() == MarkInk::Eye { EYE } else { LIGHT };
            let colour = over.unwrap_or(own);
            let at = MarkShape::ENTRIES.iter().position(|s| *s == m.shape).unwrap_or_default();
            let saved = canvas.save();
            canvas.translate((m.x, m.y));
            canvas.rotate(m.rot, None);
            canvas.scale((m.scale, m.scale));
            // Widths in screen pixels become the mark's own units: over the view's scale, then the mark's.
            let k = u * m.scale;
            for (path, stroke) in &shapes[at] {
                if *stroke == 0.0 {
                    canvas.draw_path(path, &fill(colour, m.alpha));
                    if border > 0.0 {
                        canvas.draw_path(path, &line(colour, m.alpha, border / k, false));
                    }
                } else {
                    canvas.draw_path(path, &line(colour, m.alpha, (stroke * u + border) / k, true));
                }
            }
            canvas.restore_to_count(saved);
        }
    }
}

/// A square `size` dp a side that `frame` is drawn in as it is when it is painted, said as `words`.
fn boxed(kit: &Kit, size: f32, words: String, frame: Rc<RefCell<Rc<AvatarFrame>>>, glyph: bool) -> Node {
    let wide = kit.px(size);
    let draws = move |canvas: &Canvas, r: Rect, frame: &Rc<AvatarFrame>| {
        let saved = canvas.save();
        canvas.translate((r.x as f32, r.y as f32));
        draw(canvas, (r.width as f32, r.height as f32), frame, glyph);
        canvas.restore_to_count(saved);
    };
    let paint = Painter::tells(move || Rc::clone(&frame.borrow()), draws);
    Node::space().outside(vec![
        Modifier::Width(wide),
        Modifier::Height(wide),
        Modifier::Describes(words),
        Modifier::Draw(paint),
    ])
}

/// The words a screen reader has for a face (`"$name, ${expression.title.lowercase()}"`).
fn said(name: &str, expression: Expression) -> String {
    format!("{name}, {}", expression.title().to_lowercase())
}

/// `AiMark`: the face `size` dp wide, drawn once and still, in `expression`; said as `name`.
pub fn mark(kit: &Kit, size: f32, expression: Expression, name: &str) -> Node {
    let glyph = size < GLYPH_BELOW_DP;
    let mut rig = AvatarRig::new(glyph, 7, false);
    rig.show(expression);
    let frame = Rc::new(RefCell::new(Rc::new(rig.step(0.4, f32::NAN, f32::NAN, 0.0).clone())));
    boxed(kit, size, name.to_string(), frame, glyph)
}

/// Seconds between the face's steps while it is calm: about fifteen a second (`CALM_STEP`).
const CALM_STEP: f32 = 0.065;
/// At rest a face finishes settling, falling asleep say, for at most this long, then holds still (`REST_SETTLE_NS`).
pub const REST_SETTLE_MS: i64 = 3_000;
/// Later than this and nobody was drawing it: it goes on from where it stood, not from the time that went by.
const LOST_MS: i64 = 1_000;

/// `AiAvatar`: the face alive, `size` dp wide, stepped by the ticks it asks for. All times are the inputs' own, in
/// milliseconds.
#[derive(Debug)]
pub struct LiveFace {
    rig: AvatarRig,
    size: f32,
    glyph: bool,
    last: Option<i64>,
    /// When it was first stepped with nobody there.
    rested: Option<i64>,
    /// Its middle in the window and its width, in pixels, once it has been laid out.
    stands: Option<[f32; 3]>,
    /// The face as it stands, which what is laid out draws whenever it is painted.
    drawn: Rc<RefCell<Rc<AvatarFrame>>>,
}

impl LiveFace {
    /// A face `size` dp wide whose blinks come as `seed` has them.
    pub fn new(size: f32, seed: i32) -> Self {
        let glyph = size < GLYPH_BELOW_DP;
        let rig = AvatarRig::new(glyph, seed, false);
        LiveFace {
            drawn: Rc::new(RefCell::new(Rc::new(rig.frame().clone()))),
            rig,
            size,
            glyph,
            last: None,
            rested: None,
            stands: None,
        }
    }

    /// What moves it.
    pub fn rig(&self) -> &AvatarRig {
        &self.rig
    }

    /// Where it was laid out, for its eyes to follow the pointer from.
    pub fn stands(&mut self, r: Rect) {
        let wide = r.width as f32;
        self.stands = Some([r.x as f32 + wide / 2.0, r.y as f32 + r.height as f32 * 0.55, wide]);
    }

    /// Seconds a step: the glyph is small, and thirty a second are all it can show.
    fn frame(&self) -> f32 {
        if self.glyph { 1.0 / 30.0 } else { 1.0 / 60.0 }
    }

    /// When its next step is due: at once before the first, and about fifteen times a second while only a breath moves.
    pub fn due(&self) -> i64 {
        let every = if self.rig.lively() { self.frame() } else { CALM_STEP };
        self.last.map_or(i64::MIN, |last| last + (every * 1000.0).round() as i64)
    }

    /// The step it still wants though nobody is there: it finishes settling, for at most [`REST_SETTLE_MS`]. For
    /// [`Page::wakes`](crate::shell::Page::wakes); [`LiveFace::due`] is for `Page::ambient`.
    pub fn settles(&self, ambient: &Ambient) -> Option<i64> {
        self.last?;
        let due = self.due();
        let still = ambient.awake(due) || !self.rig.lively();
        (!still && self.rested.is_none_or(|from| due - from <= REST_SETTLE_MS)).then_some(due)
    }

    /// Steps it to `time`, wearing `expression`, its eyes on the pointer at `pointer` in the window or wandering. Nothing
    /// before a step is due, but where it is to wear another face. Whether it is to be drawn again.
    pub fn tick(&mut self, time: i64, ambient: &Ambient, expression: Expression, pointer: Option<(f32, f32)>) -> bool {
        if time < self.due() && self.rig.expression() == expression {
            return false;
        }
        self.rested = if ambient.awake(time) { None } else { self.rested.or(Some(time)) };
        let since = self.last.map_or(0, |last| time - last);
        self.last = Some(time);
        let mut owed = if (0..LOST_MS).contains(&since) { (since as f32 / 1000.0).min(0.1) } else { 0.0 };
        self.rig.show(expression);
        let ([x, y], size) = match (pointer, self.stands) {
            (Some((px, py)), Some([cx, cy, w])) => ([px - cx, py - cy], w),
            _ => ([f32::NAN; 2], 0.0),
        };
        // A calm stretch is stepped a frame's worth at a time, so the face it ends on is the one drawn every frame.
        let frame = self.frame();
        loop {
            let d = owed.min(frame);
            self.rig.step(d, x, y, size);
            owed -= d;
            if owed <= 1e-4 {
                break;
            }
        }
        self.drawn.replace(Rc::new(self.rig.frame().clone()));
        true
    }

    /// The face as it stands, said as `name` and what it wears.
    pub fn node(&self, kit: &Kit, name: &str) -> Node {
        boxed(kit, self.size, said(name, self.rig.expression()), self.drawn.clone(), self.glyph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ticks a face asks for from `from` for `ms`, given each as it falls due, as the window gives them.
    fn asked(face: &mut LiveFace, ambient: &Ambient, worn: Expression, from: i64, ms: i64) -> Vec<i64> {
        let mut at = Vec::new();
        let mut now = from;
        while now < from + ms {
            assert!(face.tick(now, ambient, worn, None), "a tick it asked for is a step, at {now}");
            at.push(now);
            let next = Some(face.due()).filter(|due| ambient.awake(*due)).or_else(|| face.settles(ambient));
            let Some(next) = next else { break };
            assert!(next > now, "never the same moment twice");
            now = next;
        }
        at
    }

    #[test]
    fn a_face_asks_for_its_next_step_and_no_more_in_every_mood() {
        for size in [BAR, COMPOSER, GREETING] {
            for worn in Expression::ENTRIES {
                let mut face = LiveFace::new(size, 5);
                let ambient = Ambient::default();
                asked(&mut face, &ambient, worn, 0, 3_000);
                let from = face.due();
                let steps = asked(&mut face, &ambient, worn, from, 10_000).len();
                let most = if size < GLYPH_BELOW_DP { 310 } else { 630 };
                assert!(steps <= most, "{worn:?} at {size}: {steps} in ten seconds");
                assert!(!face.tick(face.due() - 1, &ambient, worn, None), "a tick too soon steps nothing");
            }
        }
        let calm = |worn| asked(&mut LiveFace::new(BAR, 5), &Ambient::default(), worn, 0, 10_000).len();
        assert!(calm(Expression::Sleeping) < 210, "asleep only its breath moves: {}", calm(Expression::Sleeping));
    }

    #[test]
    fn with_nobody_there_it_settles_and_asks_for_nothing() {
        for worn in Expression::ENTRIES {
            let mut face = LiveFace::new(COMPOSER, 9);
            let mut ambient = Ambient::default();
            ambient.input(1_000);
            asked(&mut face, &ambient, Expression::Idle, 1_000, 2_000);
            ambient.rest();
            let steps = asked(&mut face, &ambient, worn, 3_100, 60_000);
            let last = *steps.last().expect("it wears the new face");
            assert!(last - 3_100 <= REST_SETTLE_MS, "{worn:?} still moved at {last}");
            assert_eq!(face.settles(&ambient), None, "{worn:?}");
            // The first input after it: the tick that is owed goes on from where the face stood.
            ambient.input(500_000);
            let clock = face.rig().clock();
            assert!(ambient.awake(500_000) && face.tick(500_000, &ambient, worn, None));
            assert!(face.rig().clock() - clock < 0.001, "{worn:?}: the hours away are not lived through");
        }
    }

    #[test]
    fn its_eyes_follow_the_pointer_from_where_it_stands() {
        let look = |pointer| {
            let mut face = LiveFace::new(GREETING, 3);
            face.stands(Rect { x: 100, y: 100, width: 120, height: 120 });
            for i in 0..40 {
                face.tick(i * 17, &Ambient::default(), Expression::Idle, Some(pointer));
            }
            face.rig().frame().eye_l[0]
        };
        assert!(look((900.0, 160.0)) > look((-600.0, 160.0)) + 2.0);
    }
}
