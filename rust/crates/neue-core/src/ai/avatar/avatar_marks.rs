//! `core/ai/avatar/AvatarMarks.kt`: the manga marks round the head, as paths rather than type, and where everything round
//! the head sits, in reference pixels.
//!
//! Parity lane: `avatar-faces`.

use std::sync::LazyLock;

use super::avatar_geometry::{RING_DEPTH, RING_TILT, RING_X, RING_Y};
use crate::kotlin::float_to_string as flo;
use crate::kotlin::floats::{PI, cos, of, sin};

/// `MarkInk`: which of the avatar's two mark colours a mark takes: the eyes' yellow, or the light purple.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MarkInk {
    Eye,
    Light,
}

/// `MarkPart`: one piece of a mark: an SVG path in the mark's own units, filled, or stroked `stroke` reference pixels
/// wide (a width that does not grow with the mark's scale).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct MarkPart {
    pub d: String,
    pub stroke: f32,
}

/// `MarkShape`: the manga marks and the little shapes round the head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MarkShape {
    Dot,
    ThinkDot,
    Star,
    Heart,
    Drop,
    Blush,
    Anger,
    Bubble,
    Exclaim,
    Question,
    Note,
    Zed,
}

impl MarkShape {
    /// `entries`.
    pub const ENTRIES: [Self; 12] = [
        Self::Dot,
        Self::ThinkDot,
        Self::Star,
        Self::Heart,
        Self::Drop,
        Self::Blush,
        Self::Anger,
        Self::Bubble,
        Self::Exclaim,
        Self::Question,
        Self::Note,
        Self::Zed,
    ];

    /// `ink`.
    #[must_use]
    pub fn ink(self) -> MarkInk {
        match self {
            Self::Dot | Self::Star | Self::Exclaim | Self::Question | Self::Note => MarkInk::Eye,
            _ => MarkInk::Light,
        }
    }

    /// `parts`.
    #[must_use]
    pub fn parts(self) -> Vec<MarkPart> {
        let part = |d: &str, stroke: f32| MarkPart { d: d.to_string(), stroke };
        match self {
            Self::Dot | Self::ThinkDot => vec![part(&circle(0.0, 0.0, 1.0), 0.0)],
            Self::Star => vec![part("M0,-1Q0,0 1,0Q0,0 0,1Q0,0 -1,0Q0,0 0,-1Z", 0.0)],
            Self::Heart => vec![part(
                "M0,.9C-.2,.7 -1,.25 -1,-.25C-1,-.8 -.35,-1 0,-.55C.35,-1 1,-.8 1,-.25C1,.25 .2,.7 0,.9Z",
                0.0,
            )],
            Self::Drop => vec![part("M0,-1.6C.6,-.6 1,0 1,.5A1,1 0 1,1 -1,.5C-1,0 -.6,-.6 0,-1.6Z", 0.0)],
            Self::Blush => vec![part("M-6,10L6,-10M9,10L21,-10M24,10L36,-10", 6.0)],
            Self::Anger => {
                vec![part("M-12,-4Q-4,-4 -4,-12M4,-12Q4,-4 12,-4M12,4Q4,4 4,12M-4,12Q-4,4 -12,4", 14.0)]
            }
            Self::Bubble => vec![part(&circle(0.0, 0.0, 1.0), 4.5)],
            Self::Exclaim => vec![part("M-10,-76L10,-76L7,-24L-7,-24Z", 0.0), part(&circle(0.0, -9.0, 9.0), 0.0)],
            Self::Question => vec![
                part("M-19,-52C-19,-74 19,-76 19,-52C19,-37 0,-37 0,-21", 15.0),
                part(&circle(0.0, -8.0, 8.5), 0.0),
            ],
            Self::Note => {
                vec![part(&ellipse(-9.0, -9.0, 11.0, 8.5), 0.0), part("M1.5,-9L1.5,-52C8,-46 19,-42 16,-27", 6.0)]
            }
            Self::Zed => {
                vec![part("M.03,-.55L.5,-.55L.5,-.45L.17,-.1L.51,-.1L.51,0L.02,0L.02,-.1L.35,-.45L.03,-.45Z", 0.0)]
            }
        }
    }
}

/// A circle as a path.
fn circle(cx: f32, cy: f32, r: f32) -> String {
    ellipse(cx, cy, r, r)
}

