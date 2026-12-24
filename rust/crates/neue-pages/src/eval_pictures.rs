//! The decklist pictures of Test scores, drawn (`ai/EvalPictures.kt`): each list laid out in its look and painted off any window,
//! ink on paper or paper on ink, the same in every theme. One is drawn afresh for each question and never kept.
//!
//! The words are Kotlin's; the faces are the app's own bundled ones, where Kotlin takes the system's sans, serif and
//! monospaced: a picture is the same here on every computer.

use neue_core::ai::chat::Image as Attached;
use neue_core::ai::eval::decklist_pictures::{DecklistPicture, Look};
use neue_core::kotlin;
use neue_core::kotlin::random::Random;
use neue_core::ydk::deck_exports::base64;
use skia_safe::font_style::{Slant, Weight, Width};
use skia_safe::textlayout::{
    FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, TextStyle, TypefaceFontProvider,
};
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, EncodedImageFormat, FontMgr, FontStyle, Image, ImageInfo, Paint, Point, Rect,
    surfaces,
};

const FACES: [(&str, &[u8]); 6] = [
    (SANS, include_bytes!("../../../../app/table/src/commonMain/composeResources/font/inter_regular.ttf")),
    (SANS_BOLD, include_bytes!("../../../../app/table/src/commonMain/composeResources/font/inter_bold.ttf")),
    (SERIF, include_bytes!("../../../../app/neue/src/commonMain/composeResources/font/slide_playfair_regular.ttf")),
    (SERIF_BOLD, include_bytes!("../../../../app/neue/src/commonMain/composeResources/font/slide_playfair_bold.ttf")),
    (MONO, include_bytes!("../../../../app/table/src/commonMain/composeResources/font/jetbrainsmono_regular.ttf")),
    (MONO_BOLD, include_bytes!("../../../../app/table/src/commonMain/composeResources/font/jetbrainsmono_medium.ttf")),
];
const SANS: &str = "sans";
const SANS_BOLD: &str = "sans-bold";
const SERIF: &str = "serif";
const SERIF_BOLD: &str = "serif-bold";
const MONO: &str = "mono";
const MONO_BOLD: &str = "mono-bold";

const INK: Color = Color::BLACK;
const PAPER: Color = Color::WHITE;

/// A colour, some of it.
fn part(colour: Color, share: f32) -> Color {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // A share is from 0 to 1.
    let alpha = (share * 255.0 + 0.5) as u8;
    colour.with_a(alpha)
}

/// A count or a place in pixels, as the canvas takes it.
#[allow(clippy::cast_precision_loss)] // A picture is a few thousand pixels at the most.
fn px(n: i32) -> f32 {
    n as f32
}

#[allow(clippy::cast_possible_truncation)] // The same.
fn whole(x: f32) -> i32 {
    x.ceil() as i32
}

/// Words laid out, in their colour.
struct Words {
    set: Paragraph,
    at: (f32, f32),
}

/// A line or a band: its box and its colour.
struct Mark(Rect, Color);

/// A picture laid out and not yet drawn.
struct Plan {
    size: (i32, i32),
    paper: Color,
    words: Vec<Words>,
    marks: Vec<Mark>,
}

/// What measures its words.
struct Type(FontCollection);

