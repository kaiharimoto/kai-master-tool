//! What is weak in how Ai works, counted by code from what is recorded: the largest loss first, each line naming its files, no word
//! anybody typed, and what is not known said.

use std::collections::HashSet;

use neue_core::ai::better::weak::{self, About, Absent, Checked, Found, Kind, Records, Tally, Weak};
use neue_core::ai::chat::{MODE_AGENT, MODE_CHAT, MODE_COURSE, Usage};
use neue_core::ai::crew::crew_fold::{TaskState, TaskView};
use neue_core::ai::crew::crew_review::{CrewWrite, KEPT, PENDING, UNDONE};
use neue_core::ai::evidence::ledger::{Proof, Proven, Status};
use neue_core::ai::feedback::{self, Tap};
use neue_core::ai::proposals::proposals::{APPLIED, DECLINED, OPEN, Proposal};
use neue_core::ai::swarm::keep::keep_journal::{DecidedBy, JournalEntry, JournalOutcome};
use neue_core::ai::trace::run_trace::{DONE, FAILED, OUT_OF_STEPS, RunTrace, STOPPED, ToolCall};
use neue_core::kotlinx::{self, Config};
use neue_core::prep::prep_model::{LOSS, SOURCE_AI, SOURCE_AI_VS_AI, WIN};
use neue_core::stored::generated::TestGame;

const DAY: i64 = 24 * 3_600_000;
const NOW: i64 = 1_000 * DAY;
/// What stands wherever a person's or a model's words may stand in a record, and must never come out.
const TYPED: &str = "words somebody typed";

fn run(at: i64, mode: &str, end: &str, tools: Vec<ToolCall>) -> (String, RunTrace) {
    let (mode, end, failure) = (mode.to_string(), end.to_string(), TYPED.to_string());
    (
        format!("ai/traces/{}.jsonl", at / DAY),
        RunTrace { started: at, mode, end, failure, tools, ..RunTrace::default() },
    )
}

fn call(name: &str, failed: bool, refused: bool, chars: i32) -> ToolCall {
    ToolCall { name: name.to_string(), failed, refused, chars, ..ToolCall::default() }
}

/// `lost` runs that failed and `held` that did not.
fn runs(mode: &str, lost: usize, held: usize) -> Vec<(String, RunTrace)> {
    let one = |n: usize| run(NOW - DAY, mode, if n < lost { FAILED } else { DONE }, Vec::new());
    (0..lost + held).map(one).collect()
}

fn line(of: &Found, kind: Kind, about: &About) -> Option<(usize, usize)> {
    of.lines.iter().find(|l| l.kind == kind && l.about == *about).map(|l| (l.lost, l.of))
}

fn tool(name: &str) -> About {
    About::Tool(name.to_string())
}

fn work(mode: &str) -> About {
    About::Work(mode.to_string())
}

fn read<T: kotlinx::Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config { ignore_unknown_keys: true, ..Config::DEFAULT }).expect("reads")
}

#[test]
fn nothing_recorded_is_nothing_weak_and_what_is_not_recorded_is_said() {
    let none = weak::found(&Records::default(), NOW);
    assert_eq!(none.lines, []);
    assert_eq!(none.absent, [Absent::Rules, Absent::Questions, Absent::Goals]);
    let unread = vec!["ai/b.json".to_string(), "ai/a.json".to_string(), "ai/b.json".to_string()];
    let of = weak::found(&Records { unread, rules: Some(Vec::new()), ..Records::default() }, NOW);
    assert_eq!(
        (of.unread, of.absent),
        (vec!["ai/a.json".into(), "ai/b.json".into()], vec![Absent::Questions, Absent::Goals])
    );
}

