//! R7.11's lanes, a card's foil and the builder at rest, in the shapes `ParityZen.kt` wrote Kotlin's answers: `name-ink`,
//! `showcase`, `zen`, `zen-cards` and `zen-labels`.
//!
//! A float goes in and comes out as `Float.toString()`'s text; one that passed through `sin` as its hundred-thousandths.

use neue_core::kotlin;
use neue_core::layout::art_frame::ArtFrame;
use neue_core::layout::showcase::{self, Placement};
use neue_core::layout::{group_pieces, name_ink};
use neue_core::model::hsb;
use neue_core::motion::lean_pose::LeanPose;
use neue_core::motion::zen::{self, Homes, Snap, SnapAll, ZenArrangement, ZenHome, ZenMembership, ZenShadow, ZenStage};
use neue_core::motion::zen_labels;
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

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not a flag: {input}"))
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

fn size_of(value: &Value) -> usize {
    value.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or_else(|| panic!("{value} is not a size"))
}

fn all(value: &Value) -> Vec<f32> {
    value.as_array().unwrap_or_else(|| panic!("{value} is not a list")).iter().map(float_of).collect()
}

fn pair(value: &Value) -> (f32, f32) {
    let both = all(value);
    (both[0], both[1])
}

fn ints(value: &Value) -> Vec<i32> {
    value.as_array().unwrap_or_else(|| panic!("{value} is not a list")).iter().map(int_of).collect()
}

fn written(x: f32) -> String {
    kotlin::float_to_string(x)
}

fn line(xs: impl IntoIterator<Item = f32>) -> String {
    xs.into_iter().map(written).collect::<Vec<_>>().join(",")
}

fn joined<T: ToString>(xs: impl IntoIterator<Item = T>, by: &str) -> String {
    xs.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(by)
}

fn unknown(op: &str) -> ! {
    panic!("the lane has no {op:?}")
}

// ---- name-ink -----------------------------------------------------------------------------------------------------

/// `name-ink`: where a render's name is printed and which of its pixels are letters.
pub fn name_ink(input: &Value) -> Value {
    match text(input, "op") {
        "bar" => json!({ "bar": line([name_ink::LEFT, name_ink::RIGHT, name_ink::TOP, name_ink::BOTTOM]) }),
        "light" => {
            let light = list(input, "frames").iter().map(|f| name_ink::light_text(f.as_str().unwrap_or_default()));
            json!({ "light": light.collect::<Vec<_>>() })
        }
        "mask" => {
            let (width, height) = (size_of(field(input, "width")), size_of(field(input, "height")));
            let digits = text(input, "pixels");
            let pixels: Vec<u32> = (0..digits.len() / 8)
                .map(|i| u32::from_str_radix(&digits[i * 8..i * 8 + 8], 16).expect("a pixel in hex"))
                .collect();
            let Some(mask) = name_ink::mask(&pixels, width, height, flag(input, "light")) else {
                return json!({ "throws": "IllegalArgumentException" });
            };
            let eroded = list(input, "radii")
                .iter()
                .map(|r| line(name_ink::erode(&mask, width, height, size_of(r))))
                .collect::<Vec<_>>();
            json!({ "mask": line(mask), "eroded": eroded })
        }
        op => unknown(op),
    }
}

// ---- showcase -----------------------------------------------------------------------------------------------------

fn placed(p: &Placement) -> String {
    line([p.width, p.height, p.left, p.top])
}

/// `showcase`: where a card shown full screen is drawn, whole or its art alone.
pub fn showcase(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({ "shares": line([showcase::CARD_FILL, showcase::PARALLAX]) }),
        "card" => {
            let (w, h) = pair(field(input, "screen"));
            let placed = all(field(input, "aspects")).into_iter().map(|a| placed(&showcase::card(w, h, a)));
            json!({ "placed": placed.collect::<Vec<_>>() })
        }
        "art" => {
            let frame = ArtFrame::of(text(input, "frame")).expect("a frame");
            let (screen, aspect) = (pair(field(input, "screen")), float_of(field(input, "aspect")));
            let placed =
                list(input, "tilts").iter().map(|tilt| placed(&showcase::art(&frame, screen, aspect, pair(tilt))));
            json!({ "placed": placed.collect::<Vec<_>>() })
        }
        "thin" => {
            let edges = all(field(input, "edges"));
            let frame = ArtFrame {
                left: edges[0],
                top: edges[1],
                right: edges[2],
                bottom: edges[3],
                bevel: 0.0,
                interrupted: false,
            };
            json!({ "placed": placed(&showcase::art(&frame, (800.0, 600.0), 0.7, (0.5, 0.5))) })
        }
        op => unknown(op),
    }
}

