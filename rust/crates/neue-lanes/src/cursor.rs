//! The cursor's and the hand's lanes, in the shape `ParityCursor.kt` wrote Kotlin's answers: `triangle-cursor`,
//! `tap-burst`, `carry-offset`, `back-chain`, `two-finger`, `touch-metrics`, `keyboard-let-go`, `desk-words` and
//! `desk-menu-bar`.
//!
//! A float given is its bits in hexadecimal; a float answered is Kotlin's `Float.toString`, or its bits inside a
//! SHA-256. A sweep's input is the few values each way, and its answer the SHA-256 of a line a question.

use neue_core::input::back_chain::{self, BackFlags, Unwind};
use neue_core::input::carry_offset;
use neue_core::input::cursor_target::{CursorBox, CursorBusy, CursorCaption, CursorMode, CursorTarget};
use neue_core::input::desk_menu_bar::{self, ActionEcho, DeskMenuItem};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_touch::TouchGesture;
use neue_core::input::desk_words;
use neue_core::input::keyboard_let_go::{KeyboardLetGo, KeyboardState};
use neue_core::input::tap_burst::{self, TapBurst, TapKind};
use neue_core::input::touch_metrics;
use neue_core::input::triangle_cursor::{self, CannotRoundNaN, Pointer};
use neue_core::input::two_finger::{self, TwoFingerKind};
use neue_core::kotlin::float_to_string;
use neue_parity::sha256_hex;
use serde_json::{Map, Value, json};

use crate::input::{chord_json, count, counts, field, flag, float, from_bits, name_or_null, named, text};

/// A float as `Float.toString`.
fn shown(value: f32) -> Value {
    Value::from(float_to_string(value))
}

fn floats(values: &[f32]) -> Value {
    Value::Array(values.iter().map(|v| shown(*v)).collect())
}

/// A float's bits, as the exporter writes them into a SHA-256's lines.
fn hex(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

/// A float given as its bits.
fn bits_of(v: &Value) -> f32 {
    f32::from_bits(u32::from_str_radix(v.as_str().expect("bits are text"), 16).expect("hex"))
}

/// A list of floats given as their bits.
fn bits_list(v: &Value) -> Vec<f32> {
    v.as_array().expect("a list").iter().map(bits_of).collect()
}

fn list<'a>(input: &'a Value, key: &str) -> &'a Vec<Value> {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
}

fn optional_text(v: &Value) -> Option<String> {
    v.as_str().map(ToString::to_string)
}

fn optional_long(v: &Value) -> Option<i64> {
    if v.is_null() { None } else { Some(v.as_i64().expect("a Long")) }
}

/// What Kotlin answered, or the exception it threw.
fn outcome(result: Result<Value, CannotRoundNaN>) -> Value {
    match result {
        Ok(value) => json!({ "ok": value }),
        Err(CannotRoundNaN) => json!({ "throws": "IllegalArgumentException" }),
    }
}

// -------------------------------------------------------------------------------------------------------------
// triangle-cursor
// -------------------------------------------------------------------------------------------------------------

fn box_of(v: &Value) -> CursorBox {
    let b = bits_list(v);
    CursorBox { x: b[0], y: b[1], w: b[2], h: b[3] }
}

/// A target as the exporter writes it: mode and bounds, then only what differs from `CursorTarget`'s defaults.
fn target_of(v: &Value) -> Option<CursorTarget> {
    if v.is_null() {
        return None;
    }
    let mode = named(CursorMode::ENTRIES, CursorMode::name, text(v, "mode"));
    let mut t = CursorTarget::new(mode, box_of(field(v, "bounds")));
    let object = v.as_object().expect("a target is an object");
    for (key, value) in object {
        match key.as_str() {
            "mode" | "bounds" => {}
            "caption" => t.caption = optional_text(value),
            "label" => t.label = optional_text(value),
            "reason" => t.reason = optional_text(value),
            "value" => t.value = optional_text(value),
            "fontSize" => t.font_size = bits_of(value),
            "showsWords" => t.shows_words = value.as_bool().expect("a flag"),
            "singleLine" => t.single_line = value.as_bool().expect("a flag"),
            "focused" => t.focused = value.as_bool().expect("a flag"),
            "readOnly" => t.read_only = value.as_bool().expect("a flag"),
            "slider" => t.slider = value.as_bool().expect("a flag"),
            "emphasis" => t.emphasis = value.as_bool().expect("a flag"),
            other => panic!("a target has no {other}"),
        }
    }
    Some(t)
}

