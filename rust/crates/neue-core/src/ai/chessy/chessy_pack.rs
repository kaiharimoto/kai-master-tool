//! `core/ai/chessy/ChessyPack.kt`: Chessy's pictures as the app carries them (`composeResources/files/chessy/`): every
//! layer, face and mouth part in its own box on the sheet's 1320 × 1740 grid, and the head's sphere the turn bends them
//! round.
//!
//! Parity lane: `chessy-pack`.

use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;

/// `DIR`: where the pack's files are.
pub const DIR: &str = "files/chessy";

/// `Json { ignoreUnknownKeys = true }`.
const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `ChessyPack`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChessyPack {
        /// `w`.
        "w" => pub w: i32,
        /// `h`.
        "h" => pub h: i32,
        /// `sphere`.
        "sphere" => pub sphere: Sphere,
        /// The closed smile is drawn shorter about this x and moved by `closed_dy`.
        "closed_cx" => pub closed_cx: f32,
        /// How much shorter.
        "closedLength" => pub closed_length: f32 = 0.89,
        /// How far it is moved.
        "closedDy" => pub closed_dy: f32 = -5.0,
        /// Back to front; per-face layers draw the face shown.
        "layers" => pub layers: Vec<PackLayer>,
        /// `faces`.
        "faces" => pub faces: Map<String, PackFace>,
        /// `parts`.
        "parts" => pub parts: PackParts,
    }
}

kotlinx_class! {
    /// `Sphere`: the head's sphere.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Sphere {
        /// `cx`.
        "cx" => pub cx: f32,
        /// `cy`.
        "cy" => pub cy: f32,
        /// `rx`.
        "rx" => pub rx: f32,
        /// `ry`.
        "ry" => pub ry: f32,
    }
}

kotlinx_class! {
    /// `Pic`: a picture and where it sits on the sheet.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Pic {
        /// `x`.
        "x" => pub x: i32,
        /// `y`.
        "y" => pub y: i32,
        /// `w`.
        "w" => pub w: i32,
        /// `h`.
        "h" => pub h: i32,
        /// `file`.
        "file" => pub file: String,
    }
}

kotlinx_class! {
    /// `PackLayer`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PackLayer {
        /// `id`.
        "id" => pub id: String,
        /// How far in front of the head's surface it sits: its share of the turn.
        "z" => pub z: f32,
        /// "rigid": moves as one piece with its anchor; "field": bends with the head.
        "rig" => pub rig: String,
        /// `anchor`.
        "anchor" => pub anchor: Option<Vec<f32>> = None,
        /// `order`.
        "order" => pub order: f32,
        /// `perface`.
        "perface" => pub perface: bool = false,
        /// `pic`.
        "pic" => pub pic: Option<Pic> = None,
        /// The same picture with its edge against the swinging layers filled: shown while they swing.
        "rim" => pub rim: Option<Pic> = None,
    }
}

kotlinx_class! {
    /// `PackFace`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PackFace {
        /// `kao`.
        "kao" => pub kao: String = String::new(),
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `features`.
        "features" => pub features: Option<Pic> = None,
        /// `brows`.
        "brows" => pub brows: Option<Pic> = None,
        /// `tongue`.
        "tongue" => pub tongue: Option<Pic> = None,
        /// Where the tongue hangs from, on the Tongue face.
        "tongue_root" => pub tongue_root: Option<Vec<f32>> = None,
    }
}

kotlinx_class! {
    /// `PackParts`: the live parts over a face: the blink, the mouths that talk.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PackParts {
        /// `blink`.
        "blink" => pub blink: Pic,
        /// `closed`.
        "closed" => pub closed: Pic,
        /// The closed smile's line, drawn shorter about the pack's `closed_cx`.
        "cline" => pub cline: Pic,
        /// `talk`.
        "talk" => pub talk: Vec<Pic>,
        /// `closedBy`.
        "closedBy" => pub closed_by: Map<String, Pic>,
        /// `openBy`.
        "openBy" => pub open_by: Map<String, Pic>,
        /// `blinkBy`.
        "blinkBy" => pub blink_by: Map<String, Pic>,
    }
}

kotlinx_class! {
    /// `HalfLid`: one eye's half-lid: `skin` is the closed lid with its lash painted out, `lash` the open eye's upper lash;
    /// `top` is where the lash's lower edge sits open and `bottom` where it comes to rest shut, each a y on the sheet every
    /// `dx` columns from `x0`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct HalfLid {
        /// `skin`.
        "skin" => pub skin: Pic,
        /// `lash`.
        "lash" => pub lash: Pic,
        /// `x0`.
        "x0" => pub x0: i32,
        /// `dx`.
        "dx" => pub dx: i32,
        /// `top`.
        "top" => pub top: Vec<f32>,
        /// `bottom`.
        "bottom" => pub bottom: Vec<f32>,
        /// The eye's pupil, so the lid pushes it down rather than covering it; none, and the lid covers it.
        "pupil" => pub pupil: Option<PupilSlide> = None,
    }
}

