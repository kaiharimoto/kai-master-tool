//! R7.7a's lanes, Present's stage and show, in the shapes `ParityPresentStage.kt` wrote Kotlin's answers:
//! `present-stage` and `present-show`.
//!
//! A frame is a line a card. What a build and a glide give through `sin` is a double's sine narrowed to a float, which is
//! the same float on every machine, so it is held exactly.

use neue_core::kotlinx::Map;
use neue_core::present::play::builds::{self, ElementState};
use neue_core::present::play::morph;
use neue_core::present::play::present_show::{self, CompiledShow, Cursor};
use neue_core::present::present_model::{DeckFocus, DeckSnapshot, Element, Presentation, Slide};
use neue_core::present::stage::deck_stage::{self, StageFrame, Telling};
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::{self, Box};
use serde_json::{Value, json};

use crate::present::{box_of, box_text, boxes, doc, docs, field, int, line, list, number, read, text, texts, written};

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false"))
}

fn floats(input: &Value, key: &str) -> Vec<f32> {
    texts(input, key).into_iter().map(number).collect()
}

/// `ParityPresentStage.lines`.
fn lines(f: Option<&StageFrame>) -> Value {
    let Some(f) = f else { return json!([null]) };
    let at = |b: &Box| box_text(Some(b));
    let mut out: Vec<String> = Vec::new();
    for c in &f.cards {
        let group = c.group.as_deref().unwrap_or("null");
        let (id, outer, badge) = (c.id.to_string(), c.outer.to_string(), c.badge.to_string());
        let (place, alpha, lift) = (at(&c.place), written(c.alpha), written(c.emphasis));
        out.push(line([c.key.as_str(), &id, &place, &alpha, &lift, group, &outer, &badge], " "));
    }
    for l in &f.labels {
        out.push(format!("label {} {} {} {} {}", l.group, l.text, l.color, at(&l.place), written(l.alpha)));
    }
    if let Some(n) = &f.note {
        out.push(format!("note {}|{}|{}", n.title, n.text, at(&n.place)));
    }
    let Map(colors) = &f.colors;
    out.push(format!("colours {}", line(colors.iter().map(|(k, v)| format!("{k}={v}")), ";")));
    json!(out)
}

fn deck_of(input: &Value) -> DeckSnapshot {
    read::<Presentation>(text(input, "doc")).deck.expect("a deck")
}

fn steps_of(input: &Value) -> Vec<DeckFocus> {
    docs::<Slide>(input, "steps").into_iter().map(|s| s.deck.expect("a focus")).collect()
}

// ---- present-stage ---------------------------------------------------------------------------------------------------

fn ones(xs: impl IntoIterator<Item = bool>) -> String {
    xs.into_iter().map(|x| if x { '1' } else { '0' }).collect()
}

fn one_box(input: &Value) -> Value {
    let a = box_of(text(input, "box"));
    let others = boxes(input, "others");
    let of = |b: Box| box_text(Some(&b));
    let corners = |b: &Box| [(b.x, b.y), (b.right(), b.bottom()), (b.cx(), b.cy())];
    json!({
        "sides": line([a.right(), a.bottom(), a.cx(), a.cy(), a.area()].map(written), ","),
        "inset": ([0.0, 1.0, 4.0, -2.0].map(|by| of(a.inset(by)))),
        "contains": ones(others.iter().flat_map(corners).map(|(x, y)| a.contains(x, y))),
        "intersects": ones(others.iter().map(|b| a.intersects(b))),
        "intersection": others.iter().map(|b| box_text(a.intersection(b).as_ref())).collect::<Vec<_>>(),
        "union": others.iter().map(|b| of(a.union(b))).collect::<Vec<_>>(),
        "fitted": floats(input, "aspects").into_iter().map(|x| of(Box::fitted(&a, x))).collect::<Vec<_>>(),
        "lerp": ([0.0, 0.3, 1.0, 1.5].map(|t| of(a.lerp(&others[5], t)))),
    })
}

