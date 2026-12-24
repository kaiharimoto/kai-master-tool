//! Her toys (`PetToysInk.kt`), drawn as the duel's die and coin are: paper, an ink edge, and a step of ink for each way a
//! surface turns from the light ([`toy_shade`]), every surface placed in depth and turned by its own body, so a thrown ball
//! tumbles and a mouse flips as solids. Paper and ink only: nothing here is a colour.

use std::f64::consts::PI;

use neue_core::ai::chessy::toys::pet_toys::{Flakes, toy_light, toy_shade};
use neue_core::duel::dice::math::{Quat, V3};
use skia_safe::{Canvas, ClipOp, Color, PaintCap, PaintJoin, Path, PathBuilder, Point, Rect};

use super::pen::{Pen, at, faded, filled, line, round, sized, through};

/// The axes the yarn's bands are wound about.
const BANDS: [V3; 7] = [
    V3::of(0.0, 0.0, 1.0),
    V3::of(1.0, 0.0, 0.0),
    V3::of(0.0, 1.0, 0.0),
    V3::of(0.7, 0.7, 0.1),
    V3::of(-0.6, 0.5, 0.6),
    V3::of(0.5, -0.3, 0.8),
    V3::of(0.2, 0.9, -0.4),
];

/// The ink a surface with this normal is shaded with; none for the lit side.
fn shade(pen: &Pen<'_>, normal: V3) -> Option<Color> {
    let look = &pen.colours;
    match toy_shade(normal.dot(toy_light())) {
        0 => None,
        1 => Some(look.ink06),
        2 => Some(look.ink12),
        _ => Some(look.ink25),
    }
}

/// A turned point laid flat, `scale` pixels a unit, about `(x, y)`.
fn flat((x, y): (f32, f32), p: V3, scale: f32) -> Point {
    Point::new(x + p.x as f32 * scale, y + p.y as f32 * scale)
}

/// A rope as it lies: where each of its links is, across and down.
pub(super) type Run<'a> = [&'a [f32]; 2];

/// The path along a rope, curved through its links (`ropePath`).
fn along([x, y]: Run<'_>) -> Path {
    let points: Vec<Point> = x.iter().zip(y).map(|(x, y)| Point::new(*x, *y)).collect();
    let mut path = PathBuilder::new();
    let Some((last, _)) = points.split_last() else { return path.detach() };
    path.move_to(points[0]);
    for pair in points.windows(2).skip(1) {
        path.quad_to(pair[0], (pair[0] + pair[1]) * 0.5);
    }
    path.line_to(*last);
    path.detach()
}

/// A ball of yarn `r` pixels across its middle, turned `q`: a sphere in the dice's steps of shade, wound round with bands of
/// strands that turn with it, only the near halves drawn, and its loose end along `strand`.
pub(super) fn yarn(pen: &Pen<'_>, (x, y): (f32, f32), r: f32, q: Quat, strand: Option<Run<'_>>) {
    let look = &pen.colours;
    let anchor = q.rotate(V3::of(0.3, 0.95, 0.1).normalized());
    let loose = |pen: &Pen<'_>, near: bool| {
        if let Some(strand) = strand.filter(|_| (anchor.z >= 0.0) == near) {
            pen.stroke(&along(strand), &round(look.ink, (r * 0.07).max(1.0)));
        }
    };
    loose(pen, false);
    let disc = Path::oval(sized(x - r, y - r, r * 2.0, r * 2.0), None);
    pen.fill(&disc, look.paper);
    pen.with(
        |canvas| {
            canvas.clip_path(&disc, ClipOp::Intersect, true);
        },
        |pen| {
            lit(pen, (x, y), r, &disc);
            strands(pen, (x, y), r, q);
        },
    );
    pen.stroke(&disc, &line(look.ink, 1.5 * pen.px));
    loose(pen, true);
}

