//! `core/ai/chessy/gifts/GiftMeshes.kt`: every gift as a real solid: the box she makes and its lid, a card, the polaroid,
//! the folded note, the crystal heart, the cupcake, and the chest of drawers they are kept in. Built once.
//!
//! Parity lane: `chessy-gifts`.

use std::f64::consts::PI;
use std::sync::LazyLock;

use super::gift_catalog::GiftKind;
use crate::duel::dice::math::V3;
use crate::kotlin::floats::coerce64;
use crate::kotlin::hypot::hypot;

/// `GiftMat`: what a face is made of: the painter gives each its colours and its shading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum GiftMat {
    Paper,
    Ink,
    Box,
    Ribbon,
    Crystal,
    Wrapper,
    Frosting,
    Cherry,
    Stem,
    SprinklePink,
    SprinkleBlue,
    SprinkleYellow,
    SprinkleWhite,
    CardEdge,
    PhotoBack,
    Note,
    Wood,
    Knob,
}

/// `GiftTex`: a face drawn with a picture: the picture's top-left, top-right and bottom-left land on the face's first,
/// second and fourth corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum GiftTex {
    CardFront,
    CardBack,
    Photo,
    NoteOut,
    NoteIn,
}

/// `Face`: one flat face: its corners (indices, counter-clockwise seen from outside), what it is made of, and its picture
/// if any.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Face {
    pub idx: Vec<usize>,
    pub mat: GiftMat,
    pub tex: Option<GiftTex>,
}

/// The box round some points: its least and its greatest corner.
fn bounds(points: impl Iterator<Item = V3>) -> (V3, V3) {
    let least = V3::of(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    points.fold((least, least.times(-1.0)), |(lo, hi), p| {
        (V3::of(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)), V3::of(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)))
    })
}

/// A box's eight corners: bit 0 across, bit 1 down, bit 2 toward the person.
fn corners(lo: V3, hi: V3) -> [V3; 8] {
    std::array::from_fn(|k| {
        let of = |bit: usize, lo: f64, hi: f64| if k & bit == 0 { lo } else { hi };
        V3::of(of(1, lo.x, hi.x), of(2, lo.y, hi.y), of(4, lo.z, hi.z))
    })
}

/// `Mesh`: a solid as faces about its middle, about one unit across.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    v: Vec<V3>,
    faces: Vec<Face>,
}

impl Mesh {
    /// `v`: its points.
    #[must_use]
    pub fn points(&self) -> &[V3] {
        &self.v
    }

    /// `faces`.
    #[must_use]
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    /// `corners`: the eight corners of its box, the first its least and the last its greatest.
    #[must_use]
    pub fn corners(&self) -> [V3; 8] {
        let (lo, hi) = bounds(self.v.iter().copied());
        corners(lo, hi)
    }

    /// `normal`: a face's outward normal (not unit), by Newell's method over all its corners.
    #[must_use]
    pub fn normal(&self, f: &Face) -> V3 {
        newell(&self.at(f))
    }

    /// `centroid`: a face's middle.
    #[must_use]
    pub fn centroid(&self, f: &Face) -> V3 {
        middle(&self.at(f))
    }

    /// `GiftMeshes.volume`: the signed volume of a closed mesh: positive when its faces wind outward.
    #[must_use]
    pub fn volume(&self) -> f64 {
        let mut s = 0.0;
        for f in &self.faces {
            let p = self.at(f);
            for i in 1..p.len() - 1 {
                s += p[0].dot(p[i].cross(p[i + 1]));
            }
        }
        s / 6.0
    }

    fn at(&self, f: &Face) -> Vec<V3> {
        f.idx.iter().map(|i| self.v[*i]).collect()
    }
}

fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

fn middle(points: &[V3]) -> V3 {
    points.iter().fold(V3::ZERO, |s, p| s.plus(*p)).times(1.0 / count(points.len()))
}