/// The largest loss stands first: not the largest share, which a few of a few have, nor the largest number, which many of very
/// many have.
#[test]
fn the_largest_loss_stands_first() {
    let mut all = runs("two of two", 2, 0);
    all.extend(runs("forty of three hundred", 40, 260));
    all.extend(runs("ten of twelve", 10, 2));
    all.extend(runs("thirty-eight of forty", 38, 2));
    all.extend(runs("none of fifty", 0, 50));
    let of = weak::found(&Records { runs: all, ..Records::default() }, NOW);
    let names: Vec<&About> = of.lines.iter().map(|l| &l.about).collect();
    let order = ["thirty-eight of forty", "forty of three hundred", "ten of twelve", "two of two"].map(work);
    assert_eq!(names, order.iter().collect::<Vec<_>>());
    // Those surely lost: fewer than were, and never more.
    for l in &of.lines {
        let lost = f64::from(u32::try_from(l.lost).expect("few"));
        assert!(l.loss > 0.0 && l.loss < lost, "{l:?}");
    }
    assert!((of.lines[1].loss - 29.9).abs() < 0.2, "{}", of.lines[1].loss);
}

#[test]
fn a_run_that_failed_or_ran_out_is_lost_and_one_the_person_stopped_is_not() {
    let all = vec![
        run(NOW - DAY, MODE_COURSE, FAILED, Vec::new()),
        run(NOW - 2 * DAY, MODE_COURSE, OUT_OF_STEPS, Vec::new()),
        run(NOW - 3 * DAY, MODE_COURSE, DONE, Vec::new()),
        run(NOW - DAY, MODE_COURSE, STOPPED, Vec::new()),
        // An agent's is its task's, and these are too old and not yet.
        run(NOW - DAY, MODE_AGENT, FAILED, Vec::new()),
        run(NOW - (weak::DAYS + 1) * DAY, MODE_COURSE, FAILED, Vec::new()),
        run(NOW + DAY, MODE_COURSE, FAILED, Vec::new()),
    ];
    let of = weak::found(&Records { runs: all, ..Records::default() }, NOW);
    assert_eq!(of.lines.len(), 1);
    assert_eq!(line(&of, Kind::RunFailed, &work(MODE_COURSE)), Some((2, 3)));
    // The files that hold a loss, each once: not the third day's.
    assert_eq!(of.lines[0].files, ["ai/traces/998.jsonl", "ai/traces/999.jsonl"]);
}

#[test]
fn a_write_turned_back_is_a_claim_refused_and_the_persons_no_is_a_no() {
    let tools = vec![
        call("playbook_write", true, false, 40),
        call("playbook_write", false, false, 40),
        // Refused by the person, and one the run ended under: neither is a claim turned back.
        call("playbook_write", true, true, 40),
        call("playbook_write", true, false, 0),
        // A look that found nothing is no claim.
        call("card_info", true, false, 40),
    ];
    let of = weak::found(&Records { runs: vec![run(NOW, MODE_CHAT, DONE, tools)], ..Records::default() }, NOW);
    assert_eq!(line(&of, Kind::ClaimRefused, &tool("playbook_write")), Some((1, 2)));
    assert_eq!(line(&of, Kind::AnsweredNo, &tool("playbook_write")), Some((1, 4)));
    assert_eq!(of.lines.len(), 2);
}

/// Each of them is a tool of Ai's: a name that is none would count nothing, and nobody would see it.
#[test]
fn the_tools_that_write_are_tools() {
    let all = neue_core::ai::ai_tools::all();
    for name in weak::WRITES {
        assert!(all.iter().any(|t| t.name == name), "{name}");
    }
}

fn task(role: &str, state: TaskState) -> (String, TaskView) {
    let view = TaskView {
        id: "t".into(),
        parent: "root".into(),
        role: role.into(),
        brief: TYPED.into(),
        steps: 1,
        state,
        progress: TYPED.into(),
        spent: Usage::default(),
        report: TYPED.into(),
        why: TYPED.into(),
        spawned_at: NOW - DAY,
        ended_at: None,
        lane: String::new(),
        model: String::new(),
        served: String::new(),
        part: TYPED.into(),
        resumable: true,
        waiting_on: None,
        claims: Vec::new(),
        waiting_for: None,
    };
    ("ai/crews/c/log-1.jsonl".into(), view)
}

