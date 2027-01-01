//! What a person's steps in Ai World do, held to Kotlin's own answers (`fixtures/pages/world.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here, and after each step everything the page says, what of it
//! can be pressed, the desktop as it stands and every file of the worlds must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

use neue_pages_common as common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::steps::{Asked, Plays, Steps, difference, place};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::world::desk::desk_codec;
use neue_core::world::desk::geometry::DeskRect;
use neue_core::world::world::YOU;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::world::Worlds;
use serde_json::{Map, Value, json};

/// How tall the window's bar is.
const BAR: f32 = 48.0;

/// What is no press in Kotlin: a hand is heard there in another way.
const HANDS: [&str; 10] = [
    "world:win:",
    "world:title:",
    "world:desktop",
    "world:page",
    "world:icon:",
    "world:head:",
    "world:edge:",
    "world:file:",
    "world:line",
    "world:toast",
];

struct Played {
    on: Steps,
    ids: Vec<String>,
}

fn action(name: &str) -> DeskAction {
    DeskAction::ENTRIES.iter().copied().find(|a| a.name() == name).unwrap_or_else(|| panic!("no action called {name}"))
}

impl Played {
    fn of(asked: &Asked, script: &Value) -> Self {
        let mut on = Steps::of(asked, script, 1048, ["08", "World"], |app| {
            let root = app.folder.as_ref().expect("a folder").file_path("world").expect("a folder");
            for one in asked.all["kept"].as_array().expect("files") {
                let path = root.join(one[0].as_str().expect("a path"));
                fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
                fs::write(path, one[1].as_str().expect("words")).expect("kept");
            }
        });
        let open = script["open"].as_str().map(String::from);
        on.window.hands.app.update_settings(|s| {
            s.ai.enabled = false;
            s.world.open = open;
        });
        on.window.go(PageId::World);
        let mut own = Played { on, ids: Vec::new() };
        own.worked();
        own
    }

    fn world<R>(&mut self, does: impl FnOnce(&mut Worlds) -> R) -> R {
        self.on.window.hands.app.with(|world: &mut Worlds, _| does(world))
    }

    fn worked(&mut self) {
        let until = Instant::now() + Duration::from_mins(1);
        self.on.window.settled();
        // A run, or the catalogue and a document of the Library's, each read on a thread of its own.
        let works = |own: &mut Self| {
            own.world(|world| world.running().is_some() || world.library.reading.is_some())
                || own.on.window.says("Reading the catalogue\u{2026}")
        };
        while works(self) {
            assert!(Instant::now() < until, "it never ended: {:?}", self.on.window.said());
            std::thread::sleep(Duration::from_millis(2));
            self.on.window.settled();
        }
        self.on.window.settled();
    }

    fn all(&self) -> Vec<(String, bool, bool, [f32; 4])> {
        let all = self.on.window.hands.page.presses().into_iter();
        let all = all.filter(|(press, _)| {
            (press.name.starts_with("world:") || press.name.starts_with("ai:card:"))
                && !HANDS.iter().any(|of| press.name.starts_with(of))
        });
        all.map(|(press, at)| (press.name.clone(), press.text, !press.off, at)).collect()
    }

    /// Everything there is to press but the fields, and whether it can be now.
    fn others(&self) -> Vec<(String, bool, [f32; 4])> {
        self.all().into_iter().filter(|one| !one.1).map(|(name, _, on, at)| (name, on, at)).collect()
    }

    fn away(&mut self) {
        self.on.window.go(PageId::Builder);
        self.on.window.go(PageId::World);
        self.worked();
    }

    fn went(&mut self) -> Vec<Value> {
        self.worked();
        // A card opened large over it.
        let card = self.on.window.hands.app.desk.viewing.take();
        let mut told: Vec<Value> = card.map(|card| format!("card {}", card.0).into()).into_iter().collect();
        self.on.window.settled();
        let page = self.on.window.hands.shell.page();
        if page != PageId::World {
            self.away();
            told.push(format!("{page:?}").to_uppercase().into());
        }
        told
    }

    /// The menu a press opened, and the one a row of it opened.
    fn rows(&mut self, at: usize, list: bool) -> Vec<Value> {
        self.worked();
        let mut told = Vec::new();
        for at in [at, at % 3] {
            let Some(menu) = &self.on.window.hands.app.menu else { break };
            let foot = menu.rows.len().saturating_sub(1);
            told.push(self.on.menu(if list { at.min(foot) } else { at }));
            self.worked();
        }
        told
    }