/// The strands it is wound with: each band a few turns side by side, the near half of each turn.
fn strands(pen: &Pen<'_>, middle: (f32, f32), r: f32, q: Quat) {
    for (k, axis) in BANDS.iter().enumerate() {
        let axis = axis.normalized();
        let other = if axis.x.abs() < 0.9 { V3::of(1.0, 0.0, 0.0) } else { V3::of(0.0, 1.0, 0.0) };
        let across = other.cross(axis).normalized();
        let up = axis.cross(across);
        for lane in -1..=1 {
            let off = f64::from(lane) * 0.085;
            let wide = (1.0 - off * off).sqrt();
            let mut path = PathBuilder::new();
            let mut drawing = false;
            for i in 0..=40 {
                let phi = f64::from(i) * 2.0 * PI / 40.0 + k as f64 * 0.37;
                let turn = across.times(phi.cos() * wide).plus(up.times(phi.sin() * wide)).plus(axis.times(off));
                let point = q.rotate(turn);
                if point.z > 0.0 {
                    let to = flat(middle, point, r);
                    if drawing {
                        path.line_to(to);
                    } else {
                        path.move_to(to);
                    }
                }
                drawing = point.z > 0.0;
            }
            pen.stroke(&path.detach(), &round(at(pen.colours.ink, 0.55), (r * 0.045).max(0.8)));
        }
    }
}

/// The ball's steps of shade: each region the light reaches at least so far, a spherical cap seen from the front.
fn lit(pen: &Pen<'_>, (x, y): (f32, f32), r: f32, disc: &Path) {
    let look = &pen.colours;
    let light = toy_light();
    let flat_light = light.x.hypot(light.y) as f32;
    let angle = (light.y.atan2(light.x) * 180.0 / PI) as f32;
    pen.fill(disc, look.ink25);
    for (reach, shade) in [(0.1f32, Some(look.ink12)), (0.45, Some(look.ink06)), (0.8, None)] {
        let rho = (1.0 - reach * reach).sqrt();
        let middle = x + reach * flat_light * r;
        let wide = rho * light.z as f32 * r;
        let mut cap = PathBuilder::new();
        cap.add_oval(Rect::new(middle - wide, y - rho * r, middle + wide, y + rho * r), None, None);
        // Past the edge of the ball on the lit side the cap wraps round out of sight: the edge bounds it.
        if flat_light >= reach {
            cap.add_rect(Rect::new(middle, y - r * 1.1, x + r * 1.1, y + r * 1.1), None, None);
        }
        let cap = cap.detach();
        pen.with(
            |canvas| {
                canvas.rotate(angle, Some(Point::new(x, y)));
            },
            |pen| {
                pen.fill(&cap, look.paper);
                if let Some(shade) = shade {
                    pen.fill(&cap, shade);
                }
            },
        );
    }
}

/// The mouse's body in quads: rings from its nose to its tail, and points round each.
const LAT: usize = 10;
const LON: usize = 18;

/// The mouse's body: an egg along its own x, its nose at the end, lying on its belly.
struct Egg {
    at: (f32, f32),
    q: Quat,
    length: f64,
    a: f64,
    b: f64,
    c: f64,
}

impl Egg {
    fn local(&self, theta: f64, phi: f64) -> V3 {
        let u = theta.cos();
        let taper = 1.0 - 0.38 * u.max(0.0);
        V3::of(self.a * u, -self.b * theta.sin() * phi.cos() * taper, self.c * theta.sin() * phi.sin() * taper)
    }

    fn world(&self, v: V3) -> Point {
        flat(self.at, self.q.rotate(v), 1.0)
    }

    fn normal(&self, v: V3) -> V3 {
        let n = V3::of(v.x / (self.a * self.a), v.y / (self.b * self.b), v.z / (self.c * self.c));
        self.q.rotate(n).normalized()
    }

    fn ear(&self, pen: &Pen<'_>, side: f64) {
        let look = &pen.colours;
        let middle = V3::of(self.a * 0.32, -self.b, self.c * 0.55 * side);
        let n = V3::of(0.55, 0.0, 0.83 * side).normalized();
        let up = V3::of(0.0, -1.0, 0.0);
        let along = n.cross(up).normalized();
        let re = self.length * 0.13;
        let ring = |up_by: &dyn Fn(f64) -> f64, along_by: f64| {
            let point = |i: i32| {
                let t = f64::from(i) * 2.0 * PI / 16.0;
                self.world(middle.plus(up.times(up_by(t))).plus(along.times(t.sin() * along_by)))
            };
            through((0..=16).map(point), true)
        };
        let rim = ring(&|t| t.cos() * re * 1.05, re);
        let inner = ring(&|t| t.cos() * re * 0.62 + re * 0.1, re * 0.58);
        let facing = self.q.rotate(n);
        pen.fill(&rim, look.paper);
        if let Some(ink) = shade(pen, if facing.z < 0.0 { facing.times(-1.0) } else { facing }) {
            pen.fill(&rim, ink);
        }
        if facing.z > 0.0 {
            pen.fill(&inner, look.ink12);
        }
        pen.stroke(&rim, &round(look.ink, 1.4 * pen.px));
    }

