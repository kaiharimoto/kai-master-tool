//! The kit's grounds (`Grounds.kt`): the fills chrome has. A flat look's are its paper and its veil; Material's are its own
//! picture (`MaterialGround.kt`), drawn under the window, and again over the page where a menu, a tip or a note stands and
//! where a dialog veils it. Neue UI's law names this file for them, and for the soft edge of what is held.

use skia_safe::canvas::{SaveLayerRec, SrcRectConstraint};
use skia_safe::gradient_shader::{self, Flags};
use skia_safe::{
    BlendMode, Canvas, ClipOp, Color, FilterMode, IRect, Image, MipmapMode, Paint, SamplingOptions, TileMode,
};

use crate::layout::Rect;

/// How far a held rect's ground fades into the ground round it (`HOLD_BLUR`), dp.
const HOLD_BLUR: f32 = 12.0;
/// The steps of one of its edges (`EDGE_STOPS`).
const EDGE_STOPS: usize = 6;

/// What a box stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// The paper, in every look (`hold`).
    Paper(Color),
    /// The paper under what stands over the page for a moment, a menu, a tip or a note (`holdOver`): on Material its
    /// ground, held even inside the box.
    Over(Color),
    /// The veil behind a dialog, the palette or a drawer (`recede`): on Material its ground, receded, at the veil's opacity.
    Veil(Color),
}

/// Material's ground as it stands: the picture the window is drawn on, its corner the window's.
#[derive(Debug, Clone)]
pub struct Tile {
    /// Its pixels.
    pub image: Image,
    /// Device pixels each of them is wide.
    pub pixel: i32,
    /// Device pixels a dp.
    pub density: f32,
}

impl Tile {
    /// `drawGround`: the picture from the window's corner at `alpha`.
    fn draw(&self, canvas: &Canvas, alpha: f32) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_alpha_f(alpha);
        let (width, height) = (self.image.width(), self.image.height());
        let from = skia_safe::Rect::from_iwh(width, height);
        let onto = skia_safe::Rect::from_iwh(width * self.pixel, height * self.pixel);
        let nearest = SamplingOptions::new(FilterMode::Nearest, MipmapMode::None);
        let from = Some((&from, SrcRectConstraint::Strict));
        canvas.draw_image_rect_with_sampling_options(&self.image, from, onto, nearest, &paint);
    }

    /// How far past its box what is held over it fades into it, in pixels.
    pub(crate) fn fades(&self) -> f32 {
        2.0 * HOLD_BLUR * self.density + 1.0
    }

    /// Whether it leaves nothing of what is under it to be seen, wherever `canvas` may be drawn on.
    fn covers(&self, canvas: &Canvas) -> bool {
        let onto = IRect::from_wh(self.image.width() * self.pixel, self.image.height() * self.pixel);
        let clip = canvas.device_clip_bounds().unwrap_or_default();
        self.image.is_opaque()
            && canvas.local_to_device_as_3x3().is_identity()
            && IRect::intersect(&onto, &clip) == Some(clip)
    }

    /// `materialHold`: the ground again over the page behind `bounds`, whole to the rect's edge and gone 24 dp past it.
    /// In one piece: a layer for its edge alone would spare making one of the whole box, and was tried. Skia rounds the fade by
    /// where the layer begins, and at some densities an edge came out one level off.
    fn hold(&self, canvas: &Canvas, bounds: Rect) {
        self.held(canvas, bounds, false);
    }

    /// The same, its edge faded over the whole of it where `whole`, and else only where it is not whole already.
    fn held(&self, canvas: &Canvas, bounds: Rect, whole: bool) {
        let blur = HOLD_BLUR * self.density;
        let reach = 2.0 * blur;
        let (x, y) = (bounds.x as f32, bounds.y as f32);
        let (width, height) = (bounds.width as f32, bounds.height as f32);
        let area = skia_safe::Rect::new(x - reach, y - reach, x + width + reach, y + height + reach);
        let saved = canvas.save_layer(&SaveLayerRec::default().bounds(&area));
        canvas.save();
        canvas.clip_rect(area, ClipOp::Intersect, false);
        self.draw(canvas, 1.0);
        canvas.restore();
        for (along, length) in [((1.0, 0.0), width), ((0.0, 1.0), height)] {
            let end = |far: f32| (x + along.0 * far, y + along.1 * far);
            let (places, colours) = profile(length, blur);
            let shade = gradient_shader::linear(
                (end(-reach), end(length + reach)),
                colours.as_slice(),
                places.as_slice(),
                TileMode::Clamp,
                Flags::INTERPOLATE_COLORS_IN_PREMUL,
                None,
            );
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_shader(shade);
            paint.set_blend_mode(BlendMode::DstIn);
            if whole {
                canvas.draw_rect(area, &paint);
                continue;
            }
            // Within the box the shade is solid, and takes nothing away: past either end of it alone, and a pixel in.
            let [from, to] = if along.0 > 0.0 { [x, x + width] } else { [y, y + height] };
            let (from, to) = (from + 1.0, to - 1.0);
            if to <= from {
                canvas.draw_rect(area, &paint);
                continue;
            }
            let (mut before, mut after) = (area, area);
            if along.0 > 0.0 {
                (before.right, after.left) = (from, to);
            } else {
                (before.bottom, after.top) = (from, to);
            }
            canvas.draw_rect(before, &paint);
            canvas.draw_rect(after, &paint);
        }
        canvas.restore_to_count(saved);
    }
}