fn targets_of(input: &Value) -> Vec<Option<CursorTarget>> {
    list(input, "targets").iter().map(target_of).collect()
}

fn busy_of(v: &Value) -> Option<CursorBusy> {
    if v.is_null() {
        return None;
    }
    let pct = field(v, "pct");
    Some(CursorBusy {
        label: optional_text(field(v, "label")),
        pct: if pct.is_null() { None } else { Some(bits_of(pct)) },
    })
}

fn caption_json(c: Option<&CursorCaption>) -> Value {
    c.map_or(Value::Null, |c| json!({ "text": c.text, "value": c.value, "shown": c.shown() }))
}

/// A caption as a sweep's line: its words, `-` for none, `!` where Kotlin throws.
fn caption_line(mode: CursorMode, t: Option<&CursorTarget>, busy: Option<&CursorBusy>, tip: Option<&str>) -> String {
    match triangle_cursor::caption(mode, t, busy, tip) {
        Ok(Some(c)) => format!("{}\t{}\t{}", c.text, c.value, c.shown()),
        Ok(None) => "-".to_string(),
        Err(CannotRoundNaN) => "!".to_string(),
    }
}

/// The caption over every mode, target, busy and tip: each mode's lines by their SHA-256.
fn caption_sweep(input: &Value) -> Value {
    let targets = targets_of(input);
    let busies: Vec<Option<CursorBusy>> = list(input, "busies").iter().map(busy_of).collect();
    let tips: Vec<Option<&str>> = list(input, "tips").iter().map(Value::as_str).collect();
    let mut out = Map::new();
    for mode in CursorMode::ENTRIES {
        let mut lines = String::new();
        for t in &targets {
            for busy in &busies {
                for tip in &tips {
                    lines.push_str(&caption_line(*mode, t.as_ref(), busy.as_ref(), *tip));
                    lines.push('\n');
                }
            }
        }
        out.insert(mode.name().to_string(), Value::from(sha256_hex(lines.as_bytes())));
    }
    Value::Object(out)
}

/// The caption's place over every target, hand and size in one window: each place's bits, `!` where Kotlin throws.
fn caption_at_sweep(input: &Value) -> Value {
    let targets: Vec<Option<CursorBox>> =
        list(input, "targets").iter().map(|t| if t.is_null() { None } else { Some(box_of(t)) }).collect();
    let (xs, ys) = (bits_list(field(input, "xs")), bits_list(field(input, "ys")));
    let (ws, hs) = (bits_list(field(input, "widths")), bits_list(field(input, "heights")));
    let window = bits_list(field(input, "window"));
    let mut lines = String::new();
    let mut thrown = 0;
    for t in &targets {
        for by in [false, true] {
            for x in &xs {
                for y in &ys {
                    for w in &ws {
                        for h in &hs {
                            let placed =
                                triangle_cursor::caption_at(t.as_ref(), by, *x, *y, *w, *h, window[0], window[1]);
                            if let Ok((cx, cy)) = placed {
                                lines.push_str(&format!("{} {}\n", hex(cx), hex(cy)));
                            } else {
                                thrown += 1;
                                lines.push_str("!\n");
                            }
                        }
                    }
                }
            }
        }
    }
    json!({ "thrown": thrown, "sha256": sha256_hex(lines.as_bytes()) })
}

/// `TriangleCursor`'s constants, each as `Float.toString`.
fn cursor_constants() -> Value {
    let values = [
        ("HEIGHT", triangle_cursor::HEIGHT),
        ("WIDTH", triangle_cursor::WIDTH),
        ("LEAN_DEGREES", triangle_cursor::LEAN_DEGREES),
        ("EDGE", triangle_cursor::EDGE),
        ("HOLLOW", triangle_cursor::HOLLOW),
        ("HALO", triangle_cursor::HALO),
        ("STEP", triangle_cursor::STEP),
        ("GAP", triangle_cursor::GAP),
        ("BESIDE", triangle_cursor::BESIDE),
        ("BELOW", triangle_cursor::BELOW),
        ("MARGIN", triangle_cursor::MARGIN),
        ("WIDE_W", triangle_cursor::WIDE_W),
        ("TALL_H", triangle_cursor::TALL_H),
        ("FOCUS_W", triangle_cursor::FOCUS_W),
        ("FOCUS_H", triangle_cursor::FOCUS_H),
        ("FOCUS_GAP", triangle_cursor::FOCUS_GAP),
        ("CARET_H", triangle_cursor::CARET_H),
        ("CARET_CAP", triangle_cursor::CARET_CAP),
    ];
    Value::Object(values.iter().map(|(name, value)| ((*name).to_string(), shown(*value))).collect())
}

