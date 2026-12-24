//! The builder's gesture scripts (`fixtures/ui/builder/gestures/`), played through the Rust builder's own hands as the
//! studio played them through Kotlin's (`GestureStudio.kt`): at the same fractions of the page, the same frames apart.

use std::fs;

use neue_core::kotlin::trim;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_kit::tokens::Look;
use neue_pages::builder::{self, Arrangement, BuilderState, Selection};
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::shell::{App, Drawn, Shell};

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
    pub app: App,
    pub shell: Shell,
    /// How the wheel's notches become pixels, and how many lines a notch says: the studio's, Linux and one line.
    pub wheel: (WheelSystem, f32),
    nanos: i64,
}

impl Driver {
    pub fn new(script: &Script) -> Self {
        let mut app = super::studio_scene();
        let kit = super::kit_in(Look::Light);
        let shell = Shell::new();
        // Settled as it opens, as the studio's scene is before its flags.
        drop(shell.draw(&kit, &app, super::WIDTH, super::HEIGHT));
        if let Some(query) = &script.query {
            app.builder.query.clone_from(query);
        }
        Driver { kit, app, shell, wheel: (WheelSystem::Linux, 1.0), nanos: 0 }
    }

    pub fn laid_out(&self) -> Placed {
        self.shell.lay_out(&self.kit, &self.app, super::WIDTH, super::HEIGHT)
    }

    pub fn input(&mut self, input: Input<'_>) {
        let (size, density) = ((super::WIDTH, super::HEIGHT), self.kit.density);
        let placed = self.laid_out();
        let drawn = Drawn { placed: &placed, size, density };
        self.shell.input(&mut self.app, &drawn, input, self.nanos / 1_000_000);
        // The page laid out again, as the next frame lays it out, and the card under a still pointer told.
        let placed = self.laid_out();
        self.shell.settle(&mut self.app, &Drawn { placed: &placed, size, density });
    }

    /// So many frames, each given the page only when it asked for one, and the last whether it did or not.
    fn frames(&mut self, n: i64) {
        let mut placed = self.laid_out();
        for left in (0..n).rev() {
            self.nanos += FRAME_NANOS;
            let now = self.nanos / 1_000_000;
            if left > 0 && self.shell.wakes(&self.app, now).is_none_or(|at| at > now) {
                continue;
            }
            // The page is laid out again only where the frame says it is another.
            let drawn = Drawn { placed: &placed, size: (super::WIDTH, super::HEIGHT), density: self.kit.density };
            if self.shell.input(&mut self.app, &drawn, Input::Tick, now).redraw {
                placed = self.laid_out();
                let drawn = Drawn { placed: &placed, size: (super::WIDTH, super::HEIGHT), density: self.kit.density };
                self.shell.settle(&mut self.app, &drawn);
            }
        }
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
                self.app.builder.toast = None;
                if self.app.builder.prefs.auto_save
                    && !(self.app.builder.deck_id.is_none() && self.app.builder.deck.total_cards() == 0)
                {
                    self.app.builder.dirty = false;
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
        log.push((step.to_string(), rust_log(&driver.app.builder, wheeled)));
    }
    (driver, log)
}
