//! Cards on a slide (`CardsBlock`, `DeckElement`, `DeckLayer`, `drawNote`): in a row, a fan or a grid, and the whole deck on its
//! stage, lit, with its groups drawn round it and the note beside it.

use neue_core::kotlin;
use neue_core::kotlinx::Map;
use neue_core::layout::grid_fit;
use neue_core::present::present_model::{DeckFocus, Element};
use neue_core::present::stage::deck_stage::{self, StageFrame, StageNote};
use neue_core::present::stage::webcam_layout::Box;
use neue_core::present::themes::{self, slide_color};
use neue_kit::layout::kotlin_round;
use skia_safe::{Canvas, Color, Path, Rect};

use super::words::{Label, Room, fitted, role_look};
use super::{MAX_LAYOUT, View, shapes};

/// `CARD_RATIO`: a card's width by its height.
const RATIO: f32 = deck_stage::CARD_ASPECT;
/// What `map` has under `key`.
fn at<'a, K: PartialEq, V>(map: &'a Map<K, V>, key: &K) -> Option<&'a V> {
    map.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// Between two cards.
const GAP: f32 = 24.0;

/// `alpha` of everything drawn after, within a box of `w` by `h`: the canvas is to be restored after it.
pub fn see_through(canvas: &Canvas, alpha: f32, (w, h): (f32, f32)) {
    if alpha < 1.0 {
        canvas.save_layer_alpha_f(Some(Rect::from_wh(w, h)), alpha.max(0.0));
    } else {
        canvas.save();
    }
}

/// One card in `b` of the slide, turned by `tilt`, its place and size whole pixels as every card's are.
///
/// `how` is how it is turned, how much of it shows and how much larger it is drawn.
fn print(canvas: &Canvas, view: &View<'_>, id: i32, b: &Box, how: (f32, f32, f32), s: f32) {
    let (tilt, alpha, grow) = how;
    let whole = |v: f32| kotlin_round(v * s).clamp(1, MAX_LAYOUT);
    let (w, h) = (whole(b.w), whole(b.h));
    let size = (w as f32, h as f32);
    let middle = (size.0 / 2.0, size.1 / 2.0);
    canvas.save();
    canvas.translate((kotlin_round(b.x * s) as f32, kotlin_round(b.y * s) as f32));
    canvas.rotate(tilt, Some(middle.into()));
    canvas.translate(middle);
    canvas.scale((grow, grow));
    canvas.translate((-middle.0, -middle.1));
    see_through(canvas, alpha, size);
    match at(&view.presentation.card_media, &id).and_then(|name| view.shows.picture(name)) {
        Some(pinned) => super::pictures::cover(canvas, &pinned, size, &[], true),
        None => view.shows.card(canvas, id, (w, h)),
    }
    canvas.restore();
    canvas.restore();
}

/// Where `n` cards stand in `area` and how each is turned.
fn places(many: usize, area: &Box, layout: &str) -> Vec<(Box, f32)> {
    let count = many as f32;
    match layout {
        Element::CARDS_FAN => {
            let h = (area.h * 0.86).min(area.w / (1.0 + (count - 1.0) * 0.42) / RATIO);
            let w = h * RATIO;
            let step = if many > 1 { (w * 0.55).min((area.w - w) / (count - 1.0)) } else { 0.0 };
            let total = w + step * (count - 1.0);
            (0..many)
                .map(|i| {
                    let out = if many > 1 { i as f32 / (count - 1.0) - 0.5 } else { 0.0 };
                    let x = (area.w - total) / 2.0 + i as f32 * step;
                    (Box::new(x, (area.h - h) / 2.0 + out.abs() * h * 0.12, w, h), out * 24.0)
                })
                .collect()
        }
        Element::CARDS_GRID => {
            let of = i32::try_from(many).unwrap_or(i32::MAX);
            let fit = grid_fit::fit(of, (area.w, area.h), GAP, RATIO, (1, of));
            let cols = usize::try_from(fit.columns).unwrap_or(1).max(1);
            let rows = many.div_ceil(cols);
            let (across, down) = (cols as f32, rows as f32);
            let w = ((area.w - GAP * (across - 1.0)) / across).min((area.h - GAP * (down - 1.0)) / down * RATIO);
            let h = w / RATIO;
            let tall = down * h + (down - 1.0) * GAP;
            (0..many)
                .map(|i| {
                    let row = i / cols;
                    let here = if row + 1 == rows { many - row * cols } else { cols } as f32;
                    let left = (area.w - (here * w + (here - 1.0) * GAP)) / 2.0;
                    let y = (area.h - tall) / 2.0 + row as f32 * (h + GAP);
                    (Box::new(left + (i % cols) as f32 * (w + GAP), y, w, h), 0.0)
                })
                .collect()
        }
        _ => {
            let w = ((area.w - GAP * (count - 1.0)) / count).min(area.h * RATIO);
            let h = w / RATIO;
            let total = count * w + (count - 1.0) * GAP;
            let left = (area.w - total) / 2.0;
            (0..many).map(|i| (Box::new(left + i as f32 * (w + GAP), (area.h - h) / 2.0, w, h), 0.0)).collect()
        }
    }
}

