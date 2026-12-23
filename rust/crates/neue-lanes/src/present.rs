//! R7.7a's lanes, Present, in the shapes `ParityPresent.kt` wrote Kotlin's answers: `present-codec`, `present-themes` and
//! `present-layouts`.
//!
//! A float goes in and comes out as `Float.toString()`'s text, a presentation as the compact JSON the app's own
//! configuration writes.

use neue_core::duel::rules::DuelRandom;
use neue_core::json::{self, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Failure, Map, Typed};
use neue_core::present::Thrown;
use neue_core::present::chart_inks::{self, ChartInk};
use neue_core::present::edit::present_edits::slide_clip;
use neue_core::present::placeholders;
use neue_core::present::present_codec::{self, JSON, geometry};
use neue_core::present::present_model::{
    self, Anim, Chart, DeckFocus, DeckSnapshot, Element, Fill, Para, Presentation, RunStyle, Slide, Stroke, Transition,
};
use neue_core::present::slide_layouts::{self, ease, present_ids};
use neue_core::present::stage::webcam_layout::{self, Box, WebcamZone};
use neue_core::present::themes::{self, Theme, slide_color, slide_fonts};
use neue_core::stored::generated::PresentPrefs;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

pub(crate) fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

pub(crate) fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

pub(crate) fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

pub(crate) fn texts<'a>(input: &'a Value, key: &str) -> Vec<&'a str> {
    list(input, key).iter().map(|v| v.as_str().unwrap_or_else(|| panic!("not text: {v}"))).collect()
}

pub(crate) fn int_of(value: &Value) -> i32 {
    value.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{value} is not an Int"))
}

pub(crate) fn int(input: &Value, key: &str) -> i32 {
    int_of(field(input, key))
}

pub(crate) fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(int_of).collect()
}

pub(crate) fn number(written: &str) -> f32 {
    kotlin::to_float_or_null(written).unwrap_or_else(|| panic!("{written:?} is not a float"))
}

pub(crate) fn numbers(row: &str) -> Vec<f32> {
    row.split(',').map(number).collect()
}

pub(crate) fn written(x: f32) -> String {
    kotlin::float_to_string(x)
}

pub(crate) fn line<T: ToString>(xs: impl IntoIterator<Item = T>, by: &str) -> String {
    xs.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(by)
}

/// A stored value read from the compact JSON the exporter wrote.
pub(crate) fn read<T: Typed>(written: &str) -> T {
    kotlinx::decode(written, &JSON).unwrap_or_else(|why| panic!("{why}: {written}"))
}

pub(crate) fn docs<T: Typed>(input: &Value, key: &str) -> Vec<T> {
    texts(input, key).into_iter().map(read).collect()
}

/// `ParityPresent.doc`.
pub(crate) fn doc<T: Typed>(value: &T) -> String {
    kotlinx::encode(value, &JSON).expect("a document writes")
}

/// `ParityPresent.text`: a box as its four floats, `-` for none.
pub(crate) fn box_text(b: Option<&Box>) -> String {
    b.map_or("-".to_string(), |b| line([b.x, b.y, b.w, b.h].map(written), ","))
}

pub(crate) fn box_of(row: &str) -> Box {
    let v = numbers(row);
    Box::new(v[0], v[1], v[2], v[3])
}

pub(crate) fn boxes(input: &Value, key: &str) -> Vec<Box> {
    texts(input, key).into_iter().map(box_of).collect()
}

/// `ParityPresent.answered`.
pub(crate) fn answered(result: Result<Value, Thrown>) -> Value {
    match result {
        Ok(value) => json!({ "ok": value }),
        Err(thrown) => json!({ "throws": thrown.name() }),
    }
}

fn wrote(result: Result<String, Failure>) -> Value {
    answered(result.map(Value::String).map_err(Thrown::from))
}

// ---- present-codec ---------------------------------------------------------------------------------------------------