/// `pointerOf` for every mode over every target, pressed or not, hidden or not.
fn pointers(input: &Value) -> Value {
    let targets = targets_of(input);
    let mut out = Map::new();
    for mode in CursorMode::ENTRIES {
        let mut names = Vec::new();
        for t in &targets {
            for pressed in [false, true] {
                for hidden in [false, true] {
                    names.push(triangle_cursor::pointer_of(*mode, t.as_ref(), pressed, hidden).name());
                }
            }
        }
        out.insert(mode.name().to_string(), json!(names));
    }
    Value::Object(out)
}

/// `triangle-cursor`: the triangle, the focus mark, a box, `innermost`, the pointer, the caption and its place.
pub fn triangle_cursor(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => cursor_constants(),
        "enums" => json!({
            "pointers": Pointer::ENTRIES.iter().map(|p| p.name()).collect::<Vec<_>>(),
            "modes": CursorMode::ENTRIES.iter().map(|m| m.name()).collect::<Vec<_>>(),
        }),
        "triangle" => json!({ "corners": floats(&triangle_cursor::triangle()) }),
        "focusMark" => json!({ "corners": floats(&triangle_cursor::focus_mark()) }),
        "box" => {
            let b = box_of(field(input, "box"));
            let holds: Vec<bool> = list(input, "points")
                .iter()
                .map(|p| {
                    let p = bits_list(p);
                    b.contains(p[0], p[1])
                })
                .collect();
            json!({ "right": shown(b.right()), "bottom": shown(b.bottom()), "area": shown(b.area()), "contains": holds })
        }
        "focusAt" => {
            let (x, y) = triangle_cursor::focus_at(&box_of(field(input, "box")));
            json!({ "at": floats(&[x, y]) })
        }
        "innermost" => {
            let boxes: Vec<CursorBox> = list(input, "boxes").iter().map(box_of).collect();
            let at = bits_list(field(input, "at"));
            let indices: Vec<usize> = (0..boxes.len()).collect();
            let found = triangle_cursor::innermost(&indices, at[0], at[1], |i| boxes[*i]);
            json!({ "index": found })
        }
        "modeOf" => {
            let targets = targets_of(input);
            let busy = CursorBusy::default();
            let modes = |busy: Option<&CursorBusy>| -> Vec<&'static str> {
                targets.iter().map(|t| triangle_cursor::mode_of(t.as_ref(), busy).name()).collect()
            };
            json!({ "idle": modes(None), "busy": modes(Some(&busy)) })
        }
        "pointerOf" => pointers(input),
        "byPointer" => {
            let targets = targets_of(input);
            let mut out = Map::new();
            for mode in CursorMode::ENTRIES {
                let answers: Vec<bool> =
                    targets.iter().map(|t| triangle_cursor::by_pointer(*mode, t.as_ref())).collect();
                out.insert(mode.name().to_string(), json!(answers));
            }
            Value::Object(out)
        }
        "caption" => {
            let mode = named(CursorMode::ENTRIES, CursorMode::name, text(input, "mode"));
            let t = target_of(field(input, "target"));
            let busy = busy_of(field(input, "busy"));
            let tip = field(input, "tip").as_str();
            outcome(triangle_cursor::caption(mode, t.as_ref(), busy.as_ref(), tip).map(|c| caption_json(c.as_ref())))
        }
        "captionSweep" => caption_sweep(input),
        "stepped" => {
            let answers: Vec<bool> = list(input, "moves")
                .iter()
                .map(|m| {
                    let m = bits_list(m);
                    triangle_cursor::stepped(m[0], m[1], m[2], m[3])
                })
                .collect();
            json!({ "stepped": answers })
        }
        "captionAt" => {
            let target = field(input, "target");
            let target = if target.is_null() { None } else { Some(box_of(target)) };
            let (at, cap, window) =
                (bits_list(field(input, "at")), bits_list(field(input, "caption")), bits_list(field(input, "window")));
            let placed = triangle_cursor::caption_at(
                target.as_ref(),
                flag(input, "byPointer"),
                at[0],
                at[1],
                cap[0],
                cap[1],
                window[0],
                window[1],
            );
            outcome(placed.map(|(x, y)| floats(&[x, y])))
        }
        "captionAtSweep" => caption_at_sweep(input),
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// tap-burst
// -------------------------------------------------------------------------------------------------------------

