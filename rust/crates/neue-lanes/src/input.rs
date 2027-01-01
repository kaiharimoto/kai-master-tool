//! The desk's input tables' lanes, `desk-shortcuts`, `desk-mouse` and `desk-touch`, in the shape `ParityInput.kt`
//! wrote Kotlin's answers.
//!
//! A context is given by name (only the flags set, the rest [`DeskContext`]'s defaults) or as a number, whose bit `i`
//! is the `i`-th of [`FLAGS`], Kotlin's declared order. Floats are given as their bits in hexadecimal.

use std::collections::BTreeMap;

use neue_core::input::desk_mouse::{self, MouseAction, MouseGesture, MouseTarget};
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskContext, DeskScope, DeskShortcut};
use neue_core::input::desk_touch::{self, TouchGesture};
use neue_core::input::key_chord::KeyChord;
use neue_parity::sha256_hex;
use serde_json::{Value, json};

pub(crate) fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

pub(crate) fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

pub(crate) fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

pub(crate) fn long(input: &Value, key: &str) -> i64 {
    field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is not a Long: {input}"))
}

pub(crate) fn count(input: &Value, key: &str) -> u32 {
    u32::try_from(long(input, key)).unwrap_or_else(|_| panic!("{key:?} is not a count: {input}"))
}

pub(crate) fn counts(input: &Value, key: &str) -> Vec<u32> {
    let items = field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"));
    items.iter().map(|item| item.as_u64().and_then(|n| u32::try_from(n).ok()).expect("a count")).collect()
}

/// A `Float` given as its bits.
pub(crate) fn float(input: &Value, key: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(text(input, key), 16).unwrap_or_else(|_| panic!("{key:?} is not hex: {input}")))
}

/// A `Float` as `ParityInput.floatBits` writes it.
fn float_bits(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

/// The value of an enum whose Kotlin name is `name`.
pub(crate) fn named<T: Copy>(entries: &[T], name_of: fn(T) -> &'static str, name: &str) -> T {
    entries.iter().copied().find(|e| name_of(*e) == name).unwrap_or_else(|| panic!("no value is named {name:?}"))
}

pub(crate) fn name_or_null<T>(value: Option<T>, name_of: fn(T) -> &'static str) -> Value {
    value.map_or(Value::Null, |v| Value::from(name_of(v)))
}

// -------------------------------------------------------------------------------------------------------------
// desk-shortcuts
// -------------------------------------------------------------------------------------------------------------

/// `DeskContext`'s properties in Kotlin's declared order: bit `i` of a context's number is the `i`-th.
const FLAGS: [&str; 14] = [
    "textInputFocused",
    "searchFocused",
    "overlayOpen",
    "onBuilder",
    "ai",
    "onPresent",
    "presenting",
    "onDuel",
    "replaying",
    "choosing",
    "onWorld",
    "onShootout",
    "onMapper",
    "browserInFront",
];

fn set(c: &mut DeskContext, flag: &str, on: bool) {
    let place = match flag {
        "textInputFocused" => &mut c.text_input_focused,
        "searchFocused" => &mut c.search_focused,
        "overlayOpen" => &mut c.overlay_open,
        "onBuilder" => &mut c.on_builder,
        "ai" => &mut c.ai,
        "onPresent" => &mut c.on_present,
        "presenting" => &mut c.presenting,
        "onDuel" => &mut c.on_duel,
        "replaying" => &mut c.replaying,
        "choosing" => &mut c.choosing,
        "onWorld" => &mut c.on_world,
        "onShootout" => &mut c.on_shootout,
        "onMapper" => &mut c.on_mapper,
        "browserInFront" => &mut c.browser_in_front,
        other => panic!("DeskContext has no {other}"),
    };
    *place = on;
}

fn context_json(c: &DeskContext) -> Value {
    let values = [
        c.text_input_focused,
        c.search_focused,
        c.overlay_open,
        c.on_builder,
        c.ai,
        c.on_present,
        c.presenting,
        c.on_duel,
        c.replaying,
        c.choosing,
        c.on_world,
        c.on_shootout,
        c.on_mapper,
        c.browser_in_front,
    ];
    Value::Object(FLAGS.iter().zip(values).map(|(flag, on)| ((*flag).to_string(), Value::from(on))).collect())
}

/// A context by its number: every flag given.
pub(crate) fn from_bits(bits: u32) -> DeskContext {
    let mut c = DeskContext::default();
    for (i, flag) in FLAGS.iter().enumerate() {
        set(&mut c, flag, (bits >> i) & 1 == 1);
    }
    c
}

/// A context by name: the defaults, with the flags given set.
fn context_of(flags: &Value) -> DeskContext {
    let mut c = DeskContext::default();
    for (flag, on) in flags.as_object().expect("a context is an object") {
        set(&mut c, flag, on.as_bool().expect("a flag is true or false"));
    }
    c
}

fn chord_of(v: &Value) -> KeyChord<'_> {
    KeyChord { key: text(v, "key"), ctrl: flag(v, "ctrl"), shift: flag(v, "shift"), alt: flag(v, "alt") }
}

