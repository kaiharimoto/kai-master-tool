//! Words laid out and drawn as Compose draws them: `SkParagraph`, a type role's file, size, weight, line height and
//! tracking, and Compose's own raster settings (`docs/rust/R3.md`, "The text raster").

use skia_safe::font::Edging;
use skia_safe::font_style::{Slant, Weight, Width};
use skia_safe::textlayout::{
    Paragraph, ParagraphBuilder, ParagraphStyle, PlaceholderAlignment, PlaceholderStyle, RectHeightStyle,
    RectWidthStyle, TextAlign, TextBaseline, TextDecoration, TextDirection, TextHeightBehavior, TextStyle,
};
use skia_safe::{Color, Font, FontHinting, FontStyle, Paint, PaintStyle};

use crate::fonts::Fonts;
use crate::press::Press;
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

/// `words` on one line at `size` pixels, tracked by `tracking` pixels, in one of the family's files: a picture's own words,
/// set at the size the picture was measured at and never at the page's text scale.
pub fn in_a_picture(
    fonts: &Fonts,
    (file, size, tracking): (&str, f32, f32),
    colour: Color,
    raster: Raster,
    words: &str,
) -> Paragraph {
    let mut text = TextStyle::new();
    text.set_color(colour);
    text.set_font_families(&[file]);
    let weight = if file == crate::fonts::MEDIUM { Weight::MEDIUM } else { Weight::NORMAL };
    text.set_font_style(FontStyle::new(weight, Width::NORMAL, Slant::Upright));
    text.set_font_size(size);
    text.set_letter_spacing(tracking);
    text.set_font_edging(raster.edging);
    text.set_font_hinting(raster.hinting);
    text.set_subpixel(raster.subpixel);
    let mut paragraph = build_with(fonts, &text, words);
    paragraph.layout(f32::INFINITY);
    paragraph
}

/// Whether `words` are read from the right: by the first of their letters that is read from either side, Hebrew's and Arabic's
/// among them, as `TextDirection.Content` has it. Words with no such letter are read from the left, as the app is.
#[must_use]
pub fn from_the_right(words: &str) -> bool {
    words
        .chars()
        .find_map(|c| match c {
            '\u{200e}' => Some(false),
            '\u{200f}' | '\u{61c}' => Some(true),
            _ if !c.is_alphabetic() => None,
            '\u{590}'..='\u{8ff}'
            | '\u{fb1d}'..='\u{fdff}'
            | '\u{fe70}'..='\u{feff}'
            | '\u{10800}'..='\u{10fff}'
            | '\u{1e800}'..='\u{1efff}' => Some(true),
            _ => Some(false),
        })
        .unwrap_or(false)
}

/// Sets a paragraph of `words` to be read from the side they are read from, `align` being where they would stand if that is
/// the left: a start is then the right (`TextAlign.Start`), and an end the left.
pub fn read_from_its_side(style: &mut ParagraphStyle, words: &str, align: TextAlign) {
    let right = from_the_right(words);
    if right {
        style.set_text_direction(TextDirection::RTL);
    }
    style.set_text_align(match align {
        TextAlign::Left if right => TextAlign::Right,
        TextAlign::Right if right => TextAlign::Left,
        align => align,
    });
}

/// The whole pixels the words of `paragraph`, laid out with no limit, ask for. `SkParagraph` says it to a hundredth, which
/// loses the sliver past a whole pixel ("2–0" is 25.004 wide, and is said to be 25); Compose rounds up what the line is.
pub fn asked(paragraph: &Paragraph) -> f32 {
    paragraph.max_intrinsic_width().max(paragraph.longest_line()).ceil()
}

/// `words` in a type role, laid out as wide as they ask: `SkParagraph` has no "as wide as the words", so it is laid out
/// with no limit to learn the width it asks for, and again in the next whole pixel, which is its box, as Compose's own
/// text does.
pub fn words(fonts: &Fonts, role: &TypeRole, colour: Color, density: f32, raster: Raster, words: &str) -> Paragraph {
    let mut paragraph = build(fonts, role, colour, density, raster, words);
    paragraph.layout(f32::INFINITY);
    paragraph.layout(asked(&paragraph));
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

/// How a run of words within others is set: what a reply's own emphasis asks for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Each a way a run may be set, and any of them together.
pub struct Look {
    /// In the family's medium.
    pub medium: bool,
    /// Leant, by the renderer: the family has no italic.
    pub italic: bool,
    /// In the face code is set in.
    pub code: bool,
    /// Underlined.
    pub underline: bool,
    /// In a colour other than the words about it: ink, within quiet ones.
    pub colour: Option<Color>,
}

/// A run of words within others: the bytes it holds, how it is set, and what a press on it does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Span {
    /// The bytes of the text it holds.
    pub of: std::ops::Range<usize>,
    /// How it is set.
    pub look: Look,
    /// What a press on it does, for a link.
    pub press: Option<Press>,
    /// The room it keeps for something that stands in the line, in pixels across and down: it is [`HELD`] then, which is neither drawn nor
    /// read, and the words' own children stand in these rooms, one each and in their order.
    pub room: Option<[f32; 2]>,
}

