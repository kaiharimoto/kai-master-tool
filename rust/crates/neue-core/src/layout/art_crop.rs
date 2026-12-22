//! `core/layout/ArtCrop.kt`: a picture cropped into a card's art window, and a picture without its plain margins.
//!
//! Parity lane: `art-crop`.

use super::art_frame::{ArtFrame, PENDULUM};
use super::{at_least, coerce, float, max, min};

const W: f32 = 813.0;
const H: f32 = 1185.0;

/// Where the pendulum-effect box's bevel begins.
const PENDULUM_BOX: f32 = 736.0;

/// A link socket's diagonal edge: the pixels whose offsets from the frame's outer corner add up to less are the socket's.
const LINK_SOCKET: f32 = 41.0;

/// `ArtWindow`: the picture itself, inside an [`ArtFrame`]'s bevel, as fractions of the card's width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArtWindow {
    /// Its left edge.
    pub left: f32,
    /// Its top edge.
    pub top: f32,
    /// Its right edge.
    pub right: f32,
    /// Its bottom edge.
    pub bottom: f32,
    /// How far a corner's cut runs along each edge, as a fraction of the card's width; 0 for square corners.
    pub corner_leg: f32,
}

impl ArtWindow {
    /// `of(frame)`: the window inside it.
    #[must_use]
    pub fn of(frame: &ArtFrame) -> Self {
        let bx = frame.bevel;
        let by = frame.bevel * W / H;
        let bottom = if *frame == PENDULUM { PENDULUM_BOX / H } else { frame.bottom - by };
        // The cut meets the window's edge this far along it, the bevel having taken the rest on each axis.
        let corner_leg = if frame.interrupted { at_least(LINK_SOCKET / W - 2.0 * bx, 0.0) } else { 0.0 };
        Self { left: frame.left + bx, top: frame.top + by, right: frame.right - bx, bottom, corner_leg }
    }

    /// `aspect(cardWidth, cardHeight)`: width over height, in pixels, on a card drawn that large.
    #[must_use]
    pub fn aspect(&self, card_width: f32, card_height: f32) -> f32 {
        ((self.right - self.left) * card_width) / ((self.bottom - self.top) * card_height)
    }

    /// `outline(cardWidth, cardHeight)`: clockwise from the top left, four corners, or eight points where they are cut.
    #[must_use]
    pub fn outline(&self, card_width: f32, card_height: f32) -> Vec<(f32, f32)> {
        let (l, t) = (self.left * card_width, self.top * card_height);
        let (r, b) = (self.right * card_width, self.bottom * card_height);
        let leg = self.corner_leg * card_width;
        if leg <= 0.0 {
            return vec![(l, t), (r, t), (r, b), (l, b)];
        }
        vec![
            (l + leg, t),
            (r - leg, t),
            (r, t + leg),
            (r, b - leg),
            (r - leg, b),
            (l + leg, b),
            (l, b - leg),
            (l, t + leg),
        ]
    }
}

/// `CropBox`: a crop of a picture, in the picture's own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CropBox {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// How wide.
    pub width: f32,
    /// How tall.
    pub height: f32,
}

impl CropBox {
    /// `CropBox(x, y, width, height)`.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    /// `right`.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// `bottom`.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

/// `CropCorner`: a corner dragged to resize a crop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropCorner {
    /// `TOP_LEFT`.
    TopLeft,
    /// `TOP_RIGHT`.
    TopRight,
    /// `BOTTOM_RIGHT`.
    BottomRight,
    /// `BOTTOM_LEFT`.
    BottomLeft,
}

impl CropCorner {
    /// `entries`.
    pub const ENTRIES: [Self; 4] = [Self::TopLeft, Self::TopRight, Self::BottomRight, Self::BottomLeft];

    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "TOP_LEFT",
            Self::TopRight => "TOP_RIGHT",
            Self::BottomRight => "BOTTOM_RIGHT",
            Self::BottomLeft => "BOTTOM_LEFT",
        }
    }
}

