//! What a person's steps on Prep do, held to Kotlin's own answers (`fixtures/pages/prep.json`, written by `:neue`'s
//! `PageFixtureTest`; `docs/rust/R3.md`): the same scripts are pressed here on all five tabs, and after each step everything the page
//! says, what of it can be pressed, and the document as it is kept must be what Kotlin's page left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::said;
use common::steps::{Asked, Plays, Steps, by_fingers, difference, number, place};
use neue_core::kotlinx;
use neue_core::model::deck::DeckSection;
use neue_core::stored::generated::{PrepDoc, TestGame};
use neue_pages::library;
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;
use neue_store::prefs;
use serde_json::{Map, Value};

/// A thing to bring's two words, on and off: one switch in Kotlin.
const TICK: &str = "prep:tick:";
/// A menu's value on the plan.
const MENUS: [&str; 2] = ["prep:field", "prep:deck"];

/// A day's first five digits, in the players' field and in what is kept of it.
const COUNT: &str = "<a day's five digits>";

/// `text` with `count` said as a day's, where it stands as a number of its own.
fn counted(text: &str, count: &str) -> String {
    let (mut out, mut last) = (String::new(), 0);
    for (at, _) in text.match_indices(count) {
        let end = at + count.len();
        let inner = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if !text[..at].ends_with(inner) && !text[end..].starts_with(inner) {
            out += &text[last..at];
            out += COUNT;
            last = end;
        }
    }
    out + &text[last..]
}

struct Played<'a> {
    asked: &'a Asked,
    on: Steps,
    /// The days near today, by what each is said as.
    near: Vec<(String, String)>,
    /// The same in digits alone, as a field that takes nothing else has a day that was typed into it.
    digits: Vec<(String, String)>,
    /// What the players' field keeps of a day that was typed into it: its first five digits, which are others in another month.
    counts: BTreeSet<String>,
}

/// The fields of each tab as Kotlin has them, in the page's order.
fn is_field(name: &str) -> bool {
    name.starts_with("prep:in:")
}

impl<'a> Played<'a> {
    fn of(asked: &'a Asked, script: &Value) -> Self {
        let doc = said::today(&asked.all["docs"][place(&script["kept"])].to_string());
        let doc: PrepDoc = said::stored(&doc);
        let mut on = Steps::of(asked, script, 4048, ["05", "Prep"], |app| {
            prefs::save_prep(app.library.as_deref().expect("a library"), &doc).expect("kept");
        });
        on.window.go(PageId::Prep);
        let digits =
            (-60..=60).map(|n| (said::in_days(n).replace('-', ""), format!("<today{n:+} in digits>"))).collect();
        let counts = (-60..=60).map(|n| said::in_days(n).replace('-', "")[..5].to_owned()).collect();
        Played { asked, on, near: said::near(), digits, counts }
    }

    fn near(&self, words: &str) -> String {
        let words = words.replace(&said::in_days(0), "<today>");
        let words = self.digits.iter().fold(words, |said, (day, token)| said.replace(day, token));
        let words = self.counts.iter().fold(words, |all, count| counted(&all, count));
        self.near.iter().fold(words, |said, (day, token)| {
            if day.starts_with(|c: char| c.is_ascii_digit()) && !day.contains('-') {
                said::said(&said, day, token)
            } else {
                said.replace(day, token)
            }
        })
    }

    /// Days by how far off they are, in what a press answers and what is said of it.
    fn days(&self, of: Value) -> Value {
        match of {
            Value::String(s) => self.near(&s).into(),
            Value::Array(all) => all.into_iter().map(|v| self.days(v)).collect(),
            other => other,
        }
    }

    /// Ids and moments, which are another at every run, and days by how far off they are.
    fn same(&mut self, of: Value) -> Value {
        match of {
            Value::String(s) => {
                let named = self.on.met(&s);
                self.near(&named).into()
            }
            Value::Number(n) if self.counts.contains(&n.to_string()) => COUNT.into(),
            Value::Number(n) if n.as_i64().is_some_and(|n| n > 1_000_000_000_000) => "<now>".into(),
            Value::Array(all) => all.into_iter().map(|v| self.same(v)).collect(),
            Value::Object(all) => all.into_iter().map(|(k, v)| (k, self.same(v))).collect::<Map<_, _>>().into(),
            other => other,
        }
    }

