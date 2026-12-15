//! A card's face as `NeueCard` draws it (`table/.../cards/NeueCard.kt`): the faint ink behind it, its picture decoded as
//! Coil decodes the small render for the box and drawn `ContentScale.Fit` with Compose's default filter, the copy count
//! a paper block with an ink edge in the bottom corner, and the whole face at a third of its strength when every copy is
//! in the deck. The face is content, not chrome: Neue UI's law names this file for the boxes it draws.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::model::card::Card;
use neue_core::model::deck::DeckSection;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node, Painter, Rect};
use skia_safe::canvas::SrcRectConstraint;
use skia_safe::{
    AlphaType, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode, Paint, PaintStyle, SamplingOptions, surfaces,
};

use crate::decode;

/// How strong a face is drawn whose copies are all in the deck (`alpha(if (dimmed) 0.35f else 1f)`).
pub const DIMMED: f32 = 0.35;

/// `SELECT_RAISE`: how much larger a selected card stands than its neighbours.
pub const SELECT_RAISE: f32 = 0.05;

/// The selection's mark: a line of ink this wide (`2.dp`), its middle this far outside the card's edge (`4.dp` and half
/// the line).
const SELECTED_LINE: f32 = 2.0;
const SELECTED_OUT: f32 = 4.0;

/// The room round a corner mark and either side of its words (`padding(3.dp)`).
const MARK_INSET: f32 = 3.0;

/// Where a face is drawn, as Compose keeps a box's state from one frame to the next: a pool cell by its card (the grid's
/// key), a deck cell by its section, its card and which copy of it it is (`key(id, copy)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// A pool cell, by passcode.
    Pool(i32),
    /// A deck cell: its section, its passcode and which copy, 0 for the first.
    Deck(DeckSection, i32, usize),
    /// The side column's card, whichever it reads.
    Inspector,
}

/// The card pictures, by passcode: each as its file decodes, each decode Coil would hand a box, kept once made, and how
/// wide each box has been drawn (`reach`, which only rises: a box drawn smaller keeps its sharper decode).
#[derive(Default)]
pub struct Faces {
    originals: HashMap<i32, Image>,
    decodes: RefCell<HashMap<(i32, i32), Image>>,
    reach: RefCell<Vec<(Slot, i32)>>,
}

impl Faces {
    /// No pictures.
    pub fn new() -> Self {
        Faces::default()
    }

    /// The picture for `passcode`, from its file's bytes (PNG or JPEG).
    pub fn add(&mut self, passcode: i32, encoded: &[u8]) -> Result<(), String> {
        let image = Image::from_encoded(Data::new_copy(encoded))
            .ok_or_else(|| format!("the picture of {passcode} does not decode"))?;
        // Decoded now, once, rather than at every draw of a lazy picture.
        let image =
            image.make_raster_image(None, None).ok_or_else(|| format!("the picture of {passcode} has no pixels"))?;
        self.originals.insert(passcode, image);
        Ok(())
    }

    /// Whether there is a picture for `passcode`.
    pub fn has(&self, passcode: i32) -> bool {
        self.originals.contains_key(&passcode)
    }

    /// The bitmap Coil hands a card drawn `drawn` pixels wide in `slot`: the small render asked for at `DecodeSize`'s
    /// width for the widest the slot has been drawn and the card's height, scaled down by Skia's nearest pixel when it is
    /// larger than that, as `makeFromImage` does.
    pub fn decoded(&self, slot: Slot, passcode: i32, drawn: i32) -> Option<Image> {
        let original = self.originals.get(&passcode)?;
        let reach = {
            let mut reaches = self.reach.borrow_mut();
            let at = reaches.iter().position(|(s, _)| *s == slot).unwrap_or_else(|| {
                reaches.push((slot, 0));
                reaches.len() - 1
            });
            let reach = decode::width(drawn, reaches[at].1, 0);
            reaches[at].1 = reach;
            reach
        };
        let asked = decode::width(reach, 0, decode::SMALL_WIDTH);
        if let Some(image) = self.decodes.borrow().get(&(passcode, asked)) {
            return Some(image.clone());
        }
        let source = (original.width(), original.height());
        let (width, height) = decode::bitmap(source, (asked, decode::height(asked)));
        let image = if (width, height) == source {
            original.clone()
        } else {
            let info = ImageInfo::new((width, height), ColorType::N32, AlphaType::Premul, None);
            let mut surface = surfaces::raster(&info, None, None)?;
            let src = skia_safe::Rect::from_iwh(source.0, source.1);
            let dst = skia_safe::Rect::from_iwh(width, height);
            surface.canvas().draw_image_rect_with_sampling_options(
                original,
                Some((&src, SrcRectConstraint::Strict)),
                dst,
                SamplingOptions::new(FilterMode::Nearest, MipmapMode::None),
                &Paint::default(),
            );
            surface.image_snapshot()
        };
        self.decodes.borrow_mut().insert((passcode, asked), image.clone());
        Some(image)
    }
}