/// `ViewFit`: how a picture is fitted into a view: scaled, its origin moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewFit {
    /// The scale.
    pub scale: f32,
    /// Its origin, across.
    pub dx: f32,
    /// And down.
    pub dy: f32,
}

impl ViewFit {
    /// `toView(x, y)`.
    #[must_use]
    pub fn to_view(&self, x: f32, y: f32) -> (f32, f32) {
        (self.dx + x * self.scale, self.dy + y * self.scale)
    }

    /// `toImage(x, y)`.
    #[must_use]
    pub fn to_image(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.dx) / self.scale, (y - self.dy) / self.scale)
    }
}

/// `MIN_WIDTH`: the smallest crop, in picture pixels.
pub const MIN_WIDTH: f32 = 24.0;

/// `CARD_TOLERANCE`: how far from a card's shape a picture may be and still be read as a whole card.
pub const CARD_TOLERANCE: f32 = 0.04;

/// `initial(imageWidth, imageHeight, aspect)`: the largest crop of that shape the picture holds, in its middle.
#[must_use]
pub fn initial(image: (f32, f32), aspect: f32) -> CropBox {
    let w = min(image.0, image.1 * aspect);
    let h = w / aspect;
    CropBox::new((image.0 - w) / 2.0, (image.1 - h) / 2.0, w, h)
}

/// `auto(…)`: where the art most likely is: a whole card's own art box when the content has a card's shape, else the
/// largest box inside the content.
#[must_use]
pub fn auto(
    image: (f32, f32),
    aspect: f32,
    window: Option<&ArtWindow>,
    card_aspect: f32,
    content: Option<&CropBox>,
) -> CropBox {
    let whole = content
        .filter(|it| it.width >= MIN_WIDTH && it.height >= MIN_WIDTH)
        .copied()
        .unwrap_or(CropBox::new(0.0, 0.0, image.0, image.1));
    let card = (whole.width / whole.height - card_aspect).abs() / card_aspect <= CARD_TOLERANCE;
    let region = window.filter(|_| card).map_or(whole, |of| {
        CropBox::new(
            whole.x + of.left * whole.width,
            whole.y + of.top * whole.height,
            (of.right - of.left) * whole.width,
            (of.bottom - of.top) * whole.height,
        )
    });
    let w = at_least(min(region.width, region.height * aspect), MIN_WIDTH);
    let h = w / aspect;
    let (x, y) = (region.x + (region.width - w) / 2.0, region.y + (region.height - h) / 2.0);
    moved(&CropBox::new(x, y, min(w, image.0), min(h, image.1)), (0.0, 0.0), image)
}

/// `moved(box, dx, dy, …)`: stopping at the picture's edges.
#[must_use]
pub fn moved(from: &CropBox, by: (f32, f32), image: (f32, f32)) -> CropBox {
    CropBox {
        x: coerce(from.x + by.0, 0.0, max(0.0, image.0 - from.width)),
        y: coerce(from.y + by.1, 0.0, max(0.0, image.1 - from.height)),
        ..*from
    }
}

/// `scaled(box, factor, anchorX, anchorY, …)`: grown about a point that stays where it is, as far as the edges allow.
#[must_use]
pub fn scaled(from: &CropBox, factor: f32, anchor: (f32, f32), image: (f32, f32)) -> CropBox {
    let aspect = from.width / from.height;
    let largest = initial(image, aspect).width;
    let w = coerce(from.width * factor, min(MIN_WIDTH, largest), largest);
    let k = w / from.width;
    let grown = CropBox::new(anchor.0 - (anchor.0 - from.x) * k, anchor.1 - (anchor.1 - from.y) * k, w, w / aspect);
    moved(&grown, (0.0, 0.0), image)
}

