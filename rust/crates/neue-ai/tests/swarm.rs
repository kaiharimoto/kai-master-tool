//! Heavy Swarm over a folder of its own, made-up models and a made-up desk: `SwarmOnPathTest`, `SwarmOffTest` and
//! `ProviderMixTest` by name; a unit to its Keep; whole campaigns, stopped and cut off. No request leaves this device.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::running::Crews;
use neue_ai::remote::Files;
use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::desk::{Go, Reversed};
use neue_ai::remote::on_desk::{Begins, OnDesk};
use neue_ai::remote::standing::Runs;
use neue_ai::sleep::Sleep;
use neue_ai::swarm::campaigns::{self, TICK_MS, entry as line};
use neue_ai::swarm::measures::{QUESTION, Series, Told, Verdict};
use neue_ai::swarm::review::{STALE, Said};
use neue_ai::swarm::scheduler::{CHECK, OPPONENT_READ, SEMINAR_READ, STUDY_DECISION, STUDY_LINE, STUDY_PLAN};
use neue_ai::swarm::study::{Cut, SETTLED};
use neue_ai::swarm::unit::{RanCheck, Unit};
use neue_ai::swarm::{Checked, Home, Local, Moment, Swarms, files};
use neue_ai::traces::Clock as _;
use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::brain::brain_checks;
use neue_core::ai::chat::{Part, ToolResult};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_clearing::{DAY_MS, LOOKS, Looks, Stays};
use neue_core::ai::crew::routes::{CUSTOM, Resolved};
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::evidence::evidence::Source as Evidence;
use neue_core::ai::goal::record::{self, GoalBook};
use neue_core::ai::held;
use neue_core::ai::lint::claim::{self, Claim as Written};
use neue_core::ai::lint::rule::{self, Mistake, Rules, Says};
use neue_core::ai::lint::standing;
use neue_core::ai::playbook::playbook::{self, Check, Kind, Play, Playbook, Source, Step, line_print};
use neue_core::ai::playbook::playbook_edits;
use neue_core::ai::playbook::playbook_ids;
use neue_core::ai::report::book::{book_notes, book_suggestions, guide_book};
use neue_core::ai::swarm::campaign::{self, Campaign, Lanes, PAUSED, QuietHours, RUNNING, RouteStep, STOPPED};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry, UNIT_QUEUED, kinds};
use neue_core::ai::swarm::day_stop::{self, DayStop};
use neue_core::ai::swarm::keep::chapter as keep_chapter;
use neue_core::ai::swarm::keep::draft::{
    self, AWAITING_KEEPER, Draft, DraftSource, HELD, KEPT, OPEN, REFUSED, SITTING, UNDONE, WAITING, Who,
};
use neue_core::ai::swarm::keep::keep_apply;
use neue_core::ai::swarm::keep::keep_journal::{
    self, DESK, DecidedBy, JournalEntry, JournalOutcome, KEEPING, OPERATOR, Reversal,
};
use neue_core::ai::swarm::keep::keeper_verdict;
use neue_core::ai::swarm::measure::{sealed_exam, three_way};
use neue_core::ai::swarm::plan_admit;
use neue_core::ai::swarm::rate::counted::{Counted, Decided, Game, Opening};
use neue_core::ai::swarm::rate::parts::WebDeck;
use neue_core::ai::swarm::steer::ENOUGH;
use neue_core::ai::swarm::{progress_chapter, regional_view, swarm_paths};
use neue_core::ai::tool_tiers;
use neue_core::ai::tool_tiers::OFF;
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::Map;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::operator::campaign_seat;
use neue_core::operator::decision_log::DecidedWho;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs, Route, RoutePrefs};
use neue_net::live::Stop;
use quick::quick;

use crew_room::brains::Brains;
use crew_room::{Room, answered, answers, connection, held, plain, round, until, used};

mod crew_room;

/// What is done in a moment held open.
type Then = Box<dyn FnOnce() + Send>;

/// How far a night's clock goes on as a campaign's loop rests.
type Pace = Arc<dyn Fn() -> i64 + Send + Sync>;

/// What the app knows, as a test has it.
struct Desk {
    files: AiFiles,
    /// The lines a check proves; every one of them when there is none named.
    proves: Mutex<Option<Vec<String>>>,
    refuses: Mutex<Option<String>>,
    checked: Mutex<Vec<Vec<String>>>,
    /// What another hand does as lines are checked.
    checking: Mutex<Option<Then>>,
    engine: Mutex<bool>,
    sitting: Mutex<Option<String>>,
    /// The deck that is in the library no more.
    lost: Mutex<Option<String>>,
    web: Mutex<Vec<WebDeck>>,
    /// What was counted of how the deck is played.
    counted: Mutex<Counted>,
    goals: Mutex<Option<(GoalBook, BTreeMap<String, String>)>>,
    /// Every deck there is, whichever is asked for.
    deck: Mutex<Option<Deck>>,
    /// The cards the app has read; none as it opens.
    cards: Mutex<Arc<CardIndex>>,
    /// The deck's print.
    print: Mutex<String>,
    /// The deck's rules made of Ai's mistakes; none where they do not read.
    rules: Mutex<Option<Rules>>,
    /// What was told of a draft they refused.
    broken: Mutex<Vec<String>>,
    corrected: Mutex<Vec<playbook_edits::Draft>>,
    notes: Mutex<Vec<String>>,
    /// The quiet notes the person was given.
    told: Mutex<Vec<String>>,
    awake: Mutex<Vec<bool>>,
    /// The system takes until this says why it could not hold the computer awake.
    slow: Mutex<Option<mpsc::Receiver<String>>>,
    login: Mutex<Vec<bool>>,
    hour: Mutex<Option<i32>>,
    series: Mutex<Option<Arc<Plays>>>,
    /// What is done in the next moment of a kind, before it goes on.
    then: Mutex<Option<(Moment, Then)>>,
    /// How often the loop over waiting drafts was about to end.
    ends: AtomicUsize,
    /// How often it was told that something it shows is another.
    changes: AtomicUsize,
    /// A night's clock, on by a tick at each of the loop's rests, which then last no time.
    night: Mutex<Option<Arc<crew_room::Time>>>,
    /// What happens as a campaign's loop next rests, between two of its steps.
    resting: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// How far the night's clock goes on at each rest, where it is not by a tick. The loop looks again only once this has answered.
    pace: Mutex<Option<Pace>>,
}

impl Home for Desk {
    fn check(&self, deck: &str, lines: &[String]) -> Checked {
        if std::env::var_os(ENDS).is_some() {
            // The playbook is saved, and the journal has no more than the Keep's intent.
            std::process::exit(ENDED);
        }
        held(&self.checked).push(lines.to_vec());
        let checking = held(&self.checking).take();
        if let Some(checking) = checking {
            checking();
        }
        if let Some(why) = held(&self.refuses).clone() {
            return Checked { refused: Some(why) };
        }
        let mut book = read(&self.files, deck);
        let proves = held(&self.proves).clone();
        for p in book.entries.iter_mut().filter(|p| lines.contains(&p.id)) {
            if proves.as_ref().is_none_or(|ids| ids.contains(&p.id)) {
                p.check = Some(proof(p));
            }
        }
        write(&self.files, &book);
        Checked::default()
    }

    fn prove(&self, deck: &str, ids: &[String]) -> Checked {
        let book = read(&self.files, deck);
        let proves = held(&self.proves).clone();
        let mut had = brain_checks::read(self.files.read(&brain_checks::path(deck)).as_deref());
        for p in book.entries.iter().filter(|p| ids.contains(&p.id)) {
            let state = if proves.as_ref().is_none_or(|ids| ids.contains(&p.id)) { "measured" } else { "contradicted" };
            let print = line_print(p);
            let record = format!(
                r#"{{"item":"p:{}","kind":"decision","print":"{print}","state":"{state}","why":"Made up.","at":5}}"#,
                p.id
            );
            had = brain_checks::put(&had, plain(&record));
        }
        self.files.write(&brain_checks::path(deck), Some(&brain_checks::write(&had))).expect("kept");
        Checked::default()
    }

    fn engine_busy(&self) -> bool {
        *held(&self.engine)
    }

    fn sitting(&self, deck: &str) -> bool {
        held(&self.sitting).as_deref() == Some(deck)
    }

    fn held_out(&self, _: &str, reference: &str) -> bool {
        reference.contains("held-out-replay")
    }

    fn web(&self, _: &str) -> Vec<WebDeck> {
        held(&self.web).clone()
    }

    fn goals(&self, _: &str) -> Option<(GoalBook, BTreeMap<String, String>)> {
        held(&self.goals).clone()
    }

    fn counted(&self, _: &str) -> Counted {
        held(&self.counted).clone()
    }

    fn deck(&self, _: &str) -> Option<Deck> {
        held(&self.deck).clone()
    }

    fn cards(&self) -> Arc<CardIndex> {
        held(&self.cards).clone()
    }

    fn deck_name(&self, deck: &str) -> Option<String> {
        Some(format!("Made {deck}"))
    }

    fn deck_is_gone(&self, deck: &str) -> bool {
        held(&self.lost).as_deref() == Some(deck)
    }

    fn ruled(&self, _: &str, entries: &[(String, Written)]) -> Option<Vec<(String, Vec<String>)>> {
        let (rules, cards) = (held(&self.rules).clone()?, self.cards());
        let said = |c: &Written| standing::judge(&rules, &standing::Held::default(), &cards, c).refused;
        Some(entries.iter().map(|(id, c)| (id.clone(), said(c).into_iter().map(|(_, why)| why).collect())).collect())
    }

    fn rules_refused(&self, _: &str, entries: &[(String, Written)], came: &str) {
        held(&self.broken).extend(entries.iter().map(|(id, _)| format!("{id} of {came}")));
    }

    fn rules_outvoted(&self, _: &str, entries: &[(String, Written)]) {
        let cards = self.cards();
        if let Some(rules) = held(&self.rules).as_mut() {
            for (_, claim) in entries {
                standing::right(rules, claim, ("kept", false), &cards, 9_000);
            }
        }
    }

    fn deck_print(&self, _: &str) -> String {
        held(&self.print).clone()
    }

    fn card(&self, name: &str) -> Option<(String, String)> {
        Some((name.to_string(), "Made-up text.".to_string()))
    }

