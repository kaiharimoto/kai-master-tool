//! What the memory guard waits for before it starts the app again ([`neue_host::guard::waits_for`]): each of it tried while it
//! goes on, over the line and with nobody there, and the list held to Kotlin's (`perf/AppWork.kt`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::chat::{AiSession, ChatTurn, SESSION_JSON};
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::crew::crew_clearing::EndedCrew;
use neue_core::ai::crew::crew_fold::CrewSnapshot;
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_history::CrewHistory;
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::eval::eval_sets;
use neue_core::ai::evidence::ledger;
use neue_core::ai::helping::{Asker, Ending, Models, Question, Takes as Reads, Watched};
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::day_stop::DayStop;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::duel::action::DuelAction;
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::goldfish::GoldfishSetup;
use neue_core::duel::effects::goldfish::target_draft::{BoardPlace, Needed, TargetDraft};
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::mapper::train::trainer::Found;
use neue_core::duel::matches::ai_match::MatchPlayer;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::duel::matches::series::match_series::SeriesDeck;
use neue_core::duel::matches::series::night_rest::Load;
use neue_core::duel::matches::series::series_compare::SeriesOpponent;
use neue_core::duel::search::ladder::bench;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::present::record::take::Take;
use neue_core::search::card_index::CardIndex;
use neue_core::site::site_publish;
use neue_core::stored::generated::{AiConnection, WebLibrary};
use neue_core::sync::http::{Answer as Back, Http, Request, Unreached};
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_core::update::release_track::{Release, ReleaseAsset, Update};
use neue_core::world::world::YOU;
use neue_host::guard::{Guard, blockers, waits_for};
use neue_host::health::Memory;
use neue_host::log::Log;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::course::Studies;
use neue_pages::ai::crews;
use neue_pages::ai::exams::{self, Examines, Exams, Sitting};
use neue_pages::ai::nights::NightRuns;
use neue_pages::ai::run::{Answer, Begin, Run, Told};
use neue_pages::ai::{AiState, hands, hearing};
use neue_pages::desk::{Button, Input};
use neue_pages::effects::goldfish::GoldfishRuns;
use neue_pages::effects::{Effects, goldfish_deck};
use neue_pages::lab::Labs;
use neue_pages::lounge::center::{self, Center};
use neue_pages::mapper::Mappers;
use neue_pages::mapper::series::{Field, Series};
use neue_pages::mapper::training::Training;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{self, MatchChoice};
use neue_pages::pages::duel::net::Role;
use neue_pages::present::holder::Presentations;
use neue_pages::present::render::Progress;
use neue_pages::present::takes::{self, Rendering, Takes};
use neue_pages::seminars::here::Here;
use neue_pages::shell::{App, Held, PageId};
use neue_pages::shootout::{Exam, Shootouts, View};
use neue_pages::site::{self, Reach};
use neue_pages::sound::sound_over;
use neue_pages::sync::{self, Drive, Ways};
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;
use neue_pages::{backups, updates};
use neue_profile::DataRoot;
use neue_sound::mic::Turn;
use neue_sound::speaker::NoSpeaker;
use neue_sound::{Ask, Heard, Voice};
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use neue_store::secrets::Secrets;
use neue_takes::camera::{Camera, Woken};
use neue_takes::capture::Capture;
use neue_takes::microphone::Microphone;

/// Shootout's made-up answers, as its own tests have them.
#[path = "../../neue-pages/tests/common/shootout.rs"]
#[allow(dead_code)]
mod made_up;

struct Desk {
    _dir: tempfile::TempDir,
    root: Arc<DataRoot>,
    host: Host,
    guard: Guard,
    /// Let go of with the desk: what a thread waits at.
    gates: Vec<Sender<()>>,
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.set_window(1600, 900, 1.0);
        let guard = Guard::new(Log::started(Arc::clone(&root), "Neue 1.2.3", |_| 0), "1.2.3", "Neue 1.2.3 \u{b7} here");
        Self { _dir: dir, root, host, guard, gates: Vec::new() }
    }

    fn app(&mut self) -> &mut App {
        &mut self.host.app
    }

    fn press(&mut self, name: &str) {
        // A page asked for is turned to as the window next hears something.
        self.host.dispatch(Input::Tick);
        self.host.lay_out().expect("a page");
        let laid = self.host.laid().expect("a page");
        let at = laid.placed.press_at(name).unwrap_or_else(|| panic!("no {name}"));
        let (x, y) = (at[0].midpoint(at[2]), at[1].midpoint(at[3]));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
    }

    /// The window hears a tick, as a thread that found something wakes it, until `done`.
    fn until(&mut self, done: impl Fn(&App) -> bool) {
        let begun = Instant::now();
        while !done(&self.host.app) {
            assert!(begun.elapsed() < Duration::from_mins(1), "it never came");
            std::thread::sleep(Duration::from_millis(2));
            self.host.dispatch(Input::Tick);
        }
    }

    /// Something a thread waits at for as long as the desk stands.
    fn gate(&mut self) -> Gate {
        let (open, waits) = channel();
        self.gates.push(open);
        Gate(Arc::new(Mutex::new(waits)))
    }

    /// Ten minutes with nobody there, and the memory over the line: whether the app starts again.
    fn left_alone(&mut self) -> bool {
        let now = self.host.now();
        self.host.app.ambient.input(now - 600_000);
        let memory =
            Memory { own: Some(9_000), resident: Some(1), free: Some(8_000), total: Some(16_384), commit: None };
        self.host.guard(&mut self.guard, &memory)
    }

    fn log(&self) -> String {
        String::from_utf8(self.root.read("logs/neue.log").expect("a log")).expect("words")
    }
}

