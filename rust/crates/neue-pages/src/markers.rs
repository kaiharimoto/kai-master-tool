//! The deck's own markers (`table/.../cards/GroupMarkers.kt`, `neue/builder/Pieces.kt`): the colours of the groups the
//! person draws on their deck, the one place chrome may wear colour, on kai's word. A group's colour is an index read
//! through a palette of six; its pieces are outlined in it, its name written once on a tab of that colour, and its row
//! in the Groups panel carries a square of it. Neue UI's law names this file for the colours and the boxes it draws.

use std::rc::Rc;

use neue_core::layout::group_pieces::PieceLayout;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use neue_kit::text::Words;
use neue_kit::tokens::TypeRole;
use skia_safe::textlayout::TextAlign;
use skia_safe::{Color, Paint};

use crate::groups::Keying;

/// `FRAME`: the outline round a piece, in the gap outside it.
pub const FRAME: f32 = 5.0;

/// `GroupMarkers.Palette`: six colours, by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Its id, as the preferences store it.
    pub id: &'static str,
    /// Its name.
    pub name: &'static str,
    /// Its six colours.
    pub colors: [u32; 6],
}

/// `GroupMarkers.palettes`, the first the default.
pub const PALETTES: [Palette; 7] = [
    Palette {
        id: "prism",
        name: "Prism",
        colors: [0xFFFF_4D6A, 0xFFFF_B020, 0xFF2C_E08B, 0xFF35_E0FF, 0xFF8A_7CFF, 0xFFFF_5FD2],
    },
    Palette {
        id: "bauhaus",
        name: "Bauhaus",
        colors: [0xFFE6_3322, 0xFFF5_B700, 0xFF1D_5FBF, 0xFF2B_9348, 0xFFF2_6B21, 0xFF7A_4FA0],
    },
    Palette {
        id: "pastel",
        name: "Pastel",
        colors: [0xFFFF_9AA2, 0xFFFF_D6A5, 0xFFB5_EAD7, 0xFFA0_C4FF, 0xFFCD_B4DB, 0xFFFD_FFB6],
    },
    Palette {
        id: "earth",
        name: "Earth",
        colors: [0xFFC8_553D, 0xFFD4_A373, 0xFF8A_9A5B, 0xFF58_8B8B, 0xFF9C_6644, 0xFFB5_838D],
    },
    Palette {
        id: "ocean",
        name: "Ocean",
        colors: [0xFF00_96C7, 0xFF48_CAE4, 0xFF2E_C4B6, 0xFF3A_86FF, 0xFF90_E0EF, 0xFF5E_60CE],
    },
    Palette {
        id: "neon",
        name: "Neon",
        colors: [0xFFFF_2E63, 0xFFFF_E600, 0xFF39_FF14, 0xFF00_F0FF, 0xFFB0_26FF, 0xFFFF_7A00],
    },
    Palette {
        id: "vintage",
        name: "Vintage",
        colors: [0xFFA4_493D, 0xFFD9_A441, 0xFF7D_9D72, 0xFF4F_6D7A, 0xFF8C_6A93, 0xFFC9_7C5D],
    },
];

/// `GroupMarkers.byId`: the palette of that id, else the first.
pub fn palette(id: &str) -> &'static Palette {
    PALETTES.iter().find(|p| p.id == id).unwrap_or(&PALETTES[0])
}

/// `GroupMarkers.hue`: a group's colour, its index read round the palette.
pub fn hue(palette: &Palette, index: i32) -> Color {
    let n = palette.colors.len() as i32;
    Color::new(palette.colors[((index % n + n) % n) as usize])
}

/// Compose's `Color.luminance()`: the relative luminance of an sRGB colour, each channel taken out of its curve.
fn luminance(colour: Color) -> f64 {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(colour.r()) + 0.7152 * linear(colour.g()) + 0.0722 * linear(colour.b())
}

/// The lettering on a tab of `colour`: black or white, whichever reads on it.
pub fn lettering(colour: Color) -> Color {
    if luminance(colour) > 0.5 { Color::BLACK } else { Color::WHITE }
}

/// `GroupSwatch`: a group's colour as a square `size` dp wide.
pub fn swatch(kit: &Kit, colour: Color, size: f32) -> Node {
    let square = kit.px(size);
    let fill = Painter(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let mut paint = Paint::default();
        paint.set_color(colour);
        paint.set_anti_alias(true);
        canvas.draw_rect(
            skia_safe::Rect::from_xywh(bounds.x as f32, bounds.y as f32, bounds.width as f32, bounds.height as f32),
            &paint,
        );
    }));
    Node::space().outside(vec![Modifier::Width(square), Modifier::Height(square), Modifier::Draw(fill)])
}

