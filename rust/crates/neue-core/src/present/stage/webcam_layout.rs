//! `core/present/stage/WebcamLayout.kt`: a box on the canvas, where the creator's camera stands, and the room it leaves.
//!
//! Parity lane: `present-stage`.

use std::cmp::Ordering;

use crate::layout::{compare, max, min};
use crate::present::present_model::{Presentation, Slide};
use crate::{kotlinx_class, present_class};

kotlinx_class! {
    /// `Box`: a rectangle in canvas units.
    #[derive(Debug, Clone)]
    pub struct Box {
        /// Its left edge.
        "x" => pub x: f32,
        /// Its top.
        "y" => pub y: f32,
        /// Its width.
        "w" => pub w: f32,
        /// Its height.
        "h" => pub h: f32,
    }
}

impl PartialEq for Box {
    fn eq(&self, other: &Self) -> bool {
        crate::kotlinx::Typed::same(self, other)
    }
}

impl Box {
    /// `Box(x, y, w, h)`.
    #[must_use]
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// `Box.CANVAS`: the whole canvas.
    #[must_use]
    pub fn canvas() -> Self {
        Self::new(0.0, 0.0, Presentation::WIDTH, Presentation::HEIGHT)
    }

    /// `right`.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// `bottom`.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// `cx`: the middle, across.
    #[must_use]
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }

    /// `cy`: the middle, down.
    #[must_use]
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }

    /// `area`: none for a side below nothing.
    #[must_use]
    pub fn area(&self) -> f32 {
        max(0.0, self.w) * max(0.0, self.h)
    }

    /// `inset(by)`.
    #[must_use]
    pub fn inset(&self, by: f32) -> Self {
        Self::new(self.x + by, self.y + by, max(0.0, self.w - 2.0 * by), max(0.0, self.h - 2.0 * by))
    }

    /// `contains(px, py)`: its edges included.
    #[must_use]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    /// `intersects(o)`: more than an edge shared.
    #[must_use]
    pub fn intersects(&self, o: &Self) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    /// `intersection(o)`.
    #[must_use]
    pub fn intersection(&self, o: &Self) -> Option<Self> {
        let (l, t) = (max(self.x, o.x), max(self.y, o.y));
        let (r, b) = (min(self.right(), o.right()), min(self.bottom(), o.bottom()));
        (r > l && b > t).then(|| Self::new(l, t, r - l, b - t))
    }

    /// `union(o)`.
    #[must_use]
    pub fn union(&self, o: &Self) -> Self {
        let (l, t) = (min(self.x, o.x), min(self.y, o.y));
        Self::new(l, t, max(self.right(), o.right()) - l, max(self.bottom(), o.bottom()) - t)
    }

    /// `fitted(aspect)`: the largest box of that shape, width over height, centred in this one.
    #[must_use]
    pub fn fitted(&self, aspect: f32) -> Self {
        if aspect <= 0.0 || self.w <= 0.0 || self.h <= 0.0 {
            return self.clone();
        }
        let w = min(self.w, self.h * aspect);
        let h = w / aspect;
        Self::new(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h)
    }

    /// `lerp(o, t)`: `t` of the way to another.
    #[must_use]
    pub fn lerp(&self, o: &Self, t: f32) -> Self {
        let to = |a: f32, b: f32| a + (b - a) * t;
        Self::new(to(self.x, o.x), to(self.y, o.y), to(self.w, o.w), to(self.h, o.h))
    }

    /// `Box.around(boxes)`.
    #[must_use]
    pub fn around(boxes: &[Self]) -> Option<Self> {
        boxes.iter().cloned().reduce(|a, b| a.union(&b))
    }
}

present_class! {
    /// `WebcamZone`: where the creator's camera stands and how it is framed.
    WebcamZone {
        needs {}
        has {
            /// Whether there is one.
            "enabled" => enabled: bool = false,
            /// A corner, a column or a box of one's own.
            "preset" => preset: String = String::from(WebcamZone::BOTTOM_RIGHT),
            /// Small, medium or large.
            "size" => size: String = String::from(WebcamZone::SIZE_M),
            /// The zone when [`WebcamZone::preset`] is [`WebcamZone::CUSTOM`].
            "box" => custom: Option<Box> = None,
            /// Its shape.
            "shape" => shape: String = String::from(WebcamZone::SHAPE_ROUNDED),
            /// Its border's colour.
            "border" => border: Option<String> = Some(String::from("@accent")),
            /// Its border's width.
            "borderWidth" => border_width: f32 = 6.0,
            /// The picture mirrored.
            "mirror" => mirror: bool = true,
            /// What stands in it before the camera is live.
            "fill" => fill: String = String::from(WebcamZone::FILL_THEME),
            /// Which camera, which nothing reads: a camera is chosen on each computer.
            "device" => device: Option<String> = None,
        }
    }
}

