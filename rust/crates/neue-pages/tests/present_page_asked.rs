//! What a person's steps on Present do, held to Kotlin's own answers (`fixtures/pages/present.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here, in the library and in the editor, and after each step
//! everything the page says, what of it can be pressed, and the presentation as it stands must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

use neue_pages_common as common;

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::steps::{Asked, Plays, Steps, by_fingers, difference, place};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::present::{modules, present_codec};
use neue_pages::menus::Ask;
use neue_pages::present::holder::Presentations;
use neue_pages::present::takes;
use neue_pages::shell::PageId;
use serde_json::{Map, Value, json};

/// What the names of the editor's presses begin with, and of the page's before one is open.
const OWN: [&str; 1] = ["present:"];
/// The names of what is pressed in a dialog.
const DIALOGS: [&str; 9] = [
    "colour:",
    "present:asked:",
    "present:foot:",
    "presentnew:",
    "present:ask:",
    "present:cards:",
    "present:frame:",
    "present:working:",
    "present:wrong:",
];

/// What the dialogs over the editor are called.
const TITLES: [&str; 12] = [
    "New deck profile",
    "Profile slide",
    "Presentation check",
    "Add a card",
    "Add cards",
    "Choose the cards",
    "Card choices",
    "Frame picture",
    "Restyle",
    "Camera and microphone",
    "Check the profile",
    "Make the deck slides again?",
];

const WRONG: [&str; 1] = ["present:wrong:"];

struct Played {
    on: Steps,
    ids: Vec<String>,
}

fn action(name: &str) -> DeskAction {
    DeskAction::ENTRIES.iter().copied().find(|a| a.name() == name).unwrap_or_else(|| panic!("no action called {name}"))
}

/// Whether chance named it.
fn made(id: &str) -> bool {
    id.len() == 9
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

impl Played {
    fn of(asked: &Asked, script: &Value) -> Self {
        // Places in Settings as Kotlin says them, whose words these are (B950).
        neue_pages::places::as_the_studio(true);
        let mut on = Steps::of(asked, script, 3048, ["06", "Present"], |app| {
            let root = app.folder.as_ref().expect("a folder").file_path("present").expect("a folder");
            fs::create_dir_all(&root).expect("a folder");
            for p in asked.all["kept"].as_array().expect("presentations") {
                let name = format!("{}.json", p["id"].as_str().expect("an id"));
                fs::write(root.join(name), p.to_string()).expect("kept");
            }
        });
        on.window.hands.app.update_settings(|s| s.ai.enabled = false);
        // A desk can record.
        takes::recorded_with(&mut on.window.hands.app, Arc::new(common::takes::MadeUp::default()));
        on.window.go(PageId::Present);
        let mut own = Played { on, ids: Vec::new() };
        own.worked();
        if let Some(at) = script["open"].as_i64() {
            let id = asked.all["kept"][usize::try_from(at).expect("a place")]["id"].as_str().expect("an id");
            own.on.window.hands.app.with(|present: &mut Presentations, _| {
                let p = present.library.iter().find(|p| p.id == id).expect("kept").clone();
                present.open_it(&p);
            });
            own.worked();
        }
        own
    }

    fn present(&self) -> &Presentations {
        self.on.window.hands.app.held::<Presentations>().expect("Present")
    }

    fn worked(&mut self) {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            self.on.window.settled();
            let present = self.present();
            if present.loaded
                && present.job.is_none()
                && present.made.is_none()
                && !self.on.window.says("Checking slides")
            {
                return self.on.window.settled();
            }
            assert!(Instant::now() < until, "Present never ended what it was at");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Everything there is to press but the fields, and whether it can be now; while a dialog is open, what is in it.
    fn others(&self) -> Vec<(String, bool, [f32; 4])> {
        let all = self.on.window.hands.page.presses();
        // What went wrong is said over the dialog it was asked in.
        let over = all.iter().any(|(press, _)| press.name.starts_with(WRONG[0]));
        let of: &[&str] = match self.on.window.hands.app.dialog_open() {
            true if over => &WRONG,
            true => &DIALOGS,
            false => &OWN,
        };
        let all = all.into_iter().filter(|(press, _)| !press.text && of.iter().any(|of| press.name.starts_with(of)));
        // A figure is dragged, which is no press; the words over the notes only say more.
        let figure = |press: &neue_kit::press::Press| press.handed && press.name.starts_with("present:prop:");
        let more = ["present:canvas", "present:notes:tip"];
        let all = all.filter(|(press, _)| !figure(press) && !more.contains(&press.name.as_str()));
        let mut all: Vec<(String, bool, [f32; 4])> =
            all.map(|(press, at)| (press.name.clone(), !press.off, at)).collect();
        // The two words of a switch are one press in Kotlin.
        all.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.2 = [a.2[0].min(b.2[0]), a.2[1].min(b.2[1]), a.2[2].max(b.2[2]), a.2[3].max(b.2[3])];
            }
            same
        });
        all
    }

    fn fields(&self) -> Vec<String> {
        let of: &[&str] = if self.on.window.hands.app.dialog_open() { &DIALOGS } else { &OWN };
        let all = self.on.window.hands.page.presses().into_iter();
        let all = all.filter(|(press, _)| press.text && of.iter().any(|of| press.name.starts_with(of)));
        all.map(|(press, _)| press.name.clone()).collect()
    }

    /// The `at`th row of the menu a press opened, or its last, chosen; not the one that asks the system for a file. What its rows
    /// say.
    fn chosen(&mut self, at: usize) -> Option<Value> {
        let menu = self.on.window.hands.app.menu.as_ref()?;
        let at = at.min(menu.rows.len() - 1);
        let file = menu.rows[at].entry.label == "Picture";
        let said = self.on.menu(if file { at - 1 } else { at });
        let said = said.as_array().expect("rows").iter().map(|row| row.as_str().expect("words"));
        Some(said.map(|row| row.trim_start_matches("* ").to_string()).collect::<Vec<_>>().into())
    }

    fn away(&mut self) {
        self.on.window.go(PageId::Builder);
        self.on.window.go(PageId::Present);
        self.worked();
    }

    /// What a press started that is not the page's, put away at once.
    fn went(&mut self) -> Vec<Value> {
        self.on.window.settled();
        let mut told = Vec::new();
        self.on.window.hands.app.with(|present: &mut Presentations, _| {
            if let Some(playing) = &mut present.playing {
                told.push(format!("playing {} {}", playing.cursor.slide, playing.rehearse).into());
                playing.rehearse = false;
            }
        });
        if !told.is_empty() {
            self.on.window.key("escape");
        }
        self.on.window.settled();
        if self.on.window.hands.shell.page() != PageId::Present {
            told.push("away".into());
            self.away();
        }
        told
    }

    /// The same names where they are said.
    fn named(&self, words: &str) -> String {
        let all = self.ids.iter().enumerate();
        all.fold(words.to_string(), |said, (at, id)| said.replace(id, &format!("{}<{}>", &id[..1], at + 1)))
    }

    /// What the app named by chance, called by the order it was met in, and when it was, left out.
    fn plain(&mut self, of: Value, key: &str) -> Value {
        match of {
            Value::Number(_) if key.ends_with("At") => "<now>".into(),
            Value::String(id) if id.len() > 9 && id.as_bytes()[9] == b'-' && made(&id[..9]) => {
                let own = self.plain(id[..9].into(), "");
                format!("{}{}", own.as_str().expect("a name"), &id[9..]).into()
            }
            Value::String(id) if made(&id) => {
                let at = self.ids.iter().position(|own| *own == id).unwrap_or_else(|| {
                    self.ids.push(id.clone());
                    self.ids.len() - 1
                });
                format!("{}<{}>", &id[..1], at + 1).into()
            }
            Value::Array(all) => all.into_iter().map(|v| self.plain(v, "")).collect(),
            Value::Object(all) => {
                all.into_iter().map(|(k, v)| (k.clone(), self.plain(v, &k))).collect::<Map<_, _>>().into()
            }
            other => other,
        }
    }
}

