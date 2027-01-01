//! The pictures on her gifts (`GiftInk.kt`): a card's face in foil and its back, the photograph of her and Ai, a thank-you
//! note's cover and her words inside. Each is drawn once and kept, for the solid it is laid on is drawn at every step.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::avatar::avatar_rig::AvatarRig;
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chessy::gifts::gift_catalog::{GiftItem, GiftKind};
use neue_core::ai::chessy::gifts::gift_meshes::GiftTex;
use neue_core::model::card::CardId;
use neue_core::motion::lean_pose::LeanPose;
use neue_kit::fonts::{MEDIUM, REGULAR};
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Rect, measure};
use neue_kit::text;
use neue_kit::tokens::TypeRole;
use skia_safe::font_style::Slant;
use skia_safe::textlayout::{ParagraphBuilder, ParagraphStyle, TextAlign, TextHeightBehavior};
use skia_safe::{Canvas, ClipOp, Color, FontStyle, Picture, PictureRecorder, Point};

use super::figure;
use super::gifts::{PINK, Printed, heart, pink};
use super::pen::{filled, line, sized};
use super::pictures::{self, Assets};
use crate::shell::App;
use crate::{ai_face, card_back, foil};

const NOTE: Color = Color::from_rgb(0xFF, 0xF8, 0xF0);
const NOTE_EDGE: Color = Color::from_rgb(0xE9, 0xD9, 0xC8);
const HAND: Color = Color::from_rgb(0x3A, 0x2F, 0x4A);
const SKY: Color = Color::from_rgb(0xED, 0xE4, 0xFF);

/// The front of a gift and its back, each where it has one.
#[derive(Clone, Default)]
pub(super) struct Faces {
    front: Option<Printed>,
    back: Option<Printed>,
    /// How many pixels wide the card's picture was that it was made from: 0 where none was here, or for what is no card.
    pub wide: i32,
}

impl Faces {
    /// The picture for a face.
    pub fn of(&self, tex: GiftTex) -> Option<Printed> {
        match tex {
            GiftTex::CardFront | GiftTex::Photo | GiftTex::NoteOut => self.front.clone(),
            GiftTex::CardBack | GiftTex::NoteIn => self.back.clone(),
        }
    }
}

/// What a gift's pictures depend on beside its card's own picture: which it is, in which ink and paper and how large, and whether she is
/// here.
type Key = (String, [u32; 2], u32, bool);

/// The pictures made so far, the newest look's alone.
#[derive(Default)]
pub(super) struct Prints(RefCell<HashMap<Key, Faces>>);

/// A colour as a number, for a key.
pub(super) fn argb(colour: Color) -> u32 {
    u32::from_be_bytes([colour.a(), colour.r(), colour.g(), colour.b()])
}

/// The most kept: every gift there is, and no more.
const MOST: usize = 160;

impl Prints {
    /// `item`'s pictures, made now if they were not.
    pub fn of(&self, kit: &Kit, app: &App, item: &GiftItem, all: Option<&Rc<Assets>>) -> Faces {
        // The small picture or the original, whichever is here: where the original is, nobody asks for the small one. Made again once a wider
        // one is, and kept though it is let go of meanwhile.
        let wide = if item.kind == GiftKind::Card { app.faces.width(item.passcode) } else { 0 };
        let key: Key =
            (item.id.clone(), [argb(kit.colors.ink), argb(kit.colors.paper)], kit.density.to_bits(), all.is_some());
        if let Some(kept) = self.0.borrow().get(&key).filter(|kept| kept.wide >= wide) {
            return kept.clone();
        }
        let made = Faces { wide, ..print(kit, app, item, all) };
        let mut kept = self.0.borrow_mut();
        kept.retain(|other, _| other.0 != key.0 && other.1 == key.1);
        if kept.len() >= MOST {
            *kept = HashMap::new();
        }
        kept.insert(key, made.clone());
        made
    }
}

/// `draws` recorded in a picture `wide` by `high` dp.
fn recorded(kit: &Kit, (wide, high): (f32, f32), draws: impl FnOnce(&Canvas, (f32, f32))) -> Option<Printed> {
    let size = (kit.px(wide) as f32, kit.px(high) as f32);
    let mut recorder = PictureRecorder::new();
    draws(recorder.begin_recording(sized(0.0, 0.0, size.0, size.1), false), size);
    recorder.finish_recording_as_picture(None).map(|picture| Printed { picture, size, photograph: None })
}

