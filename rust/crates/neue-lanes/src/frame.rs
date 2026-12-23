//! R7.1a's lanes, the window's frame, in the shapes `ParityFrame.kt` wrote Kotlin's answers: `page-gestures`,
//! `command-help`, `follow-scroll`, `settings-in-force`, `material-ground` and `hsb`. A float is its raw bits in hexadecimal.

use neue_core::duel::text::command_help;
use neue_core::input::desk_shortcuts;
use neue_core::input::duel_input::{self, DuelInputAction, DuelTarget};
use neue_core::input::mapper_input::{self, MapperAction, MapperTarget};
use neue_core::input::present_input::{self, PresentAction, PresentPress, PresentTarget};
use neue_core::input::shootout_input::{self, ShootoutAction, ShootoutTarget};
use neue_core::layout::follow_scroll::FollowScroll;
use neue_core::look::material::tables;
use neue_core::look::material::tile::{self, Hold, MaterialTile, Window};
use neue_core::model::hsb;
use neue_core::stored::documents;
use neue_core::stored::generated::{MaterialSettings, NeuePreferences, NeueTheme};
use neue_core::stored::in_force;
use neue_parity::sha256_hex;
use serde_json::{Value, json};

use crate::input::{field, flag, float, text};

fn place(input: &Value) -> usize {
    field(input, "at").as_u64().and_then(|at| usize::try_from(at).ok()).unwrap_or_else(|| panic!("no place: {input}"))
}

fn int(input: &Value, key: &str) -> i32 {
    let number = field(input, key).as_i64().and_then(|n| i32::try_from(n).ok());
    number.unwrap_or_else(|| panic!("{key:?} is not an Int: {input}"))
}

fn double_of(value: &Value) -> f64 {
    let bits = value.as_str().and_then(|text| u64::from_str_radix(text, 16).ok());
    f64::from_bits(bits.unwrap_or_else(|| panic!("{value} is not a double's bits")))
}

fn double(input: &Value, key: &str) -> f64 {
    double_of(field(input, key))
}

fn bits(x: f64) -> Value {
    Value::from(format!("{:016x}", x.to_bits()))
}

fn float_bits(x: f32) -> Value {
    Value::from(format!("{:08x}", x.to_bits()))
}

// ---- page-gestures --------------------------------------------------------------------------------------------------

/// One page's tables answered: `$targets` with their headings, `$actions`, and the rows of the two hands.
macro_rules! page {
    ($input:expr, $target:ty, $action:ty, $mouse:expr, $touch:expr) => {{
        let input = $input;
        let rows = || if text(input, "hand") == "mouse" { $mouse } else { $touch };
        match text(input, "op") {
            "target" => {
                let target = <$target>::ENTRIES[place(input)];
                json!({"name": target.name(), "heading": target.heading()})
            }
            "names" => json!({
                "targets": <$target>::ENTRIES.iter().map(|t| t.name()).collect::<Vec<_>>(),
                "actions": <$action>::ENTRIES.iter().map(|a| a.name()).collect::<Vec<_>>(),
            }),
            "size" => json!(rows().len()),
            "row" => {
                let row = &rows()[place(input)];
                json!({
                    "target": row.target.name(),
                    "gesture": row.gesture,
                    "action": row.action.name(),
                    "description": row.description,
                })
            }
            other => panic!("page-gestures has no {other}"),
        }
    }};
}

/// A press on a slide, by the words of what is not its default.
fn present_press(target: &str, facts: &str) -> PresentPress {
    let target = PresentTarget::ENTRIES.iter().find(|t| t.name() == target).expect("a target");
    let mut p = PresentPress::new(*target);
    for fact in facts.split_whitespace() {
        match fact {
            "finger" => p.finger = true,
            "secondary" => p.secondary = true,
            "shift" => p.shift = true,
            "ctrl" => p.ctrl = true,
            "alt" => p.alt = true,
            "double" => p.taps = 2,
            "held" => p.held = true,
            "moved" => p.moved = true,
            "two" => p.fingers = 2,
            "spread" => p.spread = true,
            "wheel" => p.wheel = true,
            "round" => p.round_handle = true,
            "corner" => p.corner = true,
            "several" => p.select_several = true,
            "keep" => p.keep_shape = true,
            "duplicated" => p.after_duplicate = true,
            "grip" => p.on_grip = true,
            "laser" => p.laser = true,
            "left" => p.left_half = true,
            other => panic!("a press is never {other}"),
        }
    }
    p
}

