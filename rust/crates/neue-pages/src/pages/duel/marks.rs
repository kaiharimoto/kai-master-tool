//! The duel's marks (`DuelTable.kt`'s frames, arrows and rings, `CardMarks.kt`): what is drawn on the play surface and on its
//! cards, never on chrome, so this one file is named for them in the look's law.

use std::rc::Rc;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::text::position_glyphs;
use neue_core::layout::slot::Slot;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Along, Bias, Modifier, Node, Painter, Rect};
use skia_safe::textlayout::TextAlign;
use skia_safe::{Canvas, ClipOp, Color, Paint, PaintCap, PaintStyle, PathBuilder, PathEffect};

use crate::faces::skia_rect;

/// A battle plate's other number, and its stroke, on ink.
const QUIET_ON_INK: f32 = 0.6;
/// The same where paper is Material's grey.
const QUIET_ON_GREY: f32 = 0.7;
/// The quiet is over this only at High contrast.
const HIGH: u8 = 0xB0;
/// A token's face narrower than this says its name in Label, dp.
const SMALL_FACE: f32 = 72.0;

/// A line drawn from one point of the table to another, in pixels, and how it is drawn: the paper under it, its own width
/// and its head's, in dp, and half the head's angle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shaft {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub under: f32,
    pub line: f32,
    pub head: f32,
    pub half: f32,
}

fn stroke(colour: Color, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint
}

/// Outlines a dp wide at exact places, in pixels from the box's own corner: every zone and pile of the table.
pub(super) fn outlines(kit: &Kit, boxes: Vec<[f32; 4]>) -> Painter {
    let line = stroke(kit.colors.quiet, kit.density);
    let made = ("outlines", kit.colors.quiet, kit.density, boxes.clone());
    Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        for [x, y, w, h] in &boxes {
            canvas.draw_rect(skia_safe::Rect::from_xywh(at.x as f32 + x, at.y as f32 + y, *w, *h), &line);
        }
    }))
    .made_from(made)
}

/// `Modifier.border(width, colour)`: a stroke its own width wide inside the box's edge.
pub(super) fn border(kit: &Kit, width: f32, colour: Color) -> Modifier {
    let line = (width * kit.density).ceil();
    let paint = stroke(colour, line);
    Modifier::Draw(
        Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
            let (r, half) = (skia_rect(at), line / 2.0);
            canvas
                .draw_rect(skia_safe::Rect::new(r.left + half, r.top + half, r.right - half, r.bottom - half), &paint);
        }))
        .made_from(("border", colour, line)),
    )
}

/// A block of one colour behind what stands on a card.
pub(super) fn block(colour: Color) -> Modifier {
    Modifier::Draw(
        Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
            let mut paint = Paint::default();
            paint.set_color(colour);
            canvas.draw_rect(skia_rect(at), &paint);
        }))
        .made_from(("block", colour)),
    )
}

/// The table's arrows: ink over a paper edge, so they read on any art, each with its head at what it points at.
pub(super) fn arrows(kit: &Kit, shafts: Vec<Shaft>) -> Painter {
    let (ink, paper, density) = (kit.colors.ink, kit.colors.paper, kit.density);
    let made = ("arrows", ink, paper, density, shafts.clone());
    Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        let on = |p: (f32, f32)| (at.x as f32 + p.0, at.y as f32 + p.1);
        for s in &shafts {
            let (from, to) = (on(s.from), on(s.to));
            canvas.draw_line(from, to, &stroke(paper, s.under * density));
            canvas.draw_line(from, to, &stroke(ink, s.line * density));
            let (angle, head) = ((to.1 - from.1).atan2(to.0 - from.0), s.head * density);
            let wing = |turn: f32| (to.0 - head * (angle + turn).cos(), to.1 - head * (angle + turn).sin());
            let mut path = PathBuilder::new();
            path.move_to(to);
            path.line_to(wing(-s.half));
            path.line_to(wing(s.half));
            path.close();
            let mut fill = Paint::default();
            fill.set_anti_alias(true);
            fill.set_color(ink);
            canvas.draw_path(&path.detach(), &fill);
        }
    }))
    .made_from(made)
}

/// How a dashed line on the table is broken, dp on and off.
const DASHES: [f32; 2] = [6.0, 4.0];

