//! The middle step of the round trip of every store (`docs/release/DATA.md`): the made-up folder the Kotlin app wrote with one of
//! each is opened by the app's own holders, one thing is changed in each store as its page changes it, and the app closes. The
//! Kotlin app then reads the folder again (`EveryStoreTest`). `tools/rewrite/stores.sh` runs the three.
//!
//! `NEUE_STORES_HOME` names the folder Kotlin wrote and `NEUE_STORES_BACK` where this app leaves it; without them there is nothing
//! to do. The first is read only: everything happens on a copy, in a folder of the preview's own.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_ai::crews::reviews::Reviews;
use neue_ai::crews::schedules::Schedules;
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::talks::Talks;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::chat::{AiSession, ChatTurn, Part, SESSION_JSON, ToolResult, ToolUse};
use neue_core::ai::course::replay_library;
use neue_core::ai::predict::predictions;
use neue_core::ai::swarm::keep::keep_journal::{self, JournalEntry};
use neue_core::ai::swarm::swarm_paths;
use neue_core::companion::session::{LifeChange, Player};
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::fx_trust::FxPlayedUse;
use neue_core::duel::effects::goldfish::target_draft::{BoardPlace, Needed, TargetDraft};
use neue_core::duel::lounge::lounge_wire::{self, DeckGet, DeckSave, Hi, LoungeWire};
use neue_core::duel::mapper::board_library;
use neue_core::duel::mapper::stress::stress_suite::StressSet;
use neue_core::json::{self, Element};
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::shootout::model::trial::Answer as Judged;
use neue_core::site::site_publish;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_host::companion::Matches;
use neue_host::log::Log;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::AiState;
use neue_pages::ai::swarm::journal;
use neue_pages::desk::{Button, Input};
use neue_pages::effects::goldfish::GoldfishRuns;
use neue_pages::effects::{Effects, Tab};
use neue_pages::lounge::host::{Around, LoungeHost};
use neue_pages::mapper::Mappers;
use neue_pages::mapper::puzzles::Puzzles;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::prep::Prep;
use neue_pages::present::holder::Presentations;
use neue_pages::present::takes::Takes;
use neue_pages::reader::{page, shelf};
use neue_pages::seminars::{self, Seminars};
use neue_pages::shell::PageId;
use neue_pages::shootout::Shootouts;
use neue_pages::site;
use neue_pages::study::Studies;
use neue_pages::study::{self, shelf::ReplayShelf};
use neue_pages::tools::{self, Caller};
use neue_pages::versions::Versions;
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;
use neue_pages::{backups, effects, library, own_art};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

#[path = "every_store/stands.rs"]
mod stands;

use stands::{Browses, GitHub, Hears, NoCards};

/// The Kotlin app's database, by its own name.
const KOTLIN: &str = "kai_master_tool.db";
/// What the preview refuses in a folder of its own, which the switch does not: the other app's lock.
const LEFT: [&str; 1] = ["neue.lock"];

fn copy(from: &Path, to: &Path, names: &dyn Fn(&str) -> Option<String>) {
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("a folder").map(|entry| entry.expect("a file")) {
        let name = entry.file_name().into_string().expect("a name");
        let Some(name) = names(&name) else { continue };
        if entry.path().is_dir() {
            copy(&entry.path(), &to.join(name), names);
        } else {
            fs::copy(entry.path(), to.join(name)).expect("copied");
        }
    }
}

struct Round {
    host: Host,
    /// Whether a later version's keys are in the documents.
    later: bool,
    /// What was changed, by the file and the way down to it in it.
    changed: Vec<(String, String)>,
}

