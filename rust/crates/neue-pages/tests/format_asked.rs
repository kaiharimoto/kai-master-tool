//! What a person's steps on Format do, held to Kotlin's own answers (`fixtures/pages/format.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here in all three views, and after each step everything the
//! page says, what of it can be pressed, the webs and every deck as they are kept must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

mod common;

use common::said;
use common::steps::{Asked, Plays, Steps, difference, minted, number, parsed, place};
use neue_core::kotlinx;
use neue_core::model::deck::DeckSection;
use neue_core::siding::deck_siding;
use neue_core::stored::generated::{DeckWeb, PrepDoc, TestGame, WebLibrary};
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::prep::Prep;
use neue_pages::shell::{App, PageId};
use neue_pages::webs::{self, View, Webs};
use neue_store::{decks, prefs};
use serde_json::{Map, Value, json};

struct Played<'a> {
    asked: &'a Asked,
    on: Steps,
    /// What the system's picker hands over.
    file: &'a Value,
}

fn web(of: &Value) -> DeckWeb {
    said::stored(&of.to_string())
}

impl<'a> Played<'a> {
    fn of(asked: &'a Asked, script: &Value) -> Self {
        let doc = said::today(&asked.all["docs"][place(&script["kept"])].to_string());
        let doc: PrepDoc = said::stored(&doc);
        let mut on = Steps::of(asked, &script["on"], 4048, ["04", "Format"], |app| {
            let library = app.library.as_ref().expect("a library");
            // One after another, as they were saved there.
            for (at, (name, deck, extended)) in (1_000..).zip(&asked.decks) {
                let id = format!("deck-{}", at - 1_000);
                decks::save(library, &id, name, deck, extended.as_ref(), "", at).expect("saved");
            }
            let webs = asked.all["webs"][place(&script["webs"])].as_array().expect("webs").iter().map(web).collect();
            prefs::save_webs(library, &WebLibrary { webs }).expect("kept");
            prefs::save_prep(library, &doc).expect("kept");
        });
        on.window.go(PageId::Format);
        Played { asked, on, file: &asked.all["files"][place(&script["file"])] }
    }

    /// Everything of the page there is to press but its fields, and whether it can be now; while something is asked, its two answers.
    fn others(&self) -> Vec<(String, bool)> {
        let of = if self.on.window.has("confirm:do") { "confirm:" } else { "format:" };
        let all = self.on.window.hands.page.presses().into_iter();
        let all = all.filter(|(press, _)| press.name.starts_with(of) && !press.text);
        all.map(|(press, _)| (press.name.clone(), !press.off)).collect()
    }

    fn away(&mut self, does: impl FnOnce(&mut Self)) {
        self.on.window.go(PageId::Builder);
        does(self);
        self.on.window.go(PageId::Format);
        self.on.window.settled();
    }

    fn webs(&mut self, does: impl FnOnce(&mut Webs, &mut App)) {
        self.on.window.hands.app.with(|webs: &mut Webs, app| does(webs, app));
    }

    /// A file's words, the ids the app made in them named, and a payload's keys in the order of their letters: the decks here were
    /// read into another's.
    fn told(&mut self, text: &str) -> String {
        let sorted = |line: &str| match line.strip_prefix('{') {
            Some(_) => serde_json::from_str::<Value>(line).expect("a payload").to_string(),
            None => line.to_string(),
        };
        let text = text.split('\n').map(sorted).collect::<Vec<_>>().join("\n");
        let made = |id: &&str| minted(id) && id.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit());
        let mut out = String::new();
        let mut rest = text.as_str();
        while let Some(letter) = rest.chars().next() {
            let id = rest.get(..36).filter(made);
            let taken = id.map_or(letter.len_utf8(), str::len);
            out += &id.map_or_else(|| letter.to_string(), |id| self.on.met(id));
            rest = &rest[taken..];
        }
        out
    }

    /// What was asked of the system done: a file's words told, and the picker's answered.
    fn system(&mut self) -> Vec<Value> {
        let mut told = Vec::new();
        for ask in std::mem::take(&mut self.on.window.hands.app.asked) {
            match ask {
                Ask::Web { into, .. } => {
                    if let Some(name) = self.file["name"].as_str() {
                        let text = self.file["text"].as_str().expect("words");
                        webs::file(&mut self.on.window.hands.app, into.as_deref(), name, text);
                    }
                }
                Ask::Keep { text, .. } => told.push(self.told(&text).into()),
                _ => panic!("nothing else is asked of the system"),
            }
        }
        self.on.window.settled();
        told
    }

    /// Where a press went, and back at once.
    fn went(&mut self) -> Vec<Value> {
        let page = self.on.window.hands.shell.page();
        if page == PageId::Format {
            return Vec::new();
        }
        let mut to: Vec<Value> = vec![format!("{page:?}").to_uppercase().into()];
        if page == PageId::Siding {
            let asked = self.on.window.hands.app.held::<Webs>().expect("webs").asked.clone();
            to.extend([asked.deck, asked.against].map(|id| id.map(|id| self.on.met(&id)).into()));
        }
        self.away(|_| ());
        to
    }

    fn press(&mut self, at: usize) -> Value {
        let name = self.others()[at].0.clone();
        let words = self.on.words_of(&name);
        self.on.press(&name);
        let system = self.system();
        [vec![words.into()], system, self.went()].concat().into()
    }

    /// A deck's menu, and the one its share opens.
    fn menu(&mut self, step: &Value) -> Value {
        let name = self.on.presses("format:tile:")[place(&step[1])].clone();
        self.on.window.right_click(&name);
        self.on.window.settled();
        let mut told = vec![self.on.menu(place(&step[2]))];
        if self.on.window.hands.app.menu.is_some() {
            told.push(self.on.menu(place(&step[3])));
        }
        [told, self.went()].concat().into()
    }

    /// A game Ai logs while the page is open.
    fn logs(&mut self, step: &Value) {
        let id = format!("deck-{}", step[1]);
        let name = self.asked.decks[place(&step[1])].0.clone();
        self.on.window.hands.app.with(|prep: &mut Prep, app| {
            let game = TestGame {
                id: prep.new_id("g"),
                at: library::now(),
                deck_id: prep.active().and_then(|e| e.deck_id.clone()),
                opponent: id,
                opponent_name: name,
                turn: step[3].as_str().expect("a turn").into(),
                game: number(&step[4]),
                result: step[2].as_str().expect("a result").into(),
                ..kotlinx::constant(
                    r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#,
                )
            };
            prep.log(app, game);
        });
    }

    /// The webs and every deck as they are kept.
    fn kept(&mut self) -> (Value, Value) {
        let library = self.on.window.hands.app.held::<Webs>().expect("webs").library().clone();
        let mut webs: Vec<Value> = Vec::new();
        for w in &library.webs {
            let id = self.on.met(&w.id);
            let entries = w.entries.iter().map(|e| json!([self.on.met(&e.deck_id), e.mine, e.share, e.share_source]));
            let entries: Vec<Value> = entries.collect();
            webs.push(json!([id, w.name, w.notes, entries]));
        }
        let mut all: Vec<Value> = Vec::new();
        for deck in self.on.window.kept() {
            let siding = deck.extended.as_ref().and_then(|e| e.get(deck_siding::KEY)).map(parsed);
            let siding = siding.map(|s| self.on.renamed(s));
            let keys = deck.extended.as_ref().map(|e| {
                let mut keys: Vec<String> = e.entries().map(|(key, _)| key.to_string()).collect();
                keys.sort();
                keys
            });
            let of = &deck.entry.deck;
            let counts = [of.main.len(), of.extra.len(), of.side.len()];
            all.push(json!([self.on.met(&deck.entry.id), deck.entry.name, counts, keys, siding]));
        }
        all.sort_by_key(|deck| deck[0].as_str().expect("an id").to_string());
        (webs.into(), all.into())
    }
}

