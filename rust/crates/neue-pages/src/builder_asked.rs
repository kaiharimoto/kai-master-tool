//! What the builder does with the deck, held to Kotlin's own answers step by step (`fixtures/builder/`, written by `:neue`'s
//! `BuilderFixtureTest`; `docs/rust/R3.md`): the same scripts are played here, and after each step the deck, its history, its
//! groups and what was said must be what Kotlin's builder left.
//!
//! `NEUE_BUILDER_ASKED=<folder>` asks the scripts of that folder in place of the committed ones.
//! `NEUE_ANSWERS_WRITE=1` writes them anew where the app answers otherwise, once Kotlin does so no more.

use std::fmt::Write as _;
use std::path::PathBuf;

use neue_core::deck::deck_groups_codec;
use neue_core::deck::deck_validator::IssueSeverity;
use neue_core::hand::hand_goal::{self, Ask, HandGoal};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry, DeckSection};
use neue_pages_common::answers;
use neue_pages_common::scripts::Written;
use neue_store::decks::StoredDeck;
use serde_json::{Map, Value, json};

use crate::builder::{BuilderState, Toast};
use crate::drafting;
use crate::faces::Faces;
use crate::shell::App;

mod drops;
mod hands;
mod kept;
mod words;

fn number(of: &Value) -> i32 {
    i32::try_from(of.as_i64().expect("a number")).expect("a small one")
}

fn some(of: &Value) -> Option<i32> {
    (!of.is_null()).then(|| number(of))
}

fn text(of: &Value) -> String {
    of.as_str().expect("words").to_string()
}

fn words(of: &Value) -> Option<String> {
    of.as_str().map(str::to_string)
}

fn codes(of: &Value) -> Vec<CardId> {
    of.as_array().expect("codes").iter().map(|n| CardId(number(n))).collect()
}

fn section(of: &Value) -> DeckSection {
    DeckSection::ENTRIES.into_iter().find(|s| s.name() == of.as_str().expect("a section")).expect("one")
}

fn card(of: &Value) -> Card {
    let status = |key: &str| BanStatus::value_of(of[key].as_str().expect("a status")).expect("one");
    Card {
        id: CardId(number(&of["id"])),
        name: text(&of["name"]),
        type_name: text(&of["type"]),
        frame_type: text(&of["frame"]),
        description: text(&of["text"]),
        race: words(&of["race"]),
        attribute: Attribute::from_api(of["attribute"].as_str()),
        atk: some(&of["atk"]),
        def: some(&of["def"]),
        level: some(&of["level"]),
        link_value: some(&of["link"]),
        archetype: words(&of["archetype"]),
        tcg_ban_status: status("tcg"),
        ocg_ban_status: status("ocg"),
        alternate_ids: codes(&of["alternates"]),
        konami_id: some(&of["konami"]),
        tcg_date: words(&of["tcgDate"]),
        ocg_date: words(&of["ocgDate"]),
        formats: of["formats"].as_array().expect("formats").iter().map(text).collect(),
        genesys_points: some(&of["points"]),
        ..Card::default()
    }
}

/// One of the made-up decks: its name, its cards and its payload.
struct Kept {
    name: String,
    deck: Deck,
    extended: Option<Object>,
}

impl Kept {
    fn read(of: &Value) -> Self {
        let extended = (!of[4].is_null()).then(|| match json::parse(&of[4].to_string()) {
            Ok(Element::Object(object)) => object,
            other => panic!("no payload: {other:?}"),
        });
        Kept {
            name: text(&of[0]),
            deck: Deck { main: codes(&of[1]), extra: codes(&of[2]), side: codes(&of[3]) },
            extended,
        }
    }
}

/// The scripts of one part, and what they are played with.
struct Asked {
    today: String,
    cards: Vec<Card>,
    decks: Vec<Kept>,
    scripts: Vec<Value>,
    /// Where they are kept.
    file: PathBuf,
}

impl Asked {
    fn read(part: &str) -> Self {
        let folder = std::env::var("NEUE_BUILDER_ASKED")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/builder").to_string());
        let file = format!("{folder}/{part}.json");
        let whole = std::fs::read_to_string(answers::kept(file.as_ref())).unwrap_or_else(|why| panic!("{file}: {why}"));
        let mut all: Value = serde_json::from_str(&whole).expect("JSON");
        let Value::Array(scripts) = all["scripts"].take() else { panic!("no scripts in {file}") };
        Asked {
            today: text(&all["today"]),
            cards: all["cards"].as_array().expect("cards").iter().map(card).collect(),
            decks: all["decks"].as_array().expect("decks").iter().map(Kept::read).collect(),
            scripts,
            file: file.into(),
        }
    }
}