kotlinx_class! {
    /// `PupilSlide`: a pupil that slides down under a lid instead of being lost under it: `pic` is the pupil, `bed` the iris
    /// with the pupil painted out, `cx` its middle column, `top` and `bottom` its edges, and `floor` the lowest its bottom
    /// may come.
    #[derive(Debug, Clone, PartialEq)]
    pub struct PupilSlide {
        /// `pic`.
        "pic" => pub pic: Pic,
        /// `bed`.
        "bed" => pub bed: Pic,
        /// `cx`.
        "cx" => pub cx: f32,
        /// `top`.
        "top" => pub top: f32,
        /// `bottom`.
        "bottom" => pub bottom: f32,
        /// `floor`.
        "floor" => pub floor: f32,
    }
}

kotlinx_class! {
    /// `Sides`: a part on each side of her face: left, right.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Sides {
        /// `l`.
        "l" => pub l: Pic,
        /// `r`.
        "r" => pub r: Pic,
    }
}

kotlinx_class! {
    /// `ChessyParts`: the pieces her moods are built from (`moods.json`).
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChessyParts {
        /// `eyes`.
        "eyes" => pub eyes: Map<String, Sides>,
        /// `mouths`.
        "mouths" => pub mouths: Map<String, Pic>,
        /// `lids`.
        "lids" => pub lids: Map<String, Sides>,
        /// `brows`.
        "brows" => pub brows: Map<String, Sides>,
        /// Her frown: a small smile turned over, without the closed smile's fangs.
        "frown" => pub frown: Option<Pic> = None,
        /// Her half-lids, by open eye and side. A pack without them blinks by swapping the lid in.
        "halfLids" => pub half_lids: Map<String, Map<String, HalfLid>> = Map(Vec::new()),
    }
}

/// Every file, once, in the order they are first named.
fn files<'a>(pics: impl Iterator<Item = &'a Pic>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for pic in pics {
        if !out.contains(&pic.file.as_str()) {
            out.push(&pic.file);
        }
    }
    out
}

fn values<K, V>(map: &Map<K, V>) -> impl Iterator<Item = &V> {
    map.0.iter().map(|(_, v)| v)
}

/// `map[key]`.
fn at<'a, V>(map: &'a Map<String, V>, key: &str) -> Option<&'a V> {
    map.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

impl ChessyPack {
    /// `read`.
    ///
    /// # Errors
    ///
    /// The text is no pack, where Kotlin throws.
    pub fn read(text: &str) -> Result<Self, Failure> {
        kotlinx::decode(text, &JSON)
    }

    /// `layer`.
    #[must_use]
    pub fn layer(&self, id: &str) -> Option<&PackLayer> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// `faces[id]`.
    #[must_use]
    pub fn face(&self, id: &str) -> Option<&PackFace> {
        at(&self.faces, id)
    }

    /// `files`: every picture file the pack names.
    #[must_use]
    pub fn files(&self) -> Vec<&str> {
        let p = &self.parts;
        files(
            self.layers
                .iter()
                .flat_map(|l| [&l.pic, &l.rim])
                .chain(values(&self.faces).flat_map(|f| [&f.features, &f.brows, &f.tongue]))
                .flatten()
                .chain([&p.blink, &p.closed, &p.cline])
                .chain(&p.talk)
                .chain(values(&p.closed_by))
                .chain(values(&p.open_by))
                .chain(values(&p.blink_by)),
        )
    }
}

impl ChessyParts {
    /// `read`.
    ///
    /// # Errors
    ///
    /// The text holds no parts, where Kotlin throws.
    pub fn read(text: &str) -> Result<Self, Failure> {
        kotlinx::decode(text, &JSON)
    }

    /// `files`: every picture file the parts name.
    #[must_use]
    pub fn files(&self) -> Vec<&str> {
        let sides = values(&self.eyes).chain(values(&self.lids)).chain(values(&self.brows));
        let lids = values(&self.half_lids).flat_map(values);
        files(sides.flat_map(|s| [&s.l, &s.r]).chain(values(&self.mouths)).chain(&self.frown).chain(
            lids.flat_map(|h| [&h.skin, &h.lash].into_iter().chain(h.pupil.iter().flat_map(|p| [&p.pic, &p.bed]))),
        ))
    }

    /// `halfLid`: the half-lid for an eye of `kind` on `side` (`l`, `r`), if the pack has one.
    #[must_use]
    pub fn half_lid(&self, kind: &str, side: &str) -> Option<&HalfLid> {
        at(at(&self.half_lids, kind)?, side)
    }
}
