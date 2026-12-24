//! What an audience sees at one moment (`StageView`): the slide leaving and the one arriving through its transition, the builds,
//! the deck gliding, the whole deck, the pen, the laser, and a blank screen.

use neue_core::present::play::builds::ElementState;
use neue_core::present::play::morph::{self, Partner};
use neue_core::present::play::present_show;
use neue_core::present::present_model::{Element, Presentation, Slide, Transition};
use neue_core::present::stage::webcam_layout;
use skia_safe::{Canvas, Color, Rect};

use super::{Moment, View, camera, cards, shapes, slide};
use crate::present::show::{Blank, Playing};

/// How much of the whole deck has to be out before the slide's own gives way to it.
const OUT: f32 = 0.001;

/// `StageView`, in a window of `w` by `h` pixels at `time`, over black.
pub fn stage(canvas: &Canvas, view: &View<'_>, at: &Playing, time: i64, (w, h): (f32, f32)) {
    let whole = Rect::from_wh(w, h);
    canvas.draw_rect(whole, &shapes::ink(Color::BLACK));
    if let Some(blank) = at.blank {
        canvas.draw_rect(whole, &shapes::ink(if blank == Blank::White { Color::WHITE } else { Color::BLACK }));
        return;
    }
    let Some(on) = at.slide() else { return };
    let out = at.overview_amount(time);
    if out < 1.0 {
        slides(canvas, view, at, on, (time, out), (w, h));
    }
    if at.of.deck.is_some() && out > OUT {
        whole_deck(canvas, view, at, out, (w, h));
    }
    let (s, corner) = scale(w, h);
    canvas.save();
    canvas.translate(corner);
    camera::pen(canvas, view.theme, &at.ink, s);
    if let Some(point) = at.laser_at.filter(|_| at.laser) {
        camera::laser(canvas, view.theme, point, s);
    }
    canvas.restore();
}

/// How many pixels a slide's unit is in a window of `w` by `h`, and where the slide's corner stands.
pub fn scale(w: f32, h: f32) -> (f32, (f32, f32)) {
    let s = (w / Presentation::WIDTH).min(h / Presentation::HEIGHT);
    (s, ((w - Presentation::WIDTH * s) / 2.0, (h - Presentation::HEIGHT * s) / 2.0))
}

/// The slide leaving, while it still does, and the one arriving over it.
fn slides(canvas: &Canvas, view: &View<'_>, at: &Playing, on: &Slide, (time, out): (i64, f32), size: (f32, f32)) {
    let show = &at.show;
    let (arrived, now) = (at.arrived(time), at.cursor.slide);
    let transition = &on.transition;
    let left = at.left();
    let morphs = transition.kind == Transition::MORPH;
    let partners = match left.filter(|_| morphs && arrived < 1.0) {
        Some((i, leaving)) => morph::pairs(leaving, &show.stage(i), on, &show.stage(now)),
        None => Vec::new(),
    };
    if let Some((i, leaving)) = left.filter(|_| arrived < 1.0) {
        let (zone, room) = (show.zone(i), show.stage(i));
        let state = |e: &Element| match (morphs, partners.iter().any(|p| p.from == e.id)) {
            (false, _) => ElementState::SHOWN,
            (true, true) => ElementState::HIDDEN,
            (true, false) => ElementState { alpha: 1.0 - arrived, ..ElementState::SHOWN },
        };
        let leaves = Moment {
            slide: leaving,
            zone: zone.as_ref(),
            stage: &room,
            deck: None,
            state: &state,
            hidden: &[],
            ground: 1.0,
            elements: 1.0,
        };
        canvas.save();
        leaving_by(canvas, transition, arrived, size);
        slide(canvas, view, &leaves, size);
        canvas.restore();
        canvas.restore();
    }
    let told = on.deck.is_some() || left.is_some_and(|(_, leaving)| leaving.deck.is_some());
    let frame = (told && out <= OUT).then(|| {
        let to = show.deck_frame(now, false);
        match left {
            Some((i, _)) => present_show::between(show.deck_frame(i, false).as_deref(), to.as_deref(), arrived),
            None => to.as_deref().cloned().unwrap_or_default(),
        }
    });
    let glides = at.glides();
    let state = |e: &Element| arriving(at.state(e, time), partners.iter().find(|p| p.to == e.id), (morphs, arrived));
    let fades = glides || transition.kind == Transition::FADE;
    let (zone, room) = (show.zone(now), show.stage(now));
    let coming = Moment {
        slide: on,
        zone: zone.as_ref(),
        stage: &room,
        deck: frame.as_ref(),
        state: &state,
        hidden: &[],
        ground: if fades || morphs { arrived } else { 1.0 },
        elements: if fades && !morphs { arrived } else { 1.0 },
    };
    canvas.save();
    if glides {
        canvas.save();
    } else {
        arriving_by(canvas, transition, arrived, size);
    }
    slide(canvas, view, &coming, size);
    canvas.restore();
    canvas.restore();
}