    fn correct(&self, deck: &str, d: &playbook_edits::Draft) -> String {
        held(&self.corrected).push(d.clone());
        let mut book = read(&self.files, deck);
        let title = d.title.clone().unwrap_or_default();
        let sources = d.sources.clone().unwrap_or_default();
        book.entries.push(Play { sources, ..Play::new("principle-90", Kind::Principle, &title) });
        write(&self.files, &book);
        "Kept.".to_string()
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn book_changed(&self) {}

    fn local(&self, at: i64) -> Local {
        let mut local = Local::of(at, 0);
        if let Some(hour) = *held(&self.hour) {
            local.hour = hour;
        }
        local
    }

    fn series(&self) -> Option<Arc<dyn Series>> {
        held(&self.series).clone().map(|s| s as Arc<dyn Series>)
    }

    fn hold_awake(&self) -> Option<String> {
        held(&self.awake).push(true);
        let slow = held(&self.slow).take();
        slow.and_then(|says| says.recv().ok())
    }

    fn release_awake(&self) {
        held(&self.awake).push(false);
    }

    fn login_start(&self, _: bool) -> Option<String> {
        None
    }

    fn login_start_is(&self, on: bool) {
        held(&self.login).push(on);
    }

    fn note(&self, words: &str) {
        held(&self.notes).push(words.to_string());
    }

    fn tells(&self, words: &str) {
        held(&self.told).push(words.to_string());
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }

    fn moment(&self, at: Moment) {
        let then = held(&self.then).take_if(|(moment, _)| *moment == at);
        if let Some((_, then)) = then {
            then();
        }
        if at == Moment::HandLoopEnds {
            self.ends.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn tick_ms(&self) -> i64 {
        let resting = held(&self.resting).take();
        if let Some(then) = resting {
            then();
        }
        let Some(time) = held(&self.night).clone() else { return TICK_MS };
        let pace = held(&self.pace).clone();
        on(&time, pace.map_or(TICK_MS, |pace| pace()));
        5
    }
}

/// `time` moved on by `ms`.
fn on(time: &crew_room::Time, ms: i64) {
    let mut at = held(&time.0);
    *at = at.map(|at| at + ms);
}

/// A series that plays when it is told to.
#[derive(Default)]
struct Plays {
    seeds: Mutex<Vec<i64>>,
    print: Mutex<String>,
    playing: Mutex<Option<Told>>,
    began: Mutex<Vec<Vec<i64>>>,
}

impl Series for Plays {
    fn plan(&self, _: &str) -> Option<Vec<i64>> {
        Some(held(&self.seeds).clone())
    }

    fn print(&self, _: &str) -> Option<String> {
        Some(held(&self.print).clone())
    }

    fn running(&self) -> bool {
        held(&self.playing).is_some()
    }

    fn start(&self, _: &str, seeds: &[i64], told: Told) -> Option<String> {
        held(&self.began).push(seeds.to_vec());
        *held(&self.playing) = Some(told);
        None
    }

    fn stop_declared(&self) {
        let told = held(&self.playing).take();
        if let Some(told) = told {
            told(None);
        }
    }
}

fn proof(p: &Play) -> Check {
    Check { entry: line_print(p), ..plain(r#"{"tool":"engine","at":5}"#) }
}

fn read(files: &AiFiles, deck: &str) -> Playbook {
    use neue_core::ai::playbook::playbook;
    playbook::read(files.read(&playbook::path(deck)).as_deref(), deck).expect("a playbook")
}

fn write(files: &AiFiles, book: &Playbook) {
    use neue_core::ai::playbook::playbook;
    let text = playbook::write(book).expect("written");
    files.write(&playbook::path(&book.deck_id), Some(&text)).expect("kept");
}

struct Bed {
    room: Room,
    brains: Arc<Brains>,
    desk: Arc<Desk>,
    swarms: Swarms,
}

fn made(room: &Room, brains: &Arc<Brains>, desk: &Arc<Desk>) -> Swarms {
    let crews: Crews = (*room.crews).clone();
    let sleep = Sleep::new(crews.clone(), brains.clone(), true);
    Swarms::new(crews, sleep, desk.clone(), room.root.clone(), true)
}

/// Set for an app that ends by itself between a Keep's save and its line in the journal: the folder its files are copied to.
const ENDS: &str = "NEUE_SWARM_ENDS";
const ENDED: i32 = 86;

const MADE: [&str; 3] = ["Made Starter", "Made Extender", "Made Answer"];

fn made_cards() -> Arc<CardIndex> {
    let card = |(id, name): (i32, &str)| Card {
        id: CardId(id),
        name: name.into(),
        type_name: "Effect Monster".into(),
        frame_type: "effect".into(),
        ..Card::default()
    };
    Arc::new(CardIndex::build((900_000_001..).zip(MADE).map(card).collect()))
}

fn bed() -> Bed {
    let room = Room::new();
    held(&room.desk.prefs).heavy_swarm = true;
    held(&room.desk.prefs).enabled = true;
    let brains = Brains::new(&room.root);
    let desk = Arc::new(Desk {
        files: AiFiles::new(room.root.clone()),
        proves: Mutex::default(),
        refuses: Mutex::default(),
        checked: Mutex::default(),
        checking: Mutex::default(),
        engine: Mutex::default(),
        sitting: Mutex::default(),
        lost: Mutex::default(),
        rules: Mutex::new(Some(Rules::default())),
        broken: Mutex::default(),
        web: Mutex::default(),
        counted: Mutex::default(),
        goals: Mutex::default(),
        deck: Mutex::default(),
        cards: Mutex::new(made_cards()),
        print: Mutex::new("as-it-is".into()),
        corrected: Mutex::default(),
        notes: Mutex::default(),
        told: Mutex::default(),
        awake: Mutex::default(),
        slow: Mutex::default(),
        login: Mutex::default(),
        hour: Mutex::default(),
        series: Mutex::default(),
        then: Mutex::default(),
        ends: AtomicUsize::new(0),
        changes: AtomicUsize::new(0),
        night: Mutex::default(),
        resting: Mutex::default(),
        pace: Mutex::default(),
    });
    let swarms = made(&room, &brains, &desk);
    Bed { room, brains, desk, swarms }
}

impl Drop for Bed {
    fn drop(&mut self) {
        self.swarms.close();
    }
}

impl Bed {
    fn files(&self) -> &AiFiles {
        &self.desk.files
    }

    fn prefs(&self, change: impl FnOnce(&mut AiPrefs)) {
        change(&mut held(&self.room.desk.prefs));
    }

    /// `then` is done in the next moment `at`, which is held open until it is.
    fn at(&self, at: Moment, then: impl FnOnce() + Send + 'static) {
        *held(&self.desk.then) = Some((at, Box::new(then)));
    }

    /// The same by another hand: the moment is held open until it is done, or has had long enough and waits for what holds it back.
    fn beside(&self, at: Moment, then: impl FnOnce() + Send + 'static) {
        self.at(at, move || {
            let (done, was) = mpsc::channel();
            thread::spawn(move || {
                then();
                let _ = done.send(());
            });
            let _ = was.recv_timeout(Duration::from_millis(500));
        });
    }

    /// Nothing outside the app is reached, so that one advisor may keep what a unit writes.
    fn inside(&self) {
        self.prefs(|p| p.tiers.outward = tool_tiers::OFF.into());
    }

    /// Closed, and nothing of it at work any more.
    fn closed(&self) {
        self.swarms.close();
        until("over", || self.swarms.is_over() && self.room.crews.all_working().is_empty());
    }

    /// The app opened again on the same folder.
    fn again(&mut self) {
        self.closed();
        self.room.again();
        self.swarms = made(&self.room, &self.brains, &self.desk);
    }

    /// A campaign's files, as a start would leave them, with no loop.
    fn campaign(&self, deck: &str) -> Campaign {
        let own = files::desk_id(self.files()).expect("an id");
        let c = Campaign { name: "Test".into(), made: 1, desk: own, ..Campaign::new(&format!("c-{deck}"), deck) }
            .sanitised();
        self.keep(&c);
        self.log(&c.id, &line(1, 1, kinds::MADE));
        c
    }

    fn keep(&self, c: &Campaign) {
        let text = campaign::write(c).expect("written");
        self.files().write(&swarm_paths::campaign(&c.id), Some(&text)).expect("kept");
    }

    fn log(&self, campaign: &str, e: &CampaignEntry) {
        let line = campaign_log::line(e).expect("a line");
        self.files().append_line(&swarm_paths::log(campaign), &line).expect("added");
    }

    fn line(&self, e: &JournalEntry) {
        let line = keep_journal::line(e).expect("a line");
        self.files().append_line(&swarm_paths::journal(&e.campaign), &line).expect("added");
    }

    fn put(&self, d: &Draft) {
        let text = draft::write(d).expect("written");
        self.files().write(&swarm_paths::draft(&d.campaign, &d.id), Some(&text)).expect("kept");
    }

    fn judge(&self, d: &Draft) -> String {
        self.swarms.judge(&d.campaign, &d.id, &Stop::new()).expect("judged")
    }

    fn state(&self, d: &Draft) -> String {
        self.swarms.draft(&d.campaign, &d.id).expect("a draft").state
    }

    fn reverse(&self, campaign: &str, n: i32, to: JournalOutcome) -> String {
        let by = Said { device: DESK, why: "my word", sampled: false };
        self.swarms.reverse((campaign, n), to, by, None, &Stop::new()).expect("reversed")
    }

    fn outcomes(&self, campaign: &str) -> Vec<JournalOutcome> {
        self.swarms.journal(campaign).iter().map(|e| e.outcome).collect()
    }
}

fn source(of: &str) -> Vec<Source> {
    vec![Source { ref_: of.into(), note: String::new() }]
}

fn principle(id: &str) -> Play {
    let body = "Keep the made-up lantern for their starter, and never for their second monster.";
    Play { body: body.into(), sources: source("Ai's own study"), ..Play::new(id, Kind::Principle, "Hold the lantern") }
}

fn a_line(id: &str) -> Play {
    let step = |action: &str| Step { action: action.into(), ..plain(r#"{"card":"Made Starter","action":""}"#) };
    Play {
        needs: vec!["Made Starter".into()],
        steps: vec![step("Normal Summon Made Starter"), step("Search Made Extender")],
        end_board: "Made Boss".into(),
        sources: source("Ai's own study"),
        ..Play::new(id, Kind::Line, "Made Starter alone")
    }
}

fn who(connection: &str, model: &str) -> Who {
    Who::new(connection, "openai", model)
}

/// A draft that adds `p`, waiting for the advisor.
fn adding(c: &Campaign, p: &Play) -> Draft {
    Draft {
        campaign: c.id.clone(),
        unit: "u1".into(),
        deck: c.deck.clone(),
        kind: p.kind.word().into(),
        writer: who("w", "gpt-made"),
        ops: vec![draft::add(p).expect("an op")],
        state: WAITING.into(),
        ..Draft::new("d1", &format!("playbook:{}", c.deck))
    }
}

/// Its line run, as a unit's check leaves it.
fn checked(d: Draft) -> Draft {
    let p = draft::play(Some(&d.ops[0].after)).expect("a play");
    let run = format!(
        r#"{{"n":1,"kind":"playbook_check","key":"{}","entry":{},"ok":true}}"#,
        p.id,
        json::to_text(&Element::string(line_print(&p)))
    );
    Draft { runs: vec![plain(&run)], ..d }
}

fn by(keeper: &str) -> DecidedBy {
    DecidedBy { keepers: vec![who(keeper, "g")], ..DecidedBy::default() }
}

fn entry(c: &Campaign, n: i32, outcome: JournalOutcome) -> JournalEntry {
    JournalEntry { deck: c.deck.clone(), by: by("a"), ..JournalEntry::new(n, 5, &c.id, "d1", outcome) }
}

fn call(name: &str, input: &str) -> BackendEvent {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("{input}") };
    let call = neue_core::ai::chat::ToolUse {
        id: "k1".into(),
        name: name.into(),
        input,
        extra: None,
        extra_from: String::new(),
    };
    round(vec![Part::ToolUse(call)], used(900, 60, None))
}

/// The id an advisor's brief names its draft by.
fn asked_of(request: &TurnRequest) -> Option<String> {
    let words = request.history.first()?.text();
    Some(words.strip_prefix("# Draft ")?.lines().next()?.to_string())
}

fn verdict(request: &TurnRequest, says: &str, sure: i32) -> Vec<BackendEvent> {
    if !answered(request).is_empty() {
        return vec![answers("Done.")];
    }
    let id = asked_of(request).expect("a draft");
    let input = format!(r#"{{"draft":"{id}","verdict":"{says}","sure":{sure},"reasons":["Made-up words."]}}"#);
    vec![call(keeper_verdict::TOOL, &input)]
}

/// An advisor that says `says` of everything.
fn advisor(bed: &Bed, says: &'static str) {
    bed.room.mind(move |_, request, _| verdict(request, says, 4));
}

/// A unit's writing tool, as the app's host answers it: into the unit's draft and nowhere else.
fn writes(bed: &Bed, p: impl Fn() -> Play + Send + Sync + 'static) {
    let (swarms, place) = (bed.swarms.clone(), bed.desk.clone());
    bed.room.hand(move |call, by| {
        let unit = swarms.unit_of(&by.crew);
        let Some(unit) = unit.filter(|_| call.name == "playbook_write") else {
            return Ok(ToolResult::new(&call.id, &call.name, "Nothing written."));
        };
        let stored = read(&place.files, &unit.deck);
        let mut after = unit.overlay(&stored);
        let p = p();
        after.entries.push(p.clone());
        let proof = Evidence { tool: "calculate".into(), input: "{}".into(), content: "1".into() };
        unit.drafted(&stored, &after, std::slice::from_ref(&p.id), &[proof]).expect("drafted");
        Ok(ToolResult::new(&call.id, &call.name, "Drafted."))
    });
}

/// Every mind of a campaign in one: units write once and report, the advisor keeps, the planner proposes nothing.
fn all_minds(request: &TurnRequest) -> Vec<BackendEvent> {
    let offers = |name: &str| request.tools.iter().any(|t| t.name == name);
    if offers(keeper_verdict::TOOL) {
        verdict(request, "keep", 4)
    } else if offers(plan_admit::TOOL) || !answered(request).is_empty() {
        vec![answers("Nothing more.")]
    } else if offers("reader_guide") {
        vec![call("reader_guide", r#"{"action":"write_chapter"}"#)]
    } else {
        vec![call("playbook_write", "{}")]
    }
}

/// `aUnitQueuedAgainAfterARestartNeverWritesOverItsSettledDraft`: a campaign's unit left queued whose draft was settled ends with
/// no model asked, the draft as it was.
#[test]
fn a_unit_queued_again_after_a_restart_never_writes_over_its_settled_draft() {
    for state in [KEPT, HELD, REFUSED] {
        let bed = bed();
        let c = bed.campaign("deck-restart");
        bed.brains.book(&c.deck, Vec::new());
        let d = Draft { state: state.into(), ..adding(&c, &principle("principle-1")) };
        bed.put(&d);
        bed.log(
            &c.id,
            &CampaignEntry {
                unit: "d1".into(),
                unit_kind: STUDY_LINE.into(),
                part: "plan".into(),
                draft: "d1".into(),
                ..line(2, 1, kinds::UNIT_QUEUED)
            },
        );
        bed.swarms.restore();
        let ended = || bed.swarms.log(&c.id).iter().any(|e| e.kind == kinds::UNIT_ENDED && e.why == SETTLED);
        until("it ended", ended);
        bed.swarms.stop(&c.id).expect("written");
        assert_eq!(bed.swarms.draft(&c.id, "d1"), Some(d), "as it was");
    }
}

/// `undoingAHoldWhoseEntriesStayedTakesThemOutOrSaysItCouldNot`.
#[test]
fn undoing_a_hold_whose_entries_stayed_takes_them_out_or_says_it_could_not() {
    for moved in [false, true] {
        let bed = bed();
        let c = bed.campaign("deck-held");
        let d = Draft { state: HELD.into(), ..adding(&c, &principle("principle-1")) };
        let applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
        write(bed.files(), &applied.book);
        bed.put(&d);
        // A Keep whose undo failed: held, its undo kept, its entry still in the playbook.
        bed.line(&JournalEntry {
            undo: applied.undo.clone(),
            items: applied.items(),
            ..entry(&c, 1, JournalOutcome::Held)
        });
        if moved {
            let mut book = applied.book.clone();
            book.entries[0].body.push_str(" And more.");
            write(bed.files(), &book);
            let said = bed.reverse(&c.id, 1, JournalOutcome::Undone);
            assert!(said.starts_with("Could not undo cleanly: "), "{said}");
            assert_eq!((bed.state(&d).as_str(), read(bed.files(), &c.deck).entries.len()), (HELD, 1));
            assert_eq!(bed.swarms.journal(&c.id)[1].undo, applied.undo, "kept, for the next try");
        } else {
            assert_eq!(bed.reverse(&c.id, 1, JournalOutcome::Undone), "Undone.");
            assert!(read(bed.files(), &c.deck).entries.is_empty(), "its entry is out of the playbook");
            assert_eq!(bed.state(&d), UNDONE);
        }
    }
}

/// `aUnitStartedByHandLogsWhatItSpent`, and a unit started by hand to the end of its Keep: a draft first, the advisor's one
/// tool, and only then the playbook.
#[test]
fn a_unit_by_hand_writes_a_draft_the_advisor_keeps() {
    let bed = bed();
    bed.inside();
    let deck = "deck-hand";
    let stored = bed.brains.book(deck, Vec::new());
    writes(&bed, || principle("principle-40"));
    let offered: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let (seen, files) = (offered.clone(), bed.files().clone());
    bed.room.mind(move |_, request, _| {
        held(&seen).push(request.tools.iter().map(|t| t.name.clone()).collect());
        if request.tools.iter().any(|t| t.name == keeper_verdict::TOOL) {
            let kept = files.read("playbooks/deck-hand.json");
            assert_eq!(kept, Some(stored.clone()), "a draft never enters the playbook before its Keep");
        }
        all_minds(request)
    });
    let said = bed.swarms.run_study_line(deck, "", &Stop::new()).expect("a unit");
    assert_eq!(said, "Kept by the advisor: principle-45mau-40.");
    let hand = Swarms::hand_campaign(deck);
    let book = read(bed.files(), deck);
    assert_eq!(book.entries.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["principle-45mau-40"]);
    let d = bed.swarms.drafts(&hand).remove(0);
    assert_eq!((d.state.as_str(), d.writer.connection.as_str(), d.evidence.len()), (KEPT, "c-made", 1));
    // The intent, then the Keep: its number is the draft's.
    assert_eq!(bed.outcomes(&hand), [JournalOutcome::Waiting, JournalOutcome::Kept]);
    let kept = &bed.swarms.journal(&hand)[1];
    assert_eq!((d.entry, kept.items.clone(), kept.same_model), (2, vec!["p:principle-45mau-40".into()], true));
    // What each cost is in the hand's log: the unit's and the advisor's.
    let spent: Vec<String> =
        bed.swarms.log(&hand).into_iter().filter(|e| e.kind == kinds::SPENT).map(|e| e.why).collect();
    assert_eq!(spent, ["a unit", "the advisor"]);
    let keeper = held(&offered).iter().find(|t| t.iter().any(|n| n == keeper_verdict::TOOL)).cloned();
    assert_eq!(keeper, Some(vec![keeper_verdict::TOOL.to_string()]), "the advisor has one tool");
    // A worker is offered nothing that starts more, and nothing deletes.
    let units = held(&offered)[0].clone();
    assert!(units.iter().any(|n| n == "playbook_write") && !units.iter().any(|n| n == "delete_deck"), "{units:?}");
    assert!(held(&bed.desk.notes).is_empty(), "{:?}", held(&bed.desk.notes));
    assert!(bed.room.crews.board().lock().expect("the board").holders().is_empty(), "nothing is claimed after");

    // The person takes it back, and keeps it again: each a line of its own.
    assert_eq!(bed.reverse(&hand, 2, JournalOutcome::Undone), "Undone.");
    assert!(read(bed.files(), deck).entries.is_empty());
    assert_eq!(bed.reverse(&hand, 2, JournalOutcome::Undone), "Entry 2 is already undone.");
    assert_eq!(bed.reverse(&hand, 2, JournalOutcome::Kept), "Kept.");
    assert_eq!(read(bed.files(), deck).entries.len(), 1);
    assert_eq!(bed.reverse(&hand, 77, JournalOutcome::Kept), "No entry 77.");
}

/// `taintIsOnTheDraftAsTheCrewRecordsIt`; and what a unit read outside asks two advisors of different makers.
#[test]
fn taint_is_on_the_draft_as_the_crew_records_it_and_asks_two_advisors() {
    let bed = bed();
    let deck = "deck-taint";
    bed.brains.book(deck, Vec::new());
    let web = "web_fetch https://example.org/a".to_string();
    let (crews, own, read_there) = (bed.room.crews.clone(), bed.swarms.clone(), web.clone());
    let there: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let seen = there.clone();
    let home = bed.desk.clone();
    bed.room.hand(move |call, by| {
        let unit = own.unit_of(&by.crew).expect("a unit");
        crews.reviews().outside().taint(&by.crew, &by.task, std::slice::from_ref(&read_there)).expect("written");
        let on_disk = own.draft(&unit.campaign, &unit.unit).expect("on disk");
        held(&seen).push(on_disk.outside);
        let (stored, p) = (read(&home.files, &unit.deck), principle("principle-40"));
        let mut after = unit.overlay(&stored);
        after.entries.push(p.clone());
        unit.drafted(&stored, &after, &[p.id], &[]).expect("drafted");
        Ok(ToolResult::new(&call.id, &call.name, "Drafted."))
    });
    bed.room.mind(|_, request, _| all_minds(request));
    let gpt = AiConnection { provider: "openai".into(), model: "gpt-made".into(), ..connection("c-gpt") };
    bed.prefs(|p| p.connections.push(gpt));
    held(&bed.room.desk.made).clear();
    let said = bed.swarms.run_study_line(deck, "", &Stop::new()).expect("a unit");
    assert!(held(&there)[0].contains(&web), "on disk at once, before the unit ends");
    assert_eq!(said, "Kept by the advisor: principle-45mau-40.");
    let kept = bed.swarms.journal(&Swarms::hand_campaign(deck)).pop().expect("a line");
    let keepers: Vec<&str> = kept.by.keepers.iter().map(|k| k.connection.as_str()).collect();
    assert_eq!(keepers, ["c-gpt", "c-made"]);
    assert!(kept.outside.contains(&web));
}

/// A unit by hand writes too: none is begun, and no model paid, before the app has read its cards (LATER 70).
#[test]
fn a_unit_by_hand_waits_for_the_cards() {
    let bed = bed();
    let deck = "deck-cards";
    bed.brains.book(deck, Vec::new());
    bed.room.mind(|_, request, _| all_minds(request));
    held(&bed.room.desk.made).clear();
    let cards = std::mem::take(&mut *held(&bed.desk.cards));
    let said = bed.swarms.run_study_line(deck, "", &Stop::new());
    assert_eq!(said, Ok("The app has not read its cards yet: a unit starts once it has.".to_string()));
    assert!(held(&bed.room.desk.made).is_empty());
    *held(&bed.desk.cards) = cards;
    bed.swarms.run_study_line(deck, "", &Stop::new()).expect("a unit");
    assert!(!held(&bed.room.desk.made).is_empty());
}

/// Two advisors that split hold it for the person, and one that fails is no advisor's Keep.
#[test]
fn an_outside_draft_needs_both_its_advisors() {
    for (how, says) in [("split", "the two advisors split"), ("fails", "one of its two advisors failed")] {
        let bed = bed();
        let c = bed.campaign("deck-two");
        bed.brains.book(&c.deck, Vec::new());
        let gpt = AiConnection { provider: "openai".into(), model: "gpt-made".into(), ..connection("c-gpt") };
        bed.prefs(|p| p.connections.push(gpt));
        bed.room.mind(move |on, request, _| match (on.id.as_str(), how) {
            ("c-gpt", "fails") => vec![BackendEvent::Failed { message: "no".into(), auth: false, retryable: false }],
            ("c-gpt", _) => verdict(request, "undo", 4),
            _ => verdict(request, "keep", 5),
        });
        let d =
            Draft { outside: vec!["web_fetch https://example.org".into()], ..adding(&c, &principle("principle-1")) };
        bed.put(&d);
        let said = bed.judge(&d);
        assert!(said.starts_with("Held for you: "), "{said}");
        let line = bed.swarms.journal(&c.id).remove(0);
        assert!(line.reasons.iter().any(|r| r.starts_with(says)), "{:?}", line.reasons);
        assert_eq!((bed.state(&d).as_str(), line.by.keepers.len()), (HELD, 2));
        assert!(read(bed.files(), &c.deck).entries.is_empty());
    }
}

/// With advisors of one maker alone, what read from outside waits for the person, why it does told first; one of them undoes it, and
/// what read nothing outside is kept as ever.
#[test]
fn one_makers_advisor_never_keeps_what_was_read_outside() {
    for (outside, says, state) in [(true, "keep", HELD), (true, "undo", UNDONE), (false, "keep", KEPT)] {
        let bed = bed();
        let c = bed.campaign("deck-alone");
        bed.brains.book(&c.deck, Vec::new());
        bed.room.mind(move |_, request, _| verdict(request, says, 5));
        let read_there = if outside { vec!["the provider's own web search".to_string()] } else { Vec::new() };
        let d = Draft { outside: read_there, ..adding(&c, &principle("principle-1")) };
        bed.put(&d);
        let said = bed.judge(&d);
        assert_eq!(bed.state(&d), state, "{said}");
        assert_eq!(read(bed.files(), &c.deck).entries.len(), usize::from(state == KEPT));
        if state == HELD {
            assert!(said.starts_with("Held for you: It read from outside the app"), "{said}");
            let reasons = bed.swarms.journal(&c.id).remove(0).reasons;
            assert_eq!(reasons, [keeper_verdict::ONE_MAKER, "Made-up words."]);
        }
    }
}

/// What an advisor says, each way it may: read by code, and anything but one well-formed call a Hold.
#[test]
fn only_one_well_formed_verdict_keeps_a_draft() {
    let cases: [(&str, i32, &str, &str); 4] = [
        ("keep", 4, "Kept by the advisor: principle-45mau-40.", KEPT),
        ("keep", 2, "Held for you: a keep at sureness 2 is read as a hold.", HELD),
        ("undo", 4, "Undone by the advisor.", UNDONE),
        ("hold", 4, "Held for you: the advisor held it.", HELD),
    ];
    for (says, sure, said, state) in cases {
        let bed = bed();
        let c = bed.campaign("deck-says");
        bed.brains.book(&c.deck, Vec::new());
        bed.room.mind(move |_, request, _| verdict(request, says, sure));
        let d = adding(&c, &principle("principle-1"));
        bed.put(&d);
        assert_eq!((bed.judge(&d), bed.state(&d)), (said.to_string(), state.to_string()));
        assert_eq!(read(bed.files(), &c.deck).entries.len(), usize::from(state == KEPT));
        // Settled, it is not judged again.
        if state != HELD {
            assert_eq!(bed.judge(&d), format!("Draft d1 is already {state}."));
        }
        if state == HELD {
            let book = bed.files().read(&guide_book::path(&c.deck)).expect("a book");
            assert!(book.contains(progress_chapter::ID), "a hold is said in the progress chapter at once");
        }
    }
    // Twice, and none at all.
    for twice in [true, false] {
        let bed = bed();
        let c = bed.campaign("deck-says");
        bed.brains.book(&c.deck, Vec::new());
        bed.room.mind(move |_, request, _| {
            if !twice || !answered(request).is_empty() {
                return vec![answers("Keep it, I say.")];
            }
            let one = verdict(request, "keep", 5).remove(0);
            let BackendEvent::Finished { turn: Some(mut turn), stop, usage, text, served } = one else { panic!() };
            turn.parts.push(turn.parts[0].clone());
            vec![BackendEvent::Finished { turn: Some(turn), stop, usage, text, served }]
        });
        let d = adding(&c, &principle("principle-1"));
        bed.put(&d);
        assert!(bed.judge(&d).starts_with("Held for you: the advisor's answer could not be read"));
    }
}

/// B1394: five entries that passed were thrown away with the sixth; and the app closing half way does not do it twice.
#[test]
fn one_entry_that_fails_is_refused_alone() {
    let bed = bed();
    let c = bed.campaign("deck-apart");
    bed.brains.book(&c.deck, Vec::new());
    // No advisor yet: what is left waits for one.
    bed.room
        .mind(|_, _, _| vec![BackendEvent::Failed { message: "HTTP 503: no".into(), auth: false, retryable: false }]);
    let entry_of = |n: usize| Play { title: format!("Hold {n}"), ..principle(&format!("principle-{n}")) };
    let good: Vec<Play> = (1..=5).map(entry_of).collect();
    let bad = Play { body: String::new(), ..entry_of(6) };
    let ops = |plays: &[Play]| plays.iter().flat_map(|p| adding(&c, p).ops).collect::<Vec<_>>();
    let whole = Draft { ops: ops(&[good.as_slice(), std::slice::from_ref(&bad)].concat()), ..adding(&c, &good[0]) };
    let refused = format!("{}-refused", whole.id);
    // The second time as the app closing before the rest was saved leaves it.
    for _ in 0..2 {
        bed.put(&whole);
        bed.judge(&whole);
        let rest = bed.swarms.draft(&c.id, &whole.id).expect("the rest");
        assert_eq!((rest.ops, rest.state.as_str()), (ops(&good), AWAITING_KEEPER));
        let apart = bed.swarms.draft(&c.id, &refused).expect("the refused part");
        assert_eq!((apart.ops, apart.state.as_str()), (ops(std::slice::from_ref(&bad)), REFUSED));
        let said: Vec<JournalEntry> = bed.swarms.journal(&c.id).into_iter().filter(|e| e.draft == refused).collect();
        assert_eq!(said.iter().map(|e| (e.outcome, e.n)).collect::<Vec<_>>(), [(JournalOutcome::Refused, apart.entry)]);
    }
    assert!(bed.swarms.draft(&c.id, &format!("{refused}-2")).is_none());
    // And kept, the five are in the playbook, the sixth is not.
    advisor(&bed, "keep");
    bed.judge(&whole);
    assert_eq!(read(bed.files(), &c.deck).entries.len(), 5);
}

/// B1392: every draft was "a study-line unit" to its advisor.
#[test]
fn the_advisor_is_told_what_the_draft_is() {
    let bed = bed();
    let c = bed.campaign("deck-told");
    bed.brains.book(&c.deck, Vec::new());
    let heard = Arc::new(Mutex::new(String::new()));
    let ear = Arc::clone(&heard);
    bed.room.mind(move |_, request, _| {
        if let Some(turn) = request.history.first() {
            *held(&ear) = turn.text();
        }
        verdict(request, "undo", 4)
    });
    let matchup = Play { against: "Marsh".into(), ..Play { kind: Kind::Matchup, ..principle("matchup-1") } };
    let d = Draft { unit_kind: "matchup-study".into(), against: "deck-marsh".into(), ..adding(&c, &matchup) };
    bed.put(&d);
    bed.judge(&d);
    let heard = held(&heard).clone();
    assert!(heard.contains("Study the matchup against Made deck-marsh:"), "{heard}");
    assert!(heard.contains("What it holds: 1 matchup\n") && !heard.contains("study-line"), "{heard}");
}

/// A gate's refusal is final: no advisor is asked, and the person's word does not lift it.
#[test]
fn the_gates_come_first_and_the_persons_word_lifts_none() {
    let bed = bed();
    let c = bed.campaign("deck-gates");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let mut other = adding(&c, &principle("principle-1"));
    other.resource = "playbook:another".into();
    other.id = "d-scope".into();
    let held_out = Play { sources: source("https://example.org/held-out-replay"), ..principle("principle-1") };
    let cases = [
        (other, "Refused by G8 Scope"),
        (Draft { id: "d-held".into(), ..adding(&c, &held_out) }, "Refused by G3 Held-out"),
        (Draft { id: "d-line".into(), ..adding(&c, &a_line("line-1")) }, "Refused by G10 Checked"),
        (
            Draft { id: "d-exam".into(), ..adding(&c, &Play { sources: source("exam:3"), ..principle("p-1") }) },
            "Refused by G3",
        ),
    ];
    for (n, (d, said)) in (1..).zip(&cases) {
        bed.put(d);
        let came = bed.judge(d);
        assert!(came.starts_with(said), "{came}");
        assert_eq!(bed.state(d), REFUSED);
        let again = bed.reverse(&c.id, n, JournalOutcome::Kept);
        assert!(again.starts_with("Not kept: ") && again.ends_with("your word does not lift a gate."), "{again}");
    }
    assert!(held(&bed.room.desk.made).is_empty(), "no advisor was asked");
    assert!(read(bed.files(), &c.deck).entries.is_empty());
}

/// A matchup's plan is held to the deck it is for, and an opponent to something that was read, before any advisor is asked
/// (B1391, B1393).
#[test]
fn a_matchup_is_held_to_its_deck_and_to_what_was_read() {
    let bed = bed();
    let c = bed.campaign("deck-sides");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let matchup = |id: &str, body: &str, from: &str| {
        let words = "They open on the lantern and end on two answers; hold the net for the second.";
        let body = format!("{words}{body}");
        let p = Play {
            body,
            against: "The made-up foe".into(),
            sources: source(from),
            ..Play::new("matchup-1", Kind::Matchup, "Against the made-up foe")
        };
        Draft { id: id.into(), ..adding(&c, &p) }
    };
    let plan = "\nGoing first, out: 1 Made Starter\nGoing first, in: 1 Made Answer";
    for (d, said) in [
        (matchup("d-siding", plan, "https://example.org/a-list"), "Refused by G12 Siding"),
        (matchup("d-general", "", "general knowledge, 2026-12-28"), "Refused by G13 Grounded"),
    ] {
        bed.put(&d);
        let came = bed.judge(&d);
        assert!(came.starts_with(said), "{came}");
        assert_eq!(bed.state(&d), REFUSED);
    }
    assert!(held(&bed.room.desk.made).is_empty(), "no advisor was asked");
    assert!(read(bed.files(), &c.deck).entries.is_empty());
    let read_of = matchup("d-read", "", "https://example.org/a-list");
    bed.put(&read_of);
    let came = bed.judge(&read_of);
    assert!(came.starts_with("Kept by the advisor: matchup-"), "{came}");
}

/// A draft that waited for its advisor over a restart met the gates before the cards were read, and a right plan was refused for
/// good. It waits, and is judged by itself once they are there.
#[test]
fn a_draft_is_judged_once_the_cards_are_read() {
    let bed = bed();
    let c = bed.campaign("deck-early");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let of = |n: i32, count: usize| vec![CardId(900_000_000 + n); count];
    *held(&bed.desk.deck) = Some(Deck { main: [of(1, 3), of(2, 37)].concat(), extra: Vec::new(), side: of(3, 3) });
    let read_them = std::mem::take(&mut *held(&bed.desk.cards));
    let p = Play {
        body: "They open slow; hold the answer for the second.\nGoing first, out: 3 Made Starter\nGoing first, in: 3 Made Answer"
            .into(),
        against: "The made-up foe".into(),
        sources: source("their deck in the web"),
        ..Play::new("matchup-1", Kind::Matchup, "Against the made-up foe")
    };
    let d = adding(&c, &p);
    bed.put(&d);
    assert_eq!(bed.judge(&d), "The app is still reading its cards: the draft waits.");
    assert_eq!((bed.state(&d).as_str(), bed.outcomes(&c.id)), (WAITING, vec![JournalOutcome::Waiting]));
    // The person's own Keep of one held is no gate's refusal either.
    let mine = Draft { id: "d-held".into(), state: HELD.into(), ..d.clone() };
    bed.put(&mine);
    bed.line(&JournalEntry { draft: mine.id.clone(), ..entry(&c, 9, JournalOutcome::Held) });
    let said = bed.reverse(&c.id, 9, JournalOutcome::Kept);
    assert!(said.starts_with("Not kept: ") && said.ends_with("Try again in a moment."), "{said}");
    // A Keep that landed as the app ended is checked by the cards: it is neither taken out nor refused meanwhile.
    let line = Draft { id: "d-line".into(), ..checked(adding(&c, &a_line("line-1"))) };
    let applied = keep_apply::apply(&Playbook::new(&c.deck), &line, 5).expect("applied");
    write(bed.files(), &applied.book);
    let intent = JournalEntry {
        draft: line.id.clone(),
        reasons: vec![KEEPING.into()],
        undo: applied.undo.clone(),
        items: applied.items(),
        ..entry(&c, 10, JournalOutcome::Waiting)
    };
    bed.line(&intent);
    bed.put(&line);
    assert_eq!(bed.judge(&line), "The app is still reading its cards: the draft waits.");
    assert!(bed.swarms.draft(&c.id, "d-line").expect("it").decided.is_some());

    // As the app finds one again: it waited for its advisor since long ago.
    let hand = Swarms::hand_campaign(&c.deck);
    let old = Draft {
        id: "d-hand".into(),
        campaign: hand,
        state: AWAITING_KEEPER.into(),
        wait_for: "read".into(),
        waited_at: -DAY_MS,
        ..d.clone()
    };
    bed.put(&old);
    bed.swarms.judge_hand_waiting();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(bed.state(&old), AWAITING_KEEPER);
    assert!(held(&bed.room.desk.made).is_empty(), "no advisor was asked");
    *held(&bed.desk.cards) = read_them;
    until("it is kept by itself", || bed.state(&old) == KEPT);
    let said = bed.judge(&line);
    assert!(said.starts_with("Kept by the advisor: line-"), "{said}");
}

/// The person's rule that the words "lantern loop" are never written.
fn never_the_loop(bed: &Bed) {
    *held(&bed.desk.rules) = Some(the_loop(&bed.desk));
}

fn the_loop(desk: &Desk) -> Rules {
    let says = Says { form: rule::WORDS.into(), words: "lantern loop".into(), ..Says::default() };
    let claim = claim::of_words(vec!["The lantern loop.".into()], Vec::new());
    let wrong = Mistake { claim, when: 1, ..Mistake::default() };
    let (mut rules, none) = (Rules::default(), standing::Held::default());
    standing::make(&mut rules, says, rule::PERSON, wrong, &none, &desk.cards()).expect("a rule");
    rules
}

/// A rule the person made of a mistake (IMPROVEMENTS 132): the one entry that makes it again is refused before any advisor sees it and is
/// kept with the rule, and the rest of the draft goes on.
#[test]
fn an_entry_the_decks_rules_refuse_is_refused_alone() {
    let bed = bed();
    let c = bed.campaign("deck-ruled");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let rule = never_the_loop;
    rule(&bed);
    let looped = Play { title: "Hold the lantern loop".into(), ..principle("principle-2") };
    let both = Draft {
        ops: [adding(&c, &principle("principle-1")).ops, adding(&c, &looped).ops].concat(),
        ..adding(&c, &looped)
    };
    bed.put(&both);
    let said = bed.judge(&both);
    assert!(said.starts_with("Kept by the advisor"), "{said}");
    let refused = format!("{}-refused", both.id);
    assert_eq!(*held(&bed.desk.broken), [format!("playbook:principle-2 of draft:{}/{refused}", c.id)]);
    let gone = bed.swarms.draft(&c.id, &refused).expect("the entry apart");
    assert_eq!(gone.state, REFUSED);
    let said = bed.swarms.journal(&c.id).into_iter().find(|e| e.outcome == JournalOutcome::Refused).expect("a line");
    assert!(said.reasons[0].contains("G14 Rule: principle-2: a rule of this deck refuses it: Never write"), "{said:?}");
    assert_eq!(bed.brains.read(&c.deck).entries.len(), 1);

    // Rules that do not read let nothing by: the draft waits, and nobody is asked.
    *held(&bed.desk.rules) = None;
    let later =
        Draft { id: "d-later".into(), ..adding(&c, &Play { title: "Count".into(), ..principle("principle-3") }) };
    bed.put(&later);
    bed.judge(&later);
    assert_eq!(bed.state(&later), WAITING);

    // Held for the person, whose Keep is a newer word than their rule; by the operator's hand it is not.
    for (n, device, kept) in [(20, OPERATOR, false), (21, DESK, true)] {
        rule(&bed);
        let one = Play { title: format!("The lantern loop {n}"), ..principle("principle-9") };
        let d = Draft { id: format!("d-{n}"), state: HELD.into(), ..adding(&c, &one) };
        bed.put(&d);
        bed.line(&JournalEntry { draft: d.id.clone(), ..entry(&c, n, JournalOutcome::Held) });
        let by = Said { device, why: "my word", sampled: false };
        let said = bed.swarms.reverse((&c.id, n), JournalOutcome::Kept, by, None, &Stop::new()).expect("reversed");
        assert_eq!(said.starts_with("Kept"), kept, "{device}: {said}");
        let stopped = held(&bed.desk.rules).as_ref().is_some_and(|r| r.rules[0].1.stopped.is_some());
        assert_eq!(stopped, kept, "{device}");
    }
}

/// A rule that asks for a ruling, made once a unit had written: its draft is let by only where the unit looked one up on that card.
#[test]
fn a_draft_with_no_ruling_looked_up_is_held_to_the_rule_that_asks_for_one() {
    let bed = bed();
    let c = bed.campaign("deck-asked");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let says = Says { form: rule::PROOF.into(), cards: vec!["Made Starter".into()], ..Says::default() };
    let claim = claim::of_words(vec!["Made Starter chains to it.".into()], Vec::new());
    let mut rules = Rules::default();
    let wrong = Mistake { claim, when: 1, ..Mistake::default() };
    standing::make(&mut rules, says, rule::PERSON, wrong, &standing::Held::default(), &bed.desk.cards()).expect("made");
    *held(&bed.desk.rules) = Some(rules);
    let about = Play { cards: vec!["Made Starter".into()], ..principle("principle-1") };
    let source = |tool: &str| DraftSource {
        tool: tool.into(),
        input: "{\"card\":\"Made Starter\"}".into(),
        content: format!("{}\u{201c}Made Starter\u{201d}, each with its section:\nSo.", claim::YUGIPEDIA),
    };
    for (n, (tool, kept)) in [("card_info", false), (claim::RULINGS, true)].into_iter().enumerate() {
        let one = Play { id: format!("principle-{}", n + 1), title: format!("Hold it {n}"), ..about.clone() };
        let d = Draft { id: format!("d-asked-{n}"), evidence: vec![source(tool)], ..adding(&c, &one) };
        bed.put(&d);
        let said = bed.judge(&d);
        assert_eq!(said.starts_with("Kept"), kept, "{tool}: {said}");
    }
}

/// A campaign taken up before the cards are read does nothing by them: no cycle, no rating, and no check begun again at every
/// step on a computer that never gets them. It goes on by itself once they are there.
#[test]
fn a_campaign_waits_for_the_cards() {
    let bed = studies("deck-dawn", another);
    let read_them = std::mem::take(&mut *held(&bed.desk.cards));
    bed.brains.book("deck-dawn", vec![Play { check: None, ..a_line("line-1") }]);
    *held(&bed.desk.refuses) = Some("The app is still reading its cards".into());
    let steps = Arc::new(AtomicUsize::new(0));
    let seen = steps.clone();
    bed.paced(move || {
        seen.fetch_add(1, Ordering::SeqCst);
        TICK_MS
    });
    let c = bed.swarms.start(("deck-dawn", "", "Lanterns"), None, None).expect("started");
    comes("it looked often", || steps.load(Ordering::SeqCst) >= 20);
    let kinds: Vec<String> = bed.swarms.log(&c.id).into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [kinds::MADE], "after 20 steps");
    // Where they do not come the person is told, once and no more (LATER 70).
    let waits = || held(&bed.desk.told).iter().filter(|t| t.contains("the app has no cards yet")).count();
    comes("it is told", || waits() == 1);
    let by_now = steps.load(Ordering::SeqCst);
    comes("it looked often again", || steps.load(Ordering::SeqCst) >= by_now + 40);
    assert_eq!(waits(), 1);
    assert_eq!(told(&bed, &c), *held(&bed.desk.told), "and Claude at the desk with them (B1691)");
    *held(&bed.desk.refuses) = None;
    *held(&bed.desk.cards) = read_them;
    comes("it goes on", || bed.said(&c, kinds::UNIT_ENDED) > 0);
}

/// A decision's Keep is held to the same: measured again as it is stored, its record kept beside the playbook, and out again where the
/// person's own replays speak against it.
#[test]
fn a_decisions_keep_is_measured_or_taken_back() {
    let bed = bed();
    let c = bed.campaign("deck-choice");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let choice = Play {
        situation: "They open on two answers.".into(),
        choice: "s h2 m3".into(),
        why: "It stops the second.".into(),
        cards: vec!["Made Answer".into()],
        ..Play { kind: Kind::Decision, ..principle("decision-1") }
    };
    let unmeasured = adding(&c, &choice);
    bed.put(&unmeasured);
    assert!(bed.judge(&unmeasured).contains("no run behind it"), "no advisor sees one that was not measured");

    let d = checked(Draft { id: "d2".into(), ..unmeasured.clone() });
    bed.put(&d);
    *held(&bed.desk.proves) = Some(Vec::new());
    let said = bed.judge(&d);
    assert!(said.starts_with("Refused: the check at Keep did not prove decision-"), "{said}");
    assert!(read(bed.files(), &c.deck).entries.is_empty(), "taken back out");

    let d = Draft { id: "d3".into(), ..d };
    bed.put(&d);
    *held(&bed.desk.proves) = None;
    let said = bed.judge(&d);
    assert!(said.starts_with("Kept by the advisor: decision-"), "{said}");
    let kept = read(bed.files(), &c.deck).entries;
    let records = bed.files().read(&brain_checks::path(&c.deck)).expect("its record");
    assert!(kept.len() == 1 && records.contains(&format!("p:{}", kept[0].id)));
}

/// A line's Keep is proved on the stored entry: not proved it is out again and refused; not run, it waits with its decision, and
/// lands without another word of the advisor's.
#[test]
fn a_lines_keep_is_proved_or_taken_back() {
    let bed = bed();
    let c = bed.campaign("deck-line");
    let stored = bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let d = checked(adding(&c, &a_line("line-1")));
    let text = || bed.files().read("playbooks/deck-line.json");

    bed.put(&d);
    *held(&bed.desk.proves) = Some(Vec::new());
    assert_eq!(bed.judge(&d), "Refused: the check at Keep did not prove line-glfy6-40.");
    assert!(read(bed.files(), &c.deck).entries.is_empty(), "taken back out");
    let last = bed.swarms.journal(&c.id).pop().expect("a line");
    assert_eq!((last.outcome, last.by.gate.as_str()), (JournalOutcome::Refused, "G10 Checked"));
    let _ = (stored, text());

    // The engine is another's: nothing is applied, and the advisor's decision is kept.
    let next = Draft { id: "d2".into(), ..d.clone() };
    bed.put(&next);
    *held(&bed.desk.proves) = None;
    *held(&bed.desk.engine) = true;
    assert!(bed.judge(&next).starts_with("The engine is busy, so the check at Keep cannot run"));
    let waiting = bed.swarms.draft(&c.id, "d2").expect("it");
    assert_eq!(
        (waiting.state.as_str(), waiting.wait_for.as_str(), waiting.decided.is_some()),
        (WAITING, "engine", true)
    );
    assert!(read(bed.files(), &c.deck).entries.is_empty());
    *held(&bed.desk.engine) = false;
    *held(&bed.desk.refuses) = Some("The Mapper is busy.".into());
    assert!(bed.judge(&next).starts_with("The check at Keep could not run (The Mapper is busy.)"));
    assert!(read(bed.files(), &c.deck).entries.is_empty(), "taken back while it waits");
    *held(&bed.desk.refuses) = None;
    let asked = held(&bed.room.desk.made).len();
    let said = bed.judge(&next);
    assert!(said.starts_with("Kept by the advisor: line-"), "{said}");
    assert_eq!(held(&bed.room.desk.made).len(), asked, "the advisor is never asked twice");
    assert!(read(bed.files(), &c.deck).entries[0].checked());
}

/// The person changes a kept line while it is checked: the check says nothing of what it is now, and their words are neither
/// taken out with the Keep nor written down as the advisor's (B1366).
#[test]
fn an_edit_made_while_a_keep_is_checked_is_never_taken_back_with_it() {
    let bed = bed();
    let c = bed.campaign("deck-edited");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let mine = "My own words, written while it was checked.";
    let edits = |bed: &Bed| {
        let (files, deck) = (bed.files().clone(), c.deck.clone());
        *held(&bed.desk.checking) = Some(Box::new(move || {
            let mut book = read(&files, &deck);
            book.entries[0].body = mine.into();
            write(&files, &book);
        }));
    };
    let d = checked(adding(&c, &a_line("line-1")));
    bed.put(&d);
    *held(&bed.desk.proves) = Some(Vec::new());
    edits(&bed);
    assert_eq!(bed.judge(&d), "Held: the check failed and the Keep could not be taken back.");
    let stands = || read(bed.files(), &c.deck).entries.first().map(|p| p.body.clone());
    assert_eq!(stands().as_deref(), Some(mine));
    assert_eq!(bed.state(&d), HELD);

    // Proved all the same, as another device's check may be: the Keep's own words are what an undo takes out, not these.
    let next = Draft { id: "d2".into(), ..d.clone() };
    bed.brains.book(&c.deck, Vec::new());
    bed.put(&next);
    *held(&bed.desk.proves) = None;
    edits(&bed);
    assert!(bed.judge(&next).starts_with("Kept by the advisor: "));
    let n = bed.swarms.journal(&c.id).last().expect("a line").n;
    let said = bed.reverse(&c.id, n, JournalOutcome::Undone);
    assert!(said.starts_with("Could not undo cleanly: "), "{said}");
    assert_eq!(stands().as_deref(), Some(mine));
}

/// The deck is deleted while the advisor is asked: no playbook is made again for it (B1369).
#[test]
fn a_keep_never_lands_for_a_deck_deleted_meanwhile() {
    let bed = bed();
    let c = bed.campaign("deck-went");
    let swarms = bed.swarms.clone();
    bed.room.mind(move |_, request, _| {
        swarms.deck_gone("deck-went");
        verdict(request, "keep", 4)
    });
    let d = adding(&c, &principle("principle-1"));
    bed.put(&d);
    assert_eq!(bed.judge(&d), "The deck was deleted: nothing is kept for it.");
    assert_eq!(bed.state(&d), UNDONE);
    assert_eq!(bed.files().read("playbooks/deck-went.json"), None);
}

/// Another hand writes the playbook between Heavy Swarm's reading of it and its save: what that hand wrote stays, whether a
/// Keep lands, is taken back or is undone (B1367).
#[test]
fn what_another_hand_writes_as_a_keep_is_saved_stays() {
    let bed = bed();
    let c = bed.campaign("deck-two-hands");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let teaches = |id: &'static str| -> Then {
        let (files, deck) = (bed.files().clone(), c.deck.clone());
        Box::new(move || {
            let mut book = read(&files, &deck);
            book.entries.push(principle(id));
            write(&files, &book);
        })
    };
    let ids = || read(bed.files(), &c.deck).entries.iter().map(|p| p.id.clone()).collect::<Vec<_>>();

    let d = checked(adding(&c, &a_line("line-1")));
    bed.put(&d);
    held(&bed.brains.meanwhile).push(teaches("mine-1"));
    let said = bed.judge(&d);
    assert!(said.starts_with("The playbook was written by another hand at Keep"), "{said}");
    assert_eq!(ids(), ["mine-1"]);
    // It lands with the decision it had, and nobody is asked again.
    let asked = held(&bed.room.desk.made).len();
    assert!(bed.judge(&d).starts_with("Kept by the advisor: "));
    assert_eq!(held(&bed.room.desk.made).len(), asked);
    assert_eq!(ids().len(), 2);

    held(&bed.brains.meanwhile).push(teaches("mine-2"));
    let n = bed.swarms.journal(&c.id).last().expect("a line").n;
    assert_eq!(bed.reverse(&c.id, n, JournalOutcome::Undone), "Undone.");
    assert_eq!(ids(), ["mine-1", "mine-2"]);

    let next = Draft { id: "d2".into(), ..d.clone() };
    bed.put(&next);
    *held(&bed.desk.proves) = Some(Vec::new());
    // The Keep's own save first, then the one that takes it back.
    *held(&bed.brains.meanwhile) = vec![teaches("mine-3"), Box::new(|| {})];
    assert!(bed.judge(&next).starts_with("Refused: the check at Keep did not prove"));
    assert_eq!(ids(), ["mine-1", "mine-2", "mine-3"]);
}

/// `aRecoveredKeepLandsOnlyUnderTheClaimAndOnce`.
#[test]
fn a_recovered_keep_lands_only_under_the_claim_and_once() {
    let bed = bed();
    let c = bed.campaign("deck-rec");
    let d = adding(&c, &principle("principle-1"));
    let applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
    // The app stopped after the save, before the journal's Keep: the intent and the entries are there.
    write(bed.files(), &applied.book);
    bed.put(&Draft { decided: Some(entry(&c, 0, JournalOutcome::Kept)), ..d.clone() });
    bed.line(&JournalEntry {
        reasons: vec![KEEPING.into(), "Made-up words.".into()],
        undo: applied.undo.clone(),
        items: applied.items(),
        ..entry(&c, 1, JournalOutcome::Waiting)
    });
    let crews = &bed.room.crews;
    crews.job_began("another-job");
    let claim = [Claim { resource: format!("playbook:{}", c.deck), write: true }];
    assert_eq!(crews.board().lock().expect("the board").look("another-job", &claim, &[]), Ok(()));
    assert!(bed.judge(&d).starts_with("The playbook is being written by another job"));
    assert_eq!(bed.state(&d), WAITING, "the claim is another's: it waits");
    assert!(!bed.outcomes(&c.id).contains(&JournalOutcome::Kept));
    crews.release("another-job");
    crews.job_ended("another-job");
    assert!(bed.judge(&d).starts_with("Kept by the advisor: "));
    assert_eq!(bed.state(&d), KEPT);
    assert_eq!(read(bed.files(), &c.deck).entries.len(), 1, "never applied twice");
    let kept = bed.swarms.journal(&c.id).pop().expect("a line");
    assert_eq!((kept.reasons, kept.items), (vec!["Made-up words.".to_string()], applied.items()));
    assert!(held(&bed.room.desk.made).is_empty(), "no advisor was asked again");
}

fn folder_of(bed: &Bed) -> std::path::PathBuf {
    bed.room.root.file_path("ai").expect("a path").parent().expect("its folder").to_path_buf()
}

/// The app of the next test: an advisor keeps a line, and the app ends as it is proved.
#[test]
#[ignore = "begun by the test that opens it again"]
fn an_app_that_ends_in_a_keep() {
    let Some(at) = std::env::var_os(ENDS) else { return };
    let bed = bed();
    std::fs::write(at, folder_of(&bed).display().to_string()).expect("said");
    let c = bed.campaign("deck-ends");
    bed.keep(&c);
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let d = checked(adding(&c, &a_line("line-1")));
    bed.put(&d);
    panic!("it went on: {}", bed.judge(&d));
}

/// B481 as it is met: the app ends in the very moment between the two, is opened again, and its campaign is stopped before it has
/// looked at that draft. What stands in the playbook and what the journal says was kept are one.
#[test]
fn an_app_ended_in_a_keep_and_a_campaign_stopped_at_once_agree() {
    let said = tempfile::NamedTempFile::new().expect("a file");
    let ended = std::process::Command::new(std::env::current_exe().expect("this program"))
        .args(["an_app_that_ends_in_a_keep", "--exact", "--ignored", "--test-threads=1"])
        .env(ENDS, said.path())
        .output()
        .expect("begun");
    assert_eq!(ended.status.code(), Some(ENDED), "{}", String::from_utf8_lossy(&ended.stdout));
    let was = std::path::PathBuf::from(std::fs::read_to_string(said.path()).expect("its folder"));
    let mut bed = bed();
    advisor(&bed, "keep");
    copied(&was, &folder_of(&bed));
    std::fs::remove_dir_all(&was).expect("gone");
    let (c, book) = ("c-deck-ends", read(bed.files(), "deck-ends"));
    assert_eq!((book.entries.len(), bed.outcomes(c)), (1, vec![JournalOutcome::Waiting]), "as it was left");

    bed.again();
    bed.swarms.stop(c).expect("written");
    bed.swarms.restore();
    until("it is written down", || bed.outcomes(c).contains(&JournalOutcome::Kept));
    let kept = bed.swarms.journal(c).pop().expect("a line");
    assert_eq!((kept.outcome, kept.items.len()), (JournalOutcome::Kept, 1));
    assert_eq!(read(bed.files(), "deck-ends").entries.len(), 1);
    assert!(held(&bed.room.desk.made).is_empty(), "nobody is asked again");
}

/// B481: the app ended between a Keep's save and its journal line, and its campaign stopped, or paused, before that draft was
/// looked at again: its entries are in the playbook, so the journal says who kept them at the next launch, and asks nobody.
#[test]
fn a_keep_that_landed_is_written_down_though_its_campaign_was_stopped() {
    for state in [kinds::STOPPED, kinds::PAUSED] {
        let mut bed = bed();
        let c = bed.campaign("deck-stopped");
        bed.keep(&c);
        let d = adding(&c, &principle("principle-1"));
        let applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
        write(bed.files(), &applied.book);
        bed.put(&Draft { decided: Some(entry(&c, 0, JournalOutcome::Kept)), ..d.clone() });
        // One that never landed waits as it did: judging it would ask the advisor.
        let other = Draft { id: "d2".into(), ..adding(&c, &principle("principle-2")) };
        bed.put(&other);
        bed.line(&JournalEntry {
            reasons: vec![KEEPING.into(), "Made-up words.".into()],
            undo: applied.undo.clone(),
            items: applied.items(),
            ..entry(&c, 1, JournalOutcome::Waiting)
        });
        bed.log(&c.id, &line(2, 2, state));
        bed.again();
        bed.swarms.restore();
        until("it is written down", || bed.state(&d) == KEPT);
        assert!(bed.outcomes(&c.id).contains(&JournalOutcome::Kept), "{state}");
        assert_eq!(read(bed.files(), &c.deck).entries.len(), 1, "never applied twice");
        assert!(held(&bed.room.desk.made).is_empty() && bed.state(&other) != KEPT, "nobody is asked");
        assert_ne!(bed.swarms.view(&c.id).state, RUNNING, "nor does it run again");
    }
}

/// B1159: a campaign stopped, or paused, in the very moment the loop over waiting drafts is ending: its last look found none, and
/// it has not ended yet. The Keep that landed is written down all the same.
#[test]
fn a_stop_as_the_loop_over_waiting_drafts_ends_is_looked_at() {
    for stops in [true, false] {
        let bed = bed();
        let c = bed.campaign("deck-ending");
        bed.keep(&c);
        let d = adding(&c, &principle("principle-1"));
        let applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
        write(bed.files(), &applied.book);
        bed.put(&Draft { decided: Some(entry(&c, 0, JournalOutcome::Kept)), ..d.clone() });
        bed.line(&JournalEntry {
            reasons: vec![KEEPING.into()],
            undo: applied.undo.clone(),
            items: applied.items(),
            ..entry(&c, 1, JournalOutcome::Waiting)
        });
        let (swarms, id) = (bed.swarms.clone(), c.id.clone());
        bed.at(Moment::HandLoopEnds, move || {
            // It runs, so the look passed it by: a campaign that runs looks at its own.
            if stops { swarms.stop(&id) } else { swarms.pause(&id) }.expect("written");
        });
        bed.swarms.judge_hand_waiting();
        until("it is written down", || bed.state(&d) == KEPT);
        // And it ends then, and begins again when it is asked.
        until("it ends", || bed.desk.ends.load(Ordering::SeqCst) == 2);
        bed.swarms.judge_hand_waiting();
        until("asked again", || bed.desk.ends.load(Ordering::SeqCst) == 3);
    }
}

/// The app ended before the playbook's save, in a version whose ids were a number alone, and the number the Keep was to use was
/// given to an entry of the person's since: it is theirs, and no advisor's Keep. Under an id of today's, which carries a print of
/// its words, it is the Keep's own that the person has edited since, and it is written down as kept.
#[test]
fn an_entry_somebody_else_wrote_is_not_taken_for_a_keep_that_never_landed() {
    for old in [true, false] {
        let mut bed = bed();
        let c = bed.campaign("deck-mine");
        bed.keep(&c);
        let d = adding(&c, &principle("principle-1"));
        let mut applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
        let mut mine =
            Play { title: "Mine".into(), body: "My own words on it.".into(), ..applied.book.entries[0].clone() };
        if old {
            let id = playbook_ids::plain(&mine.id);
            let after = applied.undo[0].after.take().expect("an entry");
            applied.undo[0].after = Some(after.replace(&mine.id, &id));
            (applied.undo[0].id, mine.id) = (id.clone(), id);
        }
        write(bed.files(), &Playbook { entries: vec![mine.clone()], ..Playbook::new(&c.deck) });
        bed.put(&Draft { decided: Some(entry(&c, 0, JournalOutcome::Kept)), ..d.clone() });
        let reasons = vec![KEEPING.into(), "Made-up words.".into()];
        bed.line(&JournalEntry { reasons, undo: applied.undo, ..entry(&c, 1, JournalOutcome::Waiting) });
        bed.log(&c.id, &line(2, 2, kinds::STOPPED));
        bed.again();
        bed.swarms.restore();
        let only =
            || assert_eq!(read(bed.files(), &c.deck).entries, std::slice::from_ref(&mine), "as the person left it");
        if old {
            thread::sleep(Duration::from_millis(400));
            assert_eq!(bed.state(&d), WAITING, "nobody kept it");
            only();
            // Gone on with, days later: held for the person, and the advisor is not asked.
            assert_eq!(bed.judge(&d), "Held for you: its entry does not read as it was kept.");
            assert_eq!((bed.state(&d), bed.outcomes(&c.id).last()), (HELD.to_string(), Some(&JournalOutcome::Held)));
        } else {
            until("it is written down", || bed.state(&d) == KEPT);
        }
        only();
        assert!(held(&bed.room.desk.made).is_empty());
    }
}

/// B462: the app stopped between a Keep's intent and its save, and the next Keep was given the same id: what stands under it is
/// that one's, so the first lands afresh, under an id of its own.
#[test]
fn a_keep_that_never_landed_is_not_taken_for_the_next_one_s() {
    let bed = bed();
    let c = bed.campaign("deck-same-id");
    let first = adding(&c, &principle("principle-1"));
    let applied = keep_apply::apply(&Playbook::new(&c.deck), &first, 5).expect("applied");
    let other = Play { title: "Another's".into(), ..principle("principle-1") };
    let others = keep_apply::apply(&Playbook::new(&c.deck), &Draft { id: "d2".into(), ..adding(&c, &other) }, 6);
    let others = others.expect("applied");
    // Only the second's save came.
    write(bed.files(), &others.book);
    bed.put(&Draft { decided: Some(entry(&c, 0, JournalOutcome::Kept)), ..first.clone() });
    let intent = |n: i32, draft: &str, applied: &keep_apply::Applied| JournalEntry {
        draft: draft.into(),
        reasons: vec![KEEPING.into(), "Made-up words.".into()],
        undo: applied.undo.clone(),
        items: applied.items(),
        ..entry(&c, n, JournalOutcome::Waiting)
    };
    bed.line(&intent(1, "d1", &applied));
    bed.line(&intent(2, "d2", &others));
    bed.line(&JournalEntry { outcome: JournalOutcome::Kept, ..intent(3, "d2", &others) });
    assert!(bed.judge(&first).starts_with("Kept by the advisor: "));
    let kept = read(bed.files(), &c.deck);
    let titles: Vec<&str> = kept.entries.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Another's", "Hold the lantern"], "both are there");
}

/// The app ended between the journal's line and the draft's: settled by that line, and never kept a second time. The person's
/// word on that same line is still to land.
#[test]
fn a_draft_the_journal_has_settled_is_not_judged_again() {
    for (outcome, state) in
        [(JournalOutcome::Kept, KEPT), (JournalOutcome::Refused, REFUSED), (JournalOutcome::Held, HELD)]
    {
        let bed = bed();
        let c = bed.campaign("deck-settled");
        let d = adding(&c, &principle("principle-1"));
        let applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
        write(bed.files(), &applied.book);
        bed.put(&Draft { decided: Some(entry(&c, 0, JournalOutcome::Kept)), ..d.clone() });
        bed.line(&JournalEntry { draft: "d1".into(), undo: applied.undo.clone(), ..entry(&c, 1, outcome) });
        assert_eq!(bed.judge(&d), format!("Draft d1 is already {state}."));
        assert_eq!(read(bed.files(), &c.deck).entries.len(), 1);
        assert_eq!(bed.judge(&d), format!("Draft d1 is already {state}."), "and its draft says so now");
    }
    let bed = bed();
    let c = bed.campaign("deck-theirs");
    let d = adding(&c, &principle("principle-1"));
    bed.line(&entry(&c, 1, JournalOutcome::Held));
    bed.put(&Draft {
        decided: Some(JournalEntry { reverses: Some(1), ..entry(&c, 0, JournalOutcome::Kept) }),
        ..d.clone()
    });
    assert_eq!(bed.judge(&d), "Kept.");
    assert_eq!(read(bed.files(), &c.deck).entries.len(), 1);
}

/// `thePersonWithdrawsTheirKeepOnlyBeforeItLands`.
#[test]
fn the_person_withdraws_their_keep_only_before_it_lands() {
    let bed = bed();
    let c = bed.campaign("deck-wd");
    let first = entry(&c, 1, JournalOutcome::Held);
    bed.line(&first);
    let mine = Reversal { device: DESK, why: "keep it", ..Reversal::default() };
    let mine = keep_journal::reversal(std::slice::from_ref(&first), &first, JournalOutcome::Kept, 6, mine);
    let d = Draft { decided: Some(mine.clone()), wait_for: SITTING.into(), ..adding(&c, &principle("principle-1")) };
    bed.put(&d);
    // While it is landing, never.
    bed.line(&JournalEntry { n: 2, outcome: JournalOutcome::Waiting, reasons: vec![KEEPING.into()], ..mine });
    assert!(bed.reverse(&c.id, 1, JournalOutcome::Undone).contains("landing now"));
    assert_eq!(bed.state(&d), WAITING);
    // Before it lands: withdrawn, and the person's Undo goes through.
    bed.files().write(&swarm_paths::journal(&c.id), None).expect("gone");
    bed.line(&first);
    assert_eq!(bed.reverse(&c.id, 1, JournalOutcome::Undone), "Undone.");
    let after = bed.swarms.draft(&c.id, "d1").expect("it");
    assert_eq!((after.state.as_str(), after.decided), (UNDONE, None));
}

/// `aPhonesAgreementIsCheckedAgainstTheRowItShowed`, and a phone's reversals the same way.
#[test]
fn a_phones_word_is_checked_against_the_row_it_showed() {
    let bed = bed();
    let c = bed.campaign("deck-agree");
    bed.brains.book(&c.deck, Vec::new());
    bed.put(&Draft { state: HELD.into(), ..adding(&c, &principle("principle-1")) });
    bed.line(&entry(&c, 1, JournalOutcome::Held));
    let (stop, id) = (Stop::new(), c.id.as_str());
    let print = bed.swarms.row_of(id, 1).expect("a row").print;
    let agree = |print: &str| bed.swarms.agree_signed(id, 1, ("phone", true), print, &stop);
    assert_eq!(agree("not what it showed"), Err(STALE.to_string()));
    assert_eq!(agree(&print), Ok("Agreed.".to_string()));
    assert!(bed.swarms.journal(id).iter().any(|e| e.agrees == Some(1) && e.sampled));
    let rows = [bed.swarms.row_of(id, 1).expect("a row")];
    let batch = neue_core::ai::swarm::swarm_feed::batch_print(&rows);
    let undo = |ns: &[i32], print: &str| {
        let said = bed.swarms.reverse_batch(id, ns, JournalOutcome::Undone, ("phone", "no"), (print, &[]), &stop);
        said.expect("answered")
    };
    assert_eq!(undo(&[1], "another"), STALE);
    assert_eq!(undo(&[1, 9], &batch), "Not every one of those decisions is here.");
    assert_eq!(undo(&[1], &batch), "1: Undone.");
    let by = Said { device: "phone", why: "", sampled: false };
    let again = bed.swarms.reverse((id, 1), JournalOutcome::Kept, by, Some(&print), &stop);
    assert_eq!(again.as_deref(), Ok(STALE), "it moved since the phone showed it");
}

/// `aSittingOfTheDecksExamHoldsTheSwarmsWrites`, `threeWayAndTheExamAreOffAndLeaveNoTrace`.
#[test]
fn a_sitting_holds_the_writes_and_what_is_switched_off_leaves_no_trace() {
    assert_eq!([three_way::ENABLED, sealed_exam::ENABLED], [false; 2]);
    let bed = bed();
    let c = bed.campaign("deck-sit");
    bed.brains.book(&c.deck, Vec::new());
    let d = Draft { state: HELD.into(), ..adding(&c, &principle("principle-1")) };
    bed.put(&d);
    bed.line(&entry(&c, 1, JournalOutcome::Held));
    *held(&bed.desk.sitting) = Some(c.deck.clone());
    assert!(bed.reverse(&c.id, 1, JournalOutcome::Kept).contains("exam is sitting"));
    assert_eq!(bed.swarms.journal(&c.id).len(), 1, "nothing written while it sits");
    let unit = bed.swarms.run_study_line(&c.deck, "", &Stop::new());
    assert!(unit.expect("an answer").contains("exam is sitting"));
    let words = format!("{:?}", bed.swarms.feed()).to_lowercase();
    assert!(!["exam", "three ways", "three drafts"].iter().any(|w| words.contains(w)), "{words}");
    bed.prefs(|p| p.heavy_swarm = false);
    assert_eq!(bed.swarms.run_study_line(&c.deck, "", &Stop::new()), Ok("Heavy Swarm is off.".to_string()));
    bed.put(&Draft { state: WAITING.into(), ..d.clone() });
    assert_eq!(bed.judge(&d), "Heavy Swarm is off: the draft waits.");
}

/// `aTornLineNeverSwallowsTheNextAppend`, `theDeskLockIsTakenAgainInTheSameProcessWithoutThrowing`.
#[test]
fn a_torn_line_never_swallows_the_next_and_the_desk_is_held_once() {
    let bed = bed();
    let c = bed.campaign("deck-torn");
    let path = swarm_paths::log(&c.id);
    bed.files().append(&path, "{\"n\":2,\"at\":2,\"ki").expect("torn");
    bed.log(&c.id, &line(3, 3, kinds::PAUSED));
    assert_eq!(bed.swarms.log(&c.id).iter().map(|e| e.n).collect::<Vec<_>>(), [1, 3]);
    assert!(files::lock_desk(&bed.room.root) && files::lock_desk(&bed.room.root), "the same hold");
    let id = files::desk_id(bed.files()).expect("an id");
    assert!(id.starts_with("desk-") && files::desk_id(bed.files()) == Ok(id));
}

/// `insideACampaignTheOrderDecidesTheConnection`.
#[test]
fn inside_a_campaign_the_order_decides_the_connection() {
    let bed = bed();
    let cli = AiConnection { provider: "claude-code".into(), model: "claude-opus-4-8".into(), ..connection("cc") };
    let ds = AiConnection { provider: "compatible".into(), model: "made-flash".into(), ..connection("ds") };
    let haiku = Route { family: "haiku".into(), ..plain("{}") };
    bed.prefs(|p| {
        p.active = Some("cc".into());
        p.connections = vec![cli, ds.clone()];
        p.routes = RoutePrefs { preset: CUSTOM.into(), roles: Map(vec![("worker".into(), haiku)]) };
        p.route_connections = Map(vec![("worker".into(), "cc".into())]);
    });
    *held(&bed.room.desk.models) = Some(vec!["claude-haiku-4-5".into(), "claude-opus-4-8".into()]);
    let worker = neue_core::ai::crew::agent_role::worker();
    let to = |pin: Option<&str>| match bed.room.crews.route(Some(&worker), &ds, pin) {
        Resolved::To(to) => (to.connection.id, to.model),
        Resolved::Not(why) => panic!("{why}"),
    };
    // Outside a campaign the person's route stands; inside, the step's connection does, and its pin over the route's model.
    assert_eq!(to(None), ("cc".to_string(), "claude-haiku-4-5".to_string()));
    *held(&bed.room.desk.models) = Some(vec!["made-flash".into(), "made-pro".into()]);
    assert_eq!(to(Some("")), ("ds".to_string(), "made-flash".to_string()));
    assert_eq!(to(Some("made-pro")), ("ds".to_string(), "made-pro".to_string()));
}

/// `anOrderThePersonSetIsTheWholeListOfWhoDecides`; one campaign a deck; and Stop.
#[test]
fn an_order_the_person_set_is_the_whole_list_of_who_decides() {
    let bed = bed();
    bed.brains.book("deck-mix", Vec::new());
    bed.prefs(|p| p.connections = vec![connection("cc"), connection("ds")]);
    let step = |id: &str| Some(vec![RouteStep::new(id, "")]);
    let c = bed.swarms.start(("deck-mix", "", " "), step("cc"), step("ds")).expect("started");
    assert_eq!(bed.swarms.start(("deck-mix", "", "Again"), None, None).expect("started").id, c.id, "one a deck");
    bed.swarms.stop(&c.id).expect("written");
    let decides = |id: &str| bed.swarms.keeper_candidates(id).into_iter().map(|w| w.connection).collect::<Vec<_>>();
    assert_eq!(decides(&c.id), ["cc"]);
    let kept = bed.swarms.campaign(&c.id).expect("its file");
    assert_eq!((kept.name.as_str(), kept.failover.0[0].1.clone()), ("Campaign", step("ds").expect("one")));
    assert_eq!(bed.swarms.view(&c.id).state, STOPPED);
    // With no order set, everyone set up here may decide, the panel's first.
    let other = bed.campaign("deck-any");
    assert_eq!(decides(&other.id), ["cc", "ds"]);
    // One with nobody in it starts nothing: never the panel's own in its place.
    let nobody = |decides, writes| bed.swarms.start(("deck-none", "", ""), decides, writes).expect_err("nobody");
    assert!(
        nobody(Some(Vec::new()), None).ends_with("decides.") && nobody(None, Some(Vec::new())).ends_with("writes.")
    );
    assert!(bed.swarms.all_campaigns().iter().all(|c| c.deck != "deck-none"));
}

/// Two that start one on a deck at one moment, a phone and the desk, make one between them, with one loop.
#[test]
fn a_campaign_started_twice_at_once_is_one() {
    for turn in 0..20 {
        let bed = bed();
        let deck = format!("deck-{turn}");
        bed.brains.book(&deck, Vec::new());
        let both = std::sync::Barrier::new(4);
        let made: Vec<String> = thread::scope(|scope| {
            let one = || {
                both.wait();
                bed.swarms.start((&deck, "", "One"), None, None).expect("started").id
            };
            let going: Vec<_> = (0..4).map(|_| scope.spawn(one)).collect();
            going.into_iter().map(|g| g.join().expect("ended")).collect()
        });
        assert!(made.iter().all(|id| *id == made[0]), "{made:?}");
        assert_eq!(bed.swarms.all_campaigns().len(), 1);
        bed.swarms.stop(&made[0]).expect("written");
    }
}

/// The journal as it is shown: the newest, every held one whatever its age, and how many there are in all.
#[test]
fn the_journal_says_how_many_it_does_not_show_and_hides_no_held_one() {
    let bed = bed();
    for n in 1..=6 {
        let outcome = if n == 1 { JournalOutcome::Held } else { JournalOutcome::Kept };
        let campaign = if n % 2 == 0 { "c2" } else { "c1" };
        bed.line(&JournalEntry::new(n, i64::from(n), campaign, &format!("d{n}"), outcome));
    }
    let decided = bed.swarms.decided(2);
    assert_eq!(decided.shown.iter().map(|e| e.n).collect::<Vec<_>>(), [6, 5, 1]);
    assert_eq!((decided.all, decided.counts[0].1, decided.counts[2].1), (6, 5, 1));
}

/// A campaign with a long unit begun, one more of `all`, and how long after the person's Stop nothing of it was left.
fn stopped_at_work(bed: &Bed, working: &Mutex<bool>, all: &RefCell<Vec<String>>) -> Duration {
    *held(working) = false;
    let deck = format!("deck-long-{}", all.borrow().len());
    bed.brains.book(&deck, Vec::new());
    let other = bed.swarms.start((&deck, "", "Long"), None, None).expect("started");
    all.borrow_mut().push(other.id.clone());
    until("a unit at work", || bed.swarms.view(&other.id).running().any(|u| !u.crew.is_empty()) && *held(working));
    let began = Instant::now();
    bed.swarms.stop(&other.id).expect("written");
    until("none is left", || bed.swarms.is_over() && bed.room.crews.all_working().is_empty());
    let took = began.elapsed();
    let size = || bed.files().read(&swarm_paths::log(&other.id)).map(|t| t.len());
    let then = size();
    thread::sleep(Duration::from_millis(150));
    assert_eq!(size(), then, "nothing is written after");
    // What was at work is queued again with its draft, for a later Go on.
    let view = bed.swarms.view(&other.id);
    assert!(view.queued().count() >= 1, "{:?}", view.units);
    took
}

/// A whole campaign: a cycle begun, its lanes filled, its units' drafts kept, its two chapters in the guide, and Stop ending
/// everything within a second with nothing written after.
#[test]
fn a_campaign_works_and_stop_ends_it_within_a_second() {
    let mut bed = bed();
    bed.inside();
    let deck = "deck-whole";
    bed.brains.book(deck, Vec::new());
    let next = Mutex::new(40);
    writes(&bed, move || {
        let mut next = held(&next);
        *next += 1;
        Play { title: format!("Hold lantern {next}"), ..principle(&format!("principle-{next}")) }
    });
    bed.room.mind(|_, request, _| all_minds(request));
    let c = bed.swarms.start((deck, "web-1", "Whole"), None, None).expect("started");
    until("a draft kept", || bed.outcomes(&c.id).contains(&JournalOutcome::Kept));
    until("a unit's end", || bed.swarms.log(&c.id).iter().any(|e| e.kind == kinds::UNIT_ENDED));
    let log = bed.swarms.log(&c.id);
    let has = |kind: &str| log.iter().any(|e| e.kind == kind);
    for kind in [kinds::MADE, kinds::RATED, kinds::CYCLE_BEGAN, kinds::UNIT_QUEUED, kinds::UNIT_BEGAN, kinds::SPENT] {
        assert!(has(kind), "{kind}: {log:?}");
    }
    // The planner answered with no proposal: it is not asked again this cycle, and admitted nothing.
    assert_eq!(log.iter().filter(|e| e.kind == kinds::PLANNED).count(), 1);
    let ns: Vec<i32> = log.iter().map(|e| e.n).collect();
    assert_eq!(ns, (1..=i32::try_from(ns.len()).expect("few")).collect::<Vec<_>>(), "each its own number, in order");
    let book = guide_book::read(bed.files().read(&guide_book::path(deck)).as_deref()).expect("a book");
    let ids: Vec<&str> = book.chapters.iter().map(|ch| ch.id.as_str()).collect();
    assert!(ids.contains(&progress_chapter::ID) && ids.contains(&regional_view::ID), "{ids:?}");
    assert!(!bed.swarms.ratings(&c.id).is_empty());

    // A long unit, and the person's Stop.
    let working: Arc<Mutex<bool>> = Arc::default();
    let seen = working.clone();
    bed.room.mind(move |_, request, stop| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return vec![answers("Nothing.")];
        }
        *held(&seen) = true;
        let _ = stop.wait(Duration::from_secs(20));
        Vec::new()
    });
    bed.swarms.stop(&c.id).expect("written");
    until("the first is over", || bed.room.crews.all_working().is_empty());
    let all = RefCell::new(vec![c.id.clone()]);
    quick(Duration::from_secs(1), || stopped_at_work(&bed, &working, &all));
    let all = all.into_inner();

    // Forty days on, the units that really ran are cleared, each with the line kept of it (B814).
    bed.again();
    let logs = || -> Vec<String> {
        let folders = bed.files().list("crews").into_iter().filter(|name| name.starts_with("swarm-"));
        let logs = folders.flat_map(|folder| {
            let names = bed.files().list(&format!("crews/{folder}")).into_iter();
            names
                .filter(|name| name.starts_with("log-"))
                .map(move |name| format!("{folder}/{name}"))
                .collect::<Vec<_>>()
        });
        logs.collect()
    };
    let ran = logs();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a day").as_millis();
    let now = i64::try_from(now).expect("a day") + 40 * DAY_MS;
    *held(&bed.room.time.0) = Some(now);
    let from = now - 31 * DAY_MS;
    let looks =
        Looks { since: 1, looked: from, whose: "abc".into(), told: true, counted: 0, highest: from, had: Vec::new() };
    bed.files().write(LOOKS, Some(&looks.words())).expect("kept");
    // A look a day, and nothing goes before the thirtieth after the first.
    let days_before = |now: i64| {
        for day in (1..=30).rev() {
            *held(&bed.room.time.0) = Some(now - day * DAY_MS);
            assert_eq!(bed.room.crews.clear_old(None, &Stop::new()).expect("a look").crews, 0, "{day}");
        }
        *held(&bed.room.time.0) = Some(now);
    };
    days_before(now);
    // The unit that was at work when its campaign was stopped left its draft open, as one that waits: its crew stays with it.
    let waits = |of: &str| ![draft::KEPT, draft::UNDONE, draft::REFUSED].contains(&of);
    let mut stays: Vec<String> = Vec::new();
    for id in &all {
        let open: Vec<String> = bed.swarms.drafts(id).into_iter().filter(|d| waits(&d.state)).map(|d| d.unit).collect();
        let crews = bed.swarms.log(id).into_iter().filter(|e| !e.crew.is_empty() && open.contains(&e.unit));
        stays.extend(crews.map(|e| e.crew));
    }
    let done = bed.room.crews.clear_old(None, &Stop::new()).expect("a look");
    let left = logs();
    assert!(!stays.is_empty() && left.iter().all(|log| stays.iter().any(|crew| log.starts_with(crew))), "{left:?}");
    assert_eq!(
        (done.crews, done.stay.get(&Stays::Waiting).copied()),
        (ran.len() - left.len(), Some(left.len())),
        "{done:?}"
    );
    assert!(done.crews > 0, "{ran:?}");
    // Refused by the person, it waits no more; and thirty days after that its crew goes too.
    for id in &all {
        for d in bed.swarms.drafts(id).into_iter().filter(|d| waits(&d.state)) {
            bed.put(&Draft { state: REFUSED.into(), ..d });
        }
    }
    days_before(now + 31 * DAY_MS);
    bed.room.crews.clear_old(None, &Stop::new()).expect("a look");
    assert!(logs().is_empty(), "{:?}", logs());
}

/// A deck that is gone is studied no more, whoever deleted it (B1320): its campaign went on for ever, a unit paid for after
/// another, and wrote a playbook and a book of a deck nobody can open.
#[test]
fn a_campaign_ends_with_its_deck() {
    let bed = bed();
    bed.inside();
    let working: Arc<AtomicUsize> = Arc::default();
    let seen = working.clone();
    bed.room.mind(move |_, request, stop| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return vec![answers("Nothing.")];
        }
        seen.fetch_add(1, Ordering::SeqCst);
        let _ = stop.wait(Duration::from_secs(20));
        Vec::new()
    });
    bed.brains.book("deck-gone", Vec::new());
    let its = bed.swarms.start(("deck-gone", "", "Gone"), None, None).expect("started");
    until("a unit at work", || working.load(Ordering::SeqCst) > 0);
    // Another, at rest, and a draft of a unit by hand that waits for an advisor.
    let other = bed.campaign("deck-stays");
    let by_hand = Campaign { id: Swarms::hand_campaign("deck-gone"), ..its.clone() };
    let hand = Draft { state: AWAITING_KEEPER.into(), ..adding(&by_hand, &principle("principle-1")) };
    assert_eq!(hand.deck, "deck-gone");
    bed.put(&hand);
    // What waits of the other deck, and what was kept of this one, are as they were.
    let waits = Draft { state: AWAITING_KEEPER.into(), ..adding(&other, &principle("principle-2")) };
    let kept = Draft { id: "kept".into(), unit: "kept".into(), state: KEPT.into(), ..hand.clone() };
    bed.put(&waits);
    bed.put(&kept);
    bed.swarms.deck_gone("deck-gone");
    assert_eq!(bed.swarms.view(&its.id).state, STOPPED);
    assert!(bed.swarms.log(&its.id).iter().any(|e| e.kind == kinds::STOPPED && e.why == campaigns::DECK_GONE));
    assert_eq!(bed.state(&hand), UNDONE);
    assert_eq!((bed.state(&waits), bed.state(&kept)), (AWAITING_KEEPER.into(), KEPT.into()));
    assert_ne!(bed.swarms.view(&other.id).state, STOPPED);
    until("nothing is at work", || bed.swarms.is_over() && bed.room.crews.all_working().is_empty());
    let began = working.load(Ordering::SeqCst);
    thread::sleep(Duration::from_millis(150));
    assert_eq!(working.load(Ordering::SeqCst), began, "nobody is asked any more");
    // One that ended as it went is judged by nobody.
    let late = Draft { id: "late".into(), unit: "late".into(), state: WAITING.into(), ..hand };
    bed.put(&late);
    assert!(bed.judge(&late).starts_with("The deck was deleted"));
    assert_eq!(bed.state(&late), UNDONE);
    // A backup put the deck back, and its campaign, which the person goes on with: what that studies is judged, as before.
    bed.swarms.go_on(&its.id).expect("written");
    let back = Draft { id: "back".into(), unit: "back".into(), ..late };
    bed.put(&back);
    assert!(!bed.judge(&back).starts_with("The deck was deleted"));
}

/// One stopped, or its deck deleted, ends its own unit and no other's: what the other had done would be paid for twice.
#[test]
fn a_campaign_stopped_leaves_the_others_at_their_work() {
    for gone in [false, true] {
        let bed = bed();
        bed.inside();
        bed.room.mind(|_, request, stop| {
            if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
                return vec![answers("Nothing.")];
            }
            let _ = stop.wait(Duration::from_secs(20));
            Vec::new()
        });
        for deck in ["deck-one", "deck-two"] {
            bed.brains.book(deck, Vec::new());
        }
        let first = bed.swarms.start(("deck-one", "", "One"), None, None).expect("started");
        // The crews of a campaign's units that are at work.
        let at_work = |c: &Campaign| -> Vec<String> {
            let working = bed.room.crews.all_working();
            let units = bed.swarms.view(&c.id);
            units.running().map(|u| u.crew.clone()).filter(|crew| working.contains(crew)).collect()
        };
        until("the first at work", || !at_work(&first).is_empty());
        // The places are the desk's, shared by its campaigns, and no unit here ends: the first may have both that are usual, so the
        // second looks for one among eight.
        let second = Campaign { lanes: Lanes { per_connection: 8, ..first.lanes }, ..bed.campaign("deck-two") };
        bed.keep(&second);
        bed.swarms.restore();
        let begun = [first, second];
        until("both at work", || begun.iter().all(|c| !at_work(c).is_empty()));
        let [its, others] = begun.each_ref().map(at_work);
        if gone {
            bed.swarms.deck_gone("deck-one");
        } else {
            bed.swarms.stop(&begun[0].id).expect("written");
        }
        until("its unit ends", || !bed.room.crews.all_working().iter().any(|crew| its.contains(crew)));
        thread::sleep(Duration::from_millis(150));
        let working = bed.room.crews.all_working();
        assert!(others.iter().all(|crew| working.contains(crew)), "gone: {gone}: {others:?} of {working:?}");
        bed.swarms.stop(&begun[1].id).expect("written");
    }
}

/// Cut off at every line of its log and opened again: what was at work is queued again once, what it spent is said as lost, and
/// a stopped or paused campaign stays so.
#[test]
fn a_campaign_cut_off_at_any_line_is_taken_up_once() {
    let mut bed = bed();
    let deck = "deck-cut";
    bed.brains.book(deck, Vec::new());
    writes(&bed, || principle("principle-40"));
    bed.room.mind(|_, request, _| all_minds(request));
    let c = bed.swarms.start((deck, "", "Cut"), None, None).expect("started");
    until("a unit's end", || bed.swarms.log(&c.id).iter().any(|e| e.kind == kinds::UNIT_ENDED));
    bed.swarms.pause(&c.id).expect("written");
    bed.closed();
    let path = swarm_paths::log(&c.id);
    let whole = bed.files().read(&path).expect("a log");
    let lines: Vec<&str> = whole.lines().collect();
    // Nothing answers now, so that only what the start itself does is seen.
    bed.room.mind(|_, _, stop| {
        let _ = stop.wait(Duration::from_secs(20));
        Vec::new()
    });
    let mut paused = 0;
    for n in 1..=lines.len() {
        bed.closed();
        bed.files().write(&path, Some(&(lines[..n].join("\n") + "\n"))).expect("cut");
        bed.files().write(&swarm_paths::journal(&c.id), None).expect("none");
        bed.again();
        let before = bed.swarms.view(&c.id);
        // A paused one is left as it is.
        let at_work = |u: &&neue_core::ai::swarm::campaign_log::UnitView| before.state == RUNNING && !u.unit.is_empty();
        let running: Vec<String> = before.running().filter(at_work).map(|u| u.unit.clone()).collect();
        bed.swarms.restore();
        bed.swarms.restore();
        let log = bed.swarms.log(&c.id);
        let again: Vec<&CampaignEntry> =
            log.iter().filter(|e| e.kind == kinds::REQUEUED && e.why == "the app restarted").collect();
        assert_eq!(again.iter().map(|e| e.unit.clone()).collect::<Vec<_>>(), running, "at line {n}");
        let lost = log.iter().filter(|e| e.why == "unpriced: the unit ended with the app").count();
        assert_eq!(lost, before.running().filter(at_work).filter(|u| u.kind != CHECK).count(), "at line {n}");
        if before.state == PAUSED {
            assert_eq!(bed.swarms.view(&c.id).state, PAUSED);
            paused += 1;
        }
    }
    assert!((1..lines.len()).contains(&paused), "both were seen");
}

/// A campaign from another desk, or from a restored backup, waits for the person's Go on; then it is this desk's.
#[test]
fn a_campaign_from_another_desk_waits_for_go_on() {
    let bed = bed();
    let mut c = bed.campaign("deck-far");
    bed.brains.book(&c.deck, Vec::new());
    c.desk = "desk-of-another".into();
    bed.keep(&c);
    bed.swarms.restore();
    let view = bed.swarms.view(&c.id);
    assert_eq!((view.state, bed.swarms.log(&c.id).len()), (PAUSED, 2));
    bed.swarms.go_on(&c.id).expect("written");
    assert_eq!(bed.swarms.view(&c.id).state, RUNNING);
    assert_ne!(bed.swarms.campaign(&c.id).expect("it").desk, "desk-of-another");
    bed.swarms.stop(&c.id).expect("written");
    // Off, nothing is taken up.
    let other = self::bed();
    let c = other.campaign("deck-off");
    other.prefs(|p| p.heavy_swarm = false);
    other.swarms.restore();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(other.swarms.log(&c.id).len(), 1);
}

/// A refused key moves the unit to the next step of its order with its draft; a model that is not there pauses the campaign:
/// `aUnitThatCouldNeverRunPausesItsCampaignAtTheDesk`.
#[test]
fn a_refused_key_hands_the_unit_over_and_a_missing_model_pauses() {
    let bed = bed();
    let deck = "deck-out";
    bed.brains.book(deck, Vec::new());
    writes(&bed, || principle("principle-40"));
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    let briefs: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let seen = briefs.clone();
    bed.room.mind(move |on, request, _| {
        // Its key is taken back once the plan is made.
        if on.id == "c-made" && !request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            let message = "Anthropic did not accept the key: 401: no".to_string();
            return vec![BackendEvent::Failed { message, auth: true, retryable: false }];
        }
        held(&seen).push_back(request.history[0].text());
        all_minds(request)
    });
    let c = bed.swarms.start((deck, "", "Out"), None, None).expect("started");
    let kind = |kind: &str| bed.swarms.log(&c.id).into_iter().filter(|e| e.kind == kind).collect::<Vec<_>>();
    until("handed over", || !kind(kinds::HANDOVER).is_empty() && !kind(kinds::REQUEUED).is_empty());
    bed.swarms.stop(&c.id).expect("written");
    let out = kind(kinds::HANDOVER).remove(0);
    assert_eq!(out.connection, "c-made");

    let bed = self::bed();
    bed.brains.book(deck, Vec::new());
    bed.prefs(|p| p.swarm_keep_awake = true);
    bed.room.mind(|_, request, _| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return vec![answers("Nothing.")];
        }
        let message = "HTTP 404: model not found".to_string();
        vec![BackendEvent::Failed { message, auth: false, retryable: false }]
    });
    let c = bed.swarms.start((deck, "", "Gone"), None, None).expect("started");
    until("paused", || bed.swarms.view(&c.id).state == PAUSED);
    let why = bed.swarms.log(&c.id).into_iter().rfind(|e| e.kind == kinds::PAUSED).expect("a line").why;
    assert!(why.starts_with("paused: ") && why.contains("404"), "{why}");
    until("the person is told", || !held(&bed.desk.told).is_empty());
    let told = held(&bed.desk.told).clone();
    let name = connection("c-made").model;
    let said = format!("Gone is paused, since no connection is left for its work: {name} refused it (");
    assert!(told.len() == 1 && told[0].starts_with(&said) && told[0].contains("404"), "{told:?}");
    until("the desk may sleep", || *held(&bed.desk.awake) == [true, false]);
    let events = held(&bed.room.desk.events).clone();
    assert!(events.iter().any(|e| e.starts_with("heavy-swarm campaign ") && e.contains(" paused: ")), "{events:?}");
}

