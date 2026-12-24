//! A slide drawn (`present/paint/`): one way of drawing it, for the editor, the sorter, the show and an export. A slide is the
//! creator's content, so the files here may draw colour, gradients, round corners and shadows, and no other may
//! (`neue-kit/tests/law.rs` names them).
//!
//! Everything is laid out in the slide's own units, 1920 by 1080, whatever size it is shown at (`SlidePaper`): the canvas is
//! scaled and never the type, so a slide's words break where an export breaks them. Pictures and cards alone are laid out in
//! whole pixels, as sharp as the size they are shown at.

pub mod camera;
pub mod cards;
pub mod faces;
pub mod figures;
pub mod looks;
pub mod pictures;
pub mod shapes;
pub mod show;
pub mod words;

use neue_core::present::picture_detail;
use neue_core::present::play::builds::ElementState;
use neue_core::present::present_codec::geometry;
use neue_core::present::present_model::{Element, Presentation, Slide, type_name};
use neue_core::present::stage::deck_stage::StageFrame;
use neue_core::present::stage::webcam_layout::Box;
use neue_core::present::themes::Theme;
use neue_kit::layout::kotlin_round;
use neue_kit::text::Raster;
use skia_safe::{Canvas, Color, Image, Path, Rect};

use crate::markers;
use crate::qr::QrMatrix;
use faces::SlideFaces;
use words::Setting;

/// The widest words are ever measured in (`MAX_MEASURE`): far past any slide. A box typed or dragged huge once closed the app.
pub const MAX_MEASURE: i32 = 32_000;
/// The largest an element is laid out, each side (`MAX_LAYOUT`).
pub const MAX_LAYOUT: i32 = 8_000;

/// What a slide shows that is not in it: its pictures, and the cards.
pub trait Shows {
    /// A picture of the presentation's, by its name; none while it is still on its way.
    fn picture(&self, name: &str) -> Option<Image>;
    /// A card's name; none when no card is known by that passcode.
    fn name(&self, id: i32) -> Option<String>;
    /// A card's face, so many pixels wide and high, from the canvas's corner; nothing for a card not known.
    fn card(&self, canvas: &Canvas, id: i32, size: (i32, i32));
}

/// A live picture for the camera's zone, so many pixels wide and high.
pub type Live<'a> = &'a dyn Fn(&Canvas, (f32, f32));

/// Everything a slide is drawn with besides the slide itself (`SlideContext`, and how `SlideView` is asked for).
#[derive(Clone, Copy)]
pub struct View<'a> {
    /// The presentation it is of.
    pub presentation: &'a Presentation,
    /// Its theme, with the person's own colours over it.
    pub theme: &'a Theme,
    /// The faces.
    pub faces: &'a SlideFaces,
    /// How glyphs are rasterised.
    pub raster: Raster,
    /// Its pictures and cards.
    pub shows: &'a dyn Shows,
    /// Drawn for whoever makes it: empty places say what will stand in them.
    pub editing: bool,
    /// Drawn as a finished picture (`final`): no empty camera panel and no guides.
    pub finished: bool,
    /// The camera's live picture, where there is one.
    pub camera: Option<Live<'a>>,
}

impl<'a> View<'a> {
    fn set(&self) -> Setting<'a> {
        Setting { faces: self.faces, theme: self.theme, raster: self.raster }
    }

    /// `groupColor`: a group's, through the palette the deck was drawn in.
    fn group_colour(&self, index: i32) -> Color {
        let palette = self.presentation.deck.as_ref().and_then(|deck| usize::try_from(deck.palette).ok());
        let palette = palette.and_then(|at| markers::PALETTES.get(at)).unwrap_or(&markers::PALETTES[0]);
        markers::hue(palette, index)
    }
}

