//! R6.3's `pdf` lane, in the shapes `ParityPdf.kt` wrote Kotlin's answers: a font file read, and documents written from a
//! list of steps.

use std::rc::Rc;

use neue_core::kotlin;
use neue_core::kotlinx::Failure;
use neue_core::pdf::pdf_document::{
    self, Bookmark, FontId, LineCap, Page, PageId, PdfDocument, PdfImage, PdfPath, Stroke,
};
use neue_core::pdf::true_type::TrueType;
use neue_core::sync::sha256;
use neue_core::ydk::deck_qr::Zlib;
use serde_json::{Value, json};

use crate::guide::{field, int, list, text, thrown};

/// One of the app's fonts, the very file the case was written with. It is read beside the fixtures' folder: the wrong
/// ports are built from a copy that holds `rust/` alone.
pub fn app_font(input: &Value, name: &str) -> TrueType {
    let file =
        neue_parity::dir().join("../../app/table/src/commonMain/composeResources/font").join(format!("{name}.ttf"));
    let bytes = std::fs::read(&file).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
    assert_eq!(sha256::hex(&bytes), text(field(input, "fonts"), name), "{name} is not the file Kotlin measured with");
    TrueType::new(bytes).expect("the app's own font")
}

/// A float as its bits.
pub fn bits(x: f32) -> Value {
    let bits = if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() };
    json!(format!("{bits:08x}"))
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hexadecimal")).collect()
}

/// A number written as text.
pub fn number(v: &Value) -> f32 {
    kotlin::to_float_or_null(v.as_str().expect("a number as text")).expect("a number")
}

fn metrics(t: &TrueType, input: &Value) -> Value {
    let (texts, sizes) = (list(input, "texts"), field(input, "sizes").as_array().expect("sizes"));
    let sizes: Vec<f32> = sizes.iter().map(number).collect();
    let mut glyphs = String::new();
    for c in 0..=0x1_ffff {
        let g = t.glyph(c);
        if g != 0 {
            glyphs.push_str(&format!("{c} {g} {} {}\n", t.advance(g), t.advance1000(g)));
        }
    }
    let mut numbers = vec![t.units_per_em, t.ascent, t.descent, t.cap_height, t.glyph_count];
    numbers.extend(t.bbox);
    let each = |of: &dyn Fn(&str) -> Vec<f32>| -> Vec<Value> { texts.iter().flat_map(|w| of(w)).map(bits).collect() };
    let rises = sizes.iter().flat_map(|s| [pdf_document::ascent(t, *s), pdf_document::cap_height(t, *s)]);
    let past = [-1, t.glyph_count, 99999].map(|g| t.advance(g));
    json!({
        "numbers": numbers,
        "italic": bits(t.italic_angle),
        "fixed": t.fixed_pitch,
        "glyphs": if glyphs.len() < 200 { glyphs } else { sha256::hex_text(&glyphs) },
        "past": past,
        "widths": each(&|w| sizes.iter().map(|s| t.width(w, *s)).collect()),
        "tracked": each(&|w| [0.0, 0.35, -1.0].map(|k| pdf_document::tracked_width(t, w, 10.0, k)).to_vec()),
        "rises": rises.map(bits).collect::<Vec<_>>(),
    })
}

// ---- documents ---------------------------------------------------------------------------------------------------------

/// A packing no library makes: the bytes from last to first.
struct Backwards;

impl Zlib for Backwards {
    fn deflate(&self, bytes: &[u8]) -> Vec<u8> {
        bytes.iter().rev().copied().collect()
    }

    fn inflate(&self, _: &[u8], _: usize) -> Option<Vec<u8>> {
        None
    }
}

struct Drawn {
    fonts: Vec<FontId>,
    images: Vec<Rc<PdfImage>>,
    pages: Vec<PageId>,
}

fn at(v: &Value) -> usize {
    usize::try_from(v.as_i64().expect("a place")).expect("a place")
}

fn shape(page: &Page, steps: &Value) -> PdfPath {
    let mut p = page.path();
    for s in steps.as_array().expect("a shape") {
        let f = |i: usize| number(&s[i]);
        match s[0].as_str() {
            Some("m") => p.move_to(f(1), f(2)),
            Some("l") => p.line_to(f(1), f(2)),
            Some("c") => p.curve_to((f(1), f(2)), (f(3), f(4)), (f(5), f(6))),
            Some("h") => p.close(),
            Some("o") => p.circle(f(1), f(2), f(3)),
            _ => {
                let corners: Vec<f32> = s.as_array().expect("corners")[1..].iter().map(number).collect();
                p.polygon(&corners.chunks(2).map(|c| (c[0], c[1])).collect::<Vec<_>>())
            }
        };
    }
    p
}

