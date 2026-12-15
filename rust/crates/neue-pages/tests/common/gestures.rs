//! The builder's gesture scripts (`fixtures/ui/builder/gestures/`), played through the Rust builder's own hands as the
//! studio played them through Kotlin's (`GestureStudio.kt`): at the same fractions of the page, the same frames apart.

use std::fs;

use neue_core::kotlin::trim;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::Look;
use neue_pages::builder::{self, Arrangement, BuilderState, Frame, Selection};
use neue_pages::desk::{Button, Desk, Input, View, Wheel, WheelSystem};
use neue_pages::faces::Faces;

/// One studio frame (`FrameClock`'s 16,666,667 ns), in nanoseconds.
const FRAME_NANOS: i64 = 16_666_667;

/// A script as `scripts.json` holds it.
pub struct Script {
    pub name: String,
    pub query: Option<String>,
    pub gestures: String,
}

pub fn scripts() -> Vec<Script> {
    let file = super::folder().join("gestures/scripts.json");
    let all: serde_json::Value = serde_json::from_str(&fs::read_to_string(file).expect("the scripts")).expect("JSON");
    all.as_array()
        .expect("a list")
        .iter()
        .map(|s| Script {
            name: s["name"].as_str().expect("a name").to_string(),
            query: s["query"].as_str().map(str::to_string),
            gestures: s["gestures"].as_str().expect("gestures").to_string(),
        })
        .collect()
}

/// What the studio logged after a step, and what the Rust builder says in the same words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logged(pub String);

/// The studio's log of `name`: each step's words and what it left.
pub fn kotlin_log(name: &str) -> Vec<(String, Logged)> {
    let file = super::folder().join(format!("gestures/{name}.log"));
    fs::read_to_string(file)
        .expect("the log")
        .lines()
        .map(|line| {
            let (head, rest) = line.split_once(": ").expect("a step");
            let step = head.split_once(' ').expect("a numbered step").1.to_string();
            (step, Logged(rest.to_string()))
        })
        .collect()
}

/// What the Rust builder leaves after a step, in the studio's words (`GestureStudio.state`), with the deck's size and the
/// groups' gap after it in a script that turns the wheel (`GestureStudio.sizes`).
pub fn rust_log(state: &BuilderState, wheeled: bool) -> Logged {
    let section =
        |ids: &[neue_core::model::card::CardId]| ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>().join(",");
    let selection = match state.selection {
        Some(Selection::InDeck(_, s, at)) => format!("deck:{}:{at}", builder::section_word(s)),
        Some(Selection::InPool(_, row)) => format!("pool:{row}"),
        None => "none".to_string(),
    };
    let arrangement = match state.prefs.arrangement {
        Arrangement::AsIs => "as_is",
        Arrangement::Fitted => "fitted",
        Arrangement::Separate => "separate",
    };
    let sizes = if wheeled {
        format!(
            " zoom={} gap={}",
            neue_core::kotlin::float_to_string(state.prefs.deck_zoom),
            neue_core::kotlin::float_to_string(state.prefs.group_gap)
        )
    } else {
        String::new()
    };
    Logged(format!(
        "main=[{}] extra=[{}] side=[{}] selection={selection} undo={} redo={} query=\"{}\" lens={} arrangement={arrangement} \
         pool={} inspector={}{sizes}",
        section(&state.deck.main),
        section(&state.deck.extra),
        section(&state.deck.side),
        state.history.can_undo(),
        state.history.can_redo(),
        state.query,
        if state.groups_on { "roles" } else { "deck" },
        state.prefs.pool_visible,
        state.prefs.inspector_visible,
    ))
}

/// The builder and its hands, played as the studio plays a script: an input, then frames.
pub struct Driver {
    pub kit: Kit,
    pub state: BuilderState,
    pub faces: Faces,
    pub desk: Desk,
    /// How the wheel's notches become pixels, and how many lines a notch says: the studio's, Linux and one line.
    pub wheel: (WheelSystem, f32),
    nanos: i64,
}

impl Driver {
    pub fn new(script: &Script) -> Self {
        let (mut state, faces) = super::scene();
        let kit = super::kit_in(Look::Light);
        // Settled as it opens, as the studio's scene is before its flags.
        drop(builder::page(&kit, &state, &faces, super::WIDTH, super::HEIGHT));
        if let Some(query) = &script.query {
            state.query.clone_from(query);
        }
        Driver { kit, state, faces, desk: Desk::new(), wheel: (WheelSystem::Linux, 1.0), nanos: 0 }
    }

    pub fn laid_out(&self) -> (Placed, Frame) {
        let node = builder::page(&self.kit, &self.state, &self.faces, super::WIDTH, super::HEIGHT);
        let placed = measure(&node, Constraints::fixed(super::WIDTH, super::HEIGHT));
        (placed, Frame::of(&self.state, super::WIDTH, super::HEIGHT, self.kit.density))
    }

