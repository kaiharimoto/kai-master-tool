//! R7.7a's lanes, Present's edits, in the shapes `ParityPresentEdits.kt` wrote Kotlin's answers: `present-edits`,
//! `present-shapes` and `present-text`.
//!
//! What a turned box gives through `sin`, `cos` and `atan2` is a double's narrowed to a float, which is the same float
//! on every machine, so it is held exactly.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::duel::rules::DuelRandom;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx::Map;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::present::edit::edit_history::EditHistory;
use neue_core::present::edit::editor_edits::{self, SlidePicks};
use neue_core::present::edit::present_edits::{self, Beginning, Taken, slide_clip};
use neue_core::present::edit::rich_text;
use neue_core::present::edit::slide_zoom::{self, SlideZoom};
use neue_core::present::edit::transform::{self, Drag, Handle};
use neue_core::present::edit::{align, snap};
use neue_core::present::present_model::{Element, Para, Presentation, Run, RunStyle, Slide};
use neue_core::present::slide_layouts;
use neue_core::present::stage::webcam_layout::Box;
use neue_core::sync::sha256::hex_text;
use serde_json::{Value, json};

use crate::present::{
    answered, box_of, box_text, boxes, doc, docs, int, line, list, number, numbers, read, text, texts, written,
};

fn boxed(b: &Box) -> String {
    box_text(Some(b))
}

fn all_boxed(bs: &[Box]) -> Vec<String> {
    bs.iter().map(boxed).collect()
}

fn sorted(mut xs: Vec<String>) -> Vec<String> {
    xs.sort_by(|a, b| neue_core::kotlin::compare(a, b));
    xs
}

// ---- present-edits ---------------------------------------------------------------------------------------------------

/// The ids in one word.
fn ids(word: &str) -> Vec<String> {
    word.split(' ').filter(|id| !id.is_empty()).map(String::from).collect()
}

/// `ParityPresentEdits.made`.
fn made(p: Presentation, e: &[&str], random: &mut Random) -> Presentation {
    let whole = |i: usize| e[i].parse::<i32>().expect("a number");
    match e[0] {
        "steps" => present_edits::steps_from_groups(p, random),
        "add" => {
            let slide = slide_layouts::slide(e[1], random);
            present_edits::add_slide(p, slide, (e.len() > 2).then(|| whole(2)))
        }
        "hide" => present_edits::update_slide(p, e[1], |s| Slide { hidden: !s.hidden, ..s }),
        "drop" => present_edits::remove_slides(p, &ids(e[1])),
        "copy" => present_edits::duplicate_slides(p, &ids(e[1]), random),
        "move" => present_edits::move_slides(p, &ids(e[1]), whole(2)),
        "put" => {
            let new = [Element::new("new", Element::SHAPE), Element::new("newer", Element::TEXT)];
            present_edits::add_elements(p, e[1], &new)
        }
        "name" => {
            let named = |it: Element| Element { name: e[3].to_string(), x: it.x + 1.0, ..it };
            present_edits::update_elements(p, e[1], &ids(e[2]), named)
        }
        "erase" => present_edits::remove_elements(p, e[1], &ids(e[2])),
        "twin" => present_edits::duplicate_elements(p, e[1], &ids(e[2]), number(e[3]), random).0,
        "order" => present_edits::order(p, e[1], &ids(e[2]), e[3]),
        "group" => present_edits::group(p, e[1], &ids(e[2]), random),
        "ungroup" => present_edits::ungroup(p, e[1], &ids(e[2])),
        "creator" => editor_edits::set_creator(&p, e[1]),
        "retell" => editor_edits::retell(p, e[1]),
        other => panic!("no edit {other:?}"),
    }
}