fn wrote(resource: &str, state: &str) -> (String, CrewWrite) {
    let mut of: CrewWrite = read(&format!(
        r#"{{"n":1,"task":"t","role":"worker","tool":"memory","resource":"{resource}","words":"{TYPED}","at":{},"path":"p","kind":"memory","state":"{state}"}}"#,
        NOW - DAY
    ));
    of.why = TYPED.to_string();
    ("ai/crews/c/wrote.json".into(), of)
}

#[test]
fn work_that_came_to_nothing_and_writes_undone() {
    use TaskState::{Cancelled, Done, Failed, Queued, Running, Stopped};
    let tasks = [Failed, Stopped, Done, Cancelled, Running, Queued].map(|s| task("scout", s)).to_vec();
    let writes = [("guide:d1", UNDONE), ("guide:d2", KEPT), ("guide:d1", PENDING), ("agent", UNDONE)];
    let writes = writes.map(|(resource, state)| wrote(resource, state)).to_vec();
    let of = weak::found(&Records { tasks, writes, ..Records::default() }, NOW);
    assert_eq!(line(&of, Kind::NoGoal, &About::Role("scout".into())), Some((2, 3)));
    assert_eq!(line(&of, Kind::Undone, &About::Resource("guide".into())), Some((1, 2)));
    assert_eq!(line(&of, Kind::Undone, &About::Resource("agent".into())), Some((1, 1)));
    assert_eq!(of.lines.len(), 3);
}

/// Heavy Swarm's journal: a gate that turned back more than once is a rule hit again, all that code turned back is refused, and what
/// the person took out is undone.
#[test]
fn a_gate_hit_again_and_a_draft_taken_out() {
    use JournalOutcome::{Held, Kept, Refused, Undone, Waiting};
    let entry = |n: i32, draft: &str, outcome: JournalOutcome, gate: &str, person: &str| {
        let by = DecidedBy { gate: gate.into(), person: person.into(), ..DecidedBy::default() };
        let (title, why) = (TYPED.to_string(), TYPED.to_string());
        JournalEntry { by, title, why, ..JournalEntry::new(n, NOW - DAY, "c", draft, outcome) }
    };
    let journal = vec![
        entry(1, "a", Refused, "G1 Numbers", ""),
        entry(2, "b", Refused, "G1 Numbers", ""),
        entry(3, "c", Refused, "G2 Sources", ""),
        entry(4, "d", Kept, "", ""),
        entry(5, "e", Kept, "", ""),
        entry(6, "e", Undone, "", "desk"),
        entry(7, "f", Held, "", ""),
        entry(8, "g", Waiting, "", ""),
        entry(9, "h", Undone, "", ""),
    ];
    let of = weak::found(
        &Records { journals: vec![("ai/swarm/c/journal.jsonl".into(), journal)], ..Records::default() },
        NOW,
    );
    assert_eq!(line(&of, Kind::RuleAgain, &About::Rule("G1 Numbers".into())), Some((2, 6)));
    assert_eq!(line(&of, Kind::RuleAgain, &About::Rule("G2 Sources".into())), None, "once is what a rule is for");
    assert_eq!(line(&of, Kind::ClaimRefused, &About::Drafts), Some((4, 6)));
    assert_eq!(line(&of, Kind::Undone, &About::Drafts), Some((1, 2)));
    assert_eq!(of.lines.len(), 3);
}