#[derive(Clone)]
struct Gate(Arc<Mutex<Receiver<()>>>);

impl Gate {
    fn wait(&self) {
        let _ = self.0.lock().expect("the gate").recv();
    }
}

/// An answer that never comes.
struct Silent;

impl Run for Silent {
    fn begin(&mut self, _: Begin) -> Result<(), String> {
        Ok(())
    }
    fn next(&mut self) -> Option<Told> {
        None
    }
    fn answer(&mut self, _: u64, _: Answer) {}
    fn stop(&mut self) -> Option<AiSession> {
        None
    }
    fn clear_results(&mut self, _: i32) -> bool {
        false
    }
    fn forget(&mut self) {}
    fn reads_queue(&self) -> bool {
        true
    }
}

/// A folder, and a GitHub, that say nothing.
impl SyncStore for Gate {
    fn label(&self) -> String {
        "a folder".into()
    }
    fn list(&self, _: &str) -> Result<Vec<String>, SyncError> {
        self.wait();
        Err(SyncError::said("Let go."))
    }
    fn read(&self, _: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.wait();
        Err(SyncError::said("Let go."))
    }
    fn write(&self, _: &str, _: &[u8]) -> Result<(), SyncError> {
        self.wait();
        Err(SyncError::said("Let go."))
    }
    fn delete(&self, _: &str) -> Result<(), SyncError> {
        self.wait();
        Err(SyncError::said("Let go."))
    }
}

impl Ways for Gate {
    fn folder(&self, _: &str, _: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(self.clone()))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.into()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("None here.".into())
    }
    fn drive(&self) -> Option<Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

impl Http for Gate {
    fn send(&self, _: &Request) -> Result<Back, Unreached> {
        self.wait();
        Ok(Back { status: 404, body: Vec::new(), retry_after: None })
    }
}

