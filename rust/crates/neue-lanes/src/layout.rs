//! The builder's layout's lanes, in the shape `ParityLayout.kt` wrote Kotlin's answers: `deck-fit`, `deck-reorder`,
//! `grid`, `group-bands`, `group-pieces` and `panes`.
//!
//! A float goes in and comes out as `Float.toString()`'s text: read with [`kotlin::to_float_or_null`] and written with
//! [`kotlin::float_to_string`], both held to the JVM by `kotlin-numbers`.

use neue_core::kotlin;
use neue_core::layout::deck_box;
use neue_core::layout::deck_fit::{self, DeckFit, SectionFit, SectionFitRequest};
use neue_core::layout::deck_labels;
use neue_core::layout::deck_list::{self, Kind};
use neue_core::layout::deck_reorder::{self, Landing, Session};
use neue_core::layout::deck_zoom;
use neue_core::layout::edge_reveal::{self, Bars, Revealed, Strips};
use neue_core::layout::form_factor::{self, FormFactor, ScreenOrientation};
use neue_core::layout::grid_drop_resolver::{self, ItemBox};
use neue_core::layout::grid_fit;
use neue_core::layout::grid_region;
use neue_core::layout::grid_step::{self, StepDirection};
use neue_core::layout::group_bands::{self, BandInput, BandLayout, BandMemory, BandSolves, GroupArrangement};
use neue_core::layout::group_pieces::{self, PieceLayout};
use neue_core::layout::group_rows::{self, RowInput};
use neue_core::layout::pane_budget::{self, Choices, Holds};
use neue_core::layout::tool_fold::{self, Tool};
use serde_json::{Value, json};

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

fn int_of(value: &Value) -> i32 {
    value.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{value} is not an Int"))
}

fn int(input: &Value, key: &str) -> i32 {
    int_of(field(input, key))
}

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(int_of).collect()
}

fn float_of(value: &Value) -> f32 {
    let written = value.as_str().unwrap_or_else(|| panic!("{value} is not a float's text"));
    kotlin::to_float_or_null(written).unwrap_or_else(|| panic!("{written:?} is not a float"))
}

fn float(input: &Value, key: &str) -> f32 {
    float_of(field(input, key))
}

fn floats(input: &Value, key: &str) -> Vec<f32> {
    list(input, key).iter().map(float_of).collect()
}

/// A float as Kotlin's `Float.toString()` writes it.
fn written(value: f32) -> Value {
    Value::from(kotlin::float_to_string(value))
}

fn int_or_null(value: Option<i32>) -> Value {
    value.map_or(Value::Null, Value::from)
}

/// A sweep as one line of text, as `ParityLayout.line` writes it: the items as Kotlin writes them, `by` between.
fn line<T: ToString>(items: impl IntoIterator<Item = T>, by: &str) -> Value {
    Value::from(items.into_iter().map(|item| item.to_string()).collect::<Vec<_>>().join(by))
}

/// An `Int?` as `line` writes it: a dash for null.
fn or_dash(value: Option<i32>) -> String {
    value.map_or_else(|| "-".to_string(), |v| v.to_string())
}

/// Floats as `line` writes them, by `Float.toString`.
fn float_line(values: impl IntoIterator<Item = f32>, by: &str) -> Value {
    line(values.into_iter().map(kotlin::float_to_string), by)
}

// -------------------------------------------------------------------------------------------------------------
// edge-reveal
// -------------------------------------------------------------------------------------------------------------

/// A state as three letters: L for the rail, T for the top bars, B for the footer, a dash where one is folded.
fn revealed(r: Revealed) -> String {
    [(r.left, 'L'), (r.top, 'T'), (r.bottom, 'B')].iter().map(|(on, c)| if *on { *c } else { '-' }).collect()
}

fn revealed_of(word: &str) -> Revealed {
    let at = |i: usize, c: u8| word.as_bytes().get(i) == Some(&c);
    Revealed { left: at(0, b'L'), top: at(1, b'T'), bottom: at(2, b'B') }
}