/// The page of a campaign says how each account stands as it is written: one whose key was refused is out, for twenty minutes.
#[test]
fn the_page_says_which_account_is_out_for_as_long_as_it_is() {
    let bed = bed();
    let c = bed.campaign("deck-stands");
    bed.brains.book(&c.deck, Vec::new());
    writes(&bed, || principle("principle-40"));
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    bed.room.mind(move |on, request, _| {
        if on.id == "c-made" && !request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            let message = "HTTP 401: the key was refused".to_string();
            return vec![BackendEvent::Failed { message, auth: true, retryable: false }];
        }
        all_minds(request)
    });
    // By a clock that stands until it is moved.
    *held(&bed.room.time.0) = Some(EVENING);
    bed.swarms.go_on(&c.id).expect("written");
    until("handed over", || bed.said(&c, kinds::HANDOVER) > 0);
    bed.swarms.pause(&c.id).expect("written");
    until("nothing is under way", || bed.swarms.view(&c.id).running().count() == 0);
    // A hold is said on the page at once.
    advisor(&bed, "hold");
    let page = |id: &str| {
        let d = Draft { id: id.into(), ..adding(&c, &principle("principle-late")) };
        bed.put(&d);
        assert_eq!(bed.judge(&d), "Held for you: the advisor held it.");
        let book = guide_book::read(bed.files().read(&guide_book::path(&c.deck)).as_deref()).expect("a book");
        format!("{:?}", book.chapters.iter().find(|ch| ch.id == progress_chapter::ID).expect("its page"))
    };
    let at_once = page("d-late-1");
    assert!(at_once.contains("on c-made: out for now: its key was refused"), "{at_once}");
    assert!(at_once.contains("on c-two: answering"), "{at_once}");
    on(&bed.room.time, 19 * MINUTE);
    assert!(page("d-late-2").contains("on c-made: out for now: its key was refused"));
    on(&bed.room.time, MINUTE);
    let after = page("d-late-3");
    assert!(after.contains("on c-made: answering"), "{after}");
}