/// `newell`: a polygon's normal by Newell's method: sound for faces a little off flat, as a cut gem's kites are.
#[must_use]
pub fn newell(points: &[V3]) -> V3 {
    let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
    for (a, p) in points.iter().enumerate() {
        let q = points[(a + 1) % points.len()];
        x += (p.y - q.y) * (p.z + q.z);
        y += (p.z - q.z) * (p.x + q.x);
        z += (p.x - q.x) * (p.y + q.y);
    }
    V3::of(x, y, z)
}

/// `GiftModel`: a gift's solid, in parts that move apart (the chest's drawer slides out of its body).
#[derive(Debug, Clone, PartialEq)]
pub struct GiftModel {
    parts: Vec<&'static Mesh>,
    corners: [V3; 8],
}

impl GiftModel {
    fn new(parts: Vec<&'static Mesh>) -> Self {
        let (lo, hi) = bounds(parts.iter().flat_map(|m| m.v.iter().copied()));
        Self { parts, corners: corners(lo, hi) }
    }

    /// `parts`.
    #[must_use]
    pub fn parts(&self) -> &[&'static Mesh] {
        &self.parts
    }

    /// `corners`: the eight corners of the box round all of it.
    #[must_use]
    pub fn corners(&self) -> &[V3; 8] {
        &self.corners
    }
}

/// A box's six faces by its eight corners, the front first and the back second.
const SIDES: [[usize; 4]; 6] = [[4, 5, 7, 6], [1, 0, 2, 3], [1, 3, 7, 5], [4, 6, 2, 0], [1, 5, 4, 0], [6, 7, 3, 2]];

#[derive(Default)]
struct Builder {
    v: Vec<V3>,
    f: Vec<Face>,
}

impl Builder {
    fn p(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.v.push(V3::of(x, y, z));
        self.v.len() - 1
    }

    fn face(&mut self, mat: GiftMat, idx: &[usize]) {
        self.f.push(Face { idx: idx.to_vec(), mat, tex: None });
    }

    /// The six faces of eight corners. Its front (toward the person) and its back may carry pictures.
    fn sides(&mut self, c: [usize; 8], mat: GiftMat, tex: [Option<GiftTex>; 2]) {
        for (k, side) in SIDES.iter().enumerate() {
            let tex = tex.get(k).copied().flatten();
            self.f.push(Face { idx: side.iter().map(|i| c[*i]).collect(), mat, tex });
        }
    }

    /// An axis-aligned box about a middle, by its half-sizes.
    fn block(&mut self, [cx, cy, cz]: [f64; 3], [hx, hy, hz]: [f64; 3], mat: GiftMat, tex: [Option<GiftTex>; 2]) {
        let c = std::array::from_fn(|k| {
            let of = |bit: usize, h: f64| if k & bit == 0 { -h } else { h };
            self.p(cx + of(1, hx), cy + of(2, hy), cz + of(4, hz))
        });
        self.sides(c, mat, tex);
    }

    fn cuboid(&mut self, middle: [f64; 3], half: [f64; 3], mat: GiftMat) {
        self.block(middle, half, mat, [None, None]);
    }

    /// One loop of the bow, leaning out to `side`: a flattened ring of ribbon.
    fn bow(&mut self, side: f64) {
        let n: u8 = 10;
        let ring: Vec<(usize, usize)> = (0..n)
            .map(|k| {
                let a = 2.0 * PI * f64::from(k) / f64::from(n);
                let x = side * (0.17 + 0.15 * a.cos());
                let y = -0.6 + 0.1 * a.sin() - 0.04 * side * a.cos();
                (self.p(x, y, -0.05), self.p(x, y, 0.05))
            })
            .collect();
        for (k, (a0, a1)) in ring.iter().copied().enumerate() {
            let (b0, b1) = ring[(k + 1) % ring.len()];
            let (out, back) =
                if side > 0.0 { ([a0, b0, b1, a1], [a1, b1, b0, a0]) } else { ([a0, a1, b1, b0], [a0, b0, b1, a1]) };
            self.face(GiftMat::Ribbon, &out);
            self.face(GiftMat::Ribbon, &back);
        }
    }