fn zones(input: &Value) -> Value {
    let p: Presentation = read(text(input, "doc"));
    let of = |camera: &str| {
        let own = Slide {
            camera: camera.to_string(),
            camera_box: Some(Box::new(300.0, 0.0, 400.0, 1080.0)),
            ..p.slides[0].clone()
        };
        let zone = webcam_layout::zone(&p.webcam, camera, None);
        let aspects = [None, Some(-1.0), Some(0.0), Some(0.4), Some(1.4), Some(3.0), Some(9.0), Some(f32::NAN)];
        let safe = webcam_layout::safe();
        let stage = |aspect| box_text(Some(&webcam_layout::stage(zone.as_ref(), aspect, &safe)));
        json!({
            "zone": box_text(zone.as_ref()),
            "own": box_text(slide_camera::zone(&p, &own).as_ref()),
            "bands": webcam_layout::bands(zone.as_ref(), &safe).iter().map(|b| box_text(Some(b))).collect::<Vec<_>>(),
            "stages": (aspects.map(stage)),
            "stageOf": box_text(Some(&webcam_layout::stage_of(&p, camera, Some(1.4)))),
        })
    };
    json!(texts(input, "cameras").into_iter().map(of).collect::<Vec<_>>())
}

/// A frame in a line: how many cards, the first's place and the last's, their outer sides together, and its labels.
fn brief(f: &StageFrame) -> String {
    let at = |b: Option<&Box>| box_text(b);
    let labels = line(f.labels.iter().map(|l| format!("{}{}", l.group, at(Some(&l.place)))), ";");
    let outer: i32 = f.cards.iter().map(|c| c.outer).sum();
    let (first, last) = (f.cards.first().map(|c| &c.place), f.cards.last().map(|c| &c.place));
    format!("{} {} {} {outer} {labels}", f.cards.len(), at(first), at(last))
}

fn drawn(input: &Value) -> Value {
    let (deck, steps, areas) = (deck_of(input), steps_of(input), boxes(input, "areas"));
    let whole: Vec<String> = areas.iter().map(|a| brief(&deck_stage::whole(&deck, a, None, &[]))).collect();
    let mut out = json!({ "whole": whole });
    for style in Presentation::STYLES {
        let told = areas.iter().take(12).zip([0, 1].into_iter().cycle()).map(|(stage, step)| {
            let telling = Telling { steps: &steps, style, step, stage, overview: false, dim: 0.3 };
            brief(&deck_stage::frame(&deck, &telling))
        });
        out[style] = json!(told.collect::<Vec<_>>());
    }
    out
}

fn bands(input: &Value) -> Value {
    let mut out = Vec::new();
    for a in boxes(input, "areas") {
        for z in boxes(input, "zones") {
            let bands = line(webcam_layout::bands(Some(&z), &a).iter().map(|b| box_text(Some(b))), " ");
            let stage = |aspect| box_text(Some(&webcam_layout::stage(Some(&z), aspect, &a)));
            out.push(format!("{bands} > {} > {}", stage(None), stage(Some(1.0))));
        }
    }
    json!(out)
}