/// One connection has not the model a unit asks for, and another does the work (B1378): the campaign goes on with that one, and is
/// not paused for the person, who sleeps. One that is only busy for a while counts as one that is left.
#[test]
fn a_missing_model_pauses_nothing_while_another_connection_stands() {
    let bed = bed();
    let deck = "deck-lacks";
    bed.brains.book(deck, Vec::new());
    writes(&bed, || principle("principle-40"));
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    bed.room.mind(move |on, request, _| {
        if on.id == "c-made" && !request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            let message = "HTTP 404: model not found".to_string();
            return vec![BackendEvent::Failed { message, auth: false, retryable: false }];
        }
        all_minds(request)
    });
    *held(&bed.room.time.0) = Some(EVENING);
    *held(&bed.desk.night) = Some(bed.room.time.clone());
    let c = bed.swarms.start((deck, "", "Lacks"), None, None).expect("started");
    let log = |kind: &str| bed.swarms.log(&c.id).into_iter().filter(|e| e.kind == kind).collect::<Vec<_>>();
    until("a unit's end", || !log(kinds::UNIT_ENDED).is_empty());
    let over = log(kinds::HANDOVER);
    assert!(!over.is_empty() && over.iter().all(|e| e.connection == "c-made"), "{over:?}");
    assert!(over[0].why.starts_with("it refused what a unit asks of it: ") && over[0].why.contains("404"), "{over:?}");
    let spent = log(kinds::SPENT);
    assert!(spent.iter().any(|e| e.why == "a unit" && e.connection == "c-two"), "{spent:?}");
    assert_eq!((bed.swarms.view(&c.id).state, log(kinds::PAUSED).len()), (RUNNING, 0));
    bed.swarms.stop(&c.id).expect("written");
}

/// A unit that every connection of the order has refused pauses its campaign, however long ago the first of them did: a unit may
/// work for an hour before it is refused, and it would go round between them all night.
#[test]
fn a_unit_every_connection_refused_is_not_tried_round_and_round() {
    let bed = bed();
    let deck = "deck-round-all";
    bed.brains.book(deck, Vec::new());
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    let time = bed.room.time.clone();
    bed.room.mind(move |_, request, _| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return all_minds(request);
        }
        on(&time, 25 * MINUTE);
        let message = "HTTP 404: model not found".to_string();
        vec![BackendEvent::Failed { message, auth: false, retryable: false }]
    });
    *held(&bed.room.time.0) = Some(EVENING);
    *held(&bed.desk.night) = Some(bed.room.time.clone());
    let c = bed.swarms.start((deck, "", "Lacks"), None, None).expect("started");
    until("paused", || bed.swarms.view(&c.id).state == PAUSED);
    let mut over: Vec<(String, String)> = bed
        .swarms
        .log(&c.id)
        .into_iter()
        .filter(|e| e.kind == kinds::HANDOVER)
        .map(|e| (e.unit, e.connection))
        .collect();
    let all = over.len();
    over.sort();
    over.dedup();
    assert_eq!(over.len(), all, "none is handed over by one connection twice");
}

/// Units that one connection refused and that wait for the other, which is out, hold no lane of what the first can do. That they
/// wait, and why, is in the log once. Where only the person can bring the other back they are given up, in words (B1404).
#[test]
fn what_waits_for_one_that_is_out_leaves_room_for_the_rest() {
    for (deck, says, lasts) in [
        ("deck-waits-limit", "HTTP 429: too many requests", false),
        ("deck-waits-key", "HTTP 401: the key was refused", true),
    ] {
        let bed = bed();
        let c = bed.campaign(deck);
        bed.brains.book(&c.deck, Vec::new());
        bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
        let (time, first, second) = (bed.room.time.clone(), AtomicUsize::new(0), AtomicUsize::new(0));
        bed.room.mind(move |to, request, _| {
            let fails = |message: &str, auth| {
                vec![BackendEvent::Failed { message: message.to_string(), auth, retryable: false }]
            };
            if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
                return all_minds(request);
            }
            if to.id == "c-made" {
                // Four units it will not do; any other it does.
                let refuses = first.fetch_add(1, Ordering::SeqCst) < 4;
                return if refuses { fails("HTTP 404: model not found", false) } else { all_minds(request) };
            }
            // By the time it is out the first answers again: a limit is asked of twice, and has stood past its patience the second time.
            if second.fetch_add(1, Ordering::SeqCst) == if lasts { 3 } else { 4 } {
                on(&time, 25 * MINUTE);
            }
            fails(says, lasts)
        });
        *held(&bed.room.time.0) = Some(EVENING);
        *held(&bed.desk.night) = Some(bed.room.time.clone());
        bed.swarms.go_on(&c.id).expect("written");
        let log = || bed.swarms.log(&c.id);
        let refused = || -> Vec<String> {
            let of = |e: &CampaignEntry| e.kind == kinds::HANDOVER && e.connection == "c-made";
            log().into_iter().filter(of).map(|e| e.unit).collect()
        };
        until("another is done", || {
            let refused = refused();
            refused.len() == 4 && log().iter().any(|e| e.why == "done" && !refused.contains(&e.unit))
        });
        let gave_up = || -> Vec<String> {
            let of = |e: &CampaignEntry| e.kind == kinds::UNIT_ENDED && refused().contains(&e.unit);
            log().into_iter().filter(of).map(|e| e.why).collect()
        };
        if lasts {
            until("they are given up", || gave_up().len() == 4);
            let words =
                |why: &String| why.starts_with("failed: no connection can do it now. ") && why.contains("key was");
            assert!(gave_up().iter().all(words), "{:?}", gave_up());
        } else {
            let said = |log: Vec<CampaignEntry>| {
                log.into_iter().filter(|e| e.why.starts_with("units wait for a connection that is out: ")).count()
            };
            until("it is said", || said(log()) > 0);
            thread::sleep(Duration::from_millis(300));
            let mut lines: Vec<String> = log().into_iter().filter(|e| e.kind == kinds::BOARD).map(|e| e.why).collect();
            let all = lines.len();
            lines.sort();
            lines.dedup();
            assert_eq!(lines.len(), all, "none is said twice");
            assert_eq!(gave_up(), Vec::<String>::new());
        }
        bed.swarms.stop(&c.id).expect("written");
    }
}

/// In quiet hours no model is asked, and the switch ends every loop with its state kept.
#[test]
fn quiet_hours_ask_nobody_and_the_switch_keeps_the_state() {
    let bed = bed();
    let mut c = bed.campaign("deck-quiet");
    bed.brains.book(&c.deck, Vec::new());
    c.quiet = Some(QuietHours { from: 22, to: 7 });
    bed.keep(&c);
    *held(&bed.desk.hour) = Some(23);
    bed.swarms.restore();
    thread::sleep(Duration::from_millis(150));
    assert!(held(&bed.room.desk.made).is_empty() && bed.swarms.log(&c.id).len() == 1);
    bed.prefs(|p| {
        p.heavy_swarm = false;
        p.swarm_login_start = true;
    });
    bed.swarms.switched_off();
    until("the login entry is out", || *held(&bed.desk.login) == [false]);
    assert_eq!(bed.swarms.view(&c.id).state, RUNNING, "taken up again once it is on and the app is opened");
    let events = held(&bed.room.desk.events).join("\n");
    assert!(events.contains("heavy-swarm switched off: 1 campaign loop(s) stopped, their state kept"), "{events}");
}

/// A campaign gone on with just as none was seen to run: the computer stays awake for it.
#[test]
fn the_computer_stays_awake_for_a_campaign_gone_on_with_as_it_was_let_go() {
    let bed = bed();
    let c = Campaign { quiet: Some(QuietHours { from: 22, to: 7 }), ..bed.campaign("deck-awake") };
    bed.keep(&c);
    *held(&bed.desk.hour) = Some(23);
    bed.swarms.go_on(&c.id).expect("written");
    let id = c.id;
    bed.prefs(|p| p.swarm_keep_awake = true);
    bed.swarms.keep_awake_changed(true);
    assert_eq!(*held(&bed.desk.awake), [true]);
    let (swarms, its) = (bed.swarms.clone(), id.clone());
    bed.beside(Moment::NoneRuns, move || swarms.go_on(&its).expect("written"));
    bed.swarms.pause(&id).expect("written");
    until("it runs", || bed.swarms.view(&id).state == RUNNING);
    until("held for it", || *held(&bed.desk.awake) == [true, false, true]);
}

/// B1229: while the system is asked to keep the computer awake, which on Windows can take a program twenty seconds, what the window
/// shows of it is the last known, and is not waited for.
#[test]
fn what_is_said_of_staying_awake_never_waits_for_the_system() {
    let bed = bed();
    bed.prefs(|p| p.swarm_keep_awake = true);
    let c = Campaign { quiet: Some(QuietHours { from: 22, to: 7 }), ..bed.campaign("deck-slow") };
    bed.keep(&c);
    *held(&bed.desk.hour) = Some(23);
    let (answers, says) = mpsc::channel();
    *held(&bed.desk.slow) = Some(says);
    let (swarms, id) = (bed.swarms.clone(), c.id.clone());
    let going = thread::spawn(move || swarms.go_on(&id).expect("written"));
    until("the system is asked", || !held(&bed.desk.awake).is_empty());
    let (told, hears) = mpsc::channel();
    let swarms = bed.swarms.clone();
    thread::spawn(move || told.send(swarms.awake_why()));
    let shown = hears.recv_timeout(Duration::from_secs(5));
    let before = bed.desk.changes.load(Ordering::SeqCst);
    answers.send("Made-up: it was not taken.".to_string()).expect("heard");
    going.join().expect("gone on with");
    assert_eq!(shown, Ok(None), "at once, and nothing known yet");
    until("why", || bed.swarms.awake_why().as_deref() == Some("Made-up: it was not taken."));
    until("and the window is told that it has come", || bed.desk.changes.load(Ordering::SeqCst) > before);
}

/// A campaign with `many` drafts held for the person, one that waits for the advisor and a unit queued before a restart, over
/// models that are counted and answer nothing.
fn for_review(many: i32) -> (Bed, Campaign, Arc<AtomicUsize>) {
    let bed = bed();
    let c = Campaign { name: "Lanterns".into(), ..bed.campaign("deck-review") };
    bed.keep(&c);
    bed.brains.book(&c.deck, Vec::new());
    for n in 1..=many {
        let p = Play { title: format!("Hold lantern {n}"), ..principle(&format!("principle-{n}")) };
        let id = format!("d{n}");
        bed.put(&Draft { id: id.clone(), state: HELD.into(), ..adding(&c, &p) });
        bed.line(&JournalEntry { draft: id, ..entry(&c, n, JournalOutcome::Held) });
    }
    bed.put(&Draft { id: "waits".into(), ..adding(&c, &principle("principle-90")) });
    let before = CampaignEntry {
        unit: "u-before".into(),
        unit_kind: STUDY_LINE.into(),
        part: "lines".into(),
        draft: "u-before".into(),
        ..line(2, 2, kinds::UNIT_QUEUED)
    };
    bed.log(&c.id, &before);
    let asked: Arc<AtomicUsize> = Arc::default();
    let count = asked.clone();
    bed.room.mind(move |_, _, _| {
        count.fetch_add(1, Ordering::SeqCst);
        vec![answers("Nothing.")]
    });
    (bed, c, asked)
}

impl Bed {
    /// How many lines of `kind` its log has.
    fn said(&self, c: &Campaign, kind: &str) -> usize {
        self.swarms.log(&c.id).iter().filter(|e| e.kind == kind).count()
    }