/// `tap-burst`: its constants, and scripts of presses, lifts, resets and its words.
pub fn tap_burst(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "minGapMs": tap_burst::MIN_GAP_MS,
            "slopDp": float_to_string(tap_burst::SLOP_DP),
            "kinds": TapKind::ENTRIES.iter().map(|k| k.name()).collect::<Vec<_>>(),
        }),
        "script" => {
            let repeats = flag(input, "repeats");
            let mut burst = match optional_long(field(input, "window")) {
                None => TapBurst::new(repeats),
                Some(window) => TapBurst::with_window(repeats, window),
            };
            let mut answers = Vec::new();
            for event in list(input, "events") {
                let e = event.as_array().expect("an event is a list");
                let answer = match e[0].as_str().expect("an event's name") {
                    "press" => {
                        let key = i32::try_from(e[4].as_i64().expect("a key")).expect("an Int");
                        burst.press(e[1].as_i64().expect("a time"), bits_of(&e[2]), bits_of(&e[3]), key);
                        Value::Null
                    }
                    "release" => {
                        let r = burst.release(e[1].as_i64().expect("a time"));
                        json!([r.kind.name(), r.key])
                    }
                    "reset" => {
                        burst.reset();
                        Value::Null
                    }
                    "words" => Value::from(burst.words()),
                    other => panic!("no event {other:?}"),
                };
                answers.push(answer);
            }
            json!({ "answers": answers })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// carry-offset
// -------------------------------------------------------------------------------------------------------------

/// `carry-offset`: its constants, and where a card is drawn and lands.
pub fn carry_offset(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "liftDp": float_to_string(carry_offset::LIFT_DP),
            "minWidthDp": float_to_string(carry_offset::MIN_WIDTH_DP),
            "hysteresisDp": float_to_string(carry_offset::HYSTERESIS_DP),
            "pickupDp": float_to_string(carry_offset::PICKUP_DP),
        }),
        "carried" => {
            let (pointer, card) = (bits_list(field(input, "pointer")), bits_list(field(input, "card")));
            let d = carry_offset::carried(
                pointer[0],
                pointer[1],
                card[0],
                card[1],
                flag(input, "finger"),
                float(input, "density"),
            );
            let (x, y) = carry_offset::drop_point(&d);
            json!({
                "drawn": floats(&[d.left, d.top, d.width, d.height]),
                "centre": floats(&[d.centre_x(), d.centre_y()]),
                "drop": floats(&[x, y]),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// back-chain
// -------------------------------------------------------------------------------------------------------------

/// `BackFlags`' properties in Kotlin's declared order: bit `i` of a number is the `i`-th.
const BACK_FLAGS: [&str; 14] = [
    "updateDialog",
    "overlay",
    "top",
    "coverPicker",
    "goal",
    "draft",
    "focus",
    "siding",
    "palettes",
    "isolation",
    "selection",
    "immersive",
    "offBuilder",
    "settingsNavigation",
];

fn set_back(f: &mut BackFlags, name: &str, on: bool) {
    let place = match name {
        "updateDialog" => &mut f.update_dialog,
        "overlay" => &mut f.overlay,
        "top" => &mut f.top,
        "coverPicker" => &mut f.cover_picker,
        "goal" => &mut f.goal,
        "draft" => &mut f.draft,
        "focus" => &mut f.focus,
        "siding" => &mut f.siding,
        "palettes" => &mut f.palettes,
        "isolation" => &mut f.isolation,
        "selection" => &mut f.selection,
        "immersive" => &mut f.immersive,
        "offBuilder" => &mut f.off_builder,
        "settingsNavigation" => &mut f.settings_navigation,
        other => panic!("BackFlags has no {other}"),
    };
    *place = on;
}

/// `back-chain`: the steps, what Esc and Back close for flags by name, and for every set of flags by its number.
pub fn back_chain(input: &Value) -> Value {
    match text(input, "op") {
        "unwinds" => json!({ "names": Unwind::ENTRIES.iter().map(|u| u.name()).collect::<Vec<_>>() }),
        "chain" => {
            let mut flags = BackFlags::default();
            for (name, on) in field(input, "flags").as_object().expect("flags are an object") {
                set_back(&mut flags, name, on.as_bool().expect("a flag"));
            }
            json!({
                "esc": name_or_null(back_chain::esc(&flags), Unwind::name),
                "back": name_or_null(back_chain::back(&flags), Unwind::name),
            })
        }
        "sweep" => {
            let from = count(input, "from");
            let mut lines = String::new();
            for bits in from..from + count(input, "count") {
                let mut flags = BackFlags::default();
                for (i, name) in BACK_FLAGS.iter().enumerate() {
                    set_back(&mut flags, name, (bits >> i) & 1 == 1);
                }
                let esc = back_chain::esc(&flags).map_or("-", Unwind::name);
                let back = back_chain::back(&flags).map_or("-", Unwind::name);
                lines.push_str(&format!("{esc} {back}\n"));
            }
            json!({ "sha256": sha256_hex(lines.as_bytes()) })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// two-finger
// -------------------------------------------------------------------------------------------------------------

fn longs(input: &Value, key: &str) -> Vec<i64> {
    list(input, key).iter().map(|v| v.as_i64().expect("a Long")).collect()
}

/// `two-finger`: the constants, two fingers read one at a time and over a pool of values, and taps of two or three.
pub fn two_finger(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "decideDp": float_to_string(two_finger::DECIDE_DP),
            "hideRatio": float_to_string(two_finger::HIDE_RATIO),
            "showRatio": float_to_string(two_finger::SHOW_RATIO),
            "gapStep": float_to_string(two_finger::GAP_STEP),
            "gapStepDp": float_to_string(two_finger::GAP_STEP_DP),
            "downSpreadMs": two_finger::DOWN_SPREAD_MS,
            "holdLimitMs": two_finger::HOLD_LIMIT_MS,
            "kinds": TwoFingerKind::ENTRIES.iter().map(|k| k.name()).collect::<Vec<_>>(),
        }),
        "two" => {
            let (apart, centroid) = (bits_list(field(input, "apart")), bits_list(field(input, "centroid")));
            let kind = two_finger::classify(
                apart[0],
                apart[1],
                centroid[0],
                centroid[1],
                flag(input, "groupsOn"),
                flag(input, "zoomAtOne"),
                flag(input, "panesHidden"),
            );
            json!({ "kind": kind.name() })
        }
        "twoSweep" => {
            let pool = bits_list(field(input, "pool"));
            let (groups, at_one, hidden) =
                (flag(input, "groupsOn"), flag(input, "zoomAtOne"), flag(input, "panesHidden"));
            let mut lines = String::new();
            for a in &pool {
                for c in &pool {
                    for x in &pool {
                        for y in &pool {
                            lines.push_str(two_finger::classify(*a, *c, *x, *y, groups, at_one, hidden).name());
                            lines.push('\n');
                        }
                    }
                }
            }
            json!({ "sha256": sha256_hex(lines.as_bytes()) })
        }
        "taps" => {
            let gesture = two_finger::classify_taps(
                &longs(input, "downs"),
                &longs(input, "ups"),
                float(input, "travel"),
                float(input, "slop"),
            );
            json!({ "gesture": name_or_null(gesture, TouchGesture::name) })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// touch-metrics, keyboard-let-go, desk-words
// -------------------------------------------------------------------------------------------------------------

/// `touch-metrics`: the constants, in three cases.
pub fn touch_metrics(input: &Value) -> Value {
    match text(input, "op") {
        "pitch" => json!({
            "MIN_PITCH": touch_metrics::MIN_PITCH,
            "SEGMENT": touch_metrics::SEGMENT,
            "ICON": touch_metrics::ICON,
        }),
        "chips" => json!({
            "CHIP": touch_metrics::CHIP,
            "CHIP_GAP": touch_metrics::CHIP_GAP,
            "CHIP_PAD": touch_metrics::CHIP_PAD,
        }),
        "rows" => json!({
            "LINK": touch_metrics::LINK,
            "MENU_ROW": touch_metrics::MENU_ROW,
            "SETTING_ROW": touch_metrics::SETTING_ROW,
        }),
        other => panic!("no op {other:?}"),
    }
}

/// `keyboard-let-go`: the states, and scripts of the keyboard's states with the session in force.
pub fn keyboard_let_go(input: &Value) -> Value {
    match text(input, "op") {
        "states" => json!({ "names": KeyboardState::ENTRIES.iter().map(|s| s.name()).collect::<Vec<_>>() }),
        "script" => {
            let mut rule = KeyboardLetGo::new();
            let mut answers = Vec::new();
            for step in list(input, "steps") {
                if step.as_str() == Some("words") {
                    answers.push(Value::from(rule.words()));
                    continue;
                }
                let step = step.as_array().expect("a step is a list");
                let state = named(KeyboardState::ENTRIES, KeyboardState::name, step[0].as_str().expect("a state"));
                answers.push(Value::from(rule.next(state, optional_long(&step[1]))));
            }
            json!({ "answers": answers })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `desk-words`: every sentence, by hand.
pub fn desk_words(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "touchIntro": desk_words::TOUCH_INTRO,
            "touchFooter": desk_words::TOUCH_FOOTER,
            "phonePoolDrag": desk_words::PHONE_POOL_DRAG,
        }),
        "byHand" => {
            let by = |touch: bool| {
                json!({
                    "inspectorEmpty": desk_words::inspector_empty(touch),
                    "emptySection": [desk_words::empty_section(touch, false), desk_words::empty_section(touch, true)],
                    "groupsHelp": desk_words::groups_help(touch),
                    "poolDrag": desk_words::pool_drag(touch),
                })
            };
            json!({ "desk": by(false), "touch": by(true) })
        }
        "touchSentences" => json!({ "sentences": desk_words::touch_sentences() }),
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// desk-menu-bar
// -------------------------------------------------------------------------------------------------------------

/// `desk-menu-bar`: the menus with Ai and without, every action's accelerator, where each item is enabled, the echo.
pub fn desk_menu_bar(input: &Value) -> Value {
    match text(input, "op") {
        "menus" => {
            let menus: Vec<Value> = desk_menu_bar::menus(flag(input, "aiShown"))
                .iter()
                .map(|m| {
                    let items: Vec<Value> = m
                        .items
                        .iter()
                        .map(|i| json!({ "action": i.action.name(), "label": i.label, "ruleAfter": i.rule_after }))
                        .collect();
                    json!({ "title": m.title, "items": items })
                })
                .collect();
            json!({ "menus": menus })
        }
        "accelerated" => {
            let chords: Map<String, Value> = DeskAction::ENTRIES
                .iter()
                .map(|a| {
                    let item = DeskMenuItem { action: *a, label: a.name(), rule_after: false };
                    (a.name().to_string(), desk_menu_bar::accelerated(&item).map_or(Value::Null, |c| chord_json(&c)))
                })
                .collect();
            json!({ "chords": chords })
        }
        "enabled" => {
            let action = named(DeskAction::ENTRIES, DeskAction::name, text(input, "action"));
            let toggles = counts(input, "toggles");
            let mut ones = String::new();
            for page in counts(input, "pages") {
                for extra in counts(input, "with") {
                    for t in 0..(1u32 << toggles.len()) {
                        let bits = toggles
                            .iter()
                            .enumerate()
                            .fold(page | extra, |b, (j, toggle)| if (t >> j) & 1 == 1 { b | toggle } else { b });
                        ones.push(if desk_menu_bar::enabled(action, &from_bits(bits)) { '1' } else { '0' });
                    }
                }
            }
            json!({ "enabled": ones })
        }
        "echoConstants" => json!({ "echoMs": desk_menu_bar::ECHO_MS }),
        "echo" => {
            let mut echo = match optional_long(field(input, "window")) {
                None => ActionEcho::new(),
                Some(window) => ActionEcho::with_window(window),
            };
            let admitted: Vec<bool> = list(input, "presses")
                .iter()
                .map(|p| {
                    let p = p.as_array().expect("a press is a list");
                    let action = named(DeskAction::ENTRIES, DeskAction::name, p[0].as_str().expect("an action"));
                    echo.admit(action, p[1].as_i64().expect("a time"), p[2].as_bool().expect("which way"))
                })
                .collect();
            json!({ "admitted": admitted })
        }
        other => panic!("no op {other:?}"),
    }
}
