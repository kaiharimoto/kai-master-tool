//! Every call into the toolkit: the fonts, the page, the swatches, the lines, and what the layout measured.

use crate::brief::{Brief, DrawnWith, Line, Style};
use serde::{Serialize, Serializer};
use skia_safe::font::Edging;
use skia_safe::font_style::{Slant, Weight, Width};
use skia_safe::textlayout::{
    FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, TextHeightBehavior, TextStyle, TypefaceFontProvider,
};
use skia_safe::{Color, FontHinting, FontMgr, FontStyle, Paint, Rect, Surface, Typeface, surfaces};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The font files a brief's styles name, and the only place SkParagraph can find a font.
pub struct Fonts {
    faces: BTreeMap<String, Typeface>,
    collection: FontCollection,
}

impl Fonts {
    /// Reads each file from the fonts folder. `FontMgr::custom_empty` is Skia's FreeType font manager with no font
    /// in it: unlike `FontMgr::new` it does not ask fontconfig for the system's fonts, and here it only turns a
    /// file's bytes into a typeface. Each typeface is registered under its file's name, which is the family a style
    /// then asks for. The collection gets that provider as its one font manager, and no fallback.
    pub fn load(brief: &Brief, folder: &Path) -> Result<Fonts, String> {
        let manager = FontMgr::custom_empty().ok_or("this Skia has no font manager without system fonts")?;
        let mut provider = TypefaceFontProvider::new();
        let mut faces = BTreeMap::new();
        for file in brief.styles.values().map(|style| &style.font) {
            if !faces.contains_key(file) {
                let bytes = fs::read(folder.join(file)).map_err(|error| format!("{file}: {error}"))?;
                let face = manager.new_from_data(&bytes, None).ok_or_else(|| format!("{file}: not a font"))?;
                provider.register_typeface(face.clone(), file.as_str());
                faces.insert(file.clone(), face);
            }
        }
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(FontMgr::from(provider));
        collection.disable_font_fallback();
        Ok(Fonts { faces, collection })
    }
}

/// The reference's text settings (the brief's `drawnWith`) as the toolkit's own values.
struct TextSettings {
    edging: Edging,
    hinting: FontHinting,
    subpixel: bool,
}

impl TextSettings {
    fn of(with: &DrawnWith) -> Result<TextSettings, String> {
        let edging = match with.smoothing.as_str() {
            "Alias" => Edging::Alias,
            "AntiAlias" => Edging::AntiAlias,
            "SubpixelAntiAlias" => Edging::SubpixelAntiAlias,
            other => return Err(format!("smoothing {other} is not one of Skia's")),
        };
        let hinting = match with.hinting.as_str() {
            "None" => FontHinting::None,
            "Slight" => FontHinting::Slight,
            "Normal" => FontHinting::Normal,
            "Full" => FontHinting::Full,
            other => return Err(format!("hinting {other} is not one of Skia's")),
        };
        if with.auto_hinting_forced {
            return Err("SkParagraph has no setting that forces auto-hinting".into());
        }
        Ok(TextSettings { edging, hinting, subpixel: with.subpixel_positioning })
    }
}

fn text_style(brief: &Brief, style: &Style, colour: Color) -> Result<TextStyle, String> {
    let settings = TextSettings::of(&brief.drawn_with)?;
    let size = style.size * brief.density;
    let mut text = TextStyle::new();
    text.set_color(colour);
    text.set_font_families(&[style.font.as_str()]);
    text.set_font_style(FontStyle::new(Weight::from(style.weight), Width::NORMAL, Slant::Upright));
    text.set_font_size(size);
    // Tracking is in thousandths of the size; SkParagraph takes it in pixels.
    text.set_letter_spacing(style.letter_spacing_thousandths_of_em / 1000.0 * size);
    // A style's line height is the line box's height. SkParagraph takes it as a multiple of the font size and uses
    // it only with the override on. Half leading then puts the room this adds to the face's own ascent and descent
    // half above the ascent and half below the descent, which is the brief's "center"; without it SkParagraph
    // stretches the ascent and the descent in proportion instead.
    text.set_height(style.line_height / style.size);
    text.set_height_override(true);
    text.set_half_leading(match style.line_height_alignment.as_str() {
        "center" => true,
        other => return Err(format!("line height alignment {other} is not drawn here")),
    });
    text.set_font_edging(settings.edging);
    text.set_font_hinting(settings.hinting);
    text.set_subpixel(settings.subpixel);
    Ok(text)
}