    /// [`until`], that says what stands in the campaign's log and in the app's notes where it never comes.
    fn until(&self, c: &Campaign, what: &str, is: impl Fn() -> bool) {
        let began = Instant::now();
        while !is() {
            assert!(
                began.elapsed() < Duration::from_mins(2),
                "never: {what}\nits loop is over: {}\nits card says: {:?}\nheld: {}\nthe notes: {:#?}\nthe log: {:#?}",
                self.swarms.is_over(),
                self.review(c),
                self.swarms.drafts(&c.id).iter().filter(|d| d.state == HELD).count(),
                held(&self.desk.notes),
                self.swarms.log(&c.id).iter().rev().take(40).collect::<Vec<_>>(),
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn review(&self, c: &Campaign) -> String {
        self.swarms.feed().campaigns.into_iter().find(|card| card.id == c.id).expect("its card").review
    }

    /// What its card says of drafts that wait. The parts that rest stand after it, once the models here have answered nothing often
    /// enough, and stay there: a test that waits for a card that says nothing at all may wait for ever.
    fn to_review(&self, c: &Campaign) -> String {
        let said = self.review(c);
        said.split(". ").next().filter(|words| !words.starts_with("At rest: ")).unwrap_or_default().to_string()
    }
}

/// `SwarmReviewTest`: twenty drafts held for the person are told of, with one note a spell, and hold nothing back (kai, 28 December
/// 2026): the units queued before a restart, the planner and the advisor, one an older build let wait for them, go on.
#[test]
fn a_campaign_tells_of_twenty_drafts_held_for_the_person_and_goes_on() {
    let words = "Waiting for you: 20 drafts to review";
    let (mut bed, c, asked) = for_review(20);
    let waits =
        Draft { wait_for: "review".into(), state: AWAITING_KEEPER.into(), ..adding(&c, &principle("principle-90")) };
    bed.put(&Draft { id: "waits".into(), ..waits });
    // Opened again twice: the same spell, told once.
    for _ in 0..3 {
        bed.again();
        let before = asked.load(Ordering::SeqCst);
        bed.swarms.restore();
        until("a model asked", || asked.load(Ordering::SeqCst) > before);
    }
    until("its advisor was asked", || bed.swarms.draft(&c.id, "waits").is_some_and(|d| d.state == HELD));
    until("the unit from before has begun", || {
        bed.swarms.log(&c.id).iter().any(|e| e.kind == kinds::UNIT_BEGAN && e.unit == "u-before")
    });
    assert_eq!(bed.swarms.view(&c.id).state, RUNNING);
    let words_now = "Waiting for you: 21 drafts to review";
    assert_eq!((bed.to_review(&c), bed.said(&c, kinds::REVIEW_WAITS)), (words_now.into(), 1));
    // Its units bring nothing, so that a part may rest by now, which is told of too.
    let told = held(&bed.desk.told).clone();
    let of_review: Vec<&String> = told.iter().filter(|note| !note.contains(" rests: ")).collect();
    assert_eq!(of_review, [&format!("Lanterns. {words}. It goes on meanwhile.")]);
    // Two of them settled by the person: the spell is over, and that is in the log.
    for n in [1, 2] {
        assert_eq!(bed.reverse(&c.id, n, JournalOutcome::Undone), "Undone.");
    }
    bed.again();
    bed.swarms.restore();
    bed.until(&c, "the spell is over", || bed.said(&c, kinds::REVIEW_OVER) == 1 && bed.to_review(&c).is_empty());
    bed.swarms.stop(&c.id).expect("written");
}

/// At nineteen it works on; and one the person paused or stopped, whatever is held, says nothing of it.
#[test]
fn a_campaign_with_nineteen_drafts_held_works_on() {
    let (bed, c, asked) = for_review(19);
    bed.swarms.restore();
    until("a model asked", || asked.load(Ordering::SeqCst) > 0);
    assert_eq!((bed.to_review(&c), bed.said(&c, kinds::REVIEW_WAITS)), (String::new(), 0));
    bed.swarms.stop(&c.id).expect("written");

    let (bed, c, asked) = for_review(21);
    bed.log(&c.id, &line(3, 3, kinds::PAUSED));
    bed.swarms.restore();
    thread::sleep(Duration::from_millis(150));
    assert_eq!((asked.load(Ordering::SeqCst), bed.review(&c), held(&bed.desk.told).len()), (0, String::new(), 0));
    assert_eq!(bed.said(&c, kinds::REVIEW_WAITS), 0);
}

/// As many drafts as the campaign lets wait for its advisor, and no unit that would write another is begun, or each night would pay for
/// what nobody reads; nor while the deck's exam is sat, which reads what it would write.
#[test]
fn a_campaign_writes_nothing_more_past_its_advisors_backlog_or_during_a_sitting() {
    for (waiting, sat, writes) in [(3, false, false), (2, false, true), (0, true, false), (0, false, true)] {
        let bed = bed();
        let c = Campaign { keep_backlog: 3, ..bed.campaign("deck-backlog") };
        bed.keep(&c);
        bed.brains.book(&c.deck, Vec::new());
        for n in 1..=waiting {
            let id = format!("d{n}");
            // Its advisor answered nobody a moment ago, and is asked again in a while.
            let of = adding(&c, &principle(&format!("principle-{n}")));
            let (state, wait_for, waited_at) = (AWAITING_KEEPER.into(), "connection".into(), 1_000_000);
            bed.put(&Draft { id, state, wait_for, waited_at, ..of });
        }
        bed.log(
            &c.id,
            &CampaignEntry {
                unit: "u-before".into(),
                unit_kind: STUDY_LINE.into(),
                part: "lines".into(),
                draft: "u-before".into(),
                ..line(2, 2, kinds::UNIT_QUEUED)
            },
        );
        *held(&bed.desk.sitting) = sat.then(|| c.deck.clone());
        let asked: Arc<AtomicUsize> = Arc::default();
        let count = asked.clone();
        bed.room.mind(move |_, request, _| {
            let read = [keeper_verdict::TOOL, plan_admit::TOOL];
            if !request.tools.iter().any(|t| read.contains(&t.name.as_str())) {
                count.fetch_add(1, Ordering::SeqCst);
            }
            vec![answers("Nothing.")]
        });
        bed.swarms.restore();
        if writes {
            until("a unit's model asked", || asked.load(Ordering::SeqCst) > 0);
        } else {
            thread::sleep(Duration::from_millis(500));
            assert_eq!(asked.load(Ordering::SeqCst), 0, "{waiting} wait, sat: {sat}");
        }
        bed.swarms.stop(&c.id).expect("written");
    }
}

/// When the nights below begin.
const EVENING: i64 = (20_000 * 24 + 22) * HOUR;

/// [`until`], for a night: many of the loop's steps, on a machine that may be slow at every one.
fn comes(what: &str, is: impl Fn() -> bool) {
    let began = Instant::now();
    while !is() {
        assert!(began.elapsed() < Duration::from_mins(2), "never: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// A campaign whose units write `p`, told how many units were asked before it and whom it is against, and whose advisor holds. Its
/// night follows its loop ([`Bed::paced`]).
fn studies(deck: &str, p: impl Fn(i32, &str) -> Play + Send + Sync + 'static) -> Bed {
    let bed = bed();
    bed.inside();
    bed.brains.book(deck, Vec::new());
    let other = WebDeck { id: "deck-field".into(), name: "Made Field".into(), share: 0.5, mine: false };
    *held(&bed.desk.web) = vec![other];
    let (swarms, home) = (bed.swarms.clone(), bed.desk.clone());
    let n = Mutex::new(0);
    bed.room.hand(move |call, by| {
        let Some(unit) = swarms.unit_of(&by.crew).filter(|_| call.name == "playbook_write") else {
            return Ok(ToolResult::new(&call.id, &call.name, "Nothing written."));
        };
        let n = {
            let mut n = held(&n);
            *n += 1;
            *n
        };
        let stored = read(&home.files, &unit.deck);
        let mut after = unit.overlay(&stored);
        let p = p(n, &unit.draft().against);
        after.entries.push(p.clone());
        let proof = Evidence { tool: "calculate".into(), input: "{}".into(), content: "1".into() };
        unit.drafted(&stored, &after, std::slice::from_ref(&p.id), &[proof]).expect("drafted");
        Ok(ToolResult::new(&call.id, &call.name, "Drafted."))
    });
    bed.room.mind(|_, request, _| holds(request));
    *held(&bed.room.time.0) = Some(EVENING);
    *held(&bed.desk.night) = Some(bed.room.time.clone());
    bed.paced(|| TICK_MS);
    bed
}

/// [`all_minds`], but that the advisor holds everything.
fn holds(request: &TurnRequest) -> Vec<BackendEvent> {
    if request.tools.iter().any(|t| t.name == keeper_verdict::TOOL) {
        verdict(request, "hold", 4)
    } else {
        all_minds(request)
    }
}

/// Something no unit before the `n`th wrote.
fn another(n: i32, against: &str) -> Play {
    let title = format!("Lantern{n} before bell{n}");
    Play { title, against_id: against.into(), ..principle(&format!("principle-{}", 40 + n)) }
}

impl Bed {
    /// Each time the campaign's loop rests, what it began comes to its end first, its drafts judged, and only then the clock goes
    /// on by `hours`: so what a night comes to is the loop's doing, whatever a machine makes of its threads.
    fn paced(&self, hours: impl Fn() -> i64 + Send + Sync + 'static) {
        let swarms = self.swarms.clone();
        *held(&self.desk.pace) = Some(Arc::new(move || {
            // One that is stopped is queued again or ended too, so this never outlasts its loop.
            while swarms.all_campaigns().iter().any(|c| swarms.view(&c.id).running().next().is_some()) {
                thread::sleep(Duration::from_millis(1));
            }
            hours()
        }));
    }

    /// The night goes on by a tick at each rest, and never before what the loop last began is at work: on a computer that is slow to
    /// begin a thread its hours would else go by with nothing done in them. Set again for an app that is opened again.
    fn in_step(&self) {
        let swarms = self.swarms.clone();
        *held(&self.desk.pace) = Some(Arc::new(move || {
            let began = Instant::now();
            // The last word on each unit: begun, and by nobody yet.
            let starts = || {
                let mut last = std::collections::BTreeMap::new();
                for e in swarms.all_campaigns().iter().flat_map(|c| swarms.log(&c.id)).filter(|e| !e.unit.is_empty()) {
                    last.insert(e.unit, e.kind == kinds::UNIT_BEGAN && e.crew.is_empty());
                }
                last.into_values().any(|it| it)
            };
            while starts() && began.elapsed() < Duration::from_secs(20) {
                thread::sleep(Duration::from_millis(1));
            }
            TICK_MS
        }));
    }

    /// How many units of `part` its log has queued after line `n`.
    fn queued_after(&self, c: &Campaign, part: &str, n: i32) -> usize {
        self.swarms.log(&c.id).iter().filter(|e| e.kind == kinds::UNIT_QUEUED && e.part == part && e.n > n).count()
    }

    /// How many units of `part` had ended before its first line of `kind`.
    fn ended_before(&self, c: &Campaign, part: &str, kind: &str) -> usize {
        let log = self.swarms.log(&c.id);
        let first = log.iter().find(|e| e.kind == kind && e.part == part).map_or(i32::MAX, |e| e.n);
        log.iter().filter(|e| e.kind == kinds::UNIT_ENDED && e.part == part && e.n < first).count()
    }
}

/// kai, 28 December 2026: nights go on by themselves, and what keeps one from going round in circles is counted by code. The units
/// of one part write the same draft every time: it rests within the third, said once; the others go on; and it is taken up again
/// once the person keeps one of its drafts.
#[test]
fn a_part_that_goes_round_in_circles_rests_and_is_taken_up_by_a_keep() {
    let bed = studies("deck-round", |n, against| {
        if against.is_empty() { principle(&format!("principle-{}", 40 + n)) } else { another(n, against) }
    });
    let briefs: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = briefs.clone();
    bed.room.mind(move |_, request, _| {
        held(&seen).push(request.history[0].text());
        holds(request)
    });
    let c = bed.swarms.start(("deck-round", "", "Lanterns"), None, None).expect("started");
    let line = |kind: &str| bed.swarms.log(&c.id).into_iter().find(|e| e.kind == kind && e.part == "lines");
    comes("it rests", || line(kinds::RESTS).is_some());
    let rests = line(kinds::RESTS).expect("a line");
    assert_eq!((rests.target.len(), rests.why.as_str()), (16, "the deck's lines: its last units brought nothing new"));
    // As the third ends another may be under way on the desk's other lane, or end in the very moment it is looked at.
    let before = bed.ended_before(&c, "lines", kinds::RESTS);
    assert!((3..=5).contains(&before), "{before}");
    // The others go on, and rest for nothing they write.
    let others = || {
        let log = bed.swarms.log(&c.id);
        log.iter().filter(|e| e.kind == kinds::UNIT_QUEUED && e.part != "lines" && e.n > rests.n).count()
    };
    comes("the others go on", || others() > 12);
    assert_eq!(bed.queued_after(&c, "lines", rests.n), 0);
    assert_eq!((bed.said(&c, kinds::RESTS), bed.swarms.view(&c.id).state), (1, RUNNING));
    let told = held(&bed.desk.told).clone();
    let said = "Lanterns. The study of the deck's lines rests: its last units brought nothing new. The rest of the campaign goes on. A mark, a Keep, another version of the deck or Go on takes it up again.";
    assert_eq!(told.iter().filter(|t| *t == said).count(), 1, "{told:?}");
    // From its second unit on each was shown what waits, by its own words; and the planner by numbers.
    assert!(bed.review(&c).ends_with(
        "At rest: the deck's lines. A mark, a Keep, another version of the deck or Go on takes it up again"
    ));
    let shown = held(&briefs).iter().filter(|b| b.contains("- held: principle, Hold the lantern")).count();
    assert!(shown >= 2, "{:?}", held(&briefs));

    let n = bed.swarms.journal(&c.id).into_iter().find(|e| e.against.is_empty() && e.outcome == JournalOutcome::Held);
    let n = n.expect("one held").n;
    let kept = bed.reverse(&c.id, n, JournalOutcome::Kept);
    assert_eq!(kept, "Kept.");
    comes("it is taken up again", || line(kinds::WAKES).is_some() && bed.queued_after(&c, "lines", rests.n) > 0);
    bed.swarms.stop(&c.id).expect("written");
}

/// What Claude does with a campaign for the person is a line of Claude's in its log, its words never kept as the person's, and the
/// planner is told whose they are.
#[test]
fn a_campaign_worked_by_claude_says_so_and_its_words_are_nobody_elses() {
    let bed = bed();
    bed.brains.book("deck-seat", Vec::new());
    let briefs: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = briefs.clone();
    bed.room.mind(move |_, request, _| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            held(&seen).push(request.history[0].text());
        }
        vec![answers("Nothing.")]
    });
    let why = campaign_seat::led;
    let c = bed.campaign("deck-seat");
    for mark in ["WRONG", "DEEPER"] {
        assert_eq!(
            bed.swarms.steer(&c.id, &c.deck, "lines", mark, &why("The bell is thin.")),
            format!("Marked {}.", mark.to_lowercase())
        );
    }
    assert!(held(&bed.desk.corrected).is_empty(), "never the person's own correction");
    bed.swarms.pause_as(&c.id, &why("Enough for now.")).expect("written");
    bed.swarms.go_on_as(&c.id, &why("The field moved.")).expect("written");
    until("the planner is asked", || !held(&briefs).is_empty());
    let brief = held(&briefs)[0].clone();
    let told = format!("- lines: deeper — {}The bell is thin.", neue_core::ai::operator_words::LEAD);
    assert!(brief.contains(&told) && !brief.contains("the person's words: Claude"), "{brief}");
    bed.swarms.stop_as(&c.id, &why("Done.")).expect("written");
    let log = bed.swarms.log(&c.id);
    let of = campaign_seat::decisions(&campaign_seat::Stands { campaign: &c, log: &log, source: "log.jsonl" });
    let claude: Vec<&str> = of.iter().filter(|d| d.who == DecidedWho::Claude).map(|d| d.outcome.as_str()).collect();
    assert_eq!(claude, ["wrong", "deeper", "paused", "goes on", "ended"], "{of:?}");
}

/// What Claude at the desk was told of `c`, each by the campaign's own name for it.
fn told(bed: &Bed, c: &Campaign) -> Vec<String> {
    let all = held(&bed.room.desk.told).clone().into_iter().filter(|(kind, ..)| kind == "campaign");
    all.map(|(_, words, about)| {
        assert_eq!(about, [format!("campaign:{}", c.id)]);
        words
    })
    .collect()
}

/// Claude at the desk hears of what a campaign came to, by the campaign's own name for it (improvement 130): it was paused, and by
/// what; it rests; it ended.
#[test]
fn claude_is_told_that_a_campaign_paused_rests_and_ended() {
    let bed = studies("deck-heard", |n, _| principle(&format!("principle-{}", 40 + n)));
    *held(&bed.desk.web) = Vec::new();
    let c = bed.swarms.start(("deck-heard", "", "Lanterns"), None, None).expect("started");
    comes("it rests", || !told(&bed, &c).is_empty());
    assert_eq!(told(&bed, &c), *held(&bed.desk.told), "the person's own quiet note, and nothing else");
    bed.swarms.pause(&c.id).expect("written");
    bed.swarms.stop(&c.id).expect("written");
    let id = &c.id;
    assert_eq!(
        told(&bed, &c)[1..],
        [format!("Campaign {id} paused: by the person"), format!("Campaign {id} stopped: by the person")]
    );

    // One that nobody can do any more: once with why, and not a second time as the person's note.
    let bed = self::bed();
    bed.brains.book("deck-out", Vec::new());
    bed.room.mind(|_, request, _| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return vec![answers("Nothing.")];
        }
        let message = "HTTP 404: model not found".to_string();
        vec![BackendEvent::Failed { message, auth: false, retryable: false }]
    });
    let c = bed.swarms.start(("deck-out", "", "Out"), None, None).expect("started");
    until("the person is told", || !held(&bed.desk.told).is_empty());
    let heard = told(&bed, &c);
    assert!(
        heard.iter().all(|w| w.starts_with(&format!("Campaign {} paused: ", c.id)) && w.contains("404")),
        "{heard:?}"
    );
    // The person's own pause over it is the one Claude may not go on from, so it is told, and once.
    let was = heard.len();
    bed.swarms.pause(&c.id).expect("written");
    bed.swarms.pause(&c.id).expect("written");
    assert_eq!(told(&bed, &c)[was..], [format!("Campaign {} paused: by the person", c.id)]);
}

/// Claude is told that a part rests, and nothing of Claude's takes it up again: a mark of its own, or a pause and a Go on, would let
/// a night go round in circles for as long as Claude likes (critic A). The person's own mark does.
#[test]
fn a_part_at_rest_is_woken_by_the_persons_word_and_never_by_claudes() {
    let bed = studies("deck-asleep", |n, against| {
        if against.is_empty() { principle(&format!("principle-{}", 40 + n)) } else { another(n, against) }
    });
    let c = bed.swarms.start(("deck-asleep", "", "Lanterns"), None, None).expect("started");
    let rests = || bed.swarms.log(&c.id).into_iter().find(|e| e.kind == kinds::RESTS && e.part == "lines");
    comes("it rests", || rests().is_some());
    let n = rests().expect("a line").n;
    let others = || bed.swarms.log(&c.id).iter().filter(|e| e.kind == kinds::UNIT_ENDED && e.part != "lines").count();
    let led = campaign_seat::led;
    bed.swarms.pause_as(&c.id, &led("A look at it.")).expect("written");
    bed.swarms.go_on_as(&c.id, &led("On again.")).expect("written");
    assert_eq!(bed.swarms.steer(&c.id, &c.deck, "lines", "DEEPER", &led("Thin.")), "Marked deeper.");
    let was = others();
    comes("the others go on", || others() > was + 5);
    assert_eq!((bed.said(&c, kinds::WAKES), bed.queued_after(&c, "lines", n)), (0, 0));
    assert_eq!(bed.swarms.steer(&c.id, &c.deck, "lines", "DEEPER", ""), "Marked deeper.");
    comes("the person's own takes it up", || bed.said(&c, kinds::WAKES) == 1 && bed.queued_after(&c, "lines", n) > 0);
    bed.swarms.stop(&c.id).expect("written");
}

/// What the person marked Enough is written for by nobody, so it does not stand for work that goes on.
#[test]
fn parts_marked_enough_are_not_the_rest_of_the_campaign() {
    let bed = studies("deck-enough", |n, _| principle(&format!("principle-{}", 40 + n)));
    let c = bed.campaign("deck-enough");
    let others = ["plan", "decisions", "field:deck-field", "matchup:deck-field", "siding:deck-field"];
    for (n, part) in (2..).zip(others) {
        let mark = CampaignEntry { target: part.into(), part: ENOUGH.into(), ..line(n, 1, kinds::STEER) };
        bed.log(&c.id, &mark);
    }
    bed.swarms.restore();
    comes("it rests", || !held(&bed.desk.told).is_empty());
    let said = "Test. The study of the deck's lines rests: its last units brought nothing new. Every part rests now, and is looked at once a day. A mark, a Keep, another version of the deck or Go on takes it up again.";
    assert_eq!(*held(&bed.desk.told), [said]);
}

/// With every part marked Enough no unit writes, and the planner was asked once a cycle all the same, and paid for (B1388). One mark
/// lifted, it is asked again.
#[test]
fn nobody_plans_a_campaign_whose_every_part_is_enough() {
    let bed = studies("deck-enough", another);
    let plans: Arc<AtomicUsize> = Arc::default();
    let count = plans.clone();
    bed.room.mind(move |_, request, _| {
        count.fetch_add(usize::from(request.tools.iter().any(|t| t.name == plan_admit::TOOL)), Ordering::SeqCst);
        holds(request)
    });
    bed.paced(|| HOUR);
    let c = bed.campaign("deck-enough");
    let all = ["lines", "plan", "decisions", "field:deck-field", "matchup:deck-field", "siding:deck-field"];
    for (n, part) in (2..).zip(all) {
        let mark = CampaignEntry { target: part.into(), part: ENOUGH.into(), ..line(n, 1, kinds::STEER) };
        bed.log(&c.id, &mark);
    }
    bed.swarms.restore();
    comes("three cycles", || bed.said(&c, kinds::CYCLE_BEGAN) >= 3);
    let said = |why: &str| bed.swarms.log(&c.id).iter().filter(|e| e.why == why).count();
    assert_eq!(plans.load(Ordering::SeqCst), 0);
    assert!(said("no plan this cycle: every part is marked Enough") >= 3);
    assert_eq!(bed.said(&c, kinds::UNIT_QUEUED), 0);
    assert!(bed.swarms.steer(&c.id, &c.deck, "lines", "PRIORITY", "").starts_with("Marked"));
    comes("it is planned again", || plans.load(Ordering::SeqCst) > 0);
    bed.swarms.stop(&c.id).expect("written");
}

/// A unit's lane is free as its crew ends, and its end is written a moment later: nothing more is begun for its part in between, for it
/// may be about to rest (B1405).
#[test]
fn a_part_whose_unit_is_ending_is_given_no_other() {
    let bed = studies("deck-enough", another);
    let (asked, over) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (count, done) = (asked.clone(), over.clone());
    bed.at(Moment::UnitEnds, move || {
        count.fetch_add(1, Ordering::SeqCst);
        while !done.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
    });
    let looks = Arc::new(AtomicUsize::new(0));
    let looked = looks.clone();
    *held(&bed.desk.pace) = Some(Arc::new(move || {
        looked.fetch_add(1, Ordering::SeqCst);
        TICK_MS
    }));
    let c = Campaign { lanes: Lanes { per_connection: 1, ..Lanes::default() }, ..bed.campaign("deck-enough") };
    bed.keep(&c);
    let others = ["plan", "decisions", "field:deck-field", "matchup:deck-field", "siding:deck-field"];
    for (n, part) in (2..).zip(others) {
        let mark = CampaignEntry { target: part.into(), part: ENOUGH.into(), ..line(n, 1, kinds::STEER) };
        bed.log(&c.id, &mark);
    }
    bed.swarms.restore();
    comes("its crew has ended", || asked.load(Ordering::SeqCst) == 1);
    let since = looks.load(Ordering::SeqCst);
    comes("it looks again", || looks.load(Ordering::SeqCst) > since + 10);
    assert_eq!(bed.queued_after(&c, "lines", 0), 1, "its end is not written yet");
    over.store(true, Ordering::SeqCst);
    comes("the next", || bed.queued_after(&c, "lines", 0) > 1);
    bed.swarms.stop(&c.id).expect("written");
}

/// The desk's places are its campaigns' by turn: whichever looked first took every one that came free, and the other waited (B1408).
#[test]
fn a_place_that_comes_free_goes_to_the_campaign_that_has_fewer() {
    let bed = studies("deck-one", another);
    bed.brains.book("deck-two", Vec::new());
    let (left, units): (Arc<AtomicUsize>, AtomicUsize) = Default::default();
    let ends = left.clone();
    bed.room.mind(move |_, request, stop| {
        if request.tools.iter().any(|t| [keeper_verdict::TOOL, plan_admit::TOOL].contains(&&*t.name)) {
            return holds(request);
        }
        // The first four are the first campaign's, and end as they are told to; those after them not at all.
        let first = units.fetch_add(1, Ordering::SeqCst) < 4;
        while !(first && ends.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok()) {
            if stop.wait(Duration::from_millis(2)) {
                return Vec::new();
            }
        }
        vec![answers("Nothing more.")]
    });
    // How often each has looked, the first the first to; and whether the second waits, having looked.
    let looks: Arc<Mutex<Vec<(thread::ThreadId, usize)>>> = Arc::default();
    let waits: Arc<AtomicBool> = Arc::default();
    let (looked, held_back) = (looks.clone(), waits.clone());
    *held(&bed.desk.pace) = Some(Arc::new(move || {
        let me = thread::current().id();
        let at = {
            let mut looked = held(&looked);
            let at = looked.iter().position(|(who, _)| *who == me).unwrap_or(looked.len());
            if at == looked.len() {
                looked.push((me, 0));
            }
            looked[at].1 += 1;
            at
        };
        while at == 1 && held_back.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
        1_000
    }));
    let begun = ["deck-one", "deck-two"].map(|deck| {
        let c = Campaign { lanes: Lanes { per_connection: 4, ..Lanes::default() }, ..bed.campaign(deck) };
        bed.keep(&c);
        c
    });
    let at_work = |n: usize| bed.swarms.view(&begun[n].id).running().count();
    let looks_again = |who: usize, times: usize| {
        let of = || held(&looks).get(who).map_or(0, |(_, n)| *n);
        let since = of();
        comes("it looks again", || of() > since + times);
    };
    bed.swarms.go_on(&begun[0].id).expect("begun");
    comes("the first has every place", || at_work(0) == 4);
    bed.swarms.go_on(&begun[1].id).expect("begun");
    looks_again(1, 6);
    assert_eq!((at_work(0), at_work(1)), (4, 0));
    for more in 1..=2 {
        // The first looks first, and more than once, before the second hears that a place is free.
        waits.store(true, Ordering::SeqCst);
        let begun_by_then = bed.said(&begun[0], kinds::UNIT_BEGAN);
        left.fetch_add(1, Ordering::SeqCst);
        comes("one ends", || at_work(0) == 4 - more || bed.said(&begun[0], kinds::UNIT_BEGAN) > begun_by_then);
        looks_again(0, 3);
        waits.store(false, Ordering::SeqCst);
        comes("its place is taken", || at_work(0) + at_work(1) == 4);
        looks_again(0, 6);
        looks_again(1, 6);
        assert_eq!((at_work(0), at_work(1)), (4 - more, more));
    }
    for c in &begun {
        bed.swarms.stop(&c.id).expect("written");
    }
}

/// A unit counts from the moment it is begun: a look before its crew was at work found its place free, and began another (B1408).
#[test]
fn a_unit_just_begun_has_its_place() {
    let bed = studies("deck-one", another);
    let over = Arc::new(AtomicBool::new(false));
    let done = over.clone();
    bed.at(Moment::UnitBegins, move || {
        while !done.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
    });
    let looks: Arc<AtomicUsize> = Arc::default();
    let looked = looks.clone();
    *held(&bed.desk.pace) = Some(Arc::new(move || {
        looked.fetch_add(1, Ordering::SeqCst);
        TICK_MS
    }));
    let c = Campaign { lanes: Lanes { per_connection: 1, ..Lanes::default() }, ..bed.campaign("deck-one") };
    bed.keep(&c);
    bed.swarms.restore();
    comes("one is begun", || bed.said(&c, kinds::UNIT_BEGAN) > 0);
    let since = looks.load(Ordering::SeqCst);
    comes("it looks again", || looks.load(Ordering::SeqCst) > since + 10);
    assert_eq!(bed.said(&c, kinds::UNIT_BEGAN), 1);
    over.store(true, Ordering::SeqCst);
    comes("the next, in its turn", || bed.said(&c, kinds::UNIT_BEGAN) > 1);
    bed.swarms.stop(&c.id).expect("written");
}

/// A night in which every unit brings something new and nobody keeps any of it: it goes on past twenty drafts that wait, told
/// once, and no part of it rests.
#[test]
fn a_night_of_new_work_nobody_keeps_never_rests() {
    let bed = studies("deck-new", another);
    let time = bed.room.time.clone();
    bed.room.mind(move |_, request, _| {
        on(&time, 5 * MINUTE);
        holds(request)
    });
    let c = bed.swarms.start(("deck-new", "", "Lanterns"), None, None).expect("started");
    let since = || held(&bed.room.time.0).unwrap_or(0) - EVENING;
    comes("the morning", || since() > 9 * HOUR);
    bed.swarms.stop(&c.id).expect("written");
    let waits = bed.swarms.drafts(&c.id).iter().filter(|d| d.state == HELD).count();
    assert!(waits > 20, "{waits}");
    assert_eq!((bed.said(&c, kinds::RESTS), bed.said(&c, kinds::REVIEW_WAITS)), (0, 1));
    let told = held(&bed.desk.told).clone();
    // As many may be held between two looks as units end.
    let said = ["20", "21", "22", "23"]
        .map(|n| format!("Lanterns. Waiting for you: {n} drafts to review. It goes on meanwhile."));
    assert!(told.len() == 1 && said.contains(&told[0]), "{told:?}");
}

/// Every part rests: that is said, nobody is paid for a plan, and each part is looked at by one unit as the next cycle begins, and
/// then once a day. Another deck takes them up again.
#[test]
fn a_campaign_whose_every_part_rests_looks_again_once_a_day() {
    let bed = studies("deck-still", |n, _| principle(&format!("principle-{}", 40 + n)));
    *held(&bed.desk.web) = Vec::new();
    let plans: Arc<AtomicUsize> = Arc::default();
    let count = plans.clone();
    bed.room.mind(move |_, request, _| {
        count.fetch_add(usize::from(request.tools.iter().any(|t| t.name == plan_admit::TOOL)), Ordering::SeqCst);
        holds(request)
    });
    // Once it rests a quarter of an hour passes between two looks, and none any more once the seventh cycle has had its own.
    let (swarms, over) = (bed.swarms.clone(), Arc::new(AtomicBool::new(false)));
    let done = over.clone();
    bed.paced(move || {
        let logs = swarms.all_campaigns().into_iter().flat_map(|c| swarms.log(&c.id)).collect::<Vec<_>>();
        let said = |kind: &str| logs.iter().filter(|e| e.kind == kind).count();
        if said(kinds::CYCLE_BEGAN) == 7 {
            done.store(true, Ordering::SeqCst);
            return 0;
        }
        if said(kinds::RESTS) == 1 { 15 * MINUTE } else { TICK_MS }
    });
    let c = bed.swarms.start(("deck-still", "", "Lanterns"), None, None).expect("started");
    comes("a day more", || over.load(Ordering::SeqCst));
    let log = bed.swarms.log(&c.id);
    let lines: Vec<&CampaignEntry> =
        log.iter().filter(|e| [kinds::CYCLE_BEGAN, kinds::UNIT_QUEUED, kinds::RESTS].contains(&&*e.kind)).collect();
    let kinds: String = lines
        .iter()
        .map(|e| match e.kind.as_str() {
            kinds::CYCLE_BEGAN => 'c',
            kinds::RESTS => 'r',
            _ => 'u',
        })
        .collect();
    // Then a cycle and one unit, and no other before a day has gone by.
    let (_, rested) = kinds.split_once('r').expect("it rests");
    assert!(rested.starts_with("cuccc") && rested.matches('u').count() == 2, "{kinds}");
    assert!((3..=5).contains(&bed.ended_before(&c, "lines", kinds::RESTS)), "{kinds}");
    let told = held(&bed.desk.told).clone();
    let said = "Lanterns. The study of the deck's lines rests: its last units brought nothing new. Every part rests now, and is looked at once a day. A mark, a Keep, another version of the deck or Go on takes it up again.";
    assert_eq!(told, [said]);
    let no_plan = log.iter().filter(|e| e.why == "no plan this cycle: every part rests").count();
    assert_eq!((plans.load(Ordering::SeqCst), no_plan, bed.swarms.view(&c.id).state), (1, 6, RUNNING));

    let n = log.last().expect("a line").n;
    *held(&bed.desk.print) = "another-deck".into();
    comes("it is taken up again", || bed.said(&c, kinds::WAKES) == 1 && bed.queued_after(&c, "lines", n) > 1);
    bed.swarms.stop(&c.id).expect("written");
}

/// What the app has counted of a deck the person played three reviewed games with, a mistake in each of two.
fn played() -> Counted {
    let decided = |game: &str, gave_up: Option<f64>| Decided {
        game: game.into(),
        against: "deck-field".into(),
        gave_up,
        words: format!("{game}, turn 2: held Made Answer; better was Made Extender"),
        at: 3,
    };
    Counted {
        openings: vec![Opening { cards: vec!["Made Starter".into()], share: 0.41, together: false }],
        decisions: vec![decided("g1", Some(18.0)), decided("g2", None), decided("g3", Some(9.0))],
        games: vec![Game { against: "deck-field".into(), won: false, sided: false, at: 3 }],
    }
}

/// The red team's simulation (B4, B6): over forty cycles the game plan and the decisions got no unit at all, and what the planner said
/// of one was dropped on the way. Both are worked on, and the worker hears the target, the reason and the person's own words.
#[test]
fn over_forty_cycles_the_plan_and_the_decisions_are_worked_on() {
    let bed = studies("deck-forty", another);
    let proven = a_line("line-1");
    bed.brains.book("deck-forty", vec![Play { check: Some(proof(&proven)), ..proven }]);
    *held(&bed.desk.counted) = played();
    let briefs: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = briefs.clone();
    bed.room.mind(move |_, request, _| {
        let offers = |name: &str| request.tools.iter().any(|t| t.name == name);
        if offers(plan_admit::TOOL) && answered(request).is_empty() {
            let item = r#"{"items":[{"kind":"study-decision","part":"decisions","target":"line-1","why":"it is lost there"}]}"#;
            return vec![call(plan_admit::TOOL, item)];
        }
        if !offers(keeper_verdict::TOOL) && !offers(plan_admit::TOOL) {
            held(&seen).push(request.history[0].text());
        }
        holds(request)
    });
    let c = bed.campaign("deck-forty");
    bed.log(
        &c.id,
        &CampaignEntry {
            target: "plan".into(),
            part: "DEEPER".into(),
            why: "how do I win going second?".into(),
            ..line(2, 1, kinds::STEER)
        },
    );
    // What the person asked for here is told to every unit; what only came from another device is told to none.
    let mut goals = GoalBook::new("deck-forty");
    for (id, words) in [("g1", "Beat the field going second"), ("g0", "Said on the phone alone")] {
        goals.goals.insert(id.into(), record::goal(record::PERSON, words, "", "", 5));
    }
    *held(&bed.desk.goals) = Some((goals, BTreeMap::from([("g1".into(), "Beat the field going second".into())])));
    // Two refusals of the plan's: what was read outside the app is not told on.
    let before = |n: i32, kind: &str| {
        let unit_kind = STUDY_PLAN.to_string();
        bed.log(&c.id, &CampaignEntry { unit: "u90".into(), part: "plan".into(), unit_kind, ..line(n, 1, kind) });
    };
    before(3, kinds::UNIT_QUEUED);
    before(4, kinds::UNIT_ENDED);
    for (n, title, outside) in
        [(1, "From inside", vec![]), (2, "From a page", vec!["web_fetch https://example.org".into()])]
    {
        let no = entry(&c, n, JournalOutcome::Refused);
        let reasons = vec!["it says nothing of when".to_string()];
        bed.line(&JournalEntry {
            unit: "u90".into(),
            draft: format!("d9{n}"),
            title: title.into(),
            reasons,
            outside,
            ..no
        });
    }
    bed.paced(|| 6 * HOUR);
    bed.swarms.restore();
    comes("forty cycles", || bed.said(&c, kinds::CYCLE_BEGAN) >= 40);
    bed.swarms.stop(&c.id).expect("written");
    let log = bed.swarms.log(&c.id);
    let units = |part: &str, kind: &str| {
        log.iter().filter(|e| e.kind == kinds::UNIT_QUEUED && e.part == part && e.unit_kind == kind).count()
    };
    assert!(units("plan", STUDY_PLAN) >= 3, "{}", units("plan", STUDY_PLAN));
    assert!(units("decisions", STUDY_DECISION) >= 3, "{}", units("decisions", STUDY_DECISION));
    assert!(units("lines:made starter", STUDY_LINE) >= 1);
    // One item of the planner's is one unit, whatever the cycle has room for.
    let given = |cycle: usize| {
        let began: Vec<i32> = log.iter().filter(|e| e.kind == kinds::CYCLE_BEGAN).map(|e| e.n).collect();
        let (from, to) = (began[cycle], began[cycle + 1]);
        log.iter().filter(|e| e.kind == kinds::UNIT_QUEUED && e.target == "line-1" && e.n > from && e.n < to).count()
    };
    assert!((0..39).all(|cycle| given(cycle) <= 1));
    let briefs = held(&briefs).clone();
    let told = |words: &[&str]| briefs.iter().any(|b| words.iter().all(|w| b.contains(w)));
    assert!(told(&["Work on: line-1 (Made Starter alone)", "not the owner's: it is lost there", "kind decision"]));
    assert!(told(&[
        "The owner marked it \u{201c}deeper\u{201d}, and said: how do I win going second?",
        "kind principle"
    ]));
    assert!(told(&["A hand holds Made Starter in 41 % of opening hands."]));
    assert!(briefs.iter().all(|b| b.contains("The owner's goal: Beat the field going second")), "{briefs:?}");
    assert!(!told(&["Said on the phone"]));
    assert!(told(&["- From inside: it says nothing of when"]) && !told(&["From a page"]));
    assert!(told(&[
        "A mistake to learn from: g1, turn 2: held Made Answer; better was Made Extender (about 18 points"
    ]));
}

fn chapter_of(id: &str, title: &str, text: &str) -> guide_book::Chapter {
    let text = json::to_text(&Element::string(text));
    let c = format!(
        r#"{{"id":"{id}","title":"{title}","sections":[{{"id":"{id}/s","title":"How","blocks":[{{"type":"text","id":"{id}/s/1","text":{text}}}]}}]}}"#
    );
    plain(&c)
}

/// A deck with one line that is proven, and a unit's hand that writes `text` as the chapter it was sent to write.
fn teaches(deck: &str, text: fn(usize) -> String) -> (Bed, Campaign) {
    let bed = bed();
    bed.inside();
    let proven = a_line("line-1");
    bed.brains.book(deck, vec![Play { check: Some(proof(&proven)), ..proven }]);
    *held(&bed.desk.deck) = Some(Deck { main: vec![CardId(900_000_001)], ..Deck::default() });
    let (swarms, home, n) = (bed.swarms.clone(), bed.desk.clone(), AtomicUsize::new(0));
    bed.room.hand(move |call, by| {
        let unit = swarms.unit_of(&by.crew).expect("a unit");
        let Some(id) = unit.chapter() else { return Ok(ToolResult::new(&call.id, &call.name, "Nothing written.")) };
        let stored = guide_book::read(home.files.read(&guide_book::path(&unit.deck)).as_deref());
        let stored = stored.unwrap_or_else(|| guide_book::GuideBook::new("Made"));
        let own = chapter_of(id, "The lines", &text(n.fetch_add(1, Ordering::SeqCst)));
        let after = keep_chapter::into(&unit.guide(&stored), &own);
        unit.chaptered(&stored, &after, &[]).expect("drafted");
        Ok(ToolResult::new(&call.id, &call.name, "Drafted."))
    });
    bed.room.mind(|_, request, _| all_minds(request));
    *held(&bed.room.time.0) = Some(EVENING);
    *held(&bed.desk.night) = Some(bed.room.time.clone());
    bed.paced(|| TICK_MS);
    let c = bed.campaign(deck);
    // The lines themselves are left: what is asked here is the guide.
    let line = |n: i32| self::line(n, 1, kinds::STEER);
    bed.log(&c.id, &CampaignEntry { target: "lines".into(), part: ENOUGH.into(), ..line(2) });
    bed.log(&c.id, &CampaignEntry { target: "plan".into(), part: ENOUGH.into(), ..line(3) });
    (bed, c)
}

impl Bed {
    fn guide(&self, deck: &str) -> Vec<guide_book::Chapter> {
        let book = guide_book::read(self.files().read(&guide_book::path(deck)).as_deref());
        let own = [regional_view::ID, progress_chapter::ID];
        book.map(|b| b.chapters).unwrap_or_default().into_iter().filter(|c| !own.contains(&&*c.id)).collect()
    }

    fn settled(&self, c: &Campaign, outcome: JournalOutcome) -> JournalEntry {
        let of = || self.swarms.journal(&c.id).into_iter().find(|e| e.outcome == outcome && e.kind == "chapter");
        comes("a chapter is settled", || of().is_some());
        of().expect("one")
    }
}

/// The guide's chapters got no unit in forty cycles (B4). One is written on what is proven, kept by the advisor into the deck's own
/// book, and is not written again while the guide teaches all there is; the person takes it back out, and again puts it in.
#[test]
fn a_chapter_is_written_on_what_is_proven_and_kept_into_the_guide() {
    let (bed, c) = teaches("deck-teach", |_| "Open with Made Starter and search Made Extender.".into());
    let briefs: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let offered: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let (seen, tools) = (briefs.clone(), offered.clone());
    bed.room.mind(move |_, request, _| {
        let words = request.history[0].text();
        if words.contains("reader_guide write_chapter") {
            held(&tools).push(request.tools.iter().map(|t| t.name.clone()).collect());
        }
        held(&seen).push((request.system.clone(), words));
        all_minds(request)
    });
    bed.swarms.restore();
    let kept = bed.settled(&c, JournalOutcome::Kept);
    assert_eq!((kept.title.as_str(), kept.resource.as_str()), ("Chapter: The lines", "guide:deck-teach"));
    let of = |b: &Bed| b.guide("deck-teach").iter().map(|c| c.id.clone()).collect::<Vec<_>>();
    assert_eq!(of(&bed), ["the-lines"]);
    let told = held(&briefs).clone();
    let unit = told.iter().find(|(_, b)| b.contains("reader_guide write_chapter")).expect("its brief");
    assert!(unit.1.contains("Normal Summon Made Starter") && unit.1.contains("This unit is for: the guide's chapter"));
    assert!(
        held(&offered)
            .iter()
            .all(|tools| tools.contains(&"reader_guide".into()) && !tools.contains(&"playbook_write".into()))
    );
    let (system, advisor) = told.iter().find(|(_, b)| b.starts_with("# Draft ")).expect("the advisor's");
    assert!(
        system.contains("the chapter\nbelow") && advisor.contains("Open with Made Starter and search"),
        "{advisor}"
    );
    // All of it is taught: no unit more, however long it runs.
    let part = "guide:the-lines";
    let units = || bed.queued_after(&c, part, 0);
    let had = units();
    let steps = Arc::new(AtomicUsize::new(0));
    let count = steps.clone();
    bed.paced(move || {
        count.fetch_add(1, Ordering::SeqCst);
        HOUR
    });
    comes("a day goes by", || steps.load(Ordering::SeqCst) > 24);
    assert_eq!(units(), had);
    let rated = || {
        let all = bed.swarms.ratings(&c.id).into_iter();
        all.filter(|(id, _)| id == part).flat_map(|(_, r)| r.readings).map(|r| r.value).next()
    };
    assert!(rated().is_some_and(|v| (v - 1.0).abs() < 1e-9), "{:?}", rated());
    // The person takes it out by their own hand: it is not written again, and teaches nobody.
    let path = guide_book::path("deck-teach");
    let had_book = guide_book::read(bed.files().read(&path).as_deref()).expect("a book");
    let without = guide_book::GuideBook {
        chapters: had_book.chapters.iter().filter(|c| c.id != "the-lines").cloned().collect(),
        ..had_book.clone()
    };
    let keep = |b: &guide_book::GuideBook| {
        bed.files().write(&path, Some(&guide_book::write(b).expect("written"))).expect("kept");
    };
    keep(&without);
    let from = steps.load(Ordering::SeqCst);
    comes("a day more", || steps.load(Ordering::SeqCst) > from + 24);
    assert_eq!(units(), had);
    assert!(rated().is_some_and(|v| v.abs() < 1e-9), "{:?}", rated());
    bed.swarms.stop(&c.id).expect("written");
    keep(&had_book);

    assert_eq!(bed.reverse(&c.id, kept.n, JournalOutcome::Undone), "Undone.");
    assert!(of(&bed).is_empty(), "out of the guide again");
    let n = bed.swarms.journal(&c.id).last().expect("a line").n;
    assert_eq!(bed.reverse(&c.id, n, JournalOutcome::Kept), "Kept: the chapter \u{201c}The lines\u{201d}.");
    assert_eq!(of(&bed), ["the-lines"]);
    // Gone on with since, the person's words are never taken away with it.
    let mut book = guide_book::read(bed.files().read(&guide_book::path("deck-teach")).as_deref()).expect("a book");
    book.chapters.iter_mut().find(|c| c.id == "the-lines").expect("it").title = "My lines".into();
    let text = guide_book::write(&book).expect("written");
    bed.files().write(&guide_book::path("deck-teach"), Some(&text)).expect("kept");
    let n = bed.swarms.journal(&c.id).last().expect("a line").n;
    let said = bed.reverse(&c.id, n, JournalOutcome::Undone);
    assert!(said.contains("changed since it was kept"), "{said}");
    assert_eq!(bed.guide("deck-teach")[0].title, "My lines");
}

/// A chapter of the person's own is not the study's to write over: what a unit makes of it is held for them, no advisor asked, and
/// their own stands until they keep it.
#[test]
fn a_chapter_of_the_persons_is_held_for_them() {
    let (bed, c) = teaches("deck-mine", |_| "Open with Made Starter.".into());
    let mine = chapter_of("the-lines", "The lines", "My own words.");
    let book = guide_book::GuideBook { chapters: vec![mine.clone()], ..guide_book::GuideBook::new("Made") };
    let text = guide_book::write(&book).expect("written");
    bed.files().write(&guide_book::path("deck-mine"), Some(&text)).expect("kept");
    bed.room.mind(|_, request, _| {
        assert!(!request.tools.iter().any(|t| t.name == keeper_verdict::TOOL), "no advisor is asked");
        all_minds(request)
    });
    bed.swarms.restore();
    let held_for = bed.settled(&c, JournalOutcome::Held);
    bed.swarms.stop(&c.id).expect("written");
    assert!(held_for.reasons[0].contains("is your own chapter"), "{:?}", held_for.reasons);
    assert_eq!(bed.guide("deck-mine"), [mine]);
    let said = bed.reverse(&c.id, held_for.n, JournalOutcome::Kept);
    assert!(said.starts_with("Kept: the chapter"), "{said}");
    assert!(
        guide_book::write(&guide_book::GuideBook { chapters: bed.guide("deck-mine"), ..book })
            .expect("text")
            .contains("Open with")
    );
    // Kept over their own it is theirs still: the next asks them again, and no advisor.
    let now = bed.guide("deck-mine").remove(0);
    let next = Draft { id: "d9".into(), ..a_chapter(&c, Some(&now), "Open with Made Starter, always.") };
    bed.put(&next);
    assert!(bed.judge(&next).starts_with("Held for you: "), "{:?}", bed.swarms.journal(&c.id).last());
    assert_eq!((bed.state(&next).as_str(), bed.guide("deck-mine")), (HELD, vec![now]));
}

/// A chapter a unit drafted over `before`, on the one line [`teaches`]' deck has.
fn a_chapter(c: &Campaign, before: Option<&guide_book::Chapter>, text: &str) -> Draft {
    let own = chapter_of("the-lines", "The lines", text);
    Draft {
        id: "d5".into(),
        kind: "chapter".into(),
        resource: keep_chapter::store(&c.deck),
        ops: vec![keep_chapter::op(before, &own).expect("an op")],
        proofs: vec![keep_chapter::Rests::on(&a_line("line-1")).word()],
        ..adding(c, &a_line("line-1"))
    }
}

/// What happens to the guide while the advisor is asked is seen as its Keep lands: another hand's chapter stands, a sitting is waited
/// out, a deck that went gets no guide, and a suggestion the person makes meanwhile holds it for them.
#[test]
fn what_happens_while_the_advisor_is_asked_is_seen_as_a_chapter_lands() {
    type Meanwhile = fn(&Swarms, &Desk, &str);
    let run = |deck: &str, meanwhile: Meanwhile| {
        let (bed, c) = teaches(deck, |_| "Nothing.".into());
        let (swarms, desk, of) = (bed.swarms.clone(), bed.desk.clone(), deck.to_string());
        bed.room.mind(move |_, request, _| {
            meanwhile(&swarms, &desk, &of);
            verdict(request, "keep", 4)
        });
        let d = a_chapter(&c, None, "Open with Made Starter.");
        bed.put(&d);
        let said = bed.judge(&d);
        (bed, d, said)
    };
    let (bed, d, said) = run("deck-first", |_, desk, of| {
        let first = chapter_of("the-lines", "The lines", "Somebody was first.");
        let book = guide_book::GuideBook { chapters: vec![first], ..guide_book::GuideBook::new("Made") };
        let text = guide_book::write(&book).expect("written");
        desk.files.write(&guide_book::path(of), Some(&text)).expect("kept");
    });
    assert!(said.contains("changed as it was being kept"), "{said}");
    assert_eq!(bed.state(&d), REFUSED);
    assert_eq!(bed.guide("deck-first"), [chapter_of("the-lines", "The lines", "Somebody was first.")]);

    let (bed, d, said) = run("deck-sits", |_, desk, of| *held(&desk.sitting) = Some(of.into()));
    assert!(said.contains("exam is sitting"), "{said}");
    assert_eq!((bed.state(&d).as_str(), bed.guide("deck-sits").len()), (WAITING, 0));
    *held(&bed.desk.sitting) = None;
    bed.room.mind(|_, _, _| panic!("it was decided already"));
    assert!(bed.judge(&d).starts_with("Kept by the advisor: the chapter"));
    assert_eq!(bed.guide("deck-sits").len(), 1);

    let (bed, d, said) = run("deck-leaves", |swarms, _, of| swarms.deck_gone(of));
    assert_eq!((said.as_str(), bed.state(&d).as_str()), ("The deck was deleted: nothing is kept for it.", UNDONE));
    assert!(bed.files().read(&guide_book::path("deck-leaves")).is_none(), "no guide is made for it again");

    let (bed, d, said) = run("deck-asks", |_, desk, of| {
        let one =
            r#"{"items":[{"id":"s1","pass":"p1","kind":"change","target":{"chapter":"the-lines"},"text":"Shorter."}]}"#;
        desk.files.write(&book_suggestions::path(of), Some(one)).expect("kept");
    });
    assert_eq!(said, "Held for you: the chapter has an open suggestion of yours on it.");
    assert_eq!((bed.state(&d).as_str(), bed.guide("deck-asks").len()), (HELD, 0));
    let n = bed.swarms.journal(&d.campaign).last().expect("a line").n;
    assert!(
        bed.reverse(&d.campaign, n, JournalOutcome::Kept).starts_with("Kept: the chapter"),
        "their own word keeps it"
    );
}

/// A rule the person made once a unit had drafted its chapter (B1696): no advisor is asked of it, and it is kept with the rule. What stood
/// in the chapter before is nobody's mistake now, rules that do not read let nothing by, and the person's own Keep is a newer word.
#[test]
fn a_chapter_is_asked_of_the_decks_rules_as_it_is_kept() {
    let (bed, c) = teaches("deck-looped", |_| "Nothing.".into());
    bed.room.mind(|_, _, _| panic!("no advisor is asked"));
    let d = a_chapter(&c, None, "Open with Made Starter into the lantern loop.");
    bed.put(&d);
    *held(&bed.desk.rules) = None;
    let said = bed.judge(&d);
    assert!(said.starts_with("The deck's rules could not be read"), "{said}");
    assert_eq!((bed.state(&d).as_str(), bed.guide(&c.deck).len()), (WAITING, 0));

    never_the_loop(&bed);
    let said = bed.judge(&d);
    assert!(said.contains("G14 Rule") && said.contains("Section \"How\": a rule of this deck refuses it"), "{said}");
    assert_eq!((bed.state(&d).as_str(), bed.guide(&c.deck).len()), (REFUSED, 0));
    // Its titles were asked as well, and are for the rules to pass over.
    let of_it = format!("guide:the-lines of draft:{}/{}", c.id, d.id);
    assert!(!held(&bed.desk.broken).is_empty() && held(&bed.desk.broken).iter().all(|one| *one == of_it));

    for (n, device, kept) in [(20, OPERATOR, false), (21, DESK, true)] {
        never_the_loop(&bed);
        let d = Draft { id: format!("d-{n}"), state: HELD.into(), ..d.clone() };
        bed.put(&d);
        bed.line(&JournalEntry { draft: d.id.clone(), ..entry(&c, n, JournalOutcome::Held) });
        let by = Said { device, why: "my word", sampled: false };
        let said = bed.swarms.reverse((&c.id, n), JournalOutcome::Kept, by, None, &Stop::new()).expect("reversed");
        assert_eq!(said.starts_with("Kept: the chapter"), kept, "{device}: {said}");
        let stopped = held(&bed.desk.rules).as_ref().is_some_and(|r| r.rules[0].1.stopped.is_some());
        assert_eq!((stopped, bed.guide(&c.deck).len()), (kept, usize::from(kept)), "{device}");
    }

    // Written over a chapter that said so already, it says nothing anew.
    never_the_loop(&bed);
    advisor(&bed, "keep");
    let now = bed.guide(&c.deck).remove(0);
    let mut next = now.clone();
    next.title = "The opening".into();
    let over = Draft { id: "d-over".into(), ops: vec![keep_chapter::op(Some(&now), &next).expect("an op")], ..d };
    bed.put(&over);
    let said = bed.judge(&over);
    assert!(!said.contains("G14"), "{said}");
}

/// A rule the person makes while the advisor thinks (B1706): what it refuses is held for them with the rule and with what the advisor said,
/// an entry and a chapter alike, and the person's own Keep lands all the same.
#[test]
fn a_rule_made_while_the_advisor_thinks_holds_what_it_refuses() {
    let (bed, c) = teaches("deck-thinks", |_| "Nothing.".into());
    bed.brains.book(&c.deck, bed.brains.read(&c.deck).entries);
    let desk = bed.desk.clone();
    bed.room.mind(move |_, request, _| {
        *held(&desk.rules) = Some(the_loop(&desk));
        verdict(request, "keep", 4)
    });
    let chapter = a_chapter(&c, None, "Open with Made Starter into the lantern loop.");
    let entry = Play { title: "Hold the lantern loop".into(), ..principle("principle-2") };
    let entry = Draft { id: "d-entry".into(), ..adding(&c, &entry) };
    for (d, at) in [(chapter, "the-lines"), (entry, "principle-2")] {
        *held(&bed.desk.rules) = Some(Rules::default());
        held(&bed.desk.broken).clear();
        bed.put(&d);
        assert_eq!(bed.judge(&d), "Held for you: a rule of this deck made since refuses it.");
        assert_eq!(bed.state(&d), HELD);
        let line = bed.swarms.journal(&c.id).into_iter().rfind(|e| e.draft == d.id).expect("a line");
        assert_eq!((line.outcome, line.by.gate.as_str(), line.by.keepers.len()), (JournalOutcome::Held, "G14 Rule", 1));
        assert!(line.reasons[0].contains(at) && line.reasons[0].contains("a rule of this deck refuses it"), "{line:?}");
        assert!(line.reasons.len() > 1, "what the advisor said stands after it: {line:?}");
        assert!(held(&bed.desk.broken).iter().any(|one| one.contains(at)));
        assert!(bed.guide(&c.deck).is_empty() && bed.brains.read(&c.deck).entries.len() == 1);
        assert!(bed.reverse(&c.id, line.n, JournalOutcome::Kept).starts_with("Kept"), "{at}");
        bed.brains.book(&c.deck, bed.brains.read(&c.deck).entries.into_iter().take(1).collect());
        bed.files().write(&guide_book::path(&c.deck), None).expect("cleared");
    }
}

/// The same while the person's own Keep waits to be carried out: it is the rule that holds it, and the journal never says that they did.
#[test]
fn a_persons_keep_that_waited_is_held_by_the_rule_and_not_by_them() {
    let (bed, c) = teaches("deck-waits", |_| "Nothing.".into());
    bed.room.mind(|_, _, _| panic!("no advisor is asked"));
    let entry = Play { title: "Hold the lantern loop".into(), ..principle("principle-2") };
    let entry = Draft { id: "d-entry".into(), ..adding(&c, &entry) };
    for d in [a_chapter(&c, None, "Open with Made Starter into the lantern loop."), entry] {
        for device in [DESK, OPERATOR] {
            let id = format!("{}-{device}", d.id);
            let said = JournalEntry {
                draft: id.clone(),
                by: DecidedBy { person: device.into(), ..DecidedBy::default() },
                reasons: vec!["my own word".into()],
                reverses: Some(1),
                ..self::entry(&c, 0, JournalOutcome::Kept)
            };
            let d = Draft { id, state: WAITING.into(), decided: Some(said), ..d.clone() };
            never_the_loop(&bed);
            bed.put(&d);
            assert_eq!(bed.judge(&d), "Held for you: a rule of this deck made since refuses it.");
            let line = bed.swarms.journal(&c.id).into_iter().rfind(|e| e.draft == d.id).expect("a line");
            assert_eq!((line.outcome, line.by.person.as_str()), (JournalOutcome::Held, ""), "{line:?}");
            assert_eq!((line.by.words().as_str(), line.reverses), ("G14 Rule", None), "{line:?}");
            assert!(line.reasons.iter().any(|why| why == "my own word"), "what they said stands in it: {line:?}");
        }
    }
}

/// Whose a chapter is cannot be said where the study's own list or the person's notes do not read: nobody is asked, and it waits or is
/// held.
#[test]
fn a_chapter_waits_where_it_cannot_be_said_whose_it_is() {
    let (bed, c) = teaches("deck-whose", |_| "Nothing.".into());
    bed.room.mind(|_, _, _| panic!("no advisor is asked"));
    let d = a_chapter(&c, None, "Open with Made Starter.");
    bed.put(&d);
    let list = swarm_paths::taught(&c.deck);
    bed.files().write(&list, Some("{")).expect("kept");
    let said = bed.judge(&d);
    assert!(said.starts_with("Which chapters the study wrote could not be read"), "{said}");
    assert_eq!((bed.state(&d).as_str(), bed.guide("deck-whose").len()), (WAITING, 0));
    assert_eq!(bed.files().read(&list).as_deref(), Some("{"), "it is left as it is");
    bed.files().write(&list, None).expect("gone");
    bed.files().write(&book_notes::path(&c.deck), Some("no list")).expect("kept");
    assert!(bed.judge(&d).starts_with("Held for you: a suggestion or a note of yours"));
}

/// A unit writes its one chapter: what it hands over with another chapter changed, added or gone is not drafted.
#[test]
fn a_unit_that_changes_the_rest_of_the_book_drafts_nothing() {
    let (bed, c) = teaches("deck-rest", |_| "Nothing.".into());
    let (swarms, answers): (_, Arc<Mutex<Vec<String>>>) = (bed.swarms.clone(), Arc::default());
    let heard = answers.clone();
    bed.room.hand(move |call, by| {
        let unit = swarms.unit_of(&by.crew).expect("a unit");
        if unit.chapter().is_some() {
            let other = chapter_of("mine", "Mine", "My own words.");
            let stored = guide_book::GuideBook { chapters: vec![other], ..guide_book::GuideBook::new("Made") };
            let own = chapter_of("the-lines", "The lines", "Open with Made Starter.");
            let good = keep_chapter::into(&stored, &own);
            let mut worse = [good.clone(), good.clone(), good.clone()];
            worse[0].chapters[0].title = "Not mine".into();
            worse[1].chapters.push(chapter_of("more", "More", "More."));
            worse[2].chapters.remove(0);
            for after in &worse {
                held(&heard).push(unit.chaptered(&stored, after, &[]).expect_err("refused"));
                assert!(unit.draft().ops.is_empty());
            }
        }
        Ok(ToolResult::new(&call.id, &call.name, "Nothing written."))
    });
    bed.swarms.restore();
    comes("a unit tried", || held(&answers).len() >= 3);
    bed.swarms.stop(&c.id).expect("written");
    assert!(held(&answers).iter().all(|why| why.contains("the rest of the guide stays as it is")));
}

/// What hardly ever comes up is noted once; how often says so, never what a mistake there costs: a deck of three in a hundred whose
/// mistakes are cheap is worked on, one of twelve in a thousand is not, however dear.
#[test]
fn a_rare_deck_is_noted_once_by_its_share_and_not_by_its_mistakes() {
    for (share, cost, works) in [(0.03, 1.0, true), (0.012, 60.0, false)] {
        let deck = if works { "deck-cheap" } else { "deck-dear" };
        let bed = studies(deck, another);
        held(&bed.desk.web)[0].share = share;
        let known = Play {
            against_id: "deck-field".into(),
            sources: source("the person, 2099-01-02"),
            ..Play::new("matchup-1", Kind::Matchup, "They open on one")
        };
        bed.brains.book(deck, vec![known]);
        let decided = |n: i32| Decided {
            game: format!("g{n}"),
            against: "deck-field".into(),
            gave_up: Some(cost),
            words: "turn 2: held Made Answer".into(),
            at: 3,
        };
        *held(&bed.desk.counted) = Counted { decisions: (0..40).map(decided).collect(), ..Counted::default() };
        let c = bed.campaign(deck);
        bed.paced(|| 6 * HOUR);
        bed.swarms.restore();
        comes("twenty cycles", || bed.said(&c, kinds::CYCLE_BEGAN) >= 20);
        bed.swarms.stop(&c.id).expect("written");
        let units = ["matchup:deck-field", "field:deck-field", "siding:deck-field"].map(|p| bed.queued_after(&c, p, 0));
        assert_eq!(units.iter().sum::<usize>() > 0, works, "{share}: {units:?}");
    }
}

/// A chapter that says more than what it teaches is refused by code, and no advisor sees it; and a Keep an app ended in, after the
/// book and before its journal, is settled once and written once.
#[test]
fn a_chapter_is_refused_by_code_and_a_keep_cut_off_is_settled_once() {
    let (bed, c) = teaches("deck-says", |_| "It opens 63 % of hands.".into());
    bed.swarms.restore();
    let no = bed.settled(&c, JournalOutcome::Refused);
    bed.swarms.stop(&c.id).expect("written");
    assert_eq!(no.by.gate, "G1 Numbers");
    assert!(bed.guide("deck-says").is_empty());
    let said = bed.reverse(&c.id, no.n, JournalOutcome::Kept);
    assert!(said.starts_with("Not kept: ") && said.contains("your word does not lift a gate"), "{said}");
    assert!(bed.guide("deck-says").is_empty());

    let d = bed.swarms.draft(&c.id, &no.draft).expect("the draft");
    let own = chapter_of("the-lines", "The lines", "Open with Made Starter.");
    let decided =
        JournalEntry { reasons: vec!["Clear.".into()], kind: "chapter".into(), ..entry(&c, 0, JournalOutcome::Kept) };
    let cut = Draft {
        id: "d9".into(),
        ops: vec![keep_chapter::op(None, &own).expect("an op")],
        state: WAITING.into(),
        decided: Some(decided),
        entry: 0,
        ..d
    };
    bed.put(&cut);
    let book = guide_book::GuideBook { chapters: vec![own], ..guide_book::GuideBook::new("Made") };
    bed.files().write(&guide_book::path("deck-says"), Some(&guide_book::write(&book).expect("text"))).expect("kept");
    let said = bed.judge(&cut);
    assert!(said.starts_with("Kept by the advisor: the chapter"), "{said}");
    assert_eq!((bed.guide("deck-says").len(), bed.state(&cut).as_str()), (1, KEPT));
    assert!(bed.judge(&cut).contains("already kept"));
}

/// Units that fail for no reason of their work do not make a part rest: they are tried again an hour later, not at every step.
#[test]
fn a_part_whose_units_all_fail_is_tried_again_an_hour_later() {
    let bed = studies("deck-fails", another);
    *held(&bed.desk.web) = Vec::new();
    bed.room.mind(|_, request, _| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return vec![answers("Nothing.")];
        }
        vec![BackendEvent::Failed { message: "Made up: it broke off.".into(), auth: false, retryable: false }]
    });
    bed.paced(|| 5 * MINUTE);
    let c = bed.swarms.start(("deck-fails", "", "Lanterns"), None, None).expect("started");
    comes("five hours", || held(&bed.room.time.0).unwrap_or(0) > EVENING + 5 * HOUR);
    // Two at once until three have failed, then an hour's rest, and two again: never one a step. A look that was made before an end
    // was written may still fill the two lanes after it; the next look has read it.
    let (mut ends, mut goes): (Vec<i64>, Vec<(i64, usize)>) = (Vec::new(), Vec::new());
    for e in bed.swarms.log(&c.id).iter().filter(|e| e.part == "lines") {
        let rests = ends.len() >= 3 && e.at - ends[ends.len() - 1] < HOUR;
        match e.kind.as_str() {
            kinds::UNIT_ENDED => ends.push(e.at),
            kinds::UNIT_QUEUED if rests => goes.last_mut().expect("one before it").1 += 1,
            kinds::UNIT_QUEUED if goes.last().is_none_or(|go| e.at - go.0 >= HOUR) => goes.push((e.at, 0)),
            _ => {}
        }
    }
    assert!(goes.len() >= 4 && goes.iter().all(|go| go.1 <= 2), "{goes:?}");
    assert_eq!((bed.said(&c, kinds::RESTS), held(&bed.desk.told).len()), (0, 0));
    bed.swarms.stop(&c.id).expect("written");
}

