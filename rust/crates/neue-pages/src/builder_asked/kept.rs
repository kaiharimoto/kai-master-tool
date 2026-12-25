//! What becomes of a deck that is not saved (`kept.json`): the ways another takes its place, the question of one never saved,
//! Auto save, a library that refuses to be written, and what is owed as the app closes; held to [`unsaved`](crate::unsaved),
//! [`library`](crate::library) and [`imports`](crate::imports).

use neue_core::json::{self, Element};
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_core::ydk::ydk_codec;
use neue_profile::DataRoot;
use neue_store::decks;
use serde_json::{Map, Value, json};

use super::{Asked, Played, ids, number, text};
use crate::shell::Notes;
use crate::{card_menu, imports, library, pages, unsaved};

fn id(of: &Value) -> String {
    format!("deck-{of}")
}

/// Whether the library is written to.
fn refuses(played: &Played<'_>, on: bool) {
    let library = played.app.library.as_ref().expect("a library");
    for what in ["INSERT", "UPDATE"] {
        library.execute_batch(&format!("DROP TRIGGER IF EXISTS refused_{what}")).expect("let go");
        if on {
            let ends = format!(
                "CREATE TRIGGER refused_{what} BEFORE {what} ON deckEntity BEGIN SELECT RAISE(ABORT, 'no room'); END"
            );
            library.execute_batch(&ends).expect("refused");
        }
    }
}

/// Whether the deck there holds anything that is not saved.
fn owes(played: &Played<'_>) -> bool {
    let state = &played.app.builder;
    state.dirty && (state.deck_id.is_some() || state.deck.total_cards() > 0)
}

impl<'a> Played<'a> {
    /// On a library of its own, with every made-up deck in it.
    pub(super) fn in_a_library(asked: &'a Asked, on: usize) -> Self {
        let mut played = Self::of(asked, on);
        let folder = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&folder.path().join("data")).expect("a data folder");
        let library = neue_store::open(&root).expect("a library");
        for (n, kept) in asked.decks.iter().enumerate() {
            decks::save(&library, &format!("deck-{n}"), &kept.name, &kept.deck, kept.extended.as_ref(), "", 1)
                .expect("saved");
        }
        (played.app.library, played.app.folder, played.folder) = (Some(library), Some(root), Some(folder));
        played.app.update_settings(|s| s.auto_save_on = false);
        played
    }

    /// One step of `kept.json`, and what it answers.
    pub(super) fn keeps(&mut self, step: &Value) -> Value {
        self.app.notes = Notes::default();
        let app = &mut self.app;
        match step[0].as_str().expect("a step") {
            "add" => {
                let card = app.builder.cards.by_id(CardId(number(&step[1]))).expect("a card").clone();
                card_menu::add(&mut app.builder, &card, false);
            }
            "less" => {
                let first = app.builder.deck.main.first().and_then(|id| app.builder.cards.by_id(*id)).cloned();
                if let Some(card) = first {
                    app.builder.remove_at(&card, DeckSection::Main, 0);
                }
            }
            "rename" => {
                let name = text(&step[1]);
                if name != app.builder.name {
                    (app.builder.name, app.builder.dirty) = (name, true);
                }
            }
            "auto" => app.update_settings(|s| s.auto_save_on = step[1] == true),
            "new" => unsaved::new_deck(app),
            "open" => pages::decks::open_deck(app, &id(&step[1])),
            "import" => {
                let kept = &self.asked.decks[usize::try_from(number(&step[1])).expect("a deck")];
                let text = ydk_codec::write(&kept.deck, Some("a friend"), kept.extended.as_ref()).expect("a file");
                imports::scanned(app, &text);
            }
            "step to" => library::open_kept(app, &id(&step[1])),
            // As the host does what Ctrl S asked for.
            "save" => {
                library::save_builder(app).expect("saved");
                let said = library::saved_words(app);
                app.builder.say(said);
            }
            "ai edits" => self.ai_edits(&step[1], &text(&step[2])),
            "ai makes" => {
                let kept = &self.asked.decks[usize::try_from(number(&step[1])).expect("a deck")];
                if library::keep_standing(app) {
                    let name = if kept.name.is_empty() { "Made" } else { &kept.name };
                    app.builder.adopt(kept.deck.clone(), name, kept.extended.clone());
                    library::save_builder(app).expect("saved");
                }
            }
            "ai saves" => library::save_builder(app).expect("saved"),
            "back" => self.back(&step[1]),
            "due" | "closing" => {
                if owes(self) && self.app.builder.prefs.auto_save {
                    library::save_builder(&mut self.app).expect("saved");
                }
            }
            "undo" => app.builder.undo(),
            "groups" => app.builder.set_groups(step[1] == true),
            "refuses" => refuses(self, step[1] == true),
            "answer" => match step[1].as_str().expect("an answer") {
                "stay" => {
                    app.close_dialog();
                }
                how => {
                    app.with_dialog(|dialog, app| (dialog.chose(app, &format!("unsaved:{how}")), ()));
                }
            },
            other => panic!("no such step: {other}"),
        }
        // A window that was not written says so in a note of its own, in the database's words.
        let said = self.app.notes.said().map_or("", |note| note.words());
        if said.starts_with("The deck was not saved: ") {
            assert!(said.len() > 24, "{said}");
            self.app.builder.say("The deck was not saved");
        }
        Value::Null
    }

    /// The deck on the builder, the question asked of it, and every deck of the library.
    pub(super) fn in_the_library(&mut self) -> Map<String, Value> {
        let kept = ["main", "extra", "side", "name", "unsaved", "out", "undo", "redo"];
        let mut out: Map<String, Value> =
            self.stands().into_iter().filter(|(key, _)| kept.contains(&key.as_str())).collect();
        let named = |id: &str| if id.starts_with("deck-") { id.to_string() } else { "new".to_string() };
        let library = self.app.library.as_ref().expect("a library");
        let mut fresh = Vec::new();
        for stored in decks::all(library).expect("read") {
            let entry = &stored.entry;
            let extended = stored.extended.as_ref().map(|payload| {
                let text = json::write(&Element::Object(payload.clone())).expect("JSON");
                serde_json::from_str::<Value>(&text).expect("JSON")
            });
            let deck = &entry.deck;
            let kept = json!([entry.name, ids(&deck.main), ids(&deck.extra), ids(&deck.side), extended]);
            if entry.id.starts_with("deck-") {
                out.insert(format!("kept {}", entry.id), kept);
            } else {
                fresh.push(kept.to_string());
            }
        }
        fresh.sort_by(|a, b| neue_core::kotlin::compare(a, b));
        let fresh: Vec<Value> = fresh.iter().map(|deck| serde_json::from_str(deck).expect("JSON")).collect();
        out.insert("id".into(), self.app.builder.deck_id.as_deref().map(named).into());
        out.insert("asks".into(), unsaved::asked(&self.app).into());
        out.insert("kept".into(), fresh.into());
        out
    }
}