// ---- zen ----------------------------------------------------------------------------------------------------------

/// A float that a sine is in, in hundred-thousandths.
fn near(x: f32) -> i64 {
    kotlin::round_to_long(f64::from(x) * 100_000.0)
}

fn pose(p: &LeanPose) -> String {
    joined([p.rotation_x, p.rotation_y, p.lift, p.dx, p.dy, p.spin].map(near), ",")
}

fn stage_words(s: &ZenStage) -> String {
    line([s.scale, s.dx, s.dy])
}

fn stages(input: &Value) -> Value {
    let d = all(field(input, "deck"));
    let of = |fill| ZenStage::of([d[0], d[1], d[2], d[3]], (d[4], d[5]), fill);
    let whole = of((zen::FILL_WIDTH, zen::FILL_HEIGHT));
    let mut points = Vec::new();
    for amount in [0.0, 0.25, 1.0] {
        for point in list(input, "points") {
            let (x, y) = whole.apply(pair(point), (550.0, 400.0), amount);
            points.push(line([x, y]));
        }
    }
    json!({ "stages": [stage_words(&whole), stage_words(&of((0.9, 0.5)))], "points": points })
}

fn floating(input: &Value) -> Value {
    let seconds = float_of(field(input, "seconds"));
    let cards = ints(field(input, "cards"));
    let each = |of: &dyn Fn(i32) -> LeanPose| cards.iter().map(|c| pose(&of(*c))).collect::<Vec<_>>();
    json!({
        "alone": each(&|c| zen::pose(c, seconds)),
        "groups": each(&|c| zen::group(c, seconds)),
        "scales": each(&|c| zen::scales(c % 10, c / 10, seconds)),
        "inBlock": each(&|c| zen::in_block(ZenMembership { group: c % 7, col: c % 10, row: c % 4 }, seconds)),
    })
}

fn pressed(input: &Value) -> Value {
    let was = ints(field(input, "selection"));
    let block = ints(field(input, "block"));
    let (key, shift) = (int_of(field(input, "key")), flag(input, "shift"));
    json!({
        "click": zen::click(&was, key, shift),
        "doubleClick": zen::double_click(&was, &block, shift),
        "carried": zen::carried(&was, key, shift),
        "while": zen::selection_while_carrying(&was, key, shift),
        "table": zen::table_click(&was, shift),
        "toggle": zen::toggle(&was, key),
        "combine": zen::combine(&was, &block, shift),
    })
}

/// `zen`: when each phase comes, how the deck is brought to the middle, how a card floats and the shadow it casts, the
/// corner, and what a press picks out.
pub fn zen(input: &Value) -> Value {
    match text(input, "op") {
        "idle" => {
            let phases = list(input, "ms").iter().map(|ms| {
                let ms = ms.as_str().and_then(kotlin::to_long_or_null).expect("a Long");
                format!(
                    "{},{}",
                    zen::phase(ms).name(),
                    zen::until_next(ms).map_or_else(|| "-".to_string(), |n| n.to_string())
                )
            });
            json!({ "marks": joined([zen::QUIET_MS, zen::DEEP_MS], ","), "phases": phases.collect::<Vec<_>>() })
        }
        "stage" => stages(input),
        "measures" => {
            let before = line([zen::DRIFT, zen::SPIN, zen::LEAN, zen::SCALE_LEAN]);
            let turns = [zen::SCALE_PERIOD, zen::SCALE_STEP].map(kotlin::double_to_string).join(",");
            let after = line([zen::BOX_SLOP, zen::RADIUS, zen::REST_LIFT, zen::CORNER_WIDTH, zen::CORNER_HEIGHT]);
            let keys = [zen::key(0, 0), zen::key(0, 999), zen::key(2, 14)];
            json!({
                "measures": format!("{before},{turns},{after}"),
                "none": stage_words(&ZenStage::NONE),
                "keys": joined(keys, ","),
            })
        }
        "float" => floating(input),
        "shadow" => {
            let shadows = all(field(input, "lifts")).into_iter().map(|lift| {
                let s = ZenShadow::of(lift);
                line([s.dx, s.dy, s.blur, s.alpha])
            });
            json!({ "shadows": shadows.collect::<Vec<_>>() })
        }
        "corner" => {
            let (window, row) = (pair(field(input, "window")), float_of(field(input, "row")));
            let within = list(input, "at").iter().map(|at| zen::corner_reaches(pair(at), window, row));
            json!({ "in": within.collect::<Vec<_>>() })
        }
        "press" => pressed(input),
        op => unknown(op),
    }
}