/// A slot grown by `by` dp each way, in the canvas's own pixels.
fn grown(kit_density: f32, at: Rect, slot: &Slot, by: f32) -> skia_safe::Rect {
    let r = slot.inflated(by);
    let d = kit_density;
    let (x, y) = (at.x as f32, at.y as f32);
    skia_safe::Rect::new(x + r.left * d, y + r.top * d, x + r.right() * d, y + r.bottom() * d)
}

/// A line broken as `dashes` say, dp.
fn dashed(mut line: Paint, dashes: [f32; 2], density: f32) -> Paint {
    line.set_path_effect(PathEffect::dash(&dashes.map(|dp| dp * density), 0.0));
    line
}

/// The veil over all of the table but for `holes`, each grown by 4 dp, as one shape: two that overlap are one hole.
fn veiled(canvas: &Canvas, kit: (Color, f32), at: Rect, holes: &[Slot]) {
    let (veil, density) = kit;
    let mut path = PathBuilder::new();
    for hole in holes {
        path.add_rect(grown(density, at, hole, 4.0), None, None);
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(veil);
    canvas.save();
    canvas.clip_path(&path.detach(), ClipOp::Difference, true);
    canvas.draw_rect(skia_rect(at), &paint);
    canvas.restore();
}

/// `SpotlightDim`: the table dimmed but for the cards `lit`, each with the selected card's line, and the places they go,
/// each with a dashed one.
pub(super) fn spot_dim(kit: &Kit, lit: Vec<Slot>, dest: Vec<Slot>) -> Painter {
    let (ink, veil, density) = (kit.colors.ink, kit.colors.veil, kit.density);
    let holes: Vec<Slot> = lit.iter().chain(&dest).copied().collect();
    let made = ("spot", ink, veil, density, lit.clone(), dest.clone());
    Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        veiled(canvas, (veil, density), at, &holes);
        let line = stroke(ink, 2.0 * density);
        for slot in &lit {
            canvas.draw_rect(grown(density, at, slot, 5.0), &line);
        }
        let line = dashed(line, DASHES, density);
        for slot in &dest {
            canvas.draw_rect(grown(density, at, slot, 3.0), &line);
        }
    }))
    .made_from(made)
}

/// How the edge of a zone that is closed to a question is broken.
const DOTS: [f32; 2] = [2.0, 3.0];

/// What a question of the Shortcut window lights on the table (`Lit`), in the table's dp.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Lit {
    pub cards: Vec<Slot>,
    pub piles: Vec<Slot>,
    pub zones: Vec<Slot>,
    /// Zones it cannot take.
    pub closed: Vec<Slot>,
    /// The card using the effect.
    pub source: Option<Slot>,
    /// The zone the keys stand on.
    pub focused: Option<Slot>,
    /// The cards picked, each with a line to it from the source.
    pub aimed: Vec<Slot>,
    /// The zones of the cards placed so far.
    pub placed: Vec<Slot>,
}

impl Lit {
    /// All that shows through the veil.
    pub fn all(&self) -> Vec<Slot> {
        self.cards.iter().chain(&self.zones).chain(&self.piles).chain(&self.source).copied().collect()
    }
}

