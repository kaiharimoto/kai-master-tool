//! `core/present/PresentCodec.kt`: a presentation to and from its file, `<data>/present/<id>.json`, and an element's
//! place ([`geometry`]).
//!
//! Reading forgives more than any other document's, because a presentation is hours of work: a file that will not read
//! whole is read slide by slide and element by element, and only what does not read is dropped.
//!
//! Parity lane: `present-codec`.

use crate::json::{self, Element as Json, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::present::present_model::{Element, Presentation, Slide};
use crate::present::stage::slide_camera;

/// `PresentCodec.json`: unknown keys skipped, nulls read as defaults, defaults and nulls left out.
pub const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: false,
    explicit_nulls: false,
    is_lenient: true,
    coerce_input_values: true,
    ..Config::DEFAULT
};

/// [`JSON`], reading from a tree already parsed.
pub(crate) const TREE: Config = Config { tree: true, ..JSON };

/// `encode(p)`, over lines.
///
/// # Errors
///
/// A float that is not finite, which kotlinx refuses to write. Nothing read from a file holds one.
pub fn encode(p: &Presentation) -> Result<String, Failure> {
    kotlinx::encode(p, &Config { pretty_print: true, ..JSON })
}

/// `decode(text)`: the presentation, every element's place made sane and an old Camera element folded into its slide;
/// `None` when the text is not one at all.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<Presentation> {
    let text = text.filter(|t| !kotlin::is_blank(t))?;
    let read = kotlinx::decode::<Presentation>(text, &JSON).ok().or_else(|| salvage(text))?;
    Some(slide_camera::fold(geometry::sane_all(read)))
}

/// An object without one of its keys.
fn without(object: &Object, key: &str) -> Json {
    let mut out = Object::default();
    for (k, v) in object.entries().filter(|(k, _)| *k != key) {
        out.put(k, v.clone());
    }
    Json::Object(out)
}

fn list<'a>(object: &'a Object, key: &str) -> &'a [Json] {
    match object.get(key) {
        Some(Json::Array(items)) => items,
        _ => &[],
    }
}

/// `salvage(text)`: slide by slide, keeping whatever reads.
fn salvage(text: &str) -> Option<Presentation> {
    let root = json::parse(text).ok()?;
    let root = root.as_object()?;
    let slides = list(root, "slides").iter().filter_map(slide).collect();
    let base = if let Ok(base) = Presentation::read(&without(root, "slides"), &TREE) {
        base
    } else {
        let id = root.get("id").and_then(Json::content)?;
        Presentation::new(id, root.get("name").and_then(Json::content).unwrap_or("Presentation"))
    };
    Some(Presentation { slides, ..base })
}

fn slide(e: &Json) -> Option<Slide> {
    let object = e.as_object()?;
    if let Ok(whole) = Slide::read(e, &TREE) {
        return Some(whole);
    }
    let elements = list(object, "elements").iter().filter_map(element_of).collect();
    let bare = Slide::read(&without(object, "elements"), &TREE).ok()?;
    Some(Slide { elements, ..bare })
}

/// `element(e)`: an element as the JSON it is stored as.
///
/// # Errors
///
/// A float that is not finite.
pub fn element(e: &Element) -> Result<Object, Failure> {
    match e.write(&JSON)? {
        Json::Object(object) => Ok(object),
        _ => Err(Failure::new("an element is an object")),
    }
}

/// `elementOf(o)`.
#[must_use]
pub fn element_of(o: &Json) -> Option<Element> {
    Element::read(o, &TREE).ok()
}

/// `merge(base, patch)`: the patch's keys over the base, objects key by key; the base's untouched keys come first.
#[must_use]
pub fn merge(base: &Object, patch: &Object) -> Object {
    let mut out = Object::default();
    for (k, v) in base.entries().filter(|(k, _)| patch.get(k).is_none()) {
        out.put(k, v.clone());
    }
    for (k, v) in patch.entries() {
        let merged = match (base.get(k), v) {
            (Some(Json::Object(b)), Json::Object(p)) => Json::Object(merge(b, p)),
            _ => v.clone(),
        };
        out.put(k, merged);
    }
    out
}