/// What stands in the words for something that is held in a line of them (`appendInlineContent`): one sign, as Skia counts it.
pub const HELD: &str = "\u{2022}";

/// Words as the kit's text node holds them: what they say and how, laid out at whatever width a layout gives.
#[derive(Clone, PartialEq)]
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
    /// Where the caret stands, as a byte offset into the text, and its colour, while a field has the keys.
    pub caret: Option<(usize, Color)>,
    /// The part that is chosen, as byte offsets, and the colour behind it.
    pub chosen: Option<((usize, usize), Color)>,
    /// Whether a line stands through them (`TextDecoration.LineThrough`).
    pub struck: bool,
    /// The runs of them set another way or pressed, in order and none over another.
    pub spans: Vec<Span>,
    /// Where they begin in what their field says, as a byte offset: more than nought where only a part of a long text is laid out.
    pub first: u32,
    /// Whether they are a one-line field's own, which stands a little taller while it is empty ([`Words::tall`]).
    pub field: bool,
    /// The least pixels a dp they may be set at where at their own they would be cut: what is whole at the letters' own size is
    /// not cut by larger ones, and is as large as there is room for. None where they never are.
    pub least: Option<f32>,
}

/// How wide the caret is, in dp (Compose's `DefaultCursorThickness`).
pub(crate) const CARET: f32 = 2.0;

/// Where a field's caret is, and where what is chosen of it began: byte offsets into its text, the same while nothing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caret {
    /// The caret.
    pub at: usize,
    /// Where the choosing began.
    pub from: usize,
}

impl Caret {
    /// A caret at `at` with nothing chosen.
    pub fn at(at: usize) -> Self {
        Caret { at, from: at }
    }

    /// The same in a text drawn in place of its own, `to` giving where a byte of the one stands in the other.
    #[must_use]
    pub fn over(self, to: impl Fn(usize) -> usize) -> Self {
        Caret { at: to(self.at), from: to(self.from) }
    }

    /// What is chosen, its start first; none while nothing is.
    pub fn chosen(self) -> Option<(usize, usize)> {
        (self.at != self.from).then(|| (self.at.min(self.from), self.at.max(self.from)))
    }
}

/// A text's UTF-16 units before the byte `at`, which is what `SkParagraph` counts in.
fn units_before(text: &str, at: usize) -> usize {
    text.char_indices().take_while(|(i, _)| *i < at).map(|(_, c)| c.len_utf16()).sum()
}

/// The byte offset of the UTF-16 unit `unit` of `text`, held to its end.
pub fn byte_of_unit(text: &str, unit: usize) -> usize {
    let mut seen = 0;
    for (i, c) in text.char_indices() {
        if seen >= unit {
            return i;
        }
        seen += c.len_utf16();
    }
    text.len()
}

/// A letter's box as it stands in its paragraph, and whether it is read from the right.
pub type Letter = (skia_safe::Rect, bool);

fn letter(paragraph: &Paragraph, units: std::ops::Range<usize>) -> Option<Letter> {
    let boxes = paragraph.get_rects_for_range(units, RectHeightStyle::Max, RectWidthStyle::Tight);
    boxes.first().map(|b| (b.rect, b.direct == TextDirection::RTL))
}

/// The letter that ends where `before` does, at the UTF-16 unit `unit` of `paragraph`, and whether it is a line break. What is
/// drawn as one (an emoji of several signs, a letter and its accent) has a box as a whole and none for a part of it, so it is
/// asked back sign by sign (`getBoxBackwardByOffset`): in the middle of such a one the letter is the one before that.
pub fn letter_before(paragraph: &Paragraph, before: &str, unit: usize) -> (Option<Letter>, bool) {
    let mut from = unit;
    for c in before.chars().rev() {
        from = from.saturating_sub(c.len_utf16());
        let found = letter(paragraph, from..unit);
        if found.is_some() || c == '\n' {
            return (found, c == '\n');
        }
    }
    (None, false)
}

/// The letter that begins where `after` does, at the UTF-16 unit `unit`, on the same line (`getBoxForwardByOffset`).
pub fn letter_after(paragraph: &Paragraph, after: &str, unit: usize) -> Option<Letter> {
    let mut to = unit;
    for c in after.chars() {
        to += c.len_utf16();
        let found = letter(paragraph, unit..to);
        if found.is_some() || c == '\n' {
            return found;
        }
    }
    None
}

