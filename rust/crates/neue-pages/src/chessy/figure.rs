//! Chessy as one frame shows her (`drawChessy`): back to front, her face's parts over the Grin her face layer wears, and
//! Ai's body language and marks on her.

use std::f32::consts::PI;

use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::chessy::{FANGS, GRIN, TONGUE, face_of_mood};
use neue_core::ai::chessy::chessy_amie;
use neue_core::ai::chessy::chessy_lids;
use neue_core::ai::chessy::chessy_mood::{ChessyEye, ChessyLips, ChessyMarks, ChessyMood};
use neue_core::ai::chessy::chessy_mood_blend::ChessyMoodBlend;
use neue_core::ai::chessy::chessy_pack::{HalfLid, Pic, Sides};
use neue_core::ai::chessy::chessy_rig::{ChessyFrame, ChessyMouth, ChessyRig, Moment};
use neue_core::ai::chessy::chessy_warp::{self, LayerPose};
use neue_core::kotlinx::Map;
use skia_safe::{Canvas, Point};

use super::ink;
use super::mesh::{self, LID_ROWS};
use super::pictures::Assets;

const DEG: f32 = PI / 180.0;

/// How she stands in one frame.
pub struct Figure<'a> {
    /// Her rig's frame.
    pub frame: &'a ChessyFrame,
    /// The mood she wears.
    pub mood: ChessyMood,
    /// Ai's body language on her, and her marks; none, and she stands still.
    pub body: Option<&'a ChessyMarks>,
    /// Her way from one mood to the next; none, and she wears `mood` whole.
    pub blend: Option<&'a ChessyMoodBlend>,
    /// Her head alone, for a small place.
    pub head: bool,
    /// Where the light on her marks stands.
    pub light: (f32, f32),
}

fn at<'m, V>(map: &'m Map<String, V>, key: &str) -> Option<&'m V> {
    map.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// The canvas she is drawn on, and what every one of her pictures is bent by.
struct Drawing<'a> {
    canvas: &'a Canvas,
    all: &'a Assets,
    f: &'a ChessyFrame,
    /// Pixels a sheet pixel, and where the sheet's corner is.
    fit: [f32; 3],
    cell: f32,
    neck: (f32, f32),
    /// The whole face her face layer wears.
    face: &'static str,
    /// The mood she is in and the one she is leaving, and how much of each is seen.
    to: ChessyMood,
    from: ChessyMood,
    seen: (f32, f32),
    /// Her brows' tilt and lifts, her ears, and how open her eyes are.
    stands: [f32; 6],
}

