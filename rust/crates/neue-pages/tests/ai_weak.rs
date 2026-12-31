//! What is weak, as the person sees it: off until they turn it on here, read off the files each record is kept in, each line naming its own,
//! no word anybody typed, what does not read said, and not one file changed by looking (improvement 133).
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::collections::BTreeMap;

use common::crews;
use common::window::Window;
use neue_core::ai::chat::{MODE_CHAT, MODE_COURSE};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::goal::record::{self, GoalBook, Piece};
use neue_core::ai::lint::rule::{self, Rule, Says};
use neue_core::ai::questions::tray::{self, Asker, Event, Question, Tray};
use neue_core::ai::tool_tiers;
use neue_core::ai::trace::run_trace::{self, DONE, FAILED, RunTrace, ToolCall};
use neue_core::backup::paths;
use neue_core::kotlinx::{self, Config, Map};
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::TestGame;
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

const DAY: i64 = 24 * 3_600_000;
/// What stands wherever a person's or a model's words may stand in a record, and must never be on the page.
const TYPED: &str = "words somebody typed";
const ON: &str = "settings:weak:on:on";
const OFF: &str = "settings:weak:on:off";
const LIST: &str = "settings:weak";

fn root(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().expect("a folder")
}

fn put(w: &Window, path: &str, text: &str) {
    root(w).create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root(w).write(path, text.as_bytes()).expect("written");
}

fn runs_topic(w: &mut Window) {
    let topic = SettingsTopic::Runs;
    w.go(PageId::Settings);
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    // A phone keeps its topics behind a press.
    if w.has("settings:topics") {
        w.click("settings:topics");
    }
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
}

/// The page of Ai's runs, on a desk tall enough for all of it, with the deck Lantern Parade kept.
fn window() -> Window {
    let mut w = common::ai::window((Form::Desk, (1920, 4000), 1.0)).0;
    w.keep("d1", "Lantern Parade", &[0, 1], None);
    w.keep("d2", "Paper Comet", &[1, 2], None);
    runs_topic(&mut w);
    w
}

/// Turned on, opened, and read, with every line of it shown.
fn opened(w: &mut Window) {
    w.click(ON);
    lists(w);
}

fn lists(w: &mut Window) {
    w.click(LIST);
    crews::until(w, "the list", |w| !w.says("Reading\u{2026}") && w.says("What proven things cost"));
    for name in ["ai:weak:small:0", "ai:weak:small:1"] {
        if w.has(name) {
            w.click(name);
        }
    }
}

/// Every file of the data folder but the library's own, with what it says.
fn everything(w: &Window) -> BTreeMap<String, Vec<u8>> {
    let root = root(w);
    let of = |folder: &str| root.files(folder).expect("listed");
    let all = ["ai", "duel", "backups"].into_iter().flat_map(of);
    all.map(|file| (file.clone(), root.read(&file).expect("read"))).collect()
}

fn traces(runs: &[RunTrace]) -> String {
    runs.iter().map(|run| run_trace::line(run).expect("a line") + "\n").collect()
}

fn run(at: i64, mode: &str, end: &str, tools: Vec<ToolCall>) -> RunTrace {
    let (mode, end, failure) = (mode.to_string(), end.to_string(), TYPED.to_string());
    RunTrace { started: at, mode, end, failure, tools, ..RunTrace::default() }
}

fn call(name: &str, failed: bool, refused: bool, chars: i32) -> ToolCall {
    ToolCall { name: name.to_string(), failed, refused, chars, ..ToolCall::default() }
}

fn read<T: kotlinx::Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config { ignore_unknown_keys: true, ..Config::DEFAULT }).expect("reads")
}

