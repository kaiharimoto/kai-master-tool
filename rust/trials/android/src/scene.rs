//! What the trial draws, with no window in it: R0's type specimen (its eight lines and four swatches, at their places)
//! in the kit's own fonts, text and tokens, then a text field, the last touch, and what each input path delivered.
//! The Android shell draws it on a GPU surface; the host example draws it on a raster one, so the picture can be judged
//! on a machine with no emulator.

use neue_kit::fonts::Fonts;
use neue_kit::text::{self, Raster};
use neue_kit::tokens::{self, Colors, Look, TypeRole};
use serde::Deserialize;
use skia_safe::textlayout::{Paragraph, RectHeightStyle, RectWidthStyle};
use skia_safe::{Canvas, Color, Paint, PaintStyle, Point, Rect};

/// The specimen's sidecar for the light look at density 2. Only its page is read (the words, their roles and places,
/// the swatches): its measures and pixels are Kotlin's answers and are ignored.
const SPECIMEN: &str = include_str!("../../../../fixtures/ui/specimen/specimen-light-2x.json");

/// Room left at the top for the status bar, in dp.
pub const TOP: f32 = 48.0;
/// The specimen page's height, in dp; the field stands under it.
const PAGE: f32 = 336.0;
/// The field's height, in dp.
const FIELD_HEIGHT: f32 = 48.0;
/// The field's widest, in dp.
const FIELD_WIDTH: f32 = 560.0;
/// The margin round everything, in dp, as the specimen's own.
const MARGIN: f32 = 24.0;

#[derive(Deserialize)]
struct Page {
    lines: Vec<Line>,
    swatches: Vec<Swatch>,
}

#[derive(Deserialize)]
struct Line {
    text: String,
    style: String,
    colour: String,
    x: f32,
    y: f32,
}

/// One swatch of the specimen: a square filled with each token of `layers` in turn.
#[derive(Deserialize, Clone)]
pub struct Swatch {
    /// The tokens, the first at the bottom.
    pub layers: Vec<String>,
    /// Its side, in dp.
    pub size: f32,
    /// Its left, in dp.
    pub x: f32,
    /// Its top, in dp.
    pub y: f32,
}

/// The kit's fonts and the specimen's page, made once.
pub struct Kit {
    fonts: Fonts,
    page: Page,
    colors: Colors,
}

impl Kit {
    /// The fonts and the page, or why not.
    pub fn new() -> Result<Self, String> {
        let page: Page = serde_json::from_str(SPECIMEN).map_err(|e| format!("specimen: {e}"))?;
        Ok(Kit { fonts: Fonts::new()?, page, colors: *tokens::tokens().colors(Look::Light, false) })
    }

    /// The specimen's swatches.
    pub fn swatches(&self) -> &[Swatch] {
        &self.page.swatches
    }

    /// The paper.
    pub fn paper(&self) -> Color {
        self.colors.paper
    }

    /// How many lines the specimen draws.
    pub fn lines(&self) -> usize {
        self.page.lines.len()
    }

    /// A swatch's colour as the page shows it: each layer drawn over paper, source over.
    pub fn swatch_colour(&self, swatch: &Swatch) -> Color {
        let mut colour = blend(self.colors.paper, self.colors.paper);
        for layer in &swatch.layers {
            colour = blend(colour, self.token(layer));
        }
        colour
    }

    fn token(&self, name: &str) -> Color {
        let c = &self.colors;
        match name {
            "paper" => c.paper,
            "ink" => c.ink,
            "quiet" => c.quiet,
            "selection" => c.selection,
            "veil" => c.veil,
            "caret" => c.caret,
            "ink25" => c.ink25,
            "ink12" => c.ink12,
            "ink06" => c.ink06,
            _ => Color::from_argb(255, 255, 0, 255),
        }
    }

    fn role(name: &str) -> &'static TypeRole {
        let types = &tokens::tokens().types;
        match name {
            "label" => &types.label,
            "textMedium" => &types.text_medium,
            "title" => &types.title,
            _ => &types.text,
        }
    }

    fn words(&self, role: &str, colour: Color, density: f32, words: &str) -> Paragraph {
        text::words(&self.fonts, Self::role(role), colour, density, Raster::compose(), words)
    }
}

/// Source over on 8-bit encoded values, as the specimen's reference blends.
fn blend(under: Color, over: Color) -> Color {
    let a = f32::from(over.a()) / 255.0;
    let mix = |u: u8, o: u8| (f32::from(o) * a + f32::from(u) * (1.0 - a)).round() as u8;
    Color::from_argb(255, mix(under.r(), over.r()), mix(under.g(), over.g()), mix(under.b(), over.b()))
}

/// Where a touch landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// Inside the text field.
    Field,
    /// Anywhere else.
    Page,
}

/// The last touch, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    /// Across.
    pub x: f32,
    /// Down.
    pub y: f32,
    /// Started, moved, ended or cancelled.
    pub phase: &'static str,
    /// What it landed on.
    pub hit: Hit,
}

/// What the input method holds, as GameActivity's text input reports it: its text, the selection and the composing
/// region. android-activity does not say what the spans count; GameTextInput takes them from Java's `Editable`, so they
/// are read as UTF-16 code units, which is also what `SkParagraph` counts (a device check: ASCII cannot tell).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ime {
    /// The whole text the input method keeps for the field.
    pub text: String,
    /// The selection's start and end.
    pub selection: (usize, usize),
    /// The span being composed, if any.
    pub compose: Option<(usize, usize)>,
}