    /// Its body: every quad turned toward the person, filled by its step of shade, one path a step so no seams show, and its
    /// outline where a quad turned toward the person meets one turned away.
    fn body(&self, pen: &Pen<'_>) {
        let look = &pen.colours;
        let corner = |i: usize, j: usize| {
            self.world(self.local(PI * i as f64 / LAT as f64, 2.0 * PI * (j % LON) as f64 / LON as f64))
        };
        let mut seen = [[false; LON]; LAT];
        let mut all = PathBuilder::new();
        let mut steps = [PathBuilder::new(), PathBuilder::new(), PathBuilder::new(), PathBuilder::new()];
        for (i, row) in seen.iter_mut().enumerate() {
            for (j, near) in row.iter_mut().enumerate() {
                let middle = self.local(PI * (i as f64 + 0.5) / LAT as f64, 2.0 * PI * (j as f64 + 0.5) / LON as f64);
                let n = self.normal(middle);
                *near = n.z > 0.0;
                if *near {
                    let quad = [corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)];
                    let step = usize::try_from(toy_shade(n.dot(toy_light()))).unwrap_or_default();
                    for path in [&mut all, &mut steps[step]] {
                        path.add_polygon(&quad, true);
                    }
                }
            }
        }
        pen.fill(&all.detach(), look.paper);
        let [_, faint, darker, darkest] = steps.map(|mut step| step.detach());
        pen.fill(&faint, look.ink06);
        pen.fill(&darker, look.ink12);
        pen.fill(&darkest, look.ink25);
        let mut rim = PathBuilder::new();
        let mut edge = |from: Point, to: Point| {
            rim.move_to(from);
            rim.line_to(to);
        };
        for i in 0..LAT {
            for j in (0..LON).filter(|j| seen[i][*j]) {
                if i > 0 && !seen[i - 1][j] {
                    edge(corner(i, j), corner(i, j + 1));
                }
                if i < LAT - 1 && !seen[i + 1][j] {
                    edge(corner(i + 1, j), corner(i + 1, j + 1));
                }
                if !seen[i][(j + 1) % LON] {
                    edge(corner(i, j + 1), corner(i + 1, j + 1));
                }
                if !seen[i][(j + LON - 1) % LON] {
                    edge(corner(i, j), corner(i + 1, j));
                }
            }
        }
        pen.stroke(&rim.detach(), &round(look.ink, 1.4 * pen.px));
    }

    /// Its eyes turned toward the person, its nose and its whiskers.
    fn face(&self, pen: &Pen<'_>) {
        let look = &pen.colours;
        let long = self.length as f32;
        for side in [1.0, -1.0] {
            let eye = self.local(PI * 0.2, PI * 0.5 * side - 0.55 * side);
            if self.normal(eye).z > 0.05 {
                let o = self.world(eye);
                pen.dot(o, long * 0.035, look.ink);
                pen.dot(o + Point::new(-long * 0.01, -long * 0.012), long * 0.012, look.paper);
            }
        }
        pen.dot(self.world(V3::of(self.a, -self.b * 0.05, 0.0)), long * 0.03, look.ink);
        let whisker = line(at(look.ink, 0.7), 0.9 * pen.px);
        for side in [1.0, -1.0] {
            for k in [-1.0, 0.0, 1.0] {
                let from = V3::of(self.a * 0.9, -self.b * 0.05 + k * self.b * 0.08, self.c * 0.12 * side);
                let to = V3::of(self.a * 1.25, -self.b * 0.05 + k * self.b * 0.3, self.c * 0.9 * side);
                pen.line(self.world(from), self.world(to), &whisker);
            }
        }
    }

    /// The key on its back, a stem and a bow of two loops, turned `key`.
    fn key(&self, pen: &Pen<'_>, key: f32) {
        let look = &pen.colours;
        let top = V3::of(-self.a * 0.15, -self.b * 1.45, 0.0);
        let mut stem = line(look.ink, 1.6 * pen.px);
        stem.set_stroke_cap(PaintCap::Round);
        pen.line(self.world(V3::of(-self.a * 0.15, -self.b * 0.95, 0.0)), self.world(top), &stem);
        let wide = V3::of(f64::from(key).cos(), 0.0, f64::from(key).sin());
        for side in [1.0, -1.0] {
            let point = |i: i32| {
                let t = f64::from(i) * 2.0 * PI / 14.0;
                let out = wide.times(side * self.length * 0.11 + t.cos() * self.length * 0.09);
                self.world(top.plus(out).plus(V3::of(0.0, -1.0, 0.0).times(t.sin() * self.length * 0.07)))
            };
            let looped = through((0..=14).map(point), true);
            pen.fill(&looped, look.paper);
            pen.fill(&looped, look.ink12);
            pen.stroke(&looped, &round(look.ink, 1.4 * pen.px));
        }
    }
}