/// One moment of a slide.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    /// The slide.
    pub slide: &'a Slide,
    /// Where the camera stands on it.
    pub zone: Option<&'a Box>,
    /// The room it leaves.
    pub stage: &'a Box,
    /// The deck's frame, for a slide of the deck.
    pub deck: Option<&'a StageFrame>,
    /// Each element's build state.
    pub state: &'a dyn Fn(&Element) -> ElementState,
    /// Elements left out: the one whose words are being written in place.
    pub hidden: &'a [String],
    /// How much of its background shows; none of it is drawn at nothing.
    pub ground: f32,
    /// How much of its elements shows.
    pub elements: f32,
}

/// What an element is at rest: shown, but the whole picture of a crossfade under the detail of it.
pub fn at_rest(slide: &Slide, e: &Element) -> ElementState {
    let under = e.kind == Element::IMAGE
        && e.group.is_some()
        && picture_detail::pair(slide, e).is_some_and(|pair| pair.first.id == e.id);
    if under { ElementState::HIDDEN } else { ElementState::SHOWN }
}

/// How many pixels a slide's unit is in a box of `w` by `h`, and where in it the slide's corner stands.
pub fn fitted(w: f32, h: f32) -> (f32, (f32, f32)) {
    let s = (w / Presentation::WIDTH).min(h / Presentation::HEIGHT).max(0.0001);
    let left = |room: f32, side: f32| kotlin_round((room - kotlin_round(side * s) as f32) / 2.0) as f32;
    (s, (left(w, Presentation::WIDTH), left(h, Presentation::HEIGHT)))
}

/// A box's size in whole pixels, as it is laid out.
fn pixels(b: &Box, s: f32) -> (f32, f32) {
    let side = |v: f32| kotlin_round(v * s).clamp(1, MAX_LAYOUT) as f32;
    (side(b.w), side(b.h))
}

/// `SlideView`: a slide in the middle of a box of `w` by `h` pixels, at sixteen by nine.
pub fn slide(canvas: &Canvas, view: &View<'_>, at: &Moment<'_>, (w, h): (f32, f32)) {
    let (s, corner) = fitted(w, h);
    let size = (kotlin_round(Presentation::WIDTH * s) as f32, kotlin_round(Presentation::HEIGHT * s) as f32);
    canvas.save();
    canvas.translate(corner);
    canvas.clip_rect(Rect::from_wh(size.0, size.1), None, true);
    if at.ground > 0.0 {
        cards::see_through(canvas, at.ground, size);
        background(canvas, view, at.slide, size);
        canvas.restore();
    }
    if let Some(frame) = at.deck {
        cards::deck_layer(canvas, view, frame, s);
    }
    if at.elements > 0.0 {
        cards::see_through(canvas, at.elements, size);
        for e in &at.slide.elements {
            let left_out = view.finished && (e.is_guide() || e.kind == Element::CAMERA && view.camera.is_none());
            if !left_out && !at.hidden.contains(&e.id) {
                element(canvas, view, e, at, s);
            }
        }
        canvas.restore();
    }
    if let Some(zone) = at.zone.filter(|_| !view.finished || view.camera.is_some()) {
        canvas.save();
        canvas.translate((kotlin_round(zone.x * s) as f32, kotlin_round(zone.y * s) as f32));
        camera::frame(canvas, view, &view.presentation.webcam, pixels(zone, s), s);
        canvas.restore();
    }
    canvas.restore();
}

/// `Background`: the slide's own, or the theme's.
fn background(canvas: &Canvas, view: &View<'_>, slide: &Slide, (w, h): (f32, f32)) {
    let whole = Rect::from_wh(w, h);
    let Some(fill) = &slide.background else {
        canvas.draw_rect(whole, &shapes::background(view.theme, w, h));
        return;
    };
    canvas.draw_rect(whole, &shapes::brush(fill, view.theme, w, h));
    if let Some(picture) = fill.media.as_deref().and_then(|name| view.shows.picture(name)) {
        pictures::cover(canvas, &picture, (w, h), &[], false);
        if fill.scrim > 0.0 {
            canvas.draw_rect(whole, &shapes::ink(shapes::faded(Color::BLACK, fill.scrim.min(0.9))));
        }
    }
}