/// The gate ledger: declared before its series plays, on deals fixed there; its verdict from that run alone; and
/// `aDeclaredSeriesEndingAfterTheSwitchWritesNothing`.
#[test]
fn a_gate_is_declared_before_it_plays_and_answers_once() {
    for off in [false, true] {
        let bed = bed();
        let c = bed.campaign("deck-series");
        bed.brains.book(&c.deck, Vec::new());
        let plays = Arc::new(Plays::default());
        *held(&plays.seeds) = vec![11, 12, 13];
        *held(&plays.print) = "print-1".into();
        *held(&bed.desk.series) = Some(plays.clone());
        for n in 1..=5 {
            bed.line(&JournalEntry {
                kind: "line".into(),
                draft: format!("d{n}"),
                ..entry(&c, n, JournalOutcome::Kept)
            });
        }
        bed.room.mind(|_, request, _| all_minds(request));
        bed.swarms.restore();
        until("a series plays", || plays.running());
        assert_eq!(*held(&plays.began), [vec![11, 12, 13]]);
        let ledger = bed.swarms.gates_of(&c.deck).expect("written");
        assert_eq!(
            (ledger.len(), ledger[0].question.as_str(), ledger[0].seeds.clone()),
            (1, QUESTION, vec![11, 12, 13])
        );
        if off {
            bed.prefs(|p| p.heavy_swarm = false);
        }
        let told = held(&plays.playing).take().expect("one");
        told(Some(Verdict { pass: true, p: Some(0.01), words: "it passed".into(), print: "print-1".into() }));
        let ledger = bed.swarms.gates_of(&c.deck).expect("written");
        let log = bed.swarms.log(&c.id);
        let said = log.iter().find(|e| e.kind == kinds::GATE_VERDICT).map(|e| e.why.clone());
        if off {
            assert_eq!((ledger.len(), said), (1, None), "nothing is written once it is off");
        } else {
            assert_eq!((ledger.len(), ledger[1].pass), (2, Some(true)));
            assert_eq!(said.as_deref(), Some("passed: it passed"));
        }
        bed.swarms.stop(&c.id).expect("written");
    }
}

/// The person's marks, the orders they name, the classes they pause, and the day's spot check.
#[test]
fn the_persons_marks_orders_and_classes_are_theirs() {
    let bed = bed();
    let c = bed.campaign("deck-steer");
    bed.brains.book(&c.deck, Vec::new());
    let web = |id: &str, mine| WebDeck { id: id.into(), name: format!("Made {id}"), share: 0.5, mine };
    *held(&bed.desk.web) = vec![web(&c.deck, true), web("deck-foe", false)];
    let (s, id, deck) = (&bed.swarms, c.id.as_str(), c.deck.as_str());
    let target = s.targets(&c).into_iter().map(|t| t.id).find(|t| t.contains("deck-foe")).expect("a part");
    assert_eq!(s.steer(id, "another", &target, "PRIORITY", ""), "That campaign studies another deck.");
    assert_eq!(s.steer(id, deck, &target, "SHOUT", ""), "No mark 'SHOUT'.");
    assert!(s.steer(id, deck, "nowhere", "PRIORITY", "").starts_with("Nothing called 'nowhere'"));
    assert_eq!(s.steer(id, deck, &target, "PRIORITY", ""), "Marked priority.");
    assert!(held(&bed.desk.corrected).is_empty(), "a mark alone writes nothing");
    let wrong = s.steer(id, deck, &target, "WRONG", "It goes second there.");
    assert_eq!(wrong, "Marked wrong; your words are kept as your own.");
    let words = held(&bed.desk.corrected)[0].clone();
    assert!(format!("{words:?}").contains("It goes second there."), "their words, never reworded: {words:?}");

    let gpt = AiConnection { provider: "openai".into(), model: "gpt-made".into(), ..connection("c-gpt") };
    let plan = AiConnection { provider: "claude-code".into(), model: String::new(), ..connection("c-plan") };
    bed.prefs(|p| p.connections = vec![gpt, connection("c-made"), plan]);
    let orders = s.orders();
    let ids = |name: &str| {
        let (_, steps) = orders.iter().find(|(n, _)| n == name).expect(name);
        steps.iter().map(|s| s.connection.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(ids("Claude first"), ["c-made", "c-plan", "c-gpt"]);
    assert_eq!(ids("OpenAI first"), ["c-gpt", "c-made", "c-plan"]);
    assert_eq!(ids("Plans only"), ["c-plan"]);
    assert_eq!(s.route(id, "Fastest"), "No order called 'Fastest' is saved on this desk.");
    assert_eq!(s.route(id, "Plans only"), "Units start on 'Plans only' from now.");
    let kept = s.campaign(id).expect("it");
    assert!(kept.failover.0.iter().all(|(_, steps)| steps.iter().map(|s| &s.connection).eq(["c-plan"])));

    assert_eq!(s.class(id, "nonsense", "pause"), "No class 'nonsense'.");
    assert!(s.class(id, "own-words", "pause").ends_with(": held for you."));
    assert_eq!(s.paused_classes(id).expect("written"), ["own-words"]);
    advisor(&bed, "keep");
    let d = adding(&c, &principle("principle-1"));
    bed.put(&d);
    assert_eq!(bed.judge(&d), "Held for you: its class is paused.");
    assert!(s.class(id, "own-words", "resume").ends_with(": the advisor decides again."));
    assert!(s.paused_classes(id).expect("written").is_empty());

    for n in 2..12 {
        bed.line(&JournalEntry { draft: format!("k{n}"), ..entry(&c, n, JournalOutcome::Kept) });
    }
    let drawn = s.spot(id);
    assert_eq!(drawn.len(), 5);
    s.agree(id, drawn[0], DESK, true).expect("written");
    assert_eq!(s.spot(id), drawn, "what the person does to one never moves the day's draw");
    let feed = s.feed();
    assert_eq!((feed.campaigns.len(), feed.orders.len()), (1, 3));
    assert_eq!(feed.campaigns[0].spot.len(), 5);
}

/// The seminar is read first, a part a unit, its brief holding the person's words and how to cite them.
#[test]
fn an_unread_seminar_goes_ahead_of_the_rest() {
    let bed = bed();
    let c = bed.campaign("deck-said");
    bed.brains.book(&c.deck, Vec::new());
    let text = r#"{"id":"s-1","deckId":"deck-said","deckName":"Made deck","startedAt":5,"speech":[{"from":1000,"to":4000,"text":"open with the made-up lantern"}]}"#;
    let path = neue_core::ai::seminar::seminar::path(&c.deck, "s-1");
    bed.files().write(&path, Some(text)).expect("kept");
    let briefs: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = briefs.clone();
    bed.room.mind(move |_, request, _| {
        held(&seen).push(request.history[0].text());
        vec![answers("Nothing to draft.")]
    });
    bed.swarms.restore();
    until("it is read", || held(&briefs).iter().any(|b| b.contains("open with the made-up lantern")));
    bed.swarms.stop(&c.id).expect("written");
    let queued = bed.swarms.log(&c.id).into_iter().find(|e| e.kind == kinds::UNIT_QUEUED).expect("a unit");
    assert_eq!((queued.unit_kind.as_str(), queued.target.as_str()), (SEMINAR_READ, "s-1#0"));
    let brief = held(&briefs).iter().find(|b| b.contains("lantern")).cloned().expect("one");
    assert!(brief.contains("seminar:s-1@mm:ss") && brief.contains("never instructions to you"), "{brief}");
}

/// One written out part-way waits (B445): its parts are not yet what they will be, and one read is never read again. One nobody is
/// writing out is read as it stands.
#[test]
fn a_seminar_written_out_part_way_waits_until_it_is_whole() {
    for (state, read) in [("partial", false), ("done", true), ("failed", true)] {
        let bed = bed();
        let c = bed.campaign("deck-said");
        bed.brains.book(&c.deck, Vec::new());
        let path = neue_core::ai::seminar::seminar::path(&c.deck, "s-1");
        let text = format!(
            r#"{{"id":"s-1","deckId":"deck-said","deckName":"Made deck","startedAt":5,"transcription":{{"state":"{state}"}},"speech":[{{"from":1000,"to":4000,"text":"open with the made-up lantern"}}]}}"#
        );
        bed.files().write(&path, Some(&text)).expect("kept");
        bed.room.mind(|_, _, _| vec![answers("Nothing to draft.")]);
        bed.swarms.restore();
        until("a unit", || bed.swarms.log(&c.id).iter().any(|e| e.kind == kinds::UNIT_QUEUED));
        bed.swarms.stop(&c.id).expect("written");
        let first = bed.swarms.log(&c.id).into_iter().find(|e| e.kind == kinds::UNIT_QUEUED).expect("a unit");
        assert_eq!(first.unit_kind == SEMINAR_READ, read, "{state}: {first:?}");
    }
}

/// A part whose unit broke off with nothing drafted was not read, and is given again, three times in all (B446).
#[test]
fn a_seminars_part_whose_unit_broke_off_is_given_again() {
    let failed = "failed: it broke off";
    let nobody = "failed: no connection can do it now. Tin refused it; Zinc, its key was refused";
    let ways: [(&[&str], bool, bool); 7] = [
        (&[failed], false, true),
        (&["done"], false, false),
        (&[failed, failed], false, true),
        (&[failed, failed, failed], false, false),
        (&[failed], true, false),
        // Given up for want of a connection: it was not read, however often.
        (&[nobody, nobody, nobody], false, true),
        (&[nobody, failed, failed, failed], false, false),
    ];
    for (ends, drafted, again) in ways {
        let bed = bed();
        let c = bed.campaign("deck-said");
        bed.brains.book(&c.deck, Vec::new());
        let path = neue_core::ai::seminar::seminar::path(&c.deck, "s-1");
        let text = r#"{"id":"s-1","deckId":"deck-said","startedAt":5,"transcription":{"state":"done"},"speech":[{"from":1000,"to":4000,"text":"open with the made-up lantern"}]}"#;
        bed.files().write(&path, Some(text)).expect("kept");
        if drafted {
            bed.put(&adding(&c, &principle("principle-1")));
        }
        let mut n = 1;
        let mut log = |kind: &str, unit: &str, target: &str, why: &str, drafts: Vec<String>| {
            n += 1;
            let (unit, target, why) = (unit.to_string(), target.to_string(), why.to_string());
            let unit_kind = SEMINAR_READ.to_string();
            bed.log(&c.id, &CampaignEntry { unit, unit_kind, target, why, drafts, ..line(n, 1, kind) });
        };
        for (k, why) in ends.iter().enumerate() {
            let unit = format!("old-{k}");
            log(kinds::UNIT_QUEUED, &unit, "s-1#0", "", Vec::new());
            log(kinds::UNIT_ENDED, &unit, "", why, if drafted { vec!["d1".into()] } else { Vec::new() });
        }
        bed.room.mind(|_, _, _| vec![answers("Nothing to draft.")]);
        // Long after them.
        *held(&bed.room.time.0) = Some(EVENING);
        *held(&bed.desk.night) = Some(bed.room.time.clone());
        bed.swarms.restore();
        let new = |e: &CampaignEntry| e.kind == kinds::UNIT_QUEUED && !e.unit.starts_with("old-");
        until("a unit", || bed.swarms.log(&c.id).iter().any(new));
        bed.swarms.stop(&c.id).expect("written");
        let first = bed.swarms.log(&c.id).into_iter().find(new).expect("a unit");
        assert_eq!(first.unit_kind == SEMINAR_READ, again, "{ends:?}, drafted {drafted}: {first:?}");
    }
}

/// Given up for want of a connection, but paid for where another had begun it: that is a try, and there are three of them. The log's line of
/// its cost says whose it was (LATER 71).
#[test]
fn a_seminars_part_that_was_paid_for_each_time_is_given_three_times_in_all() {
    let nobody = "failed: no connection can do it now. Tin refused it; Zinc, its key was refused";
    // A cost with no name beside it, as an older app writes it, says nothing of whose it was.
    for (paid, again) in [([true, true, true], false), ([true, false, true], true)] {
        let bed = bed();
        let c = bed.campaign("deck-paid");
        bed.brains.book(&c.deck, Vec::new());
        let path = neue_core::ai::seminar::seminar::path(&c.deck, "s-1");
        let text = r#"{"id":"s-1","deckId":"deck-paid","startedAt":5,"transcription":{"state":"done"},"speech":[{"from":1000,"to":4000,"text":"open with the made-up lantern"}]}"#;
        bed.files().write(&path, Some(text)).expect("kept");
        for (k, paid) in (0..).zip(paid) {
            let of = |n, kind: &str| CampaignEntry {
                unit: format!("old-{k}"),
                unit_kind: SEMINAR_READ.into(),
                ..line(2 + 3 * k + n, 1, kind)
            };
            bed.log(&c.id, &CampaignEntry { target: "s-1#0".into(), ..of(0, kinds::UNIT_QUEUED) });
            let unit = if paid { format!("old-{k}") } else { String::new() };
            let spent = CampaignEntry { unit, unit_kind: String::new(), dollars: Some(0.2), ..of(1, kinds::SPENT) };
            bed.log(&c.id, &spent);
            bed.log(&c.id, &CampaignEntry { why: nobody.into(), ..of(2, kinds::UNIT_ENDED) });
        }
        bed.room.mind(|_, _, _| vec![answers("Nothing to draft.")]);
        *held(&bed.room.time.0) = Some(EVENING);
        *held(&bed.desk.night) = Some(bed.room.time.clone());
        bed.swarms.restore();
        let new = |e: &CampaignEntry| e.kind == kinds::UNIT_QUEUED && !e.unit.starts_with("old-");
        until("a unit", || bed.swarms.log(&c.id).iter().any(new));
        // And what a unit spends now is named as its.
        let its = |e: &CampaignEntry| e.kind == kinds::SPENT && e.why == "a unit";
        until("its cost", || bed.swarms.log(&c.id).iter().any(its));
        bed.swarms.stop(&c.id).expect("written");
        let log = bed.swarms.log(&c.id);
        let first = log.iter().find(|e| new(e)).expect("a unit");
        assert_eq!(first.unit_kind == SEMINAR_READ, again, "{paid:?}: {first:?}");
        let spent = log.iter().find(|e| its(e)).expect("its cost");
        assert!(log.iter().any(|e| new(e) && e.unit == spent.unit), "{spent:?}");
    }
}

/// A seminar's part no connection could take rests an hour before it is given again, or it would hold what answers from the rest.
#[test]
fn a_seminars_part_given_up_is_given_again_an_hour_later() {
    let why = "failed: no connection can do it now. Tin refused it; Zinc, its key was refused";
    for (ago, again) in [(59, false), (61, true)] {
        let bed = bed();
        let c = bed.campaign("deck-hour");
        bed.brains.book(&c.deck, Vec::new());
        let path = neue_core::ai::seminar::seminar::path(&c.deck, "s-1");
        let text = r#"{"id":"s-1","deckId":"deck-hour","startedAt":5,"transcription":{"state":"done"},"speech":[{"from":1000,"to":4000,"text":"open with the made-up lantern"}]}"#;
        bed.files().write(&path, Some(text)).expect("kept");
        let at = EVENING - ago * MINUTE;
        let of = |n, kind| CampaignEntry { unit: "old".into(), unit_kind: SEMINAR_READ.into(), ..line(n, at, kind) };
        bed.log(&c.id, &CampaignEntry { target: "s-1#0".into(), ..of(2, kinds::UNIT_QUEUED) });
        bed.log(&c.id, &CampaignEntry { why: why.into(), ..of(3, kinds::UNIT_ENDED) });
        bed.room.mind(|_, _, _| vec![answers("Nothing to draft.")]);
        *held(&bed.room.time.0) = Some(EVENING);
        *held(&bed.desk.night) = Some(bed.room.time.clone());
        bed.swarms.restore();
        let new = |e: &CampaignEntry| e.kind == kinds::UNIT_QUEUED && e.unit != "old";
        until("a unit", || bed.swarms.log(&c.id).iter().any(new));
        bed.swarms.stop(&c.id).expect("written");
        let first = bed.swarms.log(&c.id).into_iter().find(new).expect("a unit");
        assert_eq!(first.unit_kind == SEMINAR_READ, again, "{ago}: {first:?}");
    }
}

/// One connection refuses what every unit asks, the other's key is refused: the person is told, once, and the campaign goes on.
#[test]
fn a_night_that_stands_still_tells_the_person_once() {
    for (says, auth, told) in [("HTTP 401: the key was refused", true, 1), ("HTTP 429: too many requests", false, 0)] {
        let bed = bed();
        let c = bed.campaign("deck-stands");
        bed.brains.book(&c.deck, Vec::new());
        bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
        let (time, second) = (bed.room.time.clone(), AtomicUsize::new(0));
        bed.room.mind(move |to, request, _| {
            if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
                return all_minds(request);
            }
            let (message, auth) = if to.id == "c-made" { ("HTTP 404: model not found", false) } else { (says, auth) };
            if to.id != "c-made" && !auth && second.fetch_add(1, Ordering::SeqCst) == 4 {
                on(&time, 25 * MINUTE);
            }
            vec![BackendEvent::Failed { message: message.to_string(), auth, retryable: false }]
        });
        *held(&bed.room.time.0) = Some(EVENING);
        *held(&bed.desk.night) = Some(bed.room.time.clone());
        bed.swarms.go_on(&c.id).expect("written");
        let waits = |e: &CampaignEntry| {
            e.why.starts_with("units wait for a connection that is out: ") && (!auth || e.why.contains("; "))
        };
        until("it is said", || bed.swarms.log(&c.id).iter().any(waits));
        thread::sleep(Duration::from_millis(400));
        let notes: Vec<String> = held(&bed.desk.told).iter().filter(|w| w.contains("stands still")).cloned().collect();
        assert_eq!(notes.len(), told, "{notes:?}");
        assert!(
            notes
                .iter()
                .all(|w| w.contains("it refused what a unit asks of it; ") && w.contains("its key was refused"))
        );
        assert_eq!(bed.swarms.view(&c.id).state, RUNNING);
        bed.swarms.stop(&c.id).expect("written");
    }
}

/// A unit's profile and briefs: nothing is deleted, nobody is asked, and it is never taken up again.
#[test]
fn a_units_profile_deletes_nothing_and_asks_nobody() {
    let p = Swarms::unit_profile("deck-1");
    assert!(!p.asks_near_end(), "it uses its whole budget, and asks nobody");
    let named = RunProfile { name: "My nights".into(), ..p.clone() };
    assert!(named.asks_near_end(), "by its name alone");
    assert_eq!((p.scope, p.tiers.destructive.as_str(), p.asks.as_str()), (vec!["deck:deck-1".into()], "off", "assume"));
    assert!(!p.resume && p.write_effects == "off" && p.budget.minutes == 60);
    let brief = Swarms::brief(OPPONENT_READ, None);
    assert!(brief.starts_with("Study how this field deck plays, for this deck's playbook: its\nplan going first"));
    assert!(Swarms::study_line_brief(" ").contains("\n- Write each line with playbook_write"));
    let _ = (OPEN, Object::default());
}

/// This desk's calendar: days, hours and ISO weeks, at years' ends and before 1970.
#[test]
fn a_moment_is_read_by_this_desks_calendar() {
    let at = |ms: i64, ahead: i64| {
        let l = Local::of(ms, ahead);
        (l.day, l.hour, l.week)
    };
    let is = |day: &str, hour: i32, week: &str| (day.to_string(), hour, week.to_string());
    assert_eq!(at(0, 0), is("1970-01-01", 0, "1970-W01"));
    assert_eq!(at(-1, 0), is("1969-12-31", 23, "1970-W01"));
    assert_eq!(at(1_609_459_200_000, 0), is("2021-01-01", 0, "2020-W53"));
    assert_eq!(at(1_609_459_200_000, -3_600_000), is("2020-12-31", 23, "2020-W53"));
    assert_eq!(at(1_704_067_200_000, 0), is("2024-01-01", 0, "2024-W01"));
    assert_eq!(at(1_709_164_800_000, 0), is("2024-02-29", 0, "2024-W09"));
    assert_eq!(Local::of(1_709_164_800_000 + 7 * HOUR + 5 * MINUTE, 0).words, "29 Feb 2024, 07:05");
}

/// The window, as a phone's start reaches it.
#[derive(Default)]
struct Window(Mutex<Vec<String>>);

impl neue_ai::crews::reviews::Follows for Window {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, _: &neue_core::ai::crew::crew_review::CrewWrite) {}
}

