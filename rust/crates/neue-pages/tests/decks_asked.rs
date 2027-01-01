//! What a person's steps on Decks do, held to Kotlin's own answers (`fixtures/pages/decks.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here, and after each step everything the page says, what of it
//! can be pressed, every deck as it is kept, their covers and the default must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

use neue_pages_common as common;

use common::said;
use common::steps::{Asked, Plays, Steps, by_fingers, difference, number, place};
use neue_core::model::deck::DeckSection;
use neue_pages::desk::Input;
use neue_pages::imports;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;
use neue_store::{decks, prefs};
use serde_json::{Map, Value, json};

/// What answers each question the page or the window asks.
const ANSWERS: [&str; 3] = ["confirm:", "unsaved:", "covers:"];

struct Played<'a> {
    asked: &'a Asked,
    on: Steps,
    /// What the system's picker hands over.
    file: &'a Value,
}

impl<'a> Played<'a> {
    fn of(asked: &'a Asked, script: &Value) -> Self {
        let began = library::now();
        let mut on = Steps::of(asked, script, 3048, ["02", "Decks"], |app| {
            let library = app.library.as_deref().expect("a library");
            let ages = asked.all["ages"].as_array().expect("ages");
            for (at, ((name, deck, extended), age)) in asked.decks.iter().zip(ages).enumerate() {
                let then = began - age.as_i64().expect("an age");
                decks::save(library, &format!("deck-{at}"), name, deck, extended.as_ref(), "", then).expect("saved");
            }
            if script["web"] == false {
                prefs::save_webs(library, &neue_core::stored::generated::WebLibrary { webs: Vec::new() })
                    .expect("kept");
            }
        });
        on.window.hands.app.update_settings(|s| s.default_deck_id = Some("deck-4".into()));
        library::set_covers(&mut on.window.hands.app, "deck-0", Some(vec![900_000_002, 900_000_007]));
        on.window.go(PageId::Decks);
        Played { asked, on, file: &asked.all["files"][place(&script["file"])] }
    }

    /// Everything of the page there is to press but its field, and whether it can be now; while something is asked, what answers it.
    fn others(&self) -> Vec<(String, bool)> {
        let all = self.on.window.hands.page.presses();
        let asked = ANSWERS.iter().find(|of| all.iter().any(|(press, _)| press.name.starts_with(**of)));
        let of = asked.unwrap_or(&"decks:");
        // Of a deck's cards only those in sight (`Steps::said_in`).
        let there = |at: &[f32; 4]| !self.on.phone() || asked != Some(&"covers:") || at[3] > at[1];
        let all = all.into_iter().filter(|(press, at)| press.name.starts_with(of) && !press.text && there(at));
        all.map(|(press, _)| (press.name.clone(), !press.off)).collect()
    }

    fn away(&mut self, does: impl FnOnce(&mut Self)) {
        self.on.window.go(PageId::Builder);
        does(self);
        self.on.window.go(PageId::Decks);
        self.on.window.settled();
    }

    /// What a press opened over the page, put away again, what it handed out, and where it went, and back at once.
    fn went(&mut self) -> Vec<Value> {
        let mut told = Vec::new();
        // Its versions or its guide, each a page of its own over this one.
        if self.on.window.hands.app.dialog_open() && self.others().iter().all(|(name, _)| name.starts_with("decks:")) {
            let title =
                self.on.window.said().iter().find_map(|w| w.strip_prefix("Versions of \u{201c}").map(String::from));
            told.push(
                title
                    .map_or("a guide".to_string(), |of| format!("versions of {}", of.trim_end_matches('\u{201d}')))
                    .into(),
            );
            self.on.window.key("escape");
            self.on.window.settled();
        }
        for ask in std::mem::take(&mut self.on.window.hands.app.asked) {
            match ask {
                Ask::ImportFile => {
                    if let Some(name) = self.file["name"].as_str() {
                        let text = self.file["text"].as_str().expect("words");
                        imports::document(&mut self.on.window.hands.app, name, text);
                    }
                }
                Ask::Keep { name, text } => told.push(format!("{name}\n{}", self.on.told(&text)).into()),
                _ => panic!("nothing else is asked of the system"),
            }
        }
        self.on.window.settled();
        let page = self.on.window.hands.shell.page();
        if page != PageId::Decks {
            // Asked on the page it went to, it is answered there: a page turned to puts the question away.
            if self.on.window.has("unsaved:discard") {
                told.push("asked".into());
                self.on.press("unsaved:discard");
            }
            told.push(format!("{page:?}").to_uppercase().into());
            self.away(|_| ());
        }
        told
    }

    /// What there is to press at `at`; at a place there is no more, the one as far on from the first again.
    fn other(&self, at: &Value) -> String {
        let all = self.others();
        all[place(at) % all.len()].0.clone()
    }