/// A clockwork mouse `length` pixels nose to tail, turned `q`, its key turned `key` and its tail along `tail`.
pub(super) fn mouse(pen: &Pen<'_>, (x, y): (f32, f32), length: f32, (q, key): (Quat, f32), tail: Option<Run<'_>>) {
    let long = f64::from(length);
    let egg = Egg { at: (x, y), q, length: long, a: long * 0.5, b: long * 0.21, c: long * 0.24 };
    // The tail first: it hangs behind.
    if let Some(tail) = tail {
        let mut hung = line(pen.colours.ink, (length * 0.035).max(1.0));
        hung.set_stroke_cap(PaintCap::Round);
        pen.stroke(&along(tail), &hung);
    }
    let ears = |near: bool| {
        for side in [1.0, -1.0] {
            if (egg.q.rotate(V3::of(0.55, 0.0, 0.83 * side)).z >= 0.0) == near {
                egg.ear(pen, side);
            }
        }
    };
    ears(false);
    egg.body(pen);
    egg.face(pen);
    ears(true);
    egg.key(pen, key);
}

/// The feather wand: a dowel from its handle at `from` to its tip at `to`, with a grip and a ribbon wound round it, its
/// string, and the feather `long` pixels at the string's end along its last link, fluttering with `speed`.
pub(super) fn wand(pen: &Pen<'_>, (from, to): (Point, Point), string: Option<Run<'_>>, speed: f32, long: f32) {
    let (look, px) = (&pen.colours, pen.px);
    let whole = to - from;
    let len = whole.x.hypot(whole.y);
    let thick = (3.0 * px).max(len * 0.045);
    let capped = |colour: Color, width: f32| {
        let mut paint = line(colour, width);
        paint.set_stroke_cap(PaintCap::Round);
        paint
    };
    // The string first, behind the feather.
    if let Some(string) = string {
        pen.stroke(&along(string), &round(look.ink, 1.1 * px));
    }
    // The dowel: ink edges, a paper core, the shaded underside, the ribbon's turns.
    pen.line(from, to, &capped(look.ink, thick));
    pen.line(from, to, &capped(look.paper, thick - 2.6 * px));
    let way = Point::new(whole.x / len.max(1.0), whole.y / len.max(1.0));
    let across = Point::new(-way.y, way.x);
    let under = across * (thick * 0.2);
    pen.line(from + under, to + under, &line(look.ink12, (thick - 2.6 * px) * 0.45));
    for k in 1..=9u8 {
        let middle = from + whole * (0.26 + f32::from(k) * 0.07);
        let (out, on) = (across * (thick * 0.45), way * (thick * 0.3));
        pen.line(middle - out - on, middle + out + on, &line(at(look.ink, 0.6), 0.9 * px));
    }
    // The grip: a sleeve of darker ink at the handle.
    let grip = from + way * (len * 0.22);
    pen.line(from, grip, &capped(look.ink, thick * 1.35));
    pen.line(from, grip, &capped(look.ink25, thick * 1.35 - 2.6 * px));
    // The feather, along the string's last link.
    if let Some(string) = string {
        let ends = |back: usize| {
            let at = string[0].len() - 1 - back;
            Point::new(string[0][at], string[1][at])
        };
        let link = ends(0) - ends(1);
        let span = link.x.hypot(link.y).max(1e-3);
        feather(pen, ends(0), Point::new(link.x / span, link.y / span), long, speed);
    } else {
        feather(pen, to, way, long, speed);
    }
}