/// `Geometry`: where an element stands on the canvas, its fractions of the stage resolved.
pub mod geometry {
    use crate::layout::coerce;
    use crate::present::present_model::{Element, Presentation};
    use crate::present::stage::webcam_layout::Box;

    fn on_stage(e: &Element) -> bool {
        e.anchor == Element::ANCHOR_STAGE
    }

    /// `box(e, stage)`: its box in canvas units.
    #[must_use]
    pub fn of(e: &Element, stage: &Box) -> Box {
        if on_stage(e) {
            Box::new(stage.x + e.x * stage.w, stage.y + e.y * stage.h, e.w * stage.w, e.h * stage.h)
        } else {
            Box::new(e.x, e.y, e.w, e.h)
        }
    }

    /// `place(e, box, stage)`: moved to a box on the canvas, kept in its own anchoring.
    #[must_use]
    pub fn place(e: &Element, to: &Box, stage: &Box) -> Element {
        let b = if on_stage(e) && stage.w > 0.0 && stage.h > 0.0 {
            Box::new((to.x - stage.x) / stage.w, (to.y - stage.y) / stage.h, to.w / stage.w, to.h / stage.h)
        } else {
            to.clone()
        };
        Element { x: b.x, y: b.y, w: b.w, h: b.h, ..e.clone() }
    }

    /// `sane(e)`: with a place that can be drawn. A number that is not one takes its default; a stage's box past four
    /// stages was written in canvas units and is anchored so; sizes are held within four canvases or stages, and
    /// positions near the slide.
    #[must_use]
    pub fn sane(mut e: Element) -> Element {
        let num = |v: f32, d: f32| if v.is_nan() || v.is_infinite() { d } else { v };
        let stage = on_stage(&e);
        let mut x = num(e.x, 0.0);
        let mut y = num(e.y, 0.0);
        let mut w = num(e.w, if stage { 0.5 } else { 400.0 });
        let mut h = num(e.h, if stage { 0.3 } else { 200.0 });
        let past = x.abs() > 4.0 || y.abs() > 4.0 || w > 4.0 || h > 4.0;
        if stage && past {
            e.anchor = Element::ANCHOR_CANVAS.to_string();
        }
        if stage && !past {
            x = coerce(x, -4.0, 4.0);
            y = coerce(y, -4.0, 4.0);
            w = coerce(w, 0.0, 4.0);
            h = coerce(h, 0.0, 4.0);
        } else {
            x = coerce(x, -Presentation::WIDTH * 2.0, Presentation::WIDTH * 3.0);
            y = coerce(y, -Presentation::HEIGHT * 2.0, Presentation::HEIGHT * 3.0);
            w = coerce(w, 0.0, Presentation::WIDTH * 4.0);
            h = coerce(h, 0.0, Presentation::HEIGHT * 4.0);
        }
        e.rotation = num(e.rotation, 0.0);
        (e.x, e.y, e.w, e.h) = (x, y, w, h);
        e
    }

    /// `sane(p)`: every element of it.
    #[must_use]
    pub fn sane_all(mut p: Presentation) -> Presentation {
        for slide in &mut p.slides {
            slide.elements = std::mem::take(&mut slide.elements).into_iter().map(sane).collect();
        }
        p
    }

    /// `toCanvas(e, stage)`: in canvas units, whatever it was anchored to.
    #[must_use]
    pub fn to_canvas(e: &Element, stage: &Box) -> Element {
        if !on_stage(e) {
            return e.clone();
        }
        let b = of(e, stage);
        Element { anchor: Element::ANCHOR_CANVAS.to_string(), x: b.x, y: b.y, w: b.w, h: b.h, ..e.clone() }
    }
}