/// `ElementView`: one element in its box, as its build has it.
fn element(canvas: &Canvas, view: &View<'_>, e: &Element, at: &Moment<'_>, s: f32) {
    let room = geometry::of(e, at.stage);
    let state = (at.state)(e);
    let alpha = state.alpha * e.opacity;
    if alpha <= 0.0 {
        return;
    }
    let (w, h) = pixels(&room, s);
    canvas.save();
    canvas.translate((kotlin_round(room.x * s) as f32, kotlin_round(room.y * s) as f32));
    canvas.translate((state.dx * s + w / 2.0, state.dy * s + h / 2.0));
    canvas.rotate(e.rotation + state.rotation, None);
    canvas.scale((state.scale, state.scale));
    canvas.translate((-w / 2.0, -h / 2.0));
    cards::see_through(canvas, alpha.min(1.0), (w, h));
    if state.glow > 0.01 {
        glow(canvas, view, (w, h), s, state.glow);
    }
    if state.clip < 1.0 {
        canvas.clip_rect(Rect::from_wh(w * state.clip, h), None, true);
    }
    match e.kind.as_str() {
        Element::IMAGE => pictures::image(canvas, view, e, (w, h), s),
        Element::CARD | Element::CARDS => cards::several(canvas, view, e, &room, s),
        Element::DECK => cards::element(canvas, view, e, &room, s),
        Element::CAMERA => camera::frame(canvas, view, &view.presentation.webcam, (w, h), s),
        Element::QR => {
            if let Some(code) = e.qr.as_deref().and_then(QrMatrix::of) {
                code.draw(canvas, Rect::from_wh(w, h));
            }
        }
        Element::TEXT | Element::SHAPE | Element::TABLE | Element::CHART | Element::STAT => {
            canvas.scale((s, s));
            on_paper(canvas, view, e, pixels(&room, 1.0), state.reveal);
        }
        _ if view.editing => camera::placeholder(canvas, view, (w, h), s, type_name(&e.kind)),
        _ => {}
    }
    canvas.restore();
    canvas.restore();
}

/// What is laid out in the slide's own units.
fn on_paper(canvas: &Canvas, view: &View<'_>, e: &Element, size: (f32, f32), reveal: f32) {
    match e.kind.as_str() {
        Element::TEXT => words::block(canvas, view.set(), e, size, reveal),
        Element::SHAPE => {
            shapes::shape(canvas, e, view.theme, size.0, size.1);
            let line = e.shape == Element::SHAPE_LINE || e.shape == Element::SHAPE_ARROW_LINE;
            if !e.paras.is_empty() && !line {
                words::words(canvas, view.set(), e, size, e.padding.max(24.0), reveal);
            }
        }
        Element::TABLE => figures::table(canvas, view, &e.table, size),
        Element::CHART => {
            if let Some(chart) = &e.chart {
                figures::chart(canvas, view, chart, size);
            }
        }
        _ => figures::number_block(canvas, view, e, size),
    }
}

/// The eye drawn to an element: a rule round it under a flat theme, a glow under any other.
fn glow(canvas: &Canvas, view: &View<'_>, (w, h): (f32, f32), s: f32, much: f32) {
    let pad = 18.0 * s;
    let accent = shapes::or(Some("@accent"), "#FFFFFF", view.theme);
    let whole = Rect::from_wh(w, h);
    if view.theme.flat {
        let edge = shapes::line(shapes::faded(accent, much), 5.0 * s);
        canvas.draw_rect(whole.with_outset((pad / 2.0, pad / 2.0)), &edge);
    } else {
        let round = Path::rect(whole.with_outset((pad, pad)), None);
        shapes::shadow(canvas, &round, shapes::faded(accent, 0.55 * much), 28.0 * s);
    }
}
