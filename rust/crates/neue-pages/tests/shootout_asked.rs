//! What a person's steps on Shootout do, held to Kotlin's own answers (`fixtures/pages/shootout.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here, and after each step everything the page says, what of it
//! can be pressed, what is on show and every hand as it is kept must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

use neue_pages_common as common;

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use common::steps::{Asked, Plays, Steps, by_fingers, difference, named_keys, number, place};
use neue_core::input::desk_shortcuts::{self, DeskAction};
use neue_core::model::deck::DeckSection;
use neue_pages::library;
use neue_pages::shell::PageId;
use neue_pages::shootout::Shootouts;
use neue_pages::webs::Webs;
use neue_store::decks;
use serde_json::{Map, Value, json};

thread_local! {
    /// The moment it is, which only a script's steps move.
    static NOW: Cell<i64> = const { Cell::new(0) };
}

fn now() -> i64 {
    NOW.get()
}

fn passes(ms: i64) {
    NOW.set(NOW.get() + ms);
}

/// What each key of the hands does, as the script says it.
const KEYS: [(&str, &str, DeskAction); 19] = [
    ("1", "ANSWER_1", DeskAction::ShootoutAnswer1),
    ("2", "ANSWER_2", DeskAction::ShootoutAnswer2),
    ("3", "ANSWER_3", DeskAction::ShootoutAnswer3),
    ("4", "ANSWER_4", DeskAction::ShootoutAnswer4),
    ("5", "ANSWER_5", DeskAction::ShootoutAnswer5),
    ("L", "LEFT", DeskAction::ShootoutLeft),
    ("R", "RIGHT", DeskAction::ShootoutRight),
    ("D", "DRAW_MINE", DeskAction::ShootoutDrawMine),
    ("E", "DRAW_THEIRS", DeskAction::ShootoutDrawTheirs),
    ("B", "TAG_BRICKED", DeskAction::ShootoutTagBricked),
    ("I", "TAG_INTERRUPTED", DeskAction::ShootoutTagInterrupted),
    ("O", "TAG_OUT_RESOURCED", DeskAction::ShootoutTagOutResourced),
    ("T", "TAG_THEY_BRICKED", DeskAction::ShootoutTagTheyBricked),
    ("C", "DECIDING", DeskAction::ShootoutDeciding),
    ("done", "START", DeskAction::ShootoutStart),
    ("", "START", DeskAction::ShootoutStart),
    ("", "STOP", DeskAction::ShootoutStop),
    ("", "RESULTS", DeskAction::ShootoutResults),
    ("", "ACCEPT", DeskAction::ShootoutAccept),
];

/// What each dialog's presses begin with.
const DIALOGS: [&str; 5] = ["trials:", "writeup:", "chooser:", "trust:", "rubric:"];
/// The values that are a menu's.
const MENUS: [&str; 8] = [
    "shootout:deck",
    "shootout:opponent",
    "shootout:hands",
    "shootout:one",
    "shootout:by-code",
    "versus:turn",
    "trust:bar",
    "trust:sure",
];

struct Played<'a> {
    asked: &'a Asked,
    on: Steps,
}

impl<'a> Played<'a> {
    fn of(asked: &'a Asked, script: &Value) -> Self {
        let began = asked.all["began"].as_i64().expect("a moment");
        NOW.set(began);
        let mut on = Steps::of(asked, script, 6048, ["09", "Shootout"], |app| {
            let library = app.library.as_deref().expect("a library");
            for (at, (name, deck, extended)) in asked.decks.iter().enumerate() {
                passes(1);
                decks::save(library, &format!("deck-{at}"), name, deck, extended.as_ref(), "", now()).expect("saved");
            }
        });
        let app = &mut on.window.hands.app;
        app.update_settings(|s| s.ai.enabled = script["ai"] == true);
        app.with(|s: &mut Shootouts, _| s.clock = now);
        on.window.go(PageId::Shootout);
        let mut own = Played { asked, on };
        own.worked();
        own
    }