/// How an element stands on a slide arriving `arrived` of the way: in a morph from where its partner was, or fading in with none.
fn arriving(built: ElementState, partner: Option<&Partner>, (morphs, arrived): (bool, f32)) -> ElementState {
    match partner {
        _ if !morphs => built,
        None => ElementState { alpha: built.alpha * arrived, ..built },
        Some(partner) => {
            let t = morph::travel(partner, arrived);
            ElementState { dx: built.dx + t.dx, dy: built.dy + t.dy, scale: built.scale * t.scale, ..built }
        }
    }
}

/// The canvas moved, and a layer begun, for a slide drawn at `alpha` and `scale` of itself round the window's middle.
fn seen_at(canvas: &Canvas, alpha: f32, scale: f32, (w, h): (f32, f32)) {
    canvas.translate((w / 2.0, h / 2.0));
    canvas.scale((scale, scale));
    canvas.translate((-w / 2.0, -h / 2.0));
    cards::see_through(canvas, alpha, (w, h));
}

/// Moved by so much of the window.
fn moved_by(canvas: &Canvas, dx: f32, dy: f32) {
    canvas.translate((dx, dy));
    canvas.save();
}

/// `applyLeaving`: leaves one more state on the canvas than it found.
fn leaving_by(canvas: &Canvas, t: &Transition, p: f32, (w, h): (f32, f32)) {
    match (t.kind.as_str(), t.direction.as_str()) {
        (Transition::PUSH, Transition::RIGHT) => moved_by(canvas, w * p, 0.0),
        (Transition::PUSH, Transition::UP) => moved_by(canvas, 0.0, -h * p),
        (Transition::PUSH, Transition::DOWN) => moved_by(canvas, 0.0, h * p),
        (Transition::PUSH, _) => moved_by(canvas, -w * p, 0.0),
        (Transition::ZOOM, _) => seen_at(canvas, 1.0 - p, 1.0 + 0.08 * p, (w, h)),
        _ => _ = canvas.save(),
    }
}

/// `applyArriving`, likewise.
fn arriving_by(canvas: &Canvas, t: &Transition, p: f32, (w, h): (f32, f32)) {
    let still = 1.0 - p;
    match (t.kind.as_str(), t.direction.as_str()) {
        (Transition::PUSH | Transition::COVER, Transition::RIGHT) => moved_by(canvas, -w * still, 0.0),
        (Transition::PUSH | Transition::COVER, Transition::UP) => moved_by(canvas, 0.0, h * still),
        (Transition::PUSH | Transition::COVER, Transition::DOWN) => moved_by(canvas, 0.0, -h * still),
        (Transition::PUSH | Transition::COVER, _) => moved_by(canvas, w * still, 0.0),
        (Transition::ZOOM, _) => seen_at(canvas, p, 0.88 + 0.12 * p, (w, h)),
        _ => _ = canvas.save(),
    }
}

/// `OverviewLayer`: the theme's background coming up over the slide, and the cards gliding out to the whole deck. The camera stays
/// where it is: whoever talks is still talking.
fn whole_deck(canvas: &Canvas, view: &View<'_>, at: &Playing, out: f32, size: (f32, f32)) {
    camera::veil(canvas, view.theme, size, out);
    let now = at.cursor.slide;
    let (from, to) = (at.show.deck_frame(now, false), at.show.deck_frame(now, true));
    let frame = present_show::between(from.as_deref(), to.as_deref(), out);
    let (zone, safe, empty) = (at.show.zone(now), webcam_layout::safe(), Slide::new("overview"));
    let moment = Moment {
        slide: &empty,
        zone: zone.as_ref(),
        stage: &safe,
        deck: Some(&frame),
        state: &|_| ElementState::SHOWN,
        hidden: &[],
        ground: 0.0,
        elements: 0.0,
    };
    slide(canvas, view, &moment, size);
}