#[test]
fn what_the_person_said_no_to_and_what_a_check_found_wrong() {
    let proposal = |state: &str, decided: i64| {
        let text = format!(
            r#"{{"id":"p","deckId":"d1","title":"{TYPED}","why":"{TYPED}","at":1,"state":"{state}","decidedAt":{decided}}}"#
        );
        ("ai/proposals/d1.json".to_string(), read::<Proposal>(&text))
    };
    let tap = |id: &str, n: i32, kind: &str, at: i64| {
        let (id, target, kind) = (id.to_string(), feedback::crew("c", n), kind.to_string());
        ("ai/feedback.jsonl".to_string(), Tap { id, at, target, kind, via: "desk".into() })
    };
    let r = Records {
        proposals: vec![proposal(DECLINED, NOW), proposal(APPLIED, NOW), proposal(OPEN, NOW), proposal(DECLINED, 5)],
        // The first was thought better of, and not now is no word.
        taps: vec![
            tap("1", 1, feedback::NOT_GOOD, NOW - 9),
            tap("2", 1, feedback::GOOD, NOW - 8),
            tap("3", 2, feedback::NOT_GOOD, NOW - 7),
            tap("4", 3, feedback::NOT_NOW, NOW - 6),
        ],
        checked: vec![
            ("ai/sessions/s1.json".into(), Checked { at: NOW, wrong: 1, of: 4 }),
            ("ai/sessions/s2.json".into(), Checked { at: NOW, wrong: 0, of: 3 }),
            ("ai/sessions/s3.json".into(), Checked { at: 5, wrong: 9, of: 9 }),
        ],
        ..Records::default()
    };
    let of = weak::found(&r, NOW);
    assert_eq!(line(&of, Kind::AnsweredNo, &tool("deck_propose")), Some((1, 2)));
    assert_eq!(line(&of, Kind::AnsweredNo, &About::Marked), Some((1, 2)));
    assert_eq!(line(&of, Kind::ClaimRefused, &About::Answers), Some((1, 7)));
    let answers = of.lines.iter().find(|l| l.about == About::Answers).expect("there");
    assert_eq!(answers.files, ["ai/sessions/s1.json"]);
}

fn game(deck: &str, against: &str, result: &str, source: Option<&str>) -> (String, TestGame) {
    let mut of: TestGame = read(&format!(
        r#"{{"id":"g","at":{},"deckId":null,"opponent":"{against}","opponentName":"{TYPED}","turn":"first","result":"{result}","note":"{TYPED}"}}"#,
        NOW - DAY
    ));
    (of.deck_id, of.source) = (Some(deck.to_string()), source.map(String::from));
    ("neue.prep".into(), of)
}

/// Half of all games are lost by somebody: a deck that loses as many as it wins is not weak, nor one that lost two of three.
#[test]
fn games_are_lost_beyond_an_even_match() {
    let many = |n: usize, deck: &str, against: &str, result: &str, source: Option<&str>| {
        vec![game(deck, against, result, source); n]
    };
    let decks = HashSet::from(["d1", "d2", "d3"].map(String::from));
    let mut games = many(14, "d1", "d3", LOSS, None);
    games.extend(many(2, "d1", "d3", WIN, None));
    games.extend(many(20, "d2", "d3", LOSS, None));
    games.extend(many(20, "d2", "d3", WIN, None));
    // Against no deck of the library's: counted for the deck, and never named. Of no deck of the library's: not counted.
    games.extend(many(10, "d1", TYPED, LOSS, None));
    games.extend(many(20, TYPED, "d1", LOSS, None));
    // Ai's own seat is judged by its losses to the person, and Ai against Ai by neither.
    games.extend(many(12, "d3", "d2", WIN, Some(SOURCE_AI)));
    games.extend(many(20, "d3", "d2", LOSS, Some(SOURCE_AI_VS_AI)));
    let of = weak::found(&Records { games, decks, ..Records::default() }, NOW);
    assert_eq!(line(&of, Kind::GameLost, &About::Deck("d1".into(), None)), Some((24, 26)));
    assert_eq!(line(&of, Kind::GameLost, &About::Deck("d1".into(), Some("d3".into()))), Some((14, 16)));
    assert_eq!(line(&of, Kind::GameLost, &About::AiSeat), Some((12, 12)));
    assert_eq!(of.lines.len(), 3, "{:?}", of.lines);
}

fn proven(at: i64, status: Status) -> (String, Proven) {
    let proof = |at: i64| Proof {
        tool: "calculate".into(),
        input: TYPED.into(),
        excerpt: TYPED.into(),
        at,
        deck: String::new(),
        library: String::new(),
        code: String::new(),
    };
    // Checked again since: it was proven when it first was.
    let of = Proven {
        entry: TYPED.into(),
        proofs: vec![proof(at), proof(NOW)],
        status,
        checked_at: NOW,
        note: TYPED.into(),
    };
    ("ai/evidence/d1.json".into(), of)
}