    /// What the page works on off the frame thread, done and drawn.
    fn worked(&mut self) {
        self.on.window.settled();
        self.on.window.hands.app.with(|s: &mut Shootouts, app| s.settle(app));
        self.on.window.settled();
    }

    /// Everything there is to press but the fields, and whether it can be now; while a dialog is open, what is in it.
    fn others(&self) -> Vec<(String, bool, [f32; 4])> {
        let all = self.on.window.hands.page.presses();
        let dialog = self.on.window.hands.app.dialog_open();
        // A card that is only read is no press in Kotlin, nor is one of a hand that is chosen whole.
        let read = |name: &str| {
            let mut card = name.strip_prefix("shootout:card:").into_iter().flat_map(|rest| rest.split(':'));
            card.nth(2).is_some_and(|does| does != "m")
        };
        let of: &[&str] = if dialog { &DIALOGS } else { &["shootout:", "versus:"] };
        let own = |name: &str| of.iter().any(|of| name.starts_with(of)) && !read(name);
        // The two words of the switch are one press in Kotlin.
        let all =
            all.into_iter().filter(|(press, _)| !press.text && own(&press.name) && press.name != "trust:solo:off");
        all.map(|(press, at)| (press.name.clone(), !press.off, at)).collect()
    }

    /// The words on the press `name`, which stands `at`.
    fn says(&self, name: &str, at: [f32; 4]) -> Vec<String> {
        // Two may be called the same, a number and its plot: by where it is.
        let mut words = if name.starts_with("trials:") {
            // Over the page, whose own words are where it stands too.
            self.on.words_in(name)
        } else {
            self.on.words_at(at)
        };
        // A mark over a card is beside it in Kotlin, not in it.
        if name.starts_with("shootout:card:") {
            words.truncate(1);
        }
        words
    }

    fn away(&mut self, does: impl FnOnce(&mut Self)) {
        self.on.window.go(PageId::Builder);
        does(self);
        self.on.window.go(PageId::Shootout);
        self.worked();
    }

    fn does(&mut self, key: &str) {
        if key == "back" {
            self.on.window.key("escape");
        } else {
            let (_, _, action) = KEYS.iter().find(|(own, ..)| *own == key).expect("a key");
            self.on.window.hands.app.run(*action);
        }
        self.worked();
    }

    /// Where a press led, and back at once.
    fn went(&mut self) -> Vec<Value> {
        self.worked();
        let asked = self.on.window.has("unsaved:discard");
        if asked {
            self.on.press("unsaved:discard");
        }
        let page = self.on.window.hands.shell.page();
        if page == PageId::Shootout {
            return Vec::new();
        }
        let deck = self.on.window.hands.app.builder.deck_id.clone().map(|id| self.on.met(&id));
        let ask = self.on.window.hands.app.with(|webs: &mut Webs, _| std::mem::take(&mut webs.asked));
        let mut told =
            vec![format!("{page:?}").to_uppercase().into(), json!(deck), json!(ask.deck), json!(ask.against)];
        self.away(|_| ());
        told.extend(asked.then(|| "asked".into()));
        told
    }

    /// Every file of the hands, by its name.
    fn files(&self) -> Vec<(String, Value)> {
        fn under(folder: &Path, root: &Path, all: &mut Vec<(String, Value)>) {
            for entry in fs::read_dir(folder).into_iter().flatten() {
                let path = entry.expect("a file").path();
                if path.is_dir() {
                    under(&path, root, all);
                } else {
                    let name = path.strip_prefix(root).expect("under it").to_str().expect("a name").replace('\\', "/");
                    let text = fs::read_to_string(&path).expect("words");
                    all.push((name, serde_json::from_str(&text).expect("JSON")));
                }
            }
        }
        let root = self.on.window.dir.path().join("data").join("shootout");
        let mut all = Vec::new();
        under(&root, &root, &mut all);
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    }
}

/// A moment in the list of hands, said where the computer stands: `3 Oct, 23:46`.
fn moment(words: &str) -> bool {
    let Some((day, time)) = words.split_once(", ") else { return false };
    let Some((day, month)) = day.split_once(' ') else { return false };
    let figures = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    figures(day) && month.len() == 3 && time.split_once(':').is_some_and(|(h, m)| figures(h) && figures(m))
}