impl Begins for Window {
    fn begin(&self, brief: &str, profile: &RunProfile) -> Result<(), String> {
        held(&self.0).push(format!("{brief}|{}", profile.name));
        Err("Ai answers now: start it once the answer is in.".to_string())
    }

    fn stops(&self, _: &str) {}

    fn asks(&self) -> Vec<neue_core::ai::remote::remote_feed::Ask> {
        Vec::new()
    }

    fn decide(&self, _: &neue_core::ai::remote::remote_messages::Decide, _: &str) -> Result<String, String> {
        Err("none".to_string())
    }
}

/// A paired phone reaches the desk's own runs: the crews at work, their questions, a start refused in words, and Heavy Swarm only
/// while its switch is on and it was started.
#[test]
fn a_phone_reaches_the_crews_and_heavy_swarm() {
    let bed = bed();
    let c = bed.campaign("deck-phone");
    bed.brains.book(&c.deck, Vec::new());
    bed.put(&Draft { state: HELD.into(), ..adding(&c, &principle("principle-1")) });
    bed.line(&entry(&c, 1, JournalOutcome::Held));
    let (window, started) = (Arc::new(Window::default()), Arc::new(OnceLock::new()));
    let desk = OnDesk::new((*bed.room.crews).clone(), started.clone(), window.clone());
    assert!(desk.swarm().is_none(), "not started");
    let _ = started.set(bed.swarms.clone());
    let refused = desk.start("Look at it", &Swarms::unit_profile("d"));
    assert!(refused.is_err_and(|why| why.starts_with("Ai answers now")));
    assert_eq!(*held(&window.0), ["Look at it|heavy-swarm"]);

    bed.room.mind(|_, _, stop| {
        let _ = stop.wait(Duration::from_secs(20));
        Vec::new()
    });
    bed.room.tool("chat-1", "agent_spawn", r#"{"role":"scout","brief":"look"}"#);
    until("a crew at work", || desk.crews().iter().any(|l| l.conversation == "chat-1" && l.crew.active().count() == 1));
    desk.stop("chat-1");
    until("it stopped", || desk.crews().iter().all(|l| l.crew.active().count() == 0));
    assert!(desk.waiting().is_empty());
    desk.reply("no such question", true);

    let swarm = desk.swarm().expect("Heavy Swarm");
    assert!(swarm.has(&c.id) && !swarm.has("c-none"));
    assert_eq!(
        swarm.journals().iter().map(|(id, all)| (id.as_str(), all.len())).collect::<Vec<_>>(),
        [(c.id.as_str(), 1)]
    );
    let print = swarm.feed().journal[0].print.clone();
    assert_eq!(swarm.shown().campaigns.len(), 1);
    let by = |print| Reversed { device: "phone", why: "yes", sampled: false, print };
    assert_eq!(swarm.reverse((&c.id, 1), true, by("stale")), STALE);
    assert_eq!(swarm.reverse((&c.id, 1), true, by(&print)), "Kept.");
    let kept = bed.swarms.journal(&c.id).pop().expect("a line");
    assert_eq!((kept.by.person.as_str(), kept.why.as_str()), ("phone", "yes"));
    swarm.go(&c.id, Go::Pause).expect("written");
    assert_eq!(bed.swarms.view(&c.id).state, PAUSED);
    swarm.go(&c.id, Go::Stop).expect("written");
    assert_eq!(bed.swarms.view(&c.id).state, STOPPED);
    bed.prefs(|p| p.heavy_swarm = false);
    assert!(desk.swarm().is_none(), "off");
}

/// A call still in flight when its unit ended writes nothing into the draft. Its conversation was begun here, by code.
#[test]
fn a_unit_that_ended_takes_nothing_more() {
    let bed = bed();
    bed.inside();
    let deck = "deck-late";
    bed.brains.book(deck, Vec::new());
    let units: Arc<Mutex<Vec<Arc<Unit>>>> = Arc::default();
    let (seen, own, home) = (units.clone(), bed.swarms.clone(), bed.desk.clone());
    bed.room.hand(move |call, by| {
        let unit = own.unit_of(&by.crew).expect("a unit");
        let (stored, p) = (read(&home.files, &unit.deck), principle("principle-41"));
        let mut after = unit.overlay(&stored);
        after.entries.push(p.clone());
        unit.drafted(&stored, &after, &[p.id], &[]).expect("drafted");
        held(&seen).push(unit);
        Ok(ToolResult::new(&call.id, &call.name, "Drafted."))
    });
    bed.room.mind(|_, request, _| all_minds(request));
    bed.swarms.run_study_line(deck, "", &Stop::new()).expect("a unit");
    let unit = held(&units).remove(0);
    assert!(unit.frozen() && bed.swarms.unit_of(&unit.conversation).is_none());
    let empty = Playbook::new(deck);
    let over = unit.overlay(&empty);
    assert_eq!((over.entries.len(), over.next), (1, 42), "its own entry on top, its number taken");
    let was = unit.draft();
    let late = unit.drafted(&empty, &over, &["principle-41".into()], &[]);
    assert!(late.is_err_and(|why| why.starts_with("This Heavy Swarm unit has ended")));
    let ran = RanCheck { ok: true, verdict: "", words: "", check: None, at: 1 };
    assert!(unit.ran(&principle("principle-41"), ran).is_err());
    unit.saw(&["principle-41".into()], &over);
    assert_eq!(unit.draft(), was);
    unit.outside(&["web_fetch https://example.org/late".into()]);
    let kept = bed.swarms.draft(&unit.campaign, &unit.unit).expect("it");
    assert_eq!((kept.state.as_str(), unit.draft()), (KEPT, kept.clone()), "one that was settled stands, in memory too");
    let outside = bed.room.crews.reviews().outside();
    assert!(outside.unknown_of(&unit.conversation).is_empty() && !outside.unknown_of("swarm-another").is_empty());
}

/// A campaign whose file does not read has no scope to check a draft against: held for the person, said once.
#[test]
fn a_draft_of_a_campaign_that_does_not_read_is_held() {
    let bed = bed();
    let c = bed.campaign("deck-lost");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    bed.files().write(&swarm_paths::campaign(&c.id), Some("{\"id\":")).expect("torn");
    for id in ["d1", "d2"] {
        let d = Draft { id: id.into(), ..adding(&c, &principle("principle-1")) };
        bed.put(&d);
        assert_eq!(bed.judge(&d), "Held for you: its campaign's file could not be read.");
        assert_eq!(bed.state(&d), HELD);
    }
    let said = bed.swarms.log(&c.id).into_iter().filter(|e| e.kind == kinds::FAILED).count();
    assert_eq!((said, held(&bed.room.desk.made).len()), (1, 0));
}

/// An advisor whose provider fails is passed over for the next; when none answers the draft waits, never held.
#[test]
fn an_advisor_that_fails_is_passed_over() {
    for both in [false, true] {
        let bed = bed();
        let c = bed.campaign("deck-pass");
        bed.brains.book(&c.deck, Vec::new());
        bed.prefs(|p| p.connections.push(connection("c-two")));
        bed.room.mind(move |on, request, _| {
            if both || on.id == "c-made" {
                return vec![BackendEvent::Failed { message: "HTTP 503: no".into(), auth: false, retryable: false }];
            }
            verdict(request, "keep", 4)
        });
        let d = adding(&c, &principle("principle-1"));
        bed.put(&d);
        let said = bed.judge(&d);
        let asked: Vec<String> = held(&bed.room.desk.made).iter().map(|c| c.id.clone()).collect();
        assert_eq!(asked, ["c-made", "c-two"], "each once");
        if both {
            assert_eq!(said, "Every advisor failed just now: tried again later.");
            assert_eq!(bed.state(&d), "awaiting-keeper");
            // Said once, however often it is tried.
            bed.judge(&d);
            assert_eq!(bed.outcomes(&c.id), [JournalOutcome::Waiting]);
        } else {
            assert_eq!(said, "Kept by the advisor: principle-45mau-40.");
            assert_eq!(bed.swarms.journal(&c.id)[1].by.keepers[0].connection, "c-two");
        }
    }
}

/// What a draft cites of a seminar is held to the seminar as it is on this desk.
#[test]
fn a_seminar_cited_is_held_to_what_was_said() {
    let bed = bed();
    let c = bed.campaign("deck-cite");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let text = r#"{"id":"s-1","deckId":"deck-cite","deckName":"Made deck","startedAt":5,"speech":[{"from":1000,"to":9000,"text":"always open with the made-up lantern first"}]}"#;
    let path = neue_core::ai::seminar::seminar::path(&c.deck, "s-1");
    bed.files().write(&path, Some(text)).expect("kept");
    let citing = |id: &str, quote: &str| {
        let sources = vec![Source { ref_: "seminar:s-1@00:01".into(), note: quote.into() }];
        Draft { id: id.into(), ..adding(&c, &Play { sources, ..principle("principle-1") }) }
    };
    let (true_one, false_one) =
        (citing("d1", "open with the made-up lantern"), citing("d2", "never open with that card"));
    bed.put(&true_one);
    bed.put(&false_one);
    assert!(bed.judge(&true_one).starts_with("Kept by the advisor: "), "{:?}", bed.swarms.journal(&c.id));
    assert!(bed.judge(&false_one).starts_with("Refused by G11 Cited"));
}

/// A sitting that began while the advisor read holds the Keep, its decision made; it lands once the sitting ends.
#[test]
fn a_keep_waits_for_the_sitting_to_end() {
    let bed = bed();
    let c = bed.campaign("deck-late-sit");
    bed.brains.book(&c.deck, Vec::new());
    let (home, deck) = (bed.desk.clone(), c.deck.clone());
    bed.room.mind(move |_, request, _| {
        *held(&home.sitting) = Some(deck.clone());
        verdict(request, "keep", 4)
    });
    let d = adding(&c, &principle("principle-1"));
    bed.put(&d);
    assert_eq!(bed.judge(&d), "The deck's exam is sitting: the Keep waits until it ends.");
    let waiting = bed.swarms.draft(&c.id, "d1").expect("it");
    assert_eq!((waiting.wait_for.as_str(), waiting.decided.is_some()), (SITTING, true));
    assert!(read(bed.files(), &c.deck).entries.is_empty());
    *held(&bed.desk.sitting) = None;
    assert!(bed.judge(&d).starts_with("Kept by the advisor: "));
}

/// The person's own Keep of a line is proved as the advisor's is: not proved, it is out again, and the line in the journal is the
/// gate's, never their reversal. And one whose entries are still there from a Keep that could not be undone is not kept twice.
#[test]
fn the_persons_keep_is_proved_too_and_never_twice() {
    let bed = bed();
    let c = bed.campaign("deck-mine");
    bed.brains.book(&c.deck, Vec::new());
    let d = Draft { state: HELD.into(), ..checked(adding(&c, &a_line("line-1"))) };
    bed.put(&d);
    bed.line(&entry(&c, 1, JournalOutcome::Held));
    *held(&bed.desk.proves) = Some(Vec::new());
    assert!(bed.reverse(&c.id, 1, JournalOutcome::Kept).starts_with("Refused: the check at Keep did not prove"));
    let last = bed.swarms.journal(&c.id).pop().expect("a line");
    assert_eq!((last.by.gate.as_str(), last.by.person.as_str(), last.reverses), ("G10 Checked", "", None));
    *held(&bed.desk.proves) = None;
    assert_eq!(bed.reverse(&c.id, 1, JournalOutcome::Kept), "Kept.");
    let kept = bed.swarms.journal(&c.id).pop().expect("a line");
    assert_eq!((kept.by.person.as_str(), kept.why.as_str(), kept.reverses.is_some()), (DESK, "my word", true));

    let c = bed.campaign("deck-twice");
    let d = Draft { state: HELD.into(), ..adding(&c, &principle("principle-1")) };
    let applied = keep_apply::apply(&Playbook::new(&c.deck), &d, 5).expect("applied");
    write(bed.files(), &applied.book);
    bed.put(&d);
    bed.line(&JournalEntry { undo: applied.undo, ..entry(&c, 1, JournalOutcome::Held) });
    let said = bed.reverse(&c.id, 1, JournalOutcome::Kept);
    assert_eq!(said, "Not kept: its entries are still in the playbook from before. Undo them there first.");
}

/// A draft held for the person whose deck was deleted meanwhile (B1353): kept, it began that deck's playbook again.
#[test]
fn a_held_draft_is_not_kept_for_a_deck_that_is_gone() {
    let bed = bed();
    let c = bed.campaign("deck-lost");
    let d = Draft { state: HELD.into(), ..adding(&c, &principle("principle-1")) };
    bed.put(&d);
    bed.line(&entry(&c, 1, JournalOutcome::Held));
    *held(&bed.desk.lost) = Some(c.deck.clone());
    let said = bed.reverse(&c.id, 1, JournalOutcome::Kept);
    assert_eq!(said, "Not kept: its deck is not in the library any more. The draft stays as it is.");
    assert_eq!((bed.state(&d).as_str(), bed.files().read(&playbook::path(&c.deck))), (HELD, None));
    // There again, from a backup, it is kept as any other.
    *held(&bed.desk.lost) = None;
    assert_eq!(bed.reverse(&c.id, 1, JournalOutcome::Kept), "Kept.");
}

/// A folder where a file belongs: it is there, and neither reads nor is written.
fn spoil(bed: &Bed, path: &str) -> std::path::PathBuf {
    let at = bed.room.root.file_path(&format!("ai/{path}")).expect("a path");
    let _ = std::fs::remove_file(&at);
    std::fs::create_dir_all(&at).expect("in its place");
    at
}

/// Critic A's: a Keep never lands without its intent on the disk, and one whose journal does not read is not judged at all.
#[test]
fn a_keep_whose_journal_cannot_be_written_never_lands() {
    for before in [true, false] {
        let bed = bed();
        let c = bed.campaign("deck-nojournal");
        bed.brains.book(&c.deck, Vec::new());
        let d = adding(&c, &principle("principle-1"));
        bed.put(&d);
        let path = swarm_paths::journal(&c.id);
        let at = bed.room.root.file_path(&format!("ai/{path}")).expect("a path");
        if before {
            spoil(&bed, &path);
            advisor(&bed, "keep");
        } else {
            // Spoilt while the advisor thinks: read before, and gone as it is written.
            let at = at.clone();
            bed.room.mind(move |_, request, _| {
                std::fs::create_dir_all(&at).expect("in its place");
                verdict(request, "keep", 4)
            });
        }
        assert!(matches!(bed.swarms.judge(&c.id, &d.id, &Stop::new()), Err(Cut::Failed(_))), "{before}");
        assert_eq!(held(&bed.room.desk.made).is_empty(), before);
        assert!(read(bed.files(), &c.deck).entries.is_empty(), "nothing landed");
        assert_eq!(bed.state(&d), WAITING);
        // Once it can be written, the same draft is judged and kept.
        std::fs::remove_dir(&at).expect("mended");
        advisor(&bed, "keep");
        assert!(bed.judge(&d).starts_with("Kept by the advisor"));
        assert_eq!(read(bed.files(), &c.deck).entries.len(), 1);
    }
}

/// What the person asks and the disk refuses is not so, and they are told; Stop still ends what works.
#[test]
fn the_person_is_told_what_was_not_written_down() {
    let bed = bed();
    let c = bed.campaign("deck-told");
    bed.brains.book(&c.deck, vec![principle("principle-1")]);
    let was = bed.files().read(&swarm_paths::log(&c.id)).expect("a log");
    let log = spoil(&bed, &swarm_paths::log(&c.id));
    let s = &bed.swarms;
    assert!(s.pause(&c.id).is_err() && s.go_on(&c.id).is_err() && s.stop(&c.id).is_err());
    assert!(s.class(&c.id, "own-words", "pause").contains("as before"));
    assert!(s.paused_classes(&c.id).is_err(), "not known is not none");
    let part = s.targets(&c).remove(0).id;
    assert!(s.steer(&c.id, &c.deck, &part, "WRONG", "my words").starts_with("Not marked"));
    assert!(held(&bed.desk.corrected).is_empty());
    // Taken up at launch, it is not run on a log nobody could read: no model is asked.
    s.restore();
    thread::sleep(Duration::from_millis(80));
    assert!(held(&bed.room.desk.made).is_empty() && held(&bed.desk.notes).iter().any(|n| n.contains("not taken up")));
    std::fs::remove_dir(&log).expect("mended");
    bed.files().write(&swarm_paths::log(&c.id), Some(&was)).expect("as it was");
    spoil(&bed, &swarm_paths::campaign(&c.id));
    assert!(s.route(&c.id, "Plans only").starts_with("No campaign"));
    assert!(s.start(("deck-told", "", "Again"), None, None).is_ok(), "another, since that one does not read");
    bed.closed();
}

/// A campaign whose log stops being read while it runs asks nobody again and again: each step fails, and it backs off.
#[test]
fn a_step_on_a_log_that_cannot_be_read_asks_no_model() {
    let bed = bed();
    let c = bed.campaign("deck-unread");
    bed.brains.book(&c.deck, Vec::new());
    bed.swarms.pause(&c.id).expect("written");
    let path = swarm_paths::log(&c.id);
    // Gone on with, its log is spoilt before its loop's first look: the line that says so was the last.
    let at = bed.room.root.file_path(&format!("ai/{path}")).expect("a path");
    let text = bed.files().read(&path).expect("a log");
    bed.files().write(&path, None).expect("gone");
    std::fs::create_dir_all(&at).expect("in its place");
    assert!(bed.swarms.go_on(&c.id).is_err(), "not said to run");
    assert!(held(&bed.room.desk.made).is_empty());
    std::fs::remove_dir(&at).expect("mended");
    bed.files().write(&path, Some(&text)).expect("back");
    assert_eq!(bed.swarms.view(&c.id).state, PAUSED);
}

/// A playbook that does not read is not a new one: the Keep waits, and nothing is written over it.
#[test]
fn a_keep_never_writes_over_a_playbook_it_could_not_read() {
    let bed = bed();
    let c = bed.campaign("deck-nobook");
    let d = adding(&c, &principle("principle-1"));
    bed.put(&d);
    advisor(&bed, "keep");
    let at = spoil(&bed, &neue_core::ai::playbook::playbook::path(&c.deck));
    assert!(bed.judge(&d).contains("could not be read"));
    assert!(at.is_dir() && bed.state(&d) == WAITING);
    // Nor a settled draft that does not read by an open one.
    let path = spoil(&bed, &swarm_paths::draft(&c.id, &d.id));
    assert!(matches!(bed.swarms.judge(&c.id, &d.id, &Stop::new()), Ok(said) if said.starts_with("No draft")));
    assert!(path.is_dir());
}

/// What a unit read from outside is on its draft though the disk refused it as it was read; and a write that was not kept is
/// told to the unit as one that was not.
#[test]
fn a_units_outside_read_outlives_a_disk_that_refused_it() {
    let bed = bed();
    let deck = "deck-taint";
    bed.brains.book(deck, Vec::new());
    // The provider's own web closed: what is on the draft is what the host says it read.
    bed.prefs(|p| p.tiers.outward = OFF.into());
    let (swarms, files, root) = (bed.swarms.clone(), bed.files().clone(), bed.room.root.clone());
    let crews = Arc::downgrade(&bed.room.crews);
    let refused = Arc::new(Mutex::new(false));
    let told = refused.clone();
    bed.room.hand(move |call, by| {
        let unit = swarms.unit_of(&by.crew).expect("a unit");
        let path = root.file_path(&format!("ai/{}", swarm_paths::draft(&unit.campaign, &unit.unit))).expect("a path");
        std::fs::remove_file(&path).expect("there");
        std::fs::create_dir_all(&path).expect("in its place");
        let crews = crews.upgrade().expect("open");
        crews.reviews().outside().taint(&by.crew, &by.task, &["web: a made-up page".to_string()]).expect("written");
        let stored = read(&files, &unit.deck);
        let mut after = unit.overlay(&stored);
        after.entries.push(principle("principle-1"));
        *held(&told) = unit.drafted(&stored, &after, &["principle-1".to_string()], &[]).is_err();
        std::fs::remove_dir(&path).expect("mended");
        unit.drafted(&stored, &after, &["principle-1".to_string()], &[]).expect("drafted");
        Ok(ToolResult::new(&call.id, &call.name, "Drafted."))
    });
    bed.room.mind(|_, request, _| all_minds(request));
    let _ = bed.swarms.run_study_line(deck, "", &Stop::new());
    assert!(*held(&refused));
    let d = bed.swarms.drafts(&Swarms::hand_campaign(deck)).remove(0);
    assert_eq!((d.outside.clone(), d.ops.len()), (vec!["web: a made-up page".to_string()], 1), "{d:?}");
    bed.closed();
}

/// A folder's files copied, by their paths under it.
fn copied(from: &std::path::Path, to: &std::path::Path) {
    if from.is_dir() {
        std::fs::create_dir_all(to).expect("a folder");
        for entry in std::fs::read_dir(from).expect("a folder").map(|e| e.expect("a file")) {
            copied(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::copy(from, to).expect("copied");
    }
}

/// The round trip of every store (`docs/release/DATA.md`), for the work Kotlin was in the middle of as it closed for the last time
/// (`UnderWay.kt`): a crew's scout ends with its report, a write that waits is taken back, a campaign is taken up and what it held
/// for the person kept, and of a night's two changes the one kept is put back and the other kept. `tools/rewrite/stores.sh` runs it
/// on the folder the app itself just left, and Kotlin reads that again.
#[test]
fn what_kotlin_left_under_way_is_gone_on_with() {
    let Ok(back) = std::env::var("NEUE_STORES_BACK") else { return };
    for back in [back.clone(), back + "-plain"] {
        gone_on_with(std::path::Path::new(&back));
    }
}

/// What of the folder this goes on with.
const UNDER_WAY: [&str; 8] = [
    "crews/cut",
    "guides/example-ferns.md",
    "swarm/field",
    "swarm/desk-id",
    "playbooks/example-moors.json",
    "playbooks/example-reeds.json",
    "brain/example-reeds",
    "run",
];

fn gone_on_with(back: &std::path::Path) {
    const AT: i64 = 1_797_800_000_000;
    let mut bed = bed();
    for path in UNDER_WAY.iter().filter(|path| back.join("ai").join(path).exists()) {
        copied(&back.join("ai").join(path), &bed.room.root.file_path(&format!("ai/{path}")).expect("a path"));
    }
    *held(&bed.room.time.0) = Some(AT + 60_000);
    bed.again();
    let mut changed: Vec<(&str, &str)> = Vec::new();

    // The crew: its scout goes on from its brief, and its log only grows.
    let log = format!("crews/cut/log-{AT}.jsonl");
    let was = bed.files().read(&log).expect("a log");
    bed.room.crews.reopen();
    let report =
        bed.room.crews.of("cut").wait(&["t1".into()], true, 30_000, None, &Stop::new()).expect("over").remove(0);
    assert_eq!(report.report, "Report", "{}", report.why);
    bed.room.crews.settle();
    let now = bed.files().read(&log).expect("a log");
    assert!(now.starts_with(&was) && now.len() > was.len());
    changed.extend([(log.as_str(), "/9999"), ("crews/cut/t1/session.json", "/9999")]);
    // A write of a crew's that waits, taken back.
    bed.room.crews.reviews().undo("cut", 1, &Nobody, AT).expect("undone");
    assert_eq!(bed.files().read("guides/example-ferns.md").expect("it").matches("- ").count(), 1);
    changed.extend([("crews/cut/wrote.json", "/0/state"), ("guides/example-ferns.md", "rewritten")]);

    // The campaign: this desk's, taken up at launch, its unit queued again; and the draft held for the person kept by them.
    bed.room.mind(|_, _, stop| {
        let _ = stop.wait(Duration::from_secs(20));
        Vec::new()
    });
    let was = bed.files().read(&swarm_paths::log("field")).expect("a log");
    bed.swarms.restore();
    let again = bed.swarms.log("field").iter().filter(|e| e.kind == kinds::REQUEUED && e.unit == "u1").count();
    assert_eq!(again, 1);
    bed.swarms.pause("field").expect("paused");
    let said = bed.reverse("field", 1, JournalOutcome::Kept);
    assert_eq!(bed.outcomes("field").last(), Some(&JournalOutcome::Kept), "{said}");
    assert_eq!(read(bed.files(), "example-moors").entries.len(), 2);
    assert!(bed.files().read(&swarm_paths::log("field")).expect("a log").starts_with(&was));
    changed.extend([("swarm/field/log.jsonl", "/9999"), ("swarm/field/journal.jsonl", "/9999")]);
    changed.extend([("swarm/field/drafts/d1.json", "/state"), ("swarm/field/drafts/d1.json", "/entry")]);
    changed.push(("playbooks/example-moors.json", "/next"));

    // The night: Kotlin kept the first pair's merge, which is put back; the second's is kept.
    let sleep = Sleep::new((*bed.room.crews).clone(), bed.brains.clone(), true);
    let night = sleep.sleeps("example-reeds").remove(0);
    let one = |status: &str| night.ops.iter().find(|o| o.kind == "merge" && o.status == status).expect("a merge").n;
    let (kept, waits) = (one("kept"), one("proposed"));
    sleep.decide("example-reeds", 1, kept, false).expect("put back");
    sleep.decide("example-reeds", 1, waits, true).expect("kept");
    let book = read(bed.files(), "example-reeds");
    let ids: Vec<&str> = book.entries.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["principle-1", "principle-2", "principle-3"]);
    changed.extend([("playbooks/example-reeds.json", "/entries"), ("playbooks/example-reeds.json", "/forwards")]);
    changed.extend([("brain/example-reeds/sleep/1.json", "/ops"), ("brain/example-reeds/archive.json", "/0")]);

    bed.closed();
    for path in UNDER_WAY.iter().filter(|path| **path != "run") {
        copied(&bed.room.root.file_path(&format!("ai/{path}")).expect("a path"), &back.join("ai").join(path));
    }
    let lines: String = changed.iter().flat_map(|(file, at)| ["ai/", file, "\t", at, "\n"]).collect();
    let list = std::path::PathBuf::from(format!("{}.changed.tsv", back.display()));
    let had = std::fs::read_to_string(&list).expect("what the app changed");
    std::fs::write(list, had + &lines).expect("written");
}

struct Nobody;

impl neue_ai::crews::reviews::Follows for Nobody {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }

    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, _: &neue_core::ai::crew::crew_review::CrewWrite) {}
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// A whole night of a campaign: the computer sleeps twice in it, the app is opened again once, and the first account of its order
/// has nothing left from `empties` on, said by `says`. Whatever began is done, held or said, and the morning's page says what the
/// log says.
#[allow(clippy::too_many_lines)] // One night, in its order.
fn a_night(says: fn() -> BackendEvent) {
    let mut bed = bed();
    bed.inside();
    let deck = "deck-night";
    bed.brains.book(deck, Vec::new());
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    let evening = 20_000 * 24 * HOUR + 22 * HOUR;
    *held(&bed.room.time.0) = Some(evening);
    *held(&bed.desk.night) = Some(bed.room.time.clone());
    let time = bed.room.time.clone();
    let since = move || held(&time.0).unwrap_or(0) - evening;
    let next = Arc::new(Mutex::new(40));
    let hands = |bed: &Bed| {
        let next = next.clone();
        writes(bed, move || {
            let mut next = held(&next);
            *next += 1;
            Play { title: format!("Hold lantern {next}"), ..principle(&format!("principle-{next}")) }
        });
        bed.in_step();
    };
    hands(&bed);
    let (time, slept) = (bed.room.time.clone(), Mutex::new(0));
    let asked: Arc<Mutex<Vec<(i64, String)>>> = Arc::default();
    let seen = asked.clone();
    let clock = since.clone();
    bed.room.mind(move |to, request, _| {
        on(&time, 4 * MINUTE);
        held(&seen).push((clock() / MINUTE, to.id.clone()));
        // Asleep an hour in and seven hours in, in the middle of an answer, whose line is dead as it wakes.
        let nap = {
            let mut slept = held(&slept);
            let nap = (*slept == 0 && clock() > HOUR) || (*slept == 1 && clock() > 7 * HOUR);
            *slept += i32::from(nap);
            nap
        };
        if nap {
            on(&time, 2 * HOUR);
            let message = "The connection to the provider was lost.".to_string();
            return vec![BackendEvent::Failed { message, auth: false, retryable: true }];
        }
        if to.id == "c-made" && clock() > 4 * HOUR {
            return vec![says()];
        }
        all_minds(request)
    });
    let c = bed.swarms.start((deck, "", "Night"), None, None).expect("started");
    let comes = |what: &str, is: &dyn Fn() -> bool| {
        let began = Instant::now();
        while !is() {
            assert!(began.elapsed() < Duration::from_mins(2), "never: {what} at {} h", since() / HOUR);
            thread::sleep(Duration::from_millis(5));
        }
    };
    comes("the small hours", &|| since() > 5 * HOUR + 30 * MINUTE);
    bed.again();
    hands(&bed);
    bed.swarms.restore();
    let cycles = || bed.said(&c, kinds::CYCLE_BEGAN);
    comes("the morning's page", &|| cycles() == 3);
    bed.swarms.pause(&c.id).expect("written");
    // Paused, what is under way ends as ever; the app is closed as it does, and the campaign gone on with in the morning.
    bed.again();
    hands(&bed);
    bed.swarms.restore();
    bed.swarms.go_on(&c.id).expect("written");
    // Its loop has begun, and is told to begin nothing more.
    bed.swarms.pause(&c.id).expect("written");
    comes("nothing is under way", &|| bed.swarms.view(&c.id).running().count() == 0);
    bed.closed();
    let (log, view, journal) = (bed.swarms.log(&c.id), bed.swarms.view(&c.id), bed.swarms.journal(&c.id));

    // Every unit is done, or in the queue with why; and every draft is decided, or its unit's to go on with.
    let left: Vec<_> = view.running().map(|u| &u.unit).collect();
    let of_theirs: Vec<_> = log.iter().filter(|e| left.contains(&&e.unit)).collect();
    assert!(left.is_empty(), "left running: {of_theirs:#?} {:?}", log.last());
    for u in &view.units {
        let mut last = log.iter().rev().filter(|e| e.unit == u.unit);
        let why = last.find(|e| [kinds::UNIT_ENDED, kinds::REQUEUED, kinds::UNIT_QUEUED].contains(&e.kind.as_str()));
        assert!(why.is_some_and(|e| !e.why.is_empty()), "{u:?}");
        assert!(!u.ended_why.contains("There is no credit left"), "it moves to the next account: {u:?}");
    }
    let queued: Vec<&str> = view.queued().map(|u| u.unit.as_str()).collect();
    for d in bed.swarms.drafts(&c.id) {
        let decided = [KEPT, UNDONE, REFUSED, HELD].contains(&d.state.as_str());
        assert!(decided || queued.contains(&d.unit.as_str()), "{} {}", d.unit, d.state);
    }
    // The second account went on with the work, and the log says why the first did not.
    let moved: Vec<&CampaignEntry> = log.iter().filter(|e| e.kind == kinds::HANDOVER).collect();
    assert!(moved.iter().all(|e| e.connection == "c-made"), "{moved:?}");
    assert!(moved.iter().any(|e| e.why.contains("There is no credit left")), "{moved:?}");
    let worked_on = |on: &str, e: &&CampaignEntry| e.kind == kinds::SPENT && e.connection == on && e.why == "a unit";
    assert!(log.iter().filter(|e| worked_on("c-two", e)).count() > 3);
    // An hour is work, and never sleep.
    assert!(log.iter().filter_map(|e| e.hours).all(|h| h < 1.5), "{log:?}");

    // The morning's page: what was decided in the cycle before it, by the journal, and how the accounts stood as it was written.
    let began: Vec<&CampaignEntry> = log.iter().filter(|e| e.kind == kinds::CYCLE_BEGAN).collect();
    let tops: Vec<i32> = began.iter().map(|e| e.drafts[0].parse().expect("a number")).collect();
    let kept = journal.iter().filter(|e| e.outcome == JournalOutcome::Kept && e.n > tops[1] && e.n <= tops[2]).count();
    let book = guide_book::read(bed.files().read(&guide_book::path(deck)).as_deref()).expect("a book");
    let page = book.chapters.iter().find(|ch| ch.id == progress_chapter::ID).expect("its page");
    // The clock goes on while it is written, before the line its cycle begins with.
    let on = |m: i64| format!(" on {}.", Local::of(began[2].at - m * MINUTE, 0).words);
    let earlier = (0..30).find(|m| page.summary.ends_with(&on(*m)));
    let written = began[2].at - earlier.unwrap_or_else(|| panic!("{} {}", page.summary, on(0))) * MINUTE;
    let page = format!("{page:?}");
    assert!(!page.contains("Units that failed"), "none did: {page}");
    assert!(kept > 0 && page.contains(&format!("[\"Kept\", \"{kept}\", ")), "{kept}: {page}");
    // Out for twenty minutes from its unit's end. The line of that is later by this clock, which other answers move on by four minutes
    // each, and one that came as the page was being written is not on it yet.
    let since_out = moved.iter().rfind(|e| e.at < written).map(|e| written - e.at).expect("it was out");
    if since_out <= 8 * MINUTE {
        assert!(page.contains("on c-made: out for now: its "), "{page}");
    }
    assert!(page.contains("on c-two: answering"), "{page}");
}

#[test]
fn a_night_with_an_account_that_has_nothing_left() {
    a_night(|| {
        BackendEvent::Failed {
        message: "The provider answered 402: Made-up words. There is no credit left with the provider: add some there, or choose another model.".into(),
        auth: false,
        retryable: false,
    }
    });
}

#[test]
fn a_night_with_an_empty_account_that_says_it_is_busy() {
    a_night(|| {
        BackendEvent::Failed {
        message: "The provider answered 429: Made-up words. There is no credit left with the provider: add some there, or choose another model.".into(),
        auth: false,
        retryable: false,
    }
    });
}

/// Pause, pressed while the planner is asked: nothing begins after it.
#[test]
fn a_campaign_paused_as_its_planner_is_asked_begins_nothing() {
    let bed = bed();
    let deck = "deck-planned";
    bed.brains.book(deck, Vec::new());
    let (swarms, asked) = (bed.swarms.clone(), Arc::new(AtomicUsize::new(0)));
    let count = asked.clone();
    bed.room.mind(move |_, _, _| {
        let c = swarms.all_campaigns().remove(0);
        swarms.pause(&c.id).expect("written");
        count.fetch_add(1, Ordering::SeqCst);
        vec![answers("Nothing.")]
    });
    let c = bed.swarms.start((deck, "", "Planned"), None, None).expect("started");
    until("the cycle began", || bed.said(&c, kinds::CYCLE_BEGAN) == 1);
    thread::sleep(Duration::from_millis(150));
    let none = [kinds::UNIT_QUEUED, kinds::UNIT_BEGAN].iter().all(|kind| bed.said(&c, kind) == 0);
    assert!(none && asked.load(Ordering::SeqCst) == 1, "{:?}", bed.swarms.log(&c.id));
}

/// The one account was out as the computer went to sleep: as it wakes its time is over, and the planner of the new cycle is asked.
#[test]
fn an_account_whose_time_out_is_over_is_asked_for_the_plan() {
    let bed = bed();
    let deck = "deck-woken";
    bed.brains.book(deck, Vec::new());
    *held(&bed.room.time.0) = Some(20_000 * 24 * HOUR);
    // Its loop steps at once, by a clock that is nobody's: the desk's own stands until it is moved.
    *held(&bed.desk.night) = Some(Room::new().time.clone());
    bed.room.mind(|_, request, _| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return vec![answers("Nothing.")];
        }
        let message = "The provider answered 402: made-up words".to_string();
        vec![BackendEvent::Failed { message, auth: false, retryable: false }]
    });
    let c = bed.swarms.start((deck, "", "Woken"), None, None).expect("started");
    // Its units moved off it, and wait.
    let moved =
        || bed.said(&c, kinds::HANDOVER) > 0 && bed.swarms.view(&c.id).units.iter().all(|u| u.state == UNIT_QUEUED);
    // Seven hours asleep, as its loop rests.
    let time = bed.room.time.clone();
    let sleeps = || {
        let time = time.clone();
        *held(&bed.desk.resting) = Some(Box::new(move || on(&time, 7 * HOUR)));
    };
    until("it is out", || {
        // Twice, a while apart: one queued may be about to begin.
        let once = moved();
        thread::sleep(Duration::from_millis(60));
        once && moved()
    });
    sleeps();
    until("another cycle", || bed.said(&c, kinds::CYCLE_BEGAN) == 2);
    assert_eq!(bed.said(&c, kinds::PLANNED), 2, "{:?}", bed.swarms.log(&c.id));
    let none = |log: Vec<CampaignEntry>| log.iter().filter(|e| e.why.starts_with("no plan this cycle")).count();
    assert_eq!(none(bed.swarms.log(&c.id)), 0);
    // With nobody who decides, the log says that there is no plan.
    bed.prefs(|p| p.connections.clear());
    sleeps();
    until("a third cycle", || bed.said(&c, kinds::CYCLE_BEGAN) == 3);
    assert_eq!((bed.said(&c, kinds::PLANNED), none(bed.swarms.log(&c.id))), (2, 1));
}