    /// Where the window in front stands on the page.
    fn front(&mut self) -> DeskRect {
        self.world(|world| {
            let desk = &world.desk;
            let front = desk.desk.front.as_deref().and_then(|app| desk.desk.window(app)).expect("a window");
            front.rect(&desk.area).expect("a place")
        })
    }

    fn hand(&mut self, at: (f32, f32), how: &str) {
        let button = if how == "right" { Button::Secondary } else { Button::Primary };
        self.on.window.point(at);
        for _ in 0..if how == "double" { 2 } else { 1 } {
            self.on.window.hands.dispatch(Input::Pressed(at.0, at.1, button, false));
            self.on.window.hands.clock += 40;
            self.on.window.hands.dispatch(Input::Released(at.0, at.1, button));
            self.on.window.hands.clock += 40;
        }
        self.on.window.hands.clock += 1_000;
        self.on.window.hands.dispatch(Input::Left);
        self.on.window.settled();
    }

    /// The bar of the window in front, near its left end.
    fn bar(&mut self) -> (f32, f32) {
        let r = self.front();
        (r.x as f32 + 14.0, r.y as f32 + 16.0 + BAR)
    }

    /// What is named by the moment it was made, by the order it was met in; a moment and how long a run took, left out.
    fn plain_words(&mut self, said: &str) -> String {
        // What a file's going is said as is this app's own.
        let said = &unbroken(&said.replace(" is deleted. Its runs", " goes from this world. Its runs"));
        let mut out = String::new();
        let mut rest = said.as_str();
        let mut before = ' ';
        while let Some(letter) = rest.chars().next() {
            let word = |c: char| c.is_alphanumeric() || c == '_';
            let edge = !word(before);
            if let Some(len) = moment(rest, edge) {
                let id = &rest[..len];
                let at = self.ids.iter().position(|own| own == id).unwrap_or_else(|| {
                    self.ids.push(id.to_string());
                    self.ids.len() - 1
                });
                out += &format!("{letter}<{}>", at + 1);
                before = 'a';
                rest = &rest[len..];
            } else if edge && let Some(len) = clock(rest) {
                out += "<clock>";
                before = '0';
                rest = &rest[len..];
            } else if edge && let Some(len) = took(rest) {
                out += "<n> ms";
                before = 's';
                rest = &rest[len..];
            } else {
                out.push(letter);
                before = letter;
                rest = &rest[letter.len_utf8()..];
            }
        }
        out
    }

    fn plain(&mut self, of: Value) -> Value {
        match of {
            Value::Number(n) if n.as_f64().is_some_and(|n| n > 1e12) => "<then>".into(),
            Value::String(said) => self.plain_words(&said).into(),
            Value::Array(all) => all.into_iter().map(|v| self.plain(v)).collect(),
            Value::Object(all) => {
                let one = |(k, v): (String, Value)| {
                    let v = if k == "ms" { "<ms>".into() } else { self.plain(v) };
                    (k, v)
                };
                all.into_iter().map(one).collect::<Map<_, _>>().into()
            }
            other => other,
        }
    }

    /// Every file of the worlds but the desk, which is kept a moment after it changes.
    fn files(&mut self) -> Map<String, Value> {
        fn under(folder: &Path, root: &Path, all: &mut Vec<(String, String)>) {
            for entry in fs::read_dir(folder).into_iter().flatten() {
                let path = entry.expect("a file").path();
                if path.is_dir() {
                    under(&path, root, all);
                } else if path.file_name().is_some_and(|name| name != "desk.json") {
                    let name = path.strip_prefix(root).expect("under it").to_str().expect("a name").replace('\\', "/");
                    all.push((name, fs::read_to_string(&path).expect("words")));
                }
            }
        }
        let root = self.on.window.dir.path().join("data").join("world");
        let mut all = Vec::new();
        under(&root, &root, &mut all);
        all.sort();
        let mut out = Map::new();
        for (name, text) in all {
            let name = self.plain_words(&name);
            let read = |text: &str| serde_json::from_str::<Value>(text).expect("JSON");
            let own = match name.rsplit('.').next() {
                Some("json") => self.plain(read(&text)),
                Some("jsonl") => text.lines().filter(|l| !l.is_empty()).map(|l| self.plain(read(l))).collect(),
                _ => self.plain_words(&text).into(),
            };
            out.insert(name, own);
        }
        out
    }
}

