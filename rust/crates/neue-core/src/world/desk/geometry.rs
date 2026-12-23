//! `core/world/desk/Geometry.kt`: points, sizes and rectangles on the World's desktop, in dp, and the window's place as
//! `desk.json` keeps it, a fraction of the desktop.
//!
//! Kotlin's `coerceIn` throws when its least is above its most, which a rounding alone can bring about where a window is
//! as wide as what holds it; the port returns [`Thrown`] there.
//!
//! Parity lanes: `world-geometry`, `world-desk`.

use crate::duel::Thrown;
use crate::kotlin::hypot::hypot;
use crate::kotlinx_class;

/// `IllegalArgumentException`: `coerceIn` with its least above its most.
pub(crate) const RANGE: Thrown = Thrown { what: "a range whose least is above its most" };

/// `Double.coerceIn(least, most)`.
pub(crate) fn coerce_in(x: f64, least: f64, most: f64) -> Result<f64, Thrown> {
    if least > most { Err(RANGE) } else { Ok(at_most(at_least(x, least), most)) }
}

/// `Double.coerceAtLeast(least)`.
pub(crate) fn at_least(x: f64, least: f64) -> f64 {
    if x < least { least } else { x }
}

/// `Double.coerceAtMost(most)`.
pub(crate) fn at_most(x: f64, most: f64) -> f64 {
    if x > most { most } else { x }
}

/// `DeskPoint`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeskPoint {
    /// Across.
    pub x: f64,
    /// Down.
    pub y: f64,
}

impl DeskPoint {
    /// `DeskPoint.ZERO`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// `DeskPoint(x, y)`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// `this + o`.
    #[must_use]
    pub fn plus(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }

    /// `this - o`.
    #[must_use]
    pub fn minus(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }

    /// `this * k`.
    #[must_use]
    pub fn times(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }

    /// `length`.
    #[must_use]
    pub fn length(self) -> f64 {
        hypot(self.x, self.y)
    }

    /// `distanceTo(o)`.
    #[must_use]
    pub fn distance_to(self, o: Self) -> f64 {
        hypot(o.x - self.x, o.y - self.y)
    }
}

kotlinx_class! {
    /// `DeskSize`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct DeskSize {
        /// Across.
        "w" => pub w: f64,
        /// Down.
        "h" => pub h: f64,
    }
}

impl DeskSize {
    /// `DeskSize(w, h)`.
    #[must_use]
    pub const fn new(w: f64, h: f64) -> Self {
        Self { w, h }
    }
}

/// `DeskRect`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeskRect {
    /// Its left edge.
    pub x: f64,
    /// Its top edge.
    pub y: f64,
    /// Its width.
    pub w: f64,
    /// Its height.
    pub h: f64,
}

impl DeskRect {
    /// `DeskRect(x, y, w, h)`.
    #[must_use]
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// `right`.
    #[must_use]
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// `bottom`.
    #[must_use]
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// `center`.
    #[must_use]
    pub fn center(&self) -> DeskPoint {
        DeskPoint::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// `contains(p)`: its edges are in it.
    #[must_use]
    pub fn contains(&self, p: DeskPoint) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    /// `moved(dx, dy)`.
    #[must_use]
    pub fn moved(&self, dx: f64, dy: f64) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..*self }
    }

    /// `inside(area, min)`: its size held to `min` and to `area`, then moved the least it takes to stand inside.
    ///
    /// # Errors
    ///
    /// A rounding left it wider or taller than `area`.
    pub fn inside(&self, area: &Self, min: DeskSize) -> Result<Self, Thrown> {
        let nw = at_most(at_least(self.w, min.w.min(area.w)), area.w);
        let nh = at_most(at_least(self.h, min.h.min(area.h)), area.h);
        let nx = coerce_in(self.x, area.x, area.right() - nw)?;
        let ny = coerce_in(self.y, area.y, area.bottom() - nh)?;
        Ok(Self::new(nx, ny, nw, nh))
    }
}

/// `DeskArea`: the desktop between Neue's bar and the taskbar, and how far its icon columns reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeskArea {
    /// `full`: what maximising and snapping fill.
    pub full: DeskRect,
    /// `iconColumns`.
    pub icon_columns: f64,
}

impl DeskArea {
    /// `DeskArea.LAPTOP`.
    pub const LAPTOP: Self = Self { full: DeskRect::new(0.0, 0.0, 1366.0, 676.0), icon_columns: 120.0 };

    /// `work`: the part right of the icon columns, where windows open.
    ///
    /// # Errors
    ///
    /// A desktop with a width below nought.
    pub fn work(&self) -> Result<DeskRect, Thrown> {
        let icons = coerce_in(self.icon_columns, 0.0, self.full.w * 0.5)?;
        Ok(DeskRect::new(self.full.x + icons, self.full.y, self.full.w - icons, self.full.h))
    }

    /// `rect(f)`: a stored frame as dp on this desktop.
    #[must_use]
    pub fn rect(&self, f: &Frame) -> DeskRect {
        let full = &self.full;
        DeskRect::new(full.x + f.x * full.w, full.y + f.y * full.h, f.w * full.w, f.h * full.h)
    }

    /// `frame(r)`: a rectangle in dp as the frame `desk.json` keeps.
    #[must_use]
    pub fn frame(&self, r: &DeskRect) -> Frame {
        let full = &self.full;
        if full.w <= 0.0 || full.h <= 0.0 {
            return Frame::default();
        }
        Frame { x: (r.x - full.x) / full.w, y: (r.y - full.y) / full.h, w: r.w / full.w, h: r.h / full.h }
    }
}

kotlinx_class! {
    /// `Frame`: a window's place as fractions of [`DeskArea::full`].
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Frame {
        /// Its left edge.
        "x" => pub x: f64 = 0.1,
        /// Its top edge.
        "y" => pub y: f64 = 0.1,
        /// Its width.
        "w" => pub w: f64 = 0.5,
        /// Its height.
        "h" => pub h: f64 = 0.6,
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self { x: 0.1, y: 0.1, w: 0.5, h: 0.6 }
    }
}