/// `shortcutMarks`: the table dimmed but for what a question lights: its cards each with the selected card's line, a pile
/// holding some framed, a zone open to it on paper with a dashed edge (the keys' one solid), a closed one dotted; the card
/// using the effect ringed, with a line to each target picked; and the zones of the cards placed so far dashed.
pub(super) fn shortcut_marks(kit: &Kit, lit: Lit) -> Painter {
    let (c, density) = (&kit.colors, kit.density);
    let (ink, paper, quiet, veil) = (c.ink, c.paper, c.quiet, c.veil);
    let holes = lit.all();
    let made = (("shortcut", ink, paper, quiet, veil), density, lit.clone());
    Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        veiled(canvas, (veil, density), at, &holes);
        let ring = |slot: &Slot, by: f32, line: &Paint| {
            canvas.draw_rect(grown(density, at, slot, by), line);
        };
        let line = stroke(ink, 2.0 * density);
        lit.cards.iter().for_each(|slot| ring(slot, 5.0, &line));
        lit.piles.iter().for_each(|slot| ring(slot, 3.0, &line));
        let broken = dashed(line.clone(), DASHES, density);
        let mut ground = Paint::default();
        ground.set_anti_alias(true);
        ground.set_color(paper);
        for slot in &lit.zones {
            ring(slot, 2.0, &ground);
            ring(slot, 2.0, if lit.focused == Some(*slot) { &line } else { &broken });
        }
        let dots = dashed(stroke(quiet, density), DOTS, density);
        lit.closed.iter().for_each(|slot| ring(slot, 0.0, &dots));
        if let Some(source) = &lit.source {
            ring(source, 6.0, &stroke(ink, density));
            let mut shaft = line.clone();
            shaft.set_stroke_cap(PaintCap::Square);
            let centre = |s: &Slot| (at.x as f32 + s.center_x() * density, at.y as f32 + s.center_y() * density);
            lit.aimed.iter().for_each(|to| {
                canvas.draw_line(centre(source), centre(to), &shaft);
            });
        }
        let thin = dashed(stroke(ink, 1.5 * density), DASHES, density);
        lit.placed.iter().for_each(|slot| ring(slot, 1.0, &thin));
    }))
    .made_from(made)
}

/// `PositionGlyph`: a battle position as a line drawing, `size` dp, on the pixel grid.
pub(super) fn position_glyph(kit: &Kit, position: CardPosition, size: f32, colour: Color) -> Node {
    let px = kit.px(size);
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, at: Rect| {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(colour);
        for m in position_glyphs::pixels(position, px as f32) {
            let (x, y) = (at.x as f32, at.y as f32);
            canvas.draw_rect(skia_safe::Rect::new(x + m.l, y + m.t, x + m.r, y + m.b), &paint);
        }
    }))
    .made_from(("position", position, px, colour));
    Node::space().with(Modifier::Width(px)).with(Modifier::Height(px)).with(Modifier::Draw(draw))
}

/// `PlateNumbers`: a monster's numbers on its plate, and whether the second battles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Stats {
    pub atk: String,
    pub def: Option<String>,
    pub defense: bool,
    /// The number that battles by itself, where both do not fit whole.
    pub alone: bool,
    /// In Text Medium, else in Label ([`plate_row`]).
    pub text: bool,
}

impl Stats {
    /// Both numbers, not yet beside the others of their row.
    pub fn new(atk: String, def: Option<String>, defense: bool) -> Self {
        Stats { atk, def, defense, alone: false, text: true }
    }

    /// The number that battles: ATK in Attack Position, DEF in Defense.
    fn battles(&self) -> &str {
        self.def.as_deref().filter(|_| self.defense).unwrap_or(&self.atk)
    }

    /// Both, as they stand on the plate.
    fn both(&self) -> String {
        self.def.as_ref().map_or_else(|| self.atk.clone(), |def| format!("{} / {def}", self.atk))
    }

    /// Both in words, for a screen reader, whatever the plate has room for.
    pub fn said(&self) -> String {
        match &self.def {
            Some(def) => format!("{} ATK, {def} DEF", self.atk),
            None => format!("{} ATK", self.atk),
        }
    }
}

/// `plateRow`: how the monsters of one row show their numbers, each on a plate as many dp wide as it is paired with (B1065): both
/// where both fit whole in Label, the smallest words there are, else the one that battles alone; and all of the row in one size,
/// so its plates are of one height and on one line: Text where every one of them fits with a little room either side, else Label.
pub(super) fn plate_row(kit: &Kit, row: &mut [(Stats, f32)]) {
    let wide = |words: &str, role: Role| kit.width_of(words, role) as f32 / kit.density;
    let mut text = true;
    for (n, width) in row.iter_mut() {
        n.alone = n.def.is_some() && wide(&n.both(), Role::Label) > *width;
        let shown = if n.alone { n.battles().to_string() } else { n.both() };
        text &= wide(&shown, Role::TextMedium) <= *width - 8.0;
    }
    for (n, _) in row {
        n.text = text;
    }
}