/// How a line is set: its face, its size and its colour.
type Set = (&'static str, f32, Color);

impl Type {
    fn new() -> Result<Self, String> {
        let manager = FontMgr::custom_empty().unwrap_or_default();
        let mut provider = TypefaceFontProvider::new();
        for (name, bytes) in FACES {
            let face = manager.new_from_data(bytes, None).ok_or_else(|| format!("{name}: not a font"))?;
            provider.register_typeface(face, name);
        }
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(FontMgr::from(provider));
        collection.disable_font_fallback();
        Ok(Type(collection))
    }

    /// `text` on one line, or within `wrap`.
    fn line(&self, text: &str, (face, size, colour): Set, wrap: Option<f32>) -> Paragraph {
        let mut style = TextStyle::new();
        style.set_color(colour);
        style.set_font_families(&[face]);
        let weight = match face {
            SANS_BOLD | SERIF_BOLD => Weight::BOLD,
            MONO_BOLD => Weight::MEDIUM,
            _ => Weight::NORMAL,
        };
        style.set_font_style(FontStyle::new(weight, Width::NORMAL, Slant::Upright));
        style.set_font_size(size);
        // The serif's own figures are old ones, whose 1 reads as a letter: a count is to be read, not guessed.
        style.add_font_feature("lnum", 1);
        let mut builder = ParagraphBuilder::new(&ParagraphStyle::new(), &self.0);
        builder.push_style(&style);
        builder.add_text(text);
        let mut set = builder.build();
        set.layout(wrap.unwrap_or(f32::INFINITY));
        set
    }
}

fn wide(set: &Paragraph) -> f32 {
    set.longest_line().ceil()
}

fn total(rows: &[(i32, &str)]) -> i32 {
    rows.iter().map(|(n, _)| n).sum()
}

/// Words put one under another.
struct Column {
    words: Vec<Words>,
    y: f32,
}

impl Column {
    fn put(&mut self, set: Paragraph, x: f32, gap: f32) {
        let y = self.y;
        self.y += set.height() + gap;
        self.words.push(Words { set, at: (x, y) });
    }

    fn right(&self) -> f32 {
        self.words.iter().map(|w| w.at.0 + wide(&w.set)).fold(0.0, f32::max)
    }
}

/// Typed into a notes app: a title, a heading a section with its count, then "3 Name", all of it `k` large.
fn notes(p: &DecklistPicture, t: &Type, k: f32) -> Plan {
    let pad = 48.0 * k;
    let mut all = Column { words: Vec::new(), y: pad };
    all.put(t.line(p.title, (SANS_BOLD, 36.0 * k, INK), None), pad, 22.0 * k);
    for (name, rows) in p.sections {
        all.put(t.line(&format!("{name} ({})", total(rows)), (SANS_BOLD, 28.0 * k, INK), None), pad, 8.0 * k);
        for (n, card) in *rows {
            all.put(t.line(&format!("{n} {card}"), (SANS, 28.0 * k, INK), None), pad, 6.0 * k);
        }
        all.y += 22.0 * k;
    }
    let width = (600.0 * k).max(all.right() + pad);
    Plan { size: (whole(width), whole(all.y + pad)), paper: PAPER, words: all.words, marks: Vec::new() }
}

/// A forum post: the name, then "x3", in a serif, sections ended by a colon.
fn name_first(p: &DecklistPicture, t: &Type) -> Plan {
    let pad = 56.0;
    let mut all = Column { words: Vec::new(), y: pad };
    all.put(t.line(&format!("My {} list", p.title), (SERIF_BOLD, 34.0, INK), None), pad, 26.0);
    for (name, rows) in p.sections {
        all.put(t.line(&format!("{name}:"), (SERIF_BOLD, 28.0, INK), None), pad, 6.0);
        for (n, card) in *rows {
            all.put(t.line(&format!("{card} x{n}"), (SERIF, 28.0, INK), None), pad + 24.0, 4.0);
        }
        all.y += 26.0;
    }
    let width = 640.0_f32.max(all.right() + pad);
    Plan { size: (whole(width), whole(all.y + pad)), paper: PAPER, words: all.words, marks: Vec::new() }
}

/// The Main Deck on the left, the rest on the right, monospaced, "3x Name".
fn columns(p: &DecklistPicture, t: &Type) -> Plan {
    let (pad, gap) = (44.0, 64.0);
    let title = t.line(&kotlin::uppercase(p.title), (MONO_BOLD, 26.0, INK), None);
    let top = pad + title.height() + 28.0;
    let column = |sections: &[(&str, &[(i32, &str)])], x: f32| {
        let mut all = Column { words: Vec::new(), y: top };
        for (name, rows) in sections {
            let head = format!("{} \u{2014} {}", kotlin::uppercase(name), total(rows));
            all.put(t.line(&head, (MONO_BOLD, 22.0, INK), None), x, 10.0);
            for (n, card) in *rows {
                all.put(t.line(&format!("{n}x {card}"), (MONO, 22.0, INK), None), x, 4.0);
            }
            all.y += 24.0;
        }
        all
    };
    let (first, rest) = p.sections.split_at(p.sections.len().min(1));
    let left = column(first, pad);
    let left_end = left.right().max(pad);
    let right = column(rest, left_end + gap);
    let bottom = left.y.max(right.y);
    let at = left_end + gap / 2.0;
    let rule = Mark(Rect::from_ltrb(at - 0.75, top, at + 0.75, bottom - 24.0), part(INK, 0.3));
    let end = right.right().max(left_end);
    let mut words = vec![Words { set: title, at: (pad, pad) }];
    words.extend(left.words.into_iter().chain(right.words));
    Plan { size: (whole(end + pad), whole(bottom + pad)), paper: PAPER, words, marks: vec![rule] }
}

/// A phone in dark mode: narrow, light words on black, a long name going on under itself.
fn dark(p: &DecklistPicture, t: &Type) -> Plan {
    let (width, pad) = (720.0, 40.0);
    let wrap = Some(width - 2.0 * pad);
    let mut all = Column { words: Vec::new(), y: 56.0 };
    all.put(t.line(p.title, (SANS_BOLD, 44.0, PAPER), wrap), pad, 30.0);
    for (name, rows) in p.sections {
        let head = format!("{}  {}", kotlin::uppercase(name), total(rows));
        all.put(t.line(&head, (SANS_BOLD, 24.0, part(PAPER, 0.6)), wrap), pad, 12.0);
        for (n, card) in *rows {
            all.put(t.line(&format!("{n}  {card}"), (SANS, 34.0, part(PAPER, 0.92)), wrap), pad, 10.0);
        }
        all.y += 30.0;
    }
    Plan { size: (whole(width), whole(all.y + pad)), paper: INK, words: all.words, marks: Vec::new() }
}

/// A form: a column of counts and one of names, ruled, each section a black band with its name.
fn sheet(p: &DecklistPicture, t: &Type) -> Plan {
    let (pad, qty, tall, size) = (40.0, 84.0, 46.0, 24.0);
    let names = p.sections.iter().flat_map(|(_, rows)| *rows).map(|(_, card)| t.line(card, (SANS, size, INK), None));
    let names = names.map(|set| wide(&set) + 40.0).fold(560.0, f32::max);
    let (left, right, faint) = (pad, pad + qty + names, part(INK, 0.35));
    let (mut words, mut marks) = (Vec::new(), Vec::new());
    let across = |y: f32, width: f32, colour: Color| {
        Mark(Rect::from_ltrb(left, y - width / 2.0, right, y + width / 2.0), colour)
    };
    let title = t.line(&format!("Decklist \u{b7} {}", p.title), (SANS_BOLD, 32.0, INK), None);
    let mut y = pad + title.height() + 24.0;
    words.push(Words { set: title, at: (pad, pad) });
    let head = t.line("Qty", (SANS_BOLD, 18.0, INK), None);
    let below = head.height() + 8.0;
    let at = (left + (qty - wide(&head)) / 2.0, y);
    words.push(Words { set: head, at });
    words.push(Words { set: t.line("Card name", (SANS_BOLD, 18.0, INK), None), at: (left + qty + 16.0, y) });
    y += below;
    let top = y;
    for (name, rows) in p.sections {
        marks.push(Mark(Rect::from_ltrb(left, y, right, y + tall), INK));
        let head = t.line(&format!("{name} ({})", total(rows)), (SANS_BOLD, size, PAPER), None);
        let at = (left + 16.0, y + (tall - head.height()) / 2.0);
        words.push(Words { set: head, at });
        y += tall;
        for (n, card) in *rows {
            let (count, row) = (t.line(&n.to_string(), (SANS, size, INK), None), t.line(card, (SANS, size, INK), None));
            let at = (left + (qty - wide(&count)) / 2.0, y + (tall - count.height()) / 2.0);
            words.push(Words { set: count, at });
            let at = (left + qty + 16.0, y + (tall - row.height()) / 2.0);
            words.push(Words { set: row, at });
            y += tall;
            marks.push(across(y, 1.5, faint));
        }
    }
    let down =
        |x: f32, width: f32, colour: Color| Mark(Rect::from_ltrb(x - width / 2.0, top, x + width / 2.0, y), colour);
    marks.extend([across(top, 2.0, INK), across(y, 2.0, INK)]);
    marks.extend([down(left, 2.0, INK), down(right, 2.0, INK), down(left + qty, 1.5, faint)]);
    Plan { size: (whole(right + pad), whole(y + pad)), paper: PAPER, words, marks }
}

fn filled(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour);
    paint
}

