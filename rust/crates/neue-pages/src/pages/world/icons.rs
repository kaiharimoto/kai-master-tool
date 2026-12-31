//! The World's icons (`IconPaint.kt`, `docs/world/DESKTOP.md` §7), content the look's law names this file for: core's data on
//! a grid of 32 units, drawn by one painter: a stroke of two units, square ends, mitred corners, filled in ink alone. An app
//! Ai made is a frame with its glyph and its letters in `JetBrains` Mono.

use std::rc::Rc;

use neue_core::world::apps::app_manifest::{AppKind, AppManifest};
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::world_icons::{
    self, GLYPH_AT, GLYPH_SCALE, GRID, Icon, IconShape, MONO_AT, MONO_SIZE, STROKE, TILE_FRAME, Tile,
};
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use skia_safe::paint::{Cap, Join};
use skia_safe::{Canvas, Color, Font, FontMgr, Paint, PaintStyle, PathBuilder, Typeface};

/// A made app's letters.
const LETTERS: &[u8] =
    include_bytes!("../../../../../../app/table/src/commonMain/composeResources/font/jetbrainsmono_medium.ttf");

thread_local! {
    static MONO: Option<Typeface> = FontMgr::new().new_from_data(LETTERS, None);
}

/// `IconView`: `icon`, `size` pixels square, in `colour`.
pub(super) fn icon(icon: Icon, size: i32, colour: Color) -> Node {
    square(size, icon.name, move |canvas, at| {
        let k = at.width as f32 / GRID as f32;
        for shape in icon.shapes {
            draw(canvas, *shape, (at.x as f32, at.y as f32), k, colour);
        }
    })
}

/// `TileView`: an app of Ai's.
fn tile(tile: &Tile, size: i32, colour: Color) -> Node {
    let (glyph, letters) = (tile.glyph, tile.monogram.clone());
    square(size, &tile.monogram, move |canvas, at| {
        let k = at.width as f32 / GRID as f32;
        let (x, y) = (at.x as f32, at.y as f32);
        draw(canvas, TILE_FRAME, (x, y), k, colour);
        let inside = GLYPH_AT as f32 * k;
        for shape in glyph.shapes {
            draw(canvas, *shape, (x + inside, y + inside), k * GLYPH_SCALE, colour);
        }
        MONO.with(|mono| {
            let Some(mono) = mono else { return };
            let mut font = Font::new(mono.clone(), MONO_SIZE as f32 * k);
            font.set_subpixel(true);
            // Bold is asked for, and medium is the heaviest there is: it is made bolder, as `SkParagraph` makes it.
            font.set_embolden(true);
            let mut paint = Paint::default();
            paint.set_color(colour);
            paint.set_anti_alias(true);
            let ends = MONO_AT as f32 * k;
            canvas.draw_str(&letters, (x + ends - font.measure_str(&letters, None).0, y + ends), &font, &paint);
        });
    })
}

/// `AppIcon`: an app's own picture, whichever kind it is.
pub(super) fn app(to: &AppRef, size: i32, apps: &[AppManifest], colour: Color) -> Node {
    match to {
        AppRef::BuiltIn(app) => icon(world_icons::built_in(*app), size, colour),
        AppRef::Made(slug) => {
            let made = apps.iter().find(|a| a.slug == *slug).map(AppManifest::tile);
            tile(&made.unwrap_or_else(|| world_icons::tile(slug, AppKind::Viewer, None, None)), size, colour)
        }
    }
}

fn square(size: i32, said: &str, draw: impl Fn(&Canvas, Rect) + 'static) -> Node {
    Node::space().outside(vec![
        Modifier::Describes(said.to_string()),
        Modifier::Width(size),
        Modifier::Height(size),
        Modifier::Draw(Painter::still(Rc::new(draw))),
    ])
}

/// `drawShape`: one shape, its grid's corner at `at` and `k` pixels to a unit.
fn draw(canvas: &Canvas, shape: IconShape, at: (f32, f32), k: f32, colour: Color) {
    let place = |x: i32, y: i32| (at.0 + x as f32 * k, at.1 + y as f32 * k);
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(STROKE as f32 * k);
    paint.set_stroke_join(Join::Miter);
    match shape {
        IconShape::Path(points, closed) => {
            let [first, rest @ ..] = points else { return };
            if rest.is_empty() {
                return;
            }
            let mut path = PathBuilder::new();
            path.move_to(place(first.0, first.1));
            for (x, y) in rest {
                path.line_to(place(*x, *y));
            }
            if closed {
                path.close();
            }
            paint.set_stroke_cap(Cap::Square);
            canvas.draw_path(&path.detach(), &paint);
        }
        IconShape::Box { x, y, w, h, filled } => {
            if filled {
                paint.set_style(PaintStyle::Fill);
            }
            canvas.draw_rect(skia_safe::Rect::from_point_and_size(place(x, y), (w as f32 * k, h as f32 * k)), &paint);
        }
        IconShape::Arc { cx, cy, r, start, sweep } => {
            let side = 2.0 * r as f32 * k;
            let round = skia_safe::Rect::from_point_and_size(place(cx - r, cy - r), (side, side));
            canvas.draw_arc(round, start as f32, sweep as f32, false, &paint);
        }
    }
}