/// A feather from its root along `way`, `len` long: its vane in paper with one side shaded, its barbs, the quill.
fn feather(pen: &Pen<'_>, root: Point, way: Point, len: f32, speed: f32) {
    const HALF_TURN: f32 = std::f32::consts::PI;
    let (look, px) = (&pen.colours, pen.px);
    let across = Point::new(-way.y, way.x);
    let flutter = (speed / 900.0).clamp(0.0, 1.0);
    let point = |f: f32, side: f32, wide: f32| {
        let bend = (f * HALF_TURN).sin() * len * 0.06 * flutter;
        root + way * (len * f) + across * (side * wide + bend)
    };
    let width = |f: f32| len * 0.2 * ((f - 0.12).clamp(0.0, 1.0) / 0.88 * HALF_TURN).sin().max(0.0) * (1.0 - 0.25 * f);
    let along = |i: u8| 0.12 + 0.88 * f32::from(i) / 18.0;
    let side = |way: f32| (0..=18u8).map(move |i| point(along(i), way, width(along(i))));
    let vane = through(side(1.0).chain(side(-1.0).rev()), true);
    let shaded = through(side(-1.0).chain((0..=18u8).rev().map(|i| point(along(i), 0.0, 0.0))), true);
    pen.fill(&vane, look.paper);
    pen.fill(&shaded, look.ink06);
    // Barbs: swept back from the quill to the vane's edge, a split or two in them.
    let mut barbs = PathBuilder::new();
    for k in 0..=14i8 {
        let f = 0.16 + f32::from(k) * 0.055;
        if f > 0.98 {
            break;
        }
        for side in [1i8, -1] {
            if (k * 3 + side) % 7 == 0 {
                continue;
            }
            barbs.move_to(point(f, 0.0, 0.0));
            barbs.line_to(point((f - 0.06).max(0.12), f32::from(side), width(f) * 0.96));
        }
    }
    pen.stroke(&barbs.detach(), &line(at(look.ink, 0.45), 0.8 * px));
    let mut edge = line(look.ink, 1.2 * px);
    edge.set_stroke_join(PaintJoin::Round);
    pen.stroke(&vane, &edge);
    // The quill, through it, and its fluff at the root.
    pen.line(point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0), &round(look.ink, 1.4 * px));
    for k in [-2.0f32, -1.0, 0.0, 1.0, 2.0] {
        let from = point(0.08, 0.0, 0.0);
        let (sin, cos) = (k * 0.45).sin_cos();
        let out = Point::new(way.x * cos - way.y * sin, way.y * cos + way.x * sin) * (len * 0.1);
        pen.line(from, from + out, &round(at(look.ink, 0.5), 0.8 * px));
    }
}

/// How a bag of catnip stands: tipped `angle` degrees about its middle, `fill` of it left, `faded` while it fills again.
#[derive(Clone, Copy)]
pub(super) struct Bag {
    pub angle: f32,
    pub fill: f32,
    pub faded: bool,
}

/// A bag of catnip `size` pixels across: paper lit from the left, its far side a step darker, its top rolled down into a
/// cuff, its mouth open and dark when it tips, a few flakes at the rim while it holds any, and a leaf printed on it.
pub(super) fn catnip(pen: &Pen<'_>, (x, y): (f32, f32), size: f32, bag: Bag) {
    pen.with(
        |canvas| {
            canvas.rotate(bag.angle, Some(Point::new(x, y)));
        },
        |pen| {
            let alpha = if bag.faded { 0.35 } else { 1.0 };
            paper_bag(pen, (x, y), size, bag, alpha);
            leaf(pen, (x, y), size, alpha);
        },
    );
}

