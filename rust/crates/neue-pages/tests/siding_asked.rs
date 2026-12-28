//! What a person's steps on the Siding page do, held to Kotlin's own answers (`fixtures/pages/siding.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here, and after each step everything the page says, every
//! deck's plans as they are kept and what the builder has must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

use neue_pages_common as common;

use common::steps::{Asked, Plays, Steps, by_fingers, difference, number, parsed, place};
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_core::siding::deck_siding::{self, Turn};
use neue_pages::library;
use neue_pages::shell::PageId;
use neue_pages::webs::{self, Webs};
use neue_store::decks;
use serde_json::{Map, Value, json};

struct Played<'a> {
    asked: &'a Asked,
    on: Steps,
}

impl<'a> Played<'a> {
    fn of(asked: &'a Asked, script: &Value) -> Self {
        let mut on = Steps::of(asked, script, 1448, ["03", "Siding"], |_| ());
        on.window.hands.app.update_settings(|s| {
            s.siding_theirs = script["theirs"] == true;
            s.siding_view = script["view"].as_str().expect("a view").to_string();
        });
        on.window.go(PageId::Siding);
        Played { asked, on }
    }

    /// The dialog of an opponent: its name written, cards picked and put back, then kept or not. What it says before it closes.
    fn dialog(&mut self, step: &Value) -> Value {
        if let Some(name) = step[1].as_str() {
            self.on.write("opponent:name", name);
        }
        for at in step[2].as_array().expect("picks") {
            let cards = self.on.window.hands.page.presses();
            let cards = cards
                .into_iter()
                .filter(|(p, _)| ["opponent:pick:", "opponent:take:"].iter().any(|of| p.name.starts_with(of)));
            if let Some(name) = cards.map(|(p, _)| p.name.clone()).nth(place(at)) {
                self.on.press(&name);
            }
        }
        let title = if step[0] == "opponent" { "New opponent" } else { "Edit opponent" };
        let words = self.on.words();
        let from = words.iter().rposition(|w| w == title).expect("the dialog");
        let said = words[from..].to_vec();
        let keeps = step[3] == true && self.on.window.why_not("opponent:done").is_none();
        self.on.press(if keeps { "opponent:done" } else { "opponent:cancel" });
        said.into()
    }

    fn away(&mut self, does: impl FnOnce(&mut Self)) {
        self.on.window.go(PageId::Builder);
        does(self);
        if self.on.window.hands.shell.page() != PageId::Siding {
            self.on.window.go(PageId::Siding);
        }
        self.on.window.settled();
    }

    fn side(&mut self, deck: &str, against: Option<&str>) {
        self.on.window.hands.app.with(|webs: &mut Webs, app| webs.side(app, deck, against));
    }

    fn me(&self) -> Option<String> {
        let app = &self.on.window.hands.app;
        let asked = app.held::<Webs>().and_then(|webs| webs.asked.deck.clone());
        asked.or_else(|| app.builder.deck_id.clone())
    }

    /// A deck as another device left it, put here as a sync does.
    fn came(&mut self, id: &str, deck: usize, siding: usize) {
        let (name, cards, extended) = &self.asked.decks[deck];
        let extended = deck_siding::write(extended.as_ref(), &self.asked.sidings[siding]);
        let app = &mut self.on.window.hands.app;
        let library = app.library.as_deref().expect("a library");
        let saved = decks::save(library, id, name, cards, extended.as_ref(), "", library::now()).expect("saved");
        if app.builder.deck_id.as_deref() == Some(id) {
            app.builder.load(saved);
        }
        webs::reread(app);
    }
}