/// What a script's own engine says of a mistake is the engine's: its kind and its place alone.
fn unbroken(said: &str) -> String {
    let line = |line: &str| {
        let kinds = ["ReferenceError", "TypeError", "SyntaxError"];
        let own = kinds.iter().find_map(|kind| {
            let at = line.find(&format!("{kind}: "))? + kind.len();
            let from = at
                + line[at..].match_indices(" (").map(|(from, _)| from).find(|from| {
                    let place = &line[at + from + 2..];
                    place.split_once(')').is_some_and(|(place, _)| place.contains(", line ") && !place.contains('('))
                })?;
            Some(format!("{}{}", &line[..at], &line[from..]))
        });
        own.unwrap_or_else(|| line.to_string())
    };
    said.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

fn run(of: &str, is: impl Fn(char) -> bool) -> usize {
    of.chars().take_while(|c| is(*c)).map(char::len_utf8).sum()
}

fn figure(c: char) -> bool {
    c.is_ascii_digit()
}

fn plain(c: char) -> bool {
    c.is_ascii_digit() || c.is_ascii_lowercase()
}

/// `b\d+-[0-9a-z]{3,}|\bw[mn][0-9a-z]{7}\b|[/@]\d{10,}`. A world's name is `w` and its moment in base 36, which begins with an m or an
/// n until 2029 and may have no figure in it.
fn moment(of: &str, edge: bool) -> Option<usize> {
    if let Some(rest) = of.strip_prefix('b') {
        let n = run(rest, figure);
        let id = rest[n..].strip_prefix('-').map(|rest| run(rest, plain));
        if let Some(id) = id.filter(|id| n > 0 && *id >= 3) {
            return Some(1 + n + 1 + id);
        }
    }
    if edge && (of.starts_with("wm") || of.starts_with("wn")) {
        let len = run(of, plain);
        let after = of[len..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if after && len == 9 {
            return Some(len);
        }
    }
    let n = run(of.strip_prefix(['/', '@'])?, figure);
    (n >= 10).then_some(1 + n)
}

/// `\b\d\d:\d\d\b`.
fn clock(of: &str) -> Option<usize> {
    let b = of.as_bytes();
    let digits = b.len() >= 5 && b[2] == b':' && [0, 1, 3, 4].iter().all(|at| b[*at].is_ascii_digit());
    let after = of.get(5..)?.chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_');
    (digits && after).then_some(5)
}

/// `\b\d+ ms\b`, and `\b\d+\.\d s\b`, which is how a second and more is said.
fn took(of: &str) -> Option<usize> {
    let n = run(of, figure);
    let tenths = of[n..].strip_prefix('.').filter(|rest| run(rest, figure) == 1).map(|_| n + 2);
    let (n, unit) = tenths.filter(|n| of[*n..].starts_with(" s")).map_or((n, " ms"), |n| (n, " s"));
    let rest = of[n..].strip_prefix(unit)?;
    let after = rest.chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_');
    (n > 0 && after).then_some(n + unit.len())
}

impl Plays for Played {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        self.worked();
        // Of a page's picture only what is in it: Kotlin's lists make no more.
        let page = &self.on.window.hands.page;
        let pictures = self.on.presses("world:browser:picture:");
        let within = pictures.iter().flat_map(|name| page.part(name).expect("a picture").readings());
        let cut: Vec<String> = within.filter(|r| r.bounds.height == 0).map(|r| r.value).collect();
        let said = self.on.words_but(|r| r.bounds.height == 0 && cut.contains(&r.value));
        let words: Vec<String> = said.iter().map(|w| self.plain_words(w)).collect();
        let presses: String = self.others().iter().map(|(_, on, _)| if *on { '1' } else { '0' }).collect();
        let desk = self.world(|world| desk_codec::encode(&world.desk.desk).expect("its text"));
        let desk = self.plain(serde_json::from_str(&desk).expect("JSON"));
        let files = self.files();
        let pinned = self.on.window.hands.app.settings().world.pinned.clone();
        let open = self.world(|world| {
            let desk = &world.desk;
            json!([
                world.open.as_ref().map(|w| w.title.clone()),
                world.editor_path,
                world.edited,
                desk.selected_icon,
                desk.launcher_open,
                desk.tray_open,
                pinned
            ])
        });
        let all = json!({"words": words, "presses": presses, "desk": desk, "files": files, "open": open});
        all.as_object().expect("a state").clone()
    }

    fn played(&mut self, step: &Value, _: &Value) -> Value {
        // A notice goes in its own time, which is another by each app's clock: here before the next step.
        self.world(|world| world.desk.notices = world.desk.notices.dismiss());
        self.on.window.settled();
        let answer = self.play(step);
        // The window copies what it is asked to, and says so.
        for ask in std::mem::take(&mut self.on.window.hands.app.asked) {
            if let Ask::Copy { said, .. } = ask {
                self.on.window.hands.app.note(said);
            }
        }
        answer
    }

    fn play(&mut self, step: &Value) -> Value {
        match step[0].as_str().expect("a step") {
            "press" => {
                let (name, ..) = self.others()[place(&step[1])].clone();
                let words = self.on.words_in(&name);
                self.on.press(&name);
                let list = words.len() == 1 && words[0].ends_with('\u{2026}');
                let mut rows = self.rows(place(&step[2]), list);
                // A value's list says no more of the one chosen than of the others.
                for row in rows.iter_mut().filter(|_| list).flat_map(|rows| rows.as_array_mut().expect("rows")) {
                    *row = row.as_str().expect("words").trim_start_matches("* ").into();
                }
                return [vec![words.into()], rows, self.went()].concat().into();
            }
            "write" => {
                let fields: Vec<String> = self.all().into_iter().filter(|one| one.1).map(|one| one.0).collect();
                self.on.write(&fields[place(&step[1])], step[2].as_str().expect("words"));
                if step[3] == true {
                    self.on.window.key("enter");
                }
                // Over the desktop, Escape would put away what the field stands in.
                let over = self.world(|w| w.desk.launcher_open) || self.on.window.hands.app.dialog_open();
                let hands = &self.on.window.hands;
                if hands.shell.field(&hands.app).is_some() && !over {
                    self.on.window.key("escape");
                }
                self.worked();
                return self.went().into();
            }
            "key" => {
                self.on.window.hands.app.run(action(step[1].as_str().expect("a key")));
                return self.went().into();
            }
            "icon" => {
                let at = self.on.window.at(&format!("world:icon:{}", step[1].as_str().expect("an app")));
                self.hand(at, step[2].as_str().expect("a way"));
                return [self.rows(place(&step[3]), false), self.went()].concat().into();
            }
            "bar" => {
                let at = self.bar();
                self.hand(at, step[1].as_str().expect("a way"));
                return [self.rows(place(&step[2]), false), self.went()].concat().into();
            }
            "drag" => {
                let from = self.bar();
                let by = [1, 2].map(|at| step[at].as_i64().expect("a way") as f32);
                self.on.window.point(from);
                self.on.window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
                for part in [0.5, 1.0] {
                    self.on.window.point((from.0 + by[0] * part, from.1 + by[1] * part));
                }
                let to = (from.0 + by[0], from.1 + by[1]);
                self.on.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
                self.on.window.hands.clock += 1_000;
                // Away from the window's edge, where the index comes out.
                self.on.window.point((960.0, 20.0));
                self.on.window.hands.dispatch(Input::Left);
            }
            "file" => {
                let at = self.on.window.at(&format!("world:file:{}", step[1].as_str().expect("a file")));
                self.hand(at, step[2].as_str().expect("a way"));
                return [self.rows(place(&step[3]), false), self.went()].concat().into();
            }
            "back" => self.on.window.key("escape"),
            "away" => self.away(),
            "wrote" => {
                let [path, text] = [1, 2].map(|at| step[at].as_str().expect("words"));
                self.on.window.hands.app.with(|w: &mut Worlds, app| w.write(app, path, text, YOU)).expect("written");
            }
            other => panic!("no such step: {other}"),
        }
        let went = self.went();
        if went.is_empty() { Value::Null } else { went.into() }
    }
}

#[test]
fn a_world_is_looked_into_as_on_kotlin_s_page() {
    let asked = Asked::read("world");
    let told: Vec<String> =
        asked.scripts.iter().filter_map(|script| difference(&mut Played::of(&asked, script), script)).collect();
    assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
}