impl Plan {
    fn lay(&self, canvas: &Canvas) {
        for Mark(at, colour) in &self.marks {
            canvas.draw_rect(at, &filled(*colour));
        }
        for words in &self.words {
            words.set.paint(canvas, Point::from(words.at));
        }
    }
}

fn canvas(size: (i32, i32), draws: impl FnOnce(&Canvas)) -> Option<Image> {
    let mut surface = surfaces::raster(&ImageInfo::new(size, ColorType::N32, AlphaType::Premul, None), None, None)?;
    draws(surface.canvas());
    Some(surface.image_snapshot())
}

/// The notes photographed: on a grey desk, turned, a band of glare across, and specks over it all, the same every time.
fn photo(p: &DecklistPicture, plan: &Plan) -> Option<Image> {
    let margin = 96.0;
    let (w, h) = (px(plan.size.0) + 2.0 * margin, px(plan.size.1) + 2.0 * margin);
    canvas((whole(w), whole(h)), |canvas| {
        let all = Rect::from_wh(w, h);
        canvas.draw_rect(all, &filled(PAPER));
        canvas.draw_rect(all, &filled(part(INK, 0.45)));
        canvas.save();
        canvas.rotate(-3.5, Some(Point::new(w / 2.0, h / 2.0)));
        canvas.translate((margin, margin));
        let page = Rect::from_wh(px(plan.size.0), px(plan.size.1));
        canvas.draw_rect(page, &filled(PAPER));
        canvas.draw_rect(page, &filled(part(INK, 0.05)));
        plan.lay(canvas);
        canvas.restore();
        canvas.draw_rect(Rect::from_xywh(0.0, h * 0.38, w, h * 0.09), &filled(part(PAPER, 0.22)));
        let seed = p.title.encode_utf16().fold(0_i32, |hash, c| hash.wrapping_mul(31).wrapping_add(i32::from(c)));
        let mut random = Random::new(seed.into());
        for _ in 0..whole(w * h / 900.0) {
            #[allow(clippy::cast_possible_truncation)] // A speck's place to a pixel.
            let mut next = || random.next_double() as f32;
            let (shade, size, at) = (0.06 + next() * 0.18, 0.6 + next() * 1.4, (next() * w, next() * h));
            canvas.draw_circle(at, size, &filled(part(INK, shade)));
        }
    })
}