    pub fn input(&mut self, input: Input<'_>) {
        let (page, frame) = self.laid_out();
        let view = View { page: &page, frame: &frame };
        self.desk.dispatch(&mut self.state, &view, input, self.nanos / 1_000_000);
        // The page laid out again, as the next frame lays it out, and the card under a still pointer told.
        let (page, frame) = self.laid_out();
        self.desk.settle(&mut self.state, &View { page: &page, frame: &frame });
    }

    fn frames(&mut self, n: i64) {
        self.nanos += n * FRAME_NANOS;
        self.input(Input::Tick);
    }

    /// `x,y` as fractions of the page, in its pixels: as the studio reads them.
    fn at(where_: &str) -> (f32, f32) {
        let (x, y) = where_.split_once(',').expect("x,y");
        let (fx, fy): (f32, f32) = (trim(x).parse().expect("x"), trim(y).parse().expect("y"));
        (fx * super::WIDTH as f32, fy * super::HEIGHT as f32)
    }

    /// One step of a script (`GestureStudio.run`).
    pub fn step(&mut self, step: &str) {
        let (kind, where_) = step.split_once('@').expect("kind@where");
        match kind {
            "drag" => {
                let (a, b) = where_.split_once('>').expect("from>to");
                let (from, to) = (Self::at(a), Self::at(b));
                self.input(Input::Moved(from.0, from.1));
                self.frames(2);
                self.input(Input::Pressed(from.0, from.1, Button::Primary, false));
                self.frames(1);
                for k in 1..=16 {
                    let t = k as f32 / 16.0;
                    self.input(Input::Moved(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
                    self.frames(1);
                }
                self.frames(2);
                self.input(Input::Released(to.0, to.1, Button::Primary));
                self.frames(30);
            }
            "key" => {
                let parts: Vec<&str> = where_.split('+').collect();
                let key = parts.last().expect("a key");
                let held = |m: &str| parts.contains(&m);
                self.input(Input::Key(key, held("ctrl"), held("shift"), held("alt")));
                self.frames(32);
            }
            "move" => {
                let at = Self::at(where_);
                self.input(Input::Moved(at.0, at.1));
                self.frames(30);
            }
            "leave" => {
                let at = Self::at(where_);
                self.input(Input::Moved(at.0, at.1));
                self.frames(2);
                self.input(Input::Left);
                self.frames(30);
            }
            "wheel" | "shift-wheel" => {
                let (at, notches) = where_.rsplit_once(',').expect("x,y,dy");
                let (x, y) = Self::at(at);
                self.input(Input::Moved(x, y));
                self.frames(4);
                // The studio's event, as Compose on Linux reads one with no AWT event behind it: a line a notch.
                let wheel = Wheel {
                    notches: trim(notches).parse().expect("notches"),
                    shift: kind == "shift-wheel",
                    system: self.wheel.0,
                    lines: self.wheel.1,
                };
                self.input(Input::Wheel(wheel));
                self.frames(30);
            }
            "rest" => {
                let ms: i64 = where_.parse().expect("milliseconds");
                self.frames(ms * 1_000_000 / FRAME_NANOS + 10);
                // What the wall's clock times has happened: the note has gone and Auto save has written the deck.
                self.state.toast = None;
                if self.state.prefs.auto_save && !(self.state.deck_id.is_none() && self.state.deck.total_cards() == 0) {
                    self.state.dirty = false;
                }
            }
            press => {
                let at = Self::at(where_);
                let secondary = press.starts_with("right") || press.starts_with("shift-right");
                let button = if secondary { Button::Secondary } else { Button::Primary };
                self.input(Input::Moved(at.0, at.1));
                self.frames(4);
                self.input(Input::Pressed(at.0, at.1, button, press.starts_with("shift")));
                self.frames(if press.ends_with("hold") { 50 } else { 3 });
                self.input(Input::Released(at.0, at.1, button));
                self.frames(30);
            }
        }
    }
}

impl Driver {
    /// The pool's search given the keys (`/`), `words` typed into it a letter at a time, and the keys given back (Esc).
    pub fn type_query(&mut self, words: &str) {
        self.input(Input::Key("slash", false, false, false));
        self.frames(2);
        for letter in words.chars() {
            self.input(Input::Typed(&letter.to_string()));
            self.frames(2);
        }
        self.input(Input::Key("escape", false, false, false));
        self.frames(2);
    }
}

/// Every script played to its end, and how each step left the builder.
pub fn played(script: &Script) -> (Driver, Vec<(String, Logged)>) {
    let driver = Driver::new(script);
    play(driver, script)
}

/// A script played on `driver` to its end, and how each step left the builder.
pub fn play(mut driver: Driver, script: &Script) -> (Driver, Vec<(String, Logged)>) {
    let mut log = Vec::new();
    let wheeled = script.gestures.contains("wheel@");
    for step in script.gestures.split(';').map(trim).filter(|s| !s.is_empty()) {
        driver.step(step);
        log.push((step.to_string(), rust_log(&driver.state, wheeled)));
    }
    (driver, log)
}