    /// Everything of the page there is to press but its fields and the things to bring, and whether it can be now.
    fn others(&self) -> Vec<(String, bool)> {
        // Down to the odds is the Rust app's own, and is in no script's count of them.
        let own = |name: &str| {
            let ours = name.starts_with(TICK)
                || ["prep:down", "prep:round-siding", "prep:round-clock", "prep:list-alone"].contains(&name);
            ["prep:", "siding:"].iter().any(|of| name.starts_with(of)) && !ours
        };
        let all = self.on.window.hands.page.presses();
        let all = all.into_iter().filter(|(press, _)| own(&press.name) && !press.text && !is_field(&press.name));
        let mut all: Vec<(String, bool)> = all.map(|(press, _)| (press.name.clone(), !press.off)).collect();
        // On a phone the rounds written stand under the next one, and the scripts count them before it.
        if all.iter().any(|(name, _)| name.starts_with("prep:round:")) {
            let written = |name: &str| name.starts_with("prep:unlog:");
            all.sort_by_key(|(name, _)| if written(name) { 1 } else { 2 * i32::from(name.starts_with("prep:round")) });
        }
        all
    }

    fn away(&mut self, does: impl FnOnce(&mut Self)) {
        self.on.window.go(PageId::Builder);
        does(self);
        self.on.window.go(PageId::Prep);
        self.on.window.settled();
    }

    fn webs(&mut self, does: impl FnOnce(&mut Webs, &mut neue_pages::shell::App)) {
        self.on.window.hands.app.with(|webs: &mut Webs, app| does(webs, app));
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
                source: step[5].as_str().map(String::from),
                by: Some("ai".into()),
                ..kotlinx::constant(
                    r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#,
                )
            };
            prep.log(app, game);
        });
    }
}

impl Plays for Played<'_> {
    fn steps(&mut self) -> &mut Steps {
        &mut self.on
    }

    fn left(&mut self) -> Map<String, Value> {
        let mut words: Vec<String> = self.on.words().iter().map(|w| self.near(w)).collect();
        // The day's list, which nothing here answers for: Kotlin's page is asked with none, and its line on it left out.
        if let Some(at) = words.iter().position(|w| w == "Worth a look") {
            let rest =
                |line: &&str| !line.contains("lists could not be read") && !line.contains("list was in force on");
            words[at + 1] = words[at + 1].split('\n').filter(rest).collect::<Vec<_>>().join("\n");
            if words[at + 1].is_empty() {
                words.drain(at - 1..at + 2);
            }
        }
        words.retain(|w| !w.starts_with("Checked against ") && !w.starts_with("Checked in TCG"));
        // One over the other, the rounds are said short over the players' box and whole under the field, where Kotlin's push the field
        // down as a number is typed: told as Kotlin has them.
        if let Some(at) = words.iter().position(|w| w == "Players").filter(|at| words[at + 1].contains(" rounds")) {
            words[at + 1] = "expected".into();
            let whole = words.iter().position(|w| w.contains(" rounds of Swiss")).expect("said whole");
            let lines: Vec<String> = words.drain(whole..whole + 2).collect();
            words.splice(at + 3..at + 3, lines);
        }
        // The three minutes run on.
        let clock =
            |w: &str| w.len() == 4 && w.as_bytes()[1] == b':' && w.bytes().all(|b| b == b':' || b.is_ascii_digit());
        words.iter_mut().filter(|w| clock(w)).for_each(|w| *w = "<clock>".into());
        let app = &self.on.window.hands.app;
        let doc = kotlinx::encode(app.held::<Prep>().expect("prep").doc(), &said::JSON).expect("JSON");
        let doc: Map<String, Value> = serde_json::from_str(&doc).expect("JSON");
        let doc: Vec<(String, Value)> = doc.into_iter().map(|(k, v)| (k, self.same(v))).collect();
        let presses: String = self.others().iter().map(|(_, on)| if *on { '1' } else { '0' }).collect();
        doc.into_iter().chain([("words".into(), words.into()), ("presses".into(), presses.into())]).collect()
    }

    fn play(&mut self, step: &Value) -> Value {
        let answer = self.does(step);
        self.days(answer)
    }

    fn said(&mut self) -> Value {
        let said = self.on.said();
        self.days(said)
    }
}

