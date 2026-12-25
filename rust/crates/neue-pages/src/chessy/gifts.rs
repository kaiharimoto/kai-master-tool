//! Chessy's gifts, drawn as solids (`GiftInk.kt`; kai: "everything should be 3D if possible"): every gift is painted face by
//! face, turned, its faces seen from the front sorted far to near and filled in their material's colour under the toys' own
//! light. The crystal heart's facets each throw a colour of their own as it turns, and glint in foil. A face that carries a
//! picture has it laid on by the affine map of its corners, so the picture turns with the solid.
//!
//! Her gifts' colours are her art, and Neue UI's law names this file for them.

use std::f64::consts::PI;
use std::rc::Rc;

use neue_core::ai::chessy::gifts::gift_meshes::{Face, GiftMat, GiftModel, GiftTex, newell};
use neue_core::ai::chessy::takeover::rnd;
use neue_core::ai::chessy::toys::pet_toys::toy_light;
use neue_core::duel::dice::math::{Quat, V3};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{BlendMode, Canvas, ClipOp, Color, Matrix, Paint, PaintJoin, Path, Picture, Point, color_filters};

use super::pen::{Pen, at, filled, line, sized, through};
use super::prints::Photograph;
use crate::foil;
use crate::reader::drawing;

/// The heart on her notes and her photograph, and her name under a note.
pub(super) const PINK: Color = Color::from_rgb(0xFF, 0x5F, 0x9E);
const SPLIT_PINK: Color = Color::from_rgb(0xFF, 0x28, 0x78);
const SPLIT_CYAN: Color = Color::from_rgb(0x3C, 0xDC, 0xFF);

/// A material's colour, before the light.
fn colour(mat: GiftMat, pen: &Pen<'_>) -> Color {
    match mat {
        GiftMat::Paper | GiftMat::CardEdge | GiftMat::Wood => pen.colours.paper,
        GiftMat::Ink | GiftMat::Knob => pen.colours.ink,
        GiftMat::Box => Color::from_rgb(0xB9, 0xA3, 0xF0),
        GiftMat::Ribbon | GiftMat::Crystal | GiftMat::SprinkleWhite => Color::WHITE,
        GiftMat::Wrapper => Color::from_rgb(0xF6, 0xE7, 0xD2),
        GiftMat::Frosting => Color::from_rgb(0xFF, 0xA9, 0xC9),
        GiftMat::Cherry => Color::from_rgb(0xE0, 0x28, 0x4A),
        GiftMat::Stem => Color::from_rgb(0x5C, 0x8A, 0x3A),
        GiftMat::SprinklePink => Color::from_rgb(0xFF, 0x5F, 0xA2),
        GiftMat::SprinkleBlue => Color::from_rgb(0x5F, 0xB8, 0xFF),
        GiftMat::SprinkleYellow => Color::from_rgb(0xFF, 0xD3, 0x4F),
        GiftMat::PhotoBack => Color::from_rgb(0xF4, 0xF1, 0xEA),
        GiftMat::Note => Color::from_rgb(0xFF, 0xF8, 0xF0),
    }
}

/// A colour by its parts, each 0 to 1.
type Light = [f32; 3];

fn solid(parts: Light) -> Color {
    let [r, g, b] = parts.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    Color::from_rgb(r, g, b)
}

fn between(a: Light, b: Light, k: f32) -> Light {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// `base` under the light, -1 to 1: a shadow side a third darker, a lit side a touch brighter.
fn shaded(base: Color, lit: f64) -> Color {
    let k = (0.66 + 0.34 * lit.clamp(-1.0, 1.0)) as f32;
    solid([base.r(), base.g(), base.b()].map(|v| f32::from(v) / 255.0 * k))
}

/// A colour of the rainbow, `hue` in degrees, softened toward white.
fn prism(hue: f64, soft: f32) -> Light {
    let h = hue.rem_euclid(360.0) / 60.0;
    let x = (1.0 - (h % 2.0 - 1.0).abs()) as f32;
    let pure = match h as i32 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    };
    pure.map(|v| v + (1.0 - v) * soft)
}