fn snapshot() -> Value {
    let cards = |ids: &[i32]| ids.iter().map(|id| CardId(*id)).collect::<Vec<_>>();
    let deck = Deck { main: cards(&[1, 1, 2]), extra: cards(&[3]), side: cards(&[1]) };
    let group = |id: &str, name: &str, color: i32, order: i32| DeckGroup {
        id: id.to_string(),
        name: name.to_string(),
        color,
        order,
    };
    let groups = DeckGroups {
        groups: vec![group("b", "B", 4, 1), group("a", "A", 5, 0), group("c", "C", 6, 1)],
        assignments: vec![(CardId(2), "b".to_string()), (CardId(1), "a".to_string())],
        fitted: cards(&[2, 1]),
    };
    let taken = Taken {
        name: "Small".to_string(),
        deck_id: Some("d9".to_string()),
        arrangement: "AS_IS".to_string(),
        arts: Map(vec![(2, 22)]),
        palette: 3,
        now: 77,
    };
    let deck = present_edits::snapshot(&deck, &groups, taken);
    json!(doc(&Presentation { deck: Some(deck), ..Presentation::new("p", "n") }))
}

/// A run of edits, each undone and made again.
fn run(input: &Value) -> Value {
    let start: Presentation = read(text(input, "doc"));
    let mut history: EditHistory<Presentation> =
        EditHistory::new(usize::try_from(int(input, "limit")).expect("a limit"));
    let mut random = DuelRandom::for_entry(8, int(input, "run"));
    let hash = |p: &Presentation| hex_text(&doc(p));
    let mut now = start.clone();
    let mut forward = vec![now.clone()];
    for e in list(input, "edits") {
        let words: Vec<&str> = e.as_array().expect("an edit").iter().map(|w| w.as_str().expect("a word")).collect();
        history.push(now.clone(), words[0], None);
        now = made(now, &words, &mut random);
        forward.push(now.clone());
    }
    let last = now.clone();
    let mut undone = Vec::new();
    while history.can_undo() {
        now = history.undo(now).expect("an edit to undo");
        undone.push(now.clone());
    }
    let kept = forward.len() - 1 - undone.len();
    assert!(
        undone.iter().rev().eq(&forward[kept..forward.len() - 1]),
        "every edit undone gives back the document it changed"
    );
    let mut again = Vec::new();
    while history.can_redo() {
        now = history.redo(now).expect("an edit to make again");
        again.push(now.clone());
    }
    assert!(again.iter().eq(&forward[kept + 1..]), "every edit made again gives the document it made");
    json!({
        "made": forward.iter().map(hash).collect::<Vec<_>>(),
        "last": doc(&last),
        "undone": undone.iter().map(hash).collect::<Vec<_>>(),
        "again": again.iter().map(hash).collect::<Vec<_>>(),
    })
}

fn history(input: &Value) -> Value {
    let limit = usize::try_from(int(input, "limit")).expect("a limit");
    let mut history: EditHistory<i32> = if limit == 200 { EditHistory::default() } else { EditHistory::new(limit) };
    let mut now = 0;
    let mut out = Vec::new();
    for step in text(input, "script").split(", ") {
        let words: Vec<&str> = step.split(' ').collect();
        match words[0] {
            "push" => {
                history.push(now, words[1], Some(words[2]).filter(|k| *k != "-"));
                now += 1;
            }
            "seal" => history.seal(),
            "clear" => history.clear(),
            "undo" => now = history.undo(now).unwrap_or(now),
            _ => now = history.redo(now).unwrap_or(now),
        }
        let label = |l: Option<&str>| l.unwrap_or("null").to_string();
        let (undo, redo) = (label(history.undo_label()), label(history.redo_label()));
        out.push(format!("{now} {} {} {undo} {redo}", history.can_undo(), history.can_redo()));
    }
    json!(out)
}

fn picks(input: &Value) -> Value {
    let owned = |key: &str| texts(input, key).into_iter().map(String::from).collect::<Vec<_>>();
    let order = owned("order");
    let p = SlidePicks { current: text(input, "current").to_string(), picked: owned("picked") };
    let click = |c: &str| {
        let (id, how) = c.split_once(' ').expect("a click");
        let next = p.click(&order, id, how == "shift" || how == "both", how == "ctrl" || how == "both");
        format!("{}: {}", next.current, sorted(next.picked).join(" "))
    };
    json!({ "all": p.all(&order).join(" "), "clicks": texts(input, "clicks").into_iter().map(click).collect::<Vec<_>>() })
}

