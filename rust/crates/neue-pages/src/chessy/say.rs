//! What she says in her room and at the takeover, in her own box (`ChessySay`, `ChessyInk.sayBox`): white and lilac, her name
//! on top, round where Neue UI is square, for the box is hers and not the app's (kai's word). The whole line is laid out from
//! its first letter and only what is typed is coloured, so nothing moves as it types and an emoticon arrives whole.
//!
//! Her emoticons are written in letters Neue's family has none of, so this one box may ask the system's fonts for them
//! ([`Fonts::reaching`]).

use std::rc::Rc;

use neue_core::ai::chessy::chessy_type;
use neue_kit::fonts::{Fonts, MEDIUM};
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, Painter, Rect};
use neue_kit::text;
use neue_kit::tokens::TypeRole;
use skia_safe::textlayout::{
    Paragraph, ParagraphBuilder, ParagraphStyle, RectHeightStyle, RectWidthStyle, TextHeightBehavior,
};
use skia_safe::{Canvas, Color, Point, Rect as Area};

use super::ink;

/// Round her words: either side, above and below, in dp.
const PAD: [f32; 4] = [18.0, 12.0, 18.0, 15.0];
/// Between her name and what she says.
const UNDER_NAME: f32 = 6.0;

/// Her name's size, in sp, and how far its letters stand apart, in thousandths of it.
const NAME: f32 = 11.0;
const NAME_TRACKED: f32 = 140.0;

/// A line of hers as it is being said.
#[derive(Clone)]
pub struct Said {
    /// The line.
    pub line: String,
    /// How many of its units are typed ([`chessy_type::units`]).
    pub typed: i32,
    /// Whose box it is.
    pub name: String,
    /// How it leans, in degrees, and how far it is thrown sideways, in pixels.
    pub leans: (f32, f32),
    /// Whether the caret shows now.
    pub caret: bool,
    /// How large it is set, in sp.
    pub size: f32,
}

/// A line of hers laid out: its size, and what draws it.
struct Laid {
    name: Paragraph,
    words: Paragraph,
    /// Where the next letter goes: left, top and height; none once it is all typed.
    next: Option<[f32; 3]>,
}

fn role(size: f32, weight: i32, high: f32, tracked: f32) -> TypeRole {
    TypeRole { font: MEDIUM.to_string(), weight, size, line_height: high, letter_spacing_thousandths_of_em: tracked }
}

fn lay(kit: &Kit, fonts: &Fonts, said: &Said, most: f32) -> Laid {
    let mut under = ParagraphStyle::new();
    // Her name is bolder than any cut of the family, so Skia thickens it, as Compose lets it.
    // As Compose sets words with no leading of their own said: what the line is taller by goes between lines alone.
    under.set_text_height_behavior(TextHeightBehavior::DisableAll).set_fake_missing_font_styles(true);
    let built = |runs: &[(&str, Color)], role: &TypeRole, own_height: bool| {
        let mut made = ParagraphBuilder::new(&under, fonts.collection());
        for (words, colour) in runs {
            let mut style = text::style(role, *colour, kit.density * kit.letters(role.size) / role.size, kit.raster);
            style.set_height_override(!own_height).set_half_leading(false);
            made.push_style(&style);
            made.add_text(words);
        }
        let mut made = made.build();
        made.layout(most);
        made
    };
    let laid = chessy_type::layout(&said.line);
    let units: Vec<u16> = laid.text.encode_utf16().collect();
    let to = laid.typed_to(said.typed).min(units.len());
    let (typed, rest) = (String::from_utf16_lossy(&units[..to]), String::from_utf16_lossy(&units[to..]));
    let set = role(said.size, 500, said.size * 1.42, 0.0);
    let words = built(&[(&typed, ink::WORDS), (&rest, ink::UNTYPED)], &set, false);
    let next = (to < units.len()).then(|| {
        let boxes = words.get_rects_for_range(to..to + 1, RectHeightStyle::Max, RectWidthStyle::Tight);
        let at = boxes.first().map(|b| b.rect).unwrap_or_default();
        [at.left, at.top, at.height()]
    });
    let named = format!("{} \u{2661}", said.name.to_uppercase());
    Laid { name: built(&[(&named, ink::VIOLET)], &role(NAME, 700, NAME, NAME_TRACKED), true), words, next }
}