/// One edge of a held rect's blur, `length` long: the places of its stops, and the black each is at.
fn profile(length: f32, blur: f32) -> (Vec<f32>, Vec<Color>) {
    let reach = 2.0 * blur;
    let total = length + 2.0 * reach;
    let mut xs: Vec<f32> = [-reach, length]
        .into_iter()
        .flat_map(|from| (0..=EDGE_STOPS).map(move |i| from + reach * (i as f32 / EDGE_STOPS as f32)))
        .collect();
    xs.sort_by(f32::total_cmp);
    let edge = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let black = |x: f32| {
        let alpha = edge((x + reach) / reach) * edge((length + reach - x) / reach);
        Color::from_argb((alpha * 255.0 + 0.5) as u8, 0, 0, 0)
    };
    (xs.iter().map(|x| ((x + reach) / total).clamp(0.0, 1.0)).collect(), xs.iter().map(|&x| black(x)).collect())
}

/// The page's own ground: the whole frame in `colour`, and Material's picture on it where that is the look.
pub fn page(canvas: &Canvas, colour: Color, tile: Option<&Tile>) {
    // Under Material's picture nothing of the colour is seen, and filling a large window costs as much as the picture does.
    if tile.is_none_or(|tile| !tile.covers(canvas)) {
        canvas.clear(colour);
    }
    if let Some(tile) = tile {
        tile.draw(canvas, 1.0);
    }
}

/// `ground` behind `bounds`.
pub fn ground(canvas: &Canvas, bounds: Rect, ground: Ground, tile: Option<&Tile>) {
    let colour = match (ground, tile) {
        (Ground::Over(_), Some(tile)) => return tile.hold(canvas, bounds),
        (Ground::Veil(veil), Some(tile)) => return tile.draw(canvas, f32::from(veil.a()) / 255.0),
        (Ground::Paper(colour) | Ground::Over(colour) | Ground::Veil(colour), _) => colour,
    };
    let mut paint = Paint::default();
    // As Compose fills it: nothing to see on whole pixels, and a soft edge where a layer moves it by a part of one.
    paint.set_anti_alias(true).set_color(colour);
    let rect = skia_safe::Rect::from_xywh(bounds.x as f32, bounds.y as f32, bounds.width as f32, bounds.height as f32);
    canvas.draw_rect(rect, &paint);
}

/// The caret of the field with the keys (NEUE-UI §6.11, a field's one mark), `place` its left, top, width and height.
pub fn caret(canvas: &Canvas, place: [f32; 4], colour: Color) {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    canvas.draw_rect(skia_safe::Rect::from_xywh(place[0], place[1], place[2], place[3]), &paint);
}

#[cfg(test)]
mod tests {
    use skia_safe::surfaces;

    use super::*;

    /// What is on `surface`, as a picture with nothing to be seen through it, as Material's is.
    fn opaque(surface: &mut skia_safe::Surface) -> Image {
        let info = surface.image_info().with_alpha_type(skia_safe::AlphaType::Opaque);
        let pixels = skia_safe::Data::new_copy(surface.peek_pixels().expect("pixels").bytes().expect("bytes"));
        skia_safe::images::raster_from_data(&info, pixels, info.min_row_bytes()).expect("a picture")
    }

    #[test]
    fn a_page_under_material_is_no_other_for_not_being_filled_first() {
        let drawn = |size: (i32, i32), pixel: i32, on: (f32, f32)| {
            let mut surface = surfaces::raster_n32_premul(size).expect("a tile");
            surface.canvas().clear(Color::from_rgb(9, 99, 199));
            let tile = Tile { image: opaque(&mut surface), pixel, density: 1.0 };
            let mut page_of = surfaces::raster_n32_premul((41, 30)).expect("a page");
            page_of.canvas().clear(Color::RED).translate(on);
            page(page_of.canvas(), Color::from_rgb(1, 2, 3), Some(&tile));
            let pixels = page_of.peek_pixels().expect("pixels");
            [(0, 0), (40, 29)].map(|at| pixels.get_color(at))
        };
        let (blue, paper) = (Color::from_rgb(9, 99, 199), Color::from_rgb(1, 2, 3));
        assert_eq!(drawn((21, 15), 2, (0.0, 0.0)), [blue, blue]);
        // Where it does not reach, the paper is there.
        assert_eq!(drawn((20, 15), 2, (0.0, 0.0)), [blue, paper]);
        assert_eq!(drawn((21, 15), 2, (3.0, 0.0)), [paper, blue]);
    }

    #[test]
    fn a_held_grounds_edge_faded_past_its_box_alone_is_as_faded_over_all_of_it() {
        crate::fonts::draws_its_fastest();
        let ground = {
            let mut surface = surfaces::raster_n32_premul((200, 150)).expect("a surface");
            for i in 0..750_i32 {
                let mut paint = Paint::default();
                paint.set_color(Color::from_rgb((i * 53 % 256) as u8, (i * 97 % 256) as u8, (i * 151 % 256) as u8));
                let (x, y) = (i % 25 * 8, i / 25 * 5);
                surface.canvas().draw_rect(skia_safe::Rect::from_xywh(x as f32, y as f32, 8.0, 5.0), &paint);
            }
            surface.image_snapshot()
        };
        let boxes = [
            [60, 50, 200, 120],
            [0, 0, 400, 300],
            [-30, 100, 90, 40],
            [350, 260, 120, 90],
            [100, 100, 2, 60],
            [80, 90, 1, 1],
        ];
        for density in [1.0, 1.25, 2.0, 2.625] {
            let tile = Tile { image: ground.clone(), pixel: 2, density };
            for [x, y, width, height] in boxes {
                let drawn = |whole: bool| {
                    let mut surface = surfaces::raster_n32_premul((400, 300)).expect("a surface");
                    surface.canvas().clear(Color::from_rgb(220, 230, 90));
                    tile.held(surface.canvas(), Rect { x, y, width, height }, whole);
                    surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
                };
                assert!(drawn(true) == drawn(false), "{x}, {y}, {width} by {height} at {density}");
            }
        }
    }
}