pub(crate) fn chord_json(c: &KeyChord<'_>) -> Value {
    json!({ "key": c.key, "ctrl": c.ctrl, "shift": c.shift, "alt": c.alt })
}

fn row_json(row: &DeskShortcut) -> Value {
    json!({
        "chord": chord_json(&row.chord),
        "action": row.action.name(),
        "scope": row.scope.name(),
        "description": row.description,
        "allowedInTextInput": row.allowed_in_text_input,
        "repeatable": row.repeatable,
        "hold": row.hold,
        "yieldsToTabs": row.yields_to_tabs,
    })
}

/// Where `row` stands in the table: by itself, never by equality.
fn row_index(row: &DeskShortcut) -> usize {
    desk_shortcuts::ALL.iter().position(|r| std::ptr::eq(r, row)).expect("a row of the table")
}

/// Where each of `rows` stands in the table. They must be rows of it, each once, in its order.
fn indices(rows: &[&DeskShortcut]) -> Vec<usize> {
    let mut next = rows.iter().peekable();
    let mut out = Vec::new();
    for (i, row) in desk_shortcuts::ALL.iter().enumerate() {
        if next.peek().is_some_and(|r| std::ptr::eq(**r, row)) {
            out.push(i);
            next.next();
        }
    }
    assert!(next.peek().is_none(), "live gave rows out of the table's order, or not of the table");
    out
}

fn action_names(actions: &[DeskAction]) -> Vec<&'static str> {
    actions.iter().map(|a| a.name()).collect()
}

