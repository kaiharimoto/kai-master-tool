//! What her toys, her room and her gifts are drawn with: a canvas, the look's ink and paper, and Compose's own strokes.

use skia_safe::{Canvas, Color, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, Point, Rect};

use neue_kit::tokens::Colors;

/// The canvas something is drawn on, in the look's colours, and how many pixels a dp is there.
#[derive(Clone, Copy)]
pub(super) struct Pen<'a> {
    pub canvas: &'a Canvas,
    pub colours: Colors,
    pub px: f32,
}

/// `colour` at this opacity in place of its own (`copy(alpha = …)`).
pub(super) fn at(colour: Color, alpha: f32) -> Color {
    colour.with_a((alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// `colour` with its own opacity `by` times over.
pub(super) fn faded(colour: Color, by: f32) -> Color {
    at(colour, f32::from(colour.a()) / 255.0 * by)
}

/// A filled shape's paint.
pub(super) fn filled(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour);
    paint
}

/// A line's (`Stroke(width)`): flat ends and sharp corners.
pub(super) fn line(colour: Color, width: f32) -> Paint {
    let mut paint = filled(colour);
    paint.set_style(PaintStyle::Stroke).set_stroke_width(width).set_stroke_miter(4.0);
    paint
}

/// The same with round ends and corners.
pub(super) fn round(colour: Color, width: f32) -> Paint {
    let mut paint = line(colour, width);
    paint.set_stroke_cap(PaintCap::Round).set_stroke_join(PaintJoin::Round);
    paint
}

/// A path through `points`, closed or not.
pub(super) fn through(points: impl IntoIterator<Item = Point>, close: bool) -> Path {
    let mut path = PathBuilder::new();
    for (i, p) in points.into_iter().enumerate() {
        if i == 0 {
            path.move_to(p);
        } else {
            path.line_to(p);
        }
    }
    if close {
        path.close();
    }
    path.detach()
}

/// A box by its corner and its size.
pub(super) fn sized(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_xywh(x, y, w, h)
}

impl Pen<'_> {
    pub fn fill(&self, path: &Path, colour: Color) {
        self.canvas.draw_path(path, &filled(colour));
    }

    pub fn stroke(&self, path: &Path, paint: &Paint) {
        self.canvas.draw_path(path, paint);
    }

    pub fn line(&self, from: impl Into<Point>, to: impl Into<Point>, paint: &Paint) {
        self.canvas.draw_line(from, to, paint);
    }

    pub fn oval(&self, inside: Rect, paint: &Paint) {
        self.canvas.draw_oval(inside, paint);
    }

    pub fn dot(&self, middle: impl Into<Point>, radius: f32, colour: Color) {
        self.canvas.draw_circle(middle, radius, &filled(colour));
    }

    /// What `draws` draws with the canvas as `sets` leaves it, and the canvas as it was after.
    pub fn with(&self, sets: impl FnOnce(&Canvas), draws: impl FnOnce(&Self)) {
        let saved = self.canvas.save();
        sets(self.canvas);
        draws(self);
        self.canvas.restore_to_count(saved);
    }
}

/// Kotlin's sheets of what is drawn the same every time (`ChessySheetsTest`): cells of 200 dp, five to a row, two pixels a dp.
#[cfg(test)]
pub(super) mod sheet {
    use std::path::PathBuf;

    use neue_kit::tokens::{Look, tokens};
    use neue_specimen::picture::{Picture, distance};
    use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, surfaces};

    use super::Pen;

    /// A cell's side, in pixels.
    const CELL: u32 = 400;
    /// The slice's bounds, stated before its first comparison: a cell's average, in levels of 255, and the share of its points
    /// that may be more than 32 off.
    const MEAN: f64 = 1.0;
    const SHARE: f64 = 0.005;

    /// Every cell of a sheet, by what draws it, held to Kotlin's.
    pub fn held(name: &str, look: Look, cells: &[&dyn Fn(&Pen<'_>)]) {
        let sheet =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/ai").join(format!("{name}.png"));
        let sheet = Picture::decode(&std::fs::read(&sheet).expect("Kotlin's sheet")).expect("a PNG");
        let colours = *tokens().colors(look, false);
        let mut wrong = Vec::new();
        for (i, draws) in cells.iter().enumerate() {
            let side = CELL as i32;
            let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Premul, None);
            let mut surface = surfaces::raster(&info, None, None).expect("a surface");
            let canvas: &Canvas = surface.canvas();
            canvas.clear(colours.paper);
            draws(&Pen { canvas, colours, px: 2.0 });
            let pixels = surface.peek_pixels().expect("its pixels");
            let ours = Picture::new(CELL, CELL, pixels.bytes().expect("bytes").to_vec()).expect("a picture");
            if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
                std::fs::write(format!("{out}/{name}-{i}.png"), ours.encode().expect("a PNG")).expect("written");
            }
            let (left, top) = (i as u32 % 5 * CELL, i as u32 / 5 * CELL);
            let (mut sum, mut seen) = (0.0, 0.0);
            for y in 0..CELL {
                for x in 0..CELL {
                    let most = distance(sheet.rgb(left + x, top + y), ours.rgb(x, y));
                    sum += f64::from(most);
                    seen += f64::from(u8::from(most > 32));
                }
            }
            let all = f64::from(CELL * CELL);
            let (mean, share) = (sum / all, seen / all);
            if mean > MEAN || share > SHARE {
                wrong.push(format!("{i}: {mean:.3} on average, {:.3} % seen", share * 100.0));
            }
        }
        assert!(wrong.is_empty(), "{name}\n{}", wrong.join("\n"));
    }
}