/// Her box round `said`, no wider than what it stands in.
pub fn say(kit: &Kit, said: Said) -> Node {
    let (kit, fonts) = (kit.clone(), kit.fonts.reaching());
    let [left, top, right, bottom] = PAD.map(|dp| kit.px(dp));
    let under = kit.px(UNDER_NAME);
    let heard = [format!("{} \u{2661}", said.name.to_uppercase()), said.line.clone()];
    let boxed = Node::build((Bias::START, Bias::START), move |room| {
        let most = if room.max_width == INFINITY { f32::INFINITY } else { (room.max_width - left - right) as f32 };
        let mut laid = lay(&kit, &fonts, &said, most);
        let wide = |p: &Paragraph| text::asked(p).min(most);
        let (first, second) = (wide(&laid.name), wide(&laid.words));
        // Laid out again as wide as each asks for, as Compose's text is.
        laid.name.layout(first);
        laid.words.layout(second);
        let named = laid.name.height().ceil() as i32;
        let size =
            (first.max(second) as i32 + left + right, top + named + under + laid.words.height().ceil() as i32 + bottom);
        let (density, caret, (tilt, thrown)) = (kit.density, said.caret, said.leans);
        let tracked = kit.letters(NAME) * NAME_TRACKED / 1000.0 * kit.density / 2.0;
        let draws = move |canvas: &Canvas, r: Rect| {
            let saved = canvas.save();
            canvas.translate((r.x as f32 + thrown, r.y as f32));
            canvas.rotate(tilt, Some(Point::new(r.width as f32 / 2.0, r.height as f32 / 2.0)));
            ink::say_box(canvas, (r.width as f32, r.height as f32), density);
            // Compose tracks a letter by the room after it, where Skia here shares it between both its sides.
            laid.name.paint(canvas, (left as f32 - tracked, top as f32));
            let words = Point::new(left as f32, (top + named + under) as f32);
            laid.words.paint(canvas, words);
            if let Some([x, y, high]) = laid.next.filter(|_| caret) {
                let at = Area::from_xywh(words.x + x + density, words.y + y + high * 0.08, 6.0 * density, high * 0.84);
                ink::caret(canvas, at);
            }
            canvas.restore_to_count(saved);
        };
        Node::space().outside(vec![
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            Modifier::Draw(Painter::unknown(Rc::new(draws))),
        ])
    });
    boxed.outside(vec![Modifier::Says(heard.join("\n"))])
}

#[cfg(test)]
mod tests {
    use super::super::pen::{Pen, sheet};
    use super::*;
    use neue_kit::layout::{Constraints, measure};
    use neue_kit::tokens::{Look, tokens};

    fn said(line: &str, typed: i32, tilt: f32) -> Said {
        let (line, name) = (line.to_string(), "Chessy".to_string());
        Said { line, typed, name, leans: (tilt, 0.0), caret: true, size: 18.0 }
    }

    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "measured against a picture drawn on Linux, whose letters another system draws otherwise"
    )]
    fn her_box_is_kotlins_half_typed_whole_and_leaning() {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 2.0);
        let boxed = |said: Said| {
            let kit = kit.clone();
            move |pen: &Pen<'_>| {
                let node =
                    say(&kit, said.clone()).outside(vec![Modifier::Padding(24, 24, 0, 0), Modifier::WidthIn(0, 340)]);
                measure(&node, Constraints::up_to(400, 400)).paint(pen.canvas);
            }
        };
        let half = boxed(said("Ten more minutes, please. The mouse is not tired yet.", 19, 0.0));
        let whole = boxed(said("Again!", 99, 0.0));
        let leans = boxed(said("Hold still, it is only a small paw.", 99, -4.0));
        sheet::held("chessy-says", Look::Light, &[&half, &whole, &leans]);
    }

    #[test]
    fn nothing_moves_as_it_is_typed() {
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        let size = |typed: i32| {
            let laid =
                measure(&say(&kit, said("Purr, purr… (=^･ω･^=) again", typed, 0.0)), Constraints::up_to(260, 400));
            (laid.bounds.width, laid.bounds.height)
        };
        let whole = size(99);
        assert!((0..30).all(|typed| size(typed) == whole));
    }
}