/// One strip of an outline, or a tab, in the grid's own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Strip {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

/// A group's name on its tab: where its words are drawn from, the width they are laid out in, and how.
#[derive(Clone)]
struct Tab {
    at: (f32, f32),
    width: f32,
    words: Words,
}

/// One group's marks: its colour, the strips round its pieces, and its tab.
#[derive(Clone)]
struct Marks {
    colour: Color,
    strips: Vec<Strip>,
    tab: Option<(Strip, Tab)>,
}

/// What a section's outlines are drawn from (`drawPieces`' parameters).
pub struct Outlines<'a> {
    /// Each position's group.
    pub keying: &'a Keying,
    /// The section's pieces.
    pub pieces: &'a PieceLayout,
    /// Each position's place at rest.
    pub at: &'a [(f32, f32)],
    /// A card's width.
    pub card_width: f32,
    /// A card's height.
    pub card_height: f32,
    /// The palette in use.
    pub palette: &'a Palette,
    /// The tab a name is written on: its height (`nameTab`), or none to write no names.
    pub tab: Option<f32>,
    /// How wide the line round a piece is.
    pub frame: f32,
    /// How the names are set.
    pub role: &'a TypeRole,
}

/// `drawPieces`: a line in each group's colour round every piece of it, in the gap outside, and the group's
/// name once on a tab of the same colour rising from the longest top edge of its pieces (`drawGroupLabel`). Drawn as a
/// painter behind the section's cards, each group opaque into a layer of its own; nothing when no card is grouped.
pub fn outlines(kit: &Kit, o: &Outlines<'_>) -> Option<Painter> {
    let keys = &o.keying.of_cell;
    if keys.iter().all(Option::is_none) || o.pieces.piece.len() != keys.len() {
        return None;
    }
    let frame = o.frame;
    let mut order: Vec<&str> = Vec::new();
    for key in keys.iter().flatten() {
        if !order.contains(&key.as_str()) {
            order.push(key);
        }
    }
    let mut groups = Vec::new();
    for key in order {
        let colour = o.keying.key(key).map_or(kit.colors.ink, |k| hue(o.palette, k.color));
        let mut strips = Vec::new();
        for (p, k) in keys.iter().enumerate() {
            if k.as_deref() != Some(key) {
                continue;
            }
            let (left, top) = o.at[p];
            let Ok(sides) = o.pieces.outer_sides(p as i32) else { continue };
            let (width, height) = (o.card_width, o.card_height);
            let [outer_left, outer_top, outer_right, outer_bottom] = sides;
            if outer_left {
                strips.push(Strip { x: left - frame, y: top - frame, width: frame, height: height + frame * 2.0 });
            }
            if outer_right {
                strips.push(Strip { x: left + width, y: top - frame, width: frame, height: height + frame * 2.0 });
            }
            if outer_top {
                strips.push(Strip { x: left - frame, y: top - frame, width: width + frame * 2.0, height: frame });
            }
            if outer_bottom {
                strips.push(Strip { x: left - frame, y: top + height, width: width + frame * 2.0, height: frame });
            }
        }
        let name = o.keying.key(key).map_or(String::new(), |k| k.label.clone());
        let tab = o.tab.and_then(|tab| label(kit, o, key, &name, colour, frame, tab));
        groups.push(Marks { colour, strips, tab });
    }
    Some(Painter(Rc::new(move |canvas: &skia_safe::Canvas, bounds: Rect| {
        let (ox, oy) = (bounds.x as f32, bounds.y as f32);
        let (w, h) = (bounds.width as f32, bounds.height as f32);
        for group in &groups {
            // `saveLayer` over the grid and four frames round it, laid down whole.
            let layer =
                skia_safe::Rect::from_xywh(ox - frame * 4.0, oy - frame * 4.0, w + frame * 8.0, h + frame * 8.0);
            let saved = canvas.save_layer_alpha_f(layer, 1.0);
            let mut paint = Paint::default();
            paint.set_color(group.colour);
            paint.set_anti_alias(true);
            for s in &group.strips {
                canvas.draw_rect(skia_safe::Rect::from_xywh(ox + s.x, oy + s.y, s.width, s.height), &paint);
            }
            if let Some((s, tab)) = &group.tab {
                canvas.draw_rect(skia_safe::Rect::from_xywh(ox + s.x, oy + s.y, s.width, s.height), &paint);
                let mut paragraph = tab.words.paragraph();
                paragraph.layout(tab.width);
                paragraph.paint(canvas, (ox + tab.at.0, oy + tab.at.1));
            }
            canvas.restore_to_count(saved);
        }
    })))
}