/// One line as a paragraph of its own, laid out.
pub fn paragraph(brief: &Brief, line: &Line, fonts: &Fonts) -> Result<Paragraph, String> {
    let style = brief.styles.get(&line.style).ok_or_else(|| format!("no style named {}", line.style))?;
    let mut paragraph_style = ParagraphStyle::new();
    paragraph_style.set_text_style(&text_style(brief, style, brief.token(&line.colour)?)?);
    // "none": nothing is trimmed above the first line's ascent or below the last line's descent.
    paragraph_style.set_text_height_behavior(match style.line_height_trim.as_str() {
        "none" => TextHeightBehavior::All,
        other => return Err(format!("line height trim {other} is not drawn here")),
    });
    // No synthetic weight or slant: a face is drawn as its file has it.
    paragraph_style.set_fake_missing_font_styles(false);
    let mut builder = ParagraphBuilder::new(&paragraph_style, fonts.collection.clone());
    builder.add_text(&line.text);
    let mut paragraph = builder.build();
    // SkParagraph lays text out in a width it is given: it has no "as wide as the words". So a line is laid out
    // twice, with no limit to learn the width it asks for, and then in the next whole pixel, which is its box.
    paragraph.layout(f32::INFINITY);
    paragraph.layout(paragraph.max_intrinsic_width().ceil());
    Ok(paragraph)
}

/// What the layout says of one line, in pixels, as the sidecar writes it.
#[derive(Serialize)]
pub struct Measures {
    #[serde(rename = "box")]
    bounds: Bounds,
    measured: Measured,
}

#[derive(Serialize)]
struct Bounds {
    #[serde(serialize_with = "number")]
    width: f64,
    #[serde(serialize_with = "number")]
    height: f64,
}

#[derive(Serialize)]
struct Measured {
    #[serde(serialize_with = "number")]
    width: f64,
    #[serde(serialize_with = "number")]
    baseline: f64,
}

/// A measure goes out as the toolkit gave it. A whole number is written without a fraction, anything else in full,
/// and what is not a number (the JSON writer's own rule) as null.
fn number<S: Serializer>(value: &f64, to: S) -> Result<S::Ok, S::Error> {
    if value.fract() == 0.0 && value.abs() < 1e15 { to.serialize_i64(*value as i64) } else { to.serialize_f64(*value) }
}

impl Measures {
    /// - `box.width`: `Paragraph::max_width`, the width the paragraph was laid out in (see `paragraph`).
    /// - `box.height`: `Paragraph::height`, the height of the paragraph's one line box.
    /// - `measured.width`: `LineMetrics::width`, the line's own width from its left edge to the end of its last glyph.
    /// - `measured.baseline`: `LineMetrics::baseline`, from the paragraph's top down to the line's baseline.
    ///
    /// A paragraph that did not come out as one line has no such measures, and they are written as null.
    fn of(paragraph: &Paragraph) -> Measures {
        let (width, baseline) = match paragraph.get_line_metrics().as_slice() {
            [line] => (line.width, line.baseline),
            _ => (f64::NAN, f64::NAN),
        };
        Measures {
            bounds: Bounds { width: paragraph.max_width().into(), height: paragraph.height().into() },
            measured: Measured { width, baseline },
        }
    }
}