fn retold(input: &Value) -> Value {
    let p: Presentation = read(text(input, "doc"));
    let mut out = Vec::new();
    for from in Presentation::STYLES {
        for to in Presentation::STYLES {
            let told = editor_edits::retell(Presentation { style: from.to_string(), ..p.clone() }, to);
            out.push(format!("{} {}", told.style, line(told.slides.iter().map(|s| &s.id), " ")));
        }
    }
    json!(out)
}

/// `present-edits`: every edit, the editor's own, the slides picked, and undo and redo.
pub fn present_edits(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(vec![
            present_edits::FORWARD.to_string(),
            present_edits::BACKWARD.to_string(),
            present_edits::FRONT.to_string(),
            present_edits::BACK.to_string(),
            slide_clip::ELEMENTS.to_string(),
            slide_clip::SLIDES.to_string(),
        ]),
        "snapshot" => snapshot(),
        "profile" => {
            let from: Presentation = read(text(input, "from"));
            let beginning = Beginning {
                id: from.id,
                name: from.name,
                deck: from.deck,
                style: from.style,
                theme: "ink".to_string(),
                webcam: from.webcam,
                creator: from.creator,
                now: 55,
            };
            let mut random = DuelRandom::for_entry(3, int(input, "seed"));
            json!(doc(&present_edits::new_profile(beginning, &mut random)))
        }
        "edit" => {
            let mut random = DuelRandom::for_entry(4, 0);
            json!(doc(&made(read(text(input, "doc")), &texts(input, "edit"), &mut random)))
        }
        "withGroups" => {
            let p: Presentation = read(text(input, "doc"));
            let picked: Vec<Vec<String>> = texts(input, "picked").into_iter().map(ids).collect();
            let copied = |ids: &Vec<String>| {
                present_edits::duplicate_elements(p.clone(), "t", ids, 1.0, &mut DuelRandom::for_entry(4, 1))
                    .1
                    .join(" ")
            };
            json!({
                "ids": picked.iter().map(|ids| present_edits::with_groups(&p.slides[0], ids).join(" ")).collect::<Vec<_>>(),
                "copies": picked.iter().map(copied).collect::<Vec<_>>(),
            })
        }
        "run" => run(input),
        "history" => history(input),
        "look" => json!(doc(&editor_edits::restore_look(&read(text(input, "now")), &read(text(input, "before"))))),
        "creator" => {
            let name = text(input, "name");
            let p: Presentation = read(text(input, "doc"));
            json!({ "doc": doc(&editor_edits::set_creator(&p, name)), "line": editor_edits::creator_line(name) })
        }
        "words" => {
            let word = |w: &Value, i: usize| w[i].as_str().expect("a word").to_string();
            let replaced = |w: &Value| editor_edits::replace_word(&word(w, 0), &word(w, 1), &word(w, 2));
            json!(list(input, "words").iter().map(replaced).collect::<Vec<_>>())
        }
        "place" => {
            let mut out = Vec::new();
            for stage in boxes(input, "stages") {
                for size in texts(input, "sizes").into_iter().map(numbers) {
                    out.extend([0.9, 0.5].map(|fill| boxed(&editor_edits::place_in(&stage, size[0], size[1], fill))));
                }
            }
            json!(out)
        }
        "retell" => retold(input),
        "work" => {
            let held =
                |p: &Presentation| [json!(editor_edits::deck_slides(p)), json!(editor_edits::deck_slides_hold_work(p))];
            json!(docs(input, "docs").iter().flat_map(held).collect::<Vec<_>>())
        }
        "number" => {
            let (low, high) = (number(text(input, "low")), number(text(input, "high")));
            let typed = |t: &str| answered(editor_edits::number(t, low, high).map(|v| json!(v.map(written))));
            json!(texts(input, "typed").into_iter().map(typed).collect::<Vec<_>>())
        }
        "picks" => picks(input),
        other => panic!("no op {other:?}"),
    }
}