fn print(kit: &Kit, app: &App, item: &GiftItem, all: Option<&Rc<Assets>>) -> Faces {
    match item.kind {
        GiftKind::Card => {
            let card = app.builder.cards.by_id(CardId(item.passcode));
            let front = recorded(kit, (236.0, 344.0), |canvas, size| {
                let own = (size.0 as i32, size.1 as i32);
                if let Some(card) = card {
                    let face = foil::face(kit, &app.faces, card, own, Some(LeanPose::REST));
                    measure(&face, Constraints::fixed(own.0, own.1)).paint(canvas);
                    return;
                }
                canvas.draw_rect(sized(0.0, 0.0, size.0, size.1), &filled(kit.colors.paper));
                framed(canvas, size, kit.colors.ink, 2.0 * kit.density);
                let said = Hand { size: 14.0, high: None, medium: false, colour: kit.colors.ink, leans: false };
                let wide = size.0;
                write(canvas, kit, &item.name, said, wide, |tall| (0.0, (size.1 - tall) / 2.0));
            });
            let back = recorded(kit, (236.0, 344.0), |canvas, size| {
                card_back::back(1.0).draw(canvas, Rect { x: 0, y: 0, width: size.0 as i32, height: size.1 as i32 });
            });
            Faces { front, back, wide: 0 }
        }
        GiftKind::Photo => {
            let front = recorded(kit, PHOTOGRAPH, |canvas, size| photograph(canvas, kit, size, all.map(Rc::as_ref)));
            let again =
                all.map(|all| Rc::new(Photograph { kit: kit.clone(), all: all.clone(), made: RefCell::default() }));
            Faces { front: front.map(|front| Printed { photograph: again, ..front }), ..Faces::default() }
        }
        GiftKind::Note => Faces {
            front: recorded(kit, (212.0, 300.0), |canvas, size| cover(canvas, kit, size)),
            back: recorded(kit, (212.0, 300.0), |canvas, size| inside(canvas, kit, size, &item.words)),
            wide: 0,
        },
        GiftKind::Heart | GiftKind::Cupcake => Faces::default(),
    }
}

/// The photograph's size, in dp.
const PHOTOGRAPH: (f32, f32) = (252.0, 300.0);

/// The photograph as it is laid small: she is drawn in it from pictures made for that, or her lines break up. Drawn by a graphics
/// card, as Kotlin's is, the picture recorded once is sampled anew wherever it is laid.
pub(super) struct Photograph {
    kit: Kit,
    all: Rc<Assets>,
    /// By how small, in eighths of a halving.
    made: RefCell<HashMap<i32, Picture>>,
}

impl Photograph {
    /// How many sizes are kept: it turns, and is a little smaller for it.
    const MOST: usize = 12;

    /// It recorded to be laid `scale` times its size.
    pub fn laid(&self, scale: f32) -> Option<Picture> {
        // Seen from its edge there is nothing of it.
        let step = (scale.clamp(1.0 / 64.0, 1.0).log2() * pictures::STEPS).round() as i32;
        if let Some(made) = self.made.borrow().get(&step) {
            return Some(made.clone());
        }
        let small = (step as f32 / pictures::STEPS).exp2();
        let made = self.all.put_down_at(small, || {
            recorded(&self.kit, PHOTOGRAPH, |canvas, size| photograph(canvas, &self.kit, size, Some(&self.all)))
        })?;
        let mut kept = self.made.borrow_mut();
        if kept.len() >= Self::MOST {
            kept.clear();
        }
        kept.insert(step, made.picture.clone());
        Some(made.picture)
    }
}

/// A border inside a picture's edge.
fn framed(canvas: &Canvas, (w, h): (f32, f32), colour: Color, width: f32) {
    let half = width / 2.0;
    canvas.draw_rect(sized(half, half, w - width, h - width), &line(colour, width));
}

/// How she writes: how large, the line's height where it is said, medium or not, in what, and leaning as a hand does.
#[derive(Clone, Copy)]
struct Hand {
    size: f32,
    high: Option<f32>,
    medium: bool,
    colour: Color,
    leans: bool,
}

/// `words` written in the middle of `wide` pixels, where `stands` says for how tall they are. How tall they are.
fn write(
    canvas: &Canvas,
    kit: &Kit,
    words: &str,
    hand: Hand,
    wide: f32,
    stands: impl FnOnce(f32) -> (f32, f32),
) -> f32 {
    let role = TypeRole {
        font: if hand.medium { MEDIUM } else { REGULAR }.to_string(),
        weight: if hand.medium { 500 } else { 400 },
        size: hand.size,
        line_height: hand.high.unwrap_or(hand.size),
        letter_spacing_thousandths_of_em: 0.0,
    };
    let mut style = text::style(&role, hand.colour, kit.density, kit.raster);
    style.set_height_override(hand.high.is_some()).set_half_leading(false);
    if hand.leans {
        // The family has no italic: Skia leans its upright, as Compose lets it.
        let upright = style.font_style();
        style.set_font_style(FontStyle::new(upright.weight(), upright.width(), Slant::Italic));
    }
    let mut under = ParagraphStyle::new();
    under.set_text_align(TextAlign::Center);
    under.set_text_height_behavior(TextHeightBehavior::DisableAll).set_fake_missing_font_styles(true);
    let mut made = ParagraphBuilder::new(&under, kit.fonts.reaching().collection());
    made.push_style(&style);
    made.add_text(words);
    let mut made = made.build();
    made.layout(wide);
    let tall = made.height();
    let (x, y) = stands(tall);
    made.paint(canvas, (x, y));
    tall
}