/// How little chance the fit gave the answer, to nine figures: the last ones are the computer's own.
fn near(trial: &Value) -> Value {
    let mut trial = trial.clone();
    if let Some(chance) = trial.get_mut("surprised") {
        *chance = format!("{:.8e}", chance.as_f64().expect("a chance")).parse::<f64>().expect("a number").into();
    }
    trial
}

impl Plays for Played<'_> {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        self.worked();
        let mut words = self.on.words();
        // The Rust app's own sentence over what Kotlin's says (IMPROVEMENTS 118).
        words.retain(|w| !w.ends_with(" that is still a guess.") && !w.starts_with("No card stands out yet after "));
        words.iter_mut().filter(|w| moment(w)).for_each(|w| *w = "<then>".into());
        let presses: String = self.others().iter().map(|(_, on, _)| if *on { '1' } else { '0' }).collect();
        let s = self.on.window.hands.app.held::<Shootouts>().expect("Shootout");
        let view = [format!("{:?}", s.view).to_uppercase(), format!("{:?}", s.versus.phase).to_uppercase()];
        let (mut games, mut kept) = (Vec::new(), Map::new());
        for (name, mut file) in self.files() {
            let trials = file.as_object_mut().expect("a log").remove("trials").unwrap_or_default();
            games.extend(trials.as_array().into_iter().flatten().map(|trial| json!([name, near(trial)])));
            kept.insert(name, file);
        }
        let all = json!({"words": words, "presses": presses, "view": view, "games": games, "kept": kept});
        all.as_object().expect("a state").clone()
    }

    fn play(&mut self, step: &Value) -> Value {
        passes(1_000);
        let deck = |at: usize| format!("deck-{}", step[at]);
        match step[0].as_str().expect("a step") {
            "press" => {
                let (name, _, at) = self.others()[place(&step[1])].clone();
                let mut words = self.says(&name, at);
                if name == "trust:solo:on" {
                    words = vec!["On".into(), "Off".into()];
                    let ways = self.on.presses("trust:solo:");
                    let off =
                        ways.iter().find(|name| self.on.window.does(name).iter().any(|said| said.contains("Turn")));
                    self.on.press(&off.expect("one of the two").clone());
                } else {
                    self.on.press(&name);
                }
                let words = if at[3] - at[1] < 1.0 { Value::Null } else { words.into() };
                return [vec![words], self.went()].concat().into();
            }
            "write" => {
                let fields = self.on.window.hands.page.presses();
                let fields: Vec<String> =
                    fields.iter().filter(|(press, _)| press.text).map(|(press, _)| press.name.clone()).collect();
                self.on.write(&fields[place(&step[1])], step[2].as_str().expect("words"));
                // A dialog's Escape would close it.
                if !fields[place(&step[1])].starts_with("chooser:") {
                    self.on.window.key("escape");
                }
            }
            "menu" => {
                let menus = self.others().into_iter().filter(|(name, ..)| MENUS.contains(&name.as_str()));
                let mut names = menus.map(|(name, ..)| name);
                let name = names
                    .nth(place(&step[1]))
                    .unwrap_or_else(|| panic!("no such menu, {step}, on {:?}", self.on.words()));
                self.on.press(&name);
                let rows = self.on.window.hands.app.menu.as_ref().expect("a menu").rows.len();
                let said = self.on.menu(place(&step[2]).min(rows - 1));
                let said = said.as_array().expect("rows").iter().map(|row| row.as_str().expect("words"));
                return said.map(|row| row.trim_start_matches("* ").to_string()).collect::<Vec<_>>().into();
            }
            "key" => {
                let name = step[1].as_str().and_then(|name| name.strip_prefix("SHOOTOUT_")).expect("a key");
                let (_, _, action) = KEYS.iter().find(|(_, own, _)| *own == name).expect("a key");
                self.on.window.hands.app.run(*action);
            }
            key @ ("back" | "done") => self.does(key),
            "waits" => passes(step[1].as_i64().expect("a while")),
            "undo" => self.on.undo(place(&step[1])),
            "away" => self.away(|_| ()),
            "opens" => self.away(|own| {
                library::open_kept(&mut own.on.window.hands.app, &deck(1));
                own.on.window.settled();
                if own.on.window.has("unsaved:discard") {
                    own.on.press("unsaved:discard");
                }
            }),
            "loses" => self.away(|own| {
                let state = &mut own.on.window.hands.app.builder;
                let card = state.cards.by_id(state.deck.main[place(&step[1])]).cloned().expect("a card");
                state.remove_at(&card, DeckSection::Main, number(&step[1]));
            }),
            "saves" => self.away(|own| library::save_builder(&mut own.on.window.hands.app).expect("saved")),
            "plans" => {
                let siding = &self.asked.sidings[place(&step[2])];
                self.away(|own| {
                    let app = &mut own.on.window.hands.app;
                    app.with(|webs: &mut Webs, app| webs.save_siding(app, &deck(1), siding)).expect("kept");
                });
            }
            "share" => self.on.window.hands.app.with(|webs: &mut Webs, app| {
                webs.share(app, "web-1", &deck(1), Some(20));
            }),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }

    /// A press is of the control that says so, the nearest of them; where there is none any more, a moment goes by instead.
    fn stands(&mut self, step: &Value, answer: &Value) -> Value {
        let said: Option<Vec<&str>> =
            answer.get(0).and_then(Value::as_array).map(|said| said.iter().filter_map(Value::as_str).collect());
        let (Some(said), "press") = (said, step[0].as_str().expect("a step")) else { return step.clone() };
        let at = place(&step[1]);
        let all = self.others();
        let says = |i: &usize| {
            let (name, _, at) = &all[*i];
            // The two words of the switch are one press.
            name == "trust:solo:on" && said == ["On", "Off"] || self.says(name, *at) == said
        };
        let near = (0..all.len()).filter(says).min_by_key(|i| i.abs_diff(at));
        near.map_or_else(|| json!(["waits", 1]), |i| json!(["press", i]))
    }

    /// Hands judged one after another, as the script has them: it says what was done to each and how long it was looked at.
    fn played(&mut self, step: &Value, answer: &Value) -> Value {
        if step[0] != "plays" {
            let mut own = self.play(step);
            self.worked();
            // What is scrolled out of sight has no place to read its words by.
            if step[0] == "press" && own[0].is_null() {
                own[0] = answer[0].clone();
            }
            return own;
        }
        passes(1_000);
        for one in answer.as_array().expect("hands") {
            passes(one[1].as_i64().expect("a while"));
            self.does(one[0].as_str().expect("a key"));
        }
        answer.clone()
    }
}