/// `resized(box, corner, px, py, …)`: a corner dragged to a point, the opposite one staying put and the shape kept.
#[must_use]
pub fn resized(from: &CropBox, corner: CropCorner, to: (f32, f32), image: (f32, f32)) -> CropBox {
    let aspect = from.width / from.height;
    let right = matches!(corner, CropCorner::TopRight | CropCorner::BottomRight);
    let down = matches!(corner, CropCorner::BottomLeft | CropCorner::BottomRight);
    // The corner that stays.
    let fx = if right { from.x } else { from.right() };
    let fy = if down { from.y } else { from.bottom() };
    let room_w = if right { image.0 - fx } else { fx };
    let room_h = if down { image.1 - fy } else { fy };
    let most = min(room_w, room_h * aspect);
    let wanted = max((to.0 - fx).abs(), (to.1 - fy).abs() * aspect);
    let w = coerce(wanted, min(MIN_WIDTH, most), most);
    let h = w / aspect;
    CropBox::new(if right { fx } else { fx - w }, if down { fy } else { fy - h }, w, h)
}

/// `fit(…)`: the picture whole in a view, centred.
#[must_use]
pub fn fit(image: (f32, f32), view: (f32, f32)) -> ViewFit {
    let scale = min(view.0 / image.0, view.1 / image.1);
    ViewFit { scale, dx: (view.0 - image.0 * scale) / 2.0, dy: (view.1 - image.1 * scale) / 2.0 }
}

/// `cornerAt(box, fit, x, y, reach)`: which of its corners, in the view, is within reach of a point.
#[must_use]
pub fn corner_at(of: &CropBox, fit: &ViewFit, at: (f32, f32), reach: f32) -> Option<CropCorner> {
    CropCorner::ENTRIES.into_iter().find(|corner| {
        let (x, y) = match corner {
            CropCorner::TopLeft => (of.x, of.y),
            CropCorner::TopRight => (of.right(), of.y),
            CropCorner::BottomRight => (of.right(), of.bottom()),
            CropCorner::BottomLeft => (of.x, of.bottom()),
        };
        let (cx, cy) = fit.to_view(x, y);
        (cx - at.0).abs() <= reach && (cy - at.1).abs() <= reach
    })
}

/// `ContentBounds.of(width, height, tolerance, step, pixel)`: a picture without the rows and columns, from each edge
/// inwards, that match that edge's colour. `pixel` is `0xAARRGGBB`; every `step`-th along a line is read.
pub fn content_bounds(
    size: (i32, i32),
    tolerance: i32,
    step: usize,
    pixel: impl Fn(i32, i32) -> u32,
) -> Option<CropBox> {
    let (width, height) = size;
    if width <= 2 || height <= 2 {
        return None;
    }
    let near = |a: u32, b: u32| {
        let ([ta, a @ ..], [tb, b @ ..]) = (a.to_be_bytes(), b.to_be_bytes());
        (ta < 16 && tb < 16) || a.iter().zip(b).all(|(x, y)| i32::from(x.abs_diff(y)) <= tolerance)
    };
    let row_plain = |y: i32, c: u32| (0..width).step_by(step).all(|x| near(pixel(x, y), c));
    let corner = pixel(0, 0);
    let low = pixel(width - 1, height - 1);
    let (mut top, mut bottom) = (0, height - 1);
    while top < height - 1 && row_plain(top, corner) {
        top += 1;
    }
    while bottom > top && row_plain(bottom, low) {
        bottom -= 1;
    }
    let column_plain = |x: i32, c: u32| (top..=bottom).step_by(step).all(|y| near(pixel(x, y), c));
    let (mut left, mut right) = (0, width - 1);
    while left < width - 1 && column_plain(left, corner) {
        left += 1;
    }
    while right > left && column_plain(right, low) {
        right -= 1;
    }
    if right - left < 2 || bottom - top < 2 {
        return None;
    }
    Some(CropBox::new(float(left), float(top), float(right - left + 1), float(bottom - top + 1)))
}
