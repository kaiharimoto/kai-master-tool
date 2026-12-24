//! What the sweeps over Present press about, and what a press changed of it, in words.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use neue_core::json;
use neue_core::present::present_codec;
use neue_core::present::present_model::{
    Anim, Chart, ChartSeries, DeckFocus, Element, Fill, Para, Presentation, RunStyle, Shadow, Slide, SnapGroup, Stat,
    Stroke, Transition,
};
use neue_core::present::stage::webcam_layout::{Box, WebcamZone};
use neue_core::present::themes;

fn words(id: &str, said: &str) -> Element {
    let paras = vec![Para::of(said, RunStyle::new(), Para::ALIGN_LEFT)];
    Element { paras, padding: 8.0, ..Element::placed(id, Element::TEXT, 200.0, 200.0, 600.0, 160.0) }
}

fn shape(id: &str, kind: &str) -> Element {
    Element { shape: kind.into(), ..Element::placed(id, Element::SHAPE, 1_200.0, 600.0, 300.0, 200.0) }
}

fn of(id: &str, kind: &str) -> Element {
    Element::placed(id, kind, 300.0, 300.0, 800.0, 400.0)
}

fn fill(kind: &str, stops: &[&str]) -> Fill {
    Fill {
        stops: stops.iter().map(ToString::to_string).collect(),
        ..Fill { kind: kind.into(), ..Fill::solid("#112233") }
    }
}

/// A slide's worth of everything there is to press about.
fn things() -> Vec<Element> {
    let edged = Element {
        fill: Some(Fill::solid("#112233")),
        stroke: Some(Stroke { width: 6.0, ..Stroke::new() }),
        shadow: Some(Shadow::new()),
        corner: 20.0,
        ..shape("edged", Element::SHAPE_ROUNDED)
    };
    let build = |id: &str, kind: &str, order: i32| Anim { kind: kind.into(), order, delay_ms: 200, ..Anim::new(id) };
    let series = ChartSeries { name: "Won".into(), values: vec![3.0, 4.5], ..ChartSeries::new() };
    vec![
        Element {
            animations: vec![build("a", Anim::ENTRANCE, 0), build("c", Anim::EXIT, 2)],
            ..words("words", "One two")
        },
        Element { animations: vec![build("b", Anim::EMPHASIS, 1)], ..edged },
        Element { fill: Some(fill(Fill::LINEAR, &["#111111", "#222222"])), ..shape("faded", Element::SHAPE_RECT) },
        shape("line", Element::SHAPE_ARROW_LINE),
        Element { group: Some("g".into()), ..shape("first", Element::SHAPE_STAR) },
        Element { group: Some("g".into()), x: 100.0, ..shape("second", Element::SHAPE_STAR) },
        Element { locked: true, ..of("picture", Element::IMAGE) },
        of("card", Element::CARD),
        of("cards", Element::CARDS),
        Element {
            stat: Some(Stat { value: "12".into(), label: "a".into(), sub: "b".into() }),
            ..of("stat", Element::STAT)
        },
        Element { table: vec![vec!["a".into(), "b".into()]], ..of("table", Element::TABLE) },
        Element {
            chart: Some(Chart { labels: vec!["x".into(), "y".into()], series: vec![series], ..Chart::new() }),
            ..of("chart", Element::CHART)
        },
        Element { qr: Some("made up".into()), ..of("code", Element::QR) },
        of("deck", Element::DECK),
    ]
}

