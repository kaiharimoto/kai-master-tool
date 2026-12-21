//! R5.3's lanes, a phone, in the shapes `ParityPhone.kt` wrote Kotlin's answers: `pool-dock`, `phone-deck`, `device-tilt`,
//! `lean-pose` and `art-frame`.
//!
//! A float goes in and comes out as `Float.toString()`'s text, as `layout.rs` reads and writes them.

use neue_core::kotlin;
use neue_core::layout::art_frame::{self, ArtFrame};
use neue_core::layout::deck_fit::{DeckFit, SectionFit};
use neue_core::layout::phone_deck::{self, PhoneCardSize};
use neue_core::layout::pool_dock::{self, DockMetrics, PoolStop};
use neue_core::motion::device_tilt::{self, Tilt, TiltFilter};
use neue_core::motion::lean_pose::{self, LeanPose};
use serde_json::{Value, json};

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn list<'a>(input: &'a Value, key: &str) -> &'a [Value] {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

fn number(written: &str) -> f32 {
    kotlin::to_float_or_null(written).unwrap_or_else(|| panic!("{written:?} is not a float"))
}

fn float_of(value: &Value) -> f32 {
    number(value.as_str().unwrap_or_else(|| panic!("{value} is not a float's text")))
}

fn int_of(value: &Value) -> i32 {
    value.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or_else(|| panic!("{value} is not an Int"))
}

fn floats(input: &Value, key: &str) -> Vec<f32> {
    list(input, key).iter().map(float_of).collect()
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(int_of).collect()
}

fn written(x: f32) -> String {
    kotlin::float_to_string(x)
}

fn line<T: ToString>(xs: impl IntoIterator<Item = T>, by: &str) -> String {
    xs.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(by)
}

// ---- pool-dock ----------------------------------------------------------------------------------------------------

/// `pool-dock`: the dock's three stops for a window, the stop a drag settles on, and what typing does to it.
pub fn pool_dock(input: &Value) -> Value {
    if text(input, "op") == "constants" {
        let plain = DockMetrics::new(1.0, 2.0, 3.0);
        return json!({
            "stops": line(PoolStop::ENTRIES.map(PoolStop::name), ","),
            "half": written(pool_dock::HALF_FRACTION),
            "whileTyping": pool_dock::while_typing().name(),
            "afterTyping": line(PoolStop::ENTRIES.map(|s| pool_dock::after_typing(s).name()), ","),
            "defaults": line([plain.deck.map_or("-".to_string(), written), written(plain.half_results)], ","),
        });
    }
    let m = field(input, "metrics");
    let at = |key: &str| float_of(field(m, key));
    let deck = field(m, "deck");
    let metrics = DockMetrics {
        window_height: at("window"),
        chrome: at("chrome"),
        min_deck: at("minDeck"),
        deck: (!deck.is_null()).then(|| float_of(deck)),
        half_results: at("halfResults"),
    };
    json!({
        "height": line(PoolStop::ENTRIES.map(|s| written(pool_dock::height(s, &metrics))), ","),
        "deckHeight": line(PoolStop::ENTRIES.map(|s| written(pool_dock::deck_height(s, &metrics))), ","),
        "nearest": line(floats(input, "heights").iter().map(|h| pool_dock::nearest(*h, &metrics).name()), ","),
    })
}

// ---- phone-deck ---------------------------------------------------------------------------------------------------

fn size(input: &Value) -> PhoneCardSize {
    let name = text(input, "size");
    PhoneCardSize::ENTRIES
        .into_iter()
        .find(|s| s.name() == name)
        .unwrap_or_else(|| panic!("no card size is named {name:?}"))
}

fn fit(value: &Value) -> DeckFit {
    let sections = list(value, "sections")
        .iter()
        .map(|s| {
            let s = s.as_array().unwrap_or_else(|| panic!("not a section: {s}"));
            SectionFit {
                columns: int_of(&s[0]),
                rows: int_of(&s[1]),
                card_width: 0.0,
                card_height: float_of(&s[2]),
                grid_height: 0.0,
                pane_height: float_of(&s[3]),
            }
        })
        .collect();
    DeckFit { content_width: 0.0, sections, total_height: 0.0, fits: true }
}