    /// A ring of `n` points, each its own radius, at height `y`, turned by `turn`.
    fn ring(&mut self, n: usize, r: impl Fn(usize) -> f64, y: f64, turn: f64) -> Vec<usize> {
        (0..n)
            .map(|k| {
                let a = 2.0 * PI * count(k) / count(n) + turn;
                self.p(r(k) * a.cos(), y, r(k) * a.sin())
            })
            .collect()
    }

    /// Faces between two rings of the same count, `lower` below `upper` (y down), wound outward.
    fn band(&mut self, lower: &[usize], upper: &[usize], mat: GiftMat) {
        let n = lower.len();
        for k in 0..n {
            let j = (k + 1) % n;
            self.face(mat, &[lower[k], lower[j], upper[j], upper[k]]);
        }
    }

    /// A little sphere of radius `r`.
    fn sphere(&mut self, [cx, cy, cz]: [f64; 3], r: f64, mat: GiftMat) {
        let lon = 10;
        let top = self.p(cx, cy - r, cz);
        let bottom = self.p(cx, cy + r, cz);
        let mut rings: Vec<Vec<usize>> = Vec::new();
        for i in 1..6_u8 {
            let t = PI * f64::from(i) / 6.0;
            let ring = self.ring(lon, |_| r * t.sin(), cy - r * t.cos(), 0.0);
            for idx in &ring {
                let q = self.v[*idx];
                self.v[*idx] = V3::of(q.x + cx, q.y, q.z + cz);
            }
            rings.push(ring);
        }
        for k in 0..lon {
            self.face(mat, &[rings[0][(k + 1) % lon], top, rings[0][k]]);
        }
        for pair in rings.windows(2) {
            self.band(&pair[1], &pair[0], mat);
        }
        let last = &rings[rings.len() - 1];
        for k in 0..lon {
            self.face(mat, &[last[k], bottom, last[(k + 1) % lon]]);
        }
    }

    /// One sprinkle: a tiny rod lying round the frosting at angle `a`.
    fn sprinkle(&mut self, [x, y, z]: [f64; 3], a: f64, mat: GiftMat) {
        let l = 0.045;
        let t = 0.012;
        let dx = -a.sin() * l;
        let dz = a.cos() * l;
        let c = std::array::from_fn(|k| {
            let s = if k & 1 == 0 { -1.0 } else { 1.0 };
            // across the rod the other way round, so its frame turns as the box's does and its faces wind outward
            let across = if k & 4 == 0 { t } else { -t };
            let down = if k & 2 == 0 { -t } else { t };
            self.p(x + dx * s + across * a.cos(), y + down, z + dz * s + across * a.sin())
        });
        self.sides(c, mat, [None, None]);
    }

    fn mesh(self) -> Mesh {
        Mesh { v: self.v, faces: self.f }
    }
}

/// `boxBody`: the box she makes, its ribbon round it both ways.
static BOX_BODY: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    b.cuboid([0.0, 0.08, 0.0], [0.5, 0.4, 0.5], GiftMat::Box);
    b.cuboid([0.0, 0.08, 0.0], [0.1, 0.405, 0.505], GiftMat::Ribbon);
    b.cuboid([0.0, 0.08, 0.0], [0.505, 0.405, 0.1], GiftMat::Ribbon);
    b.mesh()
});

/// `boxLid`: its lid, with the bow: two loops leaning apart, and a knot.
static BOX_LID: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    b.cuboid([0.0, -0.38, 0.0], [0.54, 0.1, 0.54], GiftMat::Box);
    b.cuboid([0.0, -0.38, 0.0], [0.1, 0.105, 0.545], GiftMat::Ribbon);
    b.cuboid([0.0, -0.38, 0.0], [0.545, 0.105, 0.1], GiftMat::Ribbon);
    b.bow(-1.0);
    b.bow(1.0);
    b.cuboid([0.0, -0.51, 0.0], [0.07, 0.05, 0.07], GiftMat::Ribbon);
    b.mesh()
});