/// `present-stage`: boxes, the camera's zone and the room it leaves, and a deck's frames.
pub fn present_stage(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(vec![
            written(webcam_layout::SAFE),
            written(webcam_layout::GAP),
            written(slide_camera::MIN),
            written(deck_stage::CARD_ASPECT),
            written(deck_stage::GAP_SHARE),
            written(deck_stage::LABEL_SHARE),
            written(deck_stage::SIDE_LANE),
            written(deck_stage::BOTTOM_LANE),
            written(deck_stage::ONE_CARD),
        ]),
        "box" => one_box(input),
        "around" => {
            let all = boxes(input, "boxes");
            json!((0..=all.len()).map(|n| box_text(Box::around(&all[..n]).as_ref())).collect::<Vec<_>>())
        }
        "zone" => zones(input),
        "bands" => bands(input),
        "camera" => {
            let boxes = boxes(input, "boxes");
            let hidden = Slide { camera: Slide::CAMERA_HIDDEN.to_string(), ..Slide::new("s") };
            json!({
                "clamp": boxes.iter().map(|b| box_text(Some(&slide_camera::clamp(b)))).collect::<Vec<_>>(),
                "moved": doc(&slide_camera::moved(hidden, &boxes[1])),
                "big": box_text(Some(&slide_camera::big())),
            })
        }
        "fold" => json!(doc(&slide_camera::fold(read(text(input, "doc"))))),
        "keys" => json!({
            "ids": texts(input, "keys").into_iter().map(|k| deck_stage::id_of(k).map(|i| i.to_string())).collect::<Vec<_>>(),
            "key": deck_stage::key("M", 900_000_001, 2),
        }),
        "copies" => {
            let (deck, steps) = (deck_of(input), steps_of(input));
            let last = i32::try_from(steps.len()).expect("few steps");
            let revealed = |i| deck_stage::revealed(&deck, &steps, i).join(",");
            let copy = |c: &deck_stage::Copy| format!("{} {} {}", c.key, c.id, c.section);
            json!({
                "copies": deck_stage::copies(&deck).iter().map(copy).collect::<Vec<_>>(),
                "focused": steps.iter().map(|s| deck_stage::focused(&deck, s).join(",")).collect::<Vec<_>>(),
                "revealed": (-1..=last).map(revealed).collect::<Vec<_>>(),
            })
        }
        "frame" => {
            let telling = Telling {
                steps: &steps_of(input),
                style: text(input, "style"),
                step: int(input, "step"),
                stage: &box_of(text(input, "stage")),
                overview: flag(input, "overview"),
                dim: number(text(input, "dim")),
            };
            lines(Some(&deck_stage::frame(&deck_of(input), &telling)))
        }
        "drawn" => drawn(input),
        "whole" => {
            let (deck, area) = (deck_of(input), box_of(text(input, "area")));
            let owned = |key| texts(input, key).into_iter().map(String::from).collect::<Vec<_>>();
            json!({
                "whole": lines(Some(&deck_stage::whole(&deck, &area, None, &[]))),
                "only": lines(Some(&deck_stage::whole(&deck, &area, Some(&owned("only")), &[]))),
                "sections": lines(Some(&deck_stage::whole(&deck, &area, None, &owned("sections")))),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- present-show ----------------------------------------------------------------------------------------------------

fn state_line(s: &ElementState) -> String {
    let parts = line([s.alpha, s.dx, s.dy, s.scale, s.rotation, s.clip, s.reveal, s.glow].map(written), ",");
    if s.visible() { parts } else { format!("{parts} hidden") }
}

fn cursor_line(c: Option<Cursor>) -> Option<String> {
    c.map(|c| format!("{}:{}", c.slide, c.step))
}

fn compiled(input: &Value) -> Value {
    let slide: Slide = read(text(input, "slide"));
    let times: Vec<i64> = list(input, "times").iter().map(|t| t.as_i64().expect("a Long")).collect();
    let compiled = builds::compile(&slide);
    let track = |t: &builds::Track| format!("{}/{}@{}-{}", t.element, t.anim.id, t.start_ms, t.end_ms());
    let gone = Element::new("gone", Element::TEXT);
    let states = |e: &Element| {
        let mut out: Vec<String> = Vec::new();
        for step in -1..=compiled.count() {
            for t in &times {
                let line = state_line(&builds::state(&compiled, e, step, *t));
                if !out.contains(&line) {
                    out.push(line);
                }
            }
        }
        out
    };
    let shown = |step: i32, t: i64| {
        let alpha = |e: &Element| f64::from(builds::state(&compiled, e, step, t).alpha);
        #[allow(clippy::cast_possible_truncation)] // Kotlin's own `toFloat()`.
        let sum = slide.elements.iter().map(alpha).sum::<f64>() as f32;
        written(sum)
    };
    json!({
        "steps": compiled.steps.iter().map(|s| line(s.iter().map(track), " ")).collect::<Vec<_>>(),
        "count": compiled.count(),
        "lengths": (-1..=compiled.count()).map(|i| compiled.length(i)).collect::<Vec<_>>(),
        "states": slide.elements.iter().chain([&gone]).map(states).collect::<Vec<_>>(),
        "at": (0..compiled.count()).flat_map(|s| times.iter().map(move |t| (s, *t))).map(|(s, t)| shown(s, t)).collect::<Vec<_>>(),
    })
}

fn show(input: &Value) -> Value {
    let show = CompiledShow::new(read(text(input, "doc")));
    let slides = i32::try_from(show.presentation.slides.len()).expect("few slides");
    let all: Vec<i32> = (-1..=slides).collect();
    let with_steps = |slides: &[i32], go: &dyn Fn(Cursor) -> Option<Cursor>| {
        let mut out = Vec::new();
        for s in slides {
            out.extend((0..=5).map(|step| cursor_line(go(Cursor::new(*s, step)))));
        }
        out
    };
    let far: Vec<i32> = all.iter().copied().chain([40]).collect();
    let clicks = Element {
        animations: show
            .presentation
            .slides
            .iter()
            .flat_map(|s| &s.elements)
            .next()
            .map_or(Vec::new(), |e| e.animations.clone()),
        ..Element::new("e", Element::TEXT)
    };
    json!({
        "zones": all.iter().map(|i| box_text(show.zone(*i).as_ref())).collect::<Vec<_>>(),
        "stages": all.iter().map(|i| box_text(Some(&show.stage(*i)))).collect::<Vec<_>>(),
        "steps": all.iter().map(|i| show.deck_step_of(*i)).collect::<Vec<_>>(),
        "first": cursor_line(show.first()),
        "last": cursor_line(show.last()),
        "clicks": show.clicks(),
        "next": with_steps(&all, &|c| show.next(c)),
        "previous": with_steps(&far, &|c| show.previous(c)),
        "at": all.iter().flat_map(|i| [show.at(*i, false), show.at(*i, true)]).map(cursor_line).collect::<Vec<_>>(),
        "sections": show.section_starts(),
        "cues": (0..).zip(&show.presentation.slides).map(|(i, _)| {
            let c = show.cues(i);
            format!("{} {} {} {}", c.count, c.split(), c.at(1), c.warning().unwrap_or("null".to_string()))
        }).collect::<Vec<_>>(),
        "slideFor": texts(input, "keys").into_iter().map(|k| show.slide_for(k).map(|i| i.to_string())).collect::<Vec<_>>(),
        "states": all.iter().map(|i| state_line(&CompiledShow::state(&show, Cursor::new(*i, 1), &clicks, 120))).collect::<Vec<_>>(),
    })
}

fn glide(input: &Value) -> Value {
    let deck = deck_of(input);
    let cards = |cards: &[i32]| DeckFocus { cards: cards.to_vec(), ..DeckFocus::new() };
    let steps = [
        DeckFocus { note: "All".to_string(), ..DeckFocus::whole() },
        DeckFocus { groups: vec!["a".to_string()], note: "Some".to_string(), ..DeckFocus::new() },
        cards(&[900_000_001, 900_000_201]),
        cards(&[900_000_100]),
    ];
    let stage = Box::new(48.0, 48.0, 1824.0, 984.0);
    let frame = |step: i32| {
        let style = text(input, "style");
        let telling = Telling { steps: &steps, style, step, stage: &stage, overview: false, dim: 0.28 };
        (step >= 0).then(|| deck_stage::frame(&deck, &telling))
    };
    let (a, b) = (frame(int(input, "from")), frame(int(input, "to")));
    let between = |t: f32| lines(Some(&present_show::between(a.as_ref(), b.as_ref(), t)));
    json!(floats(input, "moments").into_iter().map(between).collect::<Vec<_>>())
}

/// `present-show`: a slide's builds at many moments, the show moved through, the deck's glide and Morph.
pub fn present_show(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(vec![written(builds::RISE), written(builds::FLY),]),
        "builds" => compiled(input),
        "effect" => {
            let (effect, shares) = (text(input, "effect"), floats(input, "shares"));
            json!({
                "enter": shares.iter().map(|p| state_line(&builds::enter(effect, *p))).collect::<Vec<_>>(),
                "emphasis": shares.iter().map(|p| state_line(&builds::emphasis(effect, *p))).collect::<Vec<_>>(),
            })
        }
        "show" => show(input),
        "deck" => {
            let show = CompiledShow::new(read(text(input, "doc")));
            let (slide, overview) = (int(input, "slide"), flag(input, "overview"));
            let first = lines(show.deck_frame(slide, overview).as_deref());
            assert_eq!(first, lines(show.deck_frame(slide, overview).as_deref()), "a frame kept is the frame made");
            first
        }
        "glide" => glide(input),
        "travel" => {
            let ends = boxes(input, "from").into_iter().zip(boxes(input, "to"));
            json!(
                ends.map(|(from_box, to_box)| {
                    let p = morph::Partner { from: "a".into(), to: "b".into(), from_box, to_box };
                    state_line(&morph::travel(&p, 0.25))
                })
                .collect::<Vec<_>>()
            )
        }
        "morph" => {
            let (leaving, arriving): (Slide, Slide) = (read(text(input, "leaving")), read(text(input, "arriving")));
            let home = Box::new(48.0, 48.0, 1824.0, 984.0);
            let pairs = morph::pairs(&leaving, &home, &arriving, &Box::new(100.0, 20.0, 900.0, 700.0));
            let pair = |p: &morph::Partner| {
                let travel = line([-1.0, 0.0, 0.3, 1.0, 2.0].map(|t| state_line(&morph::travel(p, t))), " ");
                format!("{} {} {} {} {travel}", p.from, p.to, box_text(Some(&p.from_box)), box_text(Some(&p.to_box)))
            };
            json!(pairs.iter().map(pair).collect::<Vec<_>>())
        }
        other => panic!("no op {other:?}"),
    }
}