// ---- present-shapes --------------------------------------------------------------------------------------------------

fn pairs(input: &Value, key: &str) -> Vec<(f32, f32)> {
    texts(input, key).into_iter().map(numbers).map(|v| (v[0], v[1])).collect()
}

fn pair(p: (f32, f32)) -> String {
    format!("{},{}", written(p.0), written(p.1))
}

#[allow(clippy::many_single_char_names)] // A view's w and h, a place's x and y, and Kotlin's z.
fn zoomed(input: &Value) -> Value {
    let view = numbers(text(input, "view"));
    let (w, h) = (view[0], view[1]);
    let mut z = SlideZoom::FIT;
    let mut out = Vec::new();
    for m in texts(input, "moves") {
        let words: Vec<&str> = m.split(' ').collect();
        let (factor, x, y) = (number(words[1]), number(words[2]), number(words[3]));
        z = match words[0] {
            "zoom" => z.zoom_around(factor, (x, y), (w, h)),
            "pan" => z.panned(x - 500.0, y - 350.0, w, h),
            _ => SlideZoom { zoom: factor * 2.0, pan_x: x, pan_y: -0.0 }.kept(w, h),
        };
        let place = [z.scale(w, h), z.origin_x(w, h), z.origin_y(w, h), z.to_canvas_x(x, w, h), z.to_canvas_y(y, w, h)];
        out.push(format!(
            "{},{},{},{},{},{}",
            written(z.zoom),
            written(z.pan_x),
            written(z.pan_y),
            z.percent(),
            z.is_fitted(),
            line(place.map(written), ",")
        ));
    }
    json!({ "fitted": written(slide_zoom::fitted(w, h)), "views": out })
}

/// `present-shapes`: boxes snapped, lined up, spaced, sized and turned, and the slide zoomed.
pub fn present_shapes(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!(vec![
            align::LEFT.to_string(),
            align::CENTER.to_string(),
            align::RIGHT.to_string(),
            align::TOP.to_string(),
            align::MIDDLE.to_string(),
            align::BOTTOM.to_string(),
            written(transform::MIN),
            written(slide_zoom::MIN),
            written(slide_zoom::MAX),
            written(slide_zoom::STEP),
            written(slide_zoom::ROOM),
        ]),
        "handles" => json!(Handle::ENTRIES.map(|h| format!("{},{}", h.hx(), h.hy()))),
        "snap" => {
            let moving = box_of(text(input, "moving"));
            let s = snap::moving(&moving, &boxes(input, "targets"), number(text(input, "threshold")));
            let mut out = vec![pair((s.dx, s.dy))];
            out.extend(
                s.guides.iter().map(|g| format!("{},{}", g.vertical, line([g.at, g.from, g.to].map(written), ","))),
            );
            json!(out)
        }
        "align" => {
            let (boxes, to) = (boxes(input, "boxes"), box_of(text(input, "to")));
            let mut out = serde_json::Map::new();
            for edge in [align::LEFT, align::CENTER, align::RIGHT, align::TOP, align::MIDDLE, align::BOTTOM, "LATER"] {
                out.insert(edge.to_string(), json!(all_boxed(&align::align(&boxes, edge, None))));
                out.insert(format!("{edge} to"), json!(all_boxed(&align::align(&boxes, edge, Some(&to)))));
            }
            out.insert("across".to_string(), json!(all_boxed(&align::distribute(&boxes, true))));
            out.insert("down".to_string(), json!(all_boxed(&align::distribute(&boxes, false))));
            Value::Object(out)
        }
        "resize" => {
            let (b, turn) = (box_of(text(input, "box")), number(text(input, "turn")));
            let drags = pairs(input, "drags");
            let sized = |h: Handle| {
                let held = |(dx, dy): &(f32, f32)| {
                    let ways = [(false, false), (true, false), (false, true), (true, true)];
                    let to = |(keep_aspect, from_centre)| {
                        boxed(&transform::resize(&b, turn, h, Drag { dx: *dx, dy: *dy, keep_aspect, from_centre }))
                    };
                    line(ways.map(to), ";")
                };
                line(drags.iter().map(held), " ")
            };
            json!(Handle::ENTRIES.map(sized))
        }
        "turned" => {
            let (b, turn) = (box_of(text(input, "box")), number(text(input, "turn")));
            let at = pairs(input, "at");
            let hit = |slop: f32| {
                at.iter()
                    .map(|(x, y)| if transform::hit(&b, turn, *x, *y, slop) { '1' } else { '0' })
                    .collect::<String>()
            };
            let points = |(x, y): &(f32, f32)| {
                pair((transform::rotation(&b, *x, *y, false), transform::rotation(&b, *x, *y, true)))
            };
            json!({
                "bounds": boxed(&transform::bounds(&b, turn)),
                "handles": (Handle::ENTRIES.map(|h| pair(transform::handle_point(&b, turn, h)))),
                "hit": hit(0.0),
                "near": hit(40.0),
                "points": at.iter().map(points).collect::<Vec<_>>(),
                "moved": boxed(&transform::moved(&b, turn, -turn)),
            })
        }
        "group" => {
            let group = boxes(input, "boxes");
            let mut out = Vec::new();
            for from in boxes(input, "from") {
                for to in boxes(input, "to") {
                    out.push(all_boxed(&transform::scale_group(&group, &from, &to)).join(" "));
                }
            }
            json!(out)
        }
        "zoom" => zoomed(input),
        other => panic!("no op {other:?}"),
    }
}