fn paper_bag(pen: &Pen<'_>, (x, y): (f32, f32), size: f32, bag: Bag, alpha: f32) {
    let (look, px) = (&pen.colours, pen.px);
    let (top, bottom) = (y - size * 0.55, y + size * 0.45);
    let (tw, bw) = (size * 0.36, size * 0.4);
    let corners = [(x - tw, top), (x + tw, top), (x + bw, bottom), (x - bw, bottom)];
    let body = through(corners.map(Point::from), true);
    pen.fill(&body, at(look.paper, alpha));
    pen.with(
        |canvas| {
            canvas.clip_path(&body, ClipOp::Intersect, true);
        },
        |pen| {
            // Its far side a step darker, its fold down the middle of the near one, and the cuff rolled down.
            let fold = x + bw * 0.45;
            pen.canvas.draw_rect(sized(fold, top, bw, size), &filled(faded(look.ink12, alpha)));
            pen.line((fold, top), (fold, bottom), &line(faded(look.ink25, alpha), 0.8 * px));
            let cuff = sized(x - bw, top, bw * 2.0, size * 0.15);
            pen.canvas.draw_rect(cuff, &filled(faded(look.ink06, alpha)));
        },
    );
    let hem = top + size * 0.15;
    pen.line((x - tw * 1.02, hem), (x + tw * 1.04, hem), &line(at(look.ink, alpha), px));
    pen.stroke(&body, &line(at(look.ink, alpha), 1.4 * px));
    // The mouth: open and dark as it tips, flakes at the rim while there are any.
    let open = (bag.angle.abs() / 50.0).clamp(0.18, 1.0);
    let mh = size * 0.1 * open;
    let mouth = sized(x - tw * 0.9, top - mh / 2.0, tw * 1.8, mh);
    pen.oval(mouth, &filled(at(look.ink, 0.75 * alpha)));
    pen.oval(mouth, &line(at(look.ink, alpha), 1.1 * px));
    if bag.fill > 0.0 {
        let n = (2.0 + bag.fill * 5.0) as u8;
        let mut fleck = line(faded(look.ink, alpha), 1.6 * px);
        fleck.set_stroke_cap(PaintCap::Round);
        for k in 0..n {
            let fx = x - tw * 0.7 + tw * 1.4 * (f32::from(k) + 0.5) / f32::from(n);
            let fy = top - mh * 0.25 + if k % 2 == 0 { -1.0 } else { 1.0 } * mh * 0.15;
            pen.line((fx - size * 0.025, fy), (fx + size * 0.025, fy - size * 0.012), &fleck);
        }
    }
}

/// The leaf printed on the bag: a catnip leaf, toothed, with its veins.
fn leaf(pen: &Pen<'_>, (x, y): (f32, f32), size: f32, alpha: f32) {
    let (look, px) = (&pen.colours, pen.px);
    let turned = |canvas: &Canvas| {
        canvas.rotate(-14.0, Some(Point::new(x, y + size * 0.12)));
    };
    pen.with(turned, |pen| {
        let (lx, ly, lw, ll) = (x - size * 0.04, y + size * 0.12, size * 0.2, size * 0.32);
        let tooth = |k: u8, side: f32| {
            let f = f32::from(k) / 5.0;
            let wide = lw * (f * std::f32::consts::PI).sin() * if k.is_multiple_of(2) { 1.0 } else { 0.82 };
            Point::new(lx + side * wide, ly - ll / 2.0 + ll * f)
        };
        let (tip, stem) = (Point::new(lx, ly - ll / 2.0), Point::new(lx, ly + ll / 2.0));
        let right = (0..=5).map(|k| tooth(k, 1.0));
        let left = (0..=5).rev().map(|k| tooth(k, -1.0));
        let shape = through(std::iter::once(tip).chain(right).chain([stem]).chain(left), true);
        pen.fill(&shape, faded(look.ink12, alpha));
        let mut edge = line(at(look.ink, alpha), px);
        edge.set_stroke_join(PaintJoin::Round);
        pen.stroke(&shape, &edge);
        pen.line(tip, stem + Point::new(0.0, size * 0.06), &line(at(look.ink, alpha), px));
        for k in [1.0f32, 2.0, 3.0] {
            let from = Point::new(lx, ly - ll / 2.0 + ll * k / 4.0);
            for side in [1.0, -1.0] {
                pen.line(
                    from,
                    from + Point::new(side * lw * 0.55, -ll * 0.1),
                    &line(at(look.ink, 0.6 * alpha), 0.8 * px),
                );
            }
        }
    });
}