/// Where the eye stands, in model units in front of the solid: far enough that the perspective is gentle.
const EYE: f64 = 5.0;

// ---- the crystal: clear glass in a studio, with fire ----

/// The studio the crystal reflects: its lights, each a way, how near to it is lit and how bright; brighter above.
const BOXES: [([f64; 3], f64, f64); 5] = [
    ([-0.55, -0.75, 0.35], 0.80, 1.0),
    ([0.75, -0.35, 0.55], 0.90, 0.9),
    ([-0.35, 0.55, 0.75], 0.93, 0.7),
    ([0.2, -0.9, -0.4], 0.85, 0.9),
    ([0.9, 0.3, -0.3], 0.9, 0.8),
];
/// The black cards round it.
const CARDS: [([f64; 3], f64); 3] = [([0.55, 0.45, 0.7], 0.86), ([-0.85, 0.05, 0.5], 0.9), ([0.0, 0.95, -0.3], 0.8)];
/// Small bright lights: where a facet sends one to the eye, the light comes apart into its colours.
const SPOTS: [[f64; 3]; 12] = [
    [0.35, -0.55, 0.75],
    [-0.65, 0.2, 0.73],
    [0.6, 0.5, 0.62],
    [-0.3, -0.4, 0.86],
    [0.05, 0.7, 0.7],
    [0.8, -0.1, 0.6],
    [-0.5, -0.7, 0.5],
    [0.45, 0.15, 0.88],
    [-0.15, 0.35, 0.92],
    [0.7, -0.6, 0.38],
    [-0.8, 0.45, 0.4],
    [0.2, -0.25, 0.95],
];

fn way([x, y, z]: [f64; 3]) -> V3 {
    V3::of(x, y, z).normalized()
}

fn smooth(from: f64, to: f64, v: f64) -> f64 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How bright the studio is that way.
fn studio(toward: V3) -> f64 {
    // Clear glass on paper: a light studio, its black cards only darkening, never blacking out.
    let mut bright = 0.6 + 0.16 * -toward.y;
    for (card, near) in CARDS {
        bright *= 1.0 - 0.55 * smooth(near - 0.02, near + 0.02, toward.dot(way(card)));
    }
    for (lamp, near, shines) in BOXES {
        bright += shines * smooth(near - 0.02, near + 0.01, toward.dot(way(lamp)));
    }
    bright.clamp(0.0, 1.0)
}

fn yawed(v: V3, yaw: f64) -> V3 {
    let (s, c) = yaw.sin_cos();
    V3::of(c * v.x + s * v.z, v.y, -s * v.x + c * v.z)
}

/// One facet by its turned normal at `t` seconds, `inner` a far one seen through the stone: grey glass from the studio it
/// reflects, a faint play of colour over the bright facets, and fire where it catches a small light, the light fanned into
/// red to violet across the facet's tilt so one colour of it reaches the eye.
fn crystal(n: V3, t: f32, inner: bool, fire: f32) -> Light {
    let (t, eyeward) = (f64::from(t), V3::of(0.0, 0.0, -1.0));
    let yaw = 0.25 * t;
    let mut back = eyeward.minus(n.times(2.0 * eyeward.dot(n)));
    if inner {
        back.z = -back.z;
    }
    let back = yawed(back, yaw);
    // Past the critical angle a far facet mirrors the studio; else it lets a little through.
    let lets = inner && eyeward.dot(n).abs() >= 0.809;
    let bright = if lets { 0.4 + 0.3 * studio(back) } else { studio(back) };
    let v = bright as f32;
    let sheen = prism(back.y.atan2(back.x) * 180.0 / PI + t * 25.0, 0.55).map(|c| c * v);
    let glass = between([v; 3], sheen, (0.35 * bright) as f32);
    let tilt = n.minus(back.times(n.dot(back)));
    if tilt.dot(tilt).sqrt() <= 1e-6 {
        return glass;
    }
    let tilt = tilt.normalized();
    let (mut best, mut hue) = (0.0, 0.0);
    for w in 0..=8 {
        let k = f64::from(w) / 8.0;
        let ray = back.plus(tilt.times(0.09 * (k - 0.5))).normalized();
        for spot in SPOTS {
            let meets = smooth(0.982, 0.993, ray.dot(way(spot)));
            if meets > best {
                (best, hue) = (meets, k * 280.0);
            }
        }
    }
    if best > 0.0 { between(glass, prism(hue, 0.08), best as f32 * fire) } else { glass }
}