impl Plays for Played<'_> {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        let presses: String = self.others().iter().map(|(_, on)| if *on { '1' } else { '0' }).collect();
        let (webs, decks) = self.kept();
        let app = &self.on.window.hands.app;
        let held = app.held::<Webs>().expect("webs");
        let view = View::ALL.iter().position(|view| *view == held.view).expect("a view");
        let (open, on, dirty) = (held.selected().map(|w| w.id.clone()), app.builder.deck_id.clone(), app.builder.dirty);
        let [open, on] = [open, on].map(|id| id.map(|id| self.on.met(&id)));
        let all = json!({"words": self.on.words(), "presses": presses, "webs": webs, "decks": decks, "open": open, "view": view,
            "builder": [on, dirty]});
        all.as_object().expect("a state").clone()
    }

    fn play(&mut self, step: &Value) -> Value {
        let deck = |at: usize| format!("deck-{}", step[at]);
        match step[0].as_str().expect("a step") {
            "press" => return self.press(place(&step[1])),
            "write" => {
                let name = ["format:name", "format:notes"][place(&step[1])];
                self.on.write(name, step[2].as_str().expect("words"));
                self.on.window.key("escape");
            }
            "menu" => return self.menu(step),
            "library" => {
                self.on.press("format:library");
                return self.on.menu(place(&step[1]));
            }
            "away" => self.away(|_| ()),
            "opens" => self.away(|own| library::open_kept(&mut own.on.window.hands.app, &deck(1))),
            "loses" => self.away(|own| {
                let state = &mut own.on.window.hands.app.builder;
                let card = state.cards.by_id(state.deck.main[place(&step[1])]).cloned().expect("a card");
                state.remove_at(&card, DeckSection::Main, number(&step[1]));
            }),
            "saves" => self.away(|own| library::save_builder(&mut own.on.window.hands.app).expect("saved")),
            "share" => self.webs(|webs, app| {
                let share = step[2].as_i64().map(|_| number(&step[2]));
                webs.share_from(app, "web-1", &deck(1), share, step[3].as_str());
            }),
            "star" => self.webs(|webs, app| webs.star(app, "web-1", &deck(1), step[2] == true)),
            "gone" => self.webs(|webs, app| webs.remove(app, "web-1", &deck(1)).expect("gone")),
            "plans" => {
                let siding = &self.asked.sidings[place(&step[2])];
                // A deck that is gone keeps none, in Kotlin without a word.
                let kept =
                    self.on.window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &deck(1), siding));
                assert!(kept.is_ok() || kept.is_err_and(|why| why == "the deck is gone"));
            }
            "adopt" => {
                let of = web(&self.asked.all["others"][place(&step[1])]);
                self.webs(|webs, app| webs.adopt(app, of));
            }
            "forget" => self.webs(|webs, app| webs.forget(app, &format!("web-{}", step[1]))),
            "logs" => self.logs(step),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }
}

#[test]
fn a_field_is_kept_as_on_kotlin_s_page() {
    let asked = Asked::read("format");
    let told: Vec<String> =
        asked.scripts.iter().filter_map(|script| difference(&mut Played::of(&asked, script), script)).collect();
    assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
}