/// A script being played: the builder, and what is kept between its steps.
struct Played<'a> {
    asked: &'a Asked,
    app: App,
    laid: drops::Laid,
    room: words::Room,
    /// Where its library is, for a part that has one.
    folder: Option<tempfile::TempDir>,
    /// The notes with an Undo said so far.
    notes: Vec<Toast>,
    /// Ids made as it is played, by the order they were first met in.
    made: Vec<String>,
}

/// Whether the app made `id` itself.
fn minted(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("g-").or_else(|| id.strip_prefix("q-")) else { return false };
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    rest.len() >= 5 && rest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn ids(of: &[CardId]) -> Value {
    of.iter().map(|id| id.0).collect()
}

impl<'a> Played<'a> {
    fn of(asked: &'a Asked, on: usize) -> Self {
        let mut state = BuilderState::new(
            asked.cards.clone(),
            Deck::default(),
            "",
            deck_groups_codec::StoredGroups::default(),
            &asked.today,
        );
        let kept = &asked.decks[on];
        state.load(StoredDeck {
            entry: DeckEntry {
                id: format!("deck-{on}"),
                name: kept.name.clone(),
                deck: kept.deck.clone(),
                created_at: 0,
                updated_at: 0,
                notes: String::new(),
            },
            extended: kept.extended.clone(),
        });
        let app = App::new(state, Faces::new());
        Played {
            asked,
            app,
            laid: drops::Laid::default(),
            room: words::Room::default(),
            folder: None,
            notes: Vec::new(),
            made: Vec::new(),
        }
    }

    fn met(&mut self, id: &str) {
        if minted(id) && !self.made.iter().any(|own| own == id) {
            self.made.push(id.to_string());
        }
    }

    fn named(&self, id: &str) -> String {
        let at = self.made.iter().position(|own| own == id);
        at.map_or_else(|| id.to_string(), |at| format!("{}-<{}>", &id[..1], at + 1))
    }

    fn renamed(&self, of: Value) -> Value {
        match of {
            Value::String(s) => Value::String(self.named(&s)),
            Value::Array(all) => all.into_iter().map(|v| self.renamed(v)).collect(),
            Value::Object(all) => {
                Value::Object(all.into_iter().map(|(k, v)| (self.named(&k), self.renamed(v))).collect())
            }
            other => other,
        }
    }

    fn group(&self, at: &Value) -> Option<String> {
        let at = usize::try_from(number(at)).ok()?;
        self.app.builder.groups.groups.ordered().get(at).map(|group| group.id.clone())
    }

    fn set(&self, at: &Value) -> String {
        let at = usize::try_from(number(at)).expect("a place");
        self.app.builder.groups.sets.sets.get(at).map_or_else(|| "nowhere".to_string(), |set| set.id.clone())
    }

    /// The card a hand has at a place of the deck: one that is there, and that the pool knows.
    fn card_at(&self, section: DeckSection, at: &Value) -> Option<Card> {
        let id = *self.app.builder.deck.section(section).get(usize::try_from(number(at)).ok()?)?;
        self.app.builder.cards.by_id(id).cloned()
    }

    fn card(&self, id: &Value) -> Card {
        self.app.builder.cards.by_id(CardId(number(id))).expect("a card of the pool").clone()
    }

    /// The deck changed as Ai changes it: its first two cards gone and `cards` put in, `said` with an Undo.
    fn ai_edits(&mut self, cards: &Value, said: &str) {
        let state = &mut self.app.builder;
        let main = state.deck.main.iter().copied().skip(2).chain(codes(cards)).collect();
        state.set_cards(state.deck.with(DeckSection::Main, main), said);
    }

    /// The Undo of the note `at`, pressed now.
    fn back(&mut self, at: &Value) {
        self.app.builder.toast = Some(self.notes[usize::try_from(number(at)).expect("a note")].clone());
        self.app.builder.take_back();
    }

    fn said(&mut self) -> Value {
        // That a card added is not legal is said here and not there ([`BuilderState::tell_barred`]).
        let toast = self.app.builder.toast.take().filter(|toast| !toast.words.starts_with("Added. "));
        let Some(toast) = toast else { return Value::Null };
        let said = json!([toast.words, toast.undo()]);
        if toast.undo() {
            self.notes.push(toast);
        }
        said
    }

    /// The builder as it stands, each part by its name.
    fn stands(&mut self) -> Map<String, Value> {
        let groups = self.app.builder.stored_groups();
        let all = groups.groups.groups.iter().map(|g| &g.id).chain(groups.goals.iter().map(|goal| &goal.id));
        let sets =
            groups.sets.sets.iter().flat_map(|s| std::iter::once(&s.id).chain(s.groups.groups.iter().map(|g| &g.id)));
        for id in all.chain(sets) {
            self.met(id);
        }
        if let Some(id) = self.app.builder.draft.as_ref().and_then(|draft| draft.editing.clone()) {
            self.met(&id);
        }
        let s = &self.app.builder;
        let payload = deck_groups_codec::write(s.extended.as_ref(), &groups).map_or(Value::Null, |p| {
            serde_json::from_str(&json::write(&Element::Object(p)).expect("JSON")).expect("JSON")
        });
        let (done, undone) = s.told();
        let issues = s.issues();
        let stops = issues.iter().filter(|i| i.severity == IssueSeverity::Error).count();
        let deck = &s.deck;
        let whole = deck.main.iter().chain(&deck.extra).chain(&deck.side);
        let pool = &self.asked.cards;
        let draft = s
            .draft
            .as_ref()
            .map(|d| json!([d.editing.as_ref().map(|id| self.named(id)), d.name, d.color, ids(&d.selection)]));
        let mut held = String::new();
        let mut lands = Vec::new();
        for c in pool {
            for section in DeckSection::ENTRIES {
                let _ = write!(held, "{:x}", s.copies_in(c, section));
            }
            let from = std::iter::once(None).chain(DeckSection::ENTRIES.into_iter().map(Some));
            lands.push(
                from.map(|from| {
                    let to = DeckSection::ENTRIES.into_iter().enumerate();
                    to.filter(|(_, to)| s.can_drop(c, from, *to)).map(|(n, _)| 1 << n).sum::<i32>().to_string()
                })
                .collect::<String>(),
            );
        }
        let out = json!({
            "main": ids(&deck.main), "extra": ids(&deck.extra), "side": ids(&deck.side),
            "name": s.name, "id": s.deck_id, "unsaved": s.dirty,
            "payload": self.renamed(payload),
            "out": s.groups_on, "alone": s.alone.as_ref().map(|id| self.named(id)),
            "draft": draft,
            "in": whole.map(|id| groups.groups.group_of(*id).map(|id| self.named(id))).collect::<Vec<_>>(),
            "undo": done, "redo": undone,
            "issues": [stops, issues.len() - stops],
            "copies": pool.iter().map(|c| s.remaining(c).to_string()).collect::<String>(),
            "held": held,
            "lands": lands.join(" "),
        });
        let Value::Object(out) = out else { unreachable!() };
        out
    }

    /// Something of the groups pressed, by its name on the page.
    fn press(&mut self, what: &str, id: Option<String>) {
        if let Some(id) = id {
            assert!(drafting::chose(&mut self.app.builder, &format!("{what}{id}")), "{what}");
        }
    }

    /// One step of `edits.json`, and what it answers.
    fn edit(&mut self, step: &Value) -> Value {
        let what = step[0].as_str().expect("a step");
        match what {
            "add" => return self.app.builder.add_card(&self.card(&step[1]), section(&step[2])).into(),
            "add at" => {
                return self.app.builder.add_card_at(&self.card(&step[1]), section(&step[2]), number(&step[3])).into();
            }
            "count" => {
                self.app.builder.set_count(&self.card(&step[1]), section(&step[2]), number(&step[3]));
            }
            "move" => {
                let (from, to) = (section(&step[1]), section(&step[3]));
                let Some(card) = self.card_at(from, &step[2]) else { return Value::Null };
                return self.app.builder.move_card_to(&card, from, number(&step[2]), to, number(&step[4])).into();
            }
            "remove" => {
                let from = section(&step[1]);
                let Some(card) = self.card_at(from, &step[2]) else { return Value::Null };
                return self.app.builder.remove_at(&card, from, number(&step[2])).into();
            }
            "remove all" => {
                if let Some(card) = self.app.builder.cards.by_id(CardId(number(&step[1]))).cloned() {
                    self.app.builder.remove_all_copies(&card, section(&step[2]));
                }
            }
            "order" => return self.app.builder.reorder_section(section(&step[1]), codes(&step[2])).into(),
            "fitted" => self.app.builder.set_fitted_order(codes(&step[1])),
            "cards" => {
                let deck = Deck { main: codes(&step[1]), extra: codes(&step[2]), side: codes(&step[3]) };
                self.app.builder.set_cards(deck, step[4].as_str().expect("words"));
            }
            "adopt" => {
                let kept = &self.asked.decks[usize::try_from(number(&step[1])).expect("a deck")];
                self.app.builder.adopt(kept.deck.clone(), step[2].as_str().expect("a name"), kept.extended.clone());
            }
            "new" => self.app.builder.new_deck(),
            "rename" => {
                let name = text(&step[1]);
                if name != self.app.builder.name {
                    (self.app.builder.name, self.app.builder.dirty) = (name, true);
                }
            }
            "groups" => self.app.builder.set_groups(step[1] == true),
            "undo" => self.app.builder.undo(),
            "redo" => self.app.builder.redo(),
            "travel" => self.app.builder.travel(number(&step[1])),
            "back" => self.back(&step[1]),
            _ => self.grouped(what, step),
        }
        Value::Null
    }

    /// A step of `edits.json` that is about the groups, their sets or the deck's questions.
    fn grouped(&mut self, what: &str, step: &Value) {
        match what {
            "alone" => self.press(drafting::SQUARE, self.group(&step[1])),
            "group name" => {
                if let Some(id) = self.group(&step[1]) {
                    self.app.builder.name_group(&id, step[2].as_str().expect("a name"));
                }
            }
            "group colour" => self.press(&format!("{}{}:", drafting::HUE, step[2]), self.group(&step[1])),
            "group move" => {
                self.press(if step[2] == 1 { drafting::DOWN } else { drafting::UP }, self.group(&step[1]));
            }
            "group delete" => self.press(drafting::DELETE, self.group(&step[1])),
            "assign" => {
                let to = if step[2].is_null() { None } else { self.group(&step[2]) };
                if step[2].is_null() || to.is_some() {
                    self.app.builder.assign_card_to_group(CardId(number(&step[1])), to.as_deref());
                }
            }
            "draw up" => self.app.builder.start_draft(some(&step[1]).map(CardId)),
            "edit group" => self.press(drafting::CARDS, self.group(&step[1])),
            "vote" => self.app.builder.vote(CardId(number(&step[1]))),
            "draft name" => {
                if let Some(draft) = &mut self.app.builder.draft {
                    draft.name = text(&step[1]);
                }
            }
            "draft colour" => self.press(drafting::DRAFT_HUE, Some(step[1].to_string())),
            "draft save" => self.press(drafting::DRAFT_SAVE, Some(String::new())),
            "draft cancel" => self.press(drafting::DRAFT_CANCEL, Some(String::new())),
            "draft delete" => self.press(drafting::DRAFT_DELETE, Some(String::new())),
            "set use" => self.app.builder.use_group_set(&self.set(&step[1])),
            "set add" => self.app.builder.add_group_set(step[1] == true),
            "set name" => self.app.builder.rename_group_set(&self.set(&step[1]), step[2].as_str().expect("a name")),
            "set delete" => self.app.builder.delete_group_set(&self.set(&step[1])),
            "goal" => {
                let there =
                    self.app.builder.groups.goals.get(usize::try_from(number(&step[1])).expect("a place")).cloned();
                let mut goal =
                    there.unwrap_or_else(|| HandGoal::blank(&format!("q-{:08x}", 0x10000 + self.made.len())));
                goal.name = kotlin::trim(step[2].as_str().expect("a name")).to_string();
                if number(&step[3]) >= 0 {
                    let id = self.group(&step[3]).unwrap_or_else(|| hand_goal::UNGROUPED.to_string());
                    goal = goal.with(&id, Ask::ENTRIES[usize::try_from(number(&step[4])).expect("an ask")]);
                }
                goal.condition = text(&step[5]);
                if !goal.is_empty() {
                    self.app.builder.ask(&goal);
                }
            }
            "goal delete" => {
                let at = usize::try_from(number(&step[1])).expect("a place");
                if at < self.app.builder.groups.goals.len() {
                    let mut left = self.app.builder.groups.goals.clone();
                    left.remove(at);
                    self.app.builder.update_goals(left);
                }
            }
            other => panic!("no such step: {other}"),
        }
    }
}

/// How a part's script is begun, how a step of it is done, and what it leaves.
struct Part {
    begins: for<'a> fn(&'a Asked, usize) -> Played<'a>,
    does: fn(&mut Played<'_>, &Value) -> Value,
    leaves: fn(&mut Played<'_>) -> Map<String, Value>,
}

/// The scripts of `part` played, each step done by `does`; the first difference of each script, in words.
fn differences(asked: &Asked, part: &Part) -> Vec<String> {
    let mut wrong = Vec::new();
    for script in &asked.scripts {
        let mut played = (part.begins)(asked, usize::try_from(number(&script["on"])).expect("a deck"));
        let steps = script["steps"].as_array().expect("steps");
        // Where answers are written (`NEUE_ANSWERS_WRITE=1`), it is played to its end for that.
        if let Some(mut own) = Written::of(&asked.file, "builder/BuilderFixtureTest.kt", script, &[]) {
            own.begins(&steps[0], (part.leaves)(&mut played));
            for (n, step) in steps.iter().enumerate().skip(1) {
                let answer = (part.does)(&mut played, &step[0]);
                let answer = if answer == drops::felt(&step[1]) { step[1].clone() } else { answer };
                let said = played.said();
                own.step(n, step, (step[0].clone(), answer), said, (part.leaves)(&mut played));
            }
            own.ends();
            continue;
        }
        let mut stands = steps[0].as_object().expect("how it stands").clone();
        let mut seen = |n: usize, step: &Value, want: &Map<String, Value>, got: &Map<String, Value>| {
            let off: Vec<String> = want
                .iter()
                .filter(|(key, value)| got.get(*key) != Some(value))
                .map(|(key, value)| {
                    format!("  {key}\n    Kotlin {value}\n    Rust   {}", got.get(key).unwrap_or(&Value::Null))
                })
                .collect();
            if !off.is_empty() {
                wrong.push(format!("script {}, step {n}, {step}\n{}", script["script"], off.join("\n")));
            }
            off.is_empty()
        };
        if !seen(0, &Value::Null, &stands, &(part.leaves)(&mut played)) {
            continue;
        }
        for (n, step) in steps.iter().enumerate().skip(1) {
            let answer = (part.does)(&mut played, &step[0]);
            let said = played.said();
            for (key, value) in step[3].as_object().expect("what changed") {
                stands.insert(key.clone(), value.clone());
            }
            let mut want = stands.clone();
            want.insert("answers".into(), drops::felt(&step[1]));
            want.insert("says".into(), step[2].clone());
            let mut got = (part.leaves)(&mut played);
            got.insert("answers".into(), answer);
            got.insert("says".into(), said);
            if !seen(n, &step[0], &want, &got) {
                break;
            }
        }
    }
    wrong
}

fn held(part: &str, does: &Part) {
    let asked = Asked::read(part);
    let wrong = differences(&asked, does);
    assert!(
        wrong.is_empty(),
        "{} of {} scripts differ\n{}",
        wrong.len(),
        asked.scripts.len(),
        wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n\n")
    );
}

#[test]
fn the_deck_s_edits_are_kotlin_s() {
    let part = Part { begins: |a, on| Played::of(a, on), does: |p, step| p.edit(step), leaves: |p| p.stands() };
    held("edits", &part);
}

#[test]
fn a_card_carried_lands_where_kotlin_s_does() {
    let part = Part { begins: |a, on| Played::of(a, on), does: |p, step| p.carried(step), leaves: |p| p.in_the_air() };
    held("drops", &part);
}

#[test]
fn a_press_a_menu_and_a_key_do_what_kotlin_s_do() {
    let part = Part { begins: |a, on| Played::of(a, on), does: |p, step| p.handed(step), leaves: |p| p.chosen() };
    held("hands", &part);
}

#[test]
fn what_is_not_saved_is_kept_as_kotlin_keeps_it() {
    let part = Part {
        begins: |a, on| Played::in_a_library(a, on),
        does: |p, step| p.keeps(step),
        leaves: |p| p.in_the_library(),
    };
    held("kept", &part);
}

#[test]
fn what_it_says_of_the_deck_and_how_its_groups_stand_are_kotlin_s() {
    let part = Part { begins: |a, on| Played::of(a, on), does: |p, step| p.told(step), leaves: |p| p.said_of() };
    held("words", &part);
}