impl WebcamZone {
    /// `TOP_LEFT`.
    pub const TOP_LEFT: &str = "TOP_LEFT";
    /// `TOP_RIGHT`.
    pub const TOP_RIGHT: &str = "TOP_RIGHT";
    /// `BOTTOM_LEFT`.
    pub const BOTTOM_LEFT: &str = "BOTTOM_LEFT";
    /// `BOTTOM_RIGHT`.
    pub const BOTTOM_RIGHT: &str = "BOTTOM_RIGHT";
    /// `LEFT_COLUMN`.
    pub const LEFT_COLUMN: &str = "LEFT_COLUMN";
    /// `RIGHT_COLUMN`.
    pub const RIGHT_COLUMN: &str = "RIGHT_COLUMN";
    /// `CUSTOM`.
    pub const CUSTOM: &str = "CUSTOM";
    /// `PRESETS`.
    pub const PRESETS: [&str; 7] = [
        Self::TOP_LEFT,
        Self::TOP_RIGHT,
        Self::BOTTOM_LEFT,
        Self::BOTTOM_RIGHT,
        Self::LEFT_COLUMN,
        Self::RIGHT_COLUMN,
        Self::CUSTOM,
    ];
    /// `SIZE_S`.
    pub const SIZE_S: &str = "S";
    /// `SIZE_M`.
    pub const SIZE_M: &str = "M";
    /// `SIZE_L`.
    pub const SIZE_L: &str = "L";
    /// `SHAPE_RECT`.
    pub const SHAPE_RECT: &str = "RECT";
    /// `SHAPE_ROUNDED`.
    pub const SHAPE_ROUNDED: &str = "ROUNDED";
    /// `SHAPE_CIRCLE`.
    pub const SHAPE_CIRCLE: &str = "CIRCLE";
    /// `SHAPE_PILL`.
    pub const SHAPE_PILL: &str = "PILL";
    /// `SHAPES`.
    pub const SHAPES: [&str; 4] = [Self::SHAPE_RECT, Self::SHAPE_ROUNDED, Self::SHAPE_CIRCLE, Self::SHAPE_PILL];
    /// `FILL_NONE`.
    pub const FILL_NONE: &str = "NONE";
    /// `FILL_THEME`.
    pub const FILL_THEME: &str = "THEME";
    /// `FILL_CHROMA`.
    pub const FILL_CHROMA: &str = "CHROMA";
    /// `CHROMA`: green, for keying the camera in a recorder of the creator's own.
    pub const CHROMA: &str = "#00B140";
}

/// `WebcamZone.presetName`.
#[must_use]
pub fn preset_name(preset: &str) -> &'static str {
    match preset {
        WebcamZone::TOP_LEFT => "Top left",
        WebcamZone::TOP_RIGHT => "Top right",
        WebcamZone::BOTTOM_LEFT => "Bottom left",
        WebcamZone::LEFT_COLUMN => "Left column",
        WebcamZone::RIGHT_COLUMN => "Right column",
        WebcamZone::CUSTOM => "Custom",
        _ => "Bottom right",
    }
}

/// `WebcamZone.shapeName`.
#[must_use]
pub fn shape_name(shape: &str) -> &'static str {
    match shape {
        WebcamZone::SHAPE_RECT => "Square corners",
        WebcamZone::SHAPE_CIRCLE => "Circle",
        WebcamZone::SHAPE_PILL => "Pill",
        _ => "Rounded",
    }
}

/// `SAFE`: the margin kept round the canvas.
pub const SAFE: f32 = 48.0;
/// `GAP`: room between the zone and what is laid out beside it.
pub const GAP: f32 = 32.0;

/// `safe`: the canvas inside its margin.
#[must_use]
pub fn safe() -> Box {
    Box::canvas().inset(SAFE)
}