/// What in a laid-out line is not as the brief asks, read back from the paragraph: nothing, when all is well.
fn faults(brief: &Brief, line: &Line, fonts: &Fonts, paragraph: &mut Paragraph) -> Result<Vec<String>, String> {
    let settings = TextSettings::of(&brief.drawn_with)?;
    let file = &brief.styles[&line.style].font;
    let mut found = Vec::new();
    if paragraph.line_number() != 1 {
        found.push(format!("{} lines, not one", paragraph.line_number()));
    }
    if paragraph.unresolved_glyphs() != Some(0) {
        found.push(format!("characters {file} has no glyph for: {:?}", paragraph.unresolved_codepoints()));
    }
    // The fonts SkParagraph shaped the line with, which are the fonts it draws the glyphs with.
    for font in paragraph.get_fonts().iter().map(|used| &used.font) {
        if font.typeface().unique_id() != fonts.faces[file].unique_id() {
            found.push(format!("drawn from {}, not from {file}", font.typeface().family_name()));
        }
        if font.is_embolden() || font.skew_x() != 0.0 {
            found.push("drawn with a synthetic weight or slant".into());
        }
        let as_asked = font.edging() == settings.edging
            && font.hinting() == settings.hinting
            && font.is_subpixel() == settings.subpixel
            && font.is_force_auto_hinting() == brief.drawn_with.auto_hinting_forced;
        if !as_asked {
            found.push("drawn with other smoothing, hinting or positioning than the brief's".into());
        }
    }
    Ok(found)
}

pub struct Picture {
    pub surface: Surface,
    pub lines: Vec<Measures>,
    /// What is not as the brief asks, a sentence each.
    pub faults: Vec<String>,
}

/// Lays out and rasterises one picture.
pub fn picture(brief: &Brief, fonts: &Fonts) -> Result<Picture, String> {
    let density = brief.density;
    // The reference's surface: CPU raster, N32 premultiplied. It has no colour space, so colours are blended as the
    // encoded 8-bit values they are.
    let size = (brief.canvas.width, brief.canvas.height);
    let mut surface = surfaces::raster_n32_premul(size).ok_or("no raster surface of the canvas's size")?;
    let canvas = surface.canvas();
    canvas.clear(brief.token("paper")?);
    for swatch in &brief.swatches {
        let side = swatch.size * density;
        let square = Rect::from_xywh(swatch.x * density, swatch.y * density, side, side);
        for layer in &swatch.layers {
            // A new Paint blends source-over and does not antialias; the square's edges are on whole pixels.
            let mut paint = Paint::default();
            paint.set_color(brief.token(layer)?);
            canvas.draw_rect(square, &paint);
        }
    }
    let mut lines = Vec::new();
    let mut found = Vec::new();
    for (index, line) in brief.lines.iter().enumerate() {
        let mut paragraph = paragraph(brief, line, fonts)?;
        paragraph.paint(canvas, (line.x * density, line.y * density));
        lines.push(Measures::of(&paragraph));
        let of_line = faults(brief, line, fonts, &mut paragraph)?;
        found.extend(of_line.into_iter().map(|fault| format!("line {}: {fault}", index + 1)));
    }
    Ok(Picture { surface, lines, faults: found })
}