impl Drawing<'_> {
    /// Where a point of the sheet lands on the canvas, bent by `pose`, and its light.
    fn lands(&self, pose: &LayerPose, p: (f32, f32)) -> (Point, f32) {
        let sphere = &self.all.pack.sphere;
        let [s, ox, oy] = self.fit;
        let (x, y) = chessy_warp::place(p, pose, self.f, sphere, self.neck);
        (Point::new(ox + x * s, oy + y * s), chessy_warp::shade(p.0, p.1, self.f, sphere))
    }

    fn pic(&self, p: Option<&Pic>, layer: &str, alpha: f32, tune: impl FnOnce(&mut LayerPose)) {
        let Some(p) = p.filter(|_| alpha > 0.0) else { return };
        let Some(sized) = self.all.sized(p, self.fit[0]) else { return };
        let face = if layer == "tongue" { TONGUE } else { self.face };
        let Ok(mut pose) = chessy_warp::pose(&self.all.pack, layer, Some(p), self.f, face) else { return };
        let ears = self.stands[3];
        match layer {
            "ear-l" => pose.rot -= ears * DEG,
            "ear-r" => pose.rot += ears * DEG,
            _ => {}
        }
        tune(&mut pose);
        self.all.mesh(p, self.cell).draw(self.canvas, &sized, alpha, |q| self.lands(&pose, q));
    }

    fn feature(&self, p: Option<&Pic>, alpha: f32) {
        self.pic(p, "features", alpha, |_| {});
    }

    /// The closed mouth's line, sized and moved to her smile.
    fn smile(&self, alpha: f32) {
        let pack = &self.all.pack;
        self.pic(Some(&pack.parts.cline), "features", alpha, |pose| {
            (pose.size_x, pose.size_k, pose.size_dy) = (pack.closed_cx, pack.closed_length, pack.closed_dy);
        });
    }

    fn side(sides: Option<&Sides>, left: bool) -> Option<&Pic> {
        sides.map(|s| if left { &s.l } else { &s.r })
    }

    fn eye(&self, e: ChessyEye, left: bool, alpha: f32) {
        let Some(parts) = &self.all.parts else { return };
        let sides = match e {
            ChessyEye::Sly => return,
            ChessyEye::Wide => at(&parts.eyes, FANGS),
            ChessyEye::Shut => at(&parts.eyes, TONGUE),
            ChessyEye::Closed => at(&parts.lids, GRIN),
        };
        self.feature(Self::side(sides, left), alpha);
    }

    /// A half-lid's picture bent as the eyes are: its skin kept above the cut where `crop`, else its lash moved down.
    fn half_lid(&self, h: &HalfLid, p: &Pic, open: f32, crop: bool) {
        let Some(sized) = self.all.sized(p, self.fit[0]) else { return };
        let Ok(pose) = chessy_warp::pose(&self.all.pack, "features", Some(p), self.f, self.face) else { return };
        let (top, low) = (p.y as f32, (p.y + p.h) as f32);
        let row = |x: f32, j: f32| {
            if crop {
                let to = chessy_lids::cut(h, x, open).clamp(top, low);
                let y = top + (to - top) * j / LID_ROWS as f32;
                (y, y)
            } else {
                let y = top + (low - top) * j / LID_ROWS as f32;
                (y, y + chessy_lids::drop(h, x, open))
            }
        };
        mesh::lid(self.canvas, &sized, (p, self.cell), row, |q| self.lands(&pose, q));
    }

    /// One eye's lid, as far down as its mood and the blink have it.
    fn lid(&self, e: ChessyEye, left: bool) {
        let blinks = self.to.blinks();
        // How open this eye is: its mood's opening (a squint, a sleepy lid) times the blink's.
        let open = self.stands[if left { 4 } else { 5 }] * if blinks { self.f.blink_open } else { 1.0 };
        let kind = match e {
            ChessyEye::Sly => Some("sly"),
            ChessyEye::Wide => Some("wide"),
            ChessyEye::Shut | ChessyEye::Closed => None,
        };
        let parts = self.all.parts.as_ref();
        let half = kind.zip(parts).and_then(|(kind, p)| p.half_lid(kind, if left { "l" } else { "r" }));
        let shut = Self::side(parts.and_then(|p| at(&p.lids, self.to.lid_of(e))), left);
        let Some(h) = half else {
            // No half-lid for it: the lid itself, swapped in as the blink closes.
            if self.f.blink && blinks {
                self.feature(shut, ((1.0 - self.f.blink_open) * 2.0).clamp(0.0, 1.0));
            }
            return;
        };
        // The lid's skin down to the cut, the lash on it; near shut, the whole lid over them. A lid that reaches the pupil
        // pushes it down and never covers it: the iris without it over its old place, the pupil lower.
        if chessy_lids::drawn(open) {
            let push = chessy_lids::push(h, open);
            if let Some(pupil) = h.pupil.as_ref().filter(|_| push > 0.3) {
                self.feature(Some(&pupil.bed), 1.0);
                self.pic(Some(&pupil.pic), "features", 1.0, |pose| pose.size_dy = push);
            }
            self.half_lid(h, &h.skin, open, true);
            self.half_lid(h, &h.lash, open, false);
        }
        self.feature(shut, chessy_lids::lid_fade(open));
    }

    fn lips(&self, m: &ChessyMood, alpha: f32) {
        let Some(parts) = &self.all.parts else { return };
        let closed = at(&self.all.pack.parts.closed_by, GRIN);
        match m.lips {
            ChessyLips::Grin => {}
            ChessyLips::Fangs => self.feature(at(&parts.mouths, FANGS), alpha),
            ChessyLips::Tongue => self.feature(at(&parts.mouths, TONGUE), alpha),
            ChessyLips::Smile => {
                self.feature(closed, alpha);
                self.smile(alpha);
            }
            ChessyLips::Frown => {
                self.feature(closed, alpha);
                self.feature(parts.frown.as_ref(), alpha);
            }
        }
    }

    /// Both brows of a mood, each turned about its outer end: the anger's inner ends down, the worry's up.
    fn brows(&self, m: &ChessyMood, alpha: f32) {
        let Some(sides) = self.all.parts.as_ref().and_then(|p| at(&p.brows, m.brows)) else { return };
        let [tilt, lift_l, lift_r, ..] = self.stands;
        for (b, way, lift) in [(&sides.l, 1.0, lift_l), (&sides.r, -1.0, lift_r)] {
            self.pic(Some(b), "brows", alpha, |pose| {
                pose.rot = way * tilt * DEG;
                pose.rcx = if way > 0.0 { b.x as f32 } else { (b.x + b.w) as f32 };
                pose.rcy = b.y as f32 + b.h as f32 / 2.0;
                pose.size_dy = lift;
            });
        }
    }

    fn tongue(&self, m: &ChessyMood, alpha: f32) {
        if m.lips == ChessyLips::Tongue {
            self.pic(self.all.pack.face(TONGUE).and_then(|f| f.tongue.as_ref()), "tongue", alpha, |_| {});
        }
    }

    /// Her eyes, then her mouth, so a mouth always wins where the two meet, and the lids last. While a mood fades, the old
    /// one's parts are under the new one's: one of the two is always whole.
    fn features(&self) {
        let (own, old) = self.seen;
        let parts = &self.all.pack.parts;
        for (m, alpha) in [(&self.from, old), (&self.to, own)] {
            self.eye(m.eye_l, true, alpha);
            self.eye(m.eye_r, false, alpha);
        }
        let closed = at(&parts.closed_by, GRIN);
        match self.f.mouth {
            ChessyMouth::Open => {
                self.feature(closed, 1.0);
                self.feature(at(&parts.open_by, GRIN), 1.0);
            }
            ChessyMouth::Closed => {
                self.feature(closed, 1.0);
                self.smile(1.0);
            }
            ChessyMouth::Own => {
                self.lips(&self.from, old);
                self.lips(&self.to, own);
            }
        }
        self.lid(self.to.eye_l, true);
        self.lid(self.to.eye_r, false);
    }

    /// The same with her mood parts missing: the whole sheet face nearest her mood.
    fn whole_features(&self) {
        let parts = &self.all.pack.parts;
        match self.f.mouth {
            ChessyMouth::Open => {
                self.feature(at(&parts.closed_by, self.face), 1.0);
                self.feature(at(&parts.open_by, self.face).or(parts.talk.first()), 1.0);
            }
            ChessyMouth::Closed => {
                self.feature(Some(at(&parts.closed_by, self.face).unwrap_or(&parts.closed)), 1.0);
                self.smile(1.0);
            }
            ChessyMouth::Own => {}
        }
        if self.f.blink && self.face != TONGUE {
            let shut = at(&parts.blink_by, self.face).unwrap_or(&parts.blink);
            self.feature(Some(shut), ((1.0 - self.f.blink_open) * 2.0).clamp(0.0, 1.0));
        }
    }

    fn layers(&self) {
        let pack = &self.all.pack;
        let Some(own) = pack.face(self.face).or(pack.faces.0.first().map(|(_, f)| f)) else { return };
        let (seen, old) = self.seen;
        for l in &pack.layers {
            if !l.perface {
                self.pic(l.pic.as_ref(), &l.id, 1.0, |_| {});
                self.pic(l.rim.as_ref(), &l.id, self.f.rim_mix, |_| {});
                continue;
            }
            match (l.id.as_str(), self.all.parts.is_some()) {
                ("features", true) => {
                    self.feature(own.features.as_ref(), 1.0);
                    self.features();
                }
                ("features", false) => {
                    self.feature(own.features.as_ref(), 1.0);
                    self.whole_features();
                }
                ("tongue", _) if self.f.mouth != ChessyMouth::Own => {}
                ("tongue", true) => {
                    self.tongue(&self.from, old);
                    self.tongue(&self.to, seen);
                }
                ("tongue", false) if self.face == TONGUE => {
                    self.pic(own.tongue.as_ref(), "tongue", 1.0, |_| {});
                }
                // Brows from another face fade as the parts do; the same face's brows simply travel.
                ("brows", true) if old <= 0.0 || self.from.brows == self.to.brows => self.brows(&self.to, 1.0),
                ("brows", true) => {
                    self.brows(&self.from, old);
                    self.brows(&self.to, seen);
                }
                ("brows", false) => self.pic(own.brows.as_ref(), "brows", 1.0, |_| {}),
                _ => {}
            }
        }
    }
}