/// Where the caret stands in `words` as laid out in `paragraph`, from its top left: left, top, width and height in pixels;
/// after the character before it, or at the start of the line a line break before it begins.
pub fn caret(words: &Words, paragraph: &Paragraph) -> Option<([f32; 4], Color)> {
    let (at, colour) = words.caret?;
    let at = at.min(words.text.len());
    let unit = units_before(&words.text, at);
    let line = words.role.line_height * words.density;
    let thick = (CARET * words.density).max(1.0);
    let before = words.text.get(..at).unwrap_or_default();
    // The letter before it, which it stands at the far side of, and the one after it, at whose near side it stands where a line
    // begins: each of them read from its own side, whatever the line is.
    let (last, broken) = letter_before(paragraph, before, unit);
    let next = letter_after(paragraph, words.text.get(at..).unwrap_or_default(), unit);
    let begins = |(n, right): Letter| if right { (n.right - thick).max(0.0) } else { n.left };
    // The right edge, where nothing stands on a line that is read from there.
    let edge = if from_the_right(&words.text) { (paragraph.max_width() - thick).max(0.0) } else { 0.0 };
    let place = match last {
        // An empty field's words are narrower than the caret, which stands over their edge: half of it is cut off.
        None if words.field && words.text.is_empty() => [0.0, 0.0, thick / 2.0, words.tall(paragraph) as f32],
        None => [next.map_or(edge, begins), 0.0, thick, line],
        Some((r, _)) if broken => {
            // The line the break begins: where the character after it stands, or under the last one.
            let next = next.filter(|(n, _)| n.top > r.top);
            next.map_or([edge, r.bottom, thick, line], |n| [begins(n), n.0.top, thick, n.0.height()])
        }
        Some((r, true)) => [(r.left - thick / 2.0).max(0.0), r.top, thick, r.height()],
        Some((r, false)) => [r.right, r.top, thick, r.height()],
    };
    if words.field && !broken && unit > 0 {
        // A one-line field's words are cut at their own width, and the caret after the last of them with them.
        // It is so many whole pixels wide, and its middle on one of them or between two (`cursor` in Compose).
        let thick = thick.floor();
        let middle = place[0] + thick / 2.0;
        let middle = if thick % 2.0 >= 1.0 { middle.floor() + 0.5 } else { middle.round() };
        let left = middle - thick / 2.0;
        let shown = (paragraph.max_width() - left).clamp((thick / 2.0).floor().max(1.0), thick);
        return Some(([left, place[1], shown, place[3]], colour));
    }
    // A caret at the end of a full line stays inside the field (`BasicTextField` keeps it whole).
    let most = (paragraph.max_width() - thick).max(0.0);
    Some(([place[0].min(most), place[1], place[2], place[3]], colour))
}

/// Where the part of `words` that is chosen stands in `paragraph`, from its top left, and the colour behind it.
pub fn chosen(words: &Words, paragraph: &Paragraph) -> Option<(Vec<[f32; 4]>, Color)> {
    let ((from, to), colour) = words.chosen.filter(|((from, to), _)| from < to)?;
    Some((boxes(&words.text, paragraph, (from, to)), colour))
}

/// The boxes, one a line, of the bytes `from..to` of `text` in `paragraph`, from its top left.
pub(crate) fn boxes(text: &str, paragraph: &Paragraph, (from, to): (usize, usize)) -> Vec<[f32; 4]> {
    let range = units_before(text, from)..units_before(text, to);
    let boxes = paragraph.get_rects_for_range(range, RectHeightStyle::Max, RectWidthStyle::Tight);
    boxes.iter().map(|b| [b.rect.left, b.rect.top, b.rect.width(), b.rect.height()]).collect()
}

/// How much taller than its role's line Compose draws the line of a one-line field with nothing in it: 21 pixels for 20, 43
/// for 40, 49 for 46 and 56 for 52.5, as the studio's trees have them.
const EMPTY_FIELD: f32 = 1.07;

impl Words {
    /// How far right of their box's left edge the paragraph is painted, so their glyphs stand where Compose's do: this Skia puts
    /// half of a letter's tracking before it, and Compose's own build puts it all after, so tracked words (Title) begin half
    /// a tracking to the side (measured by drawing the same lines with both, `docs/rust/R5.md`, R5.3).
    pub fn nudge(&self) -> f32 {
        let tracking = self.role.letter_spacing_thousandths_of_em / 1000.0 * self.role.size * self.density;
        -tracking / 2.0
    }

    /// How tall their box is, laid out in `paragraph`: the paragraph's own height, in whole pixels already. Words that say
    /// nothing are a line of their role (a cell with no answer, 20 pixels at one a dp and 52 at 2.625, the half let go). A one-line field with nothing in it
    /// yet has a line whose height Compose's Skia leaves as it comes, a little over the role's ([`EMPTY_FIELD`]).
    pub(crate) fn tall(&self, paragraph: &Paragraph) -> i32 {
        let line = self.role.line_height * self.density;
        match (self.text.is_empty(), self.field) {
            (true, true) => (line * EMPTY_FIELD).round() as i32,
            (true, false) => (line - 0.5).ceil() as i32,
            (false, _) => paragraph.height().ceil() as i32,
        }
    }

    /// How much taller than its role says a line comes out of Compose's Skia, in pixels: it shares the line's room over and
    /// under a font whose height it rounds to whole pixels, where that makes it less, and this one shares it by the height
    /// itself. A line is whole pixels tall, so at most sizes nothing shows of it but a baseline on the next row (a Label at
    /// 2.625 a dp), and at some the line is a pixel taller (a Title on a tablet, whose words are set at 1.15 their size).
    fn taller(&self) -> f32 {
        let size = self.role.size * self.density;
        self.fonts.face(&self.role.font).map_or(0.0, |face| {
            let (_, metrics) = Font::new(face, size).metrics();
            let tall = metrics.descent - metrics.ascent;
            (tall - tall.round()).max(0.0)
        })
    }