// ---- present-text ----------------------------------------------------------------------------------------------------

fn paras_text(paras: Vec<Para>) -> String {
    doc(&Element { paras, ..Element::new("e", Element::TEXT) })
}

fn styled(style: RunStyle) -> Vec<Para> {
    vec![Para { runs: vec![Run { text: String::new(), style }], ..Para::new() }]
}

/// `present-text`: styled words read as one text, typed over and restyled.
pub fn present_text(input: &Value) -> Value {
    let paras = read::<Element>(text(input, "paras")).paras;
    match text(input, "op") {
        "typed" => {
            let (flat, spans) = rich_text::flatten(&paras);
            let span = |s: &rich_text::Span| {
                let style = doc(&Element { paras: styled(s.style.clone()), ..Element::new("e", "T") });
                format!("{}-{} {style}", s.start, s.end)
            };
            let typed = |t: &str| paras_text(rich_text::edit(&paras, t));
            json!({
                "text": flat,
                "spans": spans.iter().map(span).collect::<Vec<_>>(),
                "edited": texts(input, "typed").into_iter().map(typed).collect::<Vec<_>>(),
            })
        }
        "restyled" => {
            let spans: Vec<(i32, i32)> = texts(input, "spans")
                .into_iter()
                .map(|s| s.split_once(',').expect("a span"))
                .map(|(a, b)| (a.parse().expect("a place"), b.parse().expect("a place")))
                .collect();
            let blue = |s: RunStyle| RunStyle { italic: true, color: Some("blue".to_string()), ..s };
            let restyle = |(a, b): &(i32, i32)| paras_text(rich_text::restyle(&paras, *a, *b, blue));
            let clear = |(a, b): &(i32, i32)| paras_text(rich_text::restyle(&paras, *a, *b, |_| RunStyle::new()));
            let style = |(a, b): &(i32, i32)| paras_text(styled(rich_text::style_of(&paras, *a, *b)));
            json!({
                "restyled": spans.iter().map(restyle).collect::<Vec<_>>(),
                "cleared": spans.iter().map(clear).collect::<Vec<_>>(),
                "styles": spans.iter().map(style).collect::<Vec<_>>(),
            })
        }
        "again" => {
            let mut paras = paras;
            let mut out = Vec::new();
            for t in texts(input, "typed") {
                paras = rich_text::edit(&paras, t);
                out.push(paras_text(paras.clone()));
            }
            json!(out)
        }
        other => panic!("no op {other:?}"),
    }
}