// ---- zen-cards ----------------------------------------------------------------------------------------------------

fn cell(m: ZenMembership) -> String {
    format!("{}:{}:{}", m.group, m.col, m.row)
}

fn cells(ms: &[(i32, ZenMembership)]) -> String {
    joined(ms.iter().map(|(k, m)| format!("{k}={}", cell(*m))), " ")
}

fn one_said(r: &Snap) -> String {
    match r {
        Snap::Home => "home".to_string(),
        Snap::Free => "free".to_string(),
        Snap::Beside { target, dx, dy, membership } => {
            format!("beside {target} {} {} {}", written(*dx), written(*dy), cell(*membership))
        }
    }
}

fn all_said(r: &SnapAll) -> String {
    match r {
        SnapAll::Home => "home".to_string(),
        SnapAll::Free(ms) => format!("free {}", cells(ms)),
        SnapAll::Beside { target, dx, dy, memberships } => {
            format!("beside {target} {} {} {}", written(*dx), written(*dy), cells(memberships))
        }
    }
}

fn homes_of(input: &Value) -> Homes {
    Homes::new(list(input, "homes").iter().map(|h| {
        let (at, block) = (all(field(h, "at")), ints(field(h, "block")));
        let membership = ZenMembership { group: block[0], col: block[1], row: block[2] };
        (int_of(field(h, "key")), ZenHome { x: at[0], y: at[1], width: at[2], height: at[3], membership })
    }))
}

fn done(a: &mut ZenArrangement, hand: &Value, homes: &Homes) -> String {
    if let Some(keys) = hand.get("move") {
        let (keys, (dx, dy)) = (ints(keys), pair(field(hand, "by")));
        if let [key] = keys[..] { a.shift(key, dx, dy) } else { a.shift_all(&keys, dx, dy) }
    } else if let Some(keys) = hand.get("drop") {
        return all_said(&a.drop_all(&ints(keys), int_of(field(hand, "anchor")), homes));
    } else if let Some(key) = hand.get("one") {
        return one_said(&a.drop(int_of(key), homes));
    } else {
        a.reset();
    }
    String::new()
}

