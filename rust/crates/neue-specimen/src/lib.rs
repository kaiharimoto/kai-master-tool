//! The specimen: Kotlin's picture of Neue UI's type and looks, and the comparison that holds a Rust render to it.
//!
//! "Same pixels, same law" is one of the rewrite's rules (`docs/perf/RUST-PLAN.md` §1), and the Kotlin app is the
//! reference for it. `tools/shoot.sh --specimen=r0` draws the reference with the app's own theme and kit: eight lines
//! of Instrument Sans and four swatches, in the three looks, each standard and at High contrast, at density 1 and 2.
//! Twelve pictures, each with a sidecar of what Kotlin measured, kept in `fixtures/ui/specimen/`. A candidate draws
//! from a [`brief`]: the sidecar's description of the page, without what Kotlin measured or drew.
//!
//! A candidate is a folder with the same twelve names. [`compare::compare`] answers in four steps, each of which a
//! picture has to get through before the next means anything:
//!
//! 1. **Presence.** Every picture and sidecar is there, reads, and is the reference's size. Nothing is skipped: a
//!    missing picture is a failure of that picture, never one comparison fewer.
//! 2. **Tokens.** The page's colour and every swatch equal the reference's exactly. No text is involved, so there is
//!    no renderer to blame.
//! 3. **Layout.** Each line's ink is where the reference's is to within [`INK_EDGE_PX`], read from the pixels, and
//!    what the candidate's own layout measured (width, baseline) is within half a dp of what Kotlin's did. Nothing
//!    but the page is outside the lines and the swatches.
//! 4. **Raster.** Inside the lines' bands, the largest difference of any pixel gives a [`compare::Class`], and the
//!    counts over [`LEVELS`] say how many pixels are near it.
//!
//! Beside them it says how much ink each line holds against the reference's ([`MASS_SUSPECT`]): the family's two
//! cuts differ by about a quarter, so this is how a wrong weight reads in the pixels. It is a diagnosis and decides
//! nothing, because a renderer's own text gamma moves it too.
//!
//! The tolerances are stated here, as constants, and were fixed before any toolkit was tried (`docs/rust/R0.md`).
//! Kotlin against Kotlin is exact: five separate runs of the studio wrote the same bytes.
//!
//! A comparison that cannot fail proves nothing, so [`control::run`] makes candidates that are wrong on purpose
//! (three of them drawn wrong by the studio itself: the other cut, another face, a token one step off) and says
//! whether each was noticed. `cargo xtask specimen` runs them before it compares anything.

pub mod brief;
pub mod compare;
pub mod control;
pub mod page;
pub mod picture;
pub mod reference;

/// The format this crate reads. The studio writes the same number in the manifest and in every sidecar.
pub const FORMAT: u32 = 1;

/// The specimen this crate reads.
pub const SPECIMEN: &str = "r0";

/// The manifest's file name inside a reference folder.
pub const MANIFEST: &str = "manifest.json";

/// The page's size in dp. A picture is this times its density.
pub const CANVAS_DP: (u32, u32) = (640, 360);

/// A line's band is its box and this much above and below, in dp. Reading the reference refuses ink outside a band.
pub const BAND_MARGIN_DP: u32 = 2;

/// A pixel is ink, for a line's ink box, when it is further than this from the page's colour. An eighth of the
/// range: faint antialiasing at a glyph's edge does not move the box.
pub const INK_LEVEL: u8 = 32;

/// How far an edge of a line's ink box may be from the reference's, in pixels. Half a dp of movement can carry a
/// glyph's edge across one pixel boundary at either density.
pub const INK_EDGE_PX: i64 = 1;

/// How far a line's measured width may be from the reference's, in dp. Kerning, ligatures and tracking each move a
/// line by more; a shaper that rounds advances to whole pixels moves it by several.
pub const WIDTH_DP: f64 = 0.5;

/// How far a line's baseline may be from the reference's, in dp.
pub const BASELINE_DP: f64 = 0.5;

/// The levels a raster's differences are counted over: any, 8, an eighth of the range, a quarter, a half.
pub const LEVELS: [u8; 5] = [0, 8, 32, 64, 128];

/// How far a line's ink mass may be from the reference's before it reads as the family's other cut. Set in the
/// other cut, every line of the specimen holds between 0.76 and 0.78 or between 1.26 and 1.32 times the ink (the
/// studio's own wrong picture, `controls/weights`), so half the smaller step is the line between the two.
pub const MASS_SUSPECT: f64 = 0.12;

/// R3's bound on a render's text raster, `--require bounded` (`docs/rust/R3.md`): over every picture's lines together,
/// at most this share of the ink differs at all. Set on 15 December 2026 from the skia trial, before the kit drew
/// anything: at Compose's own settings 8.9 % of the ink differs (`fixtures/ui/bound/compose-settings`), and at a text
/// contrast of 0.3 or 0.7, the nearest wrong settings measured, 27.6 to 27.9 % (`fixtures/ui/bound/contrast-0.3`).
pub const BOUND_ANY: f64 = 0.12;

/// R3's bound on the share of the ink more than 64 levels off: 0.98 % at Compose's settings. It is loose on purpose;
/// the share differing at all and the mean are what part right settings from wrong ones.
pub const BOUND_OVER_64: f64 = 0.015;

/// R3's bound on the mean difference over the ink, in levels: 3.09 at Compose's settings, 4.44 at a contrast of 0.3.
pub const BOUND_MEAN: f64 = 3.6;