/// An axis-aligned ellipse as a path.
fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    let (left, right, cy, rx, ry) = (flo(cx - rx), flo(cx + rx), flo(cy), flo(rx), flo(ry));
    format!("M{left},{cy}A{rx},{ry} 0 1,0 {right},{cy}A{rx},{ry} 0 1,0 {left},{cy}Z")
}

/// `AvatarLayout.View`: a square view of the reference: its left, top and side.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// `AvatarLayout.full`: the whole avatar with room for its marks.
pub const FULL: View = View { x: 36.0, y: -60.0, size: 470.0 };

/// `AvatarLayout.glyph`: the head alone, tight, for the glyph below 40 dp.
pub const GLYPH: View = View { x: 93.0, y: 0.0, size: 346.0 };

/// The comet's orbit: an ellipse turned [`COMET_ROT`] degrees, once round in [`COMET_PERIOD`] seconds.
pub const COMET_X: f32 = 262.0;
/// The orbit's middle, down.
pub const COMET_Y: f32 = 190.0;
/// The orbit's half width.
pub const COMET_RX: f32 = 200.0;
/// The orbit's half height.
pub const COMET_RY: f32 = 52.0;
/// The orbit's turn, in degrees.
pub const COMET_ROT: f32 = -16.0;
/// Seconds once round.
pub const COMET_PERIOD: f32 = 1.5;

/// `AvatarLayout.sparks`: six sparkles round the head: x, y, radius, phase.
#[must_use]
pub fn sparks() -> &'static [[f32; 4]; 6] {
    static SPARKS: LazyLock<[[f32; 4]; 6]> = LazyLock::new(|| ring([262.0, 212.0, 178.0, 186.0, 15.0, 6.0]));
    &SPARKS
}

/// Six sparkles on an ellipse: its middle and half width, its middle and half height, the least size and the step.
pub(crate) fn ring([cx, rx, cy, ry, least, step]: [f32; 6]) -> [[f32; 4]; 6] {
    let at: [(f32, f32); 6] = [(-150.0, 0.9), (-105.0, 1.0), (-40.0, 0.85), (15.0, 0.95), (150.0, 0.8), (200.0, 0.9)];
    let mut out = [[0.0; 4]; 6];
    for (i, (spark, (deg, k))) in out.iter_mut().zip(at).enumerate() {
        let a = deg * PI / 180.0;
        *spark = [cx + rx * k * cos(a), cy + ry * k * sin(a), least + step * of(i % 3), of(i) / 6.0];
    }
    out
}

/// `AvatarLayout.dots`: the thinking dots.
pub const DOTS: [(f32, f32); 3] = [(140.0, 72.0), (170.0, 62.0), (200.0, 52.0)];
/// Where `!`, `?` and the anger mark stand, across.
pub const MARK_X: f32 = 330.0;
/// Where they stand, down.
pub const MARK_Y: f32 = 46.0;
/// Where the note starts, across.
pub const NOTE_X: f32 = 172.0;
/// Where it starts, down.
pub const NOTE_Y: f32 = 62.0;
/// Where the sweat drop starts, across.
pub const SWEAT_X: f32 = 112.0;
/// Where it starts, down.
pub const SWEAT_Y: f32 = 120.0;
/// The blush under the left eye.
pub const BLUSH_L: (f32, f32) = (118.0, 252.0);
/// The blush under the right eye.
pub const BLUSH_R: (f32, f32) = (314.0, 258.0);
/// Where the wink's star leaves from, across.
pub const STAR_FROM_X: f32 = 300.0;
/// Where it leaves from, down.
pub const STAR_FROM_Y: f32 = 168.0;
/// Where it flies to, across.
pub const STAR_TO_X: f32 = 362.0;
/// Where it flies to, down.
pub const STAR_TO_Y: f32 = 108.0;
/// `AvatarLayout.hearts`: where the hearts rise from.
pub const HEARTS: [(f32, f32); 2] = [(342.0, 80.0), (168.0, 86.0)];

/// `AvatarLayout.mouth`: the middle of the mask ring's flat bottom, where the sleep bubble grows from.
#[must_use]
pub fn mouth() -> (f32, f32) {
    let t = RING_TILT * PI / 180.0;
    (RING_X - sin(t) * RING_DEPTH, RING_Y + cos(t) * RING_DEPTH)
}