/// The day it was, which is another each time.
fn dayless(words: &str) -> String {
    let parts: Vec<&str> = words.split(' ').collect();
    let day = |a: &str, b: &str| {
        !a.is_empty()
            && a.len() < 3
            && a.bytes().all(|b| b.is_ascii_digit())
            && b.len() == 3
            && b.starts_with(|c: char| c.is_ascii_uppercase())
    };
    match parts.windows(2).position(|two| day(two[0], two[1])) {
        Some(at) => [&parts[..at], &["<day>"], &parts[at + 2..]].concat().join(" "),
        None => words.to_string(),
    }
}

impl Plays for Played {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        self.worked();
        // Kept at once, where the app waits a little.
        self.on.window.hands.app.with(|present: &mut Presentations, _| present.flush_now());
        self.worked();
        let open = self.present().open().cloned();
        let talk = open.as_ref().map_or_else(
            || Value::from(""),
            |p| serde_json::from_str(&present_codec::encode(p).expect("its text")).expect("JSON"),
        );
        let talk = self.plain(talk, "");
        let mut words: Vec<String> = self.on.words().iter().map(|w| self.named(&dayless(w))).collect();
        // A card called by its name over its own picture is said once.
        words.dedup_by(|b, a| a == b && a.starts_with('['));
        // The cards on the slides are the slides' own, and drawn; those of the page stand under a dialog.
        let title = |w: &String| {
            TITLES.contains(&w.as_str())
                || w.ends_with('?') && w.starts_with("Delete ")
                || modules::ALL.iter().any(|m| modules::name(m) == w)
        };
        let page = if self.on.window.hands.app.dialog_open() {
            words.iter().position(title).unwrap_or(0)
        } else {
            words.len()
        };
        // A slide shown in a dialog says no more of its cards than one on the page.
        let page = if words.get(page).is_some_and(|w| w == "Profile slide") { words.len() } else { page };
        let mut at = 0..;
        words.retain(|w| at.next().expect("a place") >= page || !w.starts_with('['));
        let presses: String = self.others().iter().map(|(_, on, _)| if *on { '1' } else { '0' }).collect();
        let present = self.present();
        let slides: Vec<&String> = open.iter().flat_map(|p| &p.slides).map(|s| &s.id).collect();
        let slide = present.slide();
        let elements: Vec<&String> = slide.iter().flat_map(|s| &s.elements).map(|e| &e.id).collect();
        let at = |all: &[&String], id: &String| {
            all.iter().position(|own| *own == id).map_or(-1, |at| i64::try_from(at).expect("few"))
        };
        let sorted = |mut all: Vec<i64>| {
            all.sort_unstable();
            all
        };
        let tab = format!("{:?}", present.tab).to_uppercase();
        let view = json!([
            slide.map_or(-1, |s| at(&slides, &s.id)),
            sorted(present.selection.iter().map(|id| at(&elements, id)).collect()),
            sorted(present.picked.iter().map(|id| at(&slides, id)).collect()),
            tab,
            present.camera_picked,
            present.sorter_focused,
            present.zoom.zoom,
            present.clipboard.len(),
            present.clipboard_slides.len()
        ]);
        let library: Vec<Value> = present.library.iter().map(|p| json!([p.name, p.slides.len()])).collect();
        let all = json!({"words": words, "presses": presses, "talk": talk, "library": library, "view": view});
        all.as_object().expect("a state").clone()
    }

    fn play(&mut self, step: &Value) -> Value {
        match step[0].as_str().expect("a step") {
            "press" => {
                let (name, _, at) = self.others()[place(&step[1])].clone();
                // Cut off by a phone's edge, or over what is, it is read by its name; the words of a switch have one name.
                let alone = self.on.presses(&name).iter().filter(|own| **own == name).count() == 1;
                let alone = alone && self.on.phone();
                let mut words = if alone { self.on.words_in(&name) } else { self.on.words_at(at) };
                if !self.on.window.hands.app.dialog_open() {
                    words.retain(|w| !w.starts_with('['));
                }
                words.dedup_by(|b, a| a == b && a.starts_with('['));
                // A build's number stands before its press in Kotlin, and in it here.
                if name.starts_with("present:prop:") && words.len() > 1 && words[0].bytes().all(|b| b.is_ascii_digit())
                {
                    words.remove(0);
                }
                // A colour says nothing, and lies over the page's words.
                if ["colour:token:", "colour:ready:", "colour:none"].iter().any(|of| name.starts_with(of)) {
                    words.clear();
                }
                self.on.press(&name);
                let at = place(&step[2]);
                let rows = self.chosen(at).unwrap_or_default();
                // On a phone a row of More's opens another menu.
                let more: Vec<Value> = self.chosen(at % 3).into_iter().collect();
                return [vec![words.into(), rows], more, self.went()].concat().into();
            }
            "write" => {
                let name = self.fields()[place(&step[1])].clone();
                self.on.write(&name, step[2].as_str().expect("words"));
                if !self.on.window.hands.app.dialog_open() {
                    self.on.window.key("escape");
                }
            }
            "key" => {
                self.on.window.hands.app.run(action(step[1].as_str().expect("a key")));
                return self.went().into();
            }
            "picks" => {
                let picks: Vec<usize> = step[1].as_array().expect("places").iter().map(place).collect();
                self.on.window.hands.app.with(|present: &mut Presentations, _| {
                    let all: Vec<String> =
                        present.slide().expect("a slide").elements.iter().map(|e| e.id.clone()).collect();
                    present.selection = Vec::new();
                    for id in picks.into_iter().filter_map(|at| all.get(at)) {
                        if !present.selection.contains(id) {
                            present.selection.push(id.clone());
                        }
                    }
                });
            }
            "back" => self.on.window.key("escape"),
            "away" => self.away(),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }

    fn played(&mut self, step: &Value, _: &Value) -> Value {
        let answer = self.play(step);
        self.worked();
        // The window copies what it is asked to, and says so.
        for ask in std::mem::take(&mut self.on.window.hands.app.asked) {
            if let Ask::Copy { said, .. } = ask {
                self.on.window.hands.app.note(said);
            }
        }
        answer
    }
}

#[test]
fn a_talk_is_made_as_on_kotlin_s_page() {
    let asked = Asked::read("present");
    let told: Vec<String> =
        asked.scripts.iter().filter_map(|script| difference(&mut Played::of(&asked, script), script)).collect();
    assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
}

#[test]
fn on_a_phone_of_its_real_height_a_finger_reaches_all_of_it() {
    let asked = Asked::read("present");
    // Lower than a finger is given in both apps (B1052, B1053).
    by_fingers(
        &asked,
        &["present:name ", "present:section:", "present:notes:tip ", "present:notes ", "present:prop:"],
        |script| Played::of(&asked, script),
    );
}