/// Her holding still in a mood (`ChessyAvatar(still = true)`), her light standing: in a square of `side` pixels at the canvas'
/// corner, her `head` alone where it is small.
pub fn still(canvas: &Canvas, side: f32, all: &Assets, worn: Expression, head: bool) {
    let (mut body, mut blend) = (ChessyMarks::new(true), ChessyMoodBlend::new(true));
    body.show(worn);
    body.step(0.016);
    blend.show(worn);
    let mut rig = ChessyRig::new(1, true, 1.0);
    let [body_x, body_y, ..] = body.body();
    rig.step(16.0, &Moment { body_x, body_y, ..Moment::default() }, None);
    let mood = *blend.to();
    let figure = Figure { frame: rig.frame(), mood, body: Some(&body), blend: Some(&blend), head, light: (-0.4, -0.6) };
    draw(canvas, (side, side), all, &figure);
}

/// `drawChessy`: her in a box `w` × `h` pixels at the canvas' corner.
pub fn draw(canvas: &Canvas, (w, h): (f32, f32), all: &Assets, figure: &Figure<'_>) {
    let fit = chessy_amie::fit(w, h, figure.head);
    let [s, ox, oy] = fit;
    if s <= 0.0 {
        return;
    }
    let sphere = &all.pack.sphere;
    let neck = (sphere.cx, sphere.cy + sphere.ry * 0.95);
    let own = figure.mood;
    let [to, from] = figure.blend.map_or([own; 2], |b| [*b.to(), *b.from()]);
    let seen = figure.blend.map_or((1.0, 0.0), |b| (b.to_alpha(), if from == to { 0.0 } else { b.from_alpha() }));
    let still = [own.brow_tilt, own.brow_lift_l, own.brow_lift_r, own.ears, own.open_l, own.open_r];
    let drawing = Drawing {
        canvas,
        all,
        f: figure.frame,
        fit,
        cell: mesh::cell_for(s),
        neck,
        // Without her mood parts she shows the nearest whole sheet face.
        face: if all.parts.is_none() { face_of_mood(&own) } else { GRIN },
        to,
        from,
        seen,
        stands: figure.blend.map_or(still, ChessyMoodBlend::stands),
    };
    let Some(body) = figure.body else { return drawing.layers() };
    // Ai's body language on her: a hop, a lean about her neck, a squash; and her marks, riding her head.
    let [bx, by, rot, sx, sy] = body.body();
    let about = Point::new(ox + neck.0 * s, oy + neck.1 * s);
    let saved = canvas.save();
    canvas.translate((bx * s, by * s));
    canvas.rotate(rot, Some(about));
    canvas.translate(about);
    canvas.scale((sx, sy));
    canvas.translate(-about);
    drawing.layers();
    ink::marks(canvas, body.fx().marks(), fit, figure.light);
    canvas.restore_to_count(saved);
    ink::marks(canvas, body.top().marks(), fit, figure.light);
}

/// Her marks with no one under them, placed as in a box `w` × `h` pixels: for a picture of them alone.
pub fn marks_alone(canvas: &Canvas, (w, h): (f32, f32), body: &ChessyMarks, light: (f32, f32)) {
    let fit = chessy_amie::fit(w, h, false);
    ink::marks(canvas, body.fx().marks(), fit, light);
    ink::marks(canvas, body.top().marks(), fit, light);
}