/// `EdgeReveal.next` over many pointers and every flag at once, and `onTap` over many taps, from one state; and the
/// constants.
fn edge_reveal(input: &Value) -> Value {
    match text(input, "op") {
        "edgeConstants" => json!({
            "edge": written(edge_reveal::EDGE),
            "slack": written(edge_reveal::SLACK),
            "none": revealed(Revealed::NONE),
        }),
        "reveal" => {
            let current = revealed_of(text(input, "current"));
            let bars = floats(input, "bars");
            let bars = Bars { height: bars[0], rail_width: bars[1], top_height: bars[2], bottom_height: bars[3] };
            let strips = floats(input, "strips");
            let strips =
                Strips { top_strip: strips[0], left_strip: strips[1], top_height: strips[2], rail_width: strips[3] };
            let mut out = serde_json::Map::new();
            for immersive in [false, true] {
                for hold_top in [false, true] {
                    for suppress in [false, true] {
                        let answers = list(input, "pointers").iter().map(|pointer| {
                            let at = |i: usize| pointer.get(i).filter(|v| !v.is_null()).map(float_of);
                            revealed(edge_reveal::next(current, (at(0), at(1)), bars, immersive, hold_top, suppress))
                        });
                        out.insert(format!("next {immersive} {hold_top} {suppress}"), line(answers, " "));
                    }
                }
            }
            for immersive in [false, true] {
                let answers = list(input, "taps").iter().map(|tap| {
                    revealed(edge_reveal::on_tap(current, float_of(&tap[0]), float_of(&tap[1]), strips, immersive))
                });
                out.insert(format!("onTap {immersive}"), line(answers, " "));
            }
            Value::Object(out)
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// grid
// -------------------------------------------------------------------------------------------------------------

const DIRECTIONS: [(&str, StepDirection); 4] = [
    ("LEFT", StepDirection::Left),
    ("RIGHT", StepDirection::Right),
    ("UP", StepDirection::Up),
    ("DOWN", StepDirection::Down),
];

fn box_of(value: &Value) -> ItemBox {
    let part = |i: usize| value.get(i).unwrap_or_else(|| panic!("{value} is no box"));
    ItemBox {
        index: int_of(part(0)),
        left: float_of(part(1)),
        top: float_of(part(2)),
        right: float_of(part(3)),
        bottom: float_of(part(4)),
    }
}

/// `grid`: `GridStep.move`, `GridFitter`, `GridRegion` and `GridDropResolver`.
pub fn grid(input: &Value) -> Value {
    match text(input, "op") {
        "move" => {
            let (count, columns) = (int(input, "count"), int(input, "columns"));
            let mut out = serde_json::Map::new();
            for (name, direction) in DIRECTIONS {
                let steps = (-1..=count).map(|index| or_dash(grid_step::step(index, count, columns, direction)));
                out.insert(name.to_string(), line(steps, ","));
            }
            Value::Object(out)
        }
        "moveOne" => {
            let (index, count, columns) = (int(input, "index"), int(input, "count"), int(input, "columns"));
            let mut out = serde_json::Map::new();
            for (name, direction) in DIRECTIONS {
                out.insert(name.to_string(), int_or_null(grid_step::step(index, count, columns, direction)));
            }
            Value::Object(out)
        }
        "fit" => {
            let room = floats(input, "room");
            let columns = ints(input, "columns");
            let (count, spacing, aspect) = (int(input, "count"), float(input, "spacing"), float(input, "aspect"));
            let plain = grid_fit::fit(count, (room[0], room[1]), spacing, aspect, (columns[0], columns[1]));
            let stable = grid_fit::stable_fit(
                count,
                int(input, "baseline"),
                (room[0], room[1]),
                spacing,
                aspect,
                (columns[0], columns[1]),
            );
            json!({ "fit": [plain.columns, plain.fits], "stableFit": [stable.columns, stable.fits] })
        }
        "requiredHeight" => json!({
            "height": written(grid_fit::required_height(
                int(input, "count"),
                int(input, "columns"),
                float(input, "width"),
                float(input, "spacing"),
                float(input, "aspect"),
            )),
        }),
        "region" => {
            let (cells, columns) = (ints(input, "cells"), int(input, "columns"));
            let rings: Vec<Value> = grid_region::outline(&cells, columns)
                .iter()
                .map(|ring| {
                    let corners: Vec<Value> = ring.corners.iter().map(|p| json!([p.x, p.y])).collect();
                    json!({ "corners": corners, "signedArea2": ring.signed_area2(), "isHole": ring.is_hole() })
                })
                .collect();
            json!({ "outline": rings, "isConnected": grid_region::is_connected(&cells, columns) })
        }
        "drop" => {
            let boxes: Vec<ItemBox> = list(input, "boxes").iter().map(box_of).collect();
            let y = float(input, "y");
            let (tolerance, hysteresis) = (float(input, "tolerance"), float(input, "hysteresis"));
            let previous = field(input, "previous").as_i64().and_then(|n| i32::try_from(n).ok());
            let indices: Vec<i32> = floats(input, "xs")
                .into_iter()
                .map(|x| grid_drop_resolver::insertion_index(&boxes, (x, y), tolerance, hysteresis, previous))
                .collect();
            let size = i32::try_from(boxes.len()).expect("a few boxes");
            let anchors = indices.iter().copied().chain([-1, 0, size, size + 1]).map(|index| {
                let (by, right) = grid_drop_resolver::anchor(&boxes, y, tolerance, index);
                format!("{by}:{right}")
            });
            json!({ "insertionIndex": line(&indices, ","), "anchor": line(anchors, " ") })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// Shapes the remaining lanes share
// -------------------------------------------------------------------------------------------------------------

fn written_all(values: impl IntoIterator<Item = f32>) -> Value {
    Value::from(values.into_iter().map(written).collect::<Vec<_>>())
}

fn strings_of(value: &Value) -> Vec<Option<String>> {
    let items = value.as_array().unwrap_or_else(|| panic!("{value} is not a list"));
    items.iter().map(|item| item.as_str().map(str::to_string)).collect()
}

fn nullable_ints_of(value: &Value) -> Vec<Option<i32>> {
    let items = value.as_array().unwrap_or_else(|| panic!("{value} is not a list"));
    items.iter().map(|item| if item.is_null() { None } else { Some(int_of(item)) }).collect()
}

/// What Kotlin threw, as `ParityJson.outcome` writes it, or what it answered.
fn outcome<T>(result: Result<T, neue_core::layout::Thrown>, answer: impl FnOnce(T) -> Value) -> Value {
    match result {
        Ok(value) => json!({ "ok": answer(value) }),
        Err(thrown) => json!({ "throws": thrown.name() }),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-fit
// -------------------------------------------------------------------------------------------------------------

fn request_of(value: &Value) -> SectionFitRequest {
    let part = |i: usize| value.get(i).unwrap_or_else(|| panic!("{value} is no request"));
    SectionFitRequest {
        collapsed: part(4).as_bool().expect("collapsed"),
        chrome_height: float_of(part(5)),
        extra_width: float_of(part(6)),
        extra_height: float_of(part(7)),
        ..SectionFitRequest::new(int_of(part(0)), int_of(part(1)), int_of(part(2)), float_of(part(3)))
    }
}

fn section_json(s: &SectionFit) -> Value {
    json!([
        s.columns,
        s.rows,
        written(s.card_width),
        written(s.card_height),
        written(s.grid_height),
        written(s.pane_height)
    ])
}

fn fit_json(f: &DeckFit) -> Value {
    let sections: Vec<Value> = f.sections.iter().map(section_json).collect();
    json!({
        "contentWidth": written(f.content_width),
        "sections": sections,
        "totalHeight": written(f.total_height),
        "fits": f.fits,
    })
}

/// A deck as `deckJson` writes it: passcodes less a base on one line, and keys a letter a position (a dot for none)
/// or a list.
fn deck_of(value: &Value) -> (Vec<i32>, Vec<Option<String>>, Vec<String>) {
    let base = int(value, "base");
    let cards = text(value, "cards");
    let ids = if cards.is_empty() {
        Vec::new()
    } else {
        cards.split(',').map(|card| base + card.parse::<i32>().expect("a card")).collect()
    };
    let keys = match field(value, "keys") {
        Value::String(letters) => letters.chars().map(|c| if c == '.' { None } else { Some(c.to_string()) }).collect(),
        listed => strings_of(listed),
    };
    let order = list(value, "order").iter().map(|o| o.as_str().expect("a key").to_string()).collect();
    (ids, keys, order)
}

/// `deck-fit`: `DeckFitter`, `DeckLabels`, `DeckBox`, and `DeckZoom` and `DeckList` (each a section below).
pub fn deck_fit(input: &Value) -> Value {
    match text(input, "op") {
        "zoomConstants" | "wheel" | "approach" | "centring" => deck_zoom(input),
        "kinds" | "stacks" | "kindOf" | "split" => deck_list(input),
        "constants" => json!({
            "minWidthFraction": written(deck_fit::MIN_WIDTH_FRACTION),
            "phoneCardMinDp": written(deck_fit::PHONE_CARD_MIN_DP),
            "sectionGap": written(deck_box::SECTION_GAP),
            "bandGap": written(deck_box::BAND_GAP),
            "nameLine": written(deck_box::NAME_LINE),
            "mainColumns": deck_box::MAIN_COLUMNS,
            "otherColumns": deck_box::OTHER_COLUMNS,
            "aspect": written(deck_box::ASPECT),
        }),
        "fit" => {
            let requests: Vec<SectionFitRequest> = list(input, "requests").iter().map(request_of).collect();
            let room = floats(input, "room");
            let (aspect, gap) = (float(input, "aspect"), float(input, "paneGap"));
            json!({
                "plan": fit_json(&deck_fit::plan(&requests, room[0], room[1], aspect, gap)),
                "stack": fit_json(&deck_fit::stack(&requests, room[0], room[1], aspect, gap)),
            })
        }
        "phoneColumns" => {
            let columns: Vec<i32> = floats(input, "widths").into_iter().map(deck_fit::phone_columns).collect();
            json!({ "columns": columns })
        }
        "labels" => {
            let requests: Vec<SectionFitRequest> = list(input, "requests").iter().map(request_of).collect();
            let labelled: Vec<bool> = list(input, "labelled").iter().map(|b| b.as_bool().expect("a flag")).collect();
            let room = floats(input, "room");
            let (aspect, gutter, row) = (float(input, "aspect"), float(input, "gutter"), float(input, "row"));
            let placed = deck_labels::place((room[0], room[1]), aspect, gutter, row, &requests, &labelled);
            let stacked = deck_labels::stack((room[0], room[1]), aspect, row, &requests, &labelled);
            json!({
                "place": placed.place.name(),
                "placed": fit_json(&placed.fit),
                "stacked": { "place": stacked.place.name(), "fit": fit_json(&stacked.fit) },
            })
        }
        "boxPlain" => {
            let room = floats(input, "room");
            let cards =
                deck_box::plain(room[0], room[1], int(input, "main"), flag(input, "extra"), flag(input, "side"));
            json!({ "cards": [written(cards.main), written(cards.other)] })
        }
        "boxFitted" => {
            let room = floats(input, "room");
            let (ids, keys, order) = deck_of(field(input, "deck"));
            let cards =
                deck_box::fitted(room[0], room[1], (&ids, &keys, &order), flag(input, "extra"), flag(input, "side"));
            json!({ "cards": [written(cards.main), written(cards.other)] })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-list
// -------------------------------------------------------------------------------------------------------------

/// `DeckList.stacks`, `kindOf` and `split`, and the kinds.
fn deck_list(input: &Value) -> Value {
    match text(input, "op") {
        "kinds" => {
            let kinds: Vec<Value> = Kind::ENTRIES.iter().map(|k| json!([k.name(), k.label()])).collect();
            json!({ "kinds": kinds })
        }
        "stacks" => {
            let ids = nullable_ints_of(field(input, "ids"));
            let keys = strings_of(field(input, "keys"));
            let stacks: Vec<Value> =
                deck_list::stacks(&ids, &keys).into_iter().map(|s| json!([s.first, s.count, s.key])).collect();
            json!({ "stacks": stacks })
        }
        "kindOf" => {
            let kinds: Vec<&str> =
                list(input, "types").iter().map(|t| deck_list::kind_of(t.as_str().expect("a type")).name()).collect();
            json!({ "kinds": kinds })
        }
        "split" => json!({ "left": deck_list::split(&floats(input, "heights")) }),
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-reorder
// -------------------------------------------------------------------------------------------------------------

fn landing_json(l: &Landing) -> Value {
    let order = l.order.as_ref().map(|order| line(order, ","));
    json!([l.index, order, l.edge.map(|(by, after)| json!([by, after])), l.accepted])
}

fn boxes(input: &Value) -> Vec<ItemBox> {
    list(input, "boxes").iter().map(box_of).collect()
}

/// `deck-reorder`: a drag's session step by step, `hit`, `pastEnd`, `moveCell` and `moveSet`.
pub fn deck_reorder(input: &Value) -> Value {
    match text(input, "op") {
        "session" => {
            let groups = Some(field(input, "groups")).filter(|g| !g.is_null()).map(strings_of);
            let sets = Some(field(input, "sets"))
                .filter(|s| !s.is_null())
                .map(|s| s.as_array().expect("sets").iter().map(int_of).collect());
            let mut session = Session::new(boxes(input), int(input, "source"), ints(input, "ids"), groups, sets);
            let landings: Vec<Value> = list(input, "steps")
                .iter()
                .map(|step| {
                    if step.is_null() {
                        session.leave();
                        Value::Null
                    } else {
                        landing_json(&session.at(float_of(&step[0]), float_of(&step[1])))
                    }
                })
                .collect();
            json!({ "grouped": session.grouped(), "landings": landings })
        }
        "hit" => {
            let (boxes, inset) = (boxes(input), float(input, "inset"));
            let xs = floats(input, "xs");
            let hits: Vec<Value> = floats(input, "ys")
                .into_iter()
                .map(|y| line(xs.iter().map(|x| or_dash(deck_reorder::hit(&boxes, *x, y, inset))), ","))
                .collect();
            json!({ "hits": hits })
        }
        "pastEnd" => {
            let boxes = boxes(input);
            let past: Vec<bool> = list(input, "points")
                .iter()
                .map(|p| deck_reorder::past_end(&boxes, float_of(&p[0]), float_of(&p[1])))
                .collect();
            json!({ "past": line(past, ",") })
        }
        "moveCell" => {
            json!({ "order": deck_reorder::move_cell(&ints(input, "order"), int(input, "held"), int(input, "slot")) })
        }
        "moveSet" => {
            json!({ "sets": deck_reorder::move_set(&ints(input, "sets"), int(input, "held"), int(input, "target")) })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// deck-zoom
// -------------------------------------------------------------------------------------------------------------

/// `DeckZoom.wheel`, `approach` and `centring` over many values at once, and the constants.
fn deck_zoom(input: &Value) -> Value {
    match text(input, "op") {
        "zoomConstants" => json!({
            "min": written(deck_zoom::MIN),
            "perNotch": written(deck_zoom::PER_NOTCH),
            "maxNotches": written(deck_zoom::MAX_NOTCHES),
            "snapFull": written(deck_zoom::SNAP_FULL),
            "glideMs": written(deck_zoom::GLIDE_MS),
            "settled": written(deck_zoom::SETTLED),
        }),
        "wheel" => {
            let zoom = float(input, "zoom");
            json!({ "zooms": float_line(floats(input, "deltas").into_iter().map(|d| deck_zoom::wheel(zoom, d)), " ") })
        }
        "approach" => {
            let (shown, target) = (float(input, "shown"), float(input, "target"));
            let shares = floats(input, "dts").into_iter().map(|dt| deck_zoom::approach(shown, target, dt));
            json!({ "shares": float_line(shares, " ") })
        }
        "centring" => {
            json!({ "centrings": float_line(floats(input, "zooms").into_iter().map(deck_zoom::centring), " ") })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// group-bands and group-rows
// -------------------------------------------------------------------------------------------------------------

/// A band memory as `memoryLine` writes it: its width, then each group's block.
fn memory_line(m: &BandMemory) -> String {
    let shapes = m.shapes.iter().map(|(key, (w, h))| format!("{key}={w}x{h}"));
    format!("{}: {}", m.columns, shapes.collect::<Vec<_>>().join(" "))
}

fn memory_of(value: &Value) -> Option<BandMemory> {
    if value.is_null() {
        return None;
    }
    let shapes = list(value, "shapes")
        .iter()
        .map(|s| (s[0].as_str().expect("a key").to_string(), (int_of(&s[1]), int_of(&s[2]))))
        .collect();
    Some(BandMemory { columns: int(value, "columns"), shapes })
}

fn bands_json(layout: Option<&BandLayout>, ids: &[i32]) -> Value {
    let Some(l) = layout else { return Value::Null };
    let blocks = l.blocks.iter().map(|b| {
        let key = b.key.clone().unwrap_or_else(|| "-".to_string());
        format!("{key},{},{},{},{},{},{},{}", b.row, b.col, b.width, b.height, b.band, b.stack, b.above)
    });
    let pieces = l.pieces();
    json!({
        "columns": l.columns,
        "rows": l.rows,
        "row": line(&l.row, ","),
        "col": line(&l.col, ","),
        "block": line(&l.block, ","),
        "blocks": line(blocks, " "),
        "memory": memory_line(&l.memory()),
        "pieces": [pieces.span_x(), pieces.span_y(), pieces.row_count(), pieces.pieces()],
        "setOrder": outcome(l.set_order(ids), |order| line(order, ",")),
    })
}

/// A band layout's question, as `bandsInput` writes it.
struct Query {
    ids: Vec<i32>,
    keys: Vec<Option<String>>,
    order: Vec<String>,
    pane: (f32, f32),
    other_rows: i32,
    aspect: f32,
    memory: Option<BandMemory>,
    widths: Option<std::ops::RangeInclusive<i32>>,
    gaps: (f32, f32),
    set_order: Vec<i32>,
}

fn query_of(value: &Value) -> Query {
    let (ids, keys, order) = deck_of(field(value, "deck"));
    let pane = floats(value, "pane");
    let gaps = floats(value, "gaps");
    let widths = Some(field(value, "widths")).filter(|w| !w.is_null()).map(|w| int_of(&w[0])..=int_of(&w[1]));
    Query {
        ids,
        keys,
        order,
        pane: (pane[0], pane[1]),
        other_rows: int(value, "otherRows"),
        aspect: float(value, "aspect"),
        memory: memory_of(field(value, "memory")),
        widths,
        gaps: (gaps[0], gaps[1]),
        set_order: ints(value, "setOrder"),
    }
}

fn lay(q: &Query, solves: Option<&mut BandSolves>) -> Option<BandLayout> {
    let input = BandInput {
        other_rows: q.other_rows,
        card_aspect: q.aspect,
        memory: q.memory.as_ref(),
        widths: q.widths.clone(),
        gap_x: q.gaps.0,
        gap_y: q.gaps.1,
        set_order: &q.set_order,
        ..BandInput::new(&q.ids, &q.keys, &q.order, q.pane)
    };
    group_bands::layout(&input, solves)
}

/// `group-bands`: `GroupBands.layout`, alone and through one keeper of solutions, and the layout's memory, Fitted
/// order and pieces.
pub fn group_bands(input: &Value) -> Value {
    match text(input, "op") {
        "rows" => group_rows(input),
        "constants" => {
            let arrangements: Vec<&str> = GroupArrangement::ENTRIES.iter().map(|a| a.name()).collect();
            json!({
                "maxRows": group_bands::MAX_ROWS,
                "glance": group_bands::GLANCE,
                "ungrouped": group_bands::UNGROUPED,
                "arrangements": arrangements,
            })
        }
        "layout" => {
            let q = query_of(field(input, "query"));
            json!({ "layout": bands_json(lay(&q, None).as_ref(), &q.ids) })
        }
        "setOrder" => {
            let q = query_of(field(input, "query"));
            let l = lay(&q, None).expect("a layout");
            json!({ "setOrder": outcome(l.set_order(&ints(input, "ids")), |order| line(order, ",")) })
        }
        "kept" => {
            let mut solves = BandSolves::default();
            let layouts: Vec<Value> = list(input, "queries")
                .iter()
                .map(|value| {
                    let q = query_of(value);
                    bands_json(lay(&q, Some(&mut solves)).as_ref(), &q.ids)
                })
                .collect();
            json!({ "layouts": layouts })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `GroupRows.layout`, and what it throws.
fn group_rows(input: &Value) -> Value {
    match text(input, "op") {
        "rows" => {
            let (ids, keys, order) = deck_of(field(input, "deck"));
            let pane = floats(input, "pane");
            let set_order = ints(input, "setOrder");
            let widths = Some(field(input, "widths")).filter(|w| !w.is_null()).map(|w| int_of(&w[0])..=int_of(&w[1]));
            let row_input = RowInput {
                other_rows: int(input, "otherRows"),
                card_aspect: float(input, "aspect"),
                gap_y: float(input, "gapY"),
                set_order: &set_order,
                widths,
                ..RowInput::new(&ids, &keys, &order, (pane[0], pane[1]))
            };
            json!({ "layout": outcome(group_rows::layout(&row_input), |l| bands_json(l.as_ref(), &ids)) })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// group-pieces
// -------------------------------------------------------------------------------------------------------------

fn sides(b: [bool; 4]) -> String {
    [(b[0], 'L'), (b[1], 'T'), (b[2], 'R'), (b[3], 'B')].iter().map(|(on, c)| if *on { *c } else { '-' }).collect()
}

fn pieces_json(l: &PieceLayout, keys: &[Option<String>], grid: bool) -> Value {
    let n = i32::try_from(l.piece.len()).expect("a deck");
    let outer: Vec<String> = (0..n).map(|p| sides(l.outer_sides(p).expect("a position"))).collect();
    let mut named: Vec<&str> = Vec::new();
    for key in keys.iter().flatten() {
        if !named.contains(&key.as_str()) {
            named.push(key);
        }
    }
    named.push("nobody");
    let labels: Vec<Value> = named
        .iter()
        .map(|key| {
            let edges = [0.5, 1.0, 1.8, 2.0, 3.0, 100.0, f32::NAN].into_iter().map(|need| {
                l.label_edge(keys, key, need).map_or_else(|| "-".to_string(), |e| format!("{}:{}", e.first, e.cells))
            });
            line(edges, " ")
        })
        .collect();
    let beyond: Vec<Value> = [-1, n, n + 13].into_iter().map(|p| json!([l.col(p), l.row(p)])).collect();
    let mut out = json!({
        "columns": l.columns,
        "piece": line(&l.piece, ","),
        "shiftX": line(&l.shift_x, ","),
        "shiftY": line(&l.shift_y, ","),
        "column": line(&l.column, ","),
        "rowCount": l.row_count(),
        "spanX": l.span_x(),
        "spanY": l.span_y(),
        "pieces": l.pieces(),
        "outerSides": outer.join(" "),
        "labels": labels,
        "beyond": beyond,
    });
    if grid {
        let at: Vec<Value> =
            (-1..=l.row_count()).map(|r| line((-1..=l.columns).map(|c| or_dash(l.at(r, c))), ",")).collect();
        out["at"] = Value::from(at);
    }
    out
}

/// `group-pieces`: `GroupPieces.of` and everything a `PieceLayout` answers, and the empty layout.
pub fn group_pieces(input: &Value) -> Value {
    match text(input, "op") {
        "empty" => json!({ "layout": pieces_json(&group_pieces::empty(), &[], true) }),
        "pieces" => {
            let keys: Vec<Option<String>> =
                text(input, "keys").chars().map(|c| if c == '.' { None } else { Some(c.to_string()) }).collect();
            let columns = int(input, "columns");
            json!({
                "layout": pieces_json(&group_pieces::of(&keys, columns), &keys, flag(input, "grid")),
                "straggler": line(group_pieces::straggler_columns(&keys, columns), ","),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// pane-budget
// -------------------------------------------------------------------------------------------------------------

fn panes_text(p: &pane_budget::Panes) -> String {
    let layer = |on: bool| if on { "layer" } else { "-" };
    format!(
        "{},{},{},{},{},{},{},{},{},{}",
        p.pool,
        layer(p.pool_layer),
        p.column,
        layer(p.column_layer),
        p.holds.name(),
        p.deck,
        p.deck_height,
        p.step,
        p.pool_layer_width(),
        p.column_layer_width()
    )
}

/// `PaneBudget`'s, `FormFactor`'s and `ScreenOrientation`'s constants and values.
fn pane_constants() -> Value {
    let modules: Vec<i32> = (-2..=6).chain([i32::MAX]).map(pane_budget::modules).collect();
    let holds: Vec<&str> =
        [Holds::GroupsAndCard, Holds::Groups, Holds::Card, Holds::Ai, Holds::None].iter().map(|h| h.name()).collect();
    let forms: Vec<Value> = FormFactor::ENTRIES.iter().map(|f| json!([f.name(), f.is_phone()])).collect();
    let orientations: Vec<Value> =
        ScreenOrientation::ENTRIES.iter().map(|o| json!([o.name(), o.key(), o.label(), o.next().name()])).collect();
    json!({
        "ints": [
            pane_budget::MARGIN, pane_budget::PANE_GAP, pane_budget::POOL, pane_budget::POOL_NARROW,
            pane_budget::COLUMN, pane_budget::AI, pane_budget::AI_NARROW, pane_budget::GROUPS_ALONE,
            pane_budget::DECK_FLOOR, pane_budget::ROW, pane_budget::TOUCH_ROW, pane_budget::FOOT,
            pane_budget::PHONE_MARGIN, pane_budget::PHONE_BAR, pane_budget::PHONE_TABS,
        ],
        "floats": written_all([
            pane_budget::TOUCH_RAIL, pane_budget::RULE, pane_budget::PHONE_POOL_SHARE,
            pane_budget::PHONE_POOL_MIN, pane_budget::PHONE_DECK_MIN, form_factor::PHONE_BELOW,
        ]),
        "modules": modules,
        "holds": holds,
        "forms": forms,
        "orientations": orientations,
    })
}

/// `panes`: `EdgeReveal` (its section above), `PaneBudget.solve`, `phone`, `tall` and the constants, `FormFactor` and
/// `ScreenOrientation`.
pub fn panes(input: &Value) -> Value {
    match text(input, "op") {
        "fold" => folds(input),
        "edgeConstants" | "reveal" => edge_reveal(input),
        "paneConstants" => pane_constants(),
        "solve" => {
            let widths = ints(input, "widths");
            let mut out = serde_json::Map::new();
            for touch in [false, true] {
                for groups_on in [false, true] {
                    let choices = Choices {
                        touch,
                        groups_on,
                        ai_docked: flag(input, "aiDocked"),
                        pool_hidden: flag(input, "poolHidden"),
                        column_hidden: flag(input, "columnHidden"),
                    };
                    let panes = widths.iter().map(|w| panes_text(&pane_budget::solve(*w, 1000, choices)));
                    out.insert(format!("{touch} {groups_on}"), line(panes, " "));
                }
            }
            Value::Object(out)
        }
        "heights" => {
            let choices = Choices {
                touch: flag(input, "touch"),
                groups_on: true,
                ai_docked: false,
                pool_hidden: false,
                column_hidden: false,
            };
            let panes = ints(input, "heights").into_iter().map(|h| panes_text(&pane_budget::solve(1400, h, choices)));
            json!({ "panes": line(panes, " ") })
        }
        "phone" => {
            let (rail_out, pool_visible) = (flag(input, "railOut"), flag(input, "poolVisible"));
            let panes = floats(input, "windows").into_iter().map(|w| {
                let p = pane_budget::phone(w, rail_out, pool_visible);
                float_line([p.rail, p.pool, p.deck], ",").as_str().unwrap_or_default().to_string()
            });
            json!({ "panes": line(panes, " ") })
        }
        "tall" => {
            let panes: Vec<Value> = list(input, "sizes")
                .iter()
                .map(|s| {
                    let p = pane_budget::tall(int_of(&s[0]), int_of(&s[1]));
                    json!([p.deck, p.deck_height])
                })
                .collect();
            json!({ "panes": panes })
        }
        "forms" => {
            let sizes: Vec<(f32, f32)> =
                list(input, "sizes").iter().map(|s| (float_of(&s[0]), float_of(&s[1]))).collect();
            let of = |touch: bool| sizes.iter().map(|(w, h)| FormFactor::of(*w, *h, touch).name()).collect::<Vec<_>>();
            let smallest: Vec<&str> =
                sizes.iter().map(|(w, _)| FormFactor::of_smallest_width(*w, true).name()).collect();
            json!({ "touch": of(true), "mouse": of(false), "smallest": smallest })
        }
        "orientations" => {
            let stored = strings_of(field(input, "stored"));
            let parse: Vec<Option<&str>> =
                stored.iter().map(|s| ScreenOrientation::parse(s.as_deref()).map(ScreenOrientation::name)).collect();
            let mut out = serde_json::Map::new();
            out.insert("parse".to_string(), json!(parse));
            for form in FormFactor::ENTRIES {
                let resolve = |force: bool| {
                    stored
                        .iter()
                        .map(|s| ScreenOrientation::resolve(s.as_deref(), *form, force).name())
                        .collect::<Vec<_>>()
                };
                out.insert(format!("default {}", form.name()), json!(ScreenOrientation::default_for(*form).name()));
                out.insert(format!("resolve {}", form.name()), json!(resolve(false)));
                out.insert(format!("forced {}", form.name()), json!(resolve(true)));
                out.insert(format!("unforced {}", form.name()), json!(resolve(false)));
            }
            Value::Object(out)
        }
        other => panic!("no op {other:?}"),
    }
}

/// `ToolFold`: what of a bar stands at each width, and what is in More.
fn folds(input: &Value) -> Value {
    let tool = |tool: &Value| Tool {
        width: tool[0].as_str().and_then(|w| w.parse().ok()).expect("a width"),
        rank: tool[1].as_i64().and_then(|rank| i32::try_from(rank).ok()).expect("a rank"),
    };
    let tools: Vec<Tool> = field(input, "tools").as_array().expect("the tools").iter().map(tool).collect();
    let (gap, more) = (float(input, "gap"), float(input, "more"));
    let places = |places: &[usize]| places.iter().map(usize::to_string).collect::<String>();
    let fits = floats(input, "widths").into_iter().map(|width| {
        let fit = tool_fold::fit(&tools, width, gap, more);
        format!("{}/{}/{}", places(&fit.shown), places(&fit.folded), fit.overflows())
    });
    json!({ "fits": line(fits, " ") })
}