    /// Their text style.
    fn style(&self) -> TextStyle {
        let mut text = style(&self.role, self.colour, self.density, self.raster);
        let size = self.role.size * self.density;
        text.set_height((self.role.line_height * self.density + self.taller()) / size);
        text
    }

    /// A run's own style.
    fn run(&self, look: Look) -> TextStyle {
        let mut text = self.style();
        if look.code {
            text.set_font_families(&[crate::fonts::MONO]);
        } else if look.medium {
            text.set_font_families(&[crate::fonts::MEDIUM]);
        }
        let weight = if look.medium && !look.code { Weight::MEDIUM } else { Weight::from(self.role.weight) };
        let slant = if look.italic { Slant::Italic } else { Slant::Upright };
        text.set_font_style(FontStyle::new(weight, Width::NORMAL, slant));
        if look.underline {
            text.set_decoration_type(TextDecoration::UNDERLINE);
            text.set_decoration_color(self.colour);
        }
        if let Some(colour) = look.colour {
            text.set_color(colour);
        }
        text
    }

    /// The paragraph of words with runs in them; a run that is out of order or cuts a letter is passed over.
    fn runs(&self, paragraph: &ParagraphStyle) -> Paragraph {
        let mut paragraph = paragraph.clone();
        paragraph.set_fake_missing_font_styles(true);
        let mut builder = ParagraphBuilder::new(&paragraph, self.fonts.collection());
        let mut at = 0;
        for span in &self.spans {
            let Some(words) = self.text.get(span.of.clone()).filter(|_| span.of.start >= at) else { continue };
            builder.add_text(&self.text[at..span.of.start]);
            at = span.of.end;
            if let Some([wide, tall]) = span.room {
                let middle = PlaceholderAlignment::Middle;
                builder.add_placeholder(&PlaceholderStyle::new(wide, tall, middle, TextBaseline::Alphabetic, 0.0));
                continue;
            }
            builder.push_style(&self.run(span.look));
            builder.add_text(words);
            builder.pop();
        }
        builder.add_text(&self.text[at..]);
        builder.build()
    }

    /// What they say to who reads or hears them: all but the signs of what is held in them.
    pub(crate) fn said(&self) -> String {
        let (mut said, mut at) = (String::new(), 0);
        for held in self.spans.iter().filter(|span| span.room.is_some()).map(|span| &span.of) {
            said.push_str(self.text.get(at..held.start).unwrap_or_default());
            at = held.end;
        }
        said + self.text.get(at..).unwrap_or_default()
    }

    /// Where each run that can be pressed stands in `paragraph`, a rectangle a line: left, top, right and bottom.
    pub(crate) fn links(&self, paragraph: &Paragraph) -> Vec<(&Press, [f32; 4])> {
        let mut out = Vec::new();
        for (press, of) in self.spans.iter().filter_map(|span| Some((span.press.as_ref()?, &span.of))) {
            let units = units_before(&self.text, of.start)..units_before(&self.text, of.end);
            for line in paragraph.get_rects_for_range(units, RectHeightStyle::Max, RectWidthStyle::Tight) {
                let r = line.rect;
                out.push((press, [r.left, r.top, r.right, r.bottom]));
            }
        }
        out
    }

    /// Their paragraph, built but not laid out.
    pub fn paragraph(&self) -> Paragraph {
        self.typed_to(self.text.len())
    }