/// `page-gestures`: the mouse's and the finger's tables of the pages with their own, row by row, and what every press on a
/// slide is.
pub fn page_gestures(input: &Value) -> Value {
    if text(input, "op") == "press" {
        let facts = input["facts"].as_array().expect("the facts").iter();
        let press = |facts: &Value| present_press(text(input, "target"), facts.as_str().expect("words"));
        return facts.map(|facts| json!(present_input::classify(press(facts)).map(PresentAction::name))).collect();
    }
    match text(input, "page") {
        "duel" => page!(input, DuelTarget, DuelInputAction, duel_input::MOUSE, duel_input::TOUCH),
        "present" => page!(input, PresentTarget, PresentAction, present_input::MOUSE, present_input::TOUCH),
        "shootout" => page!(input, ShootoutTarget, ShootoutAction, shootout_input::MOUSE, shootout_input::TOUCH),
        "mapper" => page!(input, MapperTarget, MapperAction, mapper_input::MOUSE, mapper_input::TOUCH),
        other => panic!("no page {other}"),
    }
}

// ---- command-help ---------------------------------------------------------------------------------------------------

/// `command-help`: the help's lists on Command mode; a phrase to say by its digest, since one names a real card.
pub fn command_help(input: &Value) -> Value {
    if text(input, "op") == "opening" {
        let row = |key: &desk_shortcuts::DeskShortcut| {
            let at = desk_shortcuts::ALL.iter().position(|row| std::ptr::eq(row, key));
            json!({"row": at, "action": key.action.name(), "description": key.description})
        };
        return command_help::opening().map(row).collect();
    }
    let list = text(input, "list");
    let rows = match list {
        "notation" => command_help::NOTATION,
        "letters" => command_help::LETTERS,
        "examples" => command_help::EXAMPLES,
        "spoken" => command_help::SPOKEN,
        "keys" => command_help::KEYS,
        other => panic!("the help has no {other}"),
    };
    if text(input, "op") == "size" {
        return json!(rows.len());
    }
    let said = |words: &str| {
        if list == "spoken" {
            json!({"sha256": sha256_hex(words.as_bytes()), "units": words.encode_utf16().count()})
        } else {
            json!(words)
        }
    };
    let row = rows[place(input)];
    json!({"left": said(row.left), "right": said(row.right)})
}

// ---- follow-scroll --------------------------------------------------------------------------------------------------

/// `follow-scroll`: a list's story, whether it follows each highlight and whether it is the hand's after each move.
pub fn follow_scroll(input: &Value) -> Value {
    let mut list = FollowScroll::new();
    let moves = field(input, "moves").as_array().unwrap_or_else(|| panic!("no moves: {input}"));
    let told = moves.iter().map(|step| {
        let follows = if step == "hand" {
            list.scrolled_by_hand();
            Value::Null
        } else {
            Value::from(list.follows(step == "keys"))
        };
        json!({"follows": follows, "released": list.released()})
    });
    told.collect()
}

// ---- settings-in-force ----------------------------------------------------------------------------------------------

/// `settings-in-force`: the look, the text's size and the interface's, as the settings come to them.
pub fn settings_in_force(input: &Value) -> Value {
    let prefs = documents::neue_ui(None).value;
    match text(input, "op") {
        "constants" => json!({
            "scales": in_force::SCALES.map(float_bits),
            "tablet": float_bits(in_force::TABLET_TEXT_SCALE),
        }),
        "look" => {
            let named = NeueTheme::NAMES.iter().position(|name| *name == text(input, "theme")).expect("a theme");
            let theme = NeueTheme::ENTRIES[named];
            let look = field(input, "look").as_str().map(str::to_string);
            let built = field(input, "built").as_array().expect("the looks built");
            let prefs = NeuePreferences { theme, look, ..prefs };
            json!(prefs.look_in_force(|word| built.iter().any(|b| b == word)))
        }
        "text" => {
            let text_scale = (!field(input, "chosen").is_null()).then(|| float(input, "chosen"));
            let prefs = NeuePreferences { text_scale, ..prefs };
            float_bits(prefs.text_scale_on(flag(input, "touch"), flag(input, "phone")))
        }
        "zoom" => {
            let prefs = NeuePreferences { scale: float(input, "scale"), ..prefs };
            json!({"in": float_bits(prefs.clone().zoomed_in().scale), "out": float_bits(prefs.zoomed_out().scale)})
        }
        other => panic!("settings-in-force has no {other}"),
    }
}