/// `CardsBlock`: an element's cards in `room` of the slide, each under its name when they are to be named.
pub fn several(canvas: &Canvas, view: &View<'_>, e: &Element, room: &Box, s: f32) {
    let single = e.kind == Element::CARD;
    let ids = if single { &e.cards[..e.cards.len().min(1)] } else { &e.cards[..] };
    if ids.is_empty() {
        let words = if single { "Card" } else { "Cards" };
        return super::camera::placeholder(canvas, view, super::pixels(room, s), s, words);
    }
    let named = e.card_labels && !single;
    let area = Box::new(0.0, 0.0, room.w, room.h - if named { 52.0 } else { 0.0 });
    let at = if single { vec![(area.fitted(RATIO), 0.0)] } else { places(ids.len(), &area, &e.card_layout) };
    for (id, (b, tilt)) in ids.iter().zip(&at) {
        print(canvas, view, *id, b, (*tilt, 1.0, 1.0), s);
    }
    if !named {
        return;
    }
    canvas.save();
    canvas.scale((s, s));
    let look = role_look(Element::ROLE_CAPTION, view.theme);
    let colour = shapes::or(Some(look.color), "#888888", view.theme);
    for (id, (b, _)) in ids.iter().zip(&at) {
        let Some(name) = view.shows.name(*id) else { continue };
        let label = Label { middle: true, lines: Some(2), ..Label::new(&name, &look.font, 22.0, colour) };
        let said = view.set().label(&label, Room::Fixed(kotlin_round(b.w + GAP) as f32));
        said.paint(canvas, b.cx() - said.w / 2.0, area.bottom() + 8.0);
    }
    canvas.restore();
}

/// `DeckElement`: the deck in a box of one's own slide, what is talked about lit and the rest dimmed.
pub fn element(canvas: &Canvas, view: &View<'_>, e: &Element, room: &Box, s: f32) {
    let Some(deck) = view.presentation.deck.as_ref().filter(|deck| !deck.is_empty()) else {
        return super::camera::placeholder(canvas, view, super::pixels(room, s), s, "Deck");
    };
    let none = DeckFocus::new();
    let focus = e.focus.as_ref().unwrap_or(&none);
    let mut frame = deck_stage::whole(deck, &Box::new(0.0, 0.0, room.w, room.h), None, &focus.sections);
    if !focus.all && !focus.is_empty() {
        let lit = deck_stage::focused(deck, focus);
        for card in &mut frame.cards {
            if lit.contains(&card.key) {
                card.emphasis = 1.0;
            } else {
                card.alpha = view.theme.dim;
            }
        }
    }
    deck_layer(canvas, view, &frame, s);
}

fn boxed(r: Rect) -> Path {
    Path::rect(r, None)
}

/// `DeckLayer`: the deck on its stage. Under the cards the light, the lift and the groups' outlines; then every copy a real
/// card; then what is written over them.
pub fn deck_layer(canvas: &Canvas, view: &View<'_>, frame: &StageFrame, s: f32) {
    under(canvas, view, frame, s);
    for card in &frame.cards {
        if card.alpha > 0.005 {
            let (alpha, grow) = (card.alpha.min(1.0), 1.0 + 0.05 * card.emphasis);
            print(canvas, view, card.id, &card.place, (0.0, alpha, grow), s);
        }
    }
    canvas.save();
    canvas.scale((s, s));
    over(canvas, view, frame);
    canvas.restore();
}