/// `zen-cards`: cards picked up, put down, snapped, picked out and put back, one thing after another, and how the table
/// stands after each.
pub fn zen_cards(input: &Value) -> Value {
    let homes = homes_of(input);
    let still = text(input, "stage") == stage_words(&ZenStage::NONE);
    let brought = ZenStage::of([40.0, 30.0, 900.0, 980.0], (1920.0, 1080.0), (zen::FILL_WIDTH, zen::FILL_HEIGHT));
    let stage = if still { ZenStage::NONE } else { brought };
    assert_eq!(stage_words(&stage), text(input, "stage"), "the stage the case was made on");
    let about = (490.0, 520.0);
    let mut a = ZenArrangement::default();
    let mut told = Vec::new();
    for hand in list(input, "hands") {
        let said = done(&mut a, hand, &homes);
        let stands = |k: i32, h: &ZenHome| a.membership_of(k, h.membership);
        let touched: Vec<(i32, &ZenHome)> = homes
            .iter()
            .filter(|(k, h)| a.is_moved(*k) || a.layer_of(*k) != 0 || stands(*k, h) != h.membership)
            .collect();
        let cards = touched.iter().map(|(k, h)| {
            let (x, y) = a.offset_of(*k);
            let moved = if a.is_moved(*k) { "" } else { "-" };
            format!("{k}@{},{}^{}{moved}{}", written(x), written(y), a.layer_of(*k), cell(stands(*k, h)))
        });
        let at = list(input, "probes").iter().map(|p| {
            zen::card_at(pair(p), &homes, &a, &stage, about).map_or_else(|| "-".to_string(), |k| k.to_string())
        });
        let within = list(input, "boxes").iter().map(|b| {
            let b = all(b);
            joined(zen::within((b[0], b[1]), (b[2], b[3]), &homes, &a, &stage, about), ",")
        });
        let blocks = homes.iter().map(|(k, _)| k);
        let blocks = blocks.enumerate().filter(|(i, _)| [0, 4].contains(i)).map(|(_, k)| k).chain([777]);
        let rects = touched.iter().take(2).map(|(k, _)| *k).chain([777]);
        told.push(json!({
            "said": said,
            "version": a.version(),
            "empty": a.is_empty(),
            "cards": joined(cards, " "),
            "at": joined(at, ","),
            "within": within.collect::<Vec<_>>(),
            "blocks": blocks.map(|k| joined(a.block_of(k, &homes), ",")).collect::<Vec<_>>(),
            "rect": joined(rects.map(|k| zen::rect_of(k, &homes, &a, &stage, about).map_or_else(|| "-".to_string(), line)), " "),
        }));
    }
    json!({ "told": told })
}

// ---- zen-labels ---------------------------------------------------------------------------------------------------

/// `zen-labels`: where a group's name stands over the pieces zen opens, and how tall.
pub fn zen_labels(input: &Value) -> Value {
    match text(input, "op") {
        "edge" => {
            let deck = text(input, "deck").chars();
            let keys: Vec<Option<String>> = deck.map(|c| (c != '.').then(|| c.to_string())).collect();
            let layout = group_pieces::of(&keys, int_of(field(input, "columns")));
            let needs = all(field(input, "needs"));
            let mut edges = Vec::new();
            for gone in list(input, "gone") {
                let gone: Vec<usize> = gone.as_array().into_iter().flatten().map(size_of).collect();
                for key in ["a", "b", "c"] {
                    for need in &needs {
                        let edge = zen_labels::edge(&layout, &keys, key, *need, |p| gone.contains(&p));
                        edges.push(edge.map_or_else(|| "-".to_string(), |e| format!("{}:{}", e.first, e.cells)));
                    }
                }
            }
            json!({ "edges": edges })
        }
        "tab" => {
            let (row, first) = (int_of(field(input, "row")), flag(input, "first"));
            let tabs = list(input, "sizes").iter().map(|s| {
                let s = all(s);
                zen_labels::tab(row, first, s[0], s[1], s[2], s[3])
            });
            json!({ "tabs": line(tabs) })
        }
        op => unknown(op),
    }
}

// ---- hsb ----------------------------------------------------------------------------------------------------------

/// `hsb`: a colour as its hue, how full it is and how bright, and back.
pub fn hsb(input: &Value) -> Value {
    match text(input, "op") {
        "from" => {
            let rgb: Vec<i32> = list(input, "rgb").iter().map(int_of).collect();
            json!({ "hsb": rgb.chunks(3).map(|c| line(hsb::from_rgb(c[0], c[1], c[2]))).collect::<Vec<_>>() })
        }
        "of" => {
            let hue = all(&json!([field(input, "hue")]))[0];
            let argb =
                list(input, "argb").iter().map(|v| u32::try_from(v.as_i64().expect("a colour")).expect("32 bits"));
            json!({ "hsb": argb.map(|argb| line(hsb::of(argb, hue))).collect::<Vec<_>>() })
        }
        "to" => {
            let hue = all(&json!([field(input, "hue")]))[0];
            let of = all(field(input, "of"));
            let packed = of.chunks(2).map(|c| {
                let [r, g, b] = hsb::to_rgb(hue, c[0], c[1]).map(i32::from);
                (r << 16) | (g << 8) | b
            });
            json!({ "rgb": packed.collect::<Vec<_>>() })
        }
        op => unknown(op),
    }
}