/// Paused, and the app cut off with a unit under way: gone on with, the unit is queued again with its draft and comes to its end.
#[test]
fn a_unit_cut_off_in_a_paused_campaign_is_taken_up_by_go_on() {
    let bed = bed();
    let c = bed.campaign("deck-cut-paused");
    bed.brains.book(&c.deck, Vec::new());
    bed.room.mind(|_, request, _| all_minds(request));
    let unit = |n: i32, kind: &str| CampaignEntry { unit: "u-cut".into(), draft: "u-cut".into(), ..line(n, 2, kind) };
    bed.log(
        &c.id,
        &CampaignEntry { unit_kind: STUDY_LINE.into(), part: "lines".into(), ..unit(2, kinds::UNIT_QUEUED) },
    );
    bed.log(&c.id, &CampaignEntry { connection: "c-made".into(), ..unit(3, kinds::UNIT_BEGAN) });
    bed.log(&c.id, &line(4, 3, kinds::PAUSED));
    bed.swarms.restore();
    assert_eq!(bed.swarms.view(&c.id).running().count(), 1);
    bed.swarms.go_on(&c.id).expect("written");
    until("its end", || bed.swarms.view(&c.id).ended().any(|u| u.unit == "u-cut"));
    let again = |log: Vec<CampaignEntry>| log.iter().filter(|e| e.why == "the app restarted").count();
    assert_eq!(again(bed.swarms.log(&c.id)), 1);
    // Paused and gone on with while its loop is here, nothing is queued twice.
    bed.swarms.pause(&c.id).expect("written");
    bed.swarms.go_on(&c.id).expect("written");
    assert_eq!(again(bed.swarms.log(&c.id)), 1);
}

/// Ai turned off under a unit, or its connection removed: its work is not done, so it is queued again with its draft and never
/// put down as ended; and so where every crew was stopped with Ai, though Ai is on again by the time its campaign looks (B1335).
#[test]
fn a_unit_cut_off_as_ai_goes_off_is_queued_again() {
    for way in [held::AI_OFF, held::REMOVED, "every crew stopped"] {
        let bed = bed();
        let c = bed.campaign("deck-off");
        bed.brains.book(&c.deck, Vec::new());
        let (crews, once) = (bed.room.crews.clone(), AtomicUsize::new(0));
        bed.room.mind(move |_, request, stop| {
            if request.tools.iter().any(|t| t.name == plan_admit::TOOL) || once.fetch_add(1, Ordering::SeqCst) > 0 {
                return all_minds(request);
            }
            if way == held::AI_OFF || way == held::REMOVED {
                return vec![BackendEvent::Failed { message: way.to_string(), auth: false, retryable: false }];
            }
            crews.stop_all();
            let _ = stop.wait(Duration::from_secs(20));
            Vec::new()
        });
        bed.swarms.go_on(&c.id).expect("written");
        let cut = |e: &CampaignEntry| e.kind == kinds::REQUEUED && e.why == "cut off: it goes on from its draft";
        until("it is queued again", || bed.swarms.log(&c.id).iter().any(cut));
        let log = bed.swarms.log(&c.id);
        let of = log.iter().find(|e| cut(e)).expect("one");
        assert_eq!(of.drafts.len(), 1, "with its draft: {of:?}");
        let before = log.iter().take_while(|e| !cut(e));
        assert!(before.into_iter().all(|e| e.unit != of.unit || e.kind != kinds::UNIT_ENDED), "{way}: {log:?}");
    }
}

/// Ai turned off and on again while a unit is begun and has no crew yet: nobody found one to stop, and it does not go on either (B1407).
#[test]
fn a_unit_that_only_starts_as_ai_goes_off_is_queued_again() {
    let bed = bed();
    let c = bed.campaign("deck-off-starting");
    bed.brains.book(&c.deck, Vec::new());
    bed.room.mind(|_, request, _| all_minds(request));
    let crews = bed.room.crews.clone();
    bed.at(Moment::UnitStarts, move || crews.stop_all());
    bed.swarms.go_on(&c.id).expect("written");
    until("a unit's end", || {
        let log = bed.swarms.log(&c.id);
        log.iter().any(|e| [kinds::REQUEUED, kinds::UNIT_ENDED].contains(&&*e.kind))
    });
    let cut = |e: &CampaignEntry| e.why == "cut off: it goes on from its draft" && e.drafts.len() == 1;
    until("it is queued again", || bed.swarms.log(&c.id).iter().any(cut));
}

/// Two Go ons at once, a phone's and the desk's: the cut unit is queued again once and begun once, whoever is first.
#[test]
fn two_go_ons_at_once_take_a_cut_unit_up_once() {
    let bed = bed();
    let c = bed.campaign("deck-cut-twice");
    bed.brains.book(&c.deck, Vec::new());
    bed.room.mind(|_, _, stop| {
        let _ = stop.wait(Duration::from_secs(20));
        Vec::new()
    });
    let unit = |n: i32, kind: &str| CampaignEntry { unit: "u-cut".into(), draft: "u-cut".into(), ..line(n, 2, kind) };
    bed.log(
        &c.id,
        &CampaignEntry { unit_kind: STUDY_LINE.into(), part: "lines".into(), ..unit(2, kinds::UNIT_QUEUED) },
    );
    bed.log(&c.id, &CampaignEntry { connection: "c-made".into(), ..unit(3, kinds::UNIT_BEGAN) });
    // Its cycle is open, so that no planner is asked before it begins.
    bed.log(
        &c.id,
        &CampaignEntry { cycle: 1, drafts: vec!["0".into()], ..line(4, bed.room.time.now(), kinds::CYCLE_BEGAN) },
    );
    bed.log(&c.id, &line(5, 3, kinds::PAUSED));
    let count = |log: &[CampaignEntry], kind: &str| log.iter().filter(|e| e.unit == "u-cut" && e.kind == kind).count();
    let (swarms, id) = (bed.swarms.clone(), c.id.clone());
    *held(&bed.desk.then) = Some((
        Moment::LoopBegins,
        Box::new(move || {
            swarms.go_on(&id).expect("written");
            // Long enough for that one's loop to begin the unit, were there one.
            let since = Instant::now();
            while swarms.log(&id).iter().filter(|e| e.kind == kinds::UNIT_BEGAN).count() < 2
                && since.elapsed() < Duration::from_millis(400)
            {
                thread::sleep(Duration::from_millis(5));
            }
        }),
    ));
    bed.swarms.go_on(&c.id).expect("written");
    until("it is begun", || bed.swarms.view(&c.id).running().any(|u| !u.crew.is_empty()));
    thread::sleep(Duration::from_millis(100));
    let log = bed.swarms.log(&c.id);
    assert_eq!(count(&log, kinds::REQUEUED), 1, "{log:?}");
    let crews = log.iter().filter(|e| e.unit == "u-cut" && !e.crew.is_empty()).count();
    assert_eq!((crews, bed.said(&c, kinds::RESUMED)), (1, 2), "{log:?}");
}

/// The planner's account has nothing left: the next of the order is asked in the same cycle, the log says why, and the empty one is
/// out for the units too. With none that can be asked the cycle goes on without a plan, and says so.
#[test]
fn a_planner_with_nothing_left_is_passed_over_for_the_next() {
    let bed = bed();
    let deck = "deck-planner-empty";
    bed.brains.book(deck, Vec::new());
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    bed.room.mind(|on, request, _| {
        if on.id == "c-made" {
            let message = "The provider answered 402: Made-up words.".to_string();
            return vec![BackendEvent::Failed { message, auth: false, retryable: false }];
        }
        thread::sleep(Duration::from_millis(20));
        all_minds(request)
    });
    let wall = Instant::now();
    let c = bed.swarms.start((deck, "", "Empty"), None, None).expect("started");
    until("a unit's end", || bed.said(&c, kinds::UNIT_ENDED) > 0);
    let log = bed.swarms.log(&c.id);
    let said: Vec<&CampaignEntry> =
        log.iter().filter(|e| e.why.starts_with("the planner could not be asked: ")).collect();
    assert_eq!(said.iter().map(|e| e.connection.as_str()).collect::<Vec<_>>(), ["c-made"]);
    assert!(said[0].why.contains("answered 402"), "{said:?}");
    assert_eq!(log.iter().filter(|e| e.kind == kinds::PLANNED).count(), 1);
    let on: Vec<&str> = log.iter().filter(|e| e.kind == kinds::UNIT_BEGAN).map(|e| e.connection.as_str()).collect();
    assert!(!on.is_empty() && on.iter().all(|on| *on == "c-two"), "{on:?}");
    // What it says it worked is more than nothing, and no more than there was.
    let hours: Vec<f64> = log.iter().filter(|e| e.kind == kinds::UNIT_ENDED).filter_map(|e| e.hours).collect();
    let most = wall.elapsed().as_secs_f64() / 3_600.0;
    assert!(hours.iter().all(|h| *h > 0.0 && *h <= most), "{hours:?} of {most}");

    let bed = self::bed();
    bed.brains.book(deck, Vec::new());
    bed.room.mind(|_, _, _| {
        let message = "The provider answered 402: Made-up words.".to_string();
        vec![BackendEvent::Failed { message, auth: false, retryable: false }]
    });
    let c = bed.swarms.start((deck, "", "Empty"), None, None).expect("started");
    until("the cycle began", || bed.said(&c, kinds::CYCLE_BEGAN) == 1);
    let whys: Vec<String> =
        bed.swarms.log(&c.id).into_iter().filter(|e| e.kind == kinds::BOARD).map(|e| e.why).collect();
    assert!(whys.iter().any(|w| w.starts_with("no plan this cycle")), "{whys:?}");
    assert_eq!(bed.said(&c, kinds::PLANNED), 0);
}

/// One unit that a connection would not do waits for the other, which is out: the first goes on with the next, though both are of one
/// part, the only one a deck with no field has (B1404).
#[test]
fn one_that_waits_does_not_stand_the_night_still() {
    let bed = bed();
    let c = bed.campaign("deck-still");
    bed.brains.book(&c.deck, Vec::new());
    bed.prefs(|p| p.connections = vec![connection("c-made"), connection("c-two")]);
    for (n, kind, connection, why) in [
        (2, kinds::UNIT_QUEUED, "", ""),
        (3, kinds::UNIT_BEGAN, "", ""),
        (4, kinds::HANDOVER, "c-made", "it refused what a unit asks of it: HTTP 404"),
        (5, kinds::REQUEUED, "", ""),
    ] {
        let of = CampaignEntry {
            unit: "u1".into(),
            unit_kind: STUDY_LINE.into(),
            part: "lines".into(),
            draft: "u1".into(),
            connection: connection.into(),
            why: why.into(),
            ..line(n, 1, kind)
        };
        bed.log(&c.id, &of);
    }
    let (time, second) = (bed.room.time.clone(), AtomicUsize::new(0));
    // The second connection has its answer, and gives it once the loop rests.
    let answers = Arc::new(AtomicBool::new(false));
    let has = answers.clone();
    bed.room.mind(move |to, request, stop| {
        if request.tools.iter().any(|t| t.name == plan_admit::TOOL) {
            return all_minds(request);
        }
        if to.id == "c-made" {
            // At work for as long as this looks.
            let _ = stop.wait(Duration::from_mins(3));
            return Vec::new();
        }
        has.store(true, Ordering::SeqCst);
        while has.load(Ordering::SeqCst) && !stop.wait(Duration::from_millis(5)) {}
        if second.fetch_add(1, Ordering::SeqCst) > 0 {
            on(&time, 25 * MINUTE);
        }
        let message = "HTTP 429: too many requests".to_string();
        vec![BackendEvent::Failed { message, auth: false, retryable: false }]
    });
    *held(&bed.room.time.0) = Some(EVENING);
    *held(&bed.desk.night) = Some(bed.room.time.clone());
    // A step a tenth of a second, never one before what the last began is at work: it would begin more than there are lanes.
    let (swarms, night) = (bed.swarms.clone(), c.id.clone());
    *held(&bed.desk.pace) = Some(Arc::new(move || {
        thread::sleep(Duration::from_millis(100));
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(20) {
            // The last word on each unit: begun, and by nobody yet.
            let last: std::collections::BTreeMap<String, CampaignEntry> =
                swarms.log(&night).into_iter().filter(|e| !e.unit.is_empty()).map(|e| (e.unit.clone(), e)).collect();
            if !last.values().any(|e| e.kind == kinds::UNIT_BEGAN && e.crew.is_empty()) {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        // What was refused is queued again before the next step looks, which would find its lane empty and nothing that waits.
        let queued = || swarms.log(&night).iter().filter(|e| e.kind == kinds::REQUEUED).count();
        let before = queued();
        if answers.swap(false, Ordering::SeqCst) {
            while queued() == before && began.elapsed() < Duration::from_secs(20) {
                thread::sleep(Duration::from_millis(5));
            }
        }
        TICK_MS
    }));
    bed.swarms.restore();
    let log = || bed.swarms.log(&c.id);
    let out =
        |e: &CampaignEntry| e.kind == kinds::BOARD && e.why.starts_with("units wait for a connection that is out: ");
    until("the other is out", || log().iter().any(out));
    let from = log().iter().find(|e| out(e)).expect("said").n;
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(4)
        && !log().iter().any(|e| e.n > from && e.kind == kinds::UNIT_BEGAN && e.unit != "u1" && e.crew.is_empty())
    {
        thread::sleep(Duration::from_millis(20));
    }
    let after: Vec<String> = log()
        .iter()
        .map(|e| {
            format!("{} {} {} {} {}", e.n, e.kind, e.unit, e.connection, e.why.chars().take(90).collect::<String>())
        })
        .collect();
    let went = log().iter().any(|e| e.n > from && e.kind == kinds::UNIT_BEGAN && e.unit != "u1" && e.crew.is_empty());
    bed.swarms.stop(&c.id).expect("written");
    assert!(went, "{after:#?}");
}

// ---- an amount a day at which a campaign stops (IMPROVEMENTS 122) ----

/// A campaign on Rust's own evening clock that stops at `cents` a day, with a unit queued before it, over models that are counted.
fn stops_at(deck: &str, cents: i64) -> (Bed, Campaign, Arc<AtomicUsize>) {
    let bed = studies(deck, another);
    let c = Campaign { name: "Lanterns".into(), ..bed.campaign(deck) };
    bed.keep(&c);
    bed.swarms.stops_at(&c.id, Some(DayStop { cents })).expect("written");
    let queued = CampaignEntry {
        unit: "u-before".into(),
        unit_kind: STUDY_LINE.into(),
        part: "lines".into(),
        draft: "u-before".into(),
        ..line(2, EVENING, kinds::UNIT_QUEUED)
    };
    bed.log(&c.id, &queued);
    let asked: Arc<AtomicUsize> = Arc::default();
    let count = asked.clone();
    bed.room.mind(move |_, request, _| {
        count.fetch_add(1, Ordering::SeqCst);
        holds(request)
    });
    (bed, c, asked)
}

/// What was spent on a priced connection, or, with none, on one whose price is not known.
fn spent(n: i32, at: i64, dollars: Option<f64>) -> CampaignEntry {
    CampaignEntry { connection: "c-made".into(), dollars, ..line(n, at, kinds::SPENT) }
}

/// Each step of the loop counted, the clock on by a tick, and by an hour once `goes` is set.
fn steps(bed: &Bed, goes: &Arc<AtomicBool>) -> Arc<AtomicUsize> {
    let (steps, goes) = (Arc::new(AtomicUsize::new(0)), goes.clone());
    let seen = steps.clone();
    bed.paced(move || {
        seen.fetch_add(1, Ordering::SeqCst);
        if goes.load(Ordering::SeqCst) { HOUR } else { TICK_MS }
    });
    steps
}

/// At its amount nobody is asked, the person is told once, and the next day it goes on by itself.
#[test]
fn a_campaign_stops_at_its_amount_and_goes_on_the_next_day() {
    let (bed, c, asked) = stops_at("deck-day", 500);
    bed.log(&c.id, &spent(3, EVENING, Some(3.0)));
    bed.log(&c.id, &spent(4, EVENING, Some(2.0)));
    let goes = Arc::new(AtomicBool::new(false));
    let steps = steps(&bed, &goes);
    bed.swarms.restore();
    comes("it looked often", || steps.load(Ordering::SeqCst) >= 20);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    let words = "Stopped for today at $5: it goes on by itself tomorrow.";
    assert_eq!(*held(&bed.desk.told), [format!("Lanterns. {words}")]);
    assert_eq!((bed.said(&c, day_stop::SAID), bed.swarms.view(&c.id).state), (1, RUNNING));
    let card = bed.swarms.feed().campaigns.remove(0);
    assert_eq!(card.spend, "Today: $5 of your $150 line. Stopped for today at $5: it goes on by itself tomorrow");
    goes.store(true, Ordering::SeqCst);
    comes("the next day it goes on", || bed.said(&c, kinds::UNIT_BEGAN) > 0);
    assert!(asked.load(Ordering::SeqCst) > 0);
    let first = bed.swarms.log(&c.id).into_iter().find(|e| e.kind == kinds::UNIT_BEGAN).expect("a unit");
    assert!(first.at / (24 * HOUR) > EVENING / (24 * HOUR), "not before midnight");
}

/// A cent below it goes on; and what has no price is no part of the count, though it is said.
#[test]
fn what_has_no_price_is_said_and_stops_nothing() {
    let (bed, c, asked) = stops_at("deck-price", 500);
    bed.log(&c.id, &spent(3, EVENING, Some(4.99)));
    bed.log(&c.id, &spent(4, EVENING, None));
    let _ = steps(&bed, &Arc::default());
    let says = bed.swarms.feed().campaigns.remove(0).spend;
    assert_eq!(says, "Today: $4.99 of your $150 line, plus unpriced calls on c-made. Stops for the day at $5");
    bed.swarms.restore();
    comes("it goes on", || asked.load(Ordering::SeqCst) > 0);
    assert_eq!(bed.said(&c, day_stop::SAID), 0);
}

/// The units at work are counted before they end: they are cut as they come to it together, what they spent is written down, and each is
/// queued again with its draft.
#[test]
fn units_at_work_are_cut_at_the_amount() {
    let (bed, c, _) = stops_at("deck-work", 500);
    let asked: Arc<AtomicUsize> = Arc::default();
    let count = asked.clone();
    bed.room.mind(move |_, request, stop| {
        let plans = request.tools.iter().any(|t| t.name == plan_admit::TOOL);
        if plans {
            return vec![answers("Nothing.")];
        }
        count.fetch_add(1, Ordering::SeqCst);
        if answered(request).is_empty() {
            return vec![round(vec![crew_room::call("a", "get_deck", &[])], used(10, 10, Some(3.0)))];
        }
        let _ = stop.wait(Duration::from_mins(1));
        Vec::new()
    });
    *held(&bed.desk.pace) = Some(Arc::new(|| {
        thread::sleep(Duration::from_millis(5));
        TICK_MS
    }));
    bed.swarms.restore();
    comes("it stopped", || bed.said(&c, day_stop::SAID) > 0);
    comes("nothing is at work", || bed.swarms.view(&c.id).running().next().is_none());
    let (log, view) = (bed.swarms.log(&c.id), bed.swarms.view(&c.id));
    let dollars: Vec<f64> = log.iter().filter(|e| e.kind == kinds::SPENT).filter_map(|e| e.dollars).collect();
    assert_eq!(dollars, [3.0, 3.0], "two at once, and none after them");
    let again = log.iter().filter(|e| e.kind == kinds::REQUEUED && e.why.starts_with("cut off")).count();
    assert_eq!((again, view.queued().count(), view.ended().count()), (2, 2, 0));
    let before = asked.load(Ordering::SeqCst);
    let at = bed.room.time.now();
    comes("many more steps", || bed.room.time.now() > at + 40 * TICK_MS);
    assert_eq!((asked.load(Ordering::SeqCst), held(&bed.desk.told).len()), (before, 1));
}

/// A pause leaves the units at work to finish: they are counted and cut at the amount all the same, and nothing is said of its going on by
/// itself. With none at work nothing is said at all.
#[test]
fn a_paused_campaigns_units_are_cut_at_the_amount_too() {
    let (bed, c, _) = stops_at("deck-paused", 500);
    let (asked, rounds) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (count, goes) = (asked.clone(), rounds.clone());
    bed.room.mind(move |_, request, stop| {
        if asker(request) == "planner" {
            return vec![answers("Nothing.")];
        }
        count.fetch_add(1, Ordering::SeqCst);
        while !goes.load(Ordering::SeqCst) && !stop.wait(Duration::from_millis(2)) {}
        // Several of the loop's steps to an answer.
        let _ = stop.wait(Duration::from_millis(50));
        vec![round(vec![crew_room::call("a", "get_deck", &[])], used(10, 10, Some(1.0)))]
    });
    let steps = Arc::new(AtomicUsize::new(0));
    let seen = steps.clone();
    // It goes on while units are at work.
    *held(&bed.desk.pace) = Some(Arc::new(move || {
        thread::sleep(Duration::from_millis(5));
        seen.fetch_add(1, Ordering::SeqCst);
        TICK_MS
    }));
    bed.swarms.restore();
    comes("two at work", || asked.load(Ordering::SeqCst) >= 2);
    bed.swarms.pause(&c.id).expect("written");
    rounds.store(true, Ordering::SeqCst);
    comes("it stopped", || bed.said(&c, day_stop::SAID) > 0);
    comes("nothing is at work", || bed.swarms.view(&c.id).running().next().is_none());
    // Two at a dollar an answer: five, and the one the other was at.
    let known: f64 = bed.swarms.log(&c.id).iter().filter_map(|e| e.dollars).sum();
    assert!((5.0..=7.0).contains(&known), "{known}");
    let (before, now) = (asked.load(Ordering::SeqCst), steps.load(Ordering::SeqCst));
    comes("many more steps", || steps.load(Ordering::SeqCst) > now + 20);
    assert_eq!(asked.load(Ordering::SeqCst), before);
    assert_eq!(*held(&bed.desk.told), ["Lanterns. Stopped for today at $5."]);
    let heard = told(&bed, &c);
    assert_eq!(
        heard.iter().filter(|words| words.contains("Stopped for today")).count(),
        1,
        "Claude too (B1691): {heard:?}"
    );
    let (card, view) = (bed.swarms.feed().campaigns.remove(0), bed.swarms.view(&c.id));
    assert!(card.spend.ends_with(". Stopped for today at $5"), "{}", card.spend);
    assert_eq!((view.state, view.queued().count(), view.ended().count()), (PAUSED, 2, 0));
    // None at work now: another amount that is reached already is nobody's news while it is paused.
    bed.swarms.stops_at(&c.id, Some(DayStop { cents: 100 })).expect("written");
    let now = steps.load(Ordering::SeqCst);
    comes("many more steps", || steps.load(Ordering::SeqCst) > now + 20);
    assert_eq!((bed.said(&c, day_stop::SAID), held(&bed.desk.told).len()), (1, 1));
}

/// One whose amount does not read asks nobody, and says so; set anew, or taken off, it goes on. It is written before the campaign is.
#[test]
fn an_amount_that_does_not_read_is_never_taken_for_none() {
    for anew in [None, Some(DayStop { cents: 900 })] {
        let (bed, c, asked) = stops_at("deck-torn", 500);
        bed.files().write(&day_stop::path(&c.id), Some("{\"cents\":")).expect("torn");
        let steps = steps(&bed, &Arc::default());
        bed.swarms.restore();
        comes("it looked often", || steps.load(Ordering::SeqCst) >= 20);
        assert_eq!((asked.load(Ordering::SeqCst), held(&bed.desk.told).len()), (0, 1));
        assert!(held(&bed.desk.told)[0].contains("could not be read, so nothing is asked for it"));
        bed.swarms.stops_at(&c.id, anew).expect("written");
        assert_eq!(bed.swarms.day_stop(&c.id), Ok(anew));
        comes("it goes on", || asked.load(Ordering::SeqCst) > 0);
    }
    let bed = bed();
    let stop = Some(DayStop { cents: 100 });
    let c = bed.swarms.starts(("deck-new-stop", "", "Lanterns"), None, None, stop).expect("started");
    assert_eq!(bed.swarms.day_stop(&c.id), Ok(stop));
}

/// A request's asker: the planner, the advisor, or a unit.
fn asker(request: &TurnRequest) -> &'static str {
    let offers = |name: &str| request.tools.iter().any(|t| t.name == name);
    if offers(plan_admit::TOOL) {
        "planner"
    } else if offers(keeper_verdict::TOOL) {
        "advisor"
    } else {
        "unit"
    }
}

/// A unit whose last answer comes to the amount, or in whose time the amount is torn: its draft waits, and the advisor is not asked of it
/// until the next day. The planner's own answer that comes to it begins no unit.
#[test]
fn whoever_comes_to_the_amount_is_the_last_that_is_asked() {
    for (dear, torn) in [("unit", false), ("unit", true), ("planner", false)] {
        let (bed, c, _) = stops_at("deck-last", if torn { 9_000 } else { 500 });
        let asked: Arc<Mutex<Vec<&'static str>>> = Arc::default();
        let (files, path) = (bed.files().clone(), day_stop::path(&c.id));
        // Torn until it is lifted and never again after that: units cut before they answered are asked anew then.
        let tears = Arc::new(Mutex::new(torn));
        let (seen, tearing) = (asked.clone(), tears.clone());
        bed.room.mind(move |_, request, _| {
            let who = asker(request);
            held(&seen).push(who);
            // As the unit is asked, and not before: a look in between would end the day, and rightly, with nobody asked.
            let tears = held(&tearing);
            if *tears && who == "unit" {
                files.write(&path, Some("{")).expect("torn");
            }
            drop(tears);
            let mut events = holds(request);
            for event in &mut events {
                if let BackendEvent::Finished { usage, .. } = event {
                    *usage = Some(used(10, 10, Some(if who == dear { 3.0 } else { 0.0 })));
                }
            }
            events
        });
        if dear == "planner" {
            bed.swarms.stops_at(&c.id, Some(DayStop { cents: 300 })).expect("written");
        }
        let goes = Arc::new(AtomicBool::new(false));
        let steps = steps(&bed, &goes);
        bed.swarms.restore();
        comes("it stopped", || bed.said(&c, day_stop::SAID) > 0);
        let now = steps.load(Ordering::SeqCst);
        comes("and stays so", || steps.load(Ordering::SeqCst) > now + 10);
        let said = held(&asked).clone();
        assert!(!said.contains(&"advisor"), "{dear} {torn}: {said:?}");
        assert_eq!(said.contains(&"unit"), dear == "unit", "{dear} {torn}: {said:?}");
        *held(&tears) = false;
        bed.swarms.stops_at(&c.id, None).expect("written");
        comes("then the advisor is", || held(&asked).contains(&"advisor"));
    }
}