/// `draw(p)`: its picture.
///
/// # Errors
///
/// It could not be drawn.
pub fn draw(p: &DecklistPicture) -> Result<Image, String> {
    let t = Type::new()?;
    let plan = match p.look {
        Look::Photo => {
            return photo(p, &notes(p, &t, 1.0)).ok_or_else(|| unwritten(p));
        }
        Look::Notes => notes(p, &t, 1.0),
        Look::Small => notes(p, &t, 0.6),
        Look::NameFirst => name_first(p, &t),
        Look::Columns => columns(p, &t),
        Look::Dark => dark(p, &t),
        Look::Sheet => sheet(p, &t),
    };
    let drawn = canvas(plan.size, |canvas| {
        canvas.draw_rect(Rect::from_wh(px(plan.size.0), px(plan.size.1)), &filled(plan.paper));
        plan.lay(canvas);
    });
    drawn.ok_or_else(|| unwritten(p))
}

fn unwritten(p: &DecklistPicture) -> String {
    format!("the picture of {} could not be written", p.title)
}

/// `image(p)`: `p` as a picture to send with its question: a PNG, its bytes in the part and nowhere else.
///
/// # Errors
///
/// It could not be drawn.
pub fn image(p: &DecklistPicture) -> Result<Attached, String> {
    let drawn = draw(p)?;
    let png = drawn.encode(None, EncodedImageFormat::PNG, None).ok_or_else(|| unwritten(p))?;
    Ok(Attached {
        file: format!("test-scores/{}.png", p.title),
        mime: "image/png".into(),
        width: drawn.width(),
        height: drawn.height(),
        data: Some(base64(png.as_bytes())),
    })
}

#[cfg(test)]
mod tests {
    use neue_core::ai::eval::decklist_pictures;
    use neue_core::ai::vision::picture_fit;

    use super::*;

    #[test]
    fn every_list_is_a_picture_a_model_can_read_and_is_the_same_each_time() {
        let mut seen = Vec::new();
        for p in decklist_pictures::all() {
            let (one, two) = (image(&p).expect("drawn"), image(&p).expect("drawn"));
            assert_eq!(one, two, "{}", p.title);
            // A model shrinks nothing it is sent.
            assert_eq!(picture_fit::size(one.width, one.height), (one.width, one.height), "{}: {one:?}", p.title);
            assert!(one.width >= 360 && one.height > 300, "{}: {} by {}", p.title, one.width, one.height);
            assert!(!seen.contains(&one.data), "{}", p.title);
            seen.push(one.data);
        }
        assert!(seen.len() >= 7);
    }

    #[test]
    fn a_picture_has_its_words_inside_it_and_nothing_cut() {
        for p in decklist_pictures::all().into_iter().filter(|p| p.look != Look::Photo) {
            let drawn = draw(&p).expect("drawn");
            let (w, h) = (drawn.width(), drawn.height());
            let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
            let mut pixels = vec![0_u8; (w * h * 4) as usize];
            assert!(drawn.read_pixels(
                &info,
                &mut pixels,
                (w * 4) as usize,
                (0, 0),
                skia_safe::image::CachingHint::Disallow
            ));
            let at = |x: i32, y: i32| pixels[((y * w + x) * 4) as usize];
            let ground = at(0, 0);
            let edge = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
            assert!(edge.into_iter().all(|(x, y)| at(x, y) == ground), "{}: something at its edge", p.title);
            let marked = (0..w * h).filter(|n| pixels[(n * 4) as usize].abs_diff(ground) > 128).count();
            assert!(marked > 2_000, "{}: {marked} pixels of words", p.title);
        }
    }
}
