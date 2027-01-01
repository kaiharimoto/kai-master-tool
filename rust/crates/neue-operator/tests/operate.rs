//! What Claude at the desk does there, on a real window: `OperatorOperateTest`, `OperatorDecisionsTest` and
//! `OperatorLooksTest` by name; and what holds of every tool that acts: once a request id, never while a word of Ai's waits,
//! nothing with a key in it, and written down before it is done.

mod desk;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use desk::{SECRET, http, now, on, parsed, rpc, text};
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::standing::{NoneRuns, Standing};
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::crew::crew_fold::{self, CrewSnapshot};
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::unwatched::Unwatched;
use neue_core::ai::goal::manager::{self, GoalRun};
use neue_core::ai::goal::record as goal_record;
use neue_core::ai::operator_words;
use neue_core::ai::proposals::proposals::{self, Proposal, ProposalBook};
use neue_core::ai::swarm::campaign::{self, Campaign};
use neue_core::ai::swarm::campaign_log::{self, kinds};
use neue_core::ai::swarm::keep::keep_journal::{self, DecidedBy, JournalEntry, JournalOutcome};
use neue_core::ai::tool_tiers;
use neue_core::ai::withheld;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed as _};
use neue_core::model::card::{CardId, Format};
use neue_core::model::deck::Deck;
use neue_core::operator::decision_log::{self, DecidedWho, SettingChange};
use neue_core::operator::operator_door::Way;
use neue_core::operator::operator_inbox::{self, InboxMessage};
use neue_core::operator::operator_log::{self, OperatorCall};
use neue_core::operator::operator_requests::OperatorRequests;
use neue_core::operator::{operator_lock, operator_reach, operator_tools as names};
use neue_core::stored::generated::{AiConnection, NeueTheme, OperatorPrefs};
use neue_core::sync::synced_prefs;
use neue_core::update::release_track::{Release, ReleaseAsset, Update};
use neue_host::{Host, Leaves, builder, seed};
use neue_kit::fonts::Fonts;
use neue_kit::layout::Placed;
use neue_operator::center::{Center, Outside};
use neue_operator::desk::{
    Asks, CampaignPart, CampaignRuns, CrewRuns, CrewWrites, Desk, Install, Launch, Measured, Newer, Releases,
};
use neue_operator::operate::{self, Operated};
use neue_operator::server;
use neue_operator::sight::Shot;
use neue_operator::tools::{Tools, Who};
use neue_operator::window::{About, Window};
use neue_pages::ai::hands;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::phone_preview::Viewport;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::{self, Caller, Law, Operator};
use neue_parity::hurt;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

const DAY: i64 = 24 * 3_600_000;
const FIRST: &str = "Made-up Lantern";
const DECK: &str = seed::DECK_ID;

/// The crews' writes as the app keeps them.
struct Writes(Standing);

impl CrewWrites for Writes {
    fn of(&self, conversation: &str) -> Vec<CrewWrite> {
        self.0.writes().of(conversation)
    }
    fn unknown(&self, conversation: &str) -> Vec<Unwatched> {
        self.0.writes().outside().unknown_of(conversation)
    }
    fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        self.0.writes().keep(conversation, n, why)
    }
    fn undo(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        self.0.take_back(conversation, n, why)
    }
}

/// The log of a crew with one task at work.
const SPAWNED: &str = concat!(
    r#"{"seq":1,"at":1000,"task":"root","kind":"spawned","from":"t1","text":"Count","role":"scout","parent":"root","lane":"api:c"}"#,
    "\n",
    r#"{"seq":2,"at":1100,"task":"t1","kind":"started"}"#,
    "\n"
);

/// Crews of the test's own, and what was asked of them in order.
#[derive(Default)]
struct Crew {
    at_work: Mutex<Vec<String>>,
    asked: Mutex<Vec<String>>,
    /// What was read from its log and is open.
    restored: Mutex<Vec<String>>,
    /// What the person does while a draft's decision waits its turn.
    meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    campaigns: Arc<Campaigns>,
    /// When Claude spoke to a crew, and when something moved in it.
    said: Mutex<Vec<i64>>,
    moved: Mutex<Vec<i64>>,
}

impl Crew {
    fn did(&self, what: String) {
        self.asked.lock().expect("held").push(what);
    }
    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().expect("held"))
    }
}

impl CrewRuns for Crew {
    fn working(&self) -> Vec<String> {
        self.at_work.lock().expect("held").clone()
    }
    fn running(&self) -> Vec<(String, CrewSnapshot)> {
        let crew = crew_fold::fold(&crew_log::read(SPAWNED), true);
        self.working().into_iter().map(|id| (id, crew.clone())).collect()
    }
    fn swarms(&self) -> bool {
        false
    }
    fn has(&self, conversation: &str) -> bool {
        conversation == "open" || self.restored.lock().expect("held").iter().any(|of| of == conversation)
    }
    fn begun_on(&self, conversation: &str, task: Option<&str>) -> Result<Vec<String>, String> {
        match (conversation, task) {
            ("torn", _) => Err("its log does not read".to_string()),
            ("shell", None | Some("t1")) => Ok(vec!["codex".to_string()]),
            _ => Ok(vec!["anthropic".to_string()]),
        }
    }
    fn start(&self, brief: &str, profile: &RunProfile, by: &str) -> Result<String, String> {
        if brief == "nobody" {
            return Err("Set up a connection first.".to_string());
        }
        let (scope, parts) = (profile.scope.join(" "), profile.parts.join(" "));
        let minutes = profile.budget.minutes;
        self.did(format!("{brief}|{}|{minutes}|{scope}|{parts}|{}|{by}", profile.name, profile.inside_only));
        Ok("made-up".to_string())
    }
    fn stop(&self, conversation: &str) {
        self.did(format!("stop {conversation}"));
    }
    fn restore(&self, conversation: &str) {
        self.did(format!("restore {conversation}"));
        // One whose run is over is read, and opens nothing.
        if conversation != "over" {
            self.restored.lock().expect("held").push(conversation.to_string());
        }
    }
    fn resume(&self, conversation: &str, task: &str) -> Result<(), String> {
        if task == "t9" {
            Err("There is no task t9 in this swarm.".to_string())
        } else {
            self.did(format!("{conversation} {task}"));
            Ok(())
        }
    }
    fn say(&self, conversation: &str, task: &str, words: &str) -> Result<(), String> {
        self.did(format!("{conversation} {task} {words}"));
        self.said.lock().expect("held").push(now());
        Ok(())
    }
    fn moves(&self, _: &str) -> (Vec<i64>, Vec<i64>) {
        (self.said.lock().expect("held").clone(), self.moved.lock().expect("held").clone())
    }
    fn answer(&self, row: &str, yes: bool) -> Option<Asks> {
        (row == "row").then(|| Asks { who: "The scout".to_string(), title: format!("Read it? {yes}") })
    }
    fn reverse(
        &self,
        (campaign, n): (&str, i32),
        to: JournalOutcome,
        why: &str,
        law: &dyn Fn() -> Option<String>,
    ) -> String {
        let meanwhile = self.meanwhile.lock().expect("the crew").take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        if let Some(why) = law() {
            return why;
        }
        self.did(format!("{campaign} {n} {} {why}", to.word()));
        "Decided.".to_string()
    }
    fn measured(&self, _: &str) -> Measured {
        Measured { spent: Some((0, 0)), ..Measured::default() }
    }
    fn begun_here(&self, conversation: &str) {
        self.did(format!("begun {conversation}"));
    }
    fn campaigns(&self) -> Option<Arc<dyn CampaignRuns>> {
        Some(self.campaigns.clone())
    }
}

/// Heavy Swarm's campaigns as the app keeps them: each in its own files, its log a line longer for what is done.
#[derive(Default)]
struct Campaigns {
    root: Mutex<PathBuf>,
    providers: Mutex<Vec<String>>,
}

impl Campaigns {
    fn adds(&self, id: &str, kind: &str, why: &str) -> Result<(), String> {
        let at = self.root.lock().expect("held").join(format!("ai/swarm/{id}/log.jsonl"));
        let was = std::fs::read_to_string(&at).unwrap_or_default();
        let n = campaign_log::next(&campaign_log::read(Some(&was)));
        let line = campaign_log::line(&campaign_log::entry(n, now(), kind, why)).expect("a line");
        std::fs::write(at, was + &line).map_err(|why| why.to_string())
    }
    fn puts(&self, c: &Campaign, why: &str) {
        let at = self.root.lock().expect("held").join(format!("ai/swarm/{}", c.id));
        std::fs::create_dir_all(&at).expect("a folder");
        std::fs::write(at.join("campaign.json"), campaign::write(c).expect("written")).expect("written");
        self.adds(&c.id, kinds::MADE, why).expect("written");
    }
}

impl CampaignRuns for Campaigns {
    fn desk(&self) -> String {
        "desk-a".to_string()
    }
    fn parts(&self, _: &Campaign) -> Vec<CampaignPart> {
        vec![CampaignPart { id: "lines".into(), words: "the deck's lines".into() }]
    }
    fn providers(&self, _: Option<&Campaign>) -> Vec<String> {
        self.providers.lock().expect("held").clone()
    }
    fn start(&self, deck: &str, name: &str, why: &str) -> Result<Campaign, String> {
        let c = Campaign { name: name.into(), desk: self.desk(), ..Campaign::new("c-new", deck) };
        self.puts(&c, why);
        Ok(c)
    }
    fn pause(&self, campaign: &str, why: &str) -> Result<(), String> {
        self.adds(campaign, kinds::PAUSED, why)
    }
    fn go_on(&self, campaign: &str, why: &str) -> Result<(), String> {
        self.adds(campaign, kinds::RESUMED, why)
    }
    fn end(&self, campaign: &str, why: &str) -> Result<(), String> {
        self.adds(campaign, kinds::STOPPED, why)
    }
    fn mark(&self, campaign: &Campaign, part: &str, mark: &str, why: &str) -> String {
        format!("{} {part} {mark} {why}", campaign.id)
    }
}

/// The app on a folder of its own, with its operator and a window.
struct Seat {
    dir: tempfile::TempDir,
    host: Host,
    center: Arc<Center>,
    window: Window,
    secrets: Secrets,
    says: Arc<Mutex<Vec<String>>>,
    crew: Arc<Crew>,
}