/// `zone(z, camera, slideBox)`: the zone on the canvas, none when the camera is off or hidden on this slide. A slide
/// whose camera is `CUSTOM` stands it in its own box, and without one in the presentation's.
#[must_use]
pub fn zone(z: &WebcamZone, camera: &str, slide_box: Option<&Box>) -> Option<Box> {
    if !z.enabled || camera == Slide::CAMERA_HIDDEN {
        return None;
    }
    let of_slide = camera != Slide::CAMERA_DEFAULT && WebcamZone::PRESETS.contains(&camera);
    let mut preset = if of_slide { camera } else { z.preset.as_str() };
    if preset == WebcamZone::CUSTOM {
        let own = if camera == WebcamZone::CUSTOM { slide_box } else { None };
        match own.or(z.custom.as_ref()) {
            Some(b) => return Some(crate::present::stage::slide_camera::clamp(b)),
            None => preset = WebcamZone::BOTTOM_RIGHT,
        }
    }
    let canvas = Box::canvas();
    let sized = |s: f32, m: f32, l: f32| match z.size.as_str() {
        WebcamZone::SIZE_S => s,
        WebcamZone::SIZE_L => l,
        _ => m,
    };
    let width = sized(384.0, 512.0, 640.0);
    let square = z.shape == WebcamZone::SHAPE_CIRCLE;
    let w = if square { width * 0.62 } else { width };
    let h = if square { w } else { width * 9.0 / 16.0 };
    let m = SAFE / 2.0;
    let (right, low) = (canvas.w - m - w, canvas.h - m - h);
    Some(match preset {
        WebcamZone::TOP_LEFT => Box::new(m, m, w, h),
        WebcamZone::TOP_RIGHT => Box::new(right, m, w, h),
        WebcamZone::BOTTOM_LEFT => Box::new(m, low, w, h),
        WebcamZone::LEFT_COLUMN | WebcamZone::RIGHT_COLUMN => {
            let cw = canvas.w * sized(0.22, 0.28, 0.34);
            // Inset like the corners, so a border and its rounding show on every side.
            let x = if preset == WebcamZone::LEFT_COLUMN { m } else { canvas.w - cw - m };
            Box::new(x, m, cw, canvas.h - 2.0 * m)
        }
        _ => Box::new(right, low, w, h),
    })
}

/// `stage(zone, aspect, area)`: the room for content beside the zone: of the bands round it, the one where content of
/// that shape would be drawn largest, or the largest band when it has no shape.
#[must_use]
pub fn stage(zone: Option<&Box>, aspect: Option<f32>, area: &Box) -> Box {
    let bands = bands(zone, area);
    let by_area = |a: &Box, b: &Box| compare(a.area(), b.area());
    let by_fit = |aspect: f32| {
        move |a: &Box, b: &Box| compare(a.fitted(aspect).area(), b.fitted(aspect).area()).then_with(|| by_area(a, b))
    };
    match aspect {
        // Kotlin asks `aspect <= 0f`, which a NaN is not.
        Some(aspect) if aspect > 0.0 || aspect.is_nan() => first_largest(bands, by_fit(aspect)),
        _ => first_largest(bands, by_area),
    }
}

/// `maxWith` over a list that holds something: the first of the largest.
fn first_largest(bands: Vec<Box>, order: impl Fn(&Box, &Box) -> Ordering) -> Box {
    bands
        .into_iter()
        .reduce(|best, b| if order(&best, &b) == Ordering::Less { b } else { best })
        .unwrap_or_else(Box::canvas)
}

/// `bands(zone, area)`: the bands round the zone, left, right, above and below, that are large enough to hold anything;
/// the whole area when there is no zone in it or no band is.
#[must_use]
pub fn bands(zone: Option<&Box>, area: &Box) -> Vec<Box> {
    let Some(zone) = zone.filter(|z| z.intersects(area)) else { return vec![area.clone()] };
    let mut out = vec![
        Box::new(area.x, area.y, zone.x - GAP - area.x, area.h),
        Box::new(zone.right() + GAP, area.y, area.right() - zone.right() - GAP, area.h),
        Box::new(area.x, area.y, area.w, zone.y - GAP - area.y),
        Box::new(area.x, zone.bottom() + GAP, area.w, area.bottom() - zone.bottom() - GAP),
    ];
    out.retain(|b| b.w > 80.0 && b.h > 80.0);
    if out.is_empty() { vec![area.clone()] } else { out }
}

/// `stageOf(p, slideCamera, aspect)`: the stage a slide's camera leaves, for content of that shape.
#[must_use]
pub fn stage_of(p: &Presentation, slide_camera: &str, aspect: Option<f32>) -> Box {
    stage(zone(&p.webcam, slide_camera, None).as_ref(), aspect, &safe())
}