    /// The second menu, where the first opened one.
    fn more(&mut self, at: &Value) -> Vec<Value> {
        let rows = self.on.window.hands.app.menu.as_ref().map_or(0, |menu| menu.rows.len());
        if rows > 0 { vec![self.on.menu(place(at).min(rows - 1))] } else { Vec::new() }
    }

    fn row(&self, at: &Value) -> String {
        let rows = self.on.presses("decks:row:");
        rows[place(at) % rows.len()].clone()
    }
}

impl Plays for Played<'_> {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        let presses: String = self.others().iter().map(|(_, on)| if *on { '1' } else { '0' }).collect();
        let decks = self.on.decks();
        let app = &self.on.window.hands.app;
        let (settings, state) = (app.settings(), &app.builder);
        let covers: Vec<(String, Vec<i32>)> =
            settings.covers.0.iter().map(|(id, of)| (id.clone(), of.clone())).collect();
        let default = settings.default_deck_id.clone();
        let (id, name, dirty, size) = (state.deck_id.clone(), state.name.clone(), state.dirty, state.deck.main.len());
        let mut covers: Vec<Value> = covers.into_iter().map(|(id, of)| json!([self.on.met(&id), of])).collect();
        covers.sort_by_key(|of| of[0].as_str().expect("an id").to_string());
        let [default, id] = [default, id].map(|id| id.map(|id| self.on.met(&id)));
        let all = json!({"words": self.on.words(), "presses": presses, "decks": decks, "covers": covers, "default": default,
            "builder": [id, name, dirty, size]});
        all.as_object().expect("a state").clone()
    }

    fn play(&mut self, step: &Value) -> Value {
        match step[0].as_str().expect("a step") {
            "press" => {
                let name = self.other(&step[1]);
                let words = self.on.words_of(&name);
                self.on.press(&name);
                let menus = if self.on.phone() {
                    self.on.menus(place(&step[2]))
                } else {
                    // Import asked for a file at once, and offers the clipboard beside it now.
                    if name == "decks:import" { self.more(&0.into()) } else { Vec::new() }
                };
                return [vec![words.into()], menus, self.went()].concat().into();
            }
            "find" => {
                self.on.write("decks:find", step[1].as_str().expect("words"));
                self.on.window.key("escape");
            }
            "menu" => {
                let name = self.row(&step[1]);
                self.on.context(&name);
                // A script that went another way before may stand where a row has none.
                let mut told = self.more(&step[2]);
                told.extend(self.more(&step[3]));
                return [told, self.went()].concat().into();
            }
            "act" => {
                let row = self.row(&step[1]);
                self.on.window.point(self.on.window.at(&row));
                let of = match step[2].as_str().expect("an action") {
                    "Open" => "decks:open:",
                    "Duplicate" => "decks:copy:",
                    "Export" => "decks:export:",
                    "Make default" => "decks:default:",
                    "Versions" => "decks:versions:",
                    _ => "decks:delete:",
                };
                self.on.press(&row.replace("decks:row:", of));
                let told = self.more(&step[3]);
                self.on.window.hands.dispatch(Input::Left);
                return [told, self.went()].concat().into();
            }
            "away" => self.away(|_| ()),
            "opens" => {
                let id = format!("deck-{}", step[1]);
                self.away(|own| library::open_kept(&mut own.on.window.hands.app, &id));
            }
            "loses" => self.away(|own| {
                let state = &mut own.on.window.hands.app.builder;
                let card = state.cards.by_id(state.deck.main[place(&step[1])]).cloned().expect("a card");
                state.remove_at(&card, DeckSection::Main, number(&step[1]));
            }),
            "plans" => {
                let (id, siding) = (format!("deck-{}", step[1]), &self.asked.sidings[place(&step[2])]);
                // A deck that is gone keeps none, in Kotlin without a word.
                let app = &mut self.on.window.hands.app;
                let kept = app.with(|webs: &mut Webs, app| webs.save_siding(app, &id, siding));
                assert!(kept.is_ok() || kept.is_err_and(|why| why == "the deck is gone"));
            }
            "saves" => self.away(|own| library::save_builder(&mut own.on.window.hands.app).expect("saved")),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }
}

#[test]
fn a_library_is_kept_as_on_kotlin_s_page() {
    // Its days are what they are on the day the file is read.
    said::in_one_day(|| {
        let asked = Asked::read_today("decks");
        let told: Vec<String> =
            asked.scripts.iter().filter_map(|script| difference(&mut Played::of(&asked, script), script)).collect();
        assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
    });
}

#[test]
fn on_a_phone_of_its_real_height_a_finger_reaches_all_of_it() {
    said::in_one_day(|| {
        let asked = Asked::read_today("decks");
        by_fingers(&asked, &[], |script| Played::of(&asked, script));
    });
}