impl Seat {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.set_window(1_600, 900, 1.0);
        let (window, says) = (Window::default(), Arc::<Mutex<Vec<String>>>::default());
        let secrets = Secrets::new(root.clone(), None);
        let crew = Arc::<Crew>::default();
        let center = Center::new(Self::outside(&root, &secrets, &window, (&says, &crew)));
        Self { dir, host, center, window, secrets, says, crew }
    }

    fn outside(
        root: &DataRoot,
        secrets: &Secrets,
        window: &Window,
        (says, crew): (&Arc<Mutex<Vec<String>>>, &Arc<Crew>),
    ) -> Outside {
        let files = Arc::new(AiFiles::new(root.clone()));
        let crews = Writes(Standing::new(files, Box::new(NoneRuns), Box::new(|_| {}), now));
        let says = Arc::clone(says);
        Outside {
            root: root.clone(),
            secrets: secrets.clone(),
            version: "9.9.9-test".to_string(),
            now,
            zone: |_| 0,
            says: Arc::new(move |words| says.lock().expect("the log").push(words.to_string())),
            window: window.clone(),
            tunnel: None,
            knocks: |_| Err("nobody asks".to_string()),
            crews: Some(Arc::new(crews)),
            launch: None,
            releases: None,
            runs: Some(crew.clone()),
            changed: Box::new(|| {}),
        }
    }

    /// The app opened again: another operator on the same folder.
    fn again(&mut self) {
        let root = self.host.app.folder.clone().expect("its folder");
        self.center = Center::new(Self::outside(&root, &self.secrets, &self.window, (&self.says, &self.crew)));
    }

    /// The same app by another clock.
    fn clock(&mut self, clock: fn() -> i64) {
        let root = self.host.app.folder.clone().expect("its folder");
        let mut outside = Self::outside(&root, &self.secrets, &self.window, (&self.says, &self.crew));
        outside.now = clock;
        self.center = Center::new(outside);
    }

    /// The same app, which can be started and updated as `made` says.
    fn installed(&mut self, made: &Arc<Installed>) {
        let root = self.host.app.folder.clone().expect("its folder");
        let mut outside = Self::outside(&root, &self.secrets, &self.window, (&self.says, &self.crew));
        outside.version = "1.2.3".to_string();
        outside.launch = Some(Arc::clone(made) as Arc<dyn Launch>);
        outside.releases = Some(Arc::clone(made) as Arc<dyn Releases>);
        self.center = Center::new(outside);
        self.host.app.update_settings(|s| s.operator = OperatorPrefs { port: i32::from(free()), ..on() });
        self.center.apply(&self.host.app.settings().operator.clone());
    }

    /// `does` on a thread of the server's, while the window goes on.
    fn while_open<T: Send + 'static>(&mut self, does: impl FnOnce(&Arc<Center>) -> T + Send + 'static) -> T {
        let center = Arc::clone(&self.center);
        let asks = std::thread::spawn(move || does(&center));
        while !asks.is_finished() {
            self.window.answer(&mut self.host, &About::default);
            self.host.tick();
            std::thread::sleep(Duration::from_millis(1));
        }
        asks.join().expect("answered")
    }

    fn op(&mut self, name: &str, input: &str) -> Operated {
        let (name, input) = (name.to_string(), parsed(input));
        self.while_open(move |center| center.operate(&name, &input).expect("it operates"))
    }

    fn ok(&mut self, name: &str, input: &str) -> String {
        self.op(name, input).unwrap_or_else(|why| panic!("{name} {input}: {why}"))
    }

    fn no(&mut self, name: &str, input: &str) -> String {
        match self.op(name, input) {
            Err(why) => why,
            Ok(said) => panic!("{name} {input} was done: {said}"),
        }
    }

    /// Refused by the 30-day law, `record` named.
    fn law(&mut self, name: &str, input: &str, record: &str) {
        let why = self.no(name, input);
        assert!(why.starts_with("[refused_law]") && why.contains(record), "{name} {input}: {why}");
    }

    fn write(&self, name: &str, text: &str) {
        let at = self.dir.path().join("data").join(name);
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("the folder");
        std::fs::write(at, text).expect("written");
    }

    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.path().join("data").join(name)).ok()
    }

    fn theme(&self) -> NeueTheme {
        self.host.app.settings().theme
    }

    fn note(&self) -> String {
        self.host.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default()
    }

    /// Ai on, on connections of these providers, the last one the panel's.
    fn ai(&mut self, providers: &[&str]) {
        let of = |(n, provider): (usize, &&str)| -> AiConnection {
            let text = format!(r#"{{"id":"c-{n}","provider":"{provider}","model":"scripted"}}"#);
            kotlinx::decode(&text, &Config::DEFAULT).expect("a connection")
        };
        let connections: Vec<AiConnection> = providers.iter().enumerate().map(of).collect();
        self.host.app.update_settings(|s| {
            s.ai.enabled = true;
            s.ai.active = connections.last().map(|c| c.id.clone());
            s.ai.connections = connections;
        });
    }

    /// Heavy Swarm turned on or off by the person, and the providers its campaigns would ask.
    fn campaigns(&mut self, providers: &[&str], on: bool) {
        self.ai(&["anthropic"]);
        self.host.app.update_settings(|s| s.ai.heavy_swarm = on);
        let of = &self.crew.campaigns;
        *of.root.lock().expect("held") = self.dir.path().join("data");
        *of.providers.lock().expect("held") = providers.iter().map(ToString::to_string).collect();
    }

    /// A word of Ai's to Claude that nobody read.
    fn ai_says(&mut self, id: i64, words: &str) {
        self.ai_word(id, words);
        self.again();
    }

    /// The same, found by the operator that is open.
    fn ai_word(&self, id: i64, words: &str) {
        let mut kept = operator_inbox::decode_ai(self.read("operator/channel.json").as_deref());
        let mut m = InboxMessage::new(id, now(), "ai_done", words);
        m.from = "ai:c9/root".to_string();
        kept.push(m);
        self.write("operator/channel.json", &operator_inbox::encode_ai(&kept));
    }

    fn proposed(&self, all: Vec<Proposal>) {
        let text = format!(r#"{{"deckId":"{DECK}","proposals":[]}}"#);
        let book: ProposalBook = kotlinx::decode(&text, &Config::DEFAULT).expect("a book");
        let book = ProposalBook { proposals: all, ..book };
        self.write(&format!("ai/proposals/{DECK}.json"), &proposals::encode(&book).expect("its text"));
    }
}

fn called(name: &str, input: Object) -> ToolUse {
    ToolUse { id: "t".to_string(), name: name.to_string(), input, extra: None, extra_from: String::new() }
}

fn here() -> Who {
    Who { way: Way::Here, address: "127.0.0.1".to_string() }
}

fn proposal(id: &str, card: &str, state: &str, decided: i64) -> Proposal {
    let text = format!(
        r#"{{"id":"{id}","deckId":"{DECK}","title":"{card} in","ops":[{{"op":"add","card":"{card}","count":1}}],"state":"{state}","decidedAt":{decided}}}"#
    );
    kotlinx::decode(&text, &Config::DEFAULT).expect("a proposal")
}

// ---- OperatorOperateTest ---------------------------------------------------------------------------------------------

/// What Claude is told is applied is on the disk by then: the app may be ended by force the moment after, and its next start
/// would take away the entry that keeps it running.
#[test]
fn a_setting_is_kept_before_it_is_said_to_be_applied() {
    let mut h = Seat::new();
    h.ok(names::SET_PREFS, r#"{"patch":{"theme":"INK","operator":{"keepRunning":true}}}"#);
    let library = h.host.app.library.as_deref().expect("a library");
    let kept = neue_store::prefs::neue_ui(library).expect("read").value;
    assert_eq!((kept.theme, kept.operator.keep_running), (NeueTheme::Ink, true));
}

#[test]
fn settings_are_patched_whole_or_not_at_all() {
    let mut h = Seat::new();
    h.ok(names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#);
    assert_eq!(h.theme(), NeueTheme::Ink);
    // A misspelt field, a value of the wrong kind: refused, and nothing changed.
    for patch in [r#"{"themee":"PAPER"}"#, r#"{"theme":"PAPER","ai":{"factChek":false}}"#, r#"{"theme":42}"#] {
        h.no(names::SET_PREFS, &format!(r#"{{"patch":{patch}}}"#));
    }
    assert_eq!(h.theme(), NeueTheme::Ink, "a refused patch changed nothing");
    // It cannot widen itself or Ai, or turn Python on.
    h.host.app.update_settings(|s| s.ai.tiers.outward = "off".to_string());
    for patch in [
        r#"{"operator":{"door":true}}"#,
        r#"{"operator":{"onlyClaude":false}}"#,
        r#"{"operator":{"port":4000}}"#,
        r#"{"operator":{"on":true}}"#,
        r#"{"operator":null}"#,
        r#"{"world":{"python":true}}"#,
        r#"{"mapperTrain":{"on":true}}"#,
        r#"{"ai":{"connections":[]}}"#,
        r#"{"ai":{"tiers":{"outward":"allow"}}}"#,
        r#"{"ai":{"factCheck":false}}"#,
        r#"{"sync":null}"#,
    ] {
        h.no(names::SET_PREFS, &format!(r#"{{"patch":{patch}}}"#));
    }
    // Keep Neue running is its to set, and nothing else comes with it.
    let before = h.host.app.settings().operator.clone();
    let said = h.ok(names::SET_PREFS, r#"{"patch":{"operator":{"keepRunning":true}}}"#);
    assert!(said.contains("not an installed build"), "{said}");
    assert_eq!(h.host.app.settings().operator, OperatorPrefs { keep_running: true, ..before.clone() });
    // On the disk before it is answered: the app ended by force a moment later came back with the switch off, and took away what
    // was to keep it running (B567).
    let library = h.host.app.library.as_deref().expect("a library");
    assert!(neue_store::prefs::neue_ui(library).expect("it reads").value.operator.keep_running);
    assert!(h.note().contains("Keep Neue running is now on"));
    h.ok(names::SET_PREFS, r#"{"patch":{"operator":{"keepRunning":false}}}"#);
    assert_eq!(h.host.app.settings().operator, before);
    // Turning itself off is the other change to its own switches it may make.
    h.host.app.update_settings(|s| s.operator.on = true);
    h.ok(names::SET_PREFS, r#"{"patch":{"operator":{"on":false}}}"#);
    assert_eq!(h.host.app.settings().operator, before);
    assert!(h.no(names::SET_PREFS, r#"{"patch":3}"#).contains("must be an object"));
}

/// kai's word of 31 December (IMPROVEMENTS 2): which model a connection asks is Claude's to choose, and nothing else of any connection.
#[test]
fn claude_chooses_a_connections_model_and_nothing_else_of_it() {
    let mut h = Seat::new();
    let text = |id: &str, more: &str| format!(r#"{{"id":"{id}","provider":"made-up","model":"old-1"{more}}}"#);
    let all: Vec<AiConnection> = [
        text("c-1", r#","label":"The big one","baseUrl":"https://made-up.example/v1","window":9000,"ceiling":{"outward":"off"},"advisor":"small-1""#),
        text("c-2", r#","program":"/made/up/program""#),
    ]
    .iter()
    .map(|c| kotlinx::decode(c, &Config::DEFAULT).expect("a connection"))
    .collect();
    h.host.app.update_settings(|s| s.ai.connections = all.clone());
    let patch = |of: &str| format!(r#"{{"patch":{{"theme":"INK","ai":{{"connections":{of}}}}}}}"#);
    let before = h.host.app.settings().clone();
    // With anything else, of this one or another, in whatever shape: the whole patch is refused, its theme too.
    for bad in [
        r#"{"c-1":{"model":"new-2","baseUrl":"https://elsewhere.example"}}"#,
        r#"{"c-1":{"model":"new-2","program":"/bin/sh"}}"#,
        r#"{"c-1":{"model":"new-2","ceiling":{"outward":"allow"}}}"#,
        r#"{"c-1":{"model":"new-2"},"c-2":{"provider":"another"}}"#,
        r#"{"c-1":{"model":"new-2"},"c-2":null}"#,
        r#"{"c-1":{"model":"new-2","label":"Mine"}}"#,
        r#"{"c-1":{"model":"new-2","window":null}}"#,
        r#"{"c-1":{"advisor":"new-2"}}"#,
        r#"{"c-1":{"effort":"high"}}"#,
        r#"{"c-1":{}}"#,
        r#"{"c-1":"new-2"}"#,
        "{}",
        "null",
        "[]",
        r#"[{"id":"c-1","provider":"made-up","model":"new-2"}]"#,
        // One that is not there makes none.
        r#"{"c-1":{"model":"new-2"},"c-9":{"model":"new-2"}}"#,
        // A model is one word, no flag of a program's and no way up an address.
        r#"{"c-1":{"model":null}}"#,
        r#"{"c-1":{"model":""}}"#,
        r#"{"c-1":{"model":7}}"#,
        r#"{"c-1":{"model":"--mcp-config=x"}}"#,
        r#"{"c-1":{"model":"a b"}}"#,
        r#"{"c-1":{"model":"a\nb"}}"#,
        r#"{"c-1":{"model":"a/../b"}}"#,
        r#"{"c-1":{"model":"a?key=1"}}"#,
        // One that reads the web by itself, where the present one does not: the person may have shut the web.
        r#"{"c-1":{"model":"new-2:online"}}"#,
        r#"{"c-2":{"model":"new-2"},"c-1":{"model":"new-2-search"}}"#,
    ] {
        h.no(names::SET_PREFS, &patch(bad));
        assert_eq!(*h.host.app.settings(), before, "{bad}");
    }
    assert!(h.no(names::SET_PREFS, &patch(r#"{"c-1":{"model":"m","baseUrl":"x"}}"#)).contains("by its id"));
    // The model alone: every other field, their number and their order as they were, and the rest of the patch with it.
    assert_eq!(h.ok(names::SET_PREFS, &patch(r#"{"c-1":{"model":"maker/new-2.5[1m]"}}"#)), "Applied.");
    let mut wanted = all.clone();
    wanted[0].model = "maker/new-2.5[1m]".into();
    assert_eq!((&h.host.app.settings().ai.connections, h.theme()), (&wanted, NeueTheme::Ink));
    let library = h.host.app.library.as_deref().expect("a library");
    assert_eq!(neue_store::prefs::neue_ui(library).expect("read").value.ai.connections, wanted, "on the disk too");
    // The person is told, from what to what.
    assert_eq!(
        h.note(),
        "Claude, for you at the desk: \u{201c}The big one\u{201d} asks maker/new-2.5[1m] now, and asked \u{201c}old-1\u{201d} before."
    );
    // What is kept of it names the model and nothing else of the connection.
    let kept = std::fs::read_to_string(h.dir.path().join("data/operator/settings.json")).expect("kept");
    assert!(kept.contains("ai.connections.c-1.model") && !kept.contains("made-up.example"), "{kept}");
    // The model the person chose since is theirs for thirty days, on that connection alone.
    h.host.app.update_settings(|s| s.ai.connections[0].model = "theirs-3".into());
    let again = r#"{"patch":{"ai":{"connections":{"c-1":{"model":"new-2"}}}}}"#;
    h.law(names::SET_PREFS, again, "ai.connections.c-1.model");
    h.ok(names::SET_PREFS, r#"{"patch":{"ai":{"connections":{"c-2":{"model":"new-2"}}}}}"#);
    let models: Vec<&str> = h.host.app.settings().ai.connections.iter().map(|c| c.model.as_str()).collect();
    assert_eq!(models, ["theirs-3", "new-2"]);
}

#[test]
fn phone_targets_share_the_deck_but_never_silently_navigate_the_desktop() {
    let mut h = Seat::new();
    let decks = r#"{"action":"GO_DECKS","window":"phone"}"#;
    h.no(names::ACTION, decks);
    assert!(
        h.no(names::ACTION, r#"{"action":"PHONE_OPEN","width_dp":900,"height_dp":900}"#).contains("280\u{2013}599")
    );
    h.no(names::ACTION, r#"{"action":"PHONE_ROTATE"}"#);
    h.ok(names::ACTION, r#"{"action":"PHONE_OPEN","width_dp":360,"height_dp":740}"#);
    h.host.in_preview(|phone| phone.set_window(360, 740, 1.0)).expect("the preview is there");
    h.ok(names::ACTION, decks);
    let page = |host: &Host| host.shell.page();
    assert_eq!(page(&h.host), PageId::Builder);
    assert_eq!(h.host.in_preview(|phone| page(phone)), Some(PageId::Decks));
    let shared = h.host.in_preview(|phone| {
        phone.app.update_settings(|s| s.theme = NeueTheme::Ink);
        (phone.app.previewing(), phone.app.builder.form.touch(), phone.app.builder.deck_id.clone())
    });
    assert_eq!(shared, Some((true, true, Some(DECK.to_string()))));
    assert_eq!(h.theme(), NeueTheme::Ink);
    h.ok(names::ACTION, r#"{"action":"PHONE_ROTATE"}"#);
    assert_eq!(h.host.app.preview.map(Viewport::size), Some((740, 360)));
    // It is seen by itself, as it is laid out, with the window behind it as it was.
    let sees = |h: &mut Seat, name: &str, window: &str| {
        let (name, input) = (name.to_string(), parsed(&format!(r#"{{"window":"{window}"}}"#)));
        h.while_open(move |center| {
            let tools = Tools::new(Arc::clone(center) as Arc<dyn Desk>, Arc::default());
            tools.call(&called(&name, input), &here())
        })
    };
    h.host.in_preview(|phone| phone.set_window(740, 360, 1.0)).expect("the preview is there");
    for (window, size) in [("phone", "740\u{d7}360"), ("desktop", "1600\u{d7}900")] {
        let shot = sees(&mut h, names::SCREENSHOT, window);
        assert!(shot.content.contains(size) && shot.pictures.len() == 1, "{window}: {}", shot.content);
    }
    let trees = ["phone", "desktop"].map(|window| sees(&mut h, names::TREE, window).content);
    assert!(trees.iter().all(|t| t.contains("push button")) && trees[0] != trees[1], "{trees:?}");
    // The companion over the phone alone, and what waits until it is dismissed.
    h.ok(names::ACTION, r#"{"action":"duel_companion","window":"phone"}"#);
    let open = |h: &mut Seat| (h.host.companion.is_some(), h.host.in_preview(|phone| phone.companion.is_some()));
    assert_eq!(open(&mut h), (false, Some(true)));
    assert!(h.no(names::ACTION, r#"{"action":"DUEL_COMPANION"}"#).contains("in the other window"));
    assert!(h.no(names::ACTION, decks).contains("Dismiss Duel Companion first"));
    h.ok(names::ACTION, r#"{"action":"DISMISS","window":"phone"}"#);
    assert_eq!(open(&mut h), (false, Some(false)));
    h.ok(names::ACTION, r#"{"action":"PHONE_CLOSE"}"#);
    assert!(sees(&mut h, names::SCREENSHOT, "phone").content.contains("No window is open"));
    h.no(names::ACTION, decks);
    h.no(names::ACTION, r#"{"action":"GO_DECKS","window":"invalid"}"#);
    assert_eq!(page(&h.host), PageId::Builder);
}

#[test]
fn a_note_and_an_action_run_as_kais_do() {
    let mut h = Seat::new();
    h.ok(names::NOTE, r#"{"text":"  Back in five minutes "}"#);
    assert_eq!(h.note(), "Claude: Back in five minutes");
    let said = h.ok(names::ACTION, r#"{"action":"go_prep"}"#);
    assert!(said.starts_with("Ran GO_PREP."), "{said}");
    assert_eq!(h.host.shell.page(), PageId::Prep);
    assert!(h.no(names::ACTION, r#"{"action":"NO_SUCH"}"#).contains("No action named NO_SUCH"));
    // A command of the palette that is no action goes by its words (improvement 28).
    assert!(h.ok(names::ACTION, r#"{"action":"show frame times"}"#).contains("Ran \u{201c}Show frame times\u{201d}"));
    assert!(h.ok(names::ACTION, r#"{"action":"Hide frame times"}"#).contains("Hide frame times"));
    let near = h.no(names::ACTION, r#"{"action":"frame rate"}"#);
    assert!(near.contains("\u{201c}Show frame times\u{201d}"), "{near}");
    // One that changes a setting would pass round the law: it is set by its path. One for a file would leave a window standing.
    for (row, says) in [
        ("Play Genesys", "desk_set_prefs"),
        ("Hide the side deck", "desk_set_prefs"),
        ("Export as a .ydk file", "a file"),
    ] {
        assert!(h.no(names::ACTION, &format!(r#"{{"action":"{row}"}}"#)).contains(says), "{row}");
    }
    // One that is goes by its name, where the lock and the law know it.
    let named = h.no(names::ACTION, r#"{"action":"Decks"}"#);
    assert!(named.contains("is the action GO_DECKS"), "{named}");
    assert!(!h.host.app.at_desk, "the operator's hand is let go after the call");
    h.no(names::NOTE, "{}");
    let long = format!(r#"{{"text":"{}"}}"#, "x".repeat(700));
    h.ok(names::NOTE, &long);
    assert_eq!(h.note().len(), "Claude: ".len() + operate::NOTE_CAP);
}

#[test]
fn ais_tools_run_as_the_person_and_codex_is_refused() {
    let mut h = Seat::new();
    let calculate = r#"{"tool":"calculate","input":{"expression":"1+1"}}"#;
    h.host.app.update_settings(|s| s.ai.enabled = false);
    assert!(h.no(names::AI_TOOL, calculate).contains("Ai is off"));
    h.ai(&["anthropic"]);
    let said = h.ok(names::AI_TOOL, calculate);
    assert!(said.contains('2'), "{said}");
    // A World's Python and the trainer are refused whatever the connection.
    let python = h.no(names::AI_TOOL, r#"{"tool":"world_run","input":{"lang":"python","code":"print(1)"}}"#);
    assert!(python.contains("Python is refused"), "{python}");
    h.no(names::AI_TOOL, r#"{"tool":"train_start","input":{}}"#);
    h.no(names::AI_TOOL, r#"{"tool":"no_such_tool","input":{}}"#);
    // Under the companion no tool is answered, and none waits for ever.
    h.ok(names::ACTION, r#"{"action":"DUEL_COMPANION"}"#);
    assert!(h.no(names::AI_TOOL, calculate).contains("Dismiss Duel Companion first"));
    h.ok(names::ACTION, r#"{"action":"DISMISS"}"#);
    // A connection whose app has its own shell: no run of Ai's at all, wherever it is named.
    h.ai(&["anthropic", "codex"]);
    assert!(h.no(names::AI_TOOL, calculate).contains("Codex"));
    assert!(h.no(names::CREW, r#"{"op":"start","brief":"look"}"#).contains("Codex"));
    h.host.app.update_settings(|s| {
        s.ai.active = Some("c-0".to_string());
        s.ai.route_connections = kotlinx::Map(vec![("worker".to_string(), "c-1".to_string())]);
    });
    assert!(h.no(names::AI_TOOL, calculate).contains("Codex"));
    h.host.app.update_settings(|s| s.ai.route_connections = kotlinx::Map(Vec::new()));
    h.ok(names::AI_TOOL, calculate);
}

/// Claude at the desk has no other list of Ai's tools, and guessed five names of six wrong without one (B1767).
#[test]
fn ais_tools_are_told_by_name_and_by_what_they_take() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    let lists = h.no(names::AI_TOOL, "{}");
    assert!(lists.contains("about: \"all\""), "{lists}");
    let all = h.ok(names::AI_TOOL, r#"{"about":"all"}"#);
    let offered = h.host.app.with(|tools: &mut neue_pages::tools::Host, app| tools.tools(app));
    for spec in &offered {
        let refused = operator_reach::tool_refusal(&spec.name, &Object::default()).is_some();
        // What Claude may not run is not offered to it.
        let line = all.lines().find_map(|line| line.strip_prefix(&format!("- {}: ", spec.name)));
        assert_eq!(line.is_some(), !refused, "{}", spec.name);
        // More than the name of its page ("Duel (07)"), and no phase of its making.
        let line = line.unwrap_or("enough of words, for it is not offered");
        assert!(line.encode_utf16().count() >= 20 && !line.contains("(0") && !line.contains("(Phase"), "{line}");
    }
    assert!(!all.contains("train_start"), "{all}");
    assert!(all.encode_utf16().count() <= 15_000, "one page holds it: {}", all.encode_utf16().count());
    let one = h.ok(names::AI_TOOL, r#"{"about":"get_siding"}"#);
    assert!(one.contains("\"deck_id\"") && one.contains("\"required\""), "{one}");
    // A name that is nobody's, with those near it; and a call that lacks something, with what it takes.
    let near = h.no(names::AI_TOOL, r#"{"tool":"set_siding","input":{}}"#);
    assert!(near.contains("no tool set_siding") && near.contains("Nearest: get_siding, "), "{near}");
    // Three at the most, the nearest first.
    let many = h.no(names::AI_TOOL, r#"{"tool":"get_decks","input":{}}"#);
    let nearest = many.split_once("Nearest: ").and_then(|(_, rest)| rest.split_once('.')).expect("some").0;
    assert!(nearest.starts_with("get_deck, ") && nearest.split(", ").count() == 3, "{many}");
    assert!(h.no(names::AI_TOOL, r#"{"about":"lis_decks"}"#).contains("list_decks"));
    let lacks = h.no(names::AI_TOOL, r#"{"tool":"get_siding","input":{}}"#);
    assert!(lacks.contains("Missing deck_id for get_siding.") && lacks.contains("\"required\""), "{lacks}");
    // It runs nothing: what is named beside it is not done, and Ai may be off.
    let deck = h.host.app.builder.deck.clone();
    h.host.app.update_settings(|s| s.ai.enabled = false);
    let both = r#"{"about":"edit_deck","tool":"edit_deck","input":{"ops":[{"op":"remove","card":"900000001"}]}}"#;
    assert!(h.ok(names::AI_TOOL, both).starts_with("edit_deck: "));
    assert_eq!(h.host.app.builder.deck, deck);
    assert_eq!(operator_lock::reach_of(names::AI_TOOL, &parsed(both)), operator_lock::Reach::Open);
}

/// A Claude whose list of tools is older than the app, or a hand that slipped: what it asks for is not begun before it is told (B1766).
#[test]
fn a_call_with_an_argument_nobody_knows_begins_nothing() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.write("ai/crews/c1/outside.json", r#"{"@desk":[]}"#);
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[written(1, "memory", "guides/d.md")]).expect("text"));
    let asked = [
        (names::ACTION, r#"{"action":"GO_DECKS""#),
        (names::AI_TOOL, r#"{"tool":"edit_deck","input":{"ops":[{"op":"remove","card":"900000001"}]}"#),
        (names::SET_PREFS, r#"{"patch":{"duel":{"facing":true}}"#),
        (names::CREW, r#"{"op":"start","brief":"Tonight""#),
        (names::CREW, r#"{"op":"keep","conversation":"c1","n":1"#),
        (names::CREW, r#"{"op":"stop","conversation":"open""#),
        (names::NOTE, r#"{"text":"A word""#),
        (names::UPDATE, r#"{"confirm":true"#),
        (names::AI_SAY, r#"{"words":"A word""#),
        (names::RESTART, r#"{"force":true"#),
        (names::LAB, r#"{"op":"start""#),
        (names::CAMPAIGN, r#"{"op":"start""#),
        (names::GOAL, r#"{"op":"set","words":"A line","why":"It wins""#),
    ];
    for spec in names::operate() {
        assert!(asked.iter().any(|(name, _)| *name == spec.name), "{} is asked nothing here", spec.name);
    }
    let (before, page, said) = (stored(&h), h.host.app.page(), h.says.lock().expect("the log").len());
    for (name, input) in asked {
        let (tool, input) = (name.to_string(), parsed(&format!(r#"{input},"dollars":5}}"#)));
        let came = h.while_open(move |center| {
            let tools = Tools::new(Arc::clone(center) as Arc<dyn Desk>, Arc::default());
            tools.call(&called(&tool, input), &here())
        });
        assert!(came.is_error && came.content.contains("nothing was done"), "{name}: {}", came.content);
    }
    assert_eq!(h.crew.told(), Vec::<String>::new());
    assert_eq!((h.host.app.page(), h.says.lock().expect("the log").len()), (page, said));
    assert!(before == stored(&h), "something is stored otherwise");
}

struct NoLaw;

impl Law for NoLaw {
    fn change(&self, _: &App, _: Option<&str>, _: (&Deck, &Deck)) -> Option<String> {
        None
    }
    fn deleting(&self, _: &App, _: &str) -> Option<String> {
        None
    }
    fn settings(&self, _: &App, _: &[(String, Option<String>, String)]) -> Option<String> {
        None
    }
    fn kept(&self, _: &App, _: &[(String, Option<String>, String)]) -> Result<(), String> {
        Ok(())
    }
}

/// A tool called inside one of Claude's: `own` is whether it is the one the call was made for.
fn asked(h: &mut Seat, own: bool, name: &str, input: &str) -> ToolResult {
    let calls = h.host.app.with(|tools: &mut tools::Host, _| tools.calls());
    let call = called(name, parsed(input));
    let caller = move || Caller {
        operator: Some(Operator { own, turns: Vec::new(), law: std::rc::Rc::new(NoLaw), sees: None }),
        ..Caller::default()
    };
    h.while_open(move |_| calls.ask(call, caller).wait().expect("an answer"))
}

#[test]
fn the_operators_reach_is_the_one_call_never_a_loop_inside_it() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.host.app.update_settings(|s| s.ai.tiers.write = "off".to_string());
    let ink = r#"{"key":"theme","value":"INK"}"#;
    // A handler's own call inside the operator's takes Ai's ordinary path, so the tier holds.
    let nested = asked(&mut h, false, "set_setting", ink);
    assert!(tool_tiers::refused(&nested.content), "a nested call took the operator's reach: {}", nested.content);
    assert_eq!(h.theme(), NeueTheme::Paper);
    // The call it was made for is answered as the person.
    let mine = asked(&mut h, true, "set_setting", ink);
    assert!(!tool_tiers::refused(&mine.content), "{}", mine.content);
    assert_eq!(h.theme(), NeueTheme::Ink);
    // And through desk_ai_tool end to end: Claude's own setting, unchanged since, so the 30-day law lets it go.
    let paper = r#"{"tool":"set_setting","input":{"key":"theme","value":"PAPER"}}"#;
    h.ok(names::AI_TOOL, paper);
    assert_eq!(h.theme(), NeueTheme::Paper);
    // Changed since by kai's hand: the same call is the law's to refuse, and nothing moves.
    h.host.app.update_settings(|s| s.theme = NeueTheme::Ink);
    let again = h.no(names::AI_TOOL, paper);
    assert!(again.contains("reverse a decision of the owner's"), "{again}");
    assert_eq!(h.theme(), NeueTheme::Ink);
}

#[test]
fn what_claudes_hand_did_is_said_so() {
    let mut h = Seat::new();
    let seat = |n: i32| SeatSetup {
        name: format!("Seat {n}"),
        main: (0..20).map(|i| 900_000_001 + i).collect(),
        ..SeatSetup::default()
    };
    let header = DuelHeader { id: "made-up".into(), seed: 7, seats: vec![seat(0), seat(1)], ..DuelHeader::default() };
    h.host.app.with(|d: &mut Duels, app| d.start(app, &header));
    h.ok(names::ACTION, r#"{"action":"GO_DUEL"}"#);
    let newest = |h: &mut Seat| {
        h.host.app.with(|d: &mut Duels, _| {
            let last = d.shown().expect("a duel").entries.last().expect("a move").clone();
            (last.i, last.by.expect("who made it"))
        })
    };
    h.host.app.run(DeskAction::DuelDraw);
    h.host.dispatch(neue_pages::desk::Input::Tick);
    let (i, by) = newest(&mut h);
    assert_eq!((by.by.as_str(), by.via), ("person", None), "kai's own move");
    h.ok(names::ACTION, r#"{"action":"DUEL_DRAW"}"#);
    let (then, by) = newest(&mut h);
    assert!(then > i, "a card was drawn");
    assert_eq!((by.by.as_str(), by.via.as_deref()), ("person", Some("operator")));
    h.host.app.run(DeskAction::DuelDraw);
    h.host.dispatch(neue_pages::desk::Input::Tick);
    assert_eq!(newest(&mut h).1.via, None);
}

fn free() -> u16 {
    #[allow(clippy::disallowed_types)] // Only to be told of a port nobody has.
    let held = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    held.local_addr().expect("its address").port()
}

#[test]
fn turning_itself_off_from_a_call_gets_its_whole_answer_out() {
    let mut h = Seat::new();
    let port = free();
    h.host.app.update_settings(|s| s.operator = OperatorPrefs { port: i32::from(port), ..on() });
    h.center.apply(&h.host.app.settings().operator.clone());
    let auth = format!("Bearer {}", h.center.load_token().expect("a token"));
    let body = rpc(
        "tools/call",
        &format!(r#"{{"name":"{}","arguments":{{"patch":{{"operator":{{"on":false}}}}}}}}"#, names::SET_PREFS),
    );
    let asks = std::thread::spawn(move || http(port, "POST", "/mcp", &[("Authorization", &auth)], body.as_bytes()));
    // The window makes the server match its switches as soon as they change, as the app does.
    let mut applied = h.host.app.settings().operator.clone();
    while !asks.is_finished() {
        h.window.answer(&mut h.host, &About::default);
        let prefs = h.host.app.settings().operator.clone();
        if prefs != applied {
            h.center.apply(&prefs);
            applied = prefs;
        }
        h.host.tick();
        std::thread::sleep(Duration::from_millis(1));
    }
    let came = asks.join().expect("answered");
    assert_eq!(came.status, 200, "{}", came.body);
    assert!(text(&came.result()).contains("this server closes now"), "{}", came.body);
    assert!(!h.host.app.settings().operator.on);
    let logged = operator_log::read(&h.read("operator/log.jsonl").expect("kept"));
    let line = logged.iter().find(|c| c.tool == names::SET_PREFS).expect("written down");
    assert_eq!((line.reach.as_str(), line.ok), ("open", true));
    // And then it does close.
    let began = std::time::Instant::now();
    while h.center.port().is_some() {
        assert!(began.elapsed() < Duration::from_mins(1), "it closes");
        std::thread::sleep(Duration::from_millis(20));
    }
}

// ---- OperatorDecisionsTest -------------------------------------------------------------------------------------------

fn written(n: i32, kind: &str, path: &str) -> CrewWrite {
    let text = format!(
        r#"{{"n":{n},"task":"t1","role":"worker","tool":"memory","resource":"guide:{DECK}","words":"Added an entry","at":{},"path":"{path}","kind":"{kind}"}}"#,
        now() - DAY
    );
    kotlinx::decode(&text, &Config::DEFAULT).expect("a write")
}

#[test]
fn the_log_reads_every_store_and_the_law_refuses_a_reversal_of_kais() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    let at = now();
    // kai held a draft three days ago, declined a proposal yesterday; a crew's write was kept by kai's hand.
    let entry: JournalEntry = kotlinx::decode(
        &format!(
            r#"{{"n":1,"at":{},"campaign":"camp-law","draft":"draft-a","title":"Line: made up","outcome":"HELD","deck":"{DECK}"}}"#,
            at - 3 * DAY
        ),
        &Config::DEFAULT,
    )
    .expect("an entry");
    let entry = JournalEntry { by: DecidedBy { person: "desk".to_string(), ..DecidedBy::default() }, ..entry };
    h.write("ai/swarm/camp-law/journal.jsonl", &(keep_journal::line(&entry).expect("a line") + "\n"));
    h.proposed(vec![proposal("p1", FIRST, proposals::DECLINED, at - DAY)]);
    let kept = CrewWrite { state: crew_review::KEPT.to_string(), ..written(1, "memory", "guides/d.md") };
    h.write("ai/crews/c-law/wrote.json", &crew_review::write(&[kept]).expect("its text"));
    // Claude set the duel's strength two days ago; it has been changed since (it is the default again).
    let mut call = OperatorCall::new(at - 2 * DAY, "here", "127.0.0.1", names::SET_PREFS);
    call.input = r#"patch: {"duel":{"aiStrength":"max-of-old"}}"#.to_string();
    h.write("operator/log.jsonl", &(operator_log::line(&call) + "\n"));

    let view = |h: &mut Seat, input: &str| {
        let tools = Tools::new(Arc::clone(&h.center) as Arc<dyn Desk>, Arc::default());
        let came = desk::ask(&tools, names::DECISIONS, input);
        assert!(!came.is_error, "{}", came.content);
        came.content
    };
    let all = view(&mut h, &format!(r#"{{"deck":"{DECK}"}}"#));
    for row in [
        "ai/swarm/camp-law/journal.jsonl #1",
        &format!("ai/proposals/{DECK}.json p1"),
        "ai/crews/c-law/wrote.json #1",
        "the owner's until",
    ] {
        assert!(all.contains(row), "{row} in:\n{all}");
    }
    let settings = view(&mut h, r#"{"kind":"setting"}"#);
    assert!(settings.contains("duel.aiStrength") && settings.contains("by Claude, for the owner"), "{settings}");

    // Keeping the draft kai held.
    h.law(names::CREW, r#"{"op":"keep","campaign":"camp-law","n":1}"#, "ai/swarm/camp-law/journal.jsonl #1");
    // Setting again what someone changed since Claude set it.
    h.law(names::SET_PREFS, r#"{"patch":{"duel":{"aiStrength":"max"}}}"#, "duel.aiStrength");
    // Adding the card kai declined, on the deck open in the builder, by its name and by its passcode.
    for card in [FIRST, "900000001"] {
        let input = format!(r#"{{"tool":"edit_deck","input":{{"ops":[{{"op":"add","card":"{card}"}}]}}}}"#);
        h.host.app.builder.deck.main.retain(|c| *c != CardId(900_000_001));
        h.law(names::AI_TOOL, &input, &format!("ai/proposals/{DECK}.json p1"));
    }

    // kai applied another card in; every way back is kai's: Ai's undo, run_action, desk_action, a delete.
    h.proposed(vec![
        proposal("p1", FIRST, proposals::DECLINED, at - DAY),
        proposal("p2", "900000060", proposals::APPLIED, at - DAY / 2),
    ]);
    let added = CardId(900_000_060);
    h.host.app.builder.deck.main.retain(|c| *c != added);
    h.host.app.builder.deck.extra.truncate(10);
    let edit = asked(&mut h, true, "edit_deck", r#"{"ops":[{"op":"add","card":"900000060"}]}"#);
    assert!(!edit.is_error, "{}", edit.content);
    let deck = h.host.app.builder.deck.clone();
    assert!(deck.main.contains(&added) || deck.extra.contains(&added));
    let p2 = format!("ai/proposals/{DECK}.json p2");
    h.law(names::AI_TOOL, r#"{"tool":"undo","input":{}}"#, &p2);
    h.law(names::AI_TOOL, r#"{"tool":"run_action","input":{"action":"UNDO"}}"#, &p2);
    h.law(names::ACTION, r#"{"action":"UNDO"}"#, &p2);
    h.law(names::AI_TOOL, &format!(r#"{{"tool":"delete_deck","input":{{"deck_id":"{DECK}"}}}}"#), &p2);
    assert_eq!(h.host.app.builder.deck, deck, "nothing was undone");
    let library = h.host.app.library.as_deref().expect("a library");
    assert!(neue_store::decks::by_id(library, DECK).expect("it reads").is_some(), "nothing was deleted");
    // More of what kai added is no reversal.
    h.ok(names::AI_TOOL, r#"{"tool":"edit_deck","input":{"ops":[{"op":"add","card":"900000060"}]}}"#);

    // set_setting under the operator is held as desk_set_prefs is, from the store kept at apply time.
    let was = SettingChange {
        at: at - 2 * DAY,
        path: "format".into(),
        before: Some("\"TCG\"".into()),
        after: "\"OCG\"".into(),
    };
    h.write("operator/settings.json", &decision_log::write_changes(&[], &[was], at));
    h.law(names::AI_TOOL, r#"{"tool":"set_setting","input":{"key":"format","value":"OCG"}}"#, "format");
    // One inside another is the same setting whichever tool names it: set by a patch, changed since, and set again whole.
    h.ok(names::SET_PREFS, r#"{"patch":{"arts":{"900000001":900000002}}}"#);
    h.host.app.update_settings(|s| s.arts = kotlinx::Map(vec![(900_000_001, 900_000_003)]));
    let again = r#"{"tool":"set_setting","input":{"key":"arts","value":{"900000001":900000002}}}"#;
    h.law(names::AI_TOOL, again, "arts.900000001");
    // A change desk_set_prefs applies is kept there, whatever the log keeps.
    h.ok(names::SET_PREFS, r#"{"patch":{"duel":{"facing":true}}}"#);
    let kept = decision_log::read_changes(h.read("operator/settings.json").as_deref());
    assert!(kept.iter().any(|c| c.path == "duel.facing" && c.after == "true"), "{kept:?}");
    // One of Ai's tools under Claude's hand is kept with what stood there before it.
    h.ok(names::AI_TOOL, r#"{"tool":"set_setting","input":{"key":"theme","value":"INK"}}"#);
    let kept = decision_log::read_changes(h.read("operator/settings.json").as_deref());
    let theme = kept.iter().find(|c| c.path == "theme").expect("kept");
    assert_eq!((theme.before.as_deref(), theme.after.as_str()), (Some("\"PAPER\""), "\"INK\""));
    // With no key in it, whatever the setting holds.
    h.secrets.put("ai:made-up", SECRET).expect("kept");
    let named = format!(r#"{{"patch":{{"cardLists":[{{"id":"l1","name":"{SECRET}","ids":[]}}]}}}}"#);
    h.ok(names::SET_PREFS, &named);
    let text = h.read("operator/settings.json").expect("kept");
    assert!(text.contains("cardLists") && !text.contains(SECRET), "{text}");
}

/// The settings by the path to each, and the two that are kept beside them.
fn settings_of(h: &Seat) -> Vec<(String, String)> {
    let app = &h.host.app;
    let Ok(Element::Object(tree)) = app.settings().write(&operator_reach::JSON) else { panic!("the settings as JSON") };
    let all = decision_log::changes(&Object::default(), &tree, 0);
    let mut all: Vec<(String, String)> = all.into_iter().map(|c| (c.path, c.after)).collect();
    all.retain(|(path, _)| {
        !tools::PLACES.iter().any(|(place, _)| place == path) && !["ai", "world"].contains(&path.as_str())
    });
    all.push(("format".into(), format!("{:?}", app.builder.format)));
    all.push(("searchEffects".into(), app.builder.prefs.search_effects.to_string()));
    all
}

/// Claude set every setting two days ago to what it no longer is: whatever changes any of them now is the law's to refuse.
fn all_changed_since(h: &Seat) {
    let one = |(path, _): (String, String)| SettingChange {
        at: now() - 2 * DAY,
        path,
        before: None,
        after: "\"made up\"".into(),
    };
    let all: Vec<SettingChange> = settings_of(h).into_iter().map(one).collect();
    h.write("operator/settings.json", &decision_log::write_changes(&[], &all, now()));
}

/// LATER 77: every action there is, and with it every one that is added, is held by the law wherever it changes a setting. None is
/// named here.
#[test]
fn no_action_changes_a_setting_past_the_law() {
    let mut held = BTreeSet::new();
    for page in PageId::ALL {
        let mut h = Seat::new();
        let mut was = settings_of(&h);
        for action in DeskAction::ENTRIES {
            h.host.app.go(page, None);
            h.host.tick();
            // Another page may have settled a setting of its own as it came.
            if settings_of(&h) != was || action == &DeskAction::ENTRIES[0] {
                was = settings_of(&h);
                all_changed_since(&h);
            }
            let said = h.op(names::ACTION, &format!(r#"{{"action":"{}"}}"#, action.name()));
            h.host.tick();
            assert_eq!(settings_of(&h), was, "{} on {page:?}", action.name());
            if said.is_err_and(|why| why.starts_with("[refused_law] Setting ")) {
                held.insert(action.name());
            }
        }
    }
    assert!(
        held.contains("TOGGLE_THEME") && held.contains("GROUP_ARRANGEMENT") && held.contains("LIST_CARD"),
        "{held:?}"
    );
}

#[test]
fn a_setting_that_claude_changed_by_an_action_is_the_persons_once_they_change_it() {
    let mut h = Seat::new();
    let theme = |h: &Seat| h.host.app.settings().theme;
    let kept = |h: &Seat| {
        let kept = decision_log::read_changes(h.read("operator/settings.json").as_deref());
        kept.into_iter().map(|c| c.path).collect::<Vec<_>>()
    };
    let first = theme(&h);
    h.ok(names::ACTION, r#"{"action":"TOGGLE_THEME"}"#);
    assert!(theme(&h) != first && kept(&h) == ["theme"], "{:?}", kept(&h));
    // Its own change is Claude's to take back.
    h.ok(names::ACTION, r#"{"action":"TOGGLE_THEME"}"#);
    h.ok(names::ACTION, r#"{"action":"TOGGLE_THEME"}"#);
    // The person has it as it was: neither action, nor the tool that runs actions, sets it again.
    h.host.app.toggle_theme();
    assert_eq!(theme(&h), first);
    let why = h.no(names::ACTION, r#"{"action":"TOGGLE_THEME"}"#);
    assert!(
        why.starts_with("[refused_law]") && why.ends_with("Put back as it was: theme."),
        "nothing else is said: {why}"
    );
    let why = h.no(names::AI_TOOL, r#"{"tool":"run_action","input":{"action":"TOGGLE_THEME"}}"#);
    h.host.tick();
    assert!(why.contains("desk_action") && theme(&h) == first, "{why}");
    // Nor does the view move twice against their hand: a pane they shut is shut.
    let shown = h.host.app.settings().pool_visible;
    h.ok(names::ACTION, r#"{"action":"TOGGLE_POOL"}"#);
    h.host.app.update_settings(|s| s.pool_visible = shown);
    h.law(names::ACTION, r#"{"action":"TOGGLE_POOL"}"#, "poolVisible");
    assert_eq!(h.host.app.settings().pool_visible, shown);
    // What it did is on the disk before it is said to be done.
    h.ok(names::ACTION, r#"{"action":"GROUP_ARRANGEMENT"}"#);
    let arranged = h.host.app.settings().group_arrangement.clone();
    let library = h.host.app.library.as_deref().expect("a library");
    assert_eq!(neue_store::prefs::neue_ui(library).expect("read").value.group_arrangement, arranged);
}

/// What cannot be written down as Claude's is not done: nobody could tell it from the person's own afterwards.
#[test]
fn a_setting_whose_change_cannot_be_written_down_goes_back() {
    let mut h = Seat::new();
    let was = settings_of(&h);
    // A folder stands where the record would.
    h.write("operator/settings.json/in-the-way", "");
    for _ in 0..2 {
        let why = h.no(names::ACTION, r#"{"action":"TOGGLE_THEME"}"#);
        assert!(!why.is_empty() && settings_of(&h) == was, "{why}");
    }
    std::fs::remove_dir_all(h.dir.path().join("data/operator/settings.json")).expect("out of the way");
    h.ok(names::ACTION, r#"{"action":"TOGGLE_THEME"}"#);
    let kept = decision_log::read_changes(h.read("operator/settings.json").as_deref());
    assert_eq!(kept.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["theme"], "what went back left no word");
}

/// Whatever is done under it is held, an action or not: the settings that move are asked after, and all go back with the one that is held.
#[test]
fn whatever_claude_does_is_held_by_what_it_moves() {
    struct Book(Mutex<Vec<String>>, Result<(), String>);
    impl Law for Book {
        fn change(&self, _: &App, _: Option<&str>, _: (&Deck, &Deck)) -> Option<String> {
            None
        }
        fn deleting(&self, _: &App, _: &str) -> Option<String> {
            None
        }
        fn settings(&self, _: &App, changes: &[(String, Option<String>, String)]) -> Option<String> {
            changes.iter().any(|(path, ..)| path == "autoZen").then(|| "autoZen is the person's.".to_string())
        }
        fn kept(&self, _: &App, changes: &[(String, Option<String>, String)]) -> Result<(), String> {
            self.0.lock().expect("held").extend(changes.iter().map(|(path, ..)| path.clone()));
            self.1.clone()
        }
    }
    let mut h = Seat::new();
    let was = settings_of(&h);
    let does = |h: &mut Seat, law: &Book, deed: fn(&mut App)| {
        tools::under_law(
            &mut h.host,
            |host| &mut host.app,
            law,
            |host| {
                deed(&mut host.app);
                "Ran it."
            },
        )
    };
    let (law, full) = (Book(Mutex::default(), Ok(())), Book(Mutex::default(), Err("the disk is full".into())));
    // As a row of the palette that is no action does it, and does not say so.
    let why = does(&mut h, &law, |app| {
        app.update_settings(|s| (s.auto_zen, s.extra_visible) = (!s.auto_zen, !s.extra_visible));
    });
    let why = why.expect_err("held");
    assert_eq!(why, ("autoZen is the person's. Put back as it was: extraVisible, autoZen.".to_string(), "Ran it."));
    assert!(settings_of(&h) == was && law.0.lock().expect("held").is_empty());
    // The two beside the settings are among them.
    let beside: fn(&mut App) = |app| {
        app.builder.prefs.search_effects = !app.builder.prefs.search_effects;
        app.builder.format = Format::Ocg;
        app.update_settings(|s| s.side_visible = !s.side_visible);
    };
    let why = does(&mut h, &full, beside).expect_err("not written down");
    assert!(why.0.contains("could not be written down: the disk is full") && settings_of(&h) == was, "{why:?}");
    does(&mut h, &law, beside).expect("done");
    assert_eq!(*law.0.lock().expect("held"), ["sideVisible", "format", "searchEffects"]);
    // One of them moved beside a held one stays where it is: nobody's page jumps.
    let was = h.host.app.settings().auto_zen;
    let moves: fn(&mut App) = |app| {
        app.update_settings(|s| {
            s.auto_zen = !s.auto_zen;
            (s.ai.panel_open, s.world.open, s.present.open) = (true, Some("w".into()), Some("p".into()));
        });
    };
    does(&mut h, &law, moves).expect_err("held");
    let now = h.host.app.settings();
    assert_eq!((now.auto_zen, now.ai.panel_open), (was, true));
    assert_eq!((now.world.open.as_deref(), now.present.open.as_deref()), (Some("w"), Some("p")));
    // Where somebody stands in the app is nothing that was decided, and nothing is asked of it.
    law.0.lock().expect("held").clear();
    does(&mut h, &law, |app| app.update_settings(|s| s.ai.panel_open = !s.ai.panel_open)).expect("done");
    assert!(law.0.lock().expect("held").is_empty());
}

/// An action runs in one place of the operator's, where the law is asked of it.
#[test]
fn an_action_is_run_in_one_place() {
    let mut files = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut runs = Vec::new();
    while let Some(at) = files.pop() {
        if at.is_dir() {
            files.extend(std::fs::read_dir(&at).expect("read").map(|entry| entry.expect("an entry").path()));
            continue;
        }
        let text = std::fs::read_to_string(&at).expect("a source");
        let name = at.file_name().expect("a name").to_string_lossy().into_owned();
        runs.extend(std::iter::repeat_n(name, text.matches(".act(").count() + text.matches("acted(host, ").count()));
    }
    assert_eq!(runs, ["mod.rs", "mod.rs"], "one that runs it, and the one that asks the law round it");
}

// ---- OperatorLooksTest -----------------------------------------------------------------------------------------------

/// What is stored: the settings that travel, the deck, and the files under Ai's, the World's, Present's and the duel's.
fn stored(h: &Seat) -> String {
    fn walk(at: &std::path::Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if !path.to_string_lossy().contains("traces") {
                out.push(format!("{} {:?}", path.display(), std::fs::read(&path).expect("read")));
            }
        }
    }
    let app = &h.host.app;
    let mut files = Vec::new();
    for folder in ["ai", "world", "present", "duel"] {
        walk(&h.dir.path().join("data").join(folder), &mut files);
    }
    files.sort();
    let settings = synced_prefs::extract(app.settings());
    format!("{settings:?}\n{:?} {:?}\n{}", app.builder.deck_id, app.builder.deck, files.join("\n"))
}

#[test]
fn every_look_changes_nothing_stored() {
    let mut h = Seat::new();
    for action in operator_lock::LOOKS {
        let before = stored(&h);
        let _ = h.op(names::ACTION, &format!(r#"{{"action":"{}"}}"#, action.name()));
        h.host.tick();
        assert!(before == stored(&h), "{} changed what is stored", action.name());
    }
    for action in
        [DeskAction::ShowList, DeskAction::ToggleKeys, DeskAction::WorldNextWindow, DeskAction::WorldPreviousWindow]
    {
        assert!(operator_lock::action_changes(Some(action)), "{}", action.name());
    }
}

// ---- What holds of every one -------------------------------------------------------------------------------------------

#[test]
fn a_crews_write_is_kept_or_undone_once_and_only_when_it_may_be() {
    let mut h = Seat::new();
    h.write("ai/guides/d.md", "- One\n\u{a7}\n- Two");
    let write =
        |n| CrewWrite { before: Some("old".into()), after: Some("new".into()), ..written(n, "file", "x/made-up.txt") };
    h.write("ai/x/made-up.txt", "new");
    h.write(
        "ai/crews/c1/wrote.json",
        &crew_review::write(&[written(1, "memory", "guides/d.md"), write(2)]).expect("text"),
    );
    let keep = |n: i32| format!(r#"{{"op":"keep","conversation":"c1","n":{n}}}"#);
    // The desk does not know how the conversation began: nothing in it is Claude's to keep unproved.
    let why = h.no(names::CREW, &keep(1));
    assert!(why.starts_with("[refused_law]") && why.contains("unknown: not begun on this desk"), "{why}");
    h.write("ai/crews/c1/outside.json", r#"{"@desk":[]}"#);
    assert!(h.no(names::CREW, &keep(9)).contains("This crew has no write 9"), "before any is decided too");
    let said = h.ok(names::CREW, &keep(1));
    assert!(
        said.starts_with("Kept write 1 of c1, of which memory said \u{201c}")
            && said.ends_with(". A write is decided once."),
        "{said}"
    );
    // Once, and it says which way.
    let why = h.no(names::CREW, &keep(1));
    assert!(why.contains("decided already: kept, Claude, for you at the desk"), "{why}");
    assert_eq!(h.no(names::CREW, r#"{"op":"undo","conversation":"c1","n":1}"#), why);
    assert!(h.no(names::CREW, &keep(9)).contains("This crew has no write 9"), "and none that is not there");
    assert!(
        h.ok(names::CREW, r#"{"op":"undo","conversation":"c1","n":2,"why":"It \"read\", not verified\nat all"}"#)
            .starts_with("Undid write 2 of c1, of which memory said \u{201c}")
    );
    assert_eq!(h.read("ai/x/made-up.txt").as_deref(), Some("old"));
    let all = crew_review::read(h.read("ai/crews/c1/wrote.json").as_deref());
    let of = |n: i32| all.iter().find(|w| w.n == n).map(|w| (w.state.clone(), w.why.clone())).expect("kept");
    assert_eq!(of(1), ("kept".to_string(), "Claude, for you at the desk".to_string()));
    // With its reason in quotation marks of its own.
    let why = "Claude, for you at the desk \u{2014} \u{201c}It read, not verified at all\u{201d}".to_string();
    assert_eq!(of(2), ("undone".to_string(), why));
    let decided = decision_log::crew("c1", &all, "its record");
    assert!(decided.iter().all(|d| d.who == DecidedWho::Claude), "neither reads as the person's: {decided:?}");
    let told = decision_log::lines(&decided, now(), |_| "then".to_string());
    assert!(told.contains(" at the desk \u{b7} because \u{201c}It read, not verified at all\u{201d}"), "{told}");
    // What the app kept by itself nobody decided: it is undone, and not kept again.
    let proved = CrewWrite {
        state: crew_review::KEPT.to_string(),
        why: format!("{}a line", proven_alone::PROVED),
        ..written(4, "memory", "guides/d.md")
    };
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[proved]).expect("text"));
    assert!(h.no(names::CREW, &keep(4)).contains("decided already"));
    assert!(h.ok(names::CREW, r#"{"op":"undo","conversation":"c1","n":4}"#).starts_with("Undid write 4 of c1"));
    // One that read outside: only once Claude read it, and then said not to be verified.
    let tainted = CrewWrite { outside: vec!["web: made up".to_string()], ..written(3, "memory", "guides/d.md") };
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[tainted]).expect("text"));
    let why = h.no(names::CREW, &keep(3));
    assert!(why.starts_with("[refused_law]") && why.contains("Read it yourself first"), "{why}");
    let mut read = OperatorCall::new(now(), "here", "127.0.0.1", names::RUNS);
    read.reads = vec!["crew:c1".to_string()];
    h.write("operator/log.jsonl", &(operator_log::line(&read) + "\n"));
    let said = h.ok(names::CREW, &keep(3));
    assert!(said.contains("read, not verified"), "{said}");
    let all = crew_review::read(h.read("ai/crews/c1/wrote.json").as_deref());
    assert!(all[0].why.contains("read, not verified (read from outside: web: made up)"), "{}", all[0].why);
    // What was asked is whole, or is refused.
    for (input, says) in [
        (r#"{"op":"start"}"#, "start needs a brief"),
        (r#"{"op":"start","brief":"x","preset":"wild"}"#, "No preset wild"),
        (r#"{"op":"open"}"#, "open needs a conversation"),
        (r#"{"op":"resume","conversation":"c1"}"#, "resume needs a task"),
        (r#"{"op":"stop","conversation":"c1"}"#, "No crew c1 is open in the app: nothing to stop."),
        (r#"{"op":"answer","row":"r"}"#, "answer needs yes"),
        (r#"{"op":"answer","row":"r","yes":true}"#, "No question r in the tray."),
        (r#"{"op":"keep"}"#, "keep needs n"),
        (r#"{"op":"hold","n":1,"conversation":"c1"}"#, "needs a campaign"),
        (r#"{"op":"undo","n":1}"#, "needs a campaign (Heavy Swarm) or a conversation"),
        (r#"{"op":"keep","n":1,"campaign":"camp1"}"#, "No entry 1."),
        (r#"{"op":"dance"}"#, "No op dance"),
        ("{}", "op is required"),
    ] {
        let why = h.no(names::CREW, input);
        assert!(why.contains(says), "{input}: {why}");
    }
}

/// The lab's door opens on the lab's own words, its reads and its stop held by nothing.
#[test]
fn the_labs_door_is_open_to_a_look_and_held_by_the_lock_for_the_rest() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    assert!(h.ok(names::LAB, r#"{"op":"status"}"#).contains("Trials are not allowed on this computer yet"));
    assert!(h.no(names::LAB, r#"{"op":"pick","trial":"paper"}"#).starts_with("No op pick"));
    let variant = r#"{"op":"write_variant","text":"{\"id\":\"short\",\"why\":\"A shorter brief.\"}"}"#;
    h.ai_says(1, "It is done, and here is why.");
    assert_eq!(h.ok(names::LAB, r#"{"op":"trials"}"#), "No trials yet.");
    assert_eq!(h.ok(names::LAB, r#"{"op":"stop"}"#), "Nothing of the lab is running.");
    let before = stored(&h);
    let why = h.no(names::LAB, variant);
    assert!(why.starts_with("[refused_lock]") && before == stored(&h), "{why}");
    // It was read with the refusal, and the next goes through to the lab, which has nothing to run a trial with here
    // (`ai_lab.rs` in neue-pages has what it does where it has).
    assert_eq!(h.no(names::LAB, variant), "Not kept: No trial can be run here yet.");
    assert!(!h.host.app.settings().lab.allowed);
}

/// A call of each tool that acts, and one that only looks or narrows.
const ACTS: [(&str, &str); 6] = [
    (names::ACTION, r#"{"action":"TOGGLE_KEYS"}"#),
    (names::ACTION, r#"{"action":"SHOOTOUT_KEEP"}"#),
    (names::AI_TOOL, r#"{"tool":"set_setting","input":{"key":"theme","value":"INK"}}"#),
    (names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#),
    (names::SET_PREFS, r#"{"patch":{"ai":{"connections":{"c-0":{"model":"new-2"}}}}}"#),
    (names::CREW, r#"{"op":"keep","conversation":"c1","n":1}"#),
];

#[test]
fn nothing_acts_while_a_word_of_ais_is_unread_and_the_refusal_hands_it_over() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    for (n, (tool, input)) in ACTS.into_iter().enumerate() {
        h.ai_says(n as i64 + 1, "It is done, and here is why.");
        let before = stored(&h);
        let why = h.no(tool, input);
        assert!(why.starts_with("[refused_lock]") && why.contains("This call was not made"), "{tool}: {why}");
        assert!(why.contains("It is done, and here is why."), "{tool}: {why}");
        assert!(before == stored(&h), "{tool} was done");
        // It was read with the refusal, and holds nothing after it.
        assert!(h.read("operator/delivered.json").is_some_and(|text| text.contains(&format!("\"{}@", n + 1))));
        // What it says of itself stands before Ai's words, and only a Keep is told of more.
        let (ours, _) = why.split_once("\n\n").expect("the message apart");
        let more = ours.contains("But before a Keep: ") && ours.contains("desk_runs");
        assert_eq!(more, tool == names::CREW, "{tool}: {ours}");
        if tool == names::CREW {
            // A Keep wants Claude's own read of it as well.
            let why = h.no(tool, input);
            assert!(why.starts_with("[refused_lock]") && why.contains("before this Keep"), "{why}");
        } else if let Err(why) = h.op(tool, input) {
            assert!(!why.starts_with("[refused_lock]"), "{tool}: {why}");
        }
    }
    // What only looks, a word for the person, and turning it off are held by nothing.
    h.ai_says(9, "Another word.");
    h.ok(names::ACTION, r#"{"action":"HELP"}"#);
    h.ok(names::NOTE, r#"{"text":"a word"}"#);
    h.ok(names::AI_TOOL, r#"{"tool":"calculate","input":{"expression":"2+2"}}"#);
    h.no(names::CREW, r#"{"op":"stop","conversation":"c1"}"#);
    h.ok(names::SET_PREFS, r#"{"patch":{"operator":{"on":false}}}"#);
    assert!(!h.read("operator/delivered.json").is_some_and(|text| text.contains("\"9@")), "none of them read it");
}

/// A refusal hands over what fits in one, says what is left, and the next hands that over: nothing acts till all of it was read.
#[test]
fn words_that_do_not_fit_one_refusal_come_with_the_next() {
    let mut h = Seat::new();
    let long = |what: &str| format!("{what} {}", "word ".repeat(1_400));
    for (id, what) in [(1, "One."), (2, "Two."), (3, "Three.")] {
        h.ai_says(id, &long(what));
    }
    let act = r#"{"patch":{"theme":"INK"}}"#;
    for (given, left) in [("One.", " 2 more of"), ("Two.", " 1 more of"), ("Three.", "")] {
        let why = h.no(names::SET_PREFS, act);
        assert!(why.starts_with("[refused_lock]") && why.contains(given) && why.contains(left), "{given}: {why}");
        assert_eq!(why.contains("more of Ai's messages are unread"), !left.is_empty(), "{given}: {why}");
        assert_eq!(h.theme(), NeueTheme::Paper);
    }
    assert_eq!(h.ok(names::SET_PREFS, act), "Applied.");
}

/// What the operator's own log keeps of a call that was held: that it was refused, by what, and how it would have acted.
#[test]
fn a_call_that_was_held_is_written_down_as_one() {
    let mut h = Seat::new();
    // Before the server is opened: it reads what Ai said once, as it begins.
    h.ai_word(1, "It is done.");
    let port = free();
    h.host.app.update_settings(|s| s.operator = OperatorPrefs { port: i32::from(port), ..on() });
    h.center.apply(&h.host.app.settings().operator.clone());
    let auth = format!("Bearer {}", h.secrets.get(neue_operator::center::TOKEN).expect("a token"));
    let asked = format!(r#"{{"name":"{}","arguments":{{"patch":{{"theme":"INK"}}}}}}"#, names::SET_PREFS);
    for _ in 0..2 {
        let (auth, body) = (auth.clone(), rpc("tools/call", &asked));
        let came = h.while_open(move |_| {
            http(port, "POST", "/mcp", &[("Authorization", auth.as_str())], body.as_bytes()).status
        });
        assert_eq!(came, 200);
    }
    let calls = operator_log::read(&h.read("operator/log.jsonl").expect("kept"));
    let [held, done] = calls.as_slice() else { panic!("two calls: {calls:?}") };
    assert_eq!((held.ok, held.code.as_str(), held.reach.as_str()), (false, "refused_lock", "changing"));
    assert!(held.why.starts_with("[refused_lock] This call was not made") && kotlin::length(&held.why) <= 200);
    assert!(!held.why.contains("It is done."), "none of Ai's words: {}", held.why);
    assert_eq!(
        (done.ok, done.code.as_str(), done.why.as_str(), done.because.as_slice()),
        (true, "", "", [1].as_slice())
    );
}

#[test]
fn one_request_is_done_once_over_a_restart_too() {
    let mut h = Seat::new();
    let on = r#"{"patch":{"theme":"INK"},"request_id":" request-1 "}"#;
    assert_eq!(h.ok(names::SET_PREFS, on), "Applied.");
    h.host.app.update_settings(|s| s.theme = NeueTheme::Paper);
    for _ in 0..2 {
        let said = h.ok(names::SET_PREFS, on);
        assert!(said.contains("nothing run again") && said.ends_with("Applied."), "{said}");
        assert_eq!(h.theme(), NeueTheme::Paper, "it was not done again");
        h.again();
    }
    // Another tool under the same id is refused, and a refusal is given back as one.
    assert!(h.no(names::NOTE, r#"{"text":"x","request_id":"request-1"}"#).contains("choose a new id"));
    let no = r#"{"action":"NO_SUCH","request_id":"request-2"}"#;
    h.no(names::ACTION, no);
    assert!(h.no(names::ACTION, no).contains("nothing run again"));
    // A file grown past the day's answers is made small as it is first read.
    let line = h.read("operator/requests.jsonl").expect("kept").lines().next().expect("a line").to_string();
    h.write("operator/requests.jsonl", &format!("{line}\n").repeat(700));
    h.again();
    h.ok(names::NOTE, r#"{"text":"x","request_id":"request-3"}"#);
    assert_eq!(h.read("operator/requests.jsonl").expect("kept").lines().count(), 501);
}

#[test]
fn a_key_over_a_pages_edge_is_in_neither_page() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.secrets.put("ai:made-up", SECRET).expect("kept");
    // A key that lies across every place the answer could be cut at.
    let long = format!("a made-up line, {SECRET}{SECRET}{SECRET} ").repeat(400);
    let input = format!(r#"{{"tool":"calculate","input":{{"expression":"{long}"}}}}"#);
    let first = h.op(names::AI_TOOL, &input).unwrap_or_else(|why| why);
    assert!(!first.contains("sk-PLANTED") && !first.contains("0123456789"), "{first}");
    let Some((_, rest)) = first.split_once("page_of=") else { panic!("it is paged: {first}") };
    let id = rest.split(' ').next().expect("an id");
    let next = h.ok(names::AI_TOOL, &format!(r#"{{"page_of":"{id}","offset":14000}}"#));
    assert!(!next.contains("sk-PLANTED") && !next.contains("0123456789"), "{next}");
    assert!(h.no(names::AI_TOOL, r#"{"page_of":"operator-0"}"#).contains("kept ten minutes"));
}

#[test]
fn no_key_leaves_by_what_acts_or_is_written_down_of_it() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.secrets.put("ai:made-up", SECRET).expect("kept");
    let tools = Tools::new(Arc::clone(&h.center) as Arc<dyn Desk>, Arc::default());
    let tools = Arc::new(tools);
    let wrong =
        r#"{"action":7,"window":[],"tool":{},"input":"x","patch":[],"op":3,"n":"many","text":null,"request_id":9}"#;
    for (n, name) in operate::served().iter().map(|t| t.name.clone()).enumerate() {
        for (m, input) in [
            "{}".to_string(),
            wrong.to_string(),
            format!(
                r#"{{"action":"{SECRET}","window":"{SECRET}","tool":"calculate","input":{{"expression":"{SECRET}"}},"scope":"{SECRET}","patch":{{"{SECRET}":"{SECRET}"}},"op":"{SECRET}","text":"{SECRET}","request_id":"k-{n}"}}"#
            ),
            format!(
                r#"{{"action":"{SECRET}","tool":"{SECRET}","patch":{{"theme":"{SECRET}"}},"op":"keep","n":1,"conversation":"{SECRET}","text":"a {SECRET}","request_id":"{SECRET}-{n}"}}"#
            ),
        ]
        .into_iter()
        .enumerate()
        {
            for _ in 0..2 {
                let (tools, name, input) = (Arc::clone(&tools), name.clone(), parsed(&input));
                let came = h.while_open(move |_| tools.call(&called(&name, input), &here()));
                assert!(!came.content.contains(SECRET), "{} {m}: {}", operate::served()[n].name, came.content);
            }
        }
    }
    for file in ["operator/requests.jsonl", "operator/settings.json", "operator/log.jsonl"] {
        assert!(!h.read(file).unwrap_or_default().contains(SECRET), "{file}: {:?}", h.read(file));
    }
    assert!(!h.says.lock().expect("the log").join("\n").contains(SECRET));
}

#[test]
fn a_call_that_acts_is_written_down_before_it_is_done() {
    let mut h = Seat::new();
    // The window stands still, so nothing can have been done yet.
    let center = Arc::clone(&h.center);
    let asks = std::thread::spawn(move || center.operate(names::SET_PREFS, &parsed(r#"{"patch":{"theme":"INK"}}"#)));
    let began = std::time::Instant::now();
    while h.says.lock().expect("the log").is_empty() {
        assert!(began.elapsed() < Duration::from_mins(1), "it is said");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(h.theme(), NeueTheme::Paper);
    let said = h.says.lock().expect("the log").join("\n");
    assert!(said.contains("desk_set_prefs begins") && !said.contains("INK"), "{said}");
    while !asks.is_finished() {
        h.window.answer(&mut h.host, &About::default);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(asks.join().expect("answered"), Some(Ok("Applied.".to_string())));
    // And what it left to be kept is kept by the window's next turns, with nobody touching anything.
    let kept = |h: &Seat| {
        let library = h.host.app.library.as_deref().expect("a library");
        neue_store::prefs::neue_ui(library).expect("it reads").value.theme
    };
    let began = std::time::Instant::now();
    while kept(&h) != NeueTheme::Ink {
        assert!(began.elapsed() < Duration::from_mins(1), "it is kept");
        h.host.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn what_was_read_goes_with_the_next_call_that_acts() {
    let h = Seat::new();
    let mut kept = vec![];
    for (tool, reach, ok) in [
        (names::SET_PREFS, "changing", false),
        (names::ACTION, "open", true),
        (names::SET_PREFS, "changing", true),
        (names::SET_PREFS, "changing", true),
    ] {
        if kept.is_empty() {
            h.center.delivered(&[InboxMessage::new(4, now(), "notice", "a word")]);
        }
        let mut call = OperatorCall::new(now(), "here", "127.0.0.1", tool);
        (call.reach, call.ok) = (reach.to_string(), ok);
        h.center.called(call);
        kept = operator_log::read(&h.read("operator/log.jsonl").expect("kept"));
    }
    let because: Vec<Vec<i64>> = kept.into_iter().map(|c| c.because).collect();
    assert_eq!(because, [vec![], vec![], vec![4], vec![]]);
}

#[test]
fn a_call_the_window_did_not_take_up_is_never_made_and_one_it_began_is_not_said_to_be_undone() {
    let h = Seat::new();
    let window = h.window.clone();
    let done = Arc::new(Mutex::new(0));
    let does = Arc::clone(&done);
    let short = (Duration::from_millis(200), Duration::from_millis(200));
    let asks = std::thread::spawn(move || window.does_within(short, move |_| *does.lock().expect("a count") += 1));
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(asks.join().expect("answered"), Err(neue_operator::window::Late::Unbegun));
    // And it is not done late.
    let mut h = h;
    h.window.answer(&mut h.host, &About::default);
    assert_eq!(*done.lock().expect("a count"), 0);
    // Begun, and slower than the wait: it is done all the same, and not said to be undone.
    let (window, does) = (h.window.clone(), Arc::clone(&done));
    let slow = move |_: &mut Host| {
        std::thread::sleep(Duration::from_secs(1));
        *does.lock().expect("a count") += 1;
    };
    let asks = std::thread::spawn(move || window.does_within(short, slow));
    while !h.window.answer(&mut h.host, &About::default) {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(asks.join().expect("answered"), Err(neue_operator::window::Late::Unended));
    assert_eq!(*done.lock().expect("a count"), 1);
}

#[test]
fn a_word_of_ais_read_before_the_app_was_opened_again_holds_nothing() {
    let mut h = Seat::new();
    h.ai_says(1, "It is done.");
    h.no(names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#);
    h.again();
    h.ok(names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#);
    // A campaign's Keep wants a read of it made since, and names the deck it is of.
    h.write("ai/swarm/camp1/campaign.json", &format!(r#"{{"id":"camp1","name":"Made up","deck":"{DECK}"}}"#));
    let why = h.no(names::CREW, r#"{"op":"keep","campaign":"camp1","n":1}"#);
    assert!(why.contains("before this Keep") && why.contains(&format!("deck:{DECK}")), "{why}");
}

/// The clock of one test alone, moved on by hand.
static AHEAD: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

#[test]
fn long_answers_are_kept_ten_minutes_and_twenty_of_them() {
    fn moved() -> i64 {
        now() + AHEAD.load(std::sync::atomic::Ordering::SeqCst)
    }
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.clock(moved);
    let long = format!(r#"{{"tool":"calculate","input":{{"expression":"{}"}}}}"#, "made up ".repeat(3_000));
    let ids: Vec<String> = (0..21)
        .map(|_| {
            let page = h.no(names::AI_TOOL, &long);
            let (_, rest) = page.split_once("page_of=").expect("it is paged");
            rest.split(' ').next().expect("an id").to_string()
        })
        .collect();
    let of = |id: &str| format!(r#"{{"page_of":"{id}","offset":100}}"#);
    assert!(h.no(names::AI_TOOL, &of(&ids[0])).contains("ten minutes"), "twenty are kept");
    h.ok(names::AI_TOOL, &of(&ids[1]));
    AHEAD.store(11 * 60_000, std::sync::atomic::Ordering::SeqCst);
    assert!(h.no(names::AI_TOOL, &of(&ids[20])).contains("ten minutes"));
}

#[test]
fn what_proves_a_number_is_what_its_own_scope_worked_out() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.ok(names::AI_TOOL, r#"{"tool":"calculate","input":{"expression":"1/8*100"},"scope":"study"}"#);
    let write = |scope: &str| {
        format!(
            r#"{{"tool":"memory","input":{{"action":"add","scope":"guide","text":"Lines: it opens 12.5% of the time"}},"scope":"{scope}"}}"#
        )
    };
    let refused = h.no(names::AI_TOOL, &write("another"));
    assert!(refused.contains("12.5"), "{refused}");
    h.ok(names::AI_TOOL, &write("study"));
    assert!(h.read(&format!("ai/guides/{DECK}.md")).is_some_and(|text| text.contains("12.5%")));
}

#[test]
fn no_connection_with_a_shell_of_its_own_is_used_by_anything_that_runs_ai() {
    let mut h = Seat::new();
    h.ai(&["codex", "anthropic"]);
    h.ok(names::ACTION, r#"{"action":"AI_PANEL"}"#);
    let of = |id: &str| -> neue_core::stored::generated::Route {
        kotlinx::decode(&format!(r#"{{"connection":"{id}"}}"#), &Config::DEFAULT).expect("a route")
    };
    h.host.app.update_settings(|s| s.ai.routes.roles = kotlinx::Map(vec![("scout".to_string(), of("c-0"))]));
    for action in DeskAction::AI {
        let why = h.no(names::ACTION, &format!(r#"{{"action":"{}"}}"#, action.name()));
        assert!(why.contains("Codex"), "{}: {why}", action.name());
    }
    for op in [r#""start","brief":"x""#, r#""open","conversation":"c""#, r#""resume","conversation":"c","task":"t""#] {
        assert!(h.no(names::CREW, &format!(r#"{{"op":{op}}}"#)).contains("Codex"), "{op}");
    }
    // What runs nothing of Ai's goes on.
    h.ok(names::ACTION, r#"{"action":"GO_DECKS"}"#);
}

#[test]
fn a_worlds_python_is_never_run_from_the_editor() {
    let mut h = Seat::new();
    let open = |h: &mut Seat, path: &str| {
        h.host.app.with(|w: &mut neue_pages::world::Worlds, _| w.editor_path = Some(path.to_string()));
        h.op(names::ACTION, r#"{"action":"WORLD_RUN"}"#)
    };
    assert!(open(&mut h, "made/up.py").is_err_and(|why| why.contains("Python is refused")));
    assert!(open(&mut h, "made/up.js").is_ok());
}

/// The deck in the library.
fn library(h: &Seat) -> Deck {
    let library = h.host.app.library.as_deref().expect("a library");
    neue_store::decks::by_id(library, DECK).expect("it reads").expect("the deck").entry.deck
}

/// Waited for: the deck as it stands in the builder is the library's.
fn saved(h: &mut Seat) {
    let began = std::time::Instant::now();
    while library(h) != h.host.app.builder.deck {
        assert!(began.elapsed() < Duration::from_mins(1), "it is saved by itself");
        h.host.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_step_of_the_decks_is_judged_both_ways_and_saved_and_other_pages_have_their_own() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    let card = CardId(900_000_060);
    h.host.app.builder.deck.extra.truncate(10);
    h.host.app.builder.deck.main.retain(|c| *c != card);
    let add = r#"{"ops":[{"op":"add","card":"900000060"}]}"#;
    assert!(!asked(&mut h, true, "edit_deck", add).is_error);
    let with = h.host.app.builder.deck.clone();
    saved(&mut h);
    h.ok(names::ACTION, r#"{"action":"UNDO"}"#);
    assert_ne!(h.host.app.builder.deck, with);
    saved(&mut h);
    // Now kai declines the card: doing the step again is adding it.
    h.proposed(vec![proposal("p3", "900000060", proposals::DECLINED, now() - DAY)]);
    let p3 = format!("ai/proposals/{DECK}.json p3");
    h.law(names::ACTION, r#"{"action":"REDO"}"#, &p3);
    h.law(names::AI_TOOL, r#"{"tool":"run_action","input":{"action":"REDO"}}"#, &p3);
    // On the duel's page and Present's a step is of what stands there, and no change to the deck.
    let without = h.host.app.builder.deck.clone();
    for page in ["GO_DUEL", "GO_PRESENT"] {
        h.ok(names::ACTION, &format!(r#"{{"action":"{page}"}}"#));
        h.ok(names::ACTION, r#"{"action":"REDO"}"#);
        assert_eq!(h.host.app.builder.deck, without, "{page}");
    }
}

#[test]
fn a_card_is_the_card_by_any_of_its_artworks() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    // A printing of the first card's under another passcode, in the deck where the first was.
    let (first, other) = (CardId(900_000_001), CardId(900_000_901));
    let mut cards = h.host.app.builder.cards.cards().to_vec();
    cards.iter_mut().find(|c| c.id == first).expect("the first").alternate_ids.push(other);
    h.host.app.builder.cards = Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    let main = &mut h.host.app.builder.deck.main;
    main.retain(|c| *c != first);
    // Declined by its name: it is not added by the other passcode either.
    h.proposed(vec![proposal("p4", FIRST, proposals::DECLINED, now() - DAY)]);
    let add = r#"{"tool":"edit_deck","input":{"ops":[{"op":"add","card":"900000901"}]}}"#;
    h.law(names::AI_TOOL, add, &format!("ai/proposals/{DECK}.json p4"));
    // Nor is a step back to it one that adds nothing.
    let mut with = h.host.app.builder.deck.clone();
    with.main.push(other);
    h.host.app.builder.deck = with.clone();
    assert!(!asked(&mut h, true, "edit_deck", r#"{"ops":[{"op":"remove","card":"Made-up Abacus"}]}"#).is_error);
    h.host.app.builder.deck.main.retain(|c| *c != other);
    h.law(names::ACTION, r#"{"action":"UNDO"}"#, &format!("ai/proposals/{DECK}.json p4"));
}

#[test]
fn a_write_with_its_proofs_is_kept_on_them() {
    let mut h = Seat::new();
    let app = &h.host.app;
    let find = |id| app.builder.cards.by_id(id);
    let print = neue_core::ai::evidence::ledger::fingerprint(&library(&h), Some(&find));
    let entry = "Lines: it opens 12.5% of the time";
    let proof = |deck: &str| {
        format!(
            r#"[{{"entry":"{entry}","status":"CHECKED","proofs":[{{"tool":"hand_odds","input":"made up","deck":"{deck}"}}]}}]"#
        )
    };
    let write = CrewWrite { added: vec![entry.to_string()], ..written(1, "memory", "guides/d.md") };
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[write]).expect("text"));
    let keep = r#"{"op":"keep","conversation":"c1","n":1}"#;
    // Computed on another version of the deck: not on this one.
    h.write(&format!("ai/evidence/{DECK}.json"), &proof("another"));
    assert!(h.no(names::CREW, keep).contains("another version of the deck"));
    h.write(&format!("ai/evidence/{DECK}.json"), &proof(&print));
    // Verified, and still wanting Claude's own read, made since it was written.
    let read = |at: i64| {
        let mut read = OperatorCall::new(at, "here", "127.0.0.1", names::RUNS);
        read.reads = vec!["crew:c1".to_string()];
        operator_log::line(&read) + "\n"
    };
    h.write("operator/log.jsonl", &read(now() - 2 * DAY));
    assert!(h.no(names::CREW, keep).contains("Read it yourself first"));
    h.write("operator/log.jsonl", &read(now()));
    assert!(h.ok(names::CREW, keep).starts_with("Kept write 1 of c1, of which "));
    let all = crew_review::read(h.read("ai/crews/c1/wrote.json").as_deref());
    assert!(all[0].why.contains("verified: hand_odds"), "{}", all[0].why);
}

/// A draft of Heavy Swarm's that read `outside`.
fn draft(id: &str, outside: &str) -> String {
    format!(r#"{{"id":"{id}","campaign":"camp1","resource":"playbook:{DECK}","deck":"{DECK}","outside":[{outside}]}}"#)
}

/// A crew worked in the person's name: begun as their own dialog reads it and said to be Claude's, never over an answer or a
/// crew at work; stopped, taken up again and answered.
#[test]
fn a_crew_is_begun_as_the_dialog_reads_it_and_never_over_another() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    // Study is of the deck that is open, and of none there is nothing to study.
    let study =
        r#"{"op":"start","brief":"Study it","preset":"study","minutes":45,"parts":["One","Two"],"inside_only":true}"#;
    let open = h.host.app.builder.deck_id.take();
    let why = h.no(names::CREW, study);
    assert!(why.starts_with("Not started: ") && why.ends_with(" Open the deck in the builder first."), "{why}");
    h.host.app.builder.deck_id = open;
    let said = h.ok(names::CREW, study);
    assert!(
        said.starts_with(
            "Started a crew under 'study' with a budget of 45 minutes, in conversation made-up; the deck open in the \
             builder is \u{201c}"
        ),
        "{said}"
    );
    assert!(said.contains(&format!("\u{201d} ({DECK}); it may change ")), "{said}");
    assert!(said.contains(" It reads nothing from outside the app. It ends with its work, at that time,"), "{said}");
    let told = h.crew.told();
    let [told] = &told[..] else { panic!("{told:?}") };
    assert!(told.starts_with("Study it|study|45|") && told.ends_with("|One Two|true|operator:claude"), "{told}");
    assert!(told.contains(&format!("deck:{DECK}")), "{told}");
    // Nothing said of it, it only looks, for as long as that preset has.
    let said = h.ok(names::CREW, r#"{"op":"start","brief":"Look"}"#);
    assert!(said.contains("under 'look-only'") && !said.contains("reads nothing"), "{said}");
    let open = h.host.app.builder.deck_id.take();
    let said = h.ok(names::CREW, r#"{"op":"start","brief":"Look"}"#);
    assert!(said.contains("; no saved deck is open in the builder; "), "{said}");
    h.host.app.builder.deck_id = open;
    h.crew.told();
    assert_eq!(h.no(names::CREW, r#"{"op":"start","brief":"nobody"}"#), "Not started: Set up a connection first.");
    // A campaign's units are in nobody's view, and one is at work all night.
    *h.crew.at_work.lock().expect("held") = vec!["swarm-c1-u1-1".to_string()];
    h.ok(names::CREW, r#"{"op":"start","brief":"Look"}"#);
    h.crew.told();
    *h.crew.at_work.lock().expect("held") = vec!["swarm-c1-u1-1".to_string(), "c7".to_string()];
    let why = h.no(names::CREW, r#"{"op":"start","brief":"Look"}"#);
    assert!(why.starts_with("Not started: a crew is working (c7)"), "{why}");
    assert_eq!(h.crew.told(), Vec::<String>::new());
    // What is open is not read again, and what is not is.
    assert_eq!(h.ok(names::CREW, r#"{"op":"open","conversation":"open"}"#), "Crew open is already open in the app.");
    assert!(h.ok(names::CREW, r#"{"op":"open","conversation":"c8"}"#).starts_with("Crew c8 taken up again: "));
    let over = h.ok(names::CREW, r#"{"op":"open","conversation":"over"}"#);
    assert_eq!(over, "Crew over is over: nothing of it goes on. desk_runs over brief:true shows it.");
    h.write("ai/crews/over/wrote.json", &crew_review::write(&[written(1, "memory", "guides/d.md")]).expect("text"));
    let over = h.ok(names::CREW, r#"{"op":"open","conversation":"over"}"#);
    assert!(over.contains(" One write of its waits for its Keep or Undo. desk_runs"), "{over}");
    // One that had ended is not said to be stopped now.
    let over = r#"{"seq":1,"at":9,"from":"supervisor","kind":"budget","state":"over","text":"Over"}"#;
    h.write("ai/crews/open/log-1.jsonl", over);
    let ended = h.ok(names::CREW, r#"{"op":"stop","conversation":"open"}"#);
    assert_eq!(ended, "Crew open had ended already: there was nothing to stop. desk_runs open says how it ended.");
    // One whose root works alone has no task at work, and is stopped.
    h.write("ai/crews/open/log-2.jsonl", r#"{"seq":1,"at":9,"from":"root","kind":"spent","input":3}"#);
    assert_eq!(h.ok(names::CREW, r#"{"op":"stop","conversation":"open"}"#), "Stopping crew open.");
    assert_eq!(h.ok(names::CREW, r#"{"op":"resume","conversation":"c8","task":"t1"}"#), "Resumed t1 in c8.");
    assert_eq!(
        h.no(names::CREW, r#"{"op":"resume","conversation":"c8","task":"t9"}"#),
        "There is no task t9 in this swarm."
    );
    let answered = h.ok(names::CREW, r#"{"op":"answer","row":"row","yes":false}"#);
    assert_eq!(answered, "Answered no to The scout: Read it? false");
    assert_eq!(h.crew.told(), ["restore c8", "restore over", "restore over", "stop open", "stop open", "c8 t1"]);
    // Nothing runs on a connection whose app has a shell of its own.
    h.ai(&["codex"]);
    for input in [study, r#"{"op":"open","conversation":"c8"}"#, r#"{"op":"resume","conversation":"c8","task":"t1"}"#] {
        assert!(h.no(names::CREW, input).contains("Codex"), "{input}");
    }
    assert_eq!(h.crew.told(), Vec::<String>::new());
}

/// A word to Ai in a new conversation waits for a crew the conversation would stop, and not for a campaign.
#[test]
fn a_word_in_a_new_conversation_does_not_wait_for_a_campaign() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    *h.crew.at_work.lock().expect("held") = vec!["swarm-c1-u1-1".to_string(), "c7".to_string()];
    let new = r#"{"words":"What is the deck?","new":true}"#;
    let why = h.no(names::AI_SAY, new);
    assert!(why.starts_with("Not said: a crew is working (c7)"), "{why}");
    let long = |n: usize| format!(r#"{{"words":"{}","new":true}}"#, "a".repeat(n));
    assert_eq!(h.no(names::AI_SAY, &long(4_001)), "At most 4000 characters a turn.");
    assert!(h.no(names::AI_SAY, &long(4_000)).starts_with("Not said: a crew is working"), "as long as may be");
    *h.crew.at_work.lock().expect("held") = vec!["swarm-c1-u1-1".to_string()];
    let said = h.op(names::AI_SAY, new);
    assert!(!said.as_ref().is_err_and(|why| why.contains("a crew is working")), "{said:?}");
}

#[test]
fn a_crew_is_taken_up_again_by_where_its_tasks_began_and_only_while_ai_is_on() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    let ask = |op: &str, of: &str, task: &str| format!(r#"{{"op":"{op}","conversation":"{of}","task":"{task}"}}"#);
    // Neither the panel nor a route uses the one with a shell now; a task of one crew began on it.
    for op in ["open", "resume"] {
        assert!(h.no(names::CREW, &ask(op, "shell", "t1")).contains("Codex"), "{op}");
        assert_eq!(h.no(names::CREW, &ask(op, "torn", "t1")), "its log does not read");
    }
    assert_eq!(h.crew.told(), Vec::<String>::new());
    h.ok(names::CREW, &ask("resume", "shell", "t2"));
    h.ok(names::CREW, &ask("open", "plain", "t1"));
    assert_eq!(h.crew.told(), ["shell t2", "restore plain"]);
    h.host.app.update_settings(|s| s.ai.enabled = false);
    let start = r#"{"op":"start","brief":"Look","preset":"look-only"}"#;
    for input in [start, &ask("open", "plain", "t1"), &ask("resume", "plain", "t1")] {
        assert_eq!(h.no(names::CREW, input), "Ai is off in this app.", "{input}");
    }
    h.ok(names::CREW, r#"{"op":"stop","conversation":"open"}"#);
    h.ok(names::CREW, r#"{"op":"answer","row":"row","yes":true}"#);
    assert_eq!(h.crew.told(), ["stop open"]);
}

/// Entry `n` of a campaign's journal: what the person decided about a draft at this desk, a day ago.
fn row(n: i32, draft: &str, outcome: &str) -> String {
    let text = format!(
        r#"{{"n":{n},"at":{},"campaign":"camp1","draft":"{draft}","title":"Made up","outcome":"{outcome}","by":{{"person":"desk"}}}}"#,
        now() - DAY
    );
    keep_journal::line(&kotlinx::decode(&text, &Config::DEFAULT).expect("a row")).expect("a line") + "\n"
}

/// Claude speaks to a crew at work, and to no other; and goes no further than three notes that nothing followed.
#[test]
fn claude_speaks_to_a_crew_that_works_until_nothing_moves() {
    let mut h = Seat::new();
    let say = |c: &str, task: &str| {
        format!(r#"{{"op":"say","conversation":"{c}","task":"{task}","words":"The bell first."}}"#)
    };
    assert!(h.no(names::CREW, &say("gone", "t1")).contains("nobody would read it"));
    assert!(h.no(names::CREW, r#"{"op":"say","conversation":"open","words":"x"}"#).contains("does not answer now"));
    for _ in 0..3 {
        assert!(h.ok(names::CREW, &say("open", "t1")).contains("Said to t1 in open"));
    }
    assert!(h.no(names::CREW, &say("open", "t1")).starts_with("[refused_governor]"));
    h.crew.moved.lock().expect("held").push(now() + 1);
    h.ok(names::CREW, &say("open", "t1"));
    assert_eq!(h.crew.told(), vec!["open t1 The bell first."; 4]);
    h.ai_says(1, "Tell the scouts to stop.");
    assert!(h.no(names::CREW, &say("open", "t1")).starts_with("[refused_lock]"));
}

/// Claude starts, pauses, goes on with, marks and ends a campaign for the person (improvement 130), every line of it led as its own.
#[test]
fn desk_campaign_works_a_campaign_in_claudes_own_name() {
    let mut h = Seat::new();
    h.campaigns(&["anthropic"], true);
    let started = h.ok(names::CAMPAIGN, r#"{"op":"start","why":"The field moved."}"#);
    assert!(started.contains("Started campaign c-new"), "{started}");
    assert!(started.contains("no amount a day to stop at: the owner sets one in Settings \u{203a} Assistant \u{203a} Studies & memory \u{203a} Campaigns."), "{started}");
    assert!(h.note().starts_with("Claude started a Heavy Swarm campaign on "), "{}", h.note());
    let again = h.no(names::CAMPAIGN, r#"{"op":"start"}"#);
    assert!(again.contains("has a campaign already: c-new, which is running"), "{again}");
    let on = |op: &str| format!(r#"{{"op":"{op}","campaign":"c-new"}}"#);
    assert!(h.no(names::CAMPAIGN, &on("go_on")).contains("not paused"));
    assert!(h.ok(names::CAMPAIGN, &on("parts")).contains("- lines: the deck's lines"));
    h.ok(names::CAMPAIGN, &on("pause"));
    assert!(h.no(names::CAMPAIGN, &on("pause")).contains("paused already"));
    h.ok(names::CAMPAIGN, &on("go_on"));
    let mark = r#"{"op":"mark","campaign":"c-new","part":"lines","mark":"DEEPER","why":"Thin."}"#;
    let marked = h.ok(names::CAMPAIGN, mark);
    assert!(marked.starts_with(&format!("c-new lines DEEPER {}", operator_words::led("Thin."))), "{marked}");
    assert!(h.no(names::CAMPAIGN, &mark.replace("DEEPER", "WRONG")).contains("the owner's own word"));
    h.ok(names::CAMPAIGN, &on("end"));
    assert!(h.no(names::CAMPAIGN, &on("go_on")).contains("ended for good"));
    let log = h.read("ai/swarm/c-new/log.jsonl").expect("a log");
    let whose = campaign_log::read(Some(&log));
    assert_eq!(whose.len(), 4);
    assert!(whose.iter().all(|e| operator_words::is_led(&e.why)), "{log}");
}

/// Turning Heavy Swarm on is the person's; so is what they decided of a campaign, for thirty days, and a connection with a shell is
/// nobody's to use for them.
#[test]
fn desk_campaign_never_turns_it_on_nor_takes_the_persons_word_back() {
    let mut h = Seat::new();
    h.campaigns(&["anthropic"], false);
    let c = Campaign { name: "Lanterns".into(), desk: "desk-a".into(), ..Campaign::new("c-1", DECK) };
    h.crew.campaigns.puts(&c, campaign::START_WORDS);
    for op in ["start", "go_on", "mark"] {
        assert!(
            h.no(names::CAMPAIGN, &format!(r#"{{"op":"{op}","campaign":"c-1"}}"#)).contains("is the owner's"),
            "{op}"
        );
    }
    // What only narrows is open while it is off too.
    h.ok(names::CAMPAIGN, r#"{"op":"pause","campaign":"c-1"}"#);
    h.campaigns(&["anthropic"], true);
    let log = "ai/swarm/c-1/log.jsonl #1";
    h.law(names::CAMPAIGN, r#"{"op":"end","campaign":"c-1"}"#, log);
    h.crew.campaigns.adds("c-1", kinds::PAUSED, "").expect("written");
    h.law(names::CAMPAIGN, r#"{"op":"go_on","campaign":"c-1"}"#, "log.jsonl #3");
    h.crew.campaigns.adds("c-1", kinds::STOPPED, "").expect("written");
    h.law(names::CAMPAIGN, &format!(r#"{{"op":"start","deck":"{DECK}"}}"#), "log.jsonl #4");
    // Its log gone or torn: what they decided is not known.
    for torn in ["", "not a line"] {
        h.write("ai/swarm/c-1/log.jsonl", torn);
        assert!(h.no(names::CAMPAIGN, r#"{"op":"end","campaign":"c-1"}"#).contains("could not be read"));
    }
    std::fs::remove_dir_all(h.dir.path().join("data/ai/swarm/c-1")).expect("gone");
    h.campaigns(&["anthropic", "codex"], true);
    assert!(h.no(names::CAMPAIGN, r#"{"op":"start"}"#).contains("is Codex"));
    assert!(h.no(names::CAMPAIGN, r#"{"op":"pause","campaign":"../../secrets"}"#).contains("no campaign's id"));
}

/// An unread message of Ai's holds what begins, goes on with, marks or ends a campaign; a pause only narrows.
#[test]
fn an_unread_message_holds_a_campaigns_start_and_never_its_pause() {
    let mut h = Seat::new();
    h.campaigns(&["anthropic"], true);
    let c = Campaign { desk: "desk-a".into(), ..Campaign::new("c-1", DECK) };
    h.crew.campaigns.puts(&c, &operator_words::led(""));
    for (id, op) in (1..).zip(["start", "go_on", "mark", "end"]) {
        h.ai_says(id, "It is done.");
        let why = h.no(names::CAMPAIGN, &format!(r#"{{"op":"{op}","campaign":"c-1"}}"#));
        assert!(why.starts_with("[refused_lock]"), "{op}: {why}");
    }
    h.ai_says(9, "It is done.");
    h.ok(names::CAMPAIGN, r#"{"op":"parts","campaign":"c-1"}"#);
    h.ok(names::CAMPAIGN, r#"{"op":"pause","campaign":"c-1"}"#);
}

#[test]
fn a_draft_is_judged_by_its_own_row() {
    let mut h = Seat::new();
    h.write("ai/swarm/camp1/journal.jsonl", &(row(1, "a", "HELD") + &row(2, "b", "KEPT")));
    let ask = |op: &str, n: i32| format!(r#"{{"op":"{op}","campaign":"camp1","n":{n}}}"#);
    h.law(names::CREW, &ask("keep", 1), "journal.jsonl #1");
    h.law(names::CREW, &ask("undo", 2), "journal.jsonl #2");
    // What agrees with kai's own decision reverses nothing.
    assert_eq!(h.ok(names::CREW, r#"{"op":"hold","campaign":"camp1","n":1,"why":"Not sure."}"#), "Decided.");
    assert_eq!(h.crew.told(), ["camp1 1 held Not sure."]);
    // A draft that is not there: where it read from is not known, so it is not kept.
    assert!(h.no(names::CREW, &ask("keep", 2)).starts_with("Not kept: the draft of entry 2 is gone"));
    h.write("ai/swarm/camp1/drafts/b.json", &draft("b", ""));
    assert_eq!(h.ok(names::CREW, &ask("keep", 2)), "Decided.");
    assert_eq!(h.crew.told(), ["camp1 2 kept "]);
    // One that read from outside is kept only once the app has verified it.
    h.write("ai/swarm/camp1/drafts/b.json", &draft("b", r#""web: made up""#));
    let why = h.no(names::CREW, &ask("keep", 2));
    assert!(why.starts_with("[refused_law]") && why.contains("no entry a check attaches to"), "{why}");
    assert_eq!(h.crew.told(), Vec::<String>::new());
}

/// Once a word of Ai's was read a draft is kept only when Claude has read its campaign since.
#[test]
fn a_draft_is_kept_after_a_word_of_ais_only_on_claudes_own_read_of_its_campaign() {
    let mut h = Seat::new();
    h.write("ai/swarm/camp1/campaign.json", &format!(r#"{{"id":"camp1","name":"Overnight","deck":"{DECK}"}}"#));
    h.write("ai/swarm/camp1/journal.jsonl", &row(1, "a", "KEPT"));
    h.write("ai/swarm/camp1/drafts/a.json", &draft("a", ""));
    let keep = r#"{"op":"keep","campaign":"camp1","n":1}"#;
    h.ai_says(1, "Keep it, it is good.");
    assert!(h.no(names::CREW, keep).contains("This call was not made"));
    let read = |of: &[&str], at: i64| {
        let mut read = OperatorCall::new(at, "here", "127.0.0.1", names::RUNS);
        read.reads = of.iter().map(ToString::to_string).collect();
        operator_log::line(&read) + "\n"
    };
    for other in [read(&["campaign:camp1"], now() - DAY), read(&["campaign:camp2"], now() + 1_000)] {
        h.write("operator/log.jsonl", &other);
        let why = h.no(names::CREW, keep);
        assert!(why.starts_with("[refused_lock]") && why.contains("campaign:camp1"), "{why}");
        assert!(why.contains(&format!("deck:{DECK}")), "{why}");
    }
    assert_eq!(h.crew.told(), Vec::<String>::new());
    h.write("operator/log.jsonl", &read(&["campaign:camp1"], now() + 1_000));
    assert_eq!(h.ok(names::CREW, keep), "Decided.");
}

/// A call names what it decides, and one thing alone (B1517): with two it is refused before anything is read or decided, and with
/// one it goes as it did.
#[test]
fn a_call_names_what_it_decides_and_one_thing_alone() {
    let mut h = Seat::new();
    h.write("ai/swarm/camp1/journal.jsonl", &row(1, "a", "KEPT"));
    h.write("ai/swarm/camp1/drafts/a.json", &draft("a", ""));
    h.write("ai/crews/c1/outside.json", r#"{"@desk":[]}"#);
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[written(1, "memory", "guides/d.md")]).expect("text"));
    h.ai_says(1, "It is done.");
    let before = stored(&h);
    for op in ["keep", "undo", "hold"] {
        let both = format!(r#"{{"op":"{op}","campaign":"camp1","conversation":"c1","n":1}}"#);
        assert_eq!(h.no(names::CREW, &both), "name one: a campaign or a conversation");
    }
    assert!(before == stored(&h) && h.read("operator/delivered.json").is_none(), "nothing is read or decided");
    assert_eq!(h.crew.told(), Vec::<String>::new());
    assert_eq!(h.says.lock().expect("the log").len(), 0);

    // With one name, or with the other left empty, each goes its own way.
    let mut h = Seat::new();
    h.write("ai/swarm/camp1/journal.jsonl", &row(1, "a", "KEPT"));
    h.write("ai/swarm/camp1/drafts/a.json", &draft("a", ""));
    h.write("ai/crews/c1/outside.json", r#"{"@desk":[]}"#);
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[written(1, "memory", "guides/d.md")]).expect("text"));
    assert_eq!(h.ok(names::CREW, r#"{"op":"keep","campaign":"camp1","conversation":" ","n":1}"#), "Decided.");
    assert!(
        h.ok(names::CREW, r#"{"op":"keep","campaign":"","conversation":"c1","n":1}"#)
            .starts_with("Kept write 1 of c1, of which ")
    );
    // What decides nothing takes a word it has no use for as it did.
    let stop = r#"{"op":"stop","campaign":"camp1","conversation":"c1"}"#;
    assert_eq!(h.no(names::CREW, stop), "No crew c1 is open in the app: nothing to stop.");
}

/// The app's log says of a call what that call does, and not what another word in it says.
#[test]
fn what_the_log_says_a_call_begins_is_what_it_does() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    for (name, input, says) in [
        (
            names::ACTION,
            r#"{"action":"TOGGLE_KEYS","op":"stop","tool":"calculate"}"#,
            "desk_action begins (TOGGLE_KEYS)",
        ),
        (
            names::AI_TOOL,
            r#"{"tool":"set_setting","input":{"key":"theme","value":"INK"},"op":"stop","action":"HELP"}"#,
            "desk_ai_tool begins (set_setting)",
        ),
        (names::CREW, r#"{"op":"keep","n":1,"tool":"calculate","action":"HELP"}"#, "desk_crew begins (keep)"),
    ] {
        let _ = h.op(name, input);
        let said = std::mem::take(&mut *h.says.lock().expect("the log"));
        assert_eq!(said[0], format!("Claude at your desk: {says}"), "{input}");
    }
}

#[test]
fn a_decision_of_kais_that_waits_or_comes_meanwhile_is_not_reversed() {
    let mut h = Seat::new();
    let ask = |op: &str, n: i32| format!(r#"{{"op":"{op}","campaign":"camp1","n":{n}}}"#);
    // The person's own Keep that waits to land is on the draft, and in no line of the journal yet (B1368).
    let waits = draft("a", "").replacen('{', r#"{"state":"WAITING","decided":DECIDED,"#, 1);
    let old = row(3, "a", "UNDONE").replace(&(now() - DAY).to_string(), &(now() - 40 * DAY).to_string());
    let rows = row(1, "a", "HELD") + &row(2, "b", "KEPT") + &old;
    h.write("ai/swarm/camp1/journal.jsonl", &rows);
    h.write("ai/swarm/camp1/drafts/a.json", &draft("a", ""));
    assert_eq!(h.ok(names::CREW, &ask("undo", 1)), "Decided.");
    let keeps = kotlin::trim_end(&row(4, "a", "KEPT")).replacen('{', r#"{"reverses":3,"#, 1);
    h.write("ai/swarm/camp1/drafts/a.json", &waits.replace("DECIDED", &keeps));
    h.law(names::CREW, &ask("undo", 1), "journal.jsonl #1");
    // Theirs, said while this one waited its turn, is theirs too.
    h.write("ai/swarm/camp1/drafts/a.json", &draft("a", ""));
    let at = h.dir.path().join("data/ai/swarm/camp1/journal.jsonl");
    *h.crew.meanwhile.lock().expect("the crew") =
        Some(Box::new(move || std::fs::write(at, rows + &keeps + "\n").expect("written")));
    h.crew.told();
    h.law(names::CREW, &ask("undo", 1), "journal.jsonl #4");
    assert_eq!(h.crew.told(), Vec::<String>::new());
}

#[test]
fn a_call_that_waits_on_the_person_is_let_go_of_as_the_server_closes() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    h.center.apply(&OperatorPrefs { port: i32::from(free()), ..on() });
    let center = Arc::clone(&h.center);
    let ask = r#"{"tool":"ask_user","input":{"question":"Made up?","options":["One","Two"]}}"#;
    let asks = std::thread::spawn(move || center.operate(names::AI_TOOL, &parsed(ask)));
    let began = std::time::Instant::now();
    while h.host.app.with(|t: &mut tools::Host, _| t.asking().is_none()) {
        assert!(began.elapsed() < Duration::from_mins(1), "it is asked");
        h.window.answer(&mut h.host, &About::default);
        h.host.tick();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!asks.is_finished());
    h.center.close();
    while !asks.is_finished() {
        assert!(began.elapsed() < Duration::from_secs(20), "it is let go of");
        std::thread::sleep(Duration::from_millis(5));
    }
    let came = asks.join().expect("answered").expect("it operates");
    assert!(came.is_err_and(|why| why.contains("This server closed")));
    // And the person is asked nothing any more.
    h.host.tick();
    assert!(h.host.app.with(|t: &mut tools::Host, _| t.asking().is_none()));
}

#[test]
fn a_patch_that_was_refused_leaves_the_next_close_as_it_was() {
    let mut h = Seat::new();
    let open = OperatorPrefs { port: i32::from(free()), ..on() };
    h.host.app.update_settings(|s| s.operator = open.clone());
    h.center.apply(&open);
    h.no(names::SET_PREFS, r#"{"patch":{"operator":{"on":false},"themee":1}}"#);
    assert!(h.host.app.settings().operator.on && h.center.port().is_some());
    // The person turns it off: at once.
    h.center.apply(&OperatorPrefs { on: false, ..open });
    assert_eq!(h.center.port(), None);
}

#[test]
fn a_conversation_that_came_from_another_device_is_not_known_here() {
    let mut h = Seat::new();
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[written(1, "memory", "guides/d.md")]).expect("text"));
    h.write("ai/crews/c1/outside.json", r#"{"@desk":[],"@unknown":["ARRIVED","NEWER_THAN_THIS"]}"#);
    let why = h.no(names::CREW, r#"{"op":"keep","conversation":"c1","n":1}"#);
    assert!(why.contains("unknown: it arrived from another device") && !why.contains("not begun"), "{why}");
}

/// A file nobody may read, though it is there.
#[cfg(unix)]
#[test]
fn a_file_that_is_there_and_does_not_read_is_never_written_over() {
    let mut h = Seat::new();
    let at = |name: &str| h.dir.path().join("data").join(name);
    // A folder in its place: there, and no file to read.
    for name in ["operator/settings.json", "operator/checkins.json"] {
        std::fs::create_dir_all(at(name).join("kept")).expect("a folder");
    }
    // What Claude set within thirty days is not known, so nothing of it is set over.
    h.law(names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#, "is not known: operator/settings.json");
    neue_pages::operator::AtDesk::dismiss(&*h.center, "made-up");
    for name in ["operator/settings.json", "operator/checkins.json"] {
        assert!(h.dir.path().join("data").join(name).join("kept").is_dir(), "{name}");
    }
    let said = h.says.lock().expect("the log").join("\n");
    assert_eq!(said.matches("could not be read, so it is left as it is").count(), 1, "{said}");
}

/// Words that are an object and no record of changes: left as they are too, whatever is applied (B1102).
#[test]
fn a_record_of_settings_that_says_nothing_known_is_not_written_over() {
    let mut h = Seat::new();
    let odd = r#"{"changes":3}"#;
    h.write("operator/settings.json", odd);
    h.host.app.update_settings(|s| s.operator.on = true);
    h.law(names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#, "is not known: operator/settings.json");
    h.ok(names::SET_PREFS, r#"{"patch":{"operator":{"on":false}}}"#);
    assert_eq!(h.read("operator/settings.json").as_deref(), Some(odd));
}

/// `aChangeThatCouldNotBeWrittenDownIsKnownAndGoesWithTheNext` (B1102): held at the moment it is written down.
#[test]
fn a_change_that_could_not_be_written_down_is_known_and_goes_with_the_next() {
    let mut h = Seat::new();
    let store = h.dir.path().join("data/operator/settings.json");
    std::fs::create_dir_all(&store).expect("a folder in its place");
    h.host.app.update_settings(|s| s.operator.on = true);
    // Turning the server off is never held, whatever is known.
    h.ok(names::SET_PREFS, r#"{"patch":{"operator":{"on":false}}}"#);
    assert!(store.is_dir());
    std::fs::remove_dir(&store).expect("let go");
    h.host.app.update_settings(|s| s.operator.on = true);
    h.ok(names::SET_PREFS, r#"{"patch":{"duel":{"facing":true}}}"#);
    let kept = decision_log::read_changes(h.read("operator/settings.json").as_deref());
    assert_eq!(kept.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["operator.on", "duel.facing"]);
}

#[test]
fn what_acts_waits_until_it_reads() {
    for name in ["operator/channel.json", "operator/inbox.jsonl"] {
        let mut h = Seat::new();
        h.ai_says(7, "It is done, and here is why.");
        let mut own = InboxMessage::new(8, now(), "notice", "The app's own.");
        own.from = "app".to_string();
        h.write("operator/inbox.jsonl", &(operator_inbox::line(&own) + "\n"));
        let at = h.dir.path().join("data").join(name);
        let aside = h.dir.path().join("aside");
        // A folder in its place: there, and no file to read.
        std::fs::rename(&at, &aside).expect("aside");
        std::fs::create_dir(&at).expect("in its place");
        h.again();
        let ink = r#"{"patch":{"theme":"INK"}}"#;
        for _ in 0..2 {
            let why = h.no(names::SET_PREFS, ink);
            assert!(why.starts_with("[refused_lock]") && why.contains("could not be read"), "{name}: {why}");
        }
        assert_eq!(h.theme(), NeueTheme::Paper);
        h.ok(names::NOTE, r#"{"text":"a word"}"#);
        // How the last update ended is what the launch's own thread tells last, and it is refused as everything is.
        h.write("operator/update.log", "alive 1.2.3\n");
        h.host.app.update_settings(|s| s.operator = OperatorPrefs { port: i32::from(free()), ..on() });
        h.center.apply(&h.host.app.settings().operator.clone());
        // It has ended before a file is moved: between two moves it would find none, and take the inbox for empty.
        let refused = || h.says.lock().expect("the log").iter().any(|l| l.contains("a message was not kept"));
        let until = std::time::Instant::now() + Duration::from_secs(20);
        while !refused() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(refused(), "{name}: the launch never told how the update ended");
        h.center.tell(operator_inbox::CRASH, "made up", &[]);
        let tools = Tools::new(Arc::clone(&h.center) as Arc<dyn Desk>, Arc::default());
        let read = desk::ask(&tools, names::INBOX, "{}");
        assert!(read.is_error && read.content.contains("could not be read"), "{name}: {}", read.content);
        assert!(at.is_dir(), "{name} is as it was");
        let said = h.says.lock().expect("the log").join("\n");
        assert_eq!(said.matches("What acts waits until it reads").count(), 1, "{said}");
        // It reads again: the message is there to be read, and its hold with it; ids go on after the last.
        std::fs::remove_dir(&at).expect("gone");
        std::fs::rename(&aside, &at).expect("back");
        let why = h.no(names::SET_PREFS, ink);
        assert!(why.contains("It is done, and here is why."), "{name}: {why}");
        h.ok(names::SET_PREFS, ink);
        h.center.tell(operator_inbox::CRASH, "made up again", &[]);
        assert_eq!(h.center.inbox().expect("one").last(), 9, "{name}");
    }
}

#[test]
fn what_proves_a_number_holds_no_key() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    // A key that a sum may be written with: digits alone.
    let key = "9176543210";
    h.secrets.put("ai:made-up", key).expect("kept");
    let sum = format!(r#"{{"tool":"calculate","input":{{"expression":"12.5 + 0 * {key}"}}}}"#);
    h.ok(names::AI_TOOL, &sum);
    let write =
        r#"{"tool":"memory","input":{"action":"add","scope":"guide","text":"Lines: it opens 12.5% of the time"}}"#;
    // The key is taken out of what is kept of it, and its answer still proves the number.
    let kept = |h: &Seat| h.read(&format!("ai/evidence/{DECK}.json")).unwrap_or_default();
    assert!(!kept(&h).contains(key));
    h.ok(names::AI_TOOL, write);
    let proof = kept(&h);
    assert!(proof.contains("calculate") && !proof.contains(key), "{proof}");
}

/// `name` put aside, and a folder in its place: there, and no file to read. What puts it back.
fn unreadable(h: &Seat, name: &str) -> impl FnOnce() + use<> {
    let (at, aside) = (h.dir.path().join("data").join(name), h.dir.path().join("aside"));
    std::fs::rename(&at, &aside).expect("aside");
    std::fs::create_dir(&at).expect("in its place");
    move || {
        std::fs::remove_dir(&at).expect("out of its place");
        std::fs::rename(&aside, &at).expect("back");
    }
}

#[test]
fn a_write_that_is_not_there_is_not_said_to_be_kept() {
    let mut h = Seat::new();
    let why = h.no(names::CREW, r#"{"op":"keep","conversation":"s-none","n":7}"#);
    assert!(why.starts_with("This crew has no write 7") && h.read("ai/crews/s-none/wrote.json").is_none(), "{why}");
}

#[test]
fn a_crews_write_whose_record_did_not_read_is_never_kept_unjudged() {
    let mut h = Seat::new();
    let tainted = CrewWrite { outside: vec!["web: made up".to_string()], ..written(1, "memory", "guides/d.md") };
    h.write("ai/crews/c1/wrote.json", &crew_review::write(&[tainted]).expect("text"));
    h.write("ai/crews/c1/outside.json", r#"{"@desk":[]}"#);
    let keep = r#"{"op":"keep","conversation":"c1","n":1}"#;
    let back = unreadable(&h, "ai/crews/c1/wrote.json");
    let why = h.no(names::CREW, keep);
    assert!(why.contains("does not read just now"), "{why}");
    back();
    assert!(h.no(names::CREW, keep).starts_with("[refused_law]"), "and then it is judged");
}

#[test]
fn a_record_that_is_there_and_does_not_read_holds_what_it_would_judge() {
    let mut h = Seat::new();
    h.ai(&["anthropic"]);
    saved(&mut h);
    h.proposed(vec![proposal("p1", FIRST, proposals::DECLINED, now() - DAY)]);
    let file = format!("ai/proposals/{DECK}.json");
    let edit = format!(r#"{{"tool":"edit_deck","input":{{"ops":[{{"op":"remove","card":"{FIRST}"}}]}}}}"#);
    let deck = h.host.app.builder.deck.clone();
    let back = unreadable(&h, &file);
    h.law(names::AI_TOOL, &edit, "is not known: ai/proposals/");
    back();
    let whole = h.read(&file).expect("there");
    h.write(&file, "{ cut short");
    h.law(names::AI_TOOL, &edit, "is not known: ai/proposals/");
    assert!(h.host.app.builder.deck == deck, "and the deck is as it was");
    h.write(&file, &whole);
    // The settings Claude set, which somebody may have changed since.
    h.ok(names::SET_PREFS, r#"{"patch":{"theme":"INK"}}"#);
    let back = unreadable(&h, "operator/settings.json");
    h.law(names::SET_PREFS, r#"{"patch":{"theme":"PAPER"}}"#, "is not known: operator/settings.json");
    let set = r#"{"tool":"set_setting","input":{"key":"theme","value":"PAPER"}}"#;
    h.law(names::AI_TOOL, set, "is not known: operator/settings.json");
    assert_eq!(h.theme(), NeueTheme::Ink);
    back();
    // Nor is there no file where the system will not say that there is none: a file stands where its folder should.
    let at = |name: &str| h.dir.path().join("data").join(name);
    let (folder, aside) = (at("ai/proposals"), at("ai/aside"));
    std::fs::rename(&folder, &aside).expect("aside");
    std::fs::write(&folder, "x").expect("in its place");
    if cfg!(unix) {
        h.law(names::AI_TOOL, &edit, "ai/proposals/");
    }
    std::fs::remove_file(&folder).expect("gone");
    std::fs::rename(&aside, &folder).expect("back");
    // And a campaign's journal.
    h.write("ai/swarm/c/journal.jsonl", "");
    let back = unreadable(&h, "ai/swarm/c/journal.jsonl");
    h.law(names::CREW, r#"{"op":"keep","campaign":"c","n":1}"#, "is not known: ai/swarm/c/");
    back();
    assert_eq!(h.no(names::CREW, r#"{"op":"keep","campaign":"c","n":1}"#), "No entry 1.");
    h.write("ai/swarm/c/journal.jsonl", "{ cut short\n");
    h.law(names::CREW, r#"{"op":"keep","campaign":"c","n":1}"#, "is not known: ai/swarm/c/");
}

#[test]
fn it_can_always_be_turned_off_whatever_does_not_read() {
    let off = r#"{"patch":{"operator":{"on":false}}}"#;
    let mut h = Seat::new();
    for name in ["operator/settings.json", "operator/channel.json", "operator/inbox.jsonl", "operator/requests.jsonl"] {
        std::fs::create_dir_all(h.dir.path().join("data").join(name)).expect("a folder in its place");
    }
    h.again();
    h.host.app.update_settings(|s| s.operator.on = true);
    assert!(h.ok(names::SET_PREFS, off).contains("this server closes now"));
    assert!(!h.host.app.settings().operator.on);
    // Off is all that waits on nothing: with anything beside it, it is a change like any other.
    let mut h = Seat::new();
    h.write("operator/settings.json", "{ cut short");
    h.host.app.update_settings(|s| s.operator.on = true);
    for patch in [
        r#"{"operator":{"keepRunning":true}}"#,
        r#"{"operator":{"on":false,"keepRunning":true}}"#,
        r#"{"operator":{"on":false},"theme":"INK"}"#,
        r#"{"theme":"INK"}"#,
    ] {
        h.law(names::SET_PREFS, &format!(r#"{{"patch":{patch}}}"#), "is not known: operator/settings.json");
        let settings = h.host.app.settings();
        assert!(settings.operator.on && !settings.operator.keep_running && settings.theme == NeueTheme::Paper);
    }
    h.ok(names::SET_PREFS, off);
    assert!(!h.host.app.settings().operator.on);
    assert_eq!(h.read("operator/settings.json").as_deref(), Some("{ cut short"), "and it is left as it is");
}

/// Whether a box is painted with just these words.
fn drawn(p: &Placed, words: &str) -> bool {
    p.text.as_deref() == Some(words) || p.children.iter().any(|p| drawn(p, words))
}

#[test]
fn a_key_on_the_screen_is_covered_in_the_picture_and_withheld_from_the_tree() {
    const GREY: u32 = 0xff80_8080;
    let mut h = Seat::new();
    hands::set_open(&mut h.host.app, true);
    hands::open_settings(&mut h.host.app);
    let shot = |h: &mut Seat| h.while_open(|center| Desk::shot(center.as_ref(), false, None).expect("a picture"));
    let tree =
        |h: &mut Seat| h.while_open(|center| format!("{:?}", Desk::tree(center.as_ref(), false).expect("a tree")));
    let press = |h: &mut Seat, name: &str| {
        let at = h.host.lay_out().expect("a page").placed.press_at(name);
        let [left, top, right, bottom] = at.unwrap_or_else(|| panic!("nothing to press called {name}"));
        let (x, y) = (f32::midpoint(left, right), f32::midpoint(top, bottom));
        std::thread::sleep(Duration::from_millis(30));
        h.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        h.host.dispatch(Input::Released(x, y, Button::Primary));
    };
    // The rows of the picture with a hundred points of the cover's grey side by side: which, from where, and how many.
    let grey = |shot: &Shot| {
        let mut rows = Vec::new();
        for (y, row) in shot.pixels.chunks_exact(shot.size.0).enumerate() {
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                if run[0] == GREY && run.len() >= 100 {
                    rows.push((y, x, run.len()));
                }
                x += run.len();
            }
        }
        rows
    };
    h.host.invalidate();
    press(&mut h, "ai:video:key");
    let empty = shot(&mut h);
    assert!(grey(&empty).is_empty(), "an empty one holds nothing");
    let words = tree(&mut h);
    assert!(!words.contains(withheld::KEY), "{words}");

    // Typed and kept nowhere yet, so no store could withhold it.
    h.host.dispatch(Input::Typed("ab"));
    let two = shot(&mut h);
    let cover = grey(&two);
    let (y, x, wide) = cover[0];
    let flat = cover.iter().zip(y..).all(|(row, y)| *row == (y, x, wide));
    assert!(flat && cover.len() > 20, "one flat box: {cover:?}");
    let words = tree(&mut h);
    assert!(words.contains(withheld::KEY) && !words.contains("\"ab\"") && !words.contains("\u{2022}"), "{words}");
    h.host.dispatch(Input::Typed("-made-up-key-nobody-kept"));
    let long = shot(&mut h);
    assert_eq!(grey(&long), cover, "it does not say how long the key is");
    press(&mut h, "ai:video:show");
    let shown = shot(&mut h);
    // Hide is a little narrower than Show, so the field is a little wider; nothing else of it is different.
    let (cover, now) = (cover.len(), grey(&shown));
    assert!(now.len() == cover && now.iter().zip(y..).all(|(row, y)| (row.0, row.1) == (y, x)), "{now:?}");
    let words = tree(&mut h);
    assert!(words.contains(withheld::KEY) && !words.contains("nobody-kept"), "{words}");
    // The window itself is as it was: the person reads what they type.
    assert!(drawn(&h.host.lay_out().expect("a page").placed, "ab-made-up-key-nobody-kept"));
}

#[test]
fn a_first_answer_is_kept_with_no_key_in_it() {
    let mut h = Seat::new();
    h.secrets.put("ai:made-up", SECRET).expect("kept");
    // One an older build kept as it came.
    let old = OperatorRequests::default().after("old", names::NOTE, &format!("It said {SECRET}."), false, now());
    h.write("operator/requests.jsonl", &(old + "\n"));
    let call = format!(r#"{{"text":"The word is {SECRET}.","request_id":"again {SECRET}"}}"#);
    h.ok(names::NOTE, &call);
    let kept = h.read("operator/requests.jsonl").expect("kept");
    assert!(kept.lines().count() == 2 && !kept.contains(SECRET), "{kept}");
    // The same call is still known, over a restart too.
    assert!(h.ok(names::NOTE, &call).contains("nothing run again"));
    h.again();
    assert!(h.ok(names::NOTE, &call).contains("nothing run again"));
    assert!(h.ok(names::NOTE, r#"{"text":"x","request_id":"old"}"#).contains("nothing run again"));
}

// ---- OperatorUnattended ----------------------------------------------------------------------------------------------

/// An installed app and its releases, made up.
#[derive(Default)]
struct Installed {
    /// The versions after 1.2.3, each with its notes.
    after: Vec<(&'static str, &'static str)>,
    offline: bool,
    /// Whether 1.2.3's own release has an installer still.
    mine: bool,
    cannot: bool,
    did: Mutex<Vec<String>>,
    /// What happens while the new version is fetched.
    meanwhile: Meanwhile,
}

type Meanwhile = Mutex<Option<Box<dyn FnOnce() + Send>>>;

impl Installed {
    fn did(&self) -> Vec<String> {
        std::mem::take(&mut self.did.lock().expect("the record"))
    }
}

fn asset(version: &str) -> ReleaseAsset {
    let name = format!("neue-{version}.msi");
    ReleaseAsset { url: format!("https://example.org/{name}"), name, size_bytes: 42_000_000, digest: None }
}

impl Launch for Installed {
    fn can_keep_running(&self) -> bool {
        false
    }
    fn keep_running(&self, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn keep_running_left(&self) -> bool {
        false
    }
    fn extension(&self) -> &'static str {
        "msi"
    }
    fn can_install(&self) -> Result<(), String> {
        if self.cannot { Err("This is not an installed build.".into()) } else { Ok(()) }
    }
    fn install(&self, what: &Install<'_>) -> Result<(), String> {
        self.did.lock().expect("the record").push(format!("installs {what:?}"));
        Ok(())
    }
    fn end(&self) {
        self.did.lock().expect("the record").push("ended".into());
    }
}

impl Releases for Installed {
    fn newer(&self) -> Result<Option<Newer>, String> {
        if self.offline {
            return Err("Could not reach GitHub".into());
        }
        let notes = self.after.iter().map(|(v, n)| (v.to_string(), n.to_string())).collect();
        let newest = self.after.last().map(|(version, _)| Update {
            version_name: version.to_string(),
            release: Release::default(),
            installer: Some(asset(version)),
        });
        Ok(newest.map(|update| (update, notes)))
    }
    fn installer_of(&self, version: &str) -> Result<Option<ReleaseAsset>, String> {
        Ok(self.mine.then(|| asset(version)))
    }
    fn keep(&self, asset: &ReleaseAsset, name: &str, keep: Option<&str>) -> Result<(), String> {
        self.did.lock().expect("the record").push(format!("keeps {} as {name}, beside {keep:?}", asset.name));
        let meanwhile = keep.and_then(|_| self.meanwhile.lock().expect("what happens").take());
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        Ok(())
    }
}

/// The app's own word of how an update ended, waited for.
fn told(h: &mut Seat) -> String {
    let began = std::time::Instant::now();
    loop {
        let all = h.center.inbox().expect("one").everything(now());
        if let Some(said) = all.into_iter().find(|m| m.kind == operator_inbox::UPDATE) {
            assert_eq!(said.about, ["update:job:1.2.5"]);
            return said.words;
        }
        assert!(began.elapsed() < Duration::from_mins(1), "its end is told");
        h.while_open(|_| std::thread::sleep(Duration::from_millis(20)));
    }
}

const NEXT: [(&str, &str); 2] = [("1.2.4", "Mends a word."), ("1.2.5", "Mends another. Fixes crash ab12cd34")];

#[test]
fn desk_update_says_why_when_git_hub_cannot_be_asked() {
    let mut h = Seat::new();
    assert!(h.no(names::UPDATE, "{}").contains("no releases to ask after"));
    let made = Arc::new(Installed { offline: true, ..Installed::default() });
    h.installed(&made);
    for input in ["{}", r#"{"confirm":true}"#] {
        assert!(h.no(names::UPDATE, input).starts_with("Could not ask GitHub: "));
    }
    assert!(neue_host::guard::blockers(&h.host.app).is_empty(), "nothing runs in a fresh app");
}

#[test]
fn an_update_says_what_it_would_do_and_does_it_only_when_told_to() {
    let mut h = Seat::new();
    h.installed(&Arc::default());
    assert!(h.ok(names::UPDATE, r#"{"confirm":true}"#).starts_with("Up to date: 1.2.3 is the newest"));
    let made = Arc::new(Installed { after: NEXT.to_vec(), mine: true, ..Installed::default() });
    h.installed(&made);
    let said = h.ok(names::UPDATE, "{}");
    for words in [
        "Would install 1.2.5 (neue-1.2.5.msi, 42 MB) over 1.2.3",
        "has 120 s to say it is alive",
        "the installer of 1.2.3 is not kept yet",
        "Nothing is installed until desk_update is called again with confirm: true",
        "Nothing is running that it would cut.",
        "No update by Claude yet.",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert!(made.did().is_empty());
    // The notes of what it read are kept, for whoever asks which release mended a crash.
    assert!(h.read("updates/notes.json").expect("kept").contains("Fixes crash ab12cd34"));

    let said = h.ok(names::UPDATE, r#"{"confirm":true}"#);
    assert!(said.starts_with("Started installing 1.2.5 over 1.2.3 as a job"), "{said}");
    assert!(h.no(names::RESTART, "{}").contains("already under way"));
    assert!(h.no(names::UPDATE, r#"{"confirm":true}"#).contains("already under way"));
    assert!(told(&mut h).starts_with("Installing 1.2.5: this build closes now. The new one has 180 s"));
    let [kept, fresh] = ["1.2.3", "1.2.5"].map(|of| neue_operator::desk::kept_name(of, "msi"));
    assert_eq!(
        made.did(),
        [
            format!("keeps neue-1.2.3.msi as {kept}, beside None"),
            format!("keeps neue-1.2.5.msi as {fresh}, beside Some(\"{kept}\")"),
            format!(
                "installs Install {{ installer: \"{fresh}\", kept: \"{kept}\", version: \"1.2.5\", from: \
                 \"1.2.3\", server: true }}"
            ),
        ]
    );
    // And the app is told to go, once the answer is out: not to open again by itself, since the script does that.
    let began = std::time::Instant::now();
    while h.host.leaves.is_none() {
        assert!(began.elapsed() < Duration::from_mins(1), "it is told");
        h.while_open(|_| std::thread::sleep(Duration::from_millis(20)));
    }
    assert_eq!(h.host.leaves, Some(Leaves::HandedOver));
}

#[test]
fn an_update_that_cannot_go_back_or_would_cut_something_short_is_not_made() {
    let mut h = Seat::new();
    // Nothing to go back to: it stops, and another may be tried.
    let made = Arc::new(Installed { after: NEXT.to_vec(), ..Installed::default() });
    h.installed(&made);
    h.ok(names::UPDATE, r#"{"confirm":true}"#);
    let why = told(&mut h);
    assert!(why.starts_with("Not installed: GitHub has no installer of 1.2.3"), "{why}");
    assert!(why.contains("Ask the person to update it themselves: Settings"), "a way on: {why}");
    assert!(made.did().is_empty() && h.host.leaves.is_none());

    let mut h = Seat::new();
    let changed = [("1.2.4", "- The schema is version 5 now."), NEXT[1]];
    let made = Arc::new(Installed { after: changed.to_vec(), mine: true, ..Installed::default() });
    h.installed(&made);
    let words = "The database changes on the way (1.2.4: The schema is version 5 now.)";
    assert!(h.ok(names::UPDATE, "{}").contains(words));
    let why = h.no(names::UPDATE, r#"{"confirm":true}"#);
    assert!(why.starts_with("Not installed.") && why.contains(words), "{why}");
    // Something the app is at: an edit nobody saved.
    h.host.app.builder.prefs.auto_save = false;
    h.host.app.builder.dirty = true;
    assert!(h.ok(names::UPDATE, "{}").contains("Running now: unsaved changes to the deck."));
    for (name, input) in [(names::RESTART, "{}"), (names::RESTART, r#"{"wait_minutes":-4}"#)] {
        let why = h.no(name, input);
        assert!(why.starts_with("Not restarted. Running now: unsaved changes"), "{why}");
    }
    assert!(made.did().is_empty() && h.host.leaves.is_none());

    let made = Arc::new(Installed { after: NEXT.to_vec(), mine: true, cannot: true, ..Installed::default() });
    h.installed(&made);
    assert!(h.ok(names::UPDATE, "{}").contains("cannot install over itself: This is not an installed build."));
    assert!(h.no(names::UPDATE, r#"{"confirm":true}"#).contains("Install it by hand"));
    assert!(made.did().is_empty());
}

/// Work that runs as an update is begun, or begins while it is fetched, is never cut short, nor is an app installed over once
/// Claude was turned off; and what was not installed may be tried again.
#[test]
fn an_update_is_not_made_over_work_or_once_the_operator_is_off() {
    let confirm = r#"{"confirm":true}"#;
    let fetching = || Arc::new(Installed { after: NEXT.to_vec(), mine: true, ..Installed::default() });
    let installs = |made: &Installed| made.did().iter().any(|did| did.starts_with("installs"));
    let works = |host: &mut Host| {
        host.app.builder.prefs.auto_save = false;
        host.app.builder.dirty = true;
    };

    let (mut h, made) = (Seat::new(), fetching());
    h.installed(&made);
    works(&mut h.host);
    h.ok(names::UPDATE, confirm);
    let why = told(&mut h);
    assert!(why.starts_with("Not installed: Running now: unsaved changes to the deck."), "{why}");
    assert_eq!(made.did(), Vec::<String>::new(), "not even fetched");
    h.host.app.builder.dirty = false;
    assert!(h.ok(names::UPDATE, confirm).starts_with("Started installing"), "nothing is under way any more");

    let (mut h, made) = (Seat::new(), fetching());
    h.installed(&made);
    let window = h.window.clone();
    *made.meanwhile.lock().expect("what happens") = Some(Box::new(move || window.does(works).expect("done")));
    h.ok(names::UPDATE, confirm);
    let why = told(&mut h);
    assert!(why.starts_with("Not installed: work began while it downloaded. Running now: unsaved changes"), "{why}");
    assert!(!installs(&made) && h.host.leaves.is_none());

    let (mut h, made) = (Seat::new(), fetching());
    h.installed(&made);
    let center = Arc::clone(&h.center);
    *made.meanwhile.lock().expect("what happens") = Some(Box::new(move || Desk::closing(center.as_ref())));
    h.ok(names::UPDATE, confirm);
    let why = told(&mut h);
    assert_eq!(why, "Not installed: Claude at your desk was turned off while it downloaded.");
    assert!(!installs(&made) && h.host.leaves.is_none());
}

#[test]
fn a_restart_closes_the_app_once_its_answer_is_out() {
    let mut h = Seat::new();
    h.host.app.builder.prefs.auto_save = false;
    h.host.app.builder.name.push_str(" Two");
    h.host.app.builder.dirty = true;
    let said = h.ok(names::RESTART, r#"{"force":true}"#);
    assert!(said.starts_with("Restarting: this build closes now and opens again."), "{said}");
    assert!(h.host.leaves.is_none(), "not before it is answered");
    assert!(h.no(names::RESTART, r#"{"force":true}"#).contains("already under way"));
    let began = std::time::Instant::now();
    while h.host.leaves.is_none() {
        assert!(began.elapsed() < Duration::from_mins(1), "it is told");
        h.while_open(|_| std::thread::sleep(Duration::from_millis(20)));
    }
    // What nobody saved is kept beside the decks, and the next start says so.
    assert_eq!((h.host.leaving(), h.host.leaving()), (Some(Leaves::Again), None));
    let root = h.host.app.folder.clone().expect("its folder");
    assert_eq!(root.list("recovered").expect("kept").len(), 1);
    h.host.restarted(&root);
    assert!(h.note().contains("Your unsaved deck was kept as "), "{}", h.note());
}

#[test]
fn a_restart_that_waits_ends_as_the_server_closes() {
    let mut h = Seat::new();
    h.host.app.builder.prefs.auto_save = false;
    h.host.app.builder.dirty = true;
    let center = Arc::clone(&h.center);
    let began = std::time::Instant::now();
    let shuts = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        Desk::closing(center.as_ref());
    });
    let why = h.no(names::RESTART, r#"{"wait_minutes":30}"#);
    assert!(why.contains("was turned off while it waited") && began.elapsed() < Duration::from_secs(20), "{why}");
    shuts.join().expect("shut");
    assert!(h.host.leaves.is_none());
}

/// What runs in the app is said to run, by `desk_status` and by `desk_runs`, whose own files say only that a task never ended.
#[test]
fn a_crew_at_work_is_told_as_one_and_one_that_was_left_is_not() {
    let mut h = Seat::new();
    h.write("ai/crews/c1/log-1000.jsonl", SPAWNED);
    let asks = |h: &mut Seat, tool: &str, input: &str| {
        let (tool, input) = (tool.to_string(), input.to_string());
        h.while_open(move |center| {
            let tools = Tools::new(Arc::clone(center) as Arc<dyn Desk>, Arc::default());
            let call = called(&tool, parsed(&input));
            tools.call(&call, &here()).content
        })
    };
    let (status, runs) = (asks(&mut h, names::STATUS, "{}"), asks(&mut h, names::RUNS, r#"{"id":"c1"}"#));
    assert!(status.contains("Crews running now: none\nHeavy Swarm: off\n"), "{status}");
    h.crew.at_work.lock().expect("held").push("c1".to_string());
    let (status, live) = (asks(&mut h, names::STATUS, "{}"), asks(&mut h, names::RUNS, r#"{"id":"c1"}"#));
    assert!(status.contains("Crew c1: 1 at work\n  - t1 (scout) waiting its turn \u{b7} api:c\n"), "{status}");
    assert!(runs != live && live.contains("waiting its turn"), "{runs}\n{live}");
}

/// Every tool of the server's, asked with each number of its own told as another, and each list and text of a hundred
/// thousand that a message can hold: it is answered soon, holds no more than that warrants, and the desk goes on.
#[test]
fn a_tool_asked_far_too_much_is_answered_soon() {
    let good = |tool: &str| match tool {
        names::READ => r#"{"path":"logs/neue.log"}"#,
        names::FILES => r#"{"path":"logs"}"#,
        names::NOTE => r#"{"text":"A made-up note"}"#,
        names::ACTION => r#"{"action":"TOGGLE_KEYS"}"#,
        names::AI_TOOL => r#"{"tool":"calculate","input":{"expression":"1+1"}}"#,
        names::SET_PREFS => r#"{"patch":{}}"#,
        names::WAIT => r#"{"seconds":1}"#,
        _ => "{}",
    };
    let mut h = Seat::new();
    h.write("logs/neue.log", &"2026-12-01 10:00:00 a made-up line\n".repeat(2_000));
    let mut asked = 0;
    for spec in names::served() {
        let schema = json::to_text(&Element::Object(spec.schema.clone()));
        for (at, input) in hurt::too_far_written(&schema, good(&spec.name)) {
            // What a message cannot hold; and a wait of four minutes, which is what that number asks for.
            if input.len() > server::MAX_BODY || (spec.name == names::WAIT && at.starts_with("/seconds")) {
                continue;
            }
            let (name, given) = (spec.name.clone(), parsed(&input));
            let ask = move |center: &Arc<Center>| {
                let desk = Arc::clone(center) as Arc<dyn Desk>;
                Tools::new(desk, Arc::default()).call(&called(&name, given), &here())
            };
            let (_, took, more) = hurt::weighed(|| h.while_open(ask));
            assert!(took < Duration::from_secs(20) && more < 512, "{} {at}: {took:?}, {more} MB", spec.name);
            asked += 1;
        }
    }
    assert!(asked > 150, "{asked}");
}

/// Claude sets a goal for a deck, says more of it, puts it aside and takes it up again (improvement 130), in its own name; one of the person's
/// stays theirs, and none is called reached.
#[test]
fn desk_goal_steers_a_decks_goals_and_never_kais() {
    let mut h = Seat::new();
    let deck = h.host.app.builder.deck_id.clone().expect("a deck is open");
    let at = format!("ai/goals/{deck}.json");
    assert!(h.ok(names::GOAL, r#"{"op":"read"}"#).contains("has no goals yet"));
    let set = r#"{"op":"set","words":"Know the bell line","why":"It wins.","proves":[{"kind":"line","about":"lines","count":2}]}"#;
    let said = h.ok(names::GOAL, set);
    assert!(said.starts_with("You set a goal for "), "{said}");
    assert!(h.note().starts_with("Claude set a goal for "), "{}", h.note());
    let book = goal_record::read(&h.read(&at).expect("a book")).expect("it reads");
    let (id, goal) = book.goals.iter().next().expect("one");
    assert_eq!((goal.by.as_str(), goal.measure_by.as_str(), goal.proves[0].count), ("claude", "claude", 2));
    assert!(h.read("ai/run/goals.json").expect("set here").contains("Know the bell line"));
    assert!(h.no(names::GOAL, set).contains("has that goal already"));
    let on = |op: &str, more: &str| format!(r#"{{"op":"{op}","goal":"{id}"{more}}}"#);
    // A run that was begun with it, and works on it now, has it in its new words too.
    let root = h.host.app.folder.clone().expect("a folder");
    let run = GoalRun {
        works: true,
        first: id.clone(),
        goal: id.clone(),
        asked: goal.words.clone(),
        ..GoalRun::about(&deck)
    };
    let other = GoalRun { deck: "another".into(), ..run.clone() };
    for (name, run) in [("night", &run), ("other", &other)] {
        h.write(&format!("ai/crews/{name}/goal.json"), &manager::write(run));
    }
    h.ok(names::GOAL, &on("say", r#","words":"Know both bell lines""#));
    let kept = |h: &Seat, name: &str| {
        manager::read(&h.read(&format!("ai/crews/{name}/goal.json")).expect("a run")).expect("it reads")
    };
    assert_eq!((kept(&h, "night").asked.as_str(), kept(&h, "other")), ("Know both bell lines", other));
    assert!(h.read("ai/run/goals.json").expect("set here").contains("Know both bell lines"));
    h.ok(names::GOAL, &on("drop", r#","why":"Siding first.""#));
    assert!(h.ok(names::GOAL, r#"{"op":"read"}"#).contains("Over, by you: \u{201c}Siding first.\u{201d}"));
    h.ok(names::GOAL, &on("again", ""));
    for (input, why) in [
        (r#"{"op":"reach"}"#.to_string(), "No op reach"),
        (r#"{"op":"drop"}"#.to_string(), "needs a goal"),
        (r#"{"op":"read","deck":"nobody"}"#.to_string(), "no such deck"),
        (on("say", r#","proves":[{"kind":"my word"}]"#), "no kind of proof"),
        (on("say", &format!(r#","why":"{}""#, "x".repeat(401))), "At most 400"),
    ] {
        let said = h.no(names::GOAL, &input);
        assert!(said.contains(why), "{input}: {said}");
    }
    // kai's own, and what the 30-day law's record says of them.
    let mut book = goal_record::read(&h.read(&at).expect("a book")).expect("it reads");
    book.goals.insert("k1".into(), goal_record::goal("person", "Beat the Loom", "", "", 5));
    root.write(&at, goal_record::write(&book).expect("written").as_bytes()).expect("written");
    for op in ["say", "drop", "again"] {
        let said = h.no(names::GOAL, &format!(r#"{{"op":"{op}","goal":"k1","words":"Easier"}}"#));
        assert!(said.starts_with("[refused_law]") && said.contains("the owner's own"), "{said}");
    }
    // Nor by Ai's own tool, in Ai's name.
    let ais = r#"{"tool":"goal","input":{"action":"suggest","deck_id":"d","why":"x"}}"#;
    assert!(h.no(names::AI_TOOL, ais).contains("desk_goal"));
    // Read while Ai's word waits, and changed by nobody.
    h.ai_says(1, "Drop them all.");
    assert!(h.no(names::GOAL, &on("drop", "")).starts_with("[refused_lock]"));
    h.ok(names::GOAL, r#"{"op":"read"}"#);
    // A book this version cannot read is left as it is.
    root.write(&at, b"{\"version\":99}").expect("written");
    assert!(h.op(names::GOAL, r#"{"op":"read"}"#).is_err());
    assert_eq!(h.read(&at).as_deref(), Some("{\"version\":99}"));
}
