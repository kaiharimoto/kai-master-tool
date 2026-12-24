//! What stands where a picture is not yet (`Placeholder`), the camera's zone (`zonePath`, `CameraFrame`), and what a presenter
//! draws over a slide: the laser and the pen (`drawLaser`, `drawInk`).

use neue_core::present::record::camera_fit;
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::present::themes::Theme;
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    Canvas, Color, FilterMode, Image, MipmapMode, Paint, PaintCap, PaintJoin, Path, PathBuilder, PathDirection,
    PathEffect, Rect, SamplingOptions,
};

use super::words::{Label, Room};
use super::{View, shapes};

/// `Placeholder`: a hatched box that says what will stand in it.
pub fn placeholder(canvas: &Canvas, view: &View<'_>, (w, h): (f32, f32), s: f32, words: &str) {
    let line = shapes::or(Some("@muted"), "#888888", view.theme);
    let whole = Rect::from_wh(w, h);
    canvas.draw_rect(whole, &shapes::ink(shapes::faded(line, 0.12)));
    canvas.save();
    canvas.clip_rect(whole, None, true);
    let rule = shapes::line(shapes::faded(line, 0.35), 1.5 * s);
    let mut x = -h;
    // A box of any size is hatched by so many lines and no more.
    let step = (18.0 * s).max((w + h) / 4_000.0).max(0.01);
    while x < w {
        canvas.draw_line((x, h), (x + h, 0.0), &rule);
        x += step;
    }
    canvas.restore();
    canvas.draw_rect(whole, &shapes::line(shapes::faded(line, 0.6), 2.0 * s));
    let said = view.set().label(&Label::new(words, &view.theme.body_font, 26.0 * s, line), Room::Free);
    said.paint(canvas, (w - said.w) / 2.0, (h - said.h) / 2.0);
}

/// `zonePath`: a zone's outline, square, rounded, a circle or a pill.
pub fn zone(shape: &str, w: f32, h: f32, s: f32, flat: bool) -> Path {
    let mut path = PathBuilder::new();
    match shape {
        WebcamZone::SHAPE_RECT => {
            path.add_rect(Rect::from_wh(w, h), Some(PathDirection::CCW), None);
        }
        WebcamZone::SHAPE_CIRCLE => shapes::oval(&mut path, Rect::from_wh(w, h)),
        WebcamZone::SHAPE_PILL => shapes::round_box(&mut path, shapes::rounded(w, h, w.min(h) / 2.0)),
        // The rounded frame is square under a flat theme; a circle or a pill the person chose stays.
        _ => shapes::round_box(&mut path, shapes::rounded(w, h, if flat { 0.0 } else { 28.0 * s })),
    }
    path.detach()
}

/// `CameraFrame`: the camera in its zone, or what stands there before it is live. An audience sees no empty panel: that and its
/// border are the editor's, and only the green a recorder keys out is drawn for both.
pub fn frame(canvas: &Canvas, view: &View<'_>, z: &WebcamZone, (w, h): (f32, f32), s: f32) {
    if !view.editing && view.camera.is_none() && z.fill != WebcamZone::FILL_CHROMA {
        return;
    }
    let theme = view.theme;
    let path = zone(&z.shape, w, h, s, theme.flat);
    if let Some(live) = view.camera {
        canvas.save();
        canvas.clip_path(&path, None, true);
        live(canvas, (w, h));
        canvas.restore();
    } else if z.fill == WebcamZone::FILL_CHROMA {
        canvas.draw_path(&path, &shapes::ink(shapes::or(Some(WebcamZone::CHROMA), "#00B140", theme)));
    } else if z.fill == WebcamZone::FILL_THEME {
        canvas.draw_path(&path, &shapes::ink(shapes::or(Some("@surface"), "#222222", theme)));
        let quiet = shapes::or(Some("@muted"), "#888888", theme);
        let said = view.set().label(&Label::new("Camera", &theme.body_font, 30.0 * s, quiet), Room::Free);
        said.paint(canvas, (w - said.w) / 2.0, (h - said.h) / 2.0);
    } else {
        let mut dashed = shapes::line(shapes::or(Some("@muted"), "#888888", theme), 3.0 * s);
        dashed.set_path_effect(PathEffect::dash(&[16.0 * s, 10.0 * s], 0.0));
        canvas.draw_path(&path, &dashed);
    }
    if let Some(edge) = z.border.as_deref().and_then(|c| shapes::read(c, theme)).filter(|_| z.border_width > 0.0) {
        canvas.draw_path(&path, &shapes::line(edge, z.border_width * s));
    }
}

/// `CameraPicture`: a picture of the camera filling its zone, cropped to its shape, and mirrored as people expect to see
/// themselves.
pub fn film(canvas: &Canvas, picture: &Image, (w, h): (f32, f32), mirror: bool) {
    let [x, y, wide, high] = camera_fit::cover(picture.width(), picture.height(), w, h).map(|v| v as f32);
    let to = Rect::from_wh(w.trunc().max(1.0), h.trunc().max(1.0));
    let sampled = SamplingOptions::new(FilterMode::Linear, MipmapMode::None);
    canvas.save();
    if mirror {
        canvas.translate((w, 0.0));
        canvas.scale((-1.0, 1.0));
    }
    let from = Rect::from_xywh(x, y, wide, high);
    let whole = Some((&from, SrcRectConstraint::Strict));
    canvas.draw_image_rect_with_sampling_options(picture, whole, to, sampled, &Paint::default());
    canvas.restore();
}

/// `drawLaser`: a bright dot at `x`, `y` of the slide, with a soft halo.
pub fn laser(canvas: &Canvas, theme: &Theme, (x, y): (f32, f32), s: f32) {
    let colour = shapes::or(Some("@accent"), "#FFFFFF", theme);
    let halo = Rect::from_xywh((x - 22.0) * s, (y - 22.0) * s, 44.0 * s, 44.0 * s);
    let mut path = PathBuilder::new();
    path.add_oval(halo, None, None);
    shapes::shadow(canvas, &path.detach(), shapes::faded(colour, 0.6), 24.0 * s);
    canvas.draw_circle((x * s, y * s), 11.0 * s, &shapes::ink(colour));
    canvas.draw_circle((x * s, y * s), 4.0 * s, &shapes::ink(shapes::faded(Color::WHITE, 0.85)));
}

/// `drawInk`: the pen's strokes, each a round line.
pub fn pen(canvas: &Canvas, theme: &Theme, strokes: &[Vec<(f32, f32)>], s: f32) {
    let colour = shapes::or(Some("@accent"), "#FFFFFF", theme);
    let mut line = shapes::line(colour, 12.0 * s);
    line.set_stroke_cap(PaintCap::Round);
    line.set_stroke_join(PaintJoin::Round);
    for stroke in strokes {
        let mut at = stroke.iter().map(|(x, y)| (x * s, y * s));
        let Some(first) = at.next() else { continue };
        if stroke.len() == 1 {
            canvas.draw_circle(first, 6.0 * s, &shapes::ink(colour));
            continue;
        }
        let mut path = PathBuilder::new();
        path.move_to(first);
        at.for_each(|point| {
            path.line_to(point);
        });
        canvas.draw_path(&path.detach(), &line);
    }
}

/// `drawThemeBackground`: the theme's own over a whole window, `alpha` of it.
pub fn veil(canvas: &Canvas, theme: &Theme, (w, h): (f32, f32), alpha: f32) {
    let mut paint = shapes::background(theme, w, h);
    paint.set_alpha_f(alpha.clamp(0.0, 1.0));
    canvas.draw_rect(Rect::from_wh(w, h), &paint);
}