/// How a solid is drawn: where its middle is, how many pixels a model unit, how it is turned, the clock in seconds, and how
/// much of it is seen.
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub at: (f32, f32),
    pub unit: f32,
    pub q: Quat,
    pub t: f32,
    pub alpha: f32,
    /// How far its second part is moved toward the person before it is turned: the chest's drawer.
    pub drawer: f64,
    /// The size of what it is drawn in, in pixels from the canvas' corner: a glint is lit as a part of all of it.
    pub within: (f32, f32),
}

/// A picture for a face, recorded, and its size.
#[derive(Clone)]
pub(super) struct Printed {
    pub picture: Picture,
    pub size: (f32, f32),
    /// The photograph she is in, which is recorded again for how small it is laid.
    pub photograph: Option<Rc<Photograph>>,
}

/// How much smaller than it is a picture is laid by `lies`, the way it is the smallest: where a graphics card's mipmap comes from.
fn laid_at(lies: &Matrix) -> f32 {
    let by = lies.invert().map(|back| {
        let along = |x: f32, y: f32| back.map_vector((x, y)).length();
        along(1.0, 0.0).max(along(0.0, 1.0))
    });
    by.filter(|by| by.is_finite() && *by > 0.0).map_or(1.0, |by| 1.0 / by)
}

/// A face as it is seen: how near, whose part, its normal, and whether through the stone.
struct Seen<'a> {
    near: f64,
    part: usize,
    face: &'a Face,
    n: V3,
    inner: bool,
}

/// A solid turned, and how its points land on the page.
struct Turned<'a> {
    seen: Vec<Seen<'a>>,
    points: Vec<Vec<V3>>,
    pin: f32,
    pose: Pose,
}

impl<'a> Turned<'a> {
    fn of(model: &'a GiftModel, pose: Pose, silhouette: bool) -> Self {
        let slides = |part: usize| if part == 1 { V3::of(0.0, 0.0, pose.drawer) } else { V3::of(0.0, 0.0, 0.0) };
        let turn = |(part, mesh): (usize, &&'static neue_core::ai::chessy::gifts::gift_meshes::Mesh)| {
            mesh.points().iter().map(|v| pose.q.rotate(v.plus(slides(part)))).collect::<Vec<_>>()
        };
        let points: Vec<Vec<V3>> = model.parts().iter().enumerate().map(turn).collect();
        // A gentle perspective: nearer parts a little larger, so a box reads as a box. Its lowest point keeps the place the
        // flat drawing gives it, so a gift on the floor stays standing on it.
        let mut low: Option<V3> = None;
        for p in points.iter().flatten() {
            if low.is_none_or(|low| p.y > low.y) {
                low = Some(*p);
            }
        }
        let pin = low.map_or(0.0, |low| (low.y * f64::from(pose.unit) * (1.0 - EYE / (EYE - low.z))) as f32);
        let mut seen = Vec::new();
        for (part, mesh) in model.parts().iter().enumerate() {
            let p = &points[part];
            for face in mesh.faces() {
                let corners: Vec<V3> = face.idx.iter().map(|i| p[*i]).collect();
                let n = newell(&corners);
                // Seen when it faces the eye, not only the screen; the crystal's far facets show through it, drawn first.
                let front = n.dot(V3::of(0.0, 0.0, EYE).minus(corners[0])) > 1e-9;
                if !front && (silhouette || face.mat != GiftMat::Crystal) {
                    continue;
                }
                let near = corners.iter().map(|c| c.z).sum::<f64>() / corners.len() as f64;
                seen.push(Seen { near, part, face, n: n.normalized(), inner: !front });
            }
        }
        seen.sort_by(|a, b| b.inner.cmp(&a.inner).then(a.near.total_cmp(&b.near)));
        Turned { seen, points, pin, pose }
    }