/// `phone-deck`: a phone's card sizes, the room between its deck's pieces, its place kept, and its dock's furniture.
pub fn phone_deck(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "ints": [phone_deck::MARGIN_DP, phone_deck::ROW_DP, phone_deck::BASELINE],
            "sizes": line(PhoneCardSize::ENTRIES.map(PhoneCardSize::name), ","),
            "labels": line(PhoneCardSize::ENTRIES.map(PhoneCardSize::label), ","),
        }),
        "columns" => {
            let size = size(input);
            json!({ "columns": line(floats(input, "widths").iter().map(|w| size.columns(*w)), ",") })
        }
        "poolColumns" => {
            let (size, requested) = (size(input), ints(input, "requested"));
            let across = |w: &f32| line(requested.iter().map(|r| size.pool_columns(*w, *r)), ",");
            json!({ "columns": line(floats(input, "widths").iter().map(across), " ") })
        }
        "pinch" => {
            let size = size(input);
            json!({ "sizes": line(floats(input, "ratios").iter().map(|r| size.pinch(*r).name()), ",") })
        }
        "gapRoom" => {
            let room = |r: &Value| {
                let r = r.as_array().unwrap_or_else(|| panic!("not a room: {r}"));
                written(phone_deck::gap_room(float_of(&r[0]), int_of(&r[1]), float_of(&r[2])))
            };
            json!({ "room": line(list(input, "rooms").iter().map(room), ",") })
        }
        "reflow" => {
            let (before, after) = (fit(field(input, "before")), fit(field(input, "after")));
            // Every section's top, and past the last.
            let past = usize::try_from(int_of(field(input, "past"))).unwrap_or_default();
            let sections = (0..=past).map(|i| phone_deck::section_top(&before, i));
            json!({
                "sections": line(sections, ","),
                "tops": line(ints(input, "tops").iter().map(|t| phone_deck::reflow(&before, &after, *t)), ","),
            })
        }
        "dockOf" => {
            let overview = field(input, "overview").as_bool().unwrap_or_else(|| panic!("no overview: {input}"));
            let cards = floats(input, "cards");
            let mut out = Vec::new();
            for window in list(input, "windows") {
                let window = window.as_array().unwrap_or_else(|| panic!("not a window: {window}"));
                for card in &cards {
                    let m = phone_deck::dock(float_of(&window[0]), float_of(&window[1]), *card, overview);
                    out.push(line(
                        [
                            written(m.window_height),
                            written(m.chrome),
                            written(m.min_deck),
                            m.deck.map_or("-".to_string(), written),
                            written(m.half_results),
                        ],
                        ",",
                    ));
                }
            }
            json!({ "metrics": out.join(" ") })
        }
        other => panic!("phone-deck has no op {other}"),
    }
}

// ---- device-tilt --------------------------------------------------------------------------------------------------

/// `device-tilt`: gravity's readings, one after another through one filter, and the tilt after each.
pub fn device_tilt(input: &Value) -> Value {
    if text(input, "op") == "constants" {
        let (max, rest, smooth) = device_tilt::DEFAULTS;
        return json!({
            "defaults": line([max, rest, smooth].map(written), ","),
            "level": line([Tilt::LEVEL.x, Tilt::LEVEL.y].map(written), ","),
        });
    }
    let mut filter = match field(input, "filter") {
        Value::Null => TiltFilter::default(),
        given => {
            let given: Vec<f32> = given.as_array().map(|g| g.iter().map(float_of).collect()).unwrap_or_default();
            TiltFilter::new(given[0], given[1], given[2])
        }
    };
    let answers = list(input, "readings").iter().map(|reading| {
        let reading = reading.as_str().unwrap_or_else(|| panic!("not a reading: {reading}"));
        if reading == "reset" {
            filter.reset();
            return "-".to_string();
        }
        let r: Vec<&str> = reading.split(',').collect();
        let turns = r[3].parse::<i32>().unwrap_or_else(|_| panic!("no turns in {reading}"));
        let tilt = filter.feed(number(r[0]), number(r[1]), number(r[2]), turns, number(r[4]));
        format!("{}:{}", written(tilt.x), written(tilt.y))
    });
    json!({ "tilts": line(answers.collect::<Vec<_>>(), " ") })
}

// ---- lean-pose ----------------------------------------------------------------------------------------------------

fn pose_of(written: &str) -> LeanPose {
    let p: Vec<f32> = written.split(',').map(number).collect();
    LeanPose { rotation_x: p[0], rotation_y: p[1], lift: p[2], dx: p[3], dy: p[4], spin: p[5] }
}

fn pose(p: &LeanPose) -> String {
    line([p.rotation_x, p.rotation_y, p.lift, p.dx, p.dy, p.spin].map(written), ",")
}

/// `lean-pose`: two poses added, one scaled, and the light a lean catches.
pub fn lean_pose(input: &Value) -> Value {
    if text(input, "op") == "constants" {
        return json!({ "maxDegrees": written(lean_pose::MAX_DEGREES), "rest": pose(&LeanPose::REST) });
    }
    let (one, other) = (pose_of(text(input, "pose")), pose_of(text(input, "other")));
    let light = |m: &f32| {
        let (x, y) = one.light(*m);
        format!("{}:{}", written(x), written(y))
    };
    json!({
        "plus": pose(&one.plus(&other)),
        "times": line(floats(input, "amounts").iter().map(|a| pose(&one.times(*a))), " "),
        "light": line(floats(input, "most").iter().map(light), " "),
    })
}

// ---- art-frame ----------------------------------------------------------------------------------------------------

fn frame(f: &ArtFrame) -> String {
    let edges = [f.left, f.top, f.right, f.bottom, f.bevel].map(written).join(",");
    format!("{edges},{},{},{}", f.interrupted, written(f.width()), written(f.height()))
}

/// `art-frame`: where the frame round a card's artwork is printed, by its frame type.
pub fn art_frame(input: &Value) -> Value {
    if text(input, "op") == "constants" {
        return json!({
            "sockets": line([art_frame::LINK_CORNER, art_frame::LINK_EDGE_HALF].map(written), ","),
            "standard": frame(&art_frame::STANDARD),
            "pendulum": frame(&art_frame::PENDULUM),
            "link": frame(&art_frame::LINK),
        });
    }
    json!({ "frame": ArtFrame::of(text(input, "type")).map(|f| frame(&f)) })
}