/// The talk everything is pressed over: a slide of everything, one of the deck, and one with a ground of its own.
pub fn talk(p: Presentation) -> Presentation {
    let mut whole = p.deck.clone().expect("a deck");
    whole.deck_id = None;
    let group = |id: &str, name: &str, order: i32| SnapGroup { order, ..SnapGroup::new(id, name) };
    whole.groups = vec![group("g1", "Openers", 0), group("g2", "Answers", 1)];
    let ids = whole.distinct();
    whole.assignments = neue_core::kotlinx::Map(vec![(ids[0], "g1".into()), (ids[1], "g2".into())]);
    let deck = DeckFocus { title: "Step".into(), groups: vec!["g1".into()], ..DeckFocus::new() };
    let slides = vec![
        Slide { title: "All".into(), elements: things(), ..Slide::new("one") },
        Slide { title: "Step".into(), deck: Some(deck), ..Slide::new("two") },
        Slide {
            title: "Ground".into(),
            section: Some("Part".into()),
            background: Some(fill(Fill::LINEAR, &["#111111", "#222222"])),
            transition: Transition { kind: Transition::PUSH.into(), ..Transition::new() },
            ..Slide::new("three")
        },
        Slide { background: Some(Fill::solid("#333333")), ..Slide::new("four") },
    ];
    let own = Box { x: 100.0, y: 100.0, w: 480.0, h: 270.0 };
    let webcam =
        WebcamZone { enabled: true, preset: WebcamZone::CUSTOM.into(), custom: Some(own), ..WebcamZone::new() };
    Presentation {
        deck: Some(whole),
        theme: themes::NEUE.into(),
        theme_override: None,
        webcam,
        creator: "Robin Example".into(),
        slides,
        ..p
    }
}

/// The names dice gave what is on its slides, in their order.
fn named(p: &Presentation) -> Vec<String> {
    let mut out = Vec::new();
    for slide in &p.slides {
        out.push(slide.id.clone());
        for e in &slide.elements {
            out.push(e.id.clone());
            out.extend(e.group.clone());
            out.extend(e.animations.iter().map(|a| a.id.clone()));
        }
    }
    out
}

fn text(p: &Presentation) -> String {
    present_codec::encode(p).expect("its text")
}

/// Every value of a presentation's `text`, by where it stands.
fn flat(text: &str) -> BTreeMap<String, String> {
    fn into(at: &str, of: &json::Element, out: &mut BTreeMap<String, String>) {
        match of {
            json::Element::Object(all) => {
                out.insert(at.to_string(), "there".into());
                all.entries().for_each(|(k, v)| into(&format!("{at}.{k}"), v, out));
            }
            json::Element::Null => {}
            json::Element::Array(all) => {
                let mut order = Vec::new();
                for (i, v) in all.iter().enumerate() {
                    // A thing is known by its name, so that one put before it moves nothing else.
                    let id = v.as_object().and_then(|of| of.get("id")).and_then(json::Element::content);
                    let name = id.map_or_else(|| i.to_string(), ToString::to_string);
                    into(&format!("{at}/{name}"), v, out);
                    order.push(name);
                }
                out.insert(format!("{at}#"), order.join(","));
            }
            one @ json::Element::Primitive { .. } => {
                let said = json::write(one).expect("words");
                // When something was made is said to be a time, and not which.
                let time = said.len() == 13 && said.bytes().all(|b| b.is_ascii_digit());
                out.insert(at.to_string(), if time { "a time".into() } else { said });
            }
        }
    }
    let mut out = BTreeMap::new();
    into("", &json::parse(text).expect("a tree"), &mut out);
    out.retain(|at, _| at != ".updatedAt");
    out
}
/// What became of `before`, in words.
pub fn changes(before: &Presentation, after: &Presentation) -> String {
    let own = named(before);
    let mut after = (text(after), named(after));
    after.1.retain(|id| !own.contains(id));
    after.1.dedup();
    // The names of what is new are dice's: called by their order instead.
    for (i, id) in after.1.iter().enumerate() {
        after.0 = after.0.replace(&format!("\"{id}\""), &format!("\"new {}\"", i + 1));
    }
    let (was, is) = (flat(&text(before)), flat(&after.0));
    let mut out = String::new();
    for at in was.keys().chain(is.keys().filter(|at| !was.contains_key(*at))) {
        let (from, to) = (was.get(at), is.get(at));
        // What is gone or come whole is said once.
        let parent = at.rfind(['.', '/']).map(|end| &at[..end]).filter(|parent| !parent.is_empty());
        let whole = |of: &BTreeMap<String, String>| parent.is_some_and(|parent| of.contains_key(parent));
        let gone = to.is_none() && whole(&was) && !whole(&is);
        if from != to && !gone {
            let end = |v: Option<&String>| v.cloned().unwrap_or_else(|| "nothing".into());
            let _ = write!(out, "; {} {} > {}", at.trim_start_matches(".slides/"), end(from), end(to));
        }
    }
    out.trim_start_matches("; ").to_string()
}