    fn lands(&self, v: V3) -> Point {
        let flat = |c: f64| (c * EYE / (EYE - v.z)) as f32 * self.pose.unit;
        Point::new(self.pose.at.0 + flat(v.x), self.pose.at.1 + self.pin + flat(v.y))
    }

    fn corners(&self, s: &Seen<'_>) -> Vec<Point> {
        s.face.idx.iter().map(|i| self.lands(self.points[s.part][*i])).collect()
    }
}

/// A star of foil (`drawFoilStar`), `r` pixels to its points, its light at `light`, cut from a sheet as large as `within`.
fn star(canvas: &Canvas, within: (f32, f32), (middle, r): (Point, f32), light: (f32, f32)) {
    if r < 1.0 || !foil::available() {
        return;
    }
    let w = r * 0.16;
    let points = [(0.0, -r), (w, -w), (r, 0.0), (w, w), (0.0, r), (-w, w), (-r, 0.0), (-w, -w)];
    let saved = canvas.save();
    canvas.clip_path(&through(points.map(|p| middle + Point::from(p)), true), ClipOp::Intersect, true);
    foil::sheet(canvas, within, light, BlendMode::SrcOver);
    canvas.restore_to_count(saved);
}

/// `model` drawn as `pose` has it, `prints` a face's picture where there is one.
pub(super) fn draw(pen: &Pen<'_>, model: &GiftModel, pose: Pose, prints: &dyn Fn(GiftTex) -> Option<Printed>) {
    let turned = Turned::of(model, pose, false);
    let alpha = pose.alpha;
    let faint = |colour: Color, by: f32| at(colour, by * alpha);
    let edge = |colour: Color, by: f32| {
        let mut paint = line(faint(colour, by), 0.8 * pen.px);
        paint.set_stroke_join(PaintJoin::Round);
        paint
    };
    let mut brightest: Option<&Seen<'_>> = None;
    for s in &turned.seen {
        let corners = turned.corners(s);
        let path = through(corners.iter().copied(), true);
        let lit = s.n.dot(toy_light());
        if s.face.mat == GiftMat::Crystal {
            if s.inner {
                // A far facet, seen through the stone: the inside of it, opaque.
                pen.fill(&path, faint(solid(crystal(s.n.times(-1.0), pose.t, true, 1.0)), 1.0));
                continue;
            }
            if corners.len() == 3 && brightest.is_none_or(|b| lit > b.n.dot(toy_light())) {
                brightest = Some(s);
            }
            // A near facet: glass, more see-through face-on, with a white edge. Fire flashes on the small facets and only
            // tints a big one, so it stays a flash and not a slab of colour.
            let fresnel = 0.12 + 0.88 * (1.0 - s.n.z.clamp(0.0, 1.0)).powi(5);
            let next = corners.iter().cycle().skip(1);
            let area: f32 = corners.iter().zip(next).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
            let fire = (pose.unit * pose.unit * 0.012 / (area.abs() / 2.0).max(1.0)).clamp(0.25, 1.0);
            let glass = solid(crystal(s.n, pose.t, false, fire));
            pen.fill(&path, faint(glass, ((0.22 + 1.3 * fresnel) as f32).clamp(0.0, 1.0)));
            pen.stroke(&path, &edge(Color::WHITE, 0.55));
            continue;
        }
        pen.fill(&path, faint(shaded(colour(s.face.mat, pen), lit), 1.0));
        if let Some((tex, printed)) = s.face.tex.and_then(|tex| Some((tex, prints(tex)?))) {
            laid(pen, &corners, &printed);
            if tex == GiftTex::CardFront {
                sparkles(pen.canvas, &corners, pose);
            }
            // A picture under the light: its shadow side darkens with the face.
            if lit < 0.55 {
                pen.fill(&path, faint(Color::BLACK, (((0.55 - lit) * 0.35) as f32).clamp(0.0, 0.4)));
            }
        }
        pen.stroke(&path, &edge(pen.colours.ink, 0.35));
    }
    // The crystal glints in foil on its brightest facet.
    if let Some(s) = brightest {
        let corners = turned.corners(s);
        let middle = corners.iter().fold(Point::default(), |sum, p| sum + *p) * (1.0 / corners.len() as f32);
        let pulse = ((f64::from(pose.t) * 3.1).sin() * 0.5 + 0.5) as f32;
        let r = pose.unit * 0.09 * (0.35 + 0.65 * pulse);
        star(pen.canvas, pose.within, (middle, r), (s.n.x as f32, s.n.y as f32));
    }
}