/// `n` things proven and `tokens` spent, `back` weeks ago.
fn week(r: &mut Records, back: i64, n: usize, tokens: i64) {
    let at = NOW - back * 7 * DAY - DAY;
    r.proven.extend(vec![proven(at, Status::Checked); n]);
    let (file, of) = run(at, MODE_CHAT, DONE, Vec::new());
    r.runs.push((file, RunTrace { usage: Usage { input: tokens - 1, output: 1, ..Usage::default() }, ..of }));
}

#[test]
fn a_thing_proven_that_costs_more_is_a_loss_of_what_the_tokens_would_have_proven() {
    let made = |now: (usize, i64), then: (usize, i64)| {
        let mut r = Records::default();
        week(&mut r, 0, now.0, now.1);
        week(&mut r, 1, then.0, then.1);
        r
    };
    let of = weak::found(&made((10, 40_000), (20, 20_000)), NOW);
    let [Weak { kind: Kind::Dear, about: About::All, lost: 30, of: 40, cost: Some((4_000, 1_000)), files, .. }] =
        &of.lines[..]
    else {
        panic!("{:?}", of.lines)
    };
    assert_eq!(files, &["ai/evidence/d1.json", "ai/traces/992.jsonl", "ai/traces/999.jsonl"]);
    // As cheap or cheaper, or too little proven to tell, in either week.
    for r in [made((10, 10_000), (20, 20_000)), made((7, 40_000), (20, 20_000)), made((10, 40_000), (7, 7_000))] {
        assert_eq!(weak::found(&r, NOW).lines, []);
    }
    // An estimate proves nothing.
    let mut r = made((7, 40_000), (20, 20_000));
    r.proven.push(proven(NOW - DAY, Status::Estimate));
    assert_eq!(weak::found(&r, NOW).lines, []);
}

/// Improvements 126, 127 and 132 hand in what they count, and stand in the same order as the rest.
#[test]
fn what_other_parts_count_takes_its_place() {
    let tally = |about: About, lost, of, file: &str| Some(vec![Tally { about, lost, of, files: vec![file.into()] }]);
    let r = Records {
        runs: runs(MODE_CHAT, 5, 5),
        rules: tally(About::Rule("time".into()), 60, 80, "ai/rules/d1.json"),
        questions: tally(About::All, 2, 40, "ai/questions/d1.json"),
        goals: tally(About::All, 9, 9, "ai/goals/d1.json"),
        ..Records::default()
    };
    let of = weak::found(&r, NOW);
    let kinds: Vec<Kind> = of.lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, [Kind::RuleAgain, Kind::NoGoal, Kind::RunFailed, Kind::AnsweredNo]);
    assert_eq!((of.absent, &of.lines[1].files), (vec![], &vec!["ai/goals/d1.json".to_string()]));
    // One loss as large as another stands in the report's order, whichever was read first.
    let same = Records { runs: runs(MODE_CHAT, 2, 2), goals: tally(About::All, 2, 4, "f"), ..Records::default() };
    let kinds: Vec<Kind> = weak::found(&same, NOW).lines.iter().map(|l| l.kind).collect();
    assert_eq!(kinds, [Kind::NoGoal, Kind::RunFailed]);
    assert_eq!(Kind::ALL.len(), 8);
    assert!(Kind::ALL.is_sorted(), "the order they are given in");
}

/// Every record there is, with words somebody typed wherever a record has words: none comes out.
#[test]
fn no_word_anybody_typed_comes_out() {
    let mut r = Records {
        runs: runs(MODE_CHAT, 3, 0),
        tasks: vec![task("scout", TaskState::Failed)],
        writes: vec![wrote("guide:d1", UNDONE)],
        games: vec![game("d1", TYPED, LOSS, None); 20],
        decks: HashSet::from(["d1".to_string()]),
        ..Records::default()
    };
    week(&mut r, 0, 10, 40_000);
    week(&mut r, 1, 20, 20_000);
    let of = weak::found(&r, NOW);
    assert_eq!(of.lines.len(), 5);
    assert!(!format!("{of:?}").contains(TYPED), "{of:?}");
}