/// The scripts are read on a Mac as anywhere: every key the app names there is known by its name.
#[test]
fn a_mac_s_keys_are_read_by_their_names() {
    for row in desk_shortcuts::ALL {
        let written = |mac| format!("Press {} here", desk_shortcuts::kbd(&row.chord, mac));
        assert_eq!(named_keys(&written(true)), written(false));
    }
}

#[test]
fn hands_are_judged_as_on_kotlin_s_page() {
    let asked = Asked::read("shootout");
    // Every answer is fitted again as it was there, so the scripts are shared out: each its own thread, and its own clock.
    let next = AtomicUsize::new(0);
    let play = || {
        let mut told = Vec::new();
        while let Some(script) = asked.scripts.get(next.fetch_add(1, Ordering::Relaxed)) {
            told.extend(difference(&mut Played::of(&asked, script), script));
        }
        told
    };
    let told: Vec<String> = thread::scope(|scope| {
        let hands: Vec<_> =
            (0..thread::available_parallelism().map_or(2, usize::from)).map(|_| scope.spawn(play)).collect();
        hands.into_iter().flat_map(|hand| hand.join().expect("a hand")).collect()
    });
    assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
}

#[test]
fn on_a_phone_of_its_real_height_a_finger_reaches_all_of_it() {
    let asked = Asked::read("shootout");
    by_fingers(&asked, &[], |script| Played::of(&asked, script));
}