/// A picture laid on a face by three of its corners.
fn laid(pen: &Pen<'_>, corners: &[Point], printed: &Printed) {
    let [corner, right, _, under] = corners else { return };
    let (across, down) = (*right - *corner, *under - *corner);
    let (w, h) = printed.size;
    let lies = Matrix::new_all(across.x / w, down.x / h, corner.x, across.y / w, down.y / h, corner.y, 0.0, 0.0, 1.0);
    let again = printed.photograph.as_ref().and_then(|photograph| photograph.laid(laid_at(&lies)));
    pen.canvas.draw_picture(again.as_ref().unwrap_or(&printed.picture), Some(&lies), None);
}

/// The card's foil sparkles: two stars that come and go on its face.
fn sparkles(canvas: &Canvas, corners: &[Point], pose: Pose) {
    let [a, b, _, d] = corners else { return };
    let on = |across: f32, down: f32| *a + (*b - *a) * across + (*d - *a) * down;
    let comes = |speed: f64, late: f64| ((f64::from(pose.t) * speed + late).sin() * 0.5 + 0.5) as f32;
    let k = comes(2.3, 0.0);
    star(canvas, pose.within, (on(0.74, 0.2), pose.unit * 0.07 * (0.4 + 0.6 * k)), (k * 2.0 - 1.0, -0.4));
    let k = comes(1.7, 2.0);
    star(canvas, pose.within, (on(0.22, 0.62), pose.unit * 0.05 * (0.3 + 0.7 * k)), (-k, k * 2.0 - 1.0));
}

/// `model` as one flat grey: what is not yet received. Opaque, so faces over one another read as one shape.
pub(super) fn silhouette(pen: &Pen<'_>, model: &GiftModel, pose: Pose) {
    let grey = drawing::between(pen.colours.paper, pen.colours.ink, 0.16);
    let turned = Turned::of(model, pose, true);
    for s in &turned.seen {
        pen.fill(&through(turned.corners(s), true), grey);
    }
}

/// How many bands the box comes in.
const BANDS: i32 = 14;

/// The box coming into being (`glitchIn`): over `made`, 0 to 1, `draws` in a box `size` pixels at the canvas' corner builds
/// out of bands torn sideways, split in pink and cyan, each settling once its turn comes. `slot` is the glitch's own frame.
pub(super) fn glitched(pen: &Pen<'_>, (w, h): (f32, f32), (made, slot): (f32, i32), draws: &dyn Fn(&Pen<'_>)) {
    if made >= 1.0 {
        return draws(pen);
    }
    let tall = h / BANDS as f32;
    for band in 0..BANDS {
        let due = rnd(band, 41) * 0.8;
        // Not yet: now and then a flicker of it, torn wide.
        if made < due && rnd(slot, band * 3 + 1) > 0.2 + made * 0.5 {
            continue;
        }
        let settled = ((made - due) / 0.2).clamp(0.0, 1.0);
        let torn = (rnd(slot, band * 3 + 2) - 0.5) * w * 0.5 * (1.0 - settled);
        let off = (2.0 + 10.0 * (1.0 - settled)) * pen.px;
        let clip = |canvas: &Canvas| {
            canvas.clip_rect(sized(-w, band as f32 * tall, w * 3.0, tall), ClipOp::Intersect, true);
        };
        pen.with(clip, |pen| {
            for (tint, by) in [(SPLIT_PINK, off), (SPLIT_CYAN, -off)] {
                let mut paint = Paint::default();
                paint.set_alpha_f(0.75 * (1.0 - settled * 0.7));
                paint.set_color_filter(color_filters::blend(tint, BlendMode::SrcIn));
                let layered = |canvas: &Canvas| {
                    canvas.save_layer(&SaveLayerRec::default().bounds(&sized(-w, 0.0, w * 3.0, h)).paint(&paint));
                    canvas.translate((torn + by, 0.0));
                };
                pen.with(layered, draws);
            }
            pen.with(
                |canvas| {
                    canvas.translate((torn, 0.0));
                },
                draws,
            );
        });
    }
}