fn under(canvas: &Canvas, view: &View<'_>, frame: &StageFrame, s: f32) {
    let theme = view.theme;
    let accent = shapes::or(Some("@accent"), "#FFFFFF", theme);
    let shown = shapes::highlight(theme);
    for card in frame.cards.iter().filter(|card| card.alpha > 0.01) {
        let b = &card.place;
        let r = Rect::new(b.x * s, b.y * s, b.right() * s, b.bottom() * s);
        let group = card.group.as_ref();
        let of = |g: &String| at(&frame.colors, g).copied();
        let lit = card.emphasis;
        if lit > 0.01 {
            let grow = 0.05 * lit / 2.0;
            let grown = r.with_outset((r.width() * grow, r.height() * grow));
            match shown {
                themes::HIGHLIGHT_OUTLINE => {
                    let edge = shapes::line(shapes::faded(accent, lit * card.alpha), 5.0 * s);
                    canvas.draw_rect(grown.with_outset((4.0 * s, 4.0 * s)), &edge);
                }
                themes::HIGHLIGHT_LIFT => {
                    let below = boxed(grown.with_offset((0.0, 14.0 * s * lit)));
                    let dark = shapes::faded(Color::BLACK, 0.55 * lit * card.alpha);
                    shapes::shadow(canvas, &below, dark, 26.0 * s);
                }
                _ => {
                    let tint = group.and_then(of).map_or(accent, |index| view.group_colour(index));
                    let round = boxed(grown.with_outset((10.0 * s, 10.0 * s)));
                    shapes::shadow(canvas, &round, shapes::faded(tint, 0.85 * lit * card.alpha), 30.0 * s);
                }
            }
        }
        let Some(group) = group.filter(|_| card.outer != 0) else { continue };
        let colour = shapes::faded(view.group_colour(of(group).unwrap_or(0)), card.alpha * 0.95);
        let line = shapes::line(colour, 4.0 * s);
        let o = r.with_outset((5.0 * s, 5.0 * s));
        let (nw, ne) = ((o.left, o.top), (o.right, o.top));
        let (sw, se) = ((o.left, o.bottom), (o.right, o.bottom));
        for (side, from, to) in [(1, nw, sw), (2, nw, ne), (4, ne, se), (8, sw, se)] {
            if card.outer & side != 0 {
                canvas.draw_line(from, to, &line);
            }
        }
    }
}

fn over(canvas: &Canvas, view: &View<'_>, frame: &StageFrame) {
    let theme = view.theme;
    for card in frame.cards.iter().filter(|card| card.badge > 1 && card.alpha > 0.05) {
        let b = &card.place;
        let words = format!("×{}", card.badge);
        let label = Label { bold: true, ..Label::new(&words, &theme.body_font, (b.w * 0.09).max(28.0), Color::WHITE) };
        let said = view.set().label(&label, Room::Free);
        let pad = 12.0;
        let (w, h) = (said.w + pad * 2.0, said.h + pad);
        canvas.save();
        canvas.translate((b.right() - w - 10.0, b.bottom() - h - 10.0));
        let corner = if theme.flat { 0.0 } else { 8.0 };
        let dark = shapes::ink(shapes::faded(Color::BLACK, 0.82 * card.alpha));
        canvas.draw_rrect(shapes::rounded(w, h, corner), &dark);
        said.paint(canvas, pad, pad / 2.0);
        canvas.restore();
    }
    for tab in frame.labels.iter().filter(|tab| tab.alpha > 0.02) {
        let (colour, b) = (view.group_colour(tab.color), &tab.place);
        let lettering = shapes::faded(reads_on(colour), tab.alpha);
        let size = (b.h * 0.62).clamp(12.0, 40.0);
        let label =
            Label { bold: true, lines: Some(1), cut: true, ..Label::new(&tab.text, &theme.body_font, size, lettering) };
        let said = view.set().label(&label, Room::UpTo(kotlin_round(b.w) as f32));
        let tall = b.h - 4.0;
        let ground = Rect::from_xywh(b.x - 5.0, b.y, said.w + 16.0, tall);
        canvas.draw_rect(ground, &shapes::ink(shapes::faded(colour, tab.alpha)));
        said.paint(canvas, b.x + 3.0, b.y + (tall - said.h) / 2.0);
    }
    if let Some(beside) = &frame.note {
        note(canvas, view, beside);
    }
}

/// `contrastOn`: black or white, whichever reads on `ground`.
pub fn reads_on(ground: Color) -> Color {
    let argb = i64::from(shapes::argb(ground));
    if slide_color::luminance(argb) > 0.45 { Color::BLACK } else { Color::WHITE }
}

/// `drawNote`: a panel of the theme's surface, its title and words fitted to it.
fn note(canvas: &Canvas, view: &View<'_>, note: &StageNote) {
    if kotlin::is_blank(&note.title) && kotlin::is_blank(&note.text) {
        return;
    }
    let (theme, b) = (view.theme, &note.place);
    let pad = 32.0;
    let inner = kotlin_round(b.w - pad * 2.0 - 10.0).clamp(1, super::MAX_MEASURE) as f32;
    let set = view.set();
    let build = |fit: f32| set.note(&note.title, &note.text, fit, inner);
    let (_, laid) = fitted(build, kotlin_round(b.h - pad * 2.0) as f32, true);
    let h = (laid.height() + pad * 2.0).min(b.h);
    canvas.save();
    canvas.translate((b.x, b.y + (b.h - h) / 2.0));
    let ground = shapes::faded(shapes::or(Some("@surface"), "#FFFFFF", theme), 0.92);
    canvas.draw_rrect(shapes::rounded(b.w, h, if theme.flat { 0.0 } else { 18.0 }), &shapes::ink(ground));
    let edge = shapes::ink(shapes::or(Some("@accent"), "#000000", theme));
    canvas.draw_rect(Rect::from_xywh(0.0, 18.0, 8.0, h - 36.0), &edge);
    laid.paint(canvas, pad + 10.0, pad);
    canvas.restore();
}