/// A crew's log: `ended` tasks and what became of each, and one begun that never ended.
fn log(at: i64, ended: &[&str]) -> String {
    let mut seq = 0;
    let mut out = String::new();
    let mut says = |kind: &str, task: &str, state: Option<&str>| {
        seq += 1;
        let state = state.map_or_else(String::new, |state| format!(r#","state":"{state}""#));
        let role = if kind == "spawned" { r#","role":"scout","parent":"root""# } else { "" };
        let text =
            format!(r#"{{"seq":{seq},"at":{at},"from":"{task}","kind":"{kind}","text":"{TYPED}"{role}{state}}}"#);
        out += &(crew_log::line(&read::<CrewEntry>(&text)).expect("a line") + "\n");
    };
    for (n, state) in ended.iter().enumerate() {
        says("spawned", &format!("t{n}"), None);
        says("ended", &format!("t{n}"), Some(state));
    }
    says("spawned", "last", None);
    says("started", "last", None);
    out
}

/// Something of each kind of record there is, a day old.
fn recorded(w: &mut Window) {
    let at = library::now() - DAY;
    let no = i32::try_from(tool_tiers::DENIED.len()).expect("short");
    let mut runs: Vec<RunTrace> =
        (0..8).map(|n| run(at, MODE_COURSE, if n < 6 { FAILED } else { DONE }, vec![])).collect();
    let tools = vec![call("playbook_write", true, false, 40), call("web_fetch", true, true, no)];
    runs.push(run(at, MODE_CHAT, DONE, tools));
    put(w, "ai/traces/one.jsonl", &traces(&runs));
    put(w, "ai/crews/c1/log-1.jsonl", &log(at, &["failed", "failed", "done"]));
    put(
        w,
        "ai/crews/c1/wrote.json",
        &format!(
            r#"[{{"n":1,"task":"t","role":"worker","tool":"memory","resource":"guide:d1","words":"{TYPED}","at":{at},"path":"p","kind":"memory","state":"undone"}}]"#
        ),
    );
    put(
        w,
        "ai/proposals/d1.json",
        &format!(
            r#"{{"proposals":[{{"id":"p","deckId":"d1","title":"{TYPED}","why":"{TYPED}","at":1,"state":"declined","decidedAt":{at}}}]}}"#
        ),
    );
    put(
        w,
        "ai/feedback.jsonl",
        &format!("{{\"id\":\"1\",\"at\":{at},\"target\":\"crew:c1/1\",\"kind\":\"not_good\",\"via\":\"desk\"}}\n"),
    );
    put(
        w,
        "ai/sessions/s1.json",
        &format!(
            r#"{{"id":"s1","title":"{TYPED}","createdAt":{at},"updatedAt":{at},"turns":[{{"role":"USER","parts":[],"at":{at}}},{{"role":"ASSISTANT","parts":[],"at":{at}}}],"checks":[{{"turn":1,"claims":[{{"claim":"{TYPED}","verdict":"WRONG"}},{{"claim":"{TYPED}","verdict":"OK"}},{{"claim":"{TYPED}","verdict":"UNSURE"}},{{"claim":"{TYPED}","verdict":"WRONG","checked":false}}]}}]}}"#
        ),
    );
    for n in 0..12 {
        // Prep's own, against a name that was typed.
        let game: TestGame = read(&format!(
            r#"{{"id":"g{n}","at":{at},"deckId":"d1","opponent":"{TYPED}","opponentName":"{TYPED}","turn":"FIRST","result":"L","note":"{TYPED}"}}"#
        ));
        w.hands.app.with(|prep: &mut Prep, app| prep.log(app, game));
        // The person won every one of them against Ai at this device's own table.
        let seat = |who: &str| format!(r#"{{"name":"{TYPED}","deckId":"d2","deckName":"{TYPED}","player":"{who}"}}"#);
        let (person, ai) = (seat("person"), seat("ai"));
        let duel = format!(
            r#"{{"id":"r{n}","ended":{at},"seats":[{person},{ai}],"winner":0,"ai":{{"seat":1}},"said":"{TYPED}"}}"#
        );
        put(w, &format!("duel/records/r{n}.json"), &duel);
    }
    w.settled();
}

/// Questions put to the person, two of three answered No; work for a goal, of which one piece of three proved nothing; and a rule that has
/// refused the same four times.
fn asked_and_ruled(w: &Window) {
    let at = library::now() - DAY;
    let typed = |n: usize| format!("{TYPED} {n}");
    let questions = (0..3).map(|n| {
        let (claim, kind) = (typed(n), if n < 2 { tray::NO } else { tray::YES });
        let q = Question {
            id: tray::id(&claim, None),
            at,
            claim,
            why: TYPED.into(),
            pro: Vec::new(),
            con: Vec::new(),
            changes: TYPED.into(),
            does: None,
            by: Asker { who: "ai".into(), run: String::new(), task: String::new() },
            outside: Vec::new(),
            like: Vec::new(),
            unlike: String::new(),
            events: Vec::new(),
        };
        let said = Event {
            at,
            kind: kind.into(),
            words: TYPED.into(),
            on: String::new(),
            via: "desk".into(),
            to: q.print(),
            made: Vec::new(),
        };
        (q.id.clone(), Question { events: vec![said], ..q })
    });
    let kept = Tray { questions: Map(questions.collect()), ..Tray::of("d1") };
    put(w, "ai/questions/d1.json", &tray::encode(&kept).expect("written"));
    let mut goal = record::goal(record::APP, TYPED, TYPED, "lines", at);
    for n in 0..3 {
        let found = if n == 0 { Vec::new() } else { vec![format!("line:{n}")] };
        let piece = Piece { at, run: "c1".into(), did: TYPED.into(), found, refused: Vec::new(), outside: false };
        goal.tried.insert(typed(n), piece);
    }
    let mut book = GoalBook::new("d1");
    book.goals.insert("g1".into(), goal);
    put(w, "ai/goals/d1.json", &record::write(&book).expect("written"));
    let says = Says { form: rule::WORDS.into(), words: TYPED.into(), ..Says::default() };
    let mut own = Rule { says, made: at, ..Rule::default() };
    for _ in 0..4 {
        own.refuse(false, "playbook", TYPED, true, at);
    }
    // One that went by long ago, and one that only watched, are nothing.
    own.refuse(false, "guide:c1", TYPED, true, 5);
    own.refuse(true, "guide:c2", TYPED, true, at);
    let mut rules = rule::read(None).expect("none yet");
    rules.put(&rule::id(&own.says), own);
    put(w, "ai/rules/d1.json", &rule::write(&rules).expect("written"));
}

/// It is off, and its list is not there until the person has turned it on; the yes is this device's own file and no setting.
#[test]
fn it_is_off_until_the_person_turns_it_on_here() {
    let mut w = window();
    assert!(w.has(ON) && !w.has(LIST), "{:?}", w.said());
    let settings = w.hands.app.settings().clone();
    w.click(ON);
    assert!(w.has(LIST));
    assert_eq!(root(&w).read("ai/better/device.json").expect("kept"), b"{\"weak\":true}");
    assert_eq!(*w.hands.app.settings(), settings);
    // This device's alone: neither a sync nor a backup takes it from here or puts it here.
    for path in ["ai/better/device.json", "ai/better/skills/pond-folding/1-abc.json"] {
        let travels = path.contains("skills");
        assert_eq!((paths::safe(path).is_some(), paths::restorable(path).is_some()), (travels, travels), "{path}");
    }
    w.click(OFF);
    assert!(!w.has(LIST));
    // It is read again as the page opens, and what does not read is off.
    for (says, on) in [("{\"weak\":true}", true), ("{\"weak\":\"true\"}", false), ("{\"weak\":tr", false)] {
        put(&w, "ai/better/device.json", says);
        w.go(PageId::Builder);
        runs_topic(&mut w);
        assert_eq!(w.has(LIST), on, "{says}");
    }
}

/// Where the yes cannot be kept it is not so, and it is said.
#[test]
fn a_yes_that_cannot_be_kept_is_none() {
    let mut w = window();
    put(&w, "ai/better", "a file where the folder is to be");
    w.click(ON);
    assert!(!w.has(LIST));
    let note = w.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    assert!(note.starts_with("That could not be kept: "), "{note}");
}

#[test]
fn each_record_has_its_line_and_each_line_its_files() {
    let mut w = window();
    recorded(&mut w);
    asked_and_ruled(&w);
    w.go(PageId::Settings);
    opened(&mut w);
    let said = w.said();
    let expect = [
        ("Your games lost: Lantern Parade", "12 of 12 in 56 days", "From neue-rs-store.db"),
        (
            "Games lost: Ai at the table against you",
            "12 of 12 in 56 days",
            "From duel/records/r0.json, duel/records/r1.json and 10 more files",
        ),
        ("Found wrong once it was said: Ai's answers", "1 of 2 in 14 days", "From ai/sessions/s1.json"),
        ("Answered No by you or Claude: changes proposed to a deck", "1 of 1 in 14 days", "From ai/proposals/d1.json"),
        ("Answered No by you or Claude: web fetch", "1 of 1 in 14 days", "From ai/traces/one.jsonl"),
        ("Answered No by you or Claude: what you marked", "1 of 1 in 14 days", "From ai/feedback.jsonl"),
        ("Answered No by you or Claude: a question put to you", "2 of 3 in 14 days", "From ai/questions/d1.json"),
        (
            "Undone by you or Claude: what a swarm wrote to the guide",
            "1 of 1 in 14 days",
            "From ai/crews/c1/wrote.json",
        ),
        ("Runs that failed or ran out of steps: course", "6 of 8 in 14 days", "From ai/traces/one.jsonl"),
        // The one that was at work when the app ended came to nothing too.
        ("Work that came to nothing: the scout", "3 of 4 in 14 days", "From ai/crews/c1/log-1.jsonl"),
        ("Work that came to nothing", "1 of 3 in 14 days", "From ai/goals/d1.json"),
        // The first is what the rule is for.
        ("The same rule broken again: words never to write", "3 of 4 in 14 days", "From ai/rules/d1.json"),
        ("Writes that did not go in: playbook write", "1 of 1 in 14 days", "From ai/traces/one.jsonl"),
    ];
    for (title, count, files) in expect {
        let at = said.iter().position(|s| s == title).unwrap_or_else(|| panic!("no {title}: {said:?}"));
        assert_eq!((said[at + 1].as_str(), said[at + 2].as_str()), (count, files), "{title}");
    }
    let at = |words: &str| said.iter().position(|s| s == words).unwrap_or_else(|| panic!("no {words}: {said:?}"));
    // Outcomes before effort, the most surely lost first in each.
    let order = [
        "What the work came to",
        "Your games lost: Lantern Parade",
        "What it took",
        "Runs that failed or ran out of steps: course",
        "Work that came to nothing: the scout",
        "Writes that did not go in: playbook write",
        "What proven things cost",
    ];
    assert!(order.map(at).is_sorted(), "{said:?}");
    assert!(at("Undone by you or Claude: what a swarm wrote to the guide") < at("What it took"));
    assert!(!w.mentions(TYPED), "{said:?}");
    assert!(!w.mentions("Not read, or not whole") && !w.says("Not counted"), "{said:?}");
    // Every file of a line named, and the first again.
    let presses = w.hands.page.presses();
    let place = presses.iter().map(|(press, _)| press.name.clone()).find(|name| name.starts_with("ai:weak:files:"));
    let place = place.expect("a line of many");
    w.click(&place);
    let readings = w.hands.page.readings();
    let all = readings.iter().find(|r| r.value.contains("duel/records/r9.json")).expect("the last of them");
    assert!(all.exact[3] - all.exact[1] >= 40.0, "cut to a line: {:?}", all.exact);
    w.click(&place);
    assert!(!w.mentions("duel/records/r9.json"));
}

/// Lines that are next to nothing wait on a press at the end of their group, and a phone names a line's files on one.
#[test]
fn what_is_next_to_nothing_waits_on_a_press() {
    let mut w = common::ai::window((Form::Phone { tall: true }, (1080, 9000), 2.625)).0;
    w.keep("d1", "Lantern Parade", &[0, 1], None);
    recorded(&mut w);
    put(&w, "ai/better/device.json", "{\"weak\":true}");
    runs_topic(&mut w);
    w.click(LIST);
    crews::until(&mut w, "the list", |w| w.says("What proven things cost"));
    let small = "Undone by you or Claude: what a swarm wrote to the guide";
    assert!(w.says("Your games lost: Lantern Parade") && w.says("5 smaller ones") && w.says("1 smaller one"));
    assert!(!w.mentions(small) && !w.mentions("neue-rs-store.db"), "{:?}", w.said());
    w.click("ai:weak:small:0");
    assert!(w.says(small) && w.says("Hide the smaller ones") && w.says("1 smaller one"), "{:?}", w.said());
    w.click("ai:weak:files:0");
    assert!(w.says("From neue-rs-store.db") && w.says("Hide the files"), "{:?}", w.said());
    w.click("ai:weak:files:0");
    w.click("ai:weak:small:0");
    assert!(!w.mentions(small) && !w.mentions("neue-rs-store.db"), "{:?}", w.said());
}

/// Looking changes nothing: not a record, not a setting.
#[test]
fn looking_writes_nothing() {
    let mut w = window();
    recorded(&mut w);
    w.click(ON);
    let (before, settings) = (everything(&w), w.hands.app.settings().clone());
    assert!(before.len() > 18);
    w.click(LIST);
    crews::until(&mut w, "the list", |w| w.says("What proven things cost"));
    w.click("ai:weak:close");
    assert!(!w.hands.app.dialog_open());
    assert_eq!(everything(&w), before);
    assert_eq!(*w.hands.app.settings(), settings);
}

/// Whoever won it, a duel is Ai's own game only where Ai alone played its seat: not where the app's own search did, where the person made a
/// move for it, or where it was played on from a replay. The person's losses to Ai are what it holds.
#[test]
fn only_what_ai_played_itself_is_its_loss() {
    let mut w = window();
    let at = library::now() - DAY;
    let duel = |id: String, winner: i32, ai: &str, more: &str| {
        let seats = r#"{"name":"a","player":"person"},{"name":"b","player":"ai"}"#;
        let text = format!(r#"{{"id":"{id}","ended":{at},"seats":[{seats}],"winner":{winner},"ai":{ai}{more}}}"#);
        put(&w, &format!("duel/records/{id}.json"), &text);
    };
    for n in 0..12 {
        duel(format!("lost{n}"), 0, r#"{"seat":1}"#, "");
        duel(format!("search{n}"), 0, r#"{"seat":1,"engine":"search"}"#, "");
        duel(format!("helped{n}"), 0, r#"{"seat":1,"helped":2}"#, "");
        duel(format!("replay{n}"), 0, r#"{"seat":1}"#, r#","whatIf":true"#);
    }
    duel("won".to_string(), 1, r#"{"seat":1}"#, "");
    opened(&mut w);
    let said = w.said();
    let line = said.iter().position(|s| s == "Games lost: Ai at the table against you").expect("a line");
    assert_eq!(said[line + 1], "12 of 13 in 56 days", "{said:?}");
}

/// A game of the Lounge's is the deck's, told by its own record; who it was against was typed, and is not named.
#[test]
fn a_game_in_the_lounge_names_its_record() {
    let mut w = window();
    let at = library::now() - DAY;
    for n in 0..12 {
        let mine = r#"{"name":"a","deckId":"d1","player":"person"}"#;
        let theirs = format!(r#"{{"name":"{TYPED}","deckName":"{TYPED}","player":"guest"}}"#);
        let text = format!(r#"{{"id":"l{n}","ended":{at},"kind":"lounge","seats":[{mine},{theirs}],"winner":1}}"#);
        put(&w, &format!("duel/records/l{n}.json"), &text);
    }
    opened(&mut w);
    let said = w.said();
    let line = said.iter().position(|s| s == "Your games lost: Lantern Parade").unwrap_or_else(|| panic!("{said:?}"));
    let files = "From duel/records/l0.json, duel/records/l1.json and 10 more files";
    assert_eq!((said[line + 1].as_str(), said[line + 2].as_str()), ("12 of 12 in 56 days", files));
    assert!(!w.mentions(TYPED));
}

/// A crew at work has not come to nothing.
#[test]
fn a_crew_at_work_is_not_lost() {
    let mut w = window();
    let acts = crews::over(&mut w);
    acts.at(|kept| kept.working = vec![("c1".to_string(), 1)]);
    recorded(&mut w);
    opened(&mut w);
    let said = w.said();
    let at = said.iter().position(|s| s == "Work that came to nothing: the scout").expect("a line");
    assert_eq!(said[at + 1], "2 of 3 in 14 days");
}

/// What does not read is named, once each, and what does read beside it is still counted; a last line that is still being written is
/// passed by in silence.
#[test]
fn what_does_not_read_is_said() {
    let mut w = window();
    let at = library::now() - DAY;
    let failed = traces(&[run(at, MODE_COURSE, FAILED, vec![]), run(at, MODE_COURSE, FAILED, vec![])]);
    put(&w, "ai/traces/half.jsonl", &format!("{failed}{{\"started\":1,\"mo"));
    opened(&mut w);
    assert!(w.says("2 of 2 in 14 days") && !w.mentions("Not read, or not whole"), "{:?}", w.said());
    w.click("ai:weak:close");
    put(&w, "ai/traces/torn.jsonl", &format!("{{\"started\":1,\"mo\n{failed}"));
    put(&w, "ai/sessions/s9.json", "{\"id\":");
    put(&w, "ai/evidence/d1.json", "[{");
    lists(&mut w);
    assert!(w.says("4 of 4 in 14 days"), "{:?}", w.said());
    let unread = "Not read, or not whole, so some of it is not counted: ai/evidence/d1.json, ai/sessions/s9.json, ai/traces/torn.jsonl.";
    assert!(w.says(unread), "{:?}", w.said());
}

/// With nothing recorded nothing is weak, and nothing is said to be missing.
#[test]
fn nothing_recorded_is_nothing_weak() {
    let mut w = window();
    opened(&mut w);
    assert!(w.says("Nothing recorded was lost, but for games that went about even."), "{:?}", w.said());
    assert!(!w.says("Not counted"), "{:?}", w.said());
    assert!(w.says("The last 7 days: 0 tokens, 0 things proven that stand now."), "{:?}", w.said());
}