// ---- material-ground ------------------------------------------------------------------------------------------------

/// The settings a stored `material` comes to: read and sanitised with the settings it stands in.
fn material(input: &Value) -> MaterialSettings {
    let stored = format!("{{\"material\":{}}}", text(input, "settings"));
    let read = documents::neue_ui(Some(&stored));
    assert!(read.readable, "the settings do not read: {stored}");
    read.value.material
}

/// `material-ground`: the arithmetic under it, its flat colour, and its picture step by step, held by its hash.
pub fn material_ground(input: &Value) -> Value {
    match text(input, "op") {
        "round" => bits(tables::js_round(double(input, "x"))),
        "hypot" => bits(tables::hypot(double(input, "x"), double(input, "y"))),
        "hash" => bits(tables::ih(int(input, "x"), int(input, "y"), int(input, "s"))),
        "flat" => Value::from(format!("{:08x}", tile::flat(&material(input), flag(input, "recede")))),
        "tile" => ground(input),
        other => panic!("material-ground has no {other}"),
    }
}

fn numbers(input: &Value, key: &str) -> Option<Vec<f64>> {
    input.get(key).map(|list| list.as_array().expect("a list").iter().map(double_of).collect())
}

fn ground(input: &Value) -> Value {
    let window = Window::of(int(input, "cw"), int(input, "ch"), double(input, "k"));
    let mut ground = MaterialTile::new(window, material(input), Vec::new(), false);
    let moves = field(input, "moves").as_array().expect("the moves");
    let steps: Vec<Value> = moves
        .iter()
        .map(|step| {
            let (dt, now) = (double(step, "dt"), double(step, "now"));
            if let Some(at) = numbers(step, "pointer") {
                ground.pointer((at[0], at[1]), at[2] > 0.0, (at[3], at[4]), now);
            }
            if step.get("leave").is_some() {
                ground.leave();
            }
            if let Some(way) = numbers(step, "tilt") {
                ground.tilt((way[0], way[1]));
            }
            if let Some(holds) = step.get("holds") {
                let rects = holds.as_array().expect("the holds").iter().map(|rect| {
                    let r: Vec<f64> = rect.as_array().expect("a rect").iter().map(double_of).collect();
                    Hold { x: r[0], y: r[1], w: r[2], h: r[3] }
                });
                ground.set_holds(&rects.collect::<Vec<_>>());
            }
            if let Some(on) = step.get("recede") {
                ground.set_recede(on.as_bool().expect("receded or not"));
            }
            if dt > 0.0 {
                ground.ease(1.0 / 15.0, now);
            }
            let hash = tables::fnv(ground.step(dt, now));
            json!([hash, bits(ground.drawn.0), bits(ground.drawn.1), ground.receded()])
        })
        .collect();
    json!({
        "pp": ground.pp,
        "cols": ground.cols,
        "rows": ground.rows,
        "steps": steps,
    })
}

// ---- hsb ------------------------------------------------------------------------------------------------------------

/// `hsb`: a row of colours one way or the other.
pub fn hsb(input: &Value) -> Value {
    let float_of = |value: &Value| {
        let bits = value.as_str().and_then(|text| u32::from_str_radix(text, 16).ok());
        f32::from_bits(bits.unwrap_or_else(|| panic!("{value} is not a float's bits")))
    };
    let list = |key: &str| field(input, key).as_array().expect("a list").iter();
    match text(input, "op") {
        "from" => list("rgb")
            .map(|rgb| {
                let [_, r, g, b] = u32::try_from(rgb.as_u64().expect("a colour")).expect("a colour").to_be_bytes();
                Value::from_iter(hsb::of_colour(r, g, b).map(float_bits))
            })
            .collect(),
        "to" => list("shades")
            .map(|shade| {
                let rgb = hsb::colour_of(float_of(&input["hue"]), float_of(&shade[0]), float_of(&shade[1]));
                Value::from(format!("{rgb:08x}"))
            })
            .collect(),
        other => panic!("hsb has no {other}"),
    }
}