fn draw(d: &Drawn, page: &mut Page, steps: &Value) {
    for s in steps.as_array().expect("steps") {
        let f = |i: usize| number(&s[i]);
        let o = |i: usize| s[i].is_string().then(|| number(&s[i]));
        match s[0].as_str().expect("a step") {
            "rect" => page.fill_rect(f(1), f(2), f(3), f(4), f(5)),
            "rgb" => page.fill_rgb(f(1), f(2), f(3), f(4), int(&s[5])),
            "box" => page.stroke_rect((f(1), f(2), f(3), f(4)), f(5), f(6), o(7)),
            "line" => page.line((f(1), f(2)), (f(3), f(4)), f(5), f(6), o(7)),
            "fill" => page.fill(&shape(page, &s[1]), f(2)),
            "both" => page.fill_stroke(&shape(page, &s[1]), f(2), f(3), f(4)),
            "stroke" => {
                let cap = match s[5].as_str() {
                    Some("ROUND") => LineCap::Round,
                    Some("SQUARE") => LineCap::Square,
                    _ => LineCap::Butt,
                };
                let round = s[6] == json!(true);
                page.stroke(&shape(page, &s[1]), Stroke { gray: f(2), width: f(3), dash: o(4), cap, round });
            }
            "clip" => page.clip(f(1), f(2), f(3), f(4), |page| draw(d, page, &s[5])),
            "faded" => page.faded(f(1), |page| draw(d, page, &s[2])),
            "text" => {
                // A font's place is a number, or text beside the other numbers.
                let font = s[1].as_str().map_or_else(|| at(&s[1]), |t| t.parse().expect("a place"));
                page.text(d.fonts[font], f(2), (f(3), f(4)), s[5].as_str().expect("words"), f(6), f(7));
            }
            "image" => page.image(&d.images[at(&s[1])], f(2), f(3), f(4), f(5)),
            "link" => page.link((f(1), f(2), f(3), f(4)), d.pages[at(&s[5])], f(6)),
            other => panic!("no such step: {other}"),
        }
    }
}

fn marks(d: &Drawn, list: &Value) -> Vec<Bookmark> {
    let mark = |m: &Value| Bookmark {
        title: m[0].as_str().expect("a title").to_string(),
        page: d.pages[at(&m[1])],
        top: number(&m[2]),
        children: marks(d, &m[3]),
    };
    list.as_array().expect("bookmarks").iter().map(mark).collect()
}

fn written(input: &Value, fonts: Vec<TrueType>) -> Vec<u8> {
    let zlib: Option<Rc<dyn Zlib>> =
        if field(input, "packed") == &json!(true) { Some(Rc::new(Backwards)) } else { None };
    let mut doc = PdfDocument::new(zlib, text(input, "title"), text(input, "author"));
    let pixels = || PdfImage::rgb(2, 1, vec![1, 2, 3, 40, 50, 60]).expect("two pixels");
    let images = [pixels(), PdfImage::jpeg(3, 4, b"not a jpeg".to_vec()), pixels()].map(Rc::new).to_vec();
    let fonts = fonts.into_iter().map(|t| doc.font(Rc::new(t))).collect();
    let pages = field(input, "pages").as_array().expect("pages");
    let made = pages.iter().map(|p| doc.page(number(&p[0]), number(&p[1]))).collect();
    let d = Drawn { fonts, images, pages: made };
    for (page, id) in pages.iter().zip(&d.pages) {
        draw(&d, &mut doc.draw_on(*id), &page[2]);
    }
    doc.bookmarks = marks(&d, field(input, "marks"));
    assert_eq!(doc.page_count(), pages.len());
    doc.write()
}

pub fn pdf(input: &Value) -> Value {
    match text(input, "op") {
        "app" => metrics(&app_font(input, text(input, "font")), input),
        "made" => thrown(TrueType::new(unhex(text(input, "font"))).map(|t| metrics(&t, input))),
        "document" => {
            let fonts = list(input, "fonts").iter().map(|h| TrueType::new(unhex(h)).expect("a font")).collect();
            json!(written(input, fonts).into_iter().map(char::from).collect::<String>())
        }
        "appDocument" => {
            let file = written(input, list(input, "names").iter().map(|n| app_font(input, n)).collect());
            json!({ "bytes": file.len(), "sha256": sha256::hex(&file) })
        }
        "numbers" => {
            let all = field(input, "numbers").as_array().expect("numbers");
            json!(all.iter().map(|n| pdf_document::num(number(n))).collect::<Vec<_>>())
        }
        "paper" => json!([bits(pdf_document::A4_WIDTH), bits(pdf_document::A4_HEIGHT)]),
        "picture" => {
            let bytes = vec![0; at(field(input, "bytes"))];
            thrown(PdfImage::rgb(2, 1, bytes).map(|_| Value::Null).map_err(|e| Failure::new(e.to_string())))
        }
        other => panic!("no such question: {other}"),
    }
}