/// Catnip in the air and on the floor: each a short dark fleck turned its own way, in two shades of ink, fading as it goes.
pub(super) fn flakes(pen: &Pen<'_>, all: &Flakes) {
    let (look, px) = (&pen.colours, pen.px);
    let len = 3.2 * px;
    for (i, flake) in all.all().iter().enumerate() {
        let alpha = all.alpha(i);
        if alpha <= 0.0 {
            continue;
        }
        let (sin, cos) = (flake.turn * (std::f32::consts::PI / 180.0)).sin_cos();
        let out = Point::new(cos * len, sin * len * if flake.down { 0.35 } else { 1.0 });
        let ink = if i % 3 == 0 { look.quiet } else { look.ink };
        let mut fleck = line(faded(ink, alpha), 1.7 * px);
        fleck.set_stroke_cap(PaintCap::Round);
        let middle = Point::new(flake.x, flake.y);
        pen.line(middle - out, middle + out, &fleck);
    }
}

#[cfg(test)]
mod tests {
    use super::super::pen::sheet;
    use super::*;
    use neue_kit::tokens::Look;

    fn turned(w: f64, x: f64, y: f64, z: f64) -> Quat {
        Quat::of(w, x, y, z).normalized()
    }

    /// A rope of so many links hanging from a point, swung to one side.
    fn rope(links: u8, x: f32, y: f32, step: f32) -> [Vec<f32>; 2] {
        let at = |i: u8| (x + (f32::from(i) * 0.5).sin() * step * 1.4, y + f32::from(i) * step);
        let (across, down) = (0..=links).map(at).unzip();
        [across, down]
    }

    #[test]
    fn her_toys_are_kotlins_turned_and_tipped() {
        let turns = [turned(1.0, 0.0, 0.0, 0.0), turned(0.8, 0.5, -0.2, 0.3), turned(0.2, -0.6, 0.7, 0.1)];
        let hung = [
            rope(8, 220.0, 230.0, 16.0),
            rope(8, 200.0, 190.0, 16.0),
            rope(6, 90.0, 200.0, 18.0),
            rope(7, 260.0, 40.0, 22.0),
        ];
        let lies = |i: usize| -> Option<Run<'_>> { Some([&hung[i][0], &hung[i][1]]) };
        let ends = |x: f32, y: f32, to_x: f32, to_y: f32| (Point::new(x, y), Point::new(to_x, to_y));
        let bag = |angle: f32, fill: f32, faded: bool| Bag { angle, fill, faded };
        let middle = (200.0, 200.0);
        for (word, look) in [("light", Look::Light), ("dark", Look::Dark)] {
            let cells: [&dyn Fn(&Pen<'_>); 13] = [
                &|pen| yarn(pen, middle, 90.0, turns[0], None),
                &|pen| yarn(pen, (200.0, 160.0), 80.0, turns[1], lies(0)),
                &|pen| yarn(pen, (200.0, 160.0), 40.0, turns[2], lies(1)),
                &|pen| mouse(pen, middle, 240.0, (turns[0], 0.0), None),
                &|pen| mouse(pen, middle, 240.0, (turned(0.97, 0.0, 0.26, 0.0), 0.8), lies(2)),
                &|pen| mouse(pen, middle, 150.0, (turned(0.1, 0.0, 1.0, 0.0), 2.2), None),
                &|pen| mouse(pen, middle, 240.0, (turns[1], 1.4), None),
                &|pen| wand(pen, ends(60.0, 330.0, 300.0, 60.0), None, 0.0, 120.0),
                &|pen| wand(pen, ends(60.0, 200.0, 260.0, 40.0), lies(3), 1400.0, 110.0),
                &|pen| catnip(pen, middle, 200.0, bag(0.0, 1.0, false)),
                &|pen| catnip(pen, middle, 200.0, bag(125.0, 0.4, false)),
                &|pen| catnip(pen, middle, 120.0, bag(-30.0, 0.0, false)),
                &|pen| catnip(pen, middle, 200.0, bag(0.0, 1.0, true)),
            ];
            sheet::held(&format!("chessy-toys-{word}"), look, &cells);
        }
    }
}