impl Round {
    /// Whatever is on its way done, and the page laid out again.
    fn settled(&mut self) {
        for _ in 0..12 {
            self.host.dispatch(Input::Tick);
            // What was changed by its holder rather than by a press is drawn too.
            self.host.invalidate();
            self.host.lay_out();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Settled until `done`.
    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Host) -> bool) {
        let begun = Instant::now();
        while !done(&mut self.host) {
            assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came");
            self.host.dispatch(Input::Tick);
            self.host.invalidate();
            self.host.lay_out();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn read(&self, path: &str) -> String {
        let bytes = self.host.app.folder.as_ref().expect("a folder").read(path).expect("a file");
        String::from_utf8(bytes).expect("text")
    }

    /// One of Ai's tools, which reach a store by the page's own holder.
    fn tool(&mut self, name: &str, input: &str) -> String {
        let said = self.asked(name, input);
        assert!(!said.is_error, "{name}: {}", said.content);
        said.content
    }

    /// One that says no.
    fn refused(&mut self, name: &str, input: &str) -> String {
        let said = self.asked(name, input);
        assert!(said.is_error, "{name}: {}", said.content);
        said.content
    }

    fn asked(&mut self, name: &str, input: &str) -> ToolResult {
        let Element::Object(input) = json::parse(input).expect("JSON") else { panic!("not an object") };
        let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
        let calls = self.host.app.with(|host: &mut tools::Host, _| host.calls());
        let waiting = calls.ask(call, Caller::default);
        let mut said = None;
        self.until(name, |_| {
            said = said.take().or_else(|| waiting.now());
            said.is_some()
        });
        said.expect("an answer")
    }

    /// What can be pressed, for what is said when something cannot.
    fn names(&mut self) -> Vec<String> {
        self.host
            .lay_out()
            .map(|page| page.placed.presses().into_iter().map(|(p, _)| p.name.clone()).collect())
            .unwrap_or_default()
    }

    fn has(&mut self, name: &str) -> bool {
        self.host.lay_out().is_some_and(|page| page.placed.press_at(name).is_some())
    }

    fn press(&mut self, name: &str) {
        let r = self
            .host
            .lay_out()
            .expect("a page")
            .placed
            .press_at(name)
            .unwrap_or_else(|| panic!("nothing called {name}: {:?}", self.names()));
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.host.dispatch(Input::Moved(x, y));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
        self.settled();
    }

    /// A settings document's change. One that holds a key this version does not know is never saved over (`prefs::save_over`):
    /// it is left whole, the person is told, and the change lasts while the app is open.
    fn settings(&mut self, file: &str, at: &[&str]) {
        if !self.later {
            self.changes(file, at);
        }
    }

    fn changes(&mut self, file: &str, at: &[&str]) {
        self.changed.extend(at.iter().map(|at| (file.to_string(), (*at).to_string())));
    }
}

/// The day a run is written down on.
struct ThatDay;

impl Clock for ThatDay {
    fn now(&self) -> i64 {
        AT
    }
    fn today(&self) -> String {
        "2026-12-01".into()
    }
}

/// The made-up deck, and one of its cards.
const DECK: &str = "example-lanterns";
/// The other one.
const KITES: &str = "example-kites";
const LANTERN: i32 = 900_000_001;
/// When everything in the folder was made (`Samples.AT`).
const AT: i64 = 1_797_800_000_000;
const NOW: i64 = 1_797_893_759_000;

impl Round {
    /// The database: the deck saved from the builder, a setting, a web renamed, a game logged.
    fn the_library(&mut self) {
        let app = &mut self.host.app;
        library::open_kept(app, DECK);
        app.builder.deck.side.push(CardId(LANTERN + 35));
        library::save_builder(app).expect("saved");
        self.changes(&format!("{KOTLIN}#deck-{DECK}.json"), &["/side", "/updatedAtEpochMs"]);
        let app = &mut self.host.app;
        app.update_settings(|settings| {
            settings.ai.enabled = true;
            settings.ai.brain_insights = true;
            settings.ai.tiers.write = "allow".into();
            settings.ai.connections.iter_mut().for_each(|c| c.ceiling.write = "allow".into());
        });
        self.settings(
            &format!("{KOTLIN}#neue.ui.json"),
            &["/ai/enabled", "/ai/brainInsights", "/ai/tiers", "/ai/connections/0/ceiling/write", "/world/open"],
        );
        let app = &mut self.host.app;
        let web = app.with(|webs: &mut Webs, _| webs.library().webs[0].id.clone());
        app.with(|webs: &mut Webs, app| webs.rename(app, &web, "Another field"));
        self.settings(&format!("{KOTLIN}#neue.webs.json"), &["/webs/0/name", "/webs/0/updatedAtEpochMs"]);
        let app = &mut self.host.app;
        app.with(|prep: &mut Prep, app| {
            let mut profile = prep.doc().profile.clone();
            profile.name = "Reed".into();
            prep.set_profile(app, profile);
        });
        self.settings(&format!("{KOTLIN}#neue.prep.json"), &["/profile/name"]);
        self.settled();
    }

    fn what_ai_keeps(&mut self) {
        for (scope, file) in [
            // A deck in a web keeps its notes in the web's file.
            ("deck", "ai/webs/made-up.md".to_string()),
            ("user", "ai/USER.md".to_string()),
            ("agent", "ai/MEMORY.md".to_string()),
            ("guide", format!("ai/guides/{DECK}.md")),
        ] {
            self.tool("memory", &format!(r#"{{"action":"add","scope":"{scope}","text":"Another made-up word."}}"#));
            self.changes(&file, &["text"]);
        }
        self.tool(
            "playbook_write",
            r#"{"op":"add","entry":{"kind":"principle","title":"Count first","body":"Count their hand before the last lantern is spent.","source":"person"}}"#,
        );
        self.changes(&format!("ai/playbooks/{DECK}.json"), &["/updatedAt", "/next"]);
        self.changes(&format!("ai/playbooks/{DECK}.md"), &["rewritten"]);
        self.tool("reader_guide", r#"{"action":"set_front","writing_style":"Plain and short."}"#);
        self.changes(&format!("ai/guides/{DECK}.book.json"), &["/writingStyle", "/updatedAt"]);
        let app = &mut self.host.app;
        let marks = shelf::marks(app, DECK);
        shelf::save_marks(app, DECK, &marks, &marks.note("another-block", "A made-up margin", NOW)).expect("kept");
        self.changes(&format!("ai/guides/{DECK}.notes.json"), &["/version"]);
        self.tool("predict", r#"{"about":"round","chance":0.625,"round":1,"words":"A made-up chance"}"#);
        self.changes("ai/predictions.json", &["/version"]);
        self.tool(
            "deck_propose",
            r#"{"title":"A third","why":"Better (judgment).","evidence":["said by the person"],"ops":[{"op":"add","card":"Example Lantern 20"}]}"#,
        );
        self.changes(&format!("ai/proposals/{DECK}.json"), &["/version"]);
        self.tool(
            "skill_manage",
            r#"{"action":"patch","name":"made-up","old_text":"Made-up words","new_text":"Other words"}"#,
        );
        self.changes("ai/skills/made-up/SKILL.md", &["rewritten"]);
        self.tool("shootout_rubric", r#"{"action":"add","text":"Three lanterns are a clear win."}"#);
        self.changes(&format!("shootout/{DECK}/alone.rubric.md"), &["text"]);
        // The conversation there is, opened in the panel as its row opens it.
        let text = self.read("ai/sessions/made-up.json");
        let session: AiSession = kotlinx::decode(&text, &SESSION_JSON).expect("a conversation");
        self.host.app.with(|ai: &mut AiState, _| ai.show(Some(session)));
        journal::open(&mut self.host.app);
        self.until("the journal", |host| {
            host.lay_out().expect("a page").placed.press_at("ai:journal:good:1:made-up").is_some()
        });
        self.press("ai:journal:good:1:made-up");
        self.changes("ai/feedback.jsonl", &["/9999"]);
        self.press("ai:journal:close");
    }

    /// Something said in the conversation there is, with a picture, and the run that answered it.
    fn the_talk(&mut self, root: &DataRoot) {
        let talks = Talks::new(root.clone());
        let mut session = talks.stored("made-up").expect("the conversation");
        session.title = "Another title".into();
        session.updated_at = NOW;
        let picture = talks.put_picture("made-up", b"made up", "image/png", (1, 1)).expect("kept");
        let mut turn = ChatTurn::user("How many lanterns?", None, NOW, Vec::new());
        turn.parts.push(Part::Image(picture));
        session.turns.push(turn);
        talks.save(&session);
        talks.settle();
        let kept = talks.stored("made-up").expect("the conversation");
        assert_eq!((kept.title.as_str(), kept.turns.len()), ("Another title", 2));
        self.changes("ai/sessions/made-up.json", &["/title", "/updatedAt"]);
        let connection = r#"{"id":"c","provider":"custom","model":"lamp"}"#;
        let connection = kotlinx::decode(connection, &SESSION_JSON).expect("a connection");
        Traces::new(root.clone(), Arc::new(ThatDay)).begin("chat", "made-up", &connection).end(false);
        self.changes("ai/traces/2026-12-01.jsonl", &["/9999"]);
    }

    /// What a deck was taught, and what crews left waiting: one thing more of each.
    fn the_learning(&mut self, root: &DataRoot) {
        self.tool(
            "session_report",
            r#"{"summary":"Another made-up run","learned":["Count first"],"understanding":60,"playing":50,"mirror":40,"why":"Made up"}"#,
        );
        self.changes(&format!("ai/reports/{DECK}.json"), &["/1"]);
        // What the app is testing is judged again by the games there are.
        self.tool("brain_candidates", "{}");
        study::opened_by(&mut self.host.app, Arc::new(Browses));
        let away = ("example-kites", "Example Kites");
        let decks = ["example-kites".to_string()];
        let refused = self.host.app.with(|s: &mut Studies, _| s.repoint("made-up", away, &decks));
        assert_eq!(refused, None, "pointed at another deck");
        self.changes("ai/courses/made-up/course.json", &["/deckId", "/deckName", "/updatedAt"]);
        // A package written beside Kotlin's: with no model to ask, it is written and not let in.
        self.host.app.with(|w: &mut Worlds, app| {
            assert!(w.open_world(app, "made-up"));
            w.write(app, "odds.js", "function main() { return { answer: 1 }; }", "person").expect("written");
        });
        let of = r#"{"path":"odds.js","name":"made_up_too","kind":"instrument","summary":"One"}"#;
        assert!(self.refused("code_propose", of).contains("made_up_too@1 written, not admitted"));
        self.changes(&format!("ai/brain/{DECK}/admitted.json"), &["/9999"]);

        let files: Arc<dyn Files> = Arc::new(AiFiles::new(root.clone()));
        let schedules = Schedules::new(files.clone());
        let one = schedules.read().first().expect("the schedule").clone();
        schedules.pause(&one.id, !one.paused).expect("kept");
        self.changes("ai/schedules.json", &["/0/paused"]);
        // The person agrees with a decision: as Heavy Swarm writes it, which itself runs only beside a window that can reach a model.
        let path = swarm_paths::journal("made-up");
        let decisions = keep_journal::read(files.read(&path).as_deref());
        let agreed = keep_journal::agreement(&decisions, &decisions[0], "desk", NOW, false);
        let agreed = JournalEntry { n: keep_journal::next(&decisions), at: NOW, ..agreed };
        files.append_line(&path, &keep_journal::line(&agreed).expect("a line")).expect("kept");
        self.changes("ai/swarm/made-up/journal.jsonl", &["/9999"]);
        Reviews::new(files).keep("made-up", 1, "Kept at the desk").expect("kept");
        self.changes("ai/crews/made-up/wrote.json", &["/0/state", "/0/why"]);
    }

    /// What a deck was before, a replay read from its page, and a seminar's sound.
    fn the_kept(&mut self) {
        // The other deck's older list put back on the builder, and saved: it is a version again, beside the one it was.
        let versions = Versions::open(&self.host.app, KITES, "Example Kites");
        self.host.app.open_dialog(versions);
        self.settled();
        self.press("versions:back:older");
        library::save_builder(&mut self.host.app).expect("saved");
        self.changes(&format!("{KOTLIN}#deck-{KITES}.json"), &["/main", "/extra", "/side", "/updatedAtEpochMs"]);
        library::open_kept(&mut self.host.app, DECK);
        self.settled();

        self.host.app.with(|shelf: &mut ReplayShelf, app| {
            let all = ReplayShelf::entries(app);
            let gone = all.iter().find(|e| e.id == "100-2").expect("the second");
            shelf.remove(app, gone).expect("written");
            shelf.add(app, "https://www.duelingbook.com/replay?id=100-3", "Another");
        });
        self.until("the replay", |host| host.app.with(|shelf: &mut ReplayShelf, _| shelf.adding().is_none()));
        let added = self.read("ai/replays/library.json");
        let ids: Vec<String> = replay_library::read_index(Some(&added)).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["100-1", "100-3"]);
        // The pages of the day count on from Kotlin's.
        assert_eq!(self.read("ai/courses/pace.txt"), "20808 4");
        self.changes("ai/courses/pace.txt", &["rewritten"]);
        self.changes("ai/replays/library.json", &["/1"]);
        self.changes("ai/replays/100-2.json", &["gone"]);
        self.changes("ai/replays/100-2.md", &["gone"]);

        seminars::opened_by(&mut self.host.app, Arc::new(Hears));
        self.host.app.with(|s: &mut Seminars, app| s.transcribe(app, DECK, "one", false));
        self.until("the seminar", |host| host.app.with(|s: &mut Seminars, _| s.listening().is_none()));
        self.changes(&format!("ai/seminars/{DECK}/one.json"), &["/speech", "/transcription"]);
        assert!(self.read(&format!("ai/seminars/{DECK}/one.json")).contains("Two lanterns."));
    }

    /// A friend who had been to the Lounge comes back by their token: they are who they were, their deck is there, and one more is
    /// kept beside it.
    fn the_lounge(root: &DataRoot) {
        let mut host = LoungeHost::new(Some(root.clone()), || 7);
        let around =
            Around { now: NOW, catalog: &NoCards, cards: None, rules: None, mark: 0, marked: &Vec::new, ai: None };
        let token = Some("not-a-token".to_string());
        host.hear(1, LoungeWire::Hi(Hi { proto: lounge_wire::PROTO, nick: "Made up".into(), token }), &around);
        host.hear(1, LoungeWire::DeckGet(DeckGet { id: "one".into() }), &around);
        let text = format!("#main\n{LANTERN}\n#extra\n!side\n");
        host.hear(
            1,
            LoungeWire::DeckSave(DeckSave { id: None, name: "Two".into(), text, library: None, from: None }),
            &around,
        );
        let heard: Vec<LoungeWire> = host.told().into_iter().filter_map(|(_, wire)| wire).collect();
        assert!(heard.iter().any(|w| matches!(w, LoungeWire::Welcome(w) if w.you == "friend1")), "{heard:?}");
        assert!(heard.iter().any(|w| matches!(w, LoungeWire::Deck(_))), "{heard:?}");
        assert_eq!(root.files("lounge/decks/friend1").expect("the decks").len(), 2);
        host.close(&around);
        assert!(host.unsaid.is_empty(), "{:?}", host.unsaid);
    }

    /// The guide opened, marked up, and put up again.
    fn the_guide(&mut self, root: &DataRoot) {
        let app = &mut self.host.app;
        library::open_kept(app, DECK);
        app.go(PageId::Builder, None);
        self.settled();
        page::open(&mut self.host.app, None);
        self.settled();
        for (wanted, behind) in [("reader:suggest", page::TOOLS), ("suggest:new", page::INDEX)] {
            if !self.has(wanted) {
                self.press(behind);
            }
            self.press(wanted);
        }
        self.changes(&format!("ai/guides/{DECK}.suggestions.json"), &["/version"]);
        self.host.app.close_dialog();
        let github = GitHub::default();
        let secrets = Secrets::new(root.clone(), None);
        secrets.put(site_publish::TOKEN, "a-made-up-token").expect("kept");
        site::reached_by(&mut self.host.app, Arc::new(github.clone()), secrets);
        site::ask(&mut self.host.app, DECK);
        self.until("the repository read", |host| {
            site::follow(&mut host.app);
            host.lay_out().is_some_and(|page| page.placed.press_at("site:publish").is_some())
                && github.0.lock().expect("asked").iter().any(|asked| asked.starts_with("GET"))
        });
        self.settled();
        self.press("site:publish");
        self.until("the page up", |host| {
            site::follow(&mut host.app);
            !site::busy(&host.app)
        });
        let asked = github.0.lock().expect("asked").clone();
        assert!(
            asked.iter().any(|a| a.starts_with("PUT https://api.github.com/repos/rowan/reeds/contents/")),
            "{asked:?}"
        );
        self.changes("site/site.json", &["/title", "/publishedAt", "/bookAt", "/pageHash", "/assetsHash", "/written"]);
    }

    fn the_duel(&mut self) {
        self.host.app.go(PageId::Duel, None);
        self.settled();
        let app = &mut self.host.app;
        app.with(|duels: &mut Duels, app| {
            duels.say(app, "Another made-up word");
            duels.keep_ruling(Some(LANTERN), Some("Example Lantern 1".into()), "It stays.").expect("kept");
            let used = FxPlayedUse { card: LANTERN, script: "another".into(), effect: "1".into() };
            duels.effects.play(&[used], true, NOW);
            duels.remember_line("s h1 m1");
            assert!(duels.open_replay("duel-one", None));
            duels.annotate("A made-up note");
        });
        self.changes("duel/lines.txt", &["text"]);
        self.changes("duel/replays/duel-one.json", &["/entries", "/saved"]);
        let combo =
            format!(r#"{{"action":"save","deck_id":"{DECK}","name":"Another","steps":["ns Example Lantern 1"]}}"#);
        self.tool("duel_combo", &combo);
        self.changes(&format!("duel/combos/{DECK}.json"), &["/version"]);
        self.changes("duel/current.json", &["/cursor"]);
        self.changes("duel/rulings.json", &["/version"]);
        self.changes("effects/played.json", &["/version"]);
        self.settled();
        // A chance given on the duel in play, which then ends: counted beside Kotlin's own, and the chance scored.
        self.tool("predict", r#"{"about":"duel","seat":0,"chance":0.75,"words":"Another made-up chance"}"#);
        self.host.app.with(|duels: &mut Duels, app| {
            duels.close_replay();
            assert!(duels.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1)));
        });
        self.settled();
        let ended = self.host.app.with(|d: &mut Duels, _| (d.records.results.len(), d.records.unread()));
        assert_eq!(ended, (2, 0));
        // A practice game of Prep's, once: which duel it was is written down beside it.
        self.changes("duel/logged.txt", &["rewritten"]);
        self.tool("predict", r#"{"about":"round","chance":0.5,"round":2,"words":"One more"}"#);
        let said = predictions::read(Some(&self.read("ai/predictions.json")));
        assert!(said.iter().any(|p| p.words == "Another made-up chance" && !p.open()), "{said:?}");
    }

    fn the_effects(&mut self) {
        effects::start(&mut self.host.app);
        self.until("the library of effects", |host| host.app.held::<Effects>().is_some_and(|e| e.loaded));
        // Its window on World's desktop, where the goldfish reads the open deck's file.
        self.host.app.with(|w: &mut Worlds, app| assert!(w.open_world(app, "made-up")));
        self.host.app.go(PageId::World, None);
        self.settled();
        self.host.app.with(|w: &mut Worlds, _| w.desk.open(&BuiltInApp::Effects.app()));
        self.host.app.with(|e: &mut Effects, _| e.pane.tab = Tab::Goldfish);
        self.until("the deck's file", |host| host.app.held::<GoldfishRuns>().is_some_and(GoldfishRuns::read));
        let board = TargetDraft::default().add(BoardPlace::Field, &Needed::Card(LANTERN));
        let board = board.board("another", DECK, "person", NOW, &|_| "Example Lantern 1".into());
        self.host.app.with(|g: &mut GoldfishRuns, app| {
            g.put_target(app, board);
        });
        self.until("the board kept", |host| host.app.held::<GoldfishRuns>().is_some_and(|g| !g.filing()));
        self.changes(&format!("effects/goldfish/{DECK}.json"), &["/version"]);
        self.host.app.with(|m: &mut Mappers, app| m.open(app, Some(DECK)));
        self.until("the deck's boards", |host| host.app.held::<Mappers>().is_some_and(Mappers::loaded));
        self.host.app.with(|m: &mut Mappers, _| {
            assert!(m.save_preset("Another"), "{:?}", m.said);
            assert!(m.put_set(&StressSet::new(vec![LANTERN + 1])), "{:?}", m.said);
        });
        let first = self.host.app.with(|m: &mut Mappers, app| {
            let deck = effects::goldfish_deck(app);
            assert!(m.start_hands(app, &deck, 2, true), "{:?}", m.said);
            m.first
        });
        assert!(first);
        self.until("the run", |host| host.app.held::<Mappers>().is_some_and(|m| !m.busy()));
        let mapped = format!("effects/mapper/{DECK}");
        self.changes(&format!("{mapped}/presets.json"), &["/chosen"]);
        self.changes(&format!("{mapped}/suite.json"), &["/version"]);
        self.changes(&format!("{mapped}/run.json"), &[""]);
        self.changes(&format!("{mapped}/library.json"), &["/runs", "/deck", "/library", "/boards", "/keys"]);
        let boards = self.read(&format!("{mapped}/library.json"));
        let boards = board_library::decode(&boards).expect("a library").boards;
        assert!(boards.len() > 1 && boards.iter().any(|b| b.found == AT), "it only grows");
        self.host.app.with(|e: &mut Effects, app| assert!(e.accept(app, LANTERN, "made-up", "It says so")));
        self.changes(&format!("effects/{LANTERN}.review.json"), &["/version"]);
        self.host.app.with(|p: &mut Puzzles, _| p.rename("one", "Another name"));
        self.changes("duel/puzzles/one.json", &["/title", "/record/name"]);
    }

    fn the_pages(&mut self) {
        let app = &mut self.host.app;
        let pixel = fs::read(
            app.folder.as_ref().expect("a folder").file_path(&format!("custom-art/{LANTERN}/1.png")).expect("it"),
        );
        own_art::keep(app, LANTERN, &pixel.expect("a picture"), NOW).expect("kept");
        app.go(PageId::Shootout, None);
        self.settled();
        self.host.app.with(|s: &mut Shootouts, app| s.toggle_lean(app, "Made up role"));
        self.changes(&format!("shootout/{DECK}/alone.priors.json"), &["/leans/0/on", "/by"]);
        self.settled();
        self.host.app.with(|s: &mut Shootouts, _| s.start());
        self.until("a hand", |host| host.app.with(|s: &mut Shootouts, _| s.running()));
        self.settled();
        self.host.app.with(|s: &mut Shootouts, _| s.answer(Judged::LeanWin));
        self.changes(&format!("shootout/{DECK}/alone.json"), &["/version"]);
        self.settled();
        self.host.app.go(PageId::World, None);
        self.settled();
        self.host.app.with(|w: &mut Worlds, app| {
            assert!(w.open_world(app, "made-up"));
            w.write(app, "two.js", "print('two')", "person").expect("written");
        });
        self.settled();
        self.changes("world/made-up/world.json", &["/updated", "/open"]);
        self.changes("world/made-up/desk.json", &["/front", "/tabs/selected", "/cascade", "/windows"]);
        self.changes("world/made-up/log.jsonl", &["/9999"]);
    }

    /// Present: a presentation and a take of it, each renamed.
    fn the_slides(&mut self) {
        self.host.app.go(PageId::Present, None);
        self.host.app.with(|p: &mut Presentations, _| p.ensure_loaded());
        self.until("the presentations", |host| host.app.held::<Presentations>().is_some_and(|p| !p.library.is_empty()));
        self.host.app.with(|p: &mut Presentations, _| {
            let one = p.library[0].clone();
            p.open_it(&one);
            p.rename("Another name");
        });
        self.changes("present/made-up.json", &["/name", "/updatedAt"]);
        self.host.app.with(|t: &mut Takes, app| t.load(app, "made-up"));
        self.until("the takes", |host| host.app.held::<Takes>().is_some_and(|t| !t.takes.is_empty()));
        self.host.app.with(|t: &mut Takes, app| t.rename(app, "one", "Another name"));
        self.until("the take kept", |host| host.app.held::<Takes>().is_some_and(|t| !t.busy()));
        self.changes("present/made-up/takes/one/take.json", &["/name"]);
    }

    fn the_device(&mut self, root: &DataRoot) {
        let mut matches = Matches::open(&Arc::new(root.clone()), || {});
        let mut session = None;
        self.until("the match", |_| {
            session = session.take().or_else(|| neue_host::companion::read(root).ok());
            session.is_some()
        });
        let session = session.expect("a match").change(Player::Me, LifeChange::Subtract, 100, neue_host::wall());
        matches.keep(&session);
        matches.settled();
        self.changes("companion/match.json", &["/version"]);
        Secrets::new(root.clone(), None).put("site:another", "not-a-key").expect("kept");
        self.changes("secrets/credentials.json", &["/another"]);
        let log = Log::started(Arc::new(root.clone()), "2.0.0", |_| 0);
        log.event("a made-up line");
        self.changes("logs/neue.log", &["text"]);
        self.host.app.version = "2.0.0".into();
        backups::opened(&mut self.host.app);
        // Who opened the folder is written at once, and what the version before left is owed until its backup stands.
        self.until("the backup made before a new version", |_| {
            let names = root.files("backups").expect("the folder");
            names.iter().any(|name| name.ends_with(".nmtbackup")) && !names.iter().any(|name| name == "owed.txt")
        });
        assert_eq!(root.read("backups/last-version.txt").expect("who opened it"), b"2.0.0");
        self.changes("backups/last-version.txt", &["rewritten"]);
    }
}

#[test]
fn every_store_the_kotlin_app_wrote_is_opened_and_changed_as_its_page_does() {
    let place = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let (Some(home), Some(back)) = (place("NEUE_STORES_HOME"), place("NEUE_STORES_BACK")) else { return };
    let beside = |of: &Path| PathBuf::from(format!("{}-plain", of.display()));
    round(&home, &back, true);
    round(&beside(&home), &beside(&back), false);
}

/// The same steps over `NEUE_STORES_WORDS`/home, one of whose documents holds a word this version does not know where it knows a few: a step
/// that is refused is written down in `said.txt` and the next goes on. `tools/rewrite/later_words.py` makes the folder and says what
/// became of the document in `back`.
#[test]
fn a_folder_with_a_word_nobody_knows_is_opened_and_changed() {
    let Some(at) = std::env::var_os("NEUE_STORES_WORDS").filter(|at| !at.is_empty()).map(PathBuf::from) else { return };
    let said = Arc::new(Mutex::new(String::new()));
    let hears = Arc::clone(&said);
    std::panic::set_hook(Box::new(move |why| {
        let line = why.to_string().replace('\n', " ");
        hears.lock().expect("said").push_str(&format!("{line}\n"));
    }));
    let (home, own) = (at.join("home"), at.join("data"));
    let root = DataRoot::open_at(&own).expect("a data folder");
    copy(&home, &own, &taken);
    let mut round = opened(&root, false);
    for (name, step) in STEPS {
        said.lock().expect("said").push_str(&format!("# {name}\n"));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| step(&mut round, &root)));
    }
    round.settled();
    round.host.closing();
    drop(round.host);
    copy(&own, &at.join("back"), &left);
    fs::write(at.join("said.txt"), said.lock().expect("said").as_str()).expect("written");
}

/// A file of the Kotlin app's folder by its name in the preview's; none for what the preview refuses.
fn taken(name: &str) -> Option<String> {
    match name {
        KOTLIN => Some(neue_store::FILE.to_string()),
        name => (!LEFT.contains(&name)).then(|| name.to_string()),
    }
}

/// And back: under the names the switched app keeps (`DataRoot::open_taken_at`), and without the preview's own marker.
fn left(name: &str) -> Option<String> {
    match name {
        neue_store::FILE => Some(KOTLIN.to_string()),
        name => (name != neue_profile::MARKER).then(|| name.replace(neue_store::FILE, KOTLIN)),
    }
}

/// One folder opened, changed and left. `later`: its documents hold a key no build knows.
fn round(home: &Path, back: &Path, later: bool) {
    assert!(!back.exists(), "{} is there already", back.display());
    let dir = tempfile::tempdir().expect("a folder");
    let own = dir.path().join("data");
    let root = DataRoot::open_at(&own).expect("a data folder");
    copy(home, &own, &taken);

    let mut round = opened(&root, later);
    for (_, step) in STEPS {
        step(&mut round, &root);
    }
    round.settled();
    // As the window closes.
    round.host.closing();
    let changed = round.changed;
    drop(round.host);

    copy(&own, back, &left);
    for name in LEFT.iter().filter(|name| home.join(name).exists()) {
        fs::copy(home.join(name), back.join(name)).expect("copied");
    }
    let lines: String = changed.iter().flat_map(|(file, at)| [file, "\t", at, "\n"]).collect();
    fs::write(format!("{}.changed.tsv", back.display()), lines).expect("written");
}

/// The app over the folder, with nothing changed yet.
fn opened(root: &DataRoot, later: bool) -> Round {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    host.set_window(1920, 1080, 1.0);
    let mut round = Round { host, later, changed: Vec::new() };
    round.settled();
    round
}

type Step = fn(&mut Round, &DataRoot);

/// What is done over a folder, in order: every page opened, then one thing changed in each store.
const STEPS: [(&str, Step); 13] = [
    ("every page", |round, _| {
        for page in PageId::ALL.into_iter().chain([PageId::Builder]) {
            round.host.app.go(page, None);
            round.settled();
        }
    }),
    ("the library", |round, _| round.the_library()),
    ("what Ai keeps", |round, _| round.what_ai_keeps()),
    ("the talk", Round::the_talk),
    ("the learning", Round::the_learning),
    ("the kept", |round, _| round.the_kept()),
    ("the Lounge", |_, root| Round::the_lounge(root)),
    ("the guide", Round::the_guide),
    ("the duel", |round, _| round.the_duel()),
    ("the effects", |round, _| round.the_effects()),
    ("the pages", |round, _| round.the_pages()),
    ("the slides", |round, _| round.the_slides()),
    ("the device", Round::the_device),
];