fn joined(rows: &[usize]) -> String {
    rows.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

/// The one departure from Kotlin's answers of this lane (LATER 66): Kotlin has no name for the full stop and writes `PERIOD`, and we write
/// the sign on the key. Ours for that key is given back as Kotlin's, and only where it is that sign: anything else falls, as for every key.
fn as_kotlin_names_it(key: &str, ours: String) -> String {
    match (key, ours.strip_suffix('.')) {
        ("period", Some(before)) => format!("{before}PERIOD"),
        ("period", None) => format!("{ours}, which is not the full stop"),
        _ => ours,
    }
}

/// `desk-shortcuts`: the table, its enums and sets, `live`, `resolve`, `resolveShortcut`, `chordFor` and `kbd`.
pub fn desk_shortcuts(input: &Value) -> Value {
    match text(input, "op") {
        "actions" => json!({ "names": action_names(DeskAction::ENTRIES) }),
        "scopes" => {
            let scopes: Vec<Value> =
                DeskScope::ENTRIES.iter().map(|s| json!({ "name": s.name(), "heading": s.heading() })).collect();
            json!({ "scopes": scopes })
        }
        "sets" => json!({
            "ai": action_names(DeskAction::AI),
            "held": action_names(DeskAction::HELD),
            "withoutAi": action_names(DeskAction::WITHOUT_AI),
            "personOnly": action_names(&DeskAction::person_only()),
        }),
        "defaultContext" => context_json(&DeskContext::default()),
        "macGlyphs" => json!({
            "command": desk_shortcuts::MAC_COMMAND,
            "shift": desk_shortcuts::MAC_SHIFT,
            "option": desk_shortcuts::MAC_OPTION,
        }),
        "table" => json!({ "rows": desk_shortcuts::ALL.len() }),
        "row" => {
            let index = usize::try_from(count(input, "index")).expect("an index");
            row_json(&desk_shortcuts::ALL[index])
        }
        // This app's own keys, which have no action.
        "own" => desk_shortcuts::OURS
            .iter()
            .map(|own| json!([chord_json(&own.chord), own.scope.name(), own.description]))
            .collect(),
        "action" => {
            let action = named(DeskAction::ENTRIES, DeskAction::name, text(input, "name"));
            json!({
                "chordFor": desk_shortcuts::chord_for(action).map_or(Value::Null, |c| chord_json(&c)),
                "aiMayRun": action.ai_may_run(),
            })
        }
        "bits" => context_json(&from_bits(count(input, "bits"))),
        "live" => json!({ "rows": indices(&desk_shortcuts::live(&context_of(field(input, "context")))) }),
        "liveBlock" => {
            let from = count(input, "from");
            let mut lines = String::new();
            let mut total = 0;
            for bits in from..from + count(input, "count") {
                let live = indices(&desk_shortcuts::live(&from_bits(bits)));
                total += live.len();
                lines.push_str(&joined(&live));
                lines.push('\n');
            }
            json!({ "total": total, "sha256": sha256_hex(lines.as_bytes()) })
        }
        "resolve" => {
            let chord = chord_of(field(input, "chord"));
            let context = context_of(field(input, "context"));
            json!({
                "action": name_or_null(desk_shortcuts::resolve(&chord, &context), DeskAction::name),
                "row": desk_shortcuts::resolve_shortcut(&chord, &context).map_or(Value::Null, |row| row_index(row).into()),
            })
        }
        "across" => {
            let chord = chord_of(field(input, "chord"));
            let toggles = counts(input, "toggles");
            let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
            let mut none = 0;
            let mut lines = String::new();
            for page in counts(input, "pages") {
                for extra in counts(input, "with") {
                    for t in 0..(1u32 << toggles.len()) {
                        let bits = toggles
                            .iter()
                            .enumerate()
                            .fold(page | extra, |b, (j, toggle)| if (t >> j) & 1 == 1 { b | toggle } else { b });
                        let context = from_bits(bits);
                        let row = desk_shortcuts::resolve_shortcut(&chord, &context).map(row_index);
                        match row {
                            Some(r) => *rows.entry(r).or_default() += 1,
                            None => none += 1,
                        }
                        let action = desk_shortcuts::resolve(&chord, &context).map_or("-", DeskAction::name);
                        let row = row.map_or_else(|| "-1".to_string(), |r| r.to_string());
                        lines.push_str(&format!("{row}:{action}\n"));
                    }
                }
            }
            let rows: Vec<Value> = rows.into_iter().map(|(row, n)| json!([row, n])).collect();
            json!({ "rows": rows, "none": none, "sha256": sha256_hex(lines.as_bytes()) })
        }
        "kbd" => {
            let key = text(input, "key");
            let written = |mac: bool| -> Vec<String> {
                (0..8u8)
                    .map(|m| {
                        let chord = KeyChord { key, ctrl: m & 1 != 0, shift: m & 2 != 0, alt: m & 4 != 0 };
                        as_kotlin_names_it(key, desk_shortcuts::kbd(&chord, mac))
                    })
                    .collect()
            };
            json!({ "plain": written(false), "mac": written(true) })
        }
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// desk-mouse
// -------------------------------------------------------------------------------------------------------------

fn target_of(input: &Value) -> MouseTarget {
    named(MouseTarget::ENTRIES, MouseTarget::name, text(input, "target"))
}

fn mouse_action_of(input: &Value) -> MouseAction {
    named(MouseAction::ENTRIES, MouseAction::name, text(input, "action"))
}

/// `desk-mouse`: the table, its enums, `resolve`, `gestureFor` and `forPool`.
pub fn desk_mouse(input: &Value) -> Value {
    match text(input, "op") {
        "targets" => {
            let targets: Vec<Value> =
                MouseTarget::ENTRIES.iter().map(|t| json!({ "name": t.name(), "heading": t.heading() })).collect();
            json!({ "targets": targets })
        }
        "gestures" => {
            let gestures: Vec<Value> =
                MouseGesture::ENTRIES.iter().map(|g| json!({ "name": g.name(), "label": g.label() })).collect();
            json!({ "gestures": gestures })
        }
        "actions" => json!({ "names": MouseAction::ENTRIES.iter().map(|a| a.name()).collect::<Vec<_>>() }),
        "constants" => json!({ "holdMs": desk_mouse::HOLD_MS, "doubleClickMs": desk_mouse::DOUBLE_CLICK_MS }),
        "table" => json!({ "rows": desk_mouse::ALL.len() }),
        "row" => {
            let row = &desk_mouse::ALL[usize::try_from(count(input, "index")).expect("an index")];
            json!({
                "target": row.target.name(),
                "gesture": row.gesture.name(),
                "action": row.action.name(),
                "description": row.description,
            })
        }
        "resolve" => {
            let gesture = named(MouseGesture::ENTRIES, MouseGesture::name, text(input, "gesture"));
            json!({ "action": name_or_null(desk_mouse::resolve(target_of(input), gesture), MouseAction::name) })
        }
        "gestureFor" => json!({
            "gesture": name_or_null(desk_mouse::gesture_for(target_of(input), mouse_action_of(input)), MouseGesture::name),
        }),
        "forPool" => json!({ "action": desk_mouse::for_pool(mouse_action_of(input), flag(input, "sideFirst")).name() }),
        other => panic!("no op {other:?}"),
    }
}

// -------------------------------------------------------------------------------------------------------------
// desk-touch
// -------------------------------------------------------------------------------------------------------------

/// `desk-touch`: the tables, the constants, `windowAction`, `resolve`, `holdMs`, `isTap` and `picksUp`.
pub fn desk_touch(input: &Value) -> Value {
    match text(input, "op") {
        "gestures" => {
            let gestures: Vec<Value> =
                TouchGesture::ENTRIES.iter().map(|g| json!({ "name": g.name(), "label": g.label() })).collect();
            json!({ "gestures": gestures })
        }
        "constants" => json!({
            "doubleTapMs": desk_touch::DOUBLE_TAP_MS,
            "chipDelayMs": desk_touch::CHIP_DELAY_MS,
            "labelLingerMs": desk_touch::LABEL_LINGER_MS,
            "chipMinCardDp": float_bits(desk_touch::CHIP_MIN_CARD_DP),
            "pressEchoMs": desk_touch::PRESS_ECHO_MS,
            "phoneViewMs": desk_touch::PHONE_VIEW_MS,
            "phoneTap": desk_touch::PHONE_TAP,
            "revealMs": desk_touch::REVEAL_MS,
            "minHoldMs": desk_touch::MIN_HOLD_MS,
            "pickUpRatio": float_bits(desk_touch::PICK_UP_RATIO),
        }),
        "tables" => json!({ "rows": desk_touch::ALL.len(), "window": desk_touch::WINDOW.len() }),
        "row" => {
            let row = &desk_touch::ALL[usize::try_from(count(input, "index")).expect("an index")];
            json!({
                "target": row.target.name(),
                "gesture": row.gesture.name(),
                "action": row.action.name(),
                "description": row.description,
            })
        }
        "window" => {
            let row = &desk_touch::WINDOW[usize::try_from(count(input, "index")).expect("an index")];
            json!({ "gesture": row.gesture.name(), "action": row.action.name(), "description": row.description })
        }
        "resolve" => {
            let gesture = named(TouchGesture::ENTRIES, TouchGesture::name, text(input, "gesture"));
            let action = desk_touch::resolve(target_of(input), gesture, flag(input, "drafting"));
            json!({ "action": name_or_null(action, MouseAction::name) })
        }
        "windowAction" => {
            let context = context_of(field(input, "context"));
            let answer = |g: &TouchGesture| name_or_null(desk_touch::window_action(*g, &context), DeskAction::name);
            json!({ "actions": TouchGesture::ENTRIES.iter().map(answer).collect::<Vec<_>>() })
        }
        "windowActionBlock" => {
            let from = count(input, "from");
            let (mut lines, mut total) = (String::new(), 0);
            for bits in from..from + count(input, "count") {
                let context = from_bits(bits);
                let answers = TouchGesture::ENTRIES.iter().map(|g| desk_touch::window_action(*g, &context));
                let said: Vec<&str> = answers.map(|a| a.map_or("", DeskAction::name)).collect();
                total += said.iter().filter(|name| !name.is_empty()).count();
                lines.push_str(&said.join(","));
                lines.push('\n');
            }
            json!({ "total": total, "sha256": sha256_hex(lines.as_bytes()) })
        }
        "holdMs" => json!({ "hold": desk_touch::hold_ms(long(input, "system")) }),
        "isTap" => json!({
            "tap": desk_touch::is_tap(
                long(input, "down"),
                long(input, "up"),
                float(input, "travel"),
                float(input, "slop"),
                long(input, "hold"),
            ),
        }),
        "picksUp" => {
            let (dx, dy) = (float(input, "dx"), float(input, "dy"));
            let mut answers = Vec::new();
            for target in MouseTarget::ENTRIES {
                for finger in [true, false] {
                    for scrolls in [false, true] {
                        answers.push(desk_touch::picks_up(*target, dx, dy, finger, scrolls));
                    }
                }
            }
            json!({ "picksUp": answers })
        }
        other => panic!("no op {other:?}"),
    }
}