impl Reach for Gate {
    fn github(&self) -> Box<dyn Http + Send> {
        Box::new(self.clone())
    }
    fn picture(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

fn connected(desk: &mut Desk) {
    let connection = r#"{"id":"one","provider":"local","model":"a-model"}"#;
    let connection: AiConnection = kotlinx::decode(connection, &SESSION_JSON).expect("a connection");
    desk.app().update_settings(|s| {
        s.ai.enabled = true;
        s.ai.connections = vec![connection];
        s.ai.active = Some("one".into());
    });
}

fn answers(desk: &mut Desk) {
    connected(desk);
    desk.app().with(|ai: &mut AiState, _| ai.runs_on(Box::new(Silent)));
    hands::set_open(desk.app(), true);
    desk.press("ai:box");
    desk.host.dispatch(Input::Typed("Look."));
    desk.press("ai:send");
}

/// Test scores open, as tall as all of it, once `name` can be pressed; then it is.
fn presses_in_scores(desk: &mut Desk, name: &str) {
    for _ in 0..12_000 {
        desk.host.dispatch(Input::Tick);
        desk.host.lay_out().expect("a page");
        if desk.host.laid().is_some_and(|laid| laid.placed.press_at(name).is_some()) {
            return desk.press(name);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no {name}");
}

/// Test scores opened, and the thread called `name` held at its first word.
fn holds_in_scores(desk: &mut Desk, name: &'static str) {
    let gate = desk.gate();
    desk.app().waker.bind(move || {
        if std::thread::current().name() == Some(name) {
            gate.wait();
        }
    });
    desk.host.set_window(1600, 6000, 1.0);
    hands::open_scores(desk.app());
}

fn plays_the_ladder(desk: &mut Desk) {
    holds_in_scores(desk, "the ladder's games");
    presses_in_scores(desk, "ai:ladder:play");
}

/// The builder's deck in a web with another, and one line of its playbook checked: the series planned, and begun.
fn plays_the_series(desk: &mut Desk) {
    let builder = &desk.app().builder;
    let (mine, cards) = (builder.deck_id.clone().expect("a deck"), builder.deck.clone());
    let name = builder.cards.by_id(cards.main[0]).expect("a card").name.clone();
    let print = ledger::fingerprint(&cards, Some(&|c| builder.cards.by_id(c)));
    let (id, called, notes) = ("deck-theirs".to_string(), "Theirs".to_string(), String::new());
    let entry = DeckEntry { id, name: called, deck: cards, created_at: 1, updated_at: 1, notes };
    let library = desk.app().library.as_ref().expect("a library");
    decks::put(library, &StoredDeck { entry, extended: None }).expect("kept");
    let web = format!(
        r#"{{"webs":[{{"id":"w","name":"Lake","entries":[{{"deckId":"{mine}","mine":true}},{{"deckId":"deck-theirs"}}]}}]}}"#
    );
    let web: WebLibrary = kotlinx::decode(&web, &SESSION_JSON).expect("a web");
    prefs::save_webs(library, &web).expect("kept");
    desk.app().with(|webs: &mut Webs, app| *webs = Webs::make(app));
    let line = format!(
        r#"{{"id":"p","kind":"LINE","title":"One","needs":["{name}"],"steps":[{{"card":"{name}","action":"Normal Summon"}}],"check":{{"tool":"playbook_check","at":1,"deck":"{print}"}}}}"#
    );
    desk.root.create_dir("ai/playbooks").expect("a folder");
    let book = format!(r#"{{"deckId":"{mine}","entries":[{line}]}}"#);
    desk.root.write(&format!("ai/playbooks/{mine}.json"), book.as_bytes()).expect("kept");
    holds_in_scores(desk, "the playbook's series");
    presses_in_scores(desk, "ai:series:prepare");
    presses_in_scores(desk, "ai:series:start");
}

/// The ladder's first deck open, a card of it written, and whatever thread is called `thread` waiting at its first word.
fn written(desk: &mut Desk, thread: &'static str) -> i32 {
    let opened = &bench::decks()[0];
    let script = fx_ref::all_scripts().into_iter().find(|s| opened.main.contains(&s.card)).expect("one of them");
    desk.root.create_dir("effects").expect("a folder");
    desk.root.write(&format!("effects/{}.json", script.card), FxCodec::encode(&script).as_bytes()).expect("written");
    let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    let b = &mut desk.app().builder;
    b.cards = Arc::new(CardIndex::build(fx_ref::cards()));
    b.deck = Deck { main: ids(&opened.main), extra: ids(&opened.extra), ..Deck::default() };
    desk.app().with(|_: &mut Effects, _| ());
    desk.until(|app| app.held::<Effects>().is_some_and(|e| e.loaded));
    let gate = desk.gate();
    desk.app().waker.bind(move || {
        if std::thread::current().name() == Some(thread) {
            gate.wait();
        }
    });
    script.card
}

fn maps(desk: &mut Desk) {
    written(desk, "the Mapper");
    let opened = goldfish_deck(desk.app());
    desk.app().with(|m: &mut Mappers, app| m.open(app, opened.id.as_deref()));
    desk.until(|app| app.held::<Mappers>().is_some_and(Mappers::loaded));
    desk.app().with(|m: &mut Mappers, app| assert!(m.start_starters(app, &opened, true), "{:?}", m.said));
}

fn deals(desk: &mut Desk) {
    let card = written(desk, "the goldfish");
    let opened = goldfish_deck(desk.app());
    let draft = TargetDraft::default().add(BoardPlace::Field, &Needed::Card(card));
    let target = draft.board("t1", "made-up", "person", 5, &|_| "One of them".into());
    let setup = GoldfishSetup { hands: 5, ..GoldfishSetup::new(opened, target) };
    desk.app().with(|g: &mut GoldfishRuns, app| assert!(g.start(app, setup), "{:?}", g.refusal));
}

fn plays_versions(desk: &mut Desk) {
    written(desk, "simulated series");
    let opened = desk.app().builder.deck.clone();
    let of = |id: &str| SeriesDeck { id: id.into(), name: id.into(), deck: opened.clone(), ..SeriesDeck::default() };
    let other = SeriesOpponent { deck: of("theirs"), share: 1.0, ..SeriesOpponent::default() };
    let field = Field { web: None, opponents: vec![other], coverage: Vec::new() };
    let versions = [of("one"), of("two")];
    desk.app().with(|s: &mut Series, app| assert!(s.start(app, versions, "a cut", &field, 1).is_some()));
}

fn reviews(desk: &mut Desk) {
    let main = desk.host.app.builder.cards.cards().iter().map(|c| c.id.0).cycle().take(40).collect::<Vec<_>>();
    let seat = |name: &str| SeatSetup { name: name.into(), main: main.clone(), ..SeatSetup::default() };
    let header =
        DuelHeader { id: "made-up".into(), seed: 7, seats: vec![seat("One"), seat("Two")], ..DuelHeader::default() };
    desk.app().go(PageId::Duel, None);
    desk.app().with(|d: &mut Duels, app| {
        d.start(app, &header);
        assert!(d.act(app, &[DuelAction::EndTurn], Some(0)) && d.save_replay(app, "Reviewed"));
    });
    let kept = desk.root.files("duel/replays").expect("the replays");
    let id = kept[0].rsplit('/').next().and_then(|name| name.strip_suffix(".json")).expect("a name").to_string();
    desk.app().with(|d: &mut Duels, _| assert!(d.open_replay(&id, Some(usize::MAX)), "{kept:?}"));
    // The review waits at its first word.
    let gate = desk.gate();
    desk.app().waker.bind(move || {
        if std::thread::current().name() == Some("a review") {
            gate.wait();
        }
    });
    desk.press("duel:replay:review");
}

/// Two of the app's own searches, whose first move stands for an hour.
fn plays_itself(desk: &mut Desk) {
    desk.app().update_settings(|s| s.ai.enabled = true);
    let seat = |name: &str| MatchSeat { name: name.into(), main: vec![900_000_001; 40], ..MatchSeat::default() };
    let choice = MatchChoice {
        seats: [seat("Search A"), seat("Search B")],
        connections: [matches::search(), matches::search()],
        seed: Some(41),
        rules: MatchRules { pace_ms: 3_600_000, ..MatchRules::default() },
        series: None,
    };
    assert_eq!(matches::start(desk.app(), &choice), None);
}

fn syncs(desk: &mut Desk) {
    let gate = desk.gate();
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    sync::reached_by(desk.app(), Arc::new(gate), secrets);
    sync::folder_chosen(desk.app(), "a folder");
    sync::sync_now(desk.app());
    sync::follow(desk.app());
}

/// A door that opens and nobody comes to.
struct Door;

impl center::Ways for Door {
    fn open(&self, _: Arc<center::House>, _: u16, _: bool) -> Result<center::Opened, String> {
        Ok(center::Opened { holds: Box::new(()), id: "a-door".into() })
    }
    fn tunnel(&self, _: center::Line, _: center::Ended) -> Result<(), String> {
        Ok(())
    }
    fn release(&self) {}
    fn installed(&self) -> bool {
        false
    }
    fn lan(&self) -> Option<String> {
        None
    }
    fn knock(&self) -> fn(&str) -> Result<(u16, String), String> {
        |_| Err("nobody is outside".into())
    }
    fn chance(&self) -> fn() -> u64 {
        || 7
    }
}

fn opens_the_lounge(desk: &mut Desk) {
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    secrets.put(center::PASSCODE, "a hash").expect("kept");
    center::opened_by(desk.app(), Box::new(Door), secrets);
    desk.app().with(|center: &mut Center, app| center.open(app));
}

fn takes_the_site_down(desk: &mut Desk) {
    let state = r#"{"repo":"rowan/reeds","deck":"d1","title":"Rowing"}"#;
    desk.root.create_dir("site").expect("a folder");
    desk.root.write(site_publish::STATE, state.as_bytes()).expect("kept");
    let gate = desk.gate();
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    secrets.put(site_publish::TOKEN, "a-made-up-token").expect("kept");
    site::reached_by(desk.app(), Arc::new(gate), secrets);
    site::forget_deck(desk.app(), "d1");
}

fn updates_itself(desk: &mut Desk) {
    let gate = desk.gate();
    let fetch = move |_: &str, _: u64, _: neue_pages::installers::OnPiece<'_>| {
        gate.wait();
        Err("let go".to_string())
    };
    updates::installers_by(desk.app(), Arc::new(fetch));
    let installer = ReleaseAsset {
        name: "neue-rs-preview-9.0.0.msi".into(),
        url: "https://example.invalid/9.0.0.msi".into(),
        size_bytes: 100_000,
        digest: Some(format!("sha256:{}", "0".repeat(64))),
    };
    let release = Release {
        version_name: "9.0.0".into(),
        tag_name: "v9.0.0".into(),
        notes: "One line.".into(),
        html_url: "https://example.invalid/releases/9.0.0".into(),
        pre_release: true,
        assets: Vec::new(),
    };
    let newer = Update { version_name: "9.0.0".into(), release, installer: Some(installer) };
    updates::offer(desk.app(), newer);
    desk.press("update:install");
}

/// A model that never answers, until it is let go of.
impl Models for Gate {
    fn question(&self, _: &Asker, _: &Question, _: Reads, _: &Ending) -> Option<Result<(), String>> {
        self.wait();
        None
    }
    fn delegate(
        &self,
        _: &Asker,
        _: (&str, usize),
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!("{NEVER}")
    }
    fn consult(
        &self,
        _: &Asker,
        _: (&str, &[String]),
        _: &mut i32,
        _: &mut dyn ToolRunner,
        _: &Ending,
    ) -> Option<Result<String, String>> {
        unreachable!("{NEVER}")
    }
    fn critic(&self, _: &Asker, _: (&CodePackage, &Admission), _: &Ending) -> Option<Verdict> {
        unreachable!("{NEVER}")
    }
    fn watch(&self, _: &Asker, _: &str, _: Option<&str>, _: &Ending) -> Option<Watched> {
        unreachable!("{NEVER}")
    }
}

/// Sixty hands of the person's judged, and Ai at the first of them again.
fn judges_again(desk: &mut Desk) {
    let library = desk.app().library.as_ref().expect("a library");
    let judged = decks::all(library).expect("read").first().expect("a deck").entry.id.clone();
    made_up::demo(desk.app(), &judged, None, &made_up::Ask::of(60, View::Setup));
    connected(desk);
    let gate = desk.gate();
    desk.app().models = Some(Arc::new(gate));
    desk.app().with(|s: &mut Shootouts, app| {
        s.compare_judging(app);
        assert!(s.compared().is_some(), "{:?}", s.compare_problem(app));
    });
}

/// A model that is asked a set of questions and has not answered one yet.
struct Sits;

impl Examines for Sits {
    fn own_loop(&self, _: &AiConnection) -> bool {
        false
    }

    fn begin(&mut self, _: Sitting) -> Result<(), String> {
        Ok(())
    }

    fn next(&mut self) -> Option<exams::Told> {
        None
    }

    fn stop(&mut self) {}

    fn tries(&mut self, _: exams::Trying) -> Result<Box<dyn exams::Trial>, String> {
        Err(NEVER.into())
    }
}

fn asks_the_questions(desk: &mut Desk) {
    desk.app().with(|exams: &mut Exams, _| exams.asked_by(Box::new(Sits)));
    let connection = kotlinx::decode(r#"{"id":"one","provider":"custom","model":"made-up"}"#, &SESSION_JSON);
    let set = eval_sets::by_id(eval_sets::RULINGS).expect("a set");
    exams::start(desk.app(), &set, &connection.expect("a connection"), 1);
}

/// A crew's tasks and Heavy Swarm's units at work, as whoever runs them says.
struct Busy(usize, usize);

fn works(desk: &mut Desk, tasks: usize, units: usize) {
    crews::runs(desk.app(), |_, _| {
        let busy = Arc::new(Busy(tasks, units));
        crews::Made { engine: busy.clone(), sleep: None, swarm: Some(busy), learns: None }
    });
    let words = [(0, 2, "Heavy Swarm: 2 units at work"), (1, 0, "swarm c-1: 1 task at work")];
    let is = words.iter().find(|(t, u, _)| (*t, *u) == (tasks, units)).expect("one of them").2;
    assert_eq!(blockers(desk.app()), [is], "as Kotlin says it");
}

const NEVER: &str = "nobody asks it";

impl crews::Engine for Busy {
    fn shown(&self, _: &str) -> Option<CrewSnapshot> {
        None
    }
    fn used(&self, _: &str) -> Option<f64> {
        None
    }
    fn profiled(&self, _: &str) -> bool {
        false
    }
    fn working(&self) -> Vec<(String, usize)> {
        if self.0 == 0 { Vec::new() } else { vec![("c-1".into(), self.0)] }
    }
    fn tray(&self) -> Vec<crews::Row> {
        Vec::new()
    }
    fn reply(&self, _: &str, _: bool) {}
    fn stop(&self, _: &str) {}
    fn stop_all(&self) {}
    fn cancel(&self, _: &str, _: &str) {}
    fn reviewed(&self) -> u64 {
        0
    }
    fn with_ai(&self, _: bool, _: bool) {}
    fn restore(&self, _: &str) {}
    fn resume(&self, _: &str, _: &str) -> Option<String> {
        None
    }
    fn writes(&self, _: &str) -> Vec<CrewWrite> {
        Vec::new()
    }
    fn keep(&self, _: &str, _: i32) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn undo(&self, _: &str, _: i32) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn elsewhere(&self, _: &str) -> Vec<CrewHistory> {
        Vec::new()
    }
    fn cleared(&self, _: &str) -> Vec<EndedCrew> {
        Vec::new()
    }
    fn routed(&self) -> Option<crews::Routed> {
        None
    }
    fn models(&self, _: &AiConnection) -> Vec<String> {
        Vec::new()
    }
    fn start(&self, _: &Fields) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn schedules(&self) -> Vec<crews::Standing> {
        Vec::new()
    }
    fn pause(&self, _: &str, _: bool) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn confirm(&self, _: &str) -> Result<bool, String> {
        Err(NEVER.into())
    }
    fn seat(
        &self,
        player: Box<dyn MatchPlayer>,
        _: &str,
        _: usize,
        _: Arc<dyn Fn() + Send + Sync>,
    ) -> Box<dyn MatchPlayer> {
        player
    }

    fn forget(&self) {}
    fn take_over(&self, _: &str, _: &str) -> Result<bool, String> {
        Err(NEVER.into())
    }
}

impl crews::Campaigns for Busy {
    fn deck_gone(&self, _: &str) {}

    fn last_unit(&self) -> String {
        String::new()
    }
    fn at_work(&self) -> usize {
        self.1
    }
    fn awake_why(&self) -> Option<String> {
        None
    }
    fn study_line(&self, _: &str) {}
    fn start(&self, _: (&str, &str), _: Vec<RouteStep>, _: Vec<RouteStep>, _: Option<DayStop>) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn stops_at(&self, _: &str, _: Option<DayStop>) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn pause(&self, _: &str) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn go_on(&self, _: &str) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn stop(&self, _: &str) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn reverse(&self, _: &str, _: i32, _: bool) -> String {
        NEVER.into()
    }
    fn agree(&self, _: &str, _: i32) -> Result<(), String> {
        Err(NEVER.into())
    }
    fn switched(&self, _: bool) {}
    fn keep_awake(&self, _: bool) {}
    fn login_start(&self, _: bool) -> Option<String> {
        None
    }
}

/// A computer with no camera and no microphone: a take records the slides.
struct Slides;

impl Capture for Slides {
    fn cameras(&self, _: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn camera(&self, _: Option<&str>, _: Woken, _: &dyn Fn() -> bool) -> Result<Camera, String> {
        Err("none".into())
    }
    fn microphones(&self) -> Vec<String> {
        Vec::new()
    }
    fn microphone(&self, _: Option<&str>, _: Woken, _: &dyn Fn() -> bool) -> Result<Microphone, String> {
        Err("none".into())
    }
}

/// A voice that hears `says` where there is anything, and else nothing until it is let go of; it reads, and fetches its model
/// where it `lacks` one, for as long as it is wanted.
struct Speaks {
    says: Option<&'static str>,
    lacks: bool,
}

fn a_moment() {
    std::thread::sleep(std::time::Duration::from_millis(1));
}

impl Voice for Speaks {
    fn can_listen(&self) -> bool {
        true
    }
    fn uses_models(&self) -> bool {
        true
    }
    fn needs_model(&self, _: VoiceModel) -> bool {
        self.lacks
    }
    fn download(&self, _: VoiceModel, goes_on: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        while goes_on(0) {
            a_moment();
        }
        Err("Stopped.".to_string())
    }
    fn listen(&self, _: &Ask, turn: Turn, hears: &mut dyn FnMut(Heard)) {
        if let Some(words) = self.says {
            return hears(Heard::Final(words.to_string()));
        }
        while !turn.asked().gone() {
            a_moment();
        }
    }
    fn prewarm(&self, _: VoiceModel) {}
    fn can_speak(&self) -> bool {
        true
    }
    fn speak(&self, _: &str, _: f32, wanted: &dyn Fn() -> bool) {
        while wanted() {
            a_moment();
        }
    }
    fn stop_speaking(&self) {}
    fn close(&self) {}
}

/// A run whose answer is there at once.
#[derive(Default)]
struct Quick(Vec<Told>);

impl Run for Quick {
    fn begin(&mut self, begin: Begin) -> Result<(), String> {
        let mut session = begin.session;
        session.turns.push(ChatTurn::assistant("An answer.", 0));
        self.0 = vec![Told::Over { problem: None, out_of_steps: false }, Told::Session(Box::new(session))];
        Ok(())
    }
    fn next(&mut self) -> Option<Told> {
        self.0.pop()
    }
    fn answer(&mut self, _: u64, _: Answer) {}
    fn stop(&mut self) -> Option<AiSession> {
        None
    }
    fn clear_results(&mut self, _: i32) -> bool {
        false
    }
    fn forget(&mut self) {}
    fn reads_queue(&self) -> bool {
        true
    }
}

/// Ai's panel with a connection, a quick answer and a voice, and `action` chosen.
fn speaks(desk: &mut Desk, voice: Speaks, action: DeskAction) {
    let app = desk.app();
    app.update_settings(|s| {
        s.ai.connections = vec![
            kotlinx::decode(r#"{"id":"one","provider":"local","model":"a-model"}"#, &SESSION_JSON)
                .expect("a connection"),
        ];
        s.ai.active = Some("one".into());
    });
    app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(Quick::default())));
    sound_over(app, Arc::new(voice), Arc::new(NoSpeaker));
    desk.host.dispatch(Input::Chosen(action));
}

fn reads_aloud(desk: &mut Desk) {
    speaks(desk, Speaks { says: Some("One?"), lacks: false }, DeskAction::AiTalk);
    // It is heard, answered and spoken on threads of its own, each begun when the machine comes to it.
    let given_up = Instant::now() + Duration::from_mins(3);
    while !hearing::aloud(desk.app()) {
        assert!(Instant::now() < given_up, "never read aloud");
        desk.host.dispatch(Input::Tick);
        a_moment();
    }
}

fn records(desk: &mut Desk) {
    takes::recorded_with(desk.app(), Arc::new(Slides));
    desk.app().with(|present: &mut Presentations, _| {
        present.create(Presentation { slides: vec![Slide::new("one")], ..Presentation::new("p", "A made-up talk") });
    });
    desk.app().go(PageId::Present, None);
    desk.host.dispatch(Input::Tick);
    desk.host.lay_out();
    for key in ["f5", "r"] {
        assert!(blockers(desk.app()).is_empty(), "a show alone is not waited for, as in Kotlin");
        desk.host.dispatch(Input::Key(key, false, false, false));
    }
}

fn renders(desk: &mut Desk) {
    let video = Rendering::standing(desk.app(), Take::new("t", "p"), Progress::default()).expect("one on its way");
    desk.app().with(|takes: &mut Takes, _| takes.rendering = Some(video));
    assert!(desk.host.keeps_screen_on(), "nor does a phone's screen sleep under it");
}

type Begins = fn(&mut Desk);

/// Each of it, and how it is begun here.
const BEGUN: [(&str, Begins); 35] = [
    ("Ai is answering in the panel", answers),
    ("swarm ", |desk| works(desk, 1, 0)),
    ("Heavy Swarm: ", |desk| works(desk, 0, 2)),
    // As the panel shows a study and its exam.
    ("a course study", |desk| desk.app().with(|s: &mut Studies, _| s.running = true)),
    ("a course's exam", |desk| desk.app().with(|s: &mut Studies, _| s.exam.running = true)),
    ("the microphone is open", |desk| speaks(desk, Speaks { says: None, lacks: false }, DeskAction::AiVoice)),
    ("talk mode", |desk| speaks(desk, Speaks { says: None, lacks: false }, DeskAction::AiTalk)),
    ("Ai is speaking aloud", reads_aloud),
    ("the speech model is downloading", |desk| {
        speaks(desk, Speaks { says: None, lacks: true }, DeskAction::AiVoice);
        desk.press("ai:voice:download");
    }),
    ("Ai's test scores", asks_the_questions),
    ("a trial of the lab", |desk| desk.app().with(|labs: &mut Labs, _| labs.as_if = true)),
    ("a Gameplay Mapper run", maps),
    // A round itself needs the person's Python: this is one made up for a picture, and it goes on as a real one does.
    ("the Mapper's training", |desk| {
        desk.app().with(|t: &mut Training, app| {
            let python = Found { command: vec!["python3".into()], version: "Python 3.12.3".into() };
            t.demo(app, python, true);
        });
    }),
    ("a goldfish run", deals),
    ("a Shootout fit", |desk| desk.app().with(|s: &mut Shootouts, _| s.thinking = true)),
    // Card against card is Shootout's too.
    ("a Shootout fit", |desk| desk.app().with(|s: &mut Shootouts, _| s.versus.thinking = true)),
    ("Ai's exam on Shootout's hands", |desk| {
        let exam = Exam { running: true, ..Exam::default() };
        desk.app().with(|s: &mut Shootouts, _| s.teach.exam = Some(exam));
    }),
    ("Ai judging Shootout's hands again", judges_again),
    ("a script of Ai World", |desk| {
        desk.app().go(PageId::World, None);
        desk.app().with(|w: &mut Worlds, app| {
            assert!(w.create(app, "One", None, YOU));
            w.run(app, None, Some("while (true) {}"), None, 60, YOU).expect("begun");
        });
    }),
    ("a duel over the network", |desk| {
        desk.app().go(PageId::Duel, None);
        desk.app().with(|d: &mut Duels, _| d.net.role = Some(Role::Host));
    }),
    ("an Ai vs Ai match", plays_itself),
    ("a review of a duel", reviews),
    ("simulated matches", plays_versions),
    ("the playbook's series", plays_the_series),
    // Between two of its matches, when no match goes on.
    ("a series with the brain and without", |desk| {
        desk.app().go(PageId::Duel, None);
        desk.app().with(|d: &mut Duels, _| d.pairs.playing = Some("a series".into()));
    }),
    // Held at its first word: the first game takes a while.
    ("the ladder", plays_the_ladder),
    ("the Lounge is open", opens_the_lounge),
    ("a seminar recording", |desk| {
        let here = Here::new(desk.app(), |_| {});
        neue_pages::seminars::opened_by(desk.app(), Arc::new(here));
        desk.app().builder.deck_id = Some("made-up".into());
        desk.host.dispatch(Input::Chosen(DeskAction::SeminarRecord));
        desk.press("ai:seminar:start");
    }),
    ("a take recording or rendering", records),
    ("a take recording or rendering", renders),
    ("a backup", |desk| backups::back_up(desk.app())),
    ("a sync", syncs),
    ("your site being updated", takes_the_site_down),
    ("an update downloading", updates_itself),
    ("unsaved changes to the deck", |desk| {
        desk.app().builder.prefs.auto_save = false;
        desk.app().builder.dirty = true;
    }),
];

#[test]
fn nothing_that_goes_on_is_cut_short() {
    let mut tried: Vec<&str> = Vec::new();
    for (name, begins) in BEGUN {
        let mut desk = Desk::new();
        assert!(blockers(desk.app()).is_empty(), "{name}: nothing goes on");
        begins(&mut desk);
        // Talk mode listens as it begins, and an answer is read aloud in talk mode alone.
        let before: &[&str] = match name {
            "talk mode" => &["the microphone is open"],
            "Ai is speaking aloud" => &["talk mode"],
            _ => &[],
        };
        let now = blockers(desk.app());
        assert!(now.len() == 1 + before.len() && now[..before.len()] == *before, "{name}: {now:?}");
        assert!(now[before.len()].starts_with(name), "{name}: {now:?}");
        assert!(!desk.left_alone(), "{name}: it would be lost");
        assert!(desk.log().contains(&format!("not restarted: {}", now.join(", "))), "{name}: {}", desk.log());
        tried.push(name);
    }
    tried.dedup();
    assert_eq!(tried, waits_for().collect::<Vec<_>>(), "each of the list, in its order");
    assert!(Desk::new().left_alone(), "with nothing going on it starts again");
}

/// A deck's night is begun by the minute only where nobody is there and nothing is at work that changes what Ai knows or needs the
/// processor: a Lounge left open does not keep it away, and neither does what comes and goes over the network.
#[test]
fn a_decks_night_is_begun_beside_light_work_alone() {
    // It goes round the decks once it may begin, and not before.
    let begins = |desk: &mut Desk, minutes: i64| {
        let quiet = Load { others: 0.0, cores: 8 };
        desk.app().load = Some(Arc::new(move || Some(quiet)));
        let now = desk.host.now();
        desk.host.app.ambient.input(now - minutes * 60_000);
        desk.host.quiet();
        desk.app().held::<NightRuns>().is_some_and(|nights| nights.round().is_some())
    };
    let mut desk = Desk::new();
    assert!(!begins(&mut desk, 9), "somebody was there");
    assert!(begins(&mut desk, 10));
    let mut beside = Vec::new();
    for (name, starts) in BEGUN {
        let mut desk = Desk::new();
        starts(&mut desk);
        if begins(&mut desk, 10) {
            beside.push(name);
        }
    }
    beside.dedup();
    let light = [
        "a duel over the network",
        "the Lounge is open",
        "a backup",
        "a sync",
        "your site being updated",
        "an update downloading",
        "unsaved changes to the deck",
    ];
    assert_eq!(beside, light);
}

/// Whatever says that somebody is at the app says it to a night under way too, and there is one place that does.
#[test]
fn a_night_hears_of_every_hand_on_the_app() {
    let files = [include_str!("../src/lib.rs"), include_str!("../src/system.rs")];
    let says: usize = files.iter().map(|file| file.matches("ambient.input(").count()).sum();
    assert_eq!(says, 1);
    assert!(files[0].contains("self.app.ambient.input(time);\n        nights::somebody(&self.app);"));
}

// ---- held to Kotlin's list ---------------------------------------------------------------------------------------------

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Kotlin's words for each, up to the first thing put into them.
fn kotlins() -> Vec<String> {
    let file = "../../app/neue/src/sharedMain/kotlin/com/kaiharimoto/neue/perf/AppWork.kt";
    let text = std::fs::read_to_string(crates().join(file)).expect("Kotlin's list");
    let until = |rest: &str| rest.split(['"', '$']).next().unwrap_or_default().to_string();
    let words: Vec<String> = text.split("add(\"").skip(1).map(until).collect();
    assert_eq!(words.len(), text.matches("add(").count(), "each is said in words of its own");
    words
}

/// Something new that a restart would cut short is a line in `guard.rs` and its beginning in [`BEGUN`].
#[test]
fn the_list_is_kotlins_whole() {
    let here: Vec<&str> = waits_for().collect();
    assert_eq!(here, kotlins(), "a line of Kotlin's list is missing in guard.rs, or one of guard.rs's in Kotlin's");
}