/// `card`: 59 by 86, a sixtieth thick: its face and its back are pictures, its edges paper.
static CARD: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    let half = [0.5 * 59.0 / 86.0, 0.5, 1.0 / 120.0];
    b.block([0.0; 3], half, GiftMat::CardEdge, [Some(GiftTex::CardFront), Some(GiftTex::CardBack)]);
    b.mesh()
});

/// `photo`: the polaroid: its front the picture, its back plain.
static PHOTO: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    b.block([0.0; 3], [0.42, 0.5, 0.012], GiftMat::Paper, [Some(GiftTex::Photo), None]);
    b.f[1].mat = GiftMat::PhotoBack;
    b.mesh()
});

/// `note`: folded like a card and stood half open: its cover turned 70° toward the person about its hinge on the left, the
/// inside (her words) facing out of the back panel.
static NOTE: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    let (w, h, t) = (0.62, 0.44, 0.006);
    // the back panel, its inside facing the person
    b.block([w / 2.0 - w * 0.2, 0.0, -t], [w / 2.0, h, t], GiftMat::Note, [Some(GiftTex::NoteIn), None]);
    // the cover, opened about the hinge
    let open = 70.0 * PI / 180.0;
    let hx = -w * 0.2;
    let c = std::array::from_fn(|k| {
        let x = hx + if k & 1 == 0 { 0.0 } else { w };
        let y = if k & 2 == 0 { -h } else { h };
        let z = if k & 4 == 0 { -t } else { t };
        let dx = x - hx;
        b.p(hx + dx * open.cos() - z * open.sin(), y, dx * open.sin() + z * open.cos() + t)
    });
    b.sides(c, GiftMat::Note, [Some(GiftTex::NoteOut), None]);
    b.mesh()
});

/// `heartOutline`: the heart's outline, `n` points from the dip at the top round to the point at the bottom and back, y
/// down, about a unit tall.
#[must_use]
pub fn heart_outline(n: usize) -> Vec<(f64, f64)> {
    let raw: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let t = 2.0 * PI * count(k) / count(n);
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (16.0 * t.sin().powf(3.0), -y)
        })
        .collect();
    let min_y = raw.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = raw.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let s = 1.0 / (max_y - min_y);
    let my = f64::midpoint(min_y, max_y);
    raw.into_iter().map(|(x, y)| (x * s, (y - my) * s)).collect()
}