/// A heart of `r` about a point (`heart`).
pub(super) fn heart(middle: Point, r: f32) -> Path {
    let (x, y) = (middle.x, middle.y);
    let mut path = skia_safe::PathBuilder::new();
    path.move_to((x, y + r * 0.9));
    path.cubic_to((x - r * 1.4, y - r * 0.1), (x - r * 0.7, y - r * 1.1), (x, y - r * 0.35));
    path.cubic_to((x + r * 0.7, y - r * 1.1), (x + r * 1.4, y - r * 0.1), (x, y + r * 0.9));
    path.close();
    path.detach()
}

/// The paint her pink heart is filled with.
pub(super) fn pink() -> Paint {
    filled(PINK)
}

#[cfg(test)]
mod tests {
    use super::super::pen::sheet;
    use super::*;
    use neue_core::ai::chessy::gifts::gift_body::{box_rest, chest_rest, rest_of};
    use neue_core::ai::chessy::gifts::gift_catalog::GiftKind;
    use neue_core::ai::chessy::gifts::gift_meshes::{Solid, model};
    use neue_kit::tokens::Look;

    #[test]
    fn her_gifts_are_kotlins_as_solids() {
        let turned = |w: f64, x: f64, y: f64, z: f64| Quat::of(w, x, y, z).normalized();
        let side = turned(0.8, 0.1, 0.55, -0.1);
        let within = (400.0, 400.0);
        let pose = |q: Quat, unit: f32| Pose { at: (200.0, 200.0), unit, q, t: 0.0, alpha: 1.0, drawer: 0.0, within };
        let gift = Solid::Gift;
        let (heart, cake, note) = (gift(GiftKind::Heart), gift(GiftKind::Cupcake), gift(GiftKind::Note));
        let whole = [
            (heart, pose(rest_of(GiftKind::Heart), 260.0)),
            (heart, Pose { t: 3.3, ..pose(side, 260.0) }),
            (heart, Pose { t: 17.9, ..pose(turned(0.3, -0.4, 0.8, 0.2), 260.0) }),
            (cake, pose(rest_of(GiftKind::Cupcake), 260.0)),
            (cake, pose(side, 260.0)),
            (note, pose(rest_of(GiftKind::Note), 240.0)),
            (gift(GiftKind::Card), pose(side, 240.0)),
            (gift(GiftKind::Photo), pose(turned(0.2, 0.1, 0.9, 0.0), 240.0)),
            (Solid::Chest, pose(chest_rest(), 300.0)),
            (Solid::Chest, Pose { drawer: 0.35, ..pose(chest_rest(), 300.0) }),
            (Solid::Box, pose(box_rest(), 260.0)),
            (Solid::Box, Pose { alpha: 0.4, ..pose(side, 260.0) }),
        ];
        let still = whole.map(|(solid, pose)| move |pen: &Pen<'_>| draw(pen, model(solid), pose, &|_| None));
        let coming = [(0.3f32, 7), (0.65, 40), (0.95, 41)].map(|moment| {
            move |pen: &Pen<'_>| {
                let there = |canvas: &Canvas| {
                    canvas.translate((100.0, 100.0));
                };
                pen.with(there, |pen| {
                    let pose = Pose { at: (100.0, 100.0), ..pose(box_rest(), 100.0) };
                    glitched(pen, (200.0, 200.0), moment, &|pen| draw(pen, model(Solid::Box), pose, &|_| None));
                });
            }
        });
        let mut cells: Vec<&dyn Fn(&Pen<'_>)> = Vec::new();
        cells.extend(still.iter().map(|cell| cell as &dyn Fn(&Pen<'_>)));
        cells.extend(coming.iter().map(|cell| cell as &dyn Fn(&Pen<'_>)));
        for (word, look) in [("light", Look::Light), ("dark", Look::Dark)] {
            sheet::held(&format!("chessy-gifts-{word}"), look, &cells);
        }
    }
}
