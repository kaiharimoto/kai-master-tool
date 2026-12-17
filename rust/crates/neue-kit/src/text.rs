//! Words laid out and drawn as Compose draws them: `SkParagraph`, a type role's file, size, weight, line height and
//! tracking, and Compose's own raster settings (`docs/rust/R3.md`, "The text raster").

use skia_safe::font::Edging;
use skia_safe::font_style::{Slant, Weight, Width};
use skia_safe::textlayout::{
    Paragraph, ParagraphBuilder, ParagraphStyle, TextAlign, TextDecoration, TextHeightBehavior, TextStyle,
};
use skia_safe::{Color, FontHinting, FontStyle, Paint, PaintStyle};

use crate::fonts::Fonts;
use crate::tokens::TypeRole;

/// How glyphs are rasterised: edging, hinting and whether glyphs sit at fractions of a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Raster {
    /// Grey antialiasing, subpixel colour or none.
    pub edging: Edging,
    /// How far outlines are fitted to the pixel grid.
    pub hinting: FontHinting,
    /// Glyphs placed at fractions of a pixel across.
    pub subpixel: bool,
}

impl Raster {
    /// What Compose sets on this system (`FontRasterizationSettings.PlatformDefault`, `ui-text-desktop` 1.11.1):
    /// antialiased edging and subpixel positioning everywhere, autohinting never forced, and hinting slight on Linux
    /// and Android and normal on Windows and the Mac.
    pub fn compose() -> Self {
        let hinting = if cfg!(any(target_os = "windows", target_os = "macos", target_os = "ios")) {
            FontHinting::Normal
        } else {
            FontHinting::Slight
        };
        Raster { edging: Edging::AntiAlias, hinting, subpixel: true }
    }

    /// The settings a reference names in words (`AntiAlias`, `Slight`), as a specimen's brief writes them.
    pub fn named(smoothing: &str, hinting: &str, subpixel: bool) -> Result<Self, String> {
        let edging = match smoothing {
            "Alias" => Edging::Alias,
            "AntiAlias" => Edging::AntiAlias,
            "SubpixelAntiAlias" => Edging::SubpixelAntiAlias,
            other => return Err(format!("smoothing {other} is not one of Skia's")),
        };
        let hinting = match hinting {
            "None" => FontHinting::None,
            "Slight" => FontHinting::Slight,
            "Normal" => FontHinting::Normal,
            "Full" => FontHinting::Full,
            other => return Err(format!("hinting {other} is not one of Skia's")),
        };
        Ok(Raster { edging, hinting, subpixel })
    }
}

/// A type role's text style in `colour`, at `density` pixels a dp.
pub fn style(role: &TypeRole, colour: Color, density: f32, raster: Raster) -> TextStyle {
    let size = role.size * density;
    let mut text = TextStyle::new();
    text.set_color(colour);
    text.set_font_families(&[role.font.as_str()]);
    text.set_font_style(FontStyle::new(Weight::from(role.weight), Width::NORMAL, Slant::Upright));
    text.set_font_size(size);
    // Tracking is in thousandths of the size; `SkParagraph` takes it in pixels.
    text.set_letter_spacing(role.letter_spacing_thousandths_of_em / 1000.0 * size);
    // The role's line height is the line box's height, as a multiple of the size with the override on; half leading
    // puts the room it adds half above the ascent and half below the descent, which is Compose's "center".
    text.set_height(role.line_height / role.size);
    text.set_height_override(true);
    text.set_half_leading(true);
    text.set_font_edging(raster.edging);
    text.set_font_hinting(raster.hinting);
    text.set_subpixel(raster.subpixel);
    text
}

/// `words` in a type role, laid out as wide as they ask: `SkParagraph` has no "as wide as the words", so it is laid out
/// with no limit to learn the width it asks for, and again in the next whole pixel, which is its box, as Compose's own
/// text does.
pub fn words(fonts: &Fonts, role: &TypeRole, colour: Color, density: f32, raster: Raster, words: &str) -> Paragraph {
    let mut paragraph = build(fonts, role, colour, density, raster, words);
    paragraph.layout(f32::INFINITY);
    paragraph.layout(paragraph.max_intrinsic_width().ceil());
    paragraph
}

/// `words` in a type role, laid out within `width` pixels, wrapping where they must.
pub fn words_within(
    fonts: &Fonts,
    role: &TypeRole,
    colour: Color,
    density: f32,
    raster: Raster,
    words: &str,
    width: f32,
) -> Paragraph {
    let mut paragraph = build(fonts, role, colour, density, raster, words);
    paragraph.layout(width);
    paragraph
}