/// The photograph's face: a selfie. Her face fills the frame, near the lens, tipped as one is held, cut off by the photograph's
/// edge; Ai is smaller over her shoulder, further back; a heart in the corner, "us" below.
fn photograph(canvas: &Canvas, kit: &Kit, (w, h): (f32, f32), all: Option<&Assets>) {
    let px = kit.density;
    canvas.draw_rect(sized(0.0, 0.0, w, h), &filled(Color::WHITE));
    let (margin, wide, high) = (14.0 * px, 224.0 * px, 214.0 * px);
    let saved = canvas.save();
    canvas.clip_rect(sized(margin, margin, wide, high), ClipOp::Intersect, true);
    canvas.translate((margin, margin));
    canvas.draw_rect(sized(0.0, 0.0, wide, high), &filled(SKY));
    // Ai, behind her.
    let mut ai = AvatarRig::new(false, 7, false);
    ai.show(Expression::Delighted);
    let delighted = ai.step(0.4, f32::NAN, f32::NAN, 0.0).clone();
    let side = 70.0 * px;
    let there = canvas.save();
    canvas.translate((wide - 14.0 * px - side, 22.0 * px));
    canvas.rotate(8.0, Some(Point::new(side / 2.0, side / 2.0)));
    canvas.save_layer_alpha_f(sized(0.0, 0.0, side, side), 0.92);
    ai_face::draw(canvas, (side, side), &delighted, false);
    canvas.restore_to_count(there);
    // Her, close to the lens.
    if let Some(all) = all {
        let own = 236.0 * px;
        let here = canvas.save();
        canvas.translate(((wide * 0.42 - own * 0.5).trunc(), (high * 0.64 - own * 0.46).trunc()));
        canvas.rotate(-9.0, Some(Point::new(own / 2.0, own / 2.0)));
        figure::still(canvas, own, all, Expression::Wink, false);
        canvas.restore_to_count(here);
    }
    canvas.draw_path(&heart(Point::new(wide * 0.88, high * 0.86), wide * 0.065), &pink());
    canvas.restore_to_count(saved);
    let us = Hand { size: 22.0, high: None, medium: false, colour: HAND, leans: true };
    write(canvas, kit, "us \u{2661}", us, w, |_| (0.0, margin + high + 18.0 * px));
}

/// A note's cover: "Thank you" in her hand and a heart.
fn cover(canvas: &Canvas, kit: &Kit, (w, h): (f32, f32)) {
    let px = kit.density;
    canvas.draw_rect(sized(0.0, 0.0, w, h), &filled(NOTE));
    framed(canvas, (w, h), NOTE_EDGE, px);
    let hand = Hand { size: 30.0, high: None, medium: true, colour: HAND, leans: true };
    let side = 64.0 * px;
    let mut top = 0.0;
    write(canvas, kit, "Thank you", hand, w, |tall| {
        top = (h - side - 14.0 * px - tall) / 2.0;
        (0.0, top + side + 14.0 * px)
    });
    canvas.draw_path(&heart(Point::new(w / 2.0, top + side / 2.0), side * 0.42), &pink());
}

/// Inside it: her words, signed.
fn inside(canvas: &Canvas, kit: &Kit, (w, h): (f32, f32), words: &str) {
    let px = kit.density;
    canvas.draw_rect(sized(0.0, 0.0, w, h), &filled(NOTE));
    framed(canvas, (w, h), NOTE_EDGE, px);
    let (pad, gap) = (20.0 * px, 16.0 * px);
    let hers = Hand { size: 21.0, high: Some(28.0), medium: false, colour: HAND, leans: true };
    let signed = Hand { size: 15.0, high: None, medium: false, colour: PINK, leans: false };
    let name = "\u{2014} Chessy \u{e05}^\u{2022}\u{fecc}\u{2022}^\u{e05}";
    // How tall each is first, for both stand in the middle together.
    let mut probe = PictureRecorder::new();
    let away = probe.begin_recording(sized(0.0, 0.0, w, h), false);
    let wide = w - pad * 2.0;
    let tall =
        [write(away, kit, words, hers, wide, |_| (0.0, 0.0)), write(away, kit, name, signed, wide, |_| (0.0, 0.0))];
    let top = (h - tall[0] - gap - tall[1]) / 2.0;
    write(canvas, kit, words, hers, wide, |_| (pad, top));
    write(canvas, kit, name, signed, wide, |_| (pad, top + tall[0] + gap));
}