/// `StatPlate`: a monster's ATK and DEF, paper numerals on an ink plate, the one that battles in full, or alone where both do
/// not fit; a screen reader is told both.
pub(super) fn plate(kit: &Kit, stats: &Stats) -> Node {
    let role = if stats.text { Role::TextMedium } else { Role::Label };
    let paper = kit.colors.paper;
    // Paper that is no black or white is nearer its ink, and at High contrast its quiet is less quiet: 4.5 to 1 either way.
    let grey = paper.r() != 0 && paper.r() != 255;
    let least = if grey { QUIET_ON_GREY } else { QUIET_ON_INK };
    let own = (least * 255.0 + 0.5) as u8;
    let quiet = kit.colors.quiet.a();
    let faint = paper.with_a(if quiet > HIGH { quiet } else { own });
    let said = |words: &str, colour: Color| kit.nu_text(words, role, colour, Some(1), TextAlign::Left);
    let thin = kit.px(1.0);
    let mut chain = vec![Modifier::FillMaxWidth, block(kit.colors.ink)];
    let parts = if stats.alone {
        chain.push(Modifier::Describes(stats.said()));
        vec![said(stats.battles(), paper)]
    } else {
        let mut parts = vec![said(&stats.atk, if stats.defense && stats.def.is_some() { faint } else { paper })];
        if let Some(def) = &stats.def {
            parts.push(said(" / ", faint));
            parts.push(said(def, if stats.defense { paper } else { faint }));
        }
        parts
    };
    chain.push(Modifier::Padding(0, thin, 0, thin));
    Node::row_along(0, Along::At(Bias::CENTER), Bias::CENTER, parts).outside(chain)
}

/// `SetTag`: "Set", in paper on ink.
pub(crate) fn set_tag(kit: &Kit) -> Node {
    let inset = kit.px(4.0);
    kit.nu_text("Set", Role::Label, kit.colors.paper, Some(1), TextAlign::Left)
        .outside(vec![block(kit.colors.ink), Modifier::Padding(inset, 0, inset, 0)])
}

/// `TokenFace`: the face of what has none, its name on paper with an ink edge, `width` dp across.
pub(super) fn token_face(kit: &Kit, name: &str, token: bool, width: f32) -> Node {
    let inset = kit.px(4.0);
    let small = width - 8.0 < SMALL_FACE;
    let (role, lines) = if small { (Role::Label, 4) } else { (Role::Text, 3) };
    let mut said = Vec::new();
    if token && !small {
        said.push(kit.nu_text("Token", Role::Label, kit.colors.quiet, Some(1), TextAlign::Left));
    }
    said.push(kit.nu_text(name, role, kit.colors.ink, Some(lines), TextAlign::Center));
    Node::stack((Bias::CENTER, Bias::CENTER), vec![Node::column(0, Bias::CENTER, said)]).outside(vec![
        Modifier::FillMaxSize,
        block(kit.colors.paper),
        border(kit, 1.0, kit.colors.ink),
        Modifier::Padding(inset, inset, inset, inset),
    ])
}

#[cfg(test)]
mod tests {
    use neue_kit::fonts::Fonts;
    use neue_kit::layout::measure;
    use neue_kit::tokens::{Look, tokens};

    use super::*;

    /// Which number stands alone, whole on its plate, and what one narrow card does to its row.
    #[test]
    fn the_number_that_battles_stands_alone_and_a_row_is_of_one_size() {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        let of = |atk: &str, def: Option<&str>, defense| Stats::new(atk.into(), def.map(Into::into), defense);
        let mut narrow = [
            (of("2700", Some("1000"), false), 38.0),
            (of("600", Some("1400"), true), 38.0),
            (of("1800", None, true), 38.0),
        ];
        plate_row(&kit, &mut narrow);
        let told: Vec<_> = narrow.iter().map(|(n, _)| (n.alone, n.battles(), n.text)).collect();
        assert_eq!(told, [(true, "2700", false), (true, "1400", false), (false, "1800", false)]);
        for (n, _) in &narrow {
            let asks = kit.width_of(n.battles(), Role::Label);
            let laid = measure(&plate(&kit, n), neue_kit::layout::Constraints::up_to(38, 100));
            assert!(asks <= 38 && laid.bounds.width == 38, "{asks}");
        }
        let mut mixed = [(of("2700", Some("1000"), false), 120.0), (of("2600", Some("1400"), true), 76.0)];
        plate_row(&kit, &mut mixed);
        assert!(mixed.iter().all(|(n, _)| !n.alone && !n.text), "{mixed:?}");
    }
}