/// Everything the scene shows that changes.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Whether the field has the keyboard.
    pub focused: bool,
    /// What arrived as key events with text.
    pub keys: String,
    /// What the input method last reported, if it ever did.
    pub ime: Option<Ime>,
    /// The last touch.
    pub touch: Option<Touch>,
    /// Surfaces made so far: 1 at the first, one more after each return from the background.
    pub surface: u32,
    /// Frames drawn on this surface.
    pub frame: u64,
    /// The GL renderer's name, or the raster's.
    pub renderer: String,
    /// The window's size in pixels.
    pub size: (i32, i32),
    /// Pixels a dp.
    pub density: f32,
}

impl State {
    /// What the field shows: the input method's text once it has spoken, else what the keys typed.
    pub fn typed(&self) -> &str {
        match &self.ime {
            Some(ime) if !ime.text.is_empty() => &ime.text,
            _ => &self.keys,
        }
    }
}

/// The field's rectangle in pixels, for a window `width` pixels wide at `density`.
pub fn field(width: i32, density: f32) -> Rect {
    let left = MARGIN * density;
    let width = (width as f32 - 2.0 * left).min(FIELD_WIDTH * density);
    let top = (TOP + PAGE) * density;
    Rect::from_xywh(left, top, width, FIELD_HEIGHT * density)
}

/// Draws the whole scene.
pub fn draw(canvas: &Canvas, kit: &Kit, state: &State) {
    let d = state.density;
    let c = kit.colors;
    canvas.clear(c.paper);

    // The specimen: each line at its place in its role and token, each swatch layer by layer.
    for line in &kit.page.lines {
        let paragraph = kit.words(&line.style, kit.token(&line.colour), d, &line.text);
        paragraph.paint(canvas, Point::new(line.x * d, (TOP + line.y) * d));
    }
    for swatch in &kit.page.swatches {
        let square = Rect::from_xywh(swatch.x * d, (TOP + swatch.y) * d, swatch.size * d, swatch.size * d);
        for layer in &swatch.layers {
            canvas.draw_rect(square, &fill(kit.token(layer)));
        }
    }

    // The field: a rule round it, the words in it, a caret when it has the keyboard, the composing span underlined.
    let field = field(state.size.0, d);
    canvas.draw_rect(field, &stroke(if state.focused { c.ink } else { c.quiet }, d.round().max(1.0)));
    let inset = 12.0 * d;
    let typed = state.typed();
    let (words, colour) = if typed.is_empty() { ("Tap here to type", c.quiet) } else { (typed, c.ink) };
    let paragraph = kit.words("text", colour, d, words);
    let at = Point::new(field.left + inset, field.center_y() - paragraph.height() / 2.0);
    paragraph.paint(canvas, at);
    if let Some(Ime { compose: Some((start, end)), text, .. }) = &state.ime
        && !typed.is_empty()
        && text == typed
    {
        let units = text.encode_utf16().count();
        let range = (*start).min(*end).min(units)..(*start).max(*end).min(units);
        for found in paragraph.get_rects_for_range(range, RectHeightStyle::Tight, RectWidthStyle::Tight) {
            let r = found.rect;
            let y = at.y + r.bottom + d;
            canvas.draw_line((at.x + r.left, y), (at.x + r.right, y), &stroke(c.ink, d.round().max(1.0)));
        }
    }
    if state.focused {
        let x = at.x + if typed.is_empty() { 0.0 } else { paragraph.max_intrinsic_width() } + d;
        canvas.draw_line((x, field.top + inset), (x, field.bottom - inset), &stroke(c.caret, (2.0 * d).round()));
    }

    // What each input path delivered, and where the frame came from.
    let ime = match &state.ime {
        None => "nothing yet".to_owned(),
        Some(ime) => match ime.compose {
            Some((s, e)) => format!("\u{201c}{}\u{201d} composing {s}\u{2013}{e}", ime.text),
            None => format!("\u{201c}{}\u{201d}", ime.text),
        },
    };
    let touch = match state.touch {
        None => "none yet".to_owned(),
        Some(t) => {
            format!("{:.0}, {:.0} {} on the {}", t.x, t.y, t.phase, if t.hit == Hit::Field { "field" } else { "page" })
        }
    };
    let status = [
        format!(
            "Surface {} \u{b7} frame {} \u{b7} {}\u{d7}{} at {:.3}",
            state.surface, state.frame, state.size.0, state.size.1, d
        ),
        format!("Renderer {}", state.renderer),
        format!("Touch {touch}"),
        format!("Keys \u{201c}{}\u{201d}", state.keys),
        format!("Input method {ime}"),
    ];
    let mut y = field.bottom + 16.0 * d;
    for line in status {
        let paragraph = kit.words("label", c.ink, d, &line);
        paragraph.paint(canvas, Point::new(field.left, y));
        y += 20.0 * d;
    }

    // The last touch: a ring and a cross where it landed.
    if let Some(t) = state.touch {
        let paint = stroke(c.ink, (2.0 * d).round());
        canvas.draw_circle((t.x, t.y), 24.0 * d, &paint);
        canvas.draw_line((t.x - 32.0 * d, t.y), (t.x + 32.0 * d, t.y), &paint);
        canvas.draw_line((t.x, t.y - 32.0 * d), (t.x, t.y + 32.0 * d), &paint);
    }
}

fn fill(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint
}

fn stroke(colour: Color, width: f32) -> Paint {
    let mut paint = fill(colour);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint.set_anti_alias(true);
    paint
}