/// `ParityPresent.EVERY`: every property written, its default among them.
pub(crate) fn every<T: Typed>(value: &T) -> String {
    let all = Config { encode_defaults: true, explicit_nulls: true, ..present_codec::JSON };
    kotlinx::encode(value, &all).expect("it writes")
}

fn reread(text: Option<&str>) -> Value {
    json!(present_codec::decode(text).map(|p| doc(&p)))
}

fn object(text: &str) -> Object {
    json::parse_strict(text).expect("JSON").as_object().expect("an object").clone()
}

/// `present-codec`: every property given each kind of value, whole and broken files, places made sane, patches merged and
/// slides pasted.
pub fn present_codec(input: &Value) -> Value {
    match text(input, "op") {
        "property" => {
            let file = text(input, "file");
            let given = |v: &&str| reread(Some(&file.replace("<>", v)));
            json!({
                "without": reread(Some(text(input, "without"))),
                "read": texts(input, "values").iter().map(given).collect::<Vec<_>>(),
            })
        }
        "defaults" => {
            let p = present_codec::decode(Some(text(input, "file"))).expect("a presentation");
            json!(every(&p))
        }
        "decode" => {
            let text = field(input, "text").as_str();
            let pretty = present_codec::decode(text).map(|p| present_codec::encode(&p).expect("it writes"));
            json!({ "read": reread(text), "pretty": pretty })
        }
        "write" => {
            let style = RunStyle { size: Some(number(text(input, "size"))), ..RunStyle::new() };
            let e =
                Element { x: 0.1, paras: vec![Para::of("w", style, Para::ALIGN_LEFT)], ..Element::new("e", "TEXT") };
            let slides = vec![Slide { elements: vec![e.clone()], ..Slide::new("s") }];
            json!({
                "element": wrote(present_codec::element(&e).map(|o| json::to_text(&json::Element::Object(o)))),
                "file": wrote(present_codec::encode(&Presentation { slides: slides.clone(), ..Presentation::new("p", "n") })),
                "elements": wrote(slide_clip::elements(&vec![e])),
                "slides": wrote(slide_clip::slides(&slides)),
            })
        }
        "merge" => {
            let base = object(text(input, "base"));
            let merged =
                |patch: &&str| json::to_text(&json::Element::Object(present_codec::merge(&base, &object(patch))));
            json!(texts(input, "patches").iter().map(merged).collect::<Vec<_>>())
        }
        "paste" => {
            let text = field(input, "text").as_str();
            json!({
                "elements": slide_clip::read_elements(text).map(|es| es.iter().map(doc).collect::<Vec<_>>()),
                "slides": slide_clip::read_slides(text).map(|ss| ss.iter().map(doc).collect::<Vec<_>>()),
            })
        }
        "sane" => {
            let sane = |row: &&str| {
                let v = numbers(row);
                let e = geometry::sane(Element {
                    rotation: v[4],
                    anchor: text(input, "anchor").to_string(),
                    ..Element::placed("e", Element::TEXT, v[0], v[1], v[2], v[3])
                });
                format!("{},{}", e.anchor, line([e.x, e.y, e.w, e.h, e.rotation].map(written), ","))
            };
            json!(texts(input, "rows").iter().map(sane).collect::<Vec<_>>())
        }
        "place" => {
            let stage = box_of(text(input, "stage"));
            let placed = |b: &Box| {
                let anchor = text(input, "anchor").to_string();
                let e = Element { anchor, ..Element::placed("e", Element::TEXT, b.x, b.y, b.w, b.h) };
                let moved = geometry::place(&e, &Box::new(200.0, 90.0, 333.0, 77.0), &stage);
                let flat = geometry::to_canvas(&e, &stage);
                let of = |e: &Element| format!("{} {}", e.anchor, line([e.x, e.y, e.w, e.h].map(written), ","));
                format!("{} | {} | {}", box_text(Some(&geometry::of(&e, &stage))), of(&moved), of(&flat))
            };
            json!(boxes(input, "boxes").iter().map(placed).collect::<Vec<_>>())
        }
        "saneAll" => {
            let style = RunStyle { size: Some(9.0), ..RunStyle::new() };
            let e =
                Element { x: 0.1, paras: vec![Para::of("w", style, Para::ALIGN_LEFT)], ..Element::new("e", "TEXT") };
            let wide =
                Element { id: "f".to_string(), anchor: Element::ANCHOR_STAGE.to_string(), w: 500.0, ..e.clone() };
            let nowhere = Element { y: f32::NAN, ..e.clone() };
            let slides = vec![
                Slide { elements: vec![e, wide], ..Slide::new("s") },
                Slide { elements: vec![nowhere], ..Slide::new("t") },
            ];
            json!(doc(&geometry::sane_all(Presentation { slides, ..Presentation::new("p", "n") })))
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- present-themes --------------------------------------------------------------------------------------------------

/// What `pow` rounds differently on another platform, and nothing more. Set before the lane was first run.
const POWER: Within = Within { relative: 1e-13, absolute: 1e-15 };

fn theme_line(t: &Theme) -> String {
    let colors = line(t.colors.0.iter().map(|(k, v)| format!("{k}={v}")), ";");
    let to = t.background_to.as_deref().unwrap_or("null");
    let (dim, caps, flat) = (written(t.dim), t.caps_titles.to_string(), t.flat.to_string());
    line([&t.id, &t.name, &colors, &t.heading_font, &t.body_font, to, &dim, &t.highlight, &caps, &flat], "|")
}

fn ink_line(inks: &[ChartInk]) -> String {
    line(inks.iter().map(|i| format!("{}{}", i.argb, if i.hatched { "h" } else { "" })), ",")
}

fn colour_of(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("{v} is not a Long"))
}

fn two_colours(a: i64, b: i64, steps: &[f32]) -> Value {
    let ink = |argb: i64, hatched: bool| ChartInk { argb, hatched };
    json!({
        "hex": slide_color::to_hex(a),
        "luminance": near(slide_color::luminance(a), POWER),
        "contrast": near(slide_color::contrast(a, b), POWER),
        "faded": line(steps.iter().map(|t| slide_color::faded(a, *t)), ","),
        "distance": double_bits(chart_inks::distance(a, b)),
        "mix": line(steps.iter().filter(|t| !t.is_nan()).map(|t| chart_inks::mix(a, b, *t)), ","),
        "visible": chart_inks::visible(a, b),
        "apart": chart_inks::apart(ink(a, false), ink(b, false)),
        "hatched": chart_inks::apart(ink(a, false), ink(a, true)),
    })
}

/// `present-themes`: the themes and the person's changes over them, colours read and measured, and a chart's inks.
pub fn present_themes(input: &Value) -> Value {
    let inks_of = |p: &Presentation| ink_line(&chart_inks::of(&themes::of_presentation(p)));
    match text(input, "op") {
        "constants" => json!(vec![
            themes::HIGHLIGHT_GLOW.to_string(),
            themes::HIGHLIGHT_OUTLINE.to_string(),
            themes::HIGHLIGHT_LIFT.to_string(),
            themes::TOKENS.join(", "),
            themes::NEUE.to_string(),
            themes::NEUE_INK.to_string(),
            themes::PAPER.to_string(),
            themes::INK.to_string(),
            themes::ARENA.to_string(),
            themes::NEON.to_string(),
            themes::DUEL.to_string(),
            themes::CLEAN.to_string(),
            themes::MASTER.to_string(),
            themes::MASTER_DARK.to_string(),
            slide_fonts::INSTRUMENT.to_string(),
            slide_fonts::INTER.to_string(),
            slide_fonts::MONO.to_string(),
            slide_fonts::BEBAS.to_string(),
            slide_fonts::OSWALD.to_string(),
            slide_fonts::PLAYFAIR.to_string(),
            slide_fonts::MARKER.to_string(),
            slide_fonts::ALL.join(", "),
            kotlin::double_to_string(chart_inks::MIN_CONTRAST),
            kotlin::double_to_string(chart_inks::MIN_DISTANCE),
            kotlin::double_to_string(chart_inks::MIN_ON_BACKGROUND),
        ]),
        "all" => json!(themes::all().iter().map(theme_line).collect::<Vec<_>>()),
        "named" => {
            let names = texts(input, "names");
            json!({
                "named": names.iter().map(|n| themes::named(n).map(|t| t.id)).collect::<Vec<_>>(),
                "of": names.iter().map(|n| themes::of(n).id).collect::<Vec<_>>(),
            })
        }
        "words" => {
            let words = texts(input, "words");
            let neon = themes::of(themes::NEON);
            let bare = Theme { colors: Map(vec![("bg".to_string(), "#1".to_string())]), ..neon.clone() };
            let of = |t: &Theme| words.iter().map(|w| t.color(w).to_string()).collect::<Vec<_>>();
            json!({
                "tokens": words.iter().map(|w| themes::token_name(w)).collect::<Vec<_>>(),
                "faces": words.iter().map(|w| slide_fonts::name(w)).collect::<Vec<_>>(),
                "neon": of(&neon),
                "no text": of(&bare),
            })
        }
        "over" => {
            let p: Presentation = read(text(input, "doc"));
            let changed = themes::of(&p.theme).with(p.theme_override.as_ref());
            json!({ "theme": theme_line(&changed), "inks": inks_of(&p) })
        }
        "argb" => {
            let duel = themes::of(themes::DUEL);
            let read = |v: &Value| slide_color::argb(v.as_str(), &duel).map(|c| c.to_string());
            json!(list(input, "colours").iter().map(read).collect::<Vec<_>>())
        }
        "badTheme" => {
            let red = Map(vec![("bg".to_string(), "red".to_string())]);
            let bad = Theme { colors: red, ..themes::of(themes::DUEL) };
            json!(["@bg", "@later"].map(|t| slide_color::argb(Some(t), &bad).map(|c| c.to_string())))
        }
        "pairs" => {
            let steps: Vec<f32> = texts(input, "steps").into_iter().map(number).collect();
            let of = |pair: &Value| two_colours(colour_of(&pair[0]), colour_of(&pair[1]), &steps);
            json!(list(input, "pairs").iter().map(of).collect::<Vec<_>>())
        }
        "inks" => json!(themes::all().iter().map(|t| ink_line(&chart_inks::of(t))).collect::<Vec<_>>()),
        "recoloured" => json!(docs(input, "docs").iter().map(inks_of).collect::<Vec<_>>()),
        "at" => {
            let inks = chart_inks::of(&themes::of(themes::ARENA));
            let at = |i: i32| chart_inks::at(&inks, i).expect("there are inks");
            json!({
                "ink": ink_line(&ints(input, "places").into_iter().map(at).collect::<Vec<_>>()),
                "none": answered(chart_inks::at(&[], 1).map(|i| json!(i.argb))),
            })
        }
        "groups" => {
            let inks = chart_inks::of(&themes::of(themes::ARENA));
            let groups = field(input, "groups").as_array().map(|g| g.iter().map(int_of).collect::<Vec<_>>());
            let markers: Vec<i64> = list(input, "markers").iter().map(colour_of).collect();
            let of = |n: i32, inks: &[ChartInk]| {
                let marker = |g: i32| markers[usize::try_from(g).expect("a marker")];
                chart_inks::for_groups(n, groups.as_deref(), marker, inks, 0xff0e_1a2b).map(|i| json!(ink_line(&i)))
            };
            let of_some = |n: i32| of(n, &inks).expect("there are inks");
            json!([of_some(0), of_some(3), of_some(12), answered(of(2, &[]))])
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- present-layouts -------------------------------------------------------------------------------------------------

fn lookups(input: &Value) -> Value {
    let p: Presentation = read(text(input, "doc"));
    let ids = texts(input, "ids");
    json!({
        "slide": ids.iter().map(|id| p.slide(id).map(doc)).collect::<Vec<_>>(),
        "index": ids.iter().map(|id| p.index_of(id).map_or(-1, |i| i32::try_from(i).expect("few slides"))).collect::<Vec<_>>(),
        "deckSlides": p.deck_slides().iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
        "isDeck": p.slides.iter().map(Slide::is_deck).collect::<Vec<_>>(),
        "element": ids.iter().map(|id| p.slides[3].element(id).map(|e| e.id.clone())).collect::<Vec<_>>(),
    })
}

fn snapshot(input: &Value) -> Value {
    let d = read::<Presentation>(text(input, "doc")).deck.expect("a deck");
    json!({
        "isEmpty": d.is_empty(),
        "groupOf": ints(input, "cards").into_iter().map(|id| d.group_of(id)).collect::<Vec<_>>(),
        "group": texts(input, "ids").iter().map(|id| d.group(id).map(|g| g.name.clone())).collect::<Vec<_>>(),
        "ordered": d.ordered().iter().map(|g| g.name.clone()).collect::<Vec<_>>(),
        "distinct": d.distinct(),
        "sections": (["M", "E", "S", "m", ""].map(|s| d.section(s))),
    })
}

/// Every word the model is written with.
#[allow(clippy::too_many_lines)] // One a line.
fn layout_constants() -> Value {
    json!(vec![
        Presentation::STYLE_SPOTLIGHT.to_string(),
        Presentation::STYLE_SLIDES.to_string(),
        Presentation::STYLE_BUILD_UP.to_string(),
        Presentation::STYLES.join(", "),
        written(Presentation::WIDTH),
        written(Presentation::HEIGHT),
        DeckSnapshot::SECTION_MAIN.to_string(),
        DeckSnapshot::SECTION_EXTRA.to_string(),
        DeckSnapshot::SECTION_SIDE.to_string(),
        DeckFocus::NOTE_AUTO.to_string(),
        DeckFocus::NOTE_SIDE.to_string(),
        DeckFocus::NOTE_BOTTOM.to_string(),
        DeckFocus::NOTE_NONE.to_string(),
        Slide::CAMERA_DEFAULT.to_string(),
        Slide::CAMERA_HIDDEN.to_string(),
        Slide::CAMERA_CUSTOM.to_string(),
        Element::TEXT.to_string(),
        Element::SHAPE.to_string(),
        Element::IMAGE.to_string(),
        Element::CARD.to_string(),
        Element::CARDS.to_string(),
        Element::DECK.to_string(),
        Element::CAMERA.to_string(),
        Element::TABLE.to_string(),
        Element::CHART.to_string(),
        Element::STAT.to_string(),
        Element::QR.to_string(),
        Element::TYPES.join(", "),
        Element::ANCHOR_CANVAS.to_string(),
        Element::ANCHOR_STAGE.to_string(),
        Element::ROLE_TITLE.to_string(),
        Element::ROLE_SUBTITLE.to_string(),
        Element::ROLE_BODY.to_string(),
        Element::ROLE_CAPTION.to_string(),
        Element::ROLE_NONE.to_string(),
        Element::FIT_SHRINK.to_string(),
        Element::FIT_NONE.to_string(),
        Element::FIT_COVER.to_string(),
        Element::FIT_CONTAIN.to_string(),
        Element::V_TOP.to_string(),
        Element::V_MIDDLE.to_string(),
        Element::V_BOTTOM.to_string(),
        Element::SHAPE_RECT.to_string(),
        Element::SHAPE_ROUNDED.to_string(),
        Element::SHAPE_ELLIPSE.to_string(),
        Element::SHAPE_TRIANGLE.to_string(),
        Element::SHAPE_DIAMOND.to_string(),
        Element::SHAPE_STAR.to_string(),
        Element::SHAPE_CHEVRON.to_string(),
        Element::SHAPE_ARROW.to_string(),
        Element::SHAPE_LINE.to_string(),
        Element::SHAPE_ARROW_LINE.to_string(),
        Element::SHAPE_CALLOUT.to_string(),
        Element::SHAPES.join(", "),
        Element::CARDS_ROW.to_string(),
        Element::CARDS_FAN.to_string(),
        Element::CARDS_GRID.to_string(),
        Para::ALIGN_LEFT.to_string(),
        Para::ALIGN_CENTER.to_string(),
        Para::ALIGN_RIGHT.to_string(),
        Para::LIST_NONE.to_string(),
        Para::LIST_BULLET.to_string(),
        Para::LIST_NUMBER.to_string(),
        Fill::SOLID.to_string(),
        Fill::LINEAR.to_string(),
        Fill::RADIAL.to_string(),
        Stroke::DASH_SOLID.to_string(),
        Stroke::DASH_DASHED.to_string(),
        Stroke::DASH_DOTTED.to_string(),
        Chart::BAR.to_string(),
        Chart::COLUMN.to_string(),
        Chart::PIE.to_string(),
        Chart::DONUT.to_string(),
        Chart::LINE.to_string(),
        Anim::ENTRANCE.to_string(),
        Anim::EMPHASIS.to_string(),
        Anim::EXIT.to_string(),
        Anim::FADE.to_string(),
        Anim::RISE.to_string(),
        Anim::DROP.to_string(),
        Anim::ZOOM.to_string(),
        Anim::WIPE.to_string(),
        Anim::FLY_LEFT.to_string(),
        Anim::FLY_RIGHT.to_string(),
        Anim::TYPE.to_string(),
        Anim::PULSE.to_string(),
        Anim::GROW.to_string(),
        Anim::SPIN.to_string(),
        Anim::GLOW.to_string(),
        Anim::ENTRANCE_EFFECTS.join(", "),
        Anim::EMPHASIS_EFFECTS.join(", "),
        Anim::EXIT_EFFECTS.join(", "),
        Anim::ON_CLICK.to_string(),
        Anim::WITH_PREVIOUS.to_string(),
        Anim::AFTER_PREVIOUS.to_string(),
        Transition::NONE.to_string(),
        Transition::FADE.to_string(),
        Transition::PUSH.to_string(),
        Transition::COVER.to_string(),
        Transition::ZOOM.to_string(),
        Transition::MORPH.to_string(),
        Transition::KINDS.join(", "),
        Transition::OFFERED.join(", "),
        Transition::LEFT.to_string(),
        Transition::RIGHT.to_string(),
        Transition::UP.to_string(),
        Transition::DOWN.to_string(),
        WebcamZone::TOP_LEFT.to_string(),
        WebcamZone::TOP_RIGHT.to_string(),
        WebcamZone::BOTTOM_LEFT.to_string(),
        WebcamZone::BOTTOM_RIGHT.to_string(),
        WebcamZone::LEFT_COLUMN.to_string(),
        WebcamZone::RIGHT_COLUMN.to_string(),
        WebcamZone::CUSTOM.to_string(),
        WebcamZone::PRESETS.join(", "),
        WebcamZone::SIZE_S.to_string(),
        WebcamZone::SIZE_M.to_string(),
        WebcamZone::SIZE_L.to_string(),
        WebcamZone::SHAPE_RECT.to_string(),
        WebcamZone::SHAPE_ROUNDED.to_string(),
        WebcamZone::SHAPE_CIRCLE.to_string(),
        WebcamZone::SHAPE_PILL.to_string(),
        WebcamZone::SHAPES.join(", "),
        WebcamZone::FILL_NONE.to_string(),
        WebcamZone::FILL_THEME.to_string(),
        WebcamZone::FILL_CHROMA.to_string(),
        WebcamZone::CHROMA.to_string(),
        slide_layouts::BLANK.to_string(),
        slide_layouts::TITLE.to_string(),
        slide_layouts::TITLE_BODY.to_string(),
        slide_layouts::TWO_COLUMN.to_string(),
        slide_layouts::SECTION.to_string(),
        slide_layouts::BIG_NUMBER.to_string(),
        slide_layouts::CARD_FOCUS.to_string(),
        slide_layouts::CARDS_ROW.to_string(),
        slide_layouts::IMAGE_FULL.to_string(),
        slide_layouts::QUOTE.to_string(),
        slide_layouts::CAMERA_BIG.to_string(),
        slide_layouts::END_CARD.to_string(),
        slide_layouts::DECK.to_string(),
        slide_layouts::ALL.join(", "),
        ease::LINEAR.to_string(),
        ease::OUT.to_string(),
        ease::IN.to_string(),
        ease::IN_OUT.to_string(),
        placeholders::BLANK.to_string(),
    ])
}

/// `present-layouts`: the model's names and lookups, the layouts, ids, placeholders and easing.
pub fn present_layouts(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => layout_constants(),
        "words" => {
            let words = texts(input, "words");
            let of = |name: fn(&str) -> &'static str| words.iter().map(|w| name(w)).collect::<Vec<_>>();
            json!({
                "style": of(present_model::style_name),
                "styleLine": of(present_model::style_line),
                "layout": of(slide_layouts::name),
                "type": of(present_model::type_name),
                "shape": of(present_model::shape_name),
                "effect": of(present_model::effect_name),
                "trigger": of(present_model::trigger_name),
                "transition": of(present_model::transition_name),
                "preset": of(webcam_layout::preset_name),
                "zone": of(webcam_layout::shape_name),
            })
        }
        "slide" => {
            let mut random = DuelRandom::for_entry(i64::from(int(input, "seed")), 0);
            let slide = slide_layouts::slide(text(input, "layout"), &mut random);
            json!([doc(&slide), present_ids::next("x", &mut random)])
        }
        "ids" => {
            let mut random = DuelRandom::for_entry(6, 0);
            let mut next = |i: i32| present_ids::next(if i % 2 == 0 { "s" } else { "" }, &mut random);
            json!((0..20).map(&mut next).collect::<Vec<_>>())
        }
        "ease" => {
            let curve = text(input, "curve");
            json!(texts(input, "times").into_iter().map(|t| written(ease::apply(curve, number(t)))).collect::<Vec<_>>())
        }
        "placeholders" => json!(docs(input, "elements").iter().map(placeholders::untouched).collect::<Vec<_>>()),
        "said" => {
            let said = |e: &Element| json!([e.plain_text(), e.is_guide()]);
            json!(docs(input, "elements").iter().map(said).collect::<Vec<_>>())
        }
        "lookups" => lookups(input),
        "snapshot" => snapshot(input),
        "focus" => {
            let empty = |s: &Slide| s.deck.as_ref().is_some_and(DeckFocus::is_empty);
            json!(docs(input, "docs").iter().map(empty).collect::<Vec<_>>())
        }
        "start" => {
            let plain: PresentPrefs = read("{}");
            let chosen = PresentPrefs { theme: "neon".to_string(), theme_chosen: true, ..plain.clone() };
            let of = |p: &PresentPrefs, dark: bool| present_model::start_theme(p, dark).to_string();
            json!([of(&plain, false), of(&plain, true), of(&chosen, false), of(&chosen, true)])
        }
        "defaults" => {
            let capped = RunStyle { caps: true, ..RunStyle::new() };
            let paras = vec![Para::plain("w"), Para::of("x", capped, Para::ALIGN_RIGHT)];
            let slide = Slide {
                background: Some(Fill::solid("#123")),
                elements: vec![Element { paras, ..Element::new("e", "TEXT") }],
                ..Slide::new("s")
            };
            let e = Element::new("e", "TEXT");
            let stat = placeholders::stat();
            json!([
                doc(&slide),
                box_text(Some(&Box::new(e.x, e.y, e.w, e.h))),
                format!("Stat(value={}, label={}, sub={})", stat.value, stat.label, stat.sub),
            ])
        }
        other => panic!("no op {other:?}"),
    }
}