impl Plays for Played<'_> {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("words".into(), self.on.words().into());
        let mut all = self.on.window.kept();
        all.sort_by_key(|d| if d.entry.id.starts_with("deck-") { d.entry.id.clone() } else { "e".into() });
        for deck in all {
            let siding = deck.extended.as_ref().and_then(|e| e.get(deck_siding::KEY)).map(parsed);
            let siding = self.on.renamed(siding.unwrap_or_else(|| "".into()));
            out.insert(format!("kept {}", self.on.met(&deck.entry.id)), siding);
        }
        let state = &self.on.window.hands.app.builder;
        let siding = state.extended.as_ref().and_then(|e| e.get(deck_siding::KEY)).map(parsed);
        let (id, dirty) = (state.deck_id.clone(), state.dirty);
        let id = id.map(|id| self.on.met(&id));
        let siding = siding.map(|s| self.on.renamed(s));
        out.insert("builder".into(), json!([id, dirty, siding]));
        out
    }

    fn play(&mut self, step: &Value) -> Value {
        let deck = |at: usize| format!("deck-{}", step[at]);
        match step[0].as_str().expect("a step") {
            "copy" => self.on.nth("siding:card:", place(&step[1])),
            "right" => {
                let name = self.on.presses("siding:card:")[place(&step[1])].clone();
                self.on.context(&name);
            }
            "back" => {
                let mut all = self.on.presses(&format!("siding:out:{}:", step[1]));
                all.extend(self.on.presses(&format!("siding:in:{}:", step[1])));
                self.on.press(&all[place(&step[2])]);
            }
            "turn" => self.on.press(&format!("siding:turn:{}", step[1])),
            "to" => self.on.nth("siding:to:", place(&step[1])),
            "write" => {
                // A phone has one turn's plan at a time.
                let whys = self.on.presses("siding:why:");
                let name = if step[1] == 0 { "siding:note" } else { &whys[place(&step[1]) - 1] };
                self.on.write(name, step[2].as_str().expect("words"));
                self.on.window.key("escape");
            }
            "press" => {
                let name = match step[1].as_str().expect("words") {
                    "Art" => "siding:view:art",
                    "List" => "siding:view:list",
                    "How they side" => "siding:theirs",
                    "Groups" => "siding:groups",
                    "As is" => "siding:arranged:0",
                    "Fitted" => "siding:arranged:1",
                    "Separate" => "siding:arranged:2",
                    "Unlink" => "siding:unlink",
                    extra => {
                        assert!(extra.starts_with("Extra Deck "), "{extra}");
                        "siding:extra"
                    }
                };
                self.on.press(name);
            }
            "remove" => self.on.press("siding:remove"),
            "undo" => self.on.undo(place(&step[1])),
            "opponent" => {
                self.on.press("siding:new");
                return self.dialog(step);
            }
            "edited" => {
                self.on.press("siding:edit");
                return self.dialog(step);
            }
            "link" => {
                self.on.press("siding:link");
                return self.on.menu(place(&step[1]));
            }
            "as" => {
                self.on.press("siding:as");
                return self.on.menu(place(&step[1]));
            }
            "side as" => self.on.press("siding:side-as"),
            "web" => {
                self.on.press("siding:back");
                assert_eq!(self.on.window.hands.shell.page(), PageId::Format);
                self.away(|_| ());
            }
            "save" => self.on.press("siding:save"),
            "away" => self.away(|_| ()),
            "asked" => self.away(|own| own.side(&deck(1), step[2].as_i64().map(|_| deck(2)).as_deref())),
            "side out" => self.away(|own| {
                let main = &own.asked.decks[place(&step[1])].1.main;
                let card = if place(&step[4]) == 0 { main.first() } else { main.last() };
                let card = card.copied().unwrap_or(CardId(900_000_001));
                let turn = Turn::ENTRIES[place(&step[3])];
                own.on.window.hands.app.with(|webs: &mut Webs, _| webs.siding_out = Some((turn, card)));
                own.side(&deck(1), Some(&deck(2)));
            }),
            "opens" => self.away(|own| library::open_kept(&mut own.on.window.hands.app, &deck(1))),
            "escape" => self.on.window.key("escape"),
            "loses" => self.away(|own| {
                let state = &mut own.on.window.hands.app.builder;
                let card = state.cards.by_id(state.deck.main[place(&step[1])]).cloned().expect("a card");
                state.remove_at(&card, DeckSection::Main, number(&step[1]));
            }),
            "saves" => self.away(|own| {
                let app = &mut own.on.window.hands.app;
                library::save_builder(app).expect("saved");
                let said = library::saved_words(app);
                app.builder.say(said);
            }),
            "ai" => {
                let to = step[1].as_i64().map(|_| deck(1)).or_else(|| self.me()).unwrap_or_else(|| "deck-0".into());
                let siding = &self.asked.sidings[place(&step[2])];
                let app = &mut self.on.window.hands.app;
                app.with(|webs: &mut Webs, app| webs.save_siding(app, &to, siding)).expect("kept");
            }
            "came" => self.came(&deck(1), place(&step[1]), place(&step[2])),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }
}

#[test]
fn a_deck_is_sided_as_kotlin_s_page_sides_it() {
    let asked = Asked::read("siding");
    let told: Vec<String> =
        asked.scripts.iter().filter_map(|script| difference(&mut Played::of(&asked, script), script)).collect();
    assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
}

#[test]
fn on_a_phone_of_its_real_height_a_finger_reaches_all_of_it() {
    let asked = Asked::read("siding");
    by_fingers(&asked, &[], |script| Played::of(&asked, script));
}