/// `heart`: the crystal heart as a heart brilliant: a thin girdle on the heart's outline; a crown of a table, 8 stars, 8
/// kites and 16 upper girdle facets; a pavilion of 8 mains running to the culet and 16 lower girdles. Every face is turned
/// to face out from the middle.
static HEART: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    let n = 32;
    let o = heart_outline(n);
    let cx = 0.0;
    let cy = o.iter().fold(0.0, |sum, p| sum + p.1) / count(n) + 0.04;
    let g = 0.015;
    let h = 0.17;
    let run = h / (34.0 * PI / 180.0).tan();
    let culet_z = -0.40;
    let gt: Vec<usize> = o.iter().map(|(x, y)| b.p(*x, *y, g)).collect();
    let gb: Vec<usize> = o.iter().map(|(x, y)| b.p(*x, *y, -g)).collect();
    let mains: Vec<usize> = (0..n).step_by(4).collect();
    let m = mains.len();
    let table: Vec<usize> = mains
        .iter()
        .map(|k| {
            let (x, y) = o[*k];
            let sk = coerce64(1.0 - run / hypot(x - cx, y - cy), 0.42, 0.58);
            b.p(cx + (x - cx) * sk, cy + (y - cy) * sk, g + h)
        })
        .collect();
    // star points: halfway from the table edge's middle to the girdle's half point, on a shallower slope than the kites
    let stars: Vec<usize> = (0..m)
        .map(|i| {
            let (p, q, r) = (b.v[table[i]], b.v[table[(i + 1) % m]], b.v[gt[mains[i] + 2]]);
            b.p(((p.x + q.x) / 2.0 + r.x) / 2.0, ((p.y + q.y) / 2.0 + r.y) / 2.0, g + 0.55 * h)
        })
        .collect();
    let culet = b.p(cx, cy, culet_z);
    let lows: Vec<usize> = (0..m)
        .map(|i| {
            let q = b.v[gb[mains[i] + 2]];
            b.p(q.x + (cx - q.x) * 0.77, q.y + (cy - q.y) * 0.77, -g + 0.8 * (culet_z + g))
        })
        .collect();
    let mut faces = vec![table.clone()];
    for i in 0..m {
        let k = mains[i];
        let prev = (i + m - 1) % m;
        let next = (k + 4) % n;
        faces.push(vec![table[i], table[(i + 1) % m], stars[i]]);
        faces.push(vec![table[i], stars[prev], gt[k], stars[i]]);
        faces.push(vec![stars[i], gt[k], gt[k + 1], gt[k + 2]]);
        faces.push(vec![stars[i], gt[k + 2], gt[k + 3], gt[next]]);
        faces.push(vec![culet, lows[prev], gb[k], lows[i]]);
        faces.push(vec![lows[i], gb[k], gb[k + 1], gb[k + 2]]);
        faces.push(vec![lows[i], gb[k + 2], gb[k + 3], gb[next]]);
    }
    for k in 0..n {
        faces.push(vec![gt[k], gb[k], gb[(k + 1) % n], gt[(k + 1) % n]]);
    }
    // every face out from the middle
    let mid = V3::of(cx, cy, 0.0);
    for mut f in faces {
        let points: Vec<V3> = f.iter().map(|i| b.v[*i]).collect();
        if newell(&points).dot(middle(&points).minus(mid)) < 0.0 {
            f.reverse();
        }
        b.face(GiftMat::Crystal, &f);
    }
    b.mesh()
});

/// `cupcake`.
static CUPCAKE: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    let n = 32;
    // the wrapper: a pleated cup, narrow at its foot
    let pleated = |r: f64| move |k: usize| r * if k.is_multiple_of(2) { 1.0 } else { 0.95 };
    let foot = b.ring(n, pleated(0.3), 0.5, 0.0);
    let lip = b.ring(n, pleated(0.4), 0.06, 0.0);
    b.band(&foot, &lip, GiftMat::Wrapper);
    let bottom = b.p(0.0, 0.5, 0.0);
    for k in 0..n {
        b.face(GiftMat::Wrapper, &[foot[k], bottom, foot[(k + 1) % n]]);
    }
    // the frosting: a swirl of three rolls, each smaller and turned a little more, up to a point
    let profile = [
        (0.42, 0.08),
        (0.47, 0.01),
        (0.43, -0.07),
        (0.34, -0.11),
        (0.38, -0.17),
        (0.3, -0.25),
        (0.24, -0.28),
        (0.26, -0.33),
        (0.16, -0.41),
        (0.07, -0.47),
    ];
    let m = 24;
    let mut prev = b.ring(m, |_| profile[0].0, profile[0].1, 0.0);
    for (k, (r, y)) in profile.into_iter().enumerate().skip(1) {
        let next = b.ring(m, |_| r, y, count(k) * 0.13);
        b.band(&prev, &next, GiftMat::Frosting);
        prev = next;
    }
    let tip = b.p(0.0, -0.5, 0.0);
    for k in 0..m {
        b.face(GiftMat::Frosting, &[prev[(k + 1) % m], tip, prev[k]]);
    }
    // the cherry and its stem
    b.sphere([0.0, -0.56, 0.0], 0.1, GiftMat::Cherry);
    b.cuboid([0.02, -0.7, 0.0], [0.012, 0.07, 0.012], GiftMat::Stem);
    // sprinkles scattered on the rolls
    let mats = [GiftMat::SprinklePink, GiftMat::SprinkleBlue, GiftMat::SprinkleYellow, GiftMat::SprinkleWhite];
    for k in 0..14 {
        let a = count(k) * 2.399;
        let (r, y) = profile[1 + (k * 3) % 7];
        let r = r + 0.01;
        b.sprinkle([r * a.cos(), y - 0.02, r * a.sin()], a, mats[k % 4]);
    }
    b.mesh()
});