#[cfg(test)]
mod tests {
    use neue_kit::fonts::Fonts;
    use neue_kit::tokens::{Look, tokens};
    use skia_safe::{Matrix, surfaces};

    use super::*;

    /// `picture` put down `scale` times its size, in pixels.
    fn put(picture: &Picture, scale: f32) -> (i32, i32, Vec<[f64; 3]>) {
        let (w, h) = ((PHOTOGRAPH.0 * scale) as i32, (PHOTOGRAPH.1 * scale) as i32);
        let mut surface = surfaces::raster_n32_premul((w, h)).expect("a surface");
        surface.canvas().clear(Color::WHITE).draw_picture(picture, Some(&Matrix::scale((scale, scale))), None);
        let pixels = surface.peek_pixels().expect("its pixels");
        let at = |x, y| {
            let c = pixels.get_color((x, y));
            [c.r(), c.g(), c.b()].map(f64::from)
        };
        (w, h, (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect())
    }

    /// Where a card's original is on the disk nobody asks for its small picture: what a gift shows is whichever is here, the wider once it
    /// comes, and it stays when the picture is let go of (B1762).
    #[test]
    fn a_gifts_card_wears_whichever_picture_is_here() {
        let pool = neue_core::duel::effects::fx_ref::cards();
        let card = pool[0].id.0;
        let builder = crate::builder::BuilderState::new(
            pool,
            neue_core::model::deck::Deck::default(),
            "",
            neue_core::deck::deck_groups_codec::StoredGroups::default(),
            "2026-12-15",
        );
        let (faces, _dir) = crate::faces::tests::from_a_library();
        let mut app = App::new(builder, faces);
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        let gift = GiftItem {
            id: "card".into(),
            kind: GiftKind::Card,
            name: "Made-up".into(),
            description: String::new(),
            give: String::new(),
            weight: 1.0,
            passcode: card,
            words: String::new(),
            tier: 0,
        };
        let prints = Prints::default();
        let shows = |app: &App| {
            let front = prints.of(&kit, app, &gift, None).of(GiftTex::CardFront).expect("a front");
            let mut surface = surfaces::raster_n32_premul((236, 344)).expect("a surface");
            surface.canvas().clear(Color::WHITE).draw_picture(&front.picture, None, None);
            let c = surface.peek_pixels().expect("its pixels").get_color((118, 172));
            // The foil lies over it, so by what there is most of.
            if c.r() > c.g() && c.r() > c.b() {
                "red"
            } else if c.b() > c.g() && c.b() > c.r() {
                "blue"
            } else {
                "none"
            }
        };
        let plain = |colour: Color, width: i32| {
            let mut surface = surfaces::raster_n32_premul((width, width * 1185 / 813)).expect("a surface");
            surface.canvas().clear(colour);
            surface.image_snapshot()
        };
        assert_eq!(shows(&app), "none");
        app.faces.put_sharp(card, 192, Some(plain(Color::RED, 192)));
        assert_eq!(shows(&app), "red", "the original alone");
        app.faces.put_sharp(card, 512, Some(plain(Color::BLUE, 512)));
        assert_eq!(shows(&app), "blue", "a wider one");
        app.faces.renewed(card);
        assert_eq!((app.faces.width(card), shows(&app)), (0, "blue"), "kept as it was");
    }

    #[test]
    fn she_is_whole_in_a_photograph_laid_small() {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        let all = Rc::new(Assets::read().expect("her pictures"));
        let photo = Photograph { kit, all, made: RefCell::default() };
        let large = photo.laid(1.0).expect("a picture");
        let (wide, _, points) = put(&large, 1.0);
        // As large as in the drawer, about: a quarter.
        let far = |picture: &Picture| {
            let (w, h, small) = put(picture, 0.25);
            let off = |x: i32, y: i32| {
                let own = small[(y * w + x) as usize];
                (0..3).any(|c| {
                    let from = (0..16).map(|i| points[((y * 4 + i / 4) * wide + x * 4 + i % 4) as usize][c]);
                    (from.sum::<f64>() / 16.0 - own[c]).abs() > 48.0
                })
            };
            (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| off(*x, *y)).count()
        };
        let (small, rough) = (far(&photo.laid(0.25).expect("a picture")), far(&large));
        assert!(small * 3 < rough, "{small} pixels are far off, and {rough} of the one drawn to be large");
        // One a size, and no more of them than are kept.
        for step in 0..200 {
            photo.laid(step as f32 / 200.0).expect("a picture");
            assert!(photo.made.borrow().len() <= Photograph::MOST);
        }
    }
}