/// What a face shows besides its picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shown {
    /// Copies of it in the deck, said in the corner when there are any (the pool's cards).
    pub copies: usize,
    /// Whether every copy it may have is in the deck.
    pub dimmed: bool,
    /// Whether it is the card selected in the deck: raised over its neighbours and framed outside its edge.
    pub selected: bool,
    /// Whether the pointer is over it: ringed in ink inside its edge, unless it is selected.
    pub hovered: bool,
}

/// `card`'s face in `slot` as a node `width` × `height` pixels, read as the card's name.
pub fn face(kit: &Kit, faces: &Faces, slot: Slot, card: &Card, width: i32, height: i32, shown: Shown) -> Node {
    let picture = faces.decoded(slot, card.id.0, width);
    let ground = kit.colors.ink06;
    let draw = Painter(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_color(ground);
        canvas.draw_rect(skia_rect(bounds), &paint);
        if let Some(picture) = &picture {
            let (x, y, w, h) = decode::fitted((picture.width(), picture.height()), (bounds.width, bounds.height));
            let src = skia_safe::Rect::from_iwh(picture.width(), picture.height());
            let dst = skia_safe::Rect::from_xywh((bounds.x + x) as f32, (bounds.y + y) as f32, w as f32, h as f32);
            canvas.draw_image_rect_with_sampling_options(
                picture,
                Some((&src, SrcRectConstraint::Strict)),
                dst,
                // Compose's default, `FilterQuality.Low`: bilinear, no mipmaps.
                SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
                &Paint::default(),
            );
        }
    }));
    let mut marks = Vec::new();
    if shown.copies > 0 {
        marks.push(copies(kit, shown.copies));
    }
    // Rings are drawn last and inside the card, so they never change its size: over everything on it.
    if shown.hovered && !shown.selected {
        marks.push(Node::space().with(Modifier::FillMaxSize).with(Modifier::Draw(ring(kit))));
    }
    let mut chain = vec![Modifier::Width(width), Modifier::Height(height), Modifier::Describes(card.name.clone())];
    if shown.selected {
        // The card's layer, raised about its middle: the picture is read where it is drawn, and the frame drawn with it.
        chain.push(Modifier::Scale(1.0 + SELECT_RAISE));
        chain.push(Modifier::Draw(frame(kit)));
        chain.push(Modifier::Describes(card.name.clone()));
    }
    if shown.dimmed {
        chain.push(Modifier::Alpha(DIMMED));
    }
    chain.extend([Modifier::Draw(draw), Modifier::Clip]);
    Node::stack((Bias::END, Bias::END), marks).outside(chain)
}

/// A face named as a pointer finds it: inside its layer, so a raised card is hit where it is drawn, as Compose tests a
/// pointer through a layer's scale; else the whole face.
pub fn targeted(mut face: Node, name: String) -> Node {
    let at = face.modifiers.iter().position(|m| matches!(m, Modifier::Scale(_))).map_or(0, |i| i + 1);
    face.modifiers.insert(at, Modifier::Named(name));
    face
}

/// The hover's ring: one line of ink a dp wide just inside the card's edge.
fn ring(kit: &Kit) -> Painter {
    let (ink, w) = (kit.colors.ink, kit.density);
    Painter(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_color(ink);
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(w);
        let r = skia_rect(bounds);
        canvas.draw_rect(
            skia_safe::Rect::new(r.left + w / 2.0, r.top + w / 2.0, r.right - w / 2.0, r.bottom - w / 2.0),
            &paint,
        );
    }))
}

/// The selection's mark (`drawWithContent`, NEUE-UI §12): one line of ink outside the card's edge, all the way round.
fn frame(kit: &Kit) -> Painter {
    let ink = kit.colors.ink;
    let (line, out) = (kit.density * SELECTED_LINE, kit.density * SELECTED_OUT + kit.density * SELECTED_LINE / 2.0);
    Painter(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_color(ink);
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(line);
        let r = skia_rect(bounds);
        canvas.draw_rect(skia_safe::Rect::new(r.left - out, r.top - out, r.right + out, r.bottom + out), &paint);
    }))
}

/// The copy count, `×3`: Label ink in a paper block with an ink edge a pixel wide, 3 dp in from the corner and 3 dp
/// either side of its words.
fn copies(kit: &Kit, count: usize) -> Node {
    let (paper, ink) = (kit.colors.paper, kit.colors.ink);
    let edge = kit.px(1.0);
    let block = Painter(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_color(paper);
        canvas.draw_rect(skia_rect(bounds), &paint);
        // `border(1.dp, ink)`: a stroke its own width wide, inside the box's edge.
        let half = edge as f32 / 2.0;
        let mut line = Paint::default();
        line.set_color(ink);
        line.set_anti_alias(true);
        line.set_style(PaintStyle::Stroke);
        line.set_stroke_width(edge as f32);
        let r = skia_rect(bounds);
        canvas.draw_rect(skia_safe::Rect::new(r.left + half, r.top + half, r.right - half, r.bottom - half), &line);
    }));
    let inset = kit.px(MARK_INSET);
    kit.label(&format!("\u{d7}{count}"), false).outside(vec![
        Modifier::Padding(inset, inset, inset, inset),
        Modifier::Draw(block),
        Modifier::Padding(inset, 0, inset, 0),
    ])
}

fn skia_rect(r: Rect) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32)
}