/// `chestBody`: the carcass, open where the top drawer sits, the lower drawers' fronts and knobs, and its feet.
static CHEST_BODY: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    b.cuboid([0.0, 0.12, 0.0], [0.5, 0.33, 0.3], GiftMat::Wood);
    b.cuboid([0.0, -0.38, 0.0], [0.5, 0.03, 0.3], GiftMat::Wood);
    b.cuboid([-0.48, -0.28, 0.0], [0.02, 0.08, 0.3], GiftMat::Wood);
    b.cuboid([0.48, -0.28, 0.0], [0.02, 0.08, 0.3], GiftMat::Wood);
    for row in [0.0, 1.0] {
        b.cuboid([0.0, -0.02 + row * 0.24, 0.31], [0.44, 0.1, 0.012], GiftMat::Wood);
        b.cuboid([0.0, -0.02 + row * 0.24, 0.335], [0.05, 0.025, 0.015], GiftMat::Knob);
    }
    for side in [-1.0, 1.0] {
        b.cuboid([side * 0.42, 0.49, 0.0], [0.05, 0.04, 0.25], GiftMat::Wood);
    }
    b.mesh()
});

/// `chestDrawer`: its top drawer, which slides out toward the person.
static CHEST_DRAWER: LazyLock<Mesh> = LazyLock::new(|| {
    let mut b = Builder::default();
    b.cuboid([0.0, -0.28, 0.0], [0.46, 0.07, 0.28], GiftMat::Paper);
    b.cuboid([0.0, -0.28, 0.29], [0.47, 0.085, 0.012], GiftMat::Wood);
    b.cuboid([0.0, -0.28, 0.315], [0.05, 0.025, 0.015], GiftMat::Knob);
    b.mesh()
});

/// A solid's name: a gift's kind, the box she makes, its body or its lid alone, or the chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Solid {
    Gift(GiftKind),
    Box,
    BoxBody,
    BoxLid,
    Chest,
}

/// `GiftMeshes.of`, `box` and `chest`: the solid of that name.
#[must_use]
pub fn model(solid: Solid) -> &'static GiftModel {
    macro_rules! model {
        ($($part:expr),+) => {{
            static MODEL: LazyLock<GiftModel> = LazyLock::new(|| GiftModel::new(vec![$(&$part),+]));
            &MODEL
        }};
    }
    match solid {
        Solid::Gift(GiftKind::Card) => model!(CARD),
        Solid::Gift(GiftKind::Heart) => model!(HEART),
        Solid::Gift(GiftKind::Note) => model!(NOTE),
        Solid::Gift(GiftKind::Photo) => model!(PHOTO),
        Solid::Gift(GiftKind::Cupcake) => model!(CUPCAKE),
        Solid::Box => model!(BOX_BODY, BOX_LID),
        Solid::BoxBody => model!(BOX_BODY),
        Solid::BoxLid => model!(BOX_LID),
        Solid::Chest => model!(CHEST_BODY, CHEST_DRAWER),
    }
}

/// `GiftMeshes.size`: how big each sits in the room, in room units.
#[must_use]
pub fn size(kind: GiftKind) -> f32 {
    match kind {
        GiftKind::Card => 150.0,
        GiftKind::Heart => 104.0,
        GiftKind::Note => 130.0,
        GiftKind::Photo => 140.0,
        GiftKind::Cupcake => 118.0,
    }
}