/// The sidecar's `settings`: every setting changed from the toolkit's defaults, and for each thing the reference was
/// drawn with whether it is set here, had by default, or could not be had. The defaults are asked of new objects.
pub fn settings(brief: &Brief) -> Result<Vec<String>, String> {
    let wanted = TextSettings::of(&brief.drawn_with)?;
    let with = &brief.drawn_with;
    let (new_text, new_paragraph) = (TextStyle::new(), ParagraphStyle::new());
    let how = |by_default: bool| if by_default { "had by default, and set all the same" } else { "set" };
    let files: Vec<&str> = brief.styles.values().map(|style| style.font.as_str()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let mut words = vec![
        format!(
            "only the brief's font files ({}) and no fallback: set. FontMgr::custom_empty (Skia's FreeType font \
             manager with no system font in it) makes a typeface from each file; a TypefaceFontProvider holds them, \
             each under its file's name; it is the FontCollection's asset font manager and the collection has no \
             other; FontCollection::disable_font_fallback (a new collection says font_fallback_enabled() = {}). \
             Each line is checked afterwards: no unresolved glyph, and every font in Paragraph::get_fonts is the \
             typeface of its style's file.",
            files.join(", "),
            FontCollection::new().font_fallback_enabled()
        ),
        format!(
            "no synthetic weight: set. ParagraphStyle::set_fake_missing_font_styles(false) (a new ParagraphStyle \
             says {}); each font SkParagraph drew with is checked for is_embolden() = false and skew_x() = 0.",
            new_paragraph.fake_missing_font_styles()
        ),
        "each line's own text style: TextStyle::set_color (the token, alpha included), set_font_families (the \
         style's font file), set_font_style (the style's weight, normal width, upright), set_font_size (size x \
         density)."
            .into(),
        "tracking: set. TextStyle::set_letter_spacing(letterSpacingThousandthsOfEm / 1000 x size in pixels)."
            .into(),
    ];
    for (name, style) in &brief.styles {
        words.push(format!(
            "line height of style {name} ({} over {}, {}, trim {}): set. TextStyle::set_height({} / {}) as a \
             multiple of the size, set_height_override(true) (a new TextStyle says {}) and set_half_leading(true) \
             (a new TextStyle says {}), which puts half the added room above the ascent and half below the \
             descent; trim none is TextHeightBehavior::All, {} (ParagraphStyle::set_text_height_behavior).",
            style.line_height,
            style.size,
            style.line_height_alignment,
            style.line_height_trim,
            style.line_height,
            style.size,
            new_text.height_override(),
            new_text.half_leading(),
            how(new_paragraph.text_height_behavior() == TextHeightBehavior::All)
        ));
    }
    words.extend([
        format!(
            "grey antialiasing (smoothing {}): {}. TextStyle::set_font_edging({:?}).",
            with.smoothing,
            how(new_text.font_edging() == wanted.edging),
            wanted.edging
        ),
        format!(
            "hinting {}: {}. TextStyle::set_font_hinting({:?}).",
            with.hinting,
            how(new_text.font_hinting() == wanted.hinting),
            wanted.hinting
        ),
        format!(
            "glyphs at fractions of a pixel across (subpixelPositioning {}): {}. TextStyle::set_subpixel({}).",
            with.subpixel_positioning,
            how(new_text.subpixel() == wanted.subpixel),
            wanted.subpixel
        ),
        format!(
            "autoHintingForced {}: had by default. SkParagraph has no setting for it; each font it drew with is \
             checked for is_force_auto_hinting() = {}.",
            with.auto_hinting_forced, with.auto_hinting_forced
        ),
        "the baseline on a whole pixel row: had by default. Nothing is set for it: SkParagraph draws each line \
         from a baseline it has rounded to a whole pixel, and the lines are painted at whole pixels."
            .into(),
        "kerning and standard ligatures: had by default. No font feature is set, so the shaper applies the \
         font's own kern and liga."
            .into(),
        "surface raster, N32 premultiplied: set. surfaces::raster_n32_premul at the canvas's size in pixels, \
         cleared to the paper token."
            .into(),
        "source-over on encoded values: had by default. A new Paint blends SrcOver and the surface has no colour \
         space, so nothing is converted to linear light; swatches are Canvas::draw_rect with the token's colour, \
         not antialiased."
            .into(),
        "layout: each line is a paragraph of its own, laid out with Paragraph::layout(infinity) and again at the \
         ceiling of max_intrinsic_width(), then painted at x and y times the density. Nothing else of \
         ParagraphStyle or TextStyle is changed: no strut, no ellipsis, no line limit, no locale, left to right."
            .into(),
    ]);
    Ok(words)
}