impl Played<'_> {
    fn does(&mut self, step: &Value) -> Value {
        let deck = |at: usize| format!("deck-{}", step[at]);
        match step[0].as_str().expect("a step") {
            "press" => {
                // A press at a place there is no more is the one as far on from the first again.
                let all = self.others();
                let name = all[place(&step[1]) % all.len()].0.clone();
                let words = self.on.words_of(&name);
                self.on.press(&name);
                // Siding's own page: back at once.
                if self.on.window.hands.shell.page() == PageId::Siding {
                    self.webs(|webs, _| webs.asked.deck = None);
                    self.away(|_| ());
                }
                return words.into();
            }
            "right" => {
                let all = self.others();
                let name = all[place(&step[1]) % all.len()].0.clone();
                self.on.context(&name);
            }
            "tick" => {
                let ways = self.on.presses(TICK);
                let pair = &ways[2 * place(&step[1])..][..2];
                let off = pair.iter().find(|name| {
                    self.on.window.does(name).iter().any(|said| said.contains("Turn") || said.contains("It is"))
                });
                let off = off.expect("one of the two").clone();
                self.on.press(&off);
            }
            "write" => {
                let fields = self.on.presses("prep:in:");
                let name = fields[place(&step[1]) % fields.len()].clone();
                self.on.write(&name, &said::today(step[2].as_str().expect("words")));
                self.on.window.key("escape");
            }
            "menu" => {
                self.on.press(MENUS[place(&step[1])]);
                let rows = self.on.window.hands.app.menu.as_ref().expect("a menu").rows.len();
                let said: Vec<String> = self
                    .on
                    .menu(place(&step[2]).min(rows - 1))
                    .as_array()
                    .expect("rows")
                    .iter()
                    .map(|row| row.as_str().expect("words").trim_start_matches("* ").to_string())
                    .collect();
                return said.into();
            }
            "undo" => self.on.undo(place(&step[1])),
            "away" => self.away(|_| ()),
            "opens" => self.away(|own| library::open_kept(&mut own.on.window.hands.app, &deck(1))),
            "loses" => self.away(|own| {
                let state = &mut own.on.window.hands.app.builder;
                let card = state.cards.by_id(state.deck.main[place(&step[1])]).cloned().expect("a card");
                state.remove_at(&card, DeckSection::Main, number(&step[1]));
            }),
            "saves" => self.away(|own| library::save_builder(&mut own.on.window.hands.app).expect("saved")),
            "share" => self.webs(|webs, app| {
                webs.share(app, "web-1", &deck(1), step[2].as_i64().map(|_| number(&step[2])));
            }),
            "gone" => self.webs(|webs, app| webs.remove(app, "web-1", &deck(1)).expect("gone")),
            "plans" => {
                let siding = &self.asked.sidings[place(&step[2])];
                // A deck that is gone keeps none, in Kotlin without a word.
                let kept =
                    self.on.window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &deck(1), siding));
                assert!(kept.is_ok() || kept.is_err_and(|why| why == "the deck is gone"));
            }
            "logs" => self.logs(step),
            other => panic!("no such step: {other}"),
        }
        Value::Null
    }
}

#[test]
fn an_event_is_prepared_for_as_on_kotlin_s_page() {
    let asked = Asked::read("prep");
    // An event is so many days off by the day its script began on.
    let one = |script| said::in_one_day(|| difference(&mut Played::of(&asked, script), script));
    let told: Vec<String> = asked.scripts.iter().filter_map(one).collect();
    assert!(told.is_empty(), "{} of {} scripts differ\n{}", told.len(), asked.scripts.len(), told.join("\n"));
}

#[test]
fn on_a_phone_of_its_real_height_a_finger_reaches_all_of_it() {
    let asked = Asked::read("prep");
    said::in_one_day(|| by_fingers(&asked, &[], |script| Played::of(&asked, script)));
}