    /// The same with only the words up to the byte `to` seen: the rest keeps its room, so nothing moves as they are typed.
    pub fn typed_to(&self, to: usize) -> Paragraph {
        let mut paragraph_style = ParagraphStyle::new();
        paragraph_style.set_text_style(&self.style());
        paragraph_style.set_text_height_behavior(TextHeightBehavior::All);
        paragraph_style.set_fake_missing_font_styles(thickened(&self.style()));
        paragraph_style.set_replace_tab_characters(true);
        read_from_its_side(&mut paragraph_style, &self.text, self.align);
        if let Some(lines) = self.max_lines {
            paragraph_style.set_max_lines(lines);
            paragraph_style.set_ellipsis("\u{2026}");
        }
        if !self.spans.is_empty() {
            return self.runs(&paragraph_style);
        }
        let mut builder = ParagraphBuilder::new(&paragraph_style, self.fonts.collection());
        let span = self.composing.filter(|(start, end)| {
            start < end
                && *end <= self.text.len()
                && self.text.is_char_boundary(*start)
                && self.text.is_char_boundary(*end)
        });
        if let Some((start, end)) = span {
            builder.add_text(&self.text[..start]);
            let mut underlined = self.style();
            underlined.set_decoration_type(TextDecoration::UNDERLINE);
            underlined.set_decoration_color(self.colour);
            builder.push_style(&underlined);
            builder.add_text(&self.text[start..end]);
            builder.pop();
            builder.add_text(&self.text[end..]);
            return builder.build();
        }
        if self.struck {
            let mut struck = self.style();
            struck.set_decoration_type(TextDecoration::LINE_THROUGH);
            struck.set_decoration_color(self.colour);
            builder.push_style(&struck);
            builder.add_text(&self.text);
            return builder.build();
        }
        let (typed, rest) = self.text.split_at_checked(to).unwrap_or((&self.text, ""));
        builder.add_text(typed);
        if !rest.is_empty() {
            let mut unseen = self.style();
            unseen.set_color(self.colour.with_a(0));
            builder.push_style(&unseen);
            builder.add_text(rest);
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
    paragraph.layout(asked(&paragraph));
    paragraph
}

fn build(fonts: &Fonts, role: &TypeRole, colour: Color, density: f32, raster: Raster, words: &str) -> Paragraph {
    build_with(fonts, &style(role, colour, density, raster), words)
}

/// Whether Skia thickens the face: only for what asks for more than the family's two weights, which is a hub's name on a World's
/// board. Every other face is drawn as its file has it.
fn thickened(text: &TextStyle) -> bool {
    *text.font_style().weight() > *Weight::MEDIUM
}

fn build_with(fonts: &Fonts, text: &TextStyle, words: &str) -> Paragraph {
    let mut paragraph_style = ParagraphStyle::new();
    paragraph_style.set_text_style(text);
    // Nothing is trimmed above the first line's ascent or below the last line's descent.
    paragraph_style.set_text_height_behavior(TextHeightBehavior::All);
    paragraph_style.set_fake_missing_font_styles(thickened(text));
    // A tab is a space, as Compose has it: no face has a glyph for one.
    paragraph_style.set_replace_tab_characters(true);
    read_from_its_side(&mut paragraph_style, words, TextAlign::Left);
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
    fn a_caret_stands_after_what_it_follows_and_on_the_line_a_break_begins() {
        let fonts = Fonts::new().expect("the fonts");
        let role = &tokens().types.text;
        let place = |text: &str, at: usize| {
            let words = Words {
                fonts: fonts.clone(),
                role: role.clone(),
                colour: Color::BLACK,
                density: 1.0,
                raster: Raster::compose(),
                text: text.to_string(),
                align: TextAlign::Left,
                max_lines: None,
                composing: None,
                struck: false,
                first: 0,
                caret: Some((at, Color::BLACK)),
                chosen: None,
                field: true,
                least: None,
                spans: Vec::new(),
            };
            let mut paragraph = words.paragraph();
            paragraph.layout(200.0);
            caret(&words, &paragraph).expect("a caret").0
        };
        let whole = |r: [f32; 4]| (r[1].round() as i32, r[3].round() as i32);
        assert_eq!((place("", 0)[0] as i32, whole(place("", 0)), place("", 0)[2] as i32), (0, (0, 21), 1));
        assert_eq!(place("neue", 0)[0] as i32, 0);
        assert!(place("neue", 4)[0] > place("neue", 1)[0] && place("neue", 1)[0] > 0.0);
        // Two units and four bytes past a letter of two bytes, and the same place its text alone ends at.
        assert!((place("\u{e9}\u{1f600}a", 6)[0] - place("\u{e9}\u{1f600}", 6)[0]).abs() < 0.01);
        assert_eq!((place("one\ntwo", 4)[0] as i32, whole(place("one\ntwo", 4))), (0, (20, 20)));
        assert_eq!((place("one\n", 4)[0] as i32, whole(place("one\n", 4))), (0, (20, 20)));
        assert_eq!(whole(place("one\ntwo", 3)), (0, 20));
        assert_eq!((byte_of_unit("\u{e9}\u{1f600}a", 3), byte_of_unit("ab", 9)), (6, 2));
    }

    /// `text` in a page 300 wide, a field's where the caret stands `at` in it: how wide it asks to be, and it laid out.
    #[cfg(target_os = "linux")]
    fn laid_in_300(fonts: &Fonts, text: &str, align: TextAlign, at: Option<usize>) -> (f32, Paragraph, Words) {
        let words = Words {
            fonts: fonts.clone(),
            role: tokens().types.text.clone(),
            colour: Color::BLACK,
            density: 1.0,
            raster: Raster::compose(),
            text: text.to_string(),
            align,
            max_lines: (!text.contains('\n')).then_some(1),
            composing: None,
            struck: false,
            first: 0,
            caret: at.map(|at| (at, Color::BLACK)),
            chosen: None,
            field: at.is_some(),
            spans: Vec::new(),
            least: None,
        };
        let mut paragraph = words.paragraph();
        paragraph.layout(f32::INFINITY);
        let asked = asked(&paragraph);
        paragraph.layout(300.0);
        (asked, paragraph, words)
    }

    /// B578: a made-up sentence in Arabic ("two cards here."), and the same in Hebrew.
    #[test]
    #[cfg(target_os = "linux")]
    fn what_a_person_writes_is_read_from_its_own_side() {
        const ARABIC: &str = "\u{628}\u{637}\u{627}\u{642}\u{62a}\u{627}\u{646} \u{647}\u{646}\u{627}.";
        const HEBREW: &str = "\u{5e9}\u{5ea}\u{5d9} \u{5e7}\u{5dc}\u{5e4}\u{5d9}\u{5dd}.";
        let said = [ARABIC, HEBREW, "Two cards here.", "40 / 15", "", "\u{201c}40\u{201d} \u{5e9}", "Two \u{5e9}"];
        assert_eq!(said.map(from_the_right), [true, true, false, false, false, true, false]);
        let fonts = Fonts::for_a_person().expect("the fonts");
        let laid = |text: &str, align, at| laid_in_300(&fonts, text, align, at);
        // Where the full stop stands, and the first letter.
        let ends = |text: &str, align| {
            let (asked, paragraph, _) = laid(text, align, None);
            assert!(asked > 30.0 && asked < 200.0, "{asked}");
            let last = text.len();
            (boxes(text, &paragraph, (last - 1, last))[0][0], boxes(text, &paragraph, (0, 2))[0][0], asked)
        };
        for text in [ARABIC, HEBREW] {
            let (stop, first, asked) = ends(text, TextAlign::Left);
            assert!(first > 280.0 && stop < 302.0 - asked && stop > 298.0 - asked, "{stop} {first} {asked}");
            assert!(ends(text, TextAlign::Right).0 < 2.0, "an end is its left");
        }
        let (stop, first, _) = ends("Two cards here.", TextAlign::Left);
        assert!(first < 1.0 && stop > 60.0);
        // The caret: at the right before its first letter, at the left after its last, and past the first letter between them.
        let caret_at = |text: &str, at| {
            let (_, paragraph, words) = laid(text, TextAlign::Left, Some(at));
            caret(&words, &paragraph).expect("a caret").0[0]
        };
        let [start, next, end] = [0, 2, HEBREW.len()].map(|at| caret_at(HEBREW, at));
        assert!(start > 296.0 && next < start - 4.0 && end < next - 30.0, "{start} {next} {end}");
        assert!(caret_at("Two", 0) < 1.0 && caret_at("Two", 3) > 15.0);
        // In a line of both, at every place: the far side of the letter before it, as that one is read.
        let word = HEBREW.trim_end_matches('.');
        for text in [
            format!("{word} Two "),
            format!("{word} 40/15."),
            format!("{ARABIC} Deck 40 "),
            format!("Two {word} b"),
            format!("({word}) 3x"),
        ] {
            let mut was = None;
            for (at, c) in text.char_indices() {
                let end = at + c.len_utf8();
                let (_, paragraph, _) = laid(&text, TextAlign::Left, None);
                let units = units_before(&text, at)..units_before(&text, end);
                let letter = &paragraph.get_rects_for_range(units, RectHeightStyle::Max, RectWidthStyle::Tight)[0];
                let far = if letter.direct == TextDirection::RTL { letter.rect.left } else { letter.rect.right };
                let stands = caret_at(&text, end);
                assert!(
                    (stands - far).abs() <= CARET + 0.5,
                    "{text:?} after {end}: {stands}, and the letter's end {far}"
                );
                assert!(was != Some(stands), "{text:?} after {end}: it did not move");
                was = Some(stands);
            }
        }
        // A line that begins with Hebrew in a note read from the left: behind that word, where the next letter goes.
        assert!(caret_at(&format!("Two\n{word} b"), 4) > 30.0);
    }

    /// Lines of letters, some of them several signs each: an emoji joined of two, one with a skin's colour, flags, a heart with its
    /// selector, a family, an accent apart, points under Hebrew, and Arabic beside them.
    #[cfg(target_os = "linux")]
    const ONE_OF_SEVERAL: [&[&str]; 8] = [
        &["a", "b", " ", "\u{1f469}\u{200d}\u{1f680}", "c"],
        &["\u{1f44d}\u{1f3fd}", " ", "o", "k"],
        &["g", "o", "\u{1f1eb}\u{1f1f7}", "\u{1f1ef}\u{1f1f5}", "!"],
        &["\u{2764}\u{fe0f}", "a", "\u{2764}\u{fe0f}"],
        &["o", "f", " ", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}", " ", "4"],
        &["a", "b", " ", "e\u{301}", "x", "e\u{301}"],
        &["\u{5e9}\u{5c1}\u{5b8}", "\u{5dc}", "\u{5d5}\u{5b9}", "\u{5dd}", " ", "a"],
        &["\u{645}", "\u{631}", " ", "\u{1f469}\u{200d}\u{1f680}", " ", "o", "e\u{301}", " ", "\u{62f}"],
    ];

    /// B578: letters drawn as one of several signs, which have a box as a whole and none for a part: a caret after one stands at its
    /// end, and in the middle of it between the one before and that.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_caret_stands_after_an_emoji_of_several_signs() {
        let fonts = Fonts::for_a_person().expect("the fonts");
        let laid = |text: &str, align, at| laid_in_300(&fonts, text, align, at);
        let caret_at = |text: &str, at| {
            let (_, paragraph, words) = laid(text, TextAlign::Left, Some(at));
            caret(&words, &paragraph).expect("a caret").0[0]
        };
        for text in ONE_OF_SEVERAL {
            let whole: String = text.concat();
            let (_, paragraph, _) = laid(&whole, TextAlign::Left, None);
            let (mut end, mut was) = (0, caret_at(&whole, 0));
            for one in text {
                let from = end;
                end += one.len();
                let units = units_before(&whole, from)..units_before(&whole, end);
                let boxes = paragraph.get_rects_for_range(units, RectHeightStyle::Max, RectWidthStyle::Tight);
                let right = boxes[0].direct == TextDirection::RTL;
                let far = if right {
                    boxes.iter().map(|b| b.rect.left).fold(f32::MAX, f32::min)
                } else {
                    boxes.iter().map(|b| b.rect.right).fold(0.0, f32::max)
                };
                let stands = caret_at(&whole, end);
                assert!(
                    (stands - far).abs() <= CARET + 0.5,
                    "{whole:?} after {end}: {stands}, and the letter's end {far}"
                );
                for (at, _) in one.char_indices().skip(1) {
                    let within = caret_at(&whole, from + at);
                    let near = |a: f32, b: f32| within >= a.min(b) - CARET && within <= a.max(b) + CARET;
                    assert!(near(was, stands), "{whole:?} within {one:?}: {within}, not between {was} and {stands}");
                }
                was = stands;
            }
        }
    }

    #[test]
    fn words_stand_where_compose_s_skia_puts_them() {
        let fonts = Fonts::new().expect("the fonts");
        let roles = &tokens().types;
        let words = |role: &TypeRole, density: f32| Words {
            fonts: fonts.clone(),
            role: role.clone(),
            colour: Color::BLACK,
            density,
            raster: Raster::compose(),
            text: "Main 40".to_string(),
            align: TextAlign::Left,
            max_lines: None,
            composing: None,
            struck: false,
            first: 0,
            caret: None,
            chosen: None,
            field: false,
            least: None,
            spans: Vec::new(),
        };
        // Skiko 0.144.6's own baselines (`alphabeticBaseline`), at 1, 2, 2.625 and 3 pixels a dp.
        for (role, theirs) in [
            (&roles.label, [12.32, 24.78, 32.555, 36.96]),
            (&roles.text, [15.08, 30.16, 39.48, 45.24]),
            (&roles.text_medium, [15.08, 30.16, 39.48, 45.24]),
            (&roles.title, [21.4, 42.4, 55.675, 63.7]),
        ] {
            for (density, baseline) in [1.0f32, 2.0, 2.625, 3.0].into_iter().zip(theirs) {
                let mut paragraph = words(role, density).paragraph();
                paragraph.layout(f32::INFINITY);
                let ours = paragraph.alphabetic_baseline();
                assert!((ours - baseline).abs() < 0.011, "{role:?} at {density}: {ours}, and Compose's {baseline}");
            }
        }
        // A tablet's title, its words at 1.15 their size: a line of 64.4 pixels is 65 there (`tablet-help`'s own title).
        let mut title = words(&roles.title, 2.3).paragraph();
        title.layout(f32::INFINITY);
        assert_eq!(title.height().to_bits(), 65f32.to_bits());
        // Title's tracking, a hundredth of its size tighter: half of it, which this Skia puts before the first letter.
        assert!((words(&roles.title, 2.0).nudge() - 0.2).abs() < 1e-4);
        assert!(words(&roles.text, 2.0).nudge().abs() < 1e-6);
    }

    #[test]
    fn words_that_say_nothing_are_a_line_and_an_empty_field_a_pixel_more() {
        let fonts = Fonts::new().expect("the fonts");
        let tall_at = |text: &str, field: bool, density: f32| {
            let words = Words {
                fonts: fonts.clone(),
                role: tokens().types.text.clone(),
                colour: Color::BLACK,
                density,
                raster: Raster::compose(),
                text: text.to_string(),
                align: TextAlign::Left,
                max_lines: None,
                composing: None,
                struck: false,
                first: 0,
                caret: None,
                chosen: None,
                field,
                least: None,
                spans: Vec::new(),
            };
            let mut paragraph = words.paragraph();
            paragraph.layout(200.0);
            words.tall(&paragraph)
        };
        let tall = |text: &str, field: bool| tall_at(text, field, 1.0);
        assert_eq!([2.0, 2.3, 2.625].map(|density| tall_at("", true, density)), [43, 49, 56]);
        assert_eq!([tall("", false), tall("", true), tall("a", false), tall("a", true)], [20, 21, 20, 20]);
    }

    /// What a person reads is drawn from the system's fonts where the family has no letter for it, on the same lines, and from
    /// the family where it has.
    #[test]
    fn a_letter_the_family_lacks_is_the_system_s_and_changes_nothing_else() {
        let role = &tokens().types.text;
        let (own, persons) = (Fonts::new().expect("the fonts"), Fonts::for_a_person().expect("the fonts"));
        let set = |fonts: &Fonts, said: &str| {
            let mut line = build(fonts, role, Color::BLACK, 1.0, Raster::compose(), said);
            line.layout(1000.0);
            // Whether the font it is drawn in has a letter for it.
            let has = said.chars().next().is_some_and(|c| line.get_font_at(0).unichar_to_glyph(c as i32) != 0);
            (line.max_intrinsic_width().to_bits(), line.height().to_bits(), has)
        };
        assert_eq!(set(&own, "Two words"), set(&persons, "Two words"));
        // A system with no font for it draws the box still: its own to say.
        if skia_safe::FontMgr::new().match_family_style_character("", FontStyle::normal(), &[], 0x436).is_some() {
            assert_eq!((set(&own, "\u{436}").2, set(&persons, "\u{436}").2), (false, true));
            assert_eq!(set(&own, "\u{436}").1, set(&persons, "\u{436}").1, "a line is as tall");
        }
    }

    /// What is held in a line stands in the room kept for it, goes on to the next line with the words, and leaves no sign in what is said.
    #[test]
    fn what_is_held_among_words_has_its_room_in_the_line() {
        use crate::layout::{Constraints, INFINITY, Kind, Modifier, Node, measure};
        let fonts = Fonts::new().expect("the fonts");
        let role = &tokens().types.text;
        let text = format!("Willow and {HELD}Lantern");
        let from = "Willow and ".len();
        let words = |room: Option<[f32; 2]>| {
            let of = from..from + HELD.len();
            let mut node = Node::text(Words {
                spans: vec![Span { of, room, ..Span::default() }],
                fonts: fonts.clone(),
                role: role.clone(),
                colour: Color::BLACK,
                density: 1.0,
                raster: Raster::compose(),
                text: text.clone(),
                align: TextAlign::Left,
                max_lines: None,
                composing: None,
                struck: false,
                first: 0,
                caret: None,
                chosen: None,
                field: false,
                least: None,
            });
            node.children = vec![Node::space().with(Modifier::Width(13)).with(Modifier::Height(19))];
            node
        };
        let within = |wide: i32| Constraints::up_to(wide, INFINITY);
        let one = measure(&words(Some([17.0, 19.6])), within(400));
        assert_eq!(one.text.as_deref(), Some("Willow and Lantern"));
        let held = one.children[0].bounds;
        assert_eq!((held.width, held.height), (13, 19));
        assert!(held.x > 60 && held.x + 17 < one.bounds.width, "between the words: {held:?} in {:?}", one.bounds);
        let wider = measure(&words(Some([37.0, 19.6])), within(400));
        assert_eq!(wider.bounds.width, one.bounds.width + 20);
        // Where there is no room after the words before it, it is on the line under them.
        let two = measure(&words(Some([17.0, 19.6])), within(held.x + 10));
        assert_eq!((two.children[0].bounds.x, two.bounds.height), (0, 2 * one.bounds.height));
        // A sign with no room is a sign, and nothing stands in it.
        let none = measure(&words(None), within(400));
        assert!(none.children.is_empty() && none.text.is_some_and(|said| said.contains(HELD)));
        let Kind::Text(own) = &words(Some([17.0, 19.6])).kind else { panic!("words") };
        assert_eq!(own.said(), "Willow and Lantern");
    }

    /// Compose has Skia set a tab as a space (`ParagraphBuilder`, `replaceTabCharacters`): no face here has a glyph for one.
    #[test]
    fn a_tab_is_a_space_and_never_an_empty_box() {
        let fonts = Fonts::new().expect("the fonts");
        let role = &tokens().types.text;
        let set = |text: &str| {
            let words = Words {
                spans: Vec::new(),
                fonts: fonts.clone(),
                role: role.clone(),
                colour: Color::BLACK,
                density: 1.0,
                raster: Raster::compose(),
                text: text.into(),
                align: TextAlign::Left,
                max_lines: None,
                composing: None,
                struck: false,
                first: 0,
                caret: None,
                chosen: None,
                field: false,
                least: None,
            };
            let mut paragraph = words.paragraph();
            paragraph.layout(1000.0);
            let line = super::words(&fonts, role, Color::BLACK, 1.0, Raster::compose(), text);
            [&paragraph, &line].map(|p| p.max_intrinsic_width().to_bits())
        };
        assert_eq!(set("Two\twords"), set("Two words"));
    }

    #[test]
    fn a_sliver_past_a_whole_pixel_asks_for_the_next() {
        let fonts = Fonts::new().expect("the fonts");
        let wide = |said: &str| {
            words(&fonts, &tokens().types.text, Color::BLACK, 1.0, Raster::compose(), said).max_width().to_bits()
        };
        // As the studio's pictures of Prep have them.
        let theirs =
            [("2\u{2013}0", 26.0f32), ("0\u{2013}2", 26.0), ("Or another deck, by name", 166.0), ("Draw", 34.0)];
        for (said, width) in theirs {
            assert_eq!(wide(said), width.to_bits(), "{said}");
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