/// Words as the kit's text node holds them: what they say and how, laid out at whatever width a layout gives.
#[derive(Clone)]
pub struct Words {
    /// The fonts.
    pub fonts: Fonts,
    /// The type role.
    pub role: TypeRole,
    /// Their colour.
    pub colour: Color,
    /// Pixels a dp.
    pub density: f32,
    /// How glyphs are rasterised.
    pub raster: Raster,
    /// What they say.
    pub text: String,
    /// Where they stand within the width they are given.
    pub align: TextAlign,
    /// The most lines, or none for no limit; past it they end in an ellipsis, as `TextOverflow.Ellipsis`.
    pub max_lines: Option<usize>,
    /// The part an input method is still composing, as byte offsets into the text: underlined, as Compose's text field
    /// decorates its composition.
    pub composing: Option<(usize, usize)>,
}

impl Words {
    /// Their paragraph, built but not laid out.
    pub fn paragraph(&self) -> Paragraph {
        let mut paragraph_style = ParagraphStyle::new();
        paragraph_style.set_text_style(&style(&self.role, self.colour, self.density, self.raster));
        paragraph_style.set_text_height_behavior(TextHeightBehavior::All);
        paragraph_style.set_fake_missing_font_styles(false);
        paragraph_style.set_text_align(self.align);
        if let Some(lines) = self.max_lines {
            paragraph_style.set_max_lines(lines);
            paragraph_style.set_ellipsis("\u{2026}");
        }
        let mut builder = ParagraphBuilder::new(&paragraph_style, self.fonts.collection());
        let span = self.composing.filter(|(start, end)| {
            start < end
                && *end <= self.text.len()
                && self.text.is_char_boundary(*start)
                && self.text.is_char_boundary(*end)
        });
        match span {
            Some((start, end)) => {
                builder.add_text(&self.text[..start]);
                let mut underlined = style(&self.role, self.colour, self.density, self.raster);
                underlined.set_decoration_type(TextDecoration::UNDERLINE);
                underlined.set_decoration_color(self.colour);
                builder.push_style(&underlined);
                builder.add_text(&self.text[start..end]);
                builder.pop();
                builder.add_text(&self.text[end..]);
            }
            None => {
                builder.add_text(&self.text);
            }
        }
        builder.build()
    }
}

/// `words` in a type role, each glyph's outline stroked `width` pixels wide in `colour` rather than filled
/// (`drawText(…, drawStyle = Stroke(width))`), laid out as wide as they ask, as [`words`] lays them out.
pub fn outlined(
    fonts: &Fonts,
    role: &TypeRole,
    colour: Color,
    density: f32,
    raster: Raster,
    (words, width): (&str, f32),
) -> Paragraph {
    let mut text = style(role, colour, density, raster);
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    text.set_foreground_paint(&paint);
    let mut paragraph = build_with(fonts, &text, words);
    paragraph.layout(f32::INFINITY);
    paragraph.layout(paragraph.max_intrinsic_width().ceil());
    paragraph
}

fn build(fonts: &Fonts, role: &TypeRole, colour: Color, density: f32, raster: Raster, words: &str) -> Paragraph {
    build_with(fonts, &style(role, colour, density, raster), words)
}

fn build_with(fonts: &Fonts, text: &TextStyle, words: &str) -> Paragraph {
    let mut paragraph_style = ParagraphStyle::new();
    paragraph_style.set_text_style(text);
    // Nothing is trimmed above the first line's ascent or below the last line's descent.
    paragraph_style.set_text_height_behavior(TextHeightBehavior::All);
    // No synthetic weight or slant: a face is drawn as its file has it.
    paragraph_style.set_fake_missing_font_styles(false);
    let mut builder = ParagraphBuilder::new(&paragraph_style, fonts.collection());
    builder.add_text(words);
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::tokens;

    #[test]
    fn words_are_drawn_from_their_role_s_file_and_nothing_else() {
        let fonts = Fonts::new().expect("the fonts");
        let roles = &tokens().types;
        for role in [&roles.label, &roles.text, &roles.text_medium, &roles.title] {
            let mut paragraph = words(&fonts, role, Color::BLACK, 1.0, Raster::compose(), "Search 14,709 cards");
            assert_eq!(paragraph.line_number(), 1);
            assert_eq!(paragraph.unresolved_glyphs(), Some(0));
            let face = fonts.face(&role.font).expect("its face");
            for used in paragraph.get_fonts() {
                assert_eq!(used.font.typeface().unique_id(), face.unique_id(), "{}", role.font);
                assert!(!used.font.is_embolden());
            }
            // The line box is the role's line height.
            assert!(
                (paragraph.height() - role.line_height).abs() < 0.01,
                "{} {}",
                paragraph.height(),
                role.line_height
            );
        }
    }

    #[test]
    fn compose_s_settings_by_system() {
        let raster = Raster::compose();
        assert_eq!(raster.edging, Edging::AntiAlias);
        assert!(raster.subpixel);
        assert_eq!(
            Raster::named("AntiAlias", "Slight", true),
            Ok(Raster { edging: Edging::AntiAlias, hinting: FontHinting::Slight, subpixel: true })
        );
        assert!(Raster::named("Grey", "Slight", true).is_err());
    }
}