/// `drawGroupLabel` as the builder draws it: `key`'s `name` on a tab `tab` high over the longest top edge of its pieces
/// that the name fits, as wide as the name and its padding or as the edge, whichever is less; its words in Label, black
/// or white, ending in an ellipsis where the edge is too short.
fn label(
    kit: &Kit,
    o: &Outlines<'_>,
    key: &str,
    name: &str,
    colour: Color,
    frame: f32,
    tab: f32,
) -> Option<(Strip, Tab)> {
    let pad = tab * 0.4;
    let words = Words {
        fonts: kit.fonts.clone(),
        role: o.role.clone(),
        colour: lettering(colour),
        density: kit.sp(),
        raster: kit.raster,
        text: name.to_string(),
        align: TextAlign::Left,
        max_lines: Some(1),
        composing: None,
        caret: None,
        field: false,
    };
    let mut paragraph = words.paragraph();
    paragraph.layout(f32::INFINITY);
    let intrinsic = neue_kit::text::asked(&paragraph);
    let whole = intrinsic + pad * 2.0 - frame * 2.0;
    let edge = o.pieces.label_edge(&o.keying.of_cell, key, whole / o.card_width.max(1.0))?;
    let (x, y) = o.at[edge.first as usize];
    let room = edge.cells as f32 * o.card_width + frame * 2.0;
    // `Constraints(maxWidth = (room - pad * 2).toInt())`: the words as wide as they ask, within it.
    let most = ((room - pad * 2.0) as i32).max(1) as f32;
    let laid = intrinsic.min(most);
    paragraph.layout(laid);
    let height = paragraph.height().ceil();
    let width = (laid + pad * 2.0).min(room);
    let strip = Strip { x: x - frame, y: y - tab, width, height: tab };
    Some((strip, Tab { at: (x - frame + pad, y - tab + (tab - height) / 2.0), width: laid, words }))
}

/// Where a card would land (`landingRing`): the section's edge ruled a dp wide, in ink, or quiet for the one the pool adds to.
pub(crate) fn landing_ring(kit: &Kit, ink: bool) -> Painter {
    let (colour, line) = (if ink { kit.colors.ink } else { kit.colors.quiet }, kit.density.ceil());
    Painter(Rc::new(move |canvas: &skia_safe::Canvas, at: Rect| {
        let mut paint = Paint::default();
        paint.set_color(colour);
        paint.set_style(skia_safe::PaintStyle::Stroke);
        paint.set_stroke_width(line);
        let half = line / 2.0;
        let edge = skia_safe::Rect::from_xywh(
            at.x as f32 + half,
            at.y as f32 + half,
            at.width as f32 - line,
            at.height as f32 - line,
        );
        canvas.draw_rect(edge, &paint);
    }))
}

/// The insertion edge (`DropBar`): ink on paper, read over any card's art.
pub(crate) fn drop_bar(kit: &Kit) -> Painter {
    let (ink, paper) = (kit.colors.ink, kit.colors.paper);
    Painter(Rc::new(move |canvas: &skia_safe::Canvas, at: Rect| {
        let (x, y, w, h) = (at.x as f32, at.y as f32, at.width as f32, at.height as f32);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(paper);
        canvas.draw_rect(skia_safe::Rect::from_xywh(x, y, w, h), &paint);
        paint.set_color(ink);
        canvas.draw_rect(skia_safe::Rect::from_xywh(x + w / 4.0, y, w / 2.0, h), &paint);
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_s_lettering_is_whichever_of_black_and_white_reads_on_it() {
        let prism = palette("prism");
        let words: Vec<Color> = (0..6).map(|i| lettering(hue(prism, i))).collect();
        // Openers, siding, extenders, the cyan, answers, toolbox: as the studio's groups shots draw them.
        assert_eq!(
            words,
            [Color::WHITE, Color::BLACK, Color::BLACK, Color::BLACK, Color::WHITE, Color::WHITE],
            "{words:?}"
        );
    }

    #[test]
    fn a_colour_s_index_reads_round_the_palette() {
        let prism = palette("prism");
        assert_eq!(hue(prism, 6), hue(prism, 0));
        assert_eq!(hue(prism, -1), hue(prism, 5));
        assert_eq!(palette("nothing").id, "prism");
        assert_eq!(palette("neon").name, "Neon");
    }
}
