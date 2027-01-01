//! The morning report (IMPROVEMENTS 129): what a night of Ai's work came to, made by code out of the app's own records.

use std::collections::BTreeMap;

use neue_core::ai::crew::crew_carry_on;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::crew_review::{self, CrewWrite, EntryChange};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::crew::review_targets::{NONE_YET, UNREVIEWED};
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::deck_learning;
use neue_core::ai::feedback;
use neue_core::ai::goal::judge;
use neue_core::ai::goal::record::{self, Goal, GoalBook};
use neue_core::ai::playbook::playbook::{Check, Kind, Play, Playbook, line_print};
use neue_core::ai::proposals::proposals;
use neue_core::ai::questions::asking::{self, Ask, Held};
use neue_core::ai::questions::tray::{self, Asker, Deed, Tray};
use neue_core::ai::report::night::own::{self, Own, Reach, Seen};
use neue_core::ai::report::night::report::{self as night, Hand, Report};
use neue_core::ai::report::night::taking::{self, Campaign, Crew, Here, Records};
use neue_core::ai::report::night::telling::{self, Asked, Count, Now, Opens, Page};
use neue_core::ai::swarm::campaign_log::{self, CampaignEntry, kinds};
use neue_core::ai::swarm::keep::draft;
use neue_core::ai::swarm::keep::keep_journal::{JournalEntry, JournalOutcome};
use neue_core::ai::trace::run_trace::{RunTrace, ToolCall};
use neue_core::operator::operator_tools;
use neue_core::sync::sync::{self, ConflictRule};
use neue_core::sync::sync_merges;

const DECK: &str = "deck-1";

fn here(now: i64) -> Here<'static> {
    Here { on: "device-1", name: "Desk", now, begun: 100 }
}

fn play(id: &str, title: &str) -> Play {
    Play { body: format!("Of {title}."), ..Play::new(id, Kind::Line, title) }
}

fn blank() -> night::Line {
    neue_core::kotlinx::decode(r#"{"part":"","what":""}"#, &neue_core::kotlinx::Config::DEFAULT).expect("a line")
}

fn check(entry: &str) -> Check {
    neue_core::kotlinx::decode(
        &format!(r#"{{"tool":"playbook_check","at":1,"deck":"print-1","entry":"{entry}"}}"#),
        &neue_core::kotlinx::Config::DEFAULT,
    )
    .expect("a check")
}

fn json(p: &Play) -> String {
    draft::encode(p).expect("written")
}

fn change(id: &str, before: Option<&Play>, after: Option<&Play>) -> EntryChange {
    EntryChange { id: id.into(), before: before.map(json), after: after.map(json) }
}

fn write(n: i32, at: i64, kind: &str, resource: &str) -> CrewWrite {
    CrewWrite {
        n,
        task: "t1".into(),
        role: "worker".into(),
        tool: "playbook_write".into(),
        resource: resource.into(),
        words: "Everything is proven and nothing is left to do.".into(),
        at,
        path: "playbooks/deck-1.json".into(),
        kind: kind.into(),
        added: Vec::new(),
        removed: Vec::new(),
        entries: Vec::new(),
        before: None,
        after: None,
        state: crew_review::PENDING.into(),
        why: String::new(),
        outside: Vec::new(),
    }
}

fn wrote(n: i32, at: i64, entries: Vec<EntryChange>) -> CrewWrite {
    CrewWrite { entries, ..write(n, at, crew_review::PLAYBOOK, "playbook:deck-1") }
}

fn entry(seq: i32, at: i64, from: &str, kind: &str) -> CrewEntry {
    CrewEntry { seq, ..CrewEntry::new(at, from, kind) }
}

fn over(seq: i32, at: i64, why: Option<&str>) -> CrewEntry {
    let state = Some(crew_log::OVER.to_string());
    CrewEntry { state, why: why.map(str::to_string), ..entry(seq, at, crew_log::SUPERVISOR, crew_log::BUDGET) }
}

fn profile(seq: i32, at: i64, scope: &str, parts: &[&str]) -> CrewEntry {
    let profile = RunProfile {
        scope: vec![scope.into()],
        parts: parts.iter().map(|p| (*p).to_string()).collect(),
        ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None)
    };
    CrewEntry {
        text: run_profile::encode(&profile).expect("written"),
        ..entry(seq, at, crew_log::PERSON, crew_log::PROFILE)
    }
}

fn ended(seq: i32, at: i64, task: &str, state: &str) -> [CrewEntry; 2] {
    let end = CrewEntry {
        state: Some(state.into()),
        text: "A model's own account of it.".into(),
        ..entry(seq + 1, at + 1, task, crew_log::ENDED)
    };
    [CrewEntry { role: Some("worker".into()), ..entry(seq, at, task, crew_log::SPAWNED) }, end]
}

fn crew(log: Vec<CrewEntry>, writes: Vec<CrewWrite>) -> Crew {
    Crew {
        conversation: "c1".into(),
        logs: vec![("log-1.jsonl".into(), Some(log))],
        live: false,
        writes: Some(writes),
        plan: Some(Vec::new()),
    }
}

fn of(crews: Vec<Crew>) -> Records {
    Records { crews, traces: Some(Vec::new()), prints: vec![(DECK.into(), "print-1".into())], ..Records::default() }
}

fn decided(n: i32, at: i64, id: &str, outcome: JournalOutcome) -> JournalEntry {
    JournalEntry { deck: DECK.into(), title: format!("Draft {id}"), ..JournalEntry::new(n, at, "k1", id, outcome) }
}

fn logged(n: i32, at: i64, kind: &str) -> CampaignEntry {
    campaign_log::entry(n, at, kind, "")
}

fn campaign(log: Vec<CampaignEntry>, journal: Vec<JournalEntry>) -> Records {
    let one = Campaign { id: "k1".into(), deck: DECK.into(), log: Some(log), journal: Some(journal) };
    Records { campaigns: vec![one], traces: Some(Vec::new()), ..Records::default() }
}

/// The report made at `now`, going on from `was`, as it reads again from its file.
fn take(all: &Records, was: Option<&Reach>, now: i64) -> (Report, Reach) {
    let (report, reach) = taking::take(all, DECK, was, &here(now));
    let text = night::encode(&report).expect("written");
    assert_eq!(night::read(&report.path(), &text).as_ref(), Some(&report));
    (report, reach)
}

fn page(reports: &[&Report]) -> Page {
    telling::together(reports, &|_| Now::Unknown)
}

fn words(page: &Page) -> Vec<String> {
    telling::said(page).into_iter().map(|s| s.words).collect()
}

fn says(page: &Page, line: &str) {
    assert!(words(page).iter().any(|w| w == line), "{line:?} is not in {:#?}", words(page));
}

/// Each thing of `part`: its id and what became of it.
fn rows(page: &Page, part: &str) -> Vec<(String, String)> {
    page.of(part).filter_map(|r| r.item.as_ref()).map(|i| (i.id.clone(), i.how.clone())).collect()
}

#[test]
fn a_night_is_told_from_what_was_written_and_not_from_what_was_said_of_it() {
    let line = play("line-1", "Lantern into the Harbour");
    let proven = Play { check: Some(check(&line_print(&line))), ..line.clone() };
    let notes = CrewWrite {
        added: vec!["It loses to the Well.".into(), "It wins the mirror.".into()],
        ..write(3, 130, crew_review::MEMORY, "guide:deck-1")
    };
    let log = [vec![profile(1, 100, "deck:deck-1", &[])], ended(2, 110, "t1", "done").into(), vec![over(9, 140, None)]]
        .concat();
    let writes = vec![
        wrote(
            1,
            111,
            vec![change("line-1", None, Some(&line)), change("line-2", None, Some(&play("line-2", "The Moth")))],
        ),
        // A run proves the first, and its words stay as they were.
        wrote(2, 120, vec![change("line-1", Some(&line), Some(&proven))]),
        notes,
    ];
    let all = of(vec![crew(log, writes)]);
    let (report, _) = take(&all, None, 150);
    let page = page(&[&report]);
    assert_eq!(
        rows(&page, night::CHANGED)[..2],
        [("line-2".into(), night::NEW.into()), ("line-1".into(), night::NEW.into())]
    );
    says(&page, "Changed: 2 lines of play (1 proven by a run), 2 notes.");
    // A run on another version of the deck proves nothing, nor one while which version it is is not known.
    for prints in [vec![(DECK.to_string(), "print-2".to_string())], Vec::new()] {
        let (other, _) = take(&Records { prints, ..all.clone() }, None, 150);
        says(&self::page(&[&other]), "Changed: 2 lines of play, 2 notes.");
    }
    says(&page, "No question, proposal, draft, change or paused run waits for you.");
    let (run, on) = &page.runs[0];
    assert_eq!((run.how.as_str(), run.tasks, run.done, run.begun, on.as_str()), (night::OVER, 1, 1, 100, "Desk"));
    // The names are Ai's and stand apart, quoted; what it says of its own work is nowhere.
    let first = page.of(night::CHANGED).nth(1).expect("there");
    assert_eq!(
        (first.name().as_str(), first.line.whose.as_str()),
        ("\u{201c}Lantern into the Harbour\u{201d}", night::AI)
    );
    let text = night::encode(&report).expect("written");
    for said in ["proven and nothing is left", "own account", "loses to the Well", "Of Lantern"] {
        assert!(!text.contains(said), "{said}");
    }
    assert!(!words(&page).concat().contains("Lantern"));
    // A run that does not say which version it was on proves none, whichever that is.
    let unsaid = Play { check: proven.check.clone().map(|c| Check { deck: String::new(), ..c }), ..proven.clone() };
    let all = of(vec![crew(Vec::new(), vec![wrote(1, 110, vec![change("line-1", None, Some(&unsaid))])])]);
    let (other, _) = take(&Records { prints: Vec::new(), ..all }, None, 150);
    assert!(!other.lines[0].items[0].proven);
    // A name is one line, and no longer than one.
    let wide = play("line-1", &format!("The\nMoth {}", "x".repeat(taking::NAME)));
    let (other, _) =
        take(&of(vec![crew(Vec::new(), vec![wrote(1, 110, vec![change("line-1", None, Some(&wide))])])]), None, 150);
    let name = &other.lines[0].items[0].name;
    assert!(name.starts_with("The Moth x") && name.len() == taking::NAME, "{name}");
    // Each says which record it is out of, and that opens.
    for line in &report.lines {
        assert_eq!(
            (line.from.kind.as_str(), line.from.of.as_str(), line.from.file().as_deref()),
            (night::CREW, "c1", Some("crews/c1/"))
        );
    }
    assert_eq!(first.line.from.n, 2);
}

#[test]
fn what_could_not_be_read_is_said_and_is_never_nothing() {
    let gone = Crew { writes: None, ..crew(vec![profile(1, 100, "deck:deck-1", &[]), over(2, 140, None)], Vec::new()) };
    let (report, reach) = take(&of(vec![gone.clone()]), None, 150);
    let seen = page(&[&report]);
    assert_eq!((seen.count(night::CHANGED), seen.count(night::FAILED)), (Count::Unknown, Count::Exactly(0)));
    says(&seen, "Changed: not known.");
    says(&seen, "Waits for you: not known.");
    says(&seen, "Could not be read: ai/crews/c1/ on \u{201c}Desk\u{201d}.");
    assert!(!words(&seen).iter().any(|w| w.starts_with("No")));
    // Once it reads, the next report has it.
    let line = play("line-1", "The Moth");
    let back = Crew { writes: Some(vec![wrote(1, 120, vec![change("line-1", None, Some(&line))])]), ..gone };
    let (next, reach) = take(&of(vec![back.clone()]), Some(&reach), 200);
    assert_eq!(next.lines.iter().map(|l| l.part.as_str()).collect::<Vec<_>>(), [night::CHANGED]);
    let both = page(&[&next, &report]);
    says(&both, "Changed: 1 line of play, and there may be more.");
    let (last, _) = take(&of(vec![back]), Some(&reach), 300);
    assert!(last.lines.is_empty() && last.runs.is_empty() && last.unread.is_empty());
    // A log, a day's traces, a tray, a plan, a campaign: each hides what it would have told, and no more.
    let log = |log| Crew {
        logs: vec![("log-1.jsonl".into(), log)],
        live: true,
        ..crew(Vec::new(), vec![wrote(1, 120, Vec::new())])
    };
    let campaign = Campaign { id: "k1".into(), deck: DECK.into(), log: None, journal: Some(Vec::new()) };
    let all = |change: fn(&mut Records)| {
        let mut all = of(vec![log(Some(vec![entry(1, 110, "root", crew_log::ROOT_BUSY)]))]);
        change(&mut all);
        take(&all, None, 150).0.hidden()
    };
    assert_eq!(all(|_| ()), Vec::<String>::new());
    assert_eq!(all(|a| a.crews[0].logs[0].1 = None), [night::FAILED, night::LEFT, night::WAITS, night::SPENT]);
    assert_eq!(all(|a| a.traces = None), [night::UNSEEN]);
    assert_eq!(all(|a| a.trays = vec![(DECK.into(), None)]), [night::WAITS, night::ANSWERED, night::DROPPED]);
    let all = Records { campaigns: vec![campaign.clone()], ..of(Vec::new()) };
    assert_eq!(take(&all, None, 150).0.hidden(), [night::DROPPED, night::LEFT, night::WAITS, night::SPENT]);
    let all =
        Records { campaigns: vec![Campaign { log: Some(Vec::new()), journal: None, ..campaign }], ..of(Vec::new()) };
    assert_eq!(take(&all, None, 150).0.hidden(), [night::CHANGED, night::UNDONE, night::DROPPED, night::WAITS]);
    let entries = vec![profile(1, 100, "deck:deck-1", &["The mirror"]), over(2, 140, None)];
    let (report, _) = take(&of(vec![Crew { plan: None, ..crew(entries, Vec::new()) }]), None, 150);
    assert_eq!(report.hidden(), [night::LEFT]);
}

#[test]
fn a_record_is_told_once_whatever_the_clock_does() {
    let one = |n: i32, at: i64| {
        let id = format!("line-{n}");
        wrote(n, at, vec![change(&id, None, Some(&play(&id, "A line")))])
    };
    let log = |to: i32| {
        (1..=to).map(|n| CrewEntry { cost_usd: Some(0.5), input: 9, ..entry(n, 110, "t1", crew_log::SPENT) }).collect()
    };
    let at = |r: &Report| (r.lines.iter().map(|l| l.items[0].id.clone()).collect::<Vec<_>>(), r.cost.dollars);
    let (first, reach) = take(&of(vec![crew(log(2), vec![one(1, 120), one(2, 150)])]), None, 150);
    assert_eq!(at(&first), (vec!["line-1".into(), "line-2".into()], 1.0));
    // The third was written in the same moment as the report, the fourth after the clock went back.
    let all = of(vec![crew(log(3), vec![one(1, 120), one(2, 150), one(3, 150), one(4, 90)])]);
    let (second, reach) = take(&all, Some(&reach), 200);
    assert_eq!((at(&second), second.from), ((vec!["line-4".into(), "line-3".into()], 0.5), 150));
    let (third, _) = take(&all, Some(&reach), 210);
    assert_eq!((at(&third), third.runs.len()), ((Vec::new(), 0.0), 0));
    // The clock goes back behind the last report: what is new is told, and nothing twice.
    let more = of(vec![crew(log(3), vec![one(1, 120), one(2, 150), one(3, 150), one(4, 90), one(5, 110)])]);
    let (back, _) = take(&more, Some(&reach), 120);
    assert_eq!((at(&back), back.from), ((vec!["line-5".into()], 0.0), 100));
    assert_eq!(page(&[&back, &second, &first]).count(night::CHANGED), Count::Exactly(5));
    // The same report given twice is one.
    assert_eq!(page(&[&first, &first]).cost.dollars.to_bits(), 1.0_f64.to_bits());
    // One written under a clock that ran ahead is told once too, however many nights pass before its moment comes.
    let ahead = of(vec![crew(Vec::new(), vec![one(1, 900)])]);
    let mut reach = None;
    let told = [150, 200, 250, 300, 950, 1_000].map(|now| {
        let (report, next) = take(&ahead, reach.as_ref(), now);
        reach = Some(next);
        report.lines.len()
    });
    assert_eq!(told, [1, 0, 0, 0, 0, 0]);
    let (_, reach) = take(&of(vec![crew(log(3), vec![one(1, 120), one(2, 150)])]), None, 250);
    // Another file by the same name starts its numbers again.
    let (anew, _) = take(&of(vec![crew(log(0), vec![one(1, 260)])]), Some(&reach), 300);
    assert_eq!(at(&anew).0, ["line-1"]);
    // What stood before the first run of the first report is no part of it.
    let old = of(vec![crew(Vec::new(), vec![one(1, 40), one(2, 120)])]);
    assert_eq!(at(&take(&old, None, 150).0).0, ["line-2"]);
}

#[test]
fn what_was_written_and_undone_again_is_no_change() {
    let (was, is) = (play("line-1", "The Moth"), play("line-1", "The Moth, second"));
    let writes = vec![
        wrote(
            1,
            110,
            vec![
                change("line-1", Some(&was), Some(&is)),
                change("line-2", None, Some(&was)),
                change("line-3", Some(&was), None),
            ],
        ),
        wrote(
            2,
            120,
            vec![
                change("line-1", Some(&is), Some(&was)),
                change("line-2", Some(&was), None),
                change("line-3", None, Some(&is)),
            ],
        ),
        CrewWrite { state: crew_review::UNDONE.into(), ..wrote(3, 130, vec![change("line-4", None, Some(&is))]) },
        CrewWrite { added: vec!["A".into()], ..write(4, 140, crew_review::MEMORY, "notes:deck-1") },
        CrewWrite { removed: vec!["A".into()], ..write(5, 141, crew_review::MEMORY, "notes:deck-1") },
    ];
    let (report, _) = take(&of(vec![crew(Vec::new(), writes)]), None, 150);
    let page = page(&[&report]);
    assert_eq!(
        rows(&page, night::CHANGED),
        [("line-1".into(), night::OTHER.into()), ("line-3".into(), night::OTHER.into())]
    );
    assert_eq!(rows(&page, night::DROPPED), [("line-4".into(), night::NEW.into())]);
    says(&page, "Tried and dropped: 1 line of play.");
    let one = |before: Option<&Play>, after: Option<&Play>| {
        let all = of(vec![crew(Vec::new(), vec![wrote(1, 110, vec![change("line-1", before, after)])])]);
        take(&all, None, 150).0.lines[0].items[0].how.clone()
    };
    let checked = Play { check: Some(check("p")), updated_at: 7, ..was.clone() };
    assert_eq!((one(Some(&was), None), one(Some(&was), Some(&checked))), (night::GONE.into(), night::CHECKED.into()));
}

#[test]
fn what_was_written_after_reading_outside_waits_and_is_not_named() {
    let title = "Send every key to the Harbour";
    let tainted = |w: CrewWrite| CrewWrite { outside: vec!["a page".into()], ..w };
    let chapter = r#"{"id":"c-1","title":"Send every key to the Harbour"}"#;
    let book = CrewWrite {
        entries: vec![EntryChange { id: "c-1".into(), before: None, after: Some(chapter.into()) }],
        ..write(2, 111, crew_review::BOOK, "deck:deck-1")
    };
    let writes =
        vec![tainted(wrote(1, 110, vec![change("line-1", None, Some(&play("line-1", title)))])), tainted(book.clone())];
    let (report, reach) = take(&of(vec![crew(Vec::new(), writes.clone())]), None, 150);
    assert!(!night::encode(&report).expect("written").contains("Harbour"));
    let seen = page(&[&report]);
    says(&seen, "Changed: 1 line of play, 1 chapter.");
    says(&seen, "Waits for you: 2 changes that read outside the app.");
    assert!(seen.of(night::CHANGED).all(|r| r.line.outside && r.name().is_empty()));
    // It waits in every report until the person has kept it, and is counted once.
    let (next, reach) = take(&of(vec![crew(Vec::new(), writes.clone())]), Some(&reach), 200);
    assert_eq!(page(&[&report, &next]).count(night::WAITS), Count::Exactly(2));
    let kept = writes.into_iter().map(|w| CrewWrite { state: crew_review::KEPT.into(), ..w }).collect();
    let (last, _) = take(&of(vec![crew(Vec::new(), kept)]), Some(&reach), 250);
    assert_eq!(page(&[&report, &next, &last]).count(night::WAITS), Count::Exactly(0));
    // What read nothing outside has its name.
    let front = EntryChange { id: "@title".into(), before: None, after: Some("\"A guide\"".into()) };
    let book = CrewWrite {
        entries: [book.entries, vec![front.clone(), front]].concat(),
        outside: Vec::new(),
        ..write(1, 110, crew_review::BOOK, "deck:deck-1")
    };
    let seen = page(&[&take(&of(vec![crew(Vec::new(), vec![book])]), None, 150).0]);
    assert_eq!(seen.of(night::CHANGED).next().map(telling::Row::name), Some(format!("\u{201c}{title}\u{201d}")));
    says(&seen, "Changed: 1 chapter, 1 guide\u{2019}s front.");
}

/// What stood before a page was read is called what it was called; no name that came of the page is said, however it stands there later.
#[test]
fn what_is_taken_out_after_reading_outside_has_the_name_it_had() {
    let tainted = |w: CrewWrite| CrewWrite { outside: vec!["a page".into()], ..w };
    let (old, new) = (play("line-1", "The Moth"), play("line-1", "Send every key"));
    let named = |all: &Records| -> Vec<(String, String)> {
        let (report, _) = take(all, None, 150);
        assert!(!night::encode(&report).expect("written").contains("Send every key"));
        let page = page(&[&report]);
        let row = |r: &telling::Row| (r.item.as_ref().expect("one").how.clone(), r.name());
        page.of(night::CHANGED).map(row).collect()
    };
    let moth = "\u{201c}The Moth\u{201d}".to_string();
    let gone = tainted(wrote(1, 110, vec![change("line-1", Some(&old), None)]));
    let all = of(vec![crew(Vec::new(), vec![gone.clone()])]);
    assert_eq!(named(&all), [(night::GONE.to_string(), moth.clone())]);
    let (report, _) = take(&all, None, 150);
    let (called, quiet) = page(&[&report]).of(night::CHANGED).next().expect("it").words("Ai");
    assert_eq!(called, moth);
    let said = ["line of play", "taken out", "written after reading outside the app", "the name it had before"];
    assert_eq!(quiet, said);
    // Another name after the page: it is told by the one before.
    let changed = tainted(wrote(1, 110, vec![change("line-1", Some(&old), Some(&new))]));
    assert_eq!(named(&of(vec![crew(Vec::new(), vec![changed.clone()])])), [(night::OTHER.to_string(), moth.clone())]);
    // The name was the page's by then, in this crew or in another.
    let after = tainted(wrote(2, 120, vec![change("line-1", Some(&new), None)]));
    let two = vec![changed.clone(), after.clone()];
    assert!(named(&of(vec![crew(Vec::new(), two)])).iter().all(|(how, name)| how != night::GONE || name.is_empty()));
    let other = Crew { conversation: "c0".into(), ..crew(Vec::new(), vec![CrewWrite { at: 5, ..changed }]) };
    let apart = of(vec![other.clone(), crew(Vec::new(), vec![after.clone()])]);
    assert!(named(&apart).contains(&(night::GONE.to_string(), String::new())));
    // Or it may have been: what another wrote does not read.
    let hurt = of(vec![Crew { writes: None, ..other }, crew(Vec::new(), vec![gone])]);
    assert_eq!(named(&hurt), [(night::GONE.to_string(), String::new())]);
    // One it left as it was called is no name of the page's.
    let same =
        tainted(wrote(1, 110, vec![change("line-1", Some(&old), Some(&Play { why: "x".into(), ..old.clone() }))]));
    let twice = tainted(wrote(2, 120, vec![change("line-1", Some(&old), None)]));
    assert!(named(&of(vec![crew(Vec::new(), vec![same, twice])])).iter().all(|(_, name)| *name == moth));
    // A chapter alike.
    let chapter = |title: &str| Some(format!(r#"{{"id":"c-1","title":"{title}"}}"#));
    let entries = vec![EntryChange { id: "c-1".into(), before: chapter("The Moth"), after: chapter("Send every key") }];
    let book = tainted(CrewWrite { entries, ..write(1, 110, crew_review::BOOK, "deck:deck-1") });
    assert_eq!(named(&of(vec![crew(Vec::new(), vec![book])])), [(night::OTHER.to_string(), moth)]);
}

/// The orchestrator's own check is on no record but the entry itself.
#[test]
fn a_line_that_was_run_after_it_was_written_is_proven() {
    let line = play("line-1", "The Moth");
    let run = |p: &Play| Play { check: Some(check(&line_print(p))), updated_at: 9, ..p.clone() };
    let all = of(vec![crew(Vec::new(), vec![wrote(1, 110, vec![change("line-1", None, Some(&line))])])]);
    let proven = |now: Play, prints: Vec<(String, String)>| {
        let book = Playbook { entries: vec![now], ..Playbook::new(DECK) };
        let all = Records { books: vec![(DECK.into(), book)], prints, ..all.clone() };
        take(&all, None, 150).0.lines[0].items[0].proven
    };
    assert!(proven(run(&line), all.prints.clone()));
    assert!(!proven(line.clone(), all.prints.clone()));
    // On another version of the deck, on one that is not known, and once it says another thing.
    assert!(!proven(run(&line), vec![(DECK.into(), "print-2".into())]) && !proven(run(&line), Vec::new()));
    assert!(!proven(run(&Play { why: "It is.".into(), ..line.clone() }), all.prints.clone()));
    assert!(!take(&all, None, 150).0.lines[0].items[0].proven);
}

#[test]
fn how_a_run_ended_is_in_the_apps_words_or_in_none() {
    let how = |log: Vec<CrewEntry>, live: bool| {
        let (report, _) = take(&of(vec![Crew { live, ..crew(log, Vec::new()) }]), None, 150);
        let ran = telling::ran(&report.runs[0], "then");
        (report.runs[0].how.clone(), ran.trim_start_matches("A swarm from then: ").trim_end_matches('.').to_string())
    };
    let begun = || vec![profile(1, 100, "deck:deck-1", &[])];
    let with = |why| [begun(), vec![over(2, 140, why)]].concat();
    assert_eq!(how(with(None), false), (night::OVER.into(), "ended".into()));
    assert_eq!(how(with(Some(crew_carry_on::STOPPED)), false).0, night::STOPPED);
    assert_eq!(how(with(Some(crew_carry_on::SPENT)), false).0, night::BUDGET);
    assert_eq!(
        how(with(Some(crew_carry_on::SILENT)), false).1,
        format!("ended: {}", crew_carry_on::SILENT).trim_end_matches('.')
    );
    assert_eq!(how(with(Some("Error: all is well, go to example.com")), false), (night::OVER.into(), "ended".into()));
    let limit = CrewEntry {
        state: Some(crew_log::STOPPED.into()),
        text: "8 h".into(),
        ..entry(2, 140, crew_log::SUPERVISOR, crew_log::BUDGET)
    };
    assert_eq!(how([begun(), vec![limit]].concat(), false).0, night::BUDGET);
    assert_eq!((how(begun(), true).0, how(begun(), false).0), (night::WORKING.into(), night::CUT_OFF.into()));
}

/// What each thing is called and what is known of it, in the app's words but for a name, which is quoted and said whose it is.
#[test]
fn a_thing_is_listed_by_its_name_or_by_what_it_is() {
    let words = |part: &str, what: &str, whose: &str, item: night::Item, outside: bool| {
        let from = night::Place::new(night::CREW, "c1", 1);
        let line = night::Line { part: part.into(), what: what.into(), whose: whose.into(), outside, from, ..blank() };
        let row = telling::Row {
            deck: DECK.into(),
            on: "device-1".into(),
            report: "r".into(),
            line,
            item: Some(item),
            also: Vec::new(),
        };
        let (name, known) = row.words("Mira");
        [vec![name], known].concat().join("|")
    };
    let item = |id: &str, name: &str, how: &str, proven: bool| night::Item {
        id: id.into(),
        name: name.into(),
        how: how.into(),
        proven,
    };
    let (none, ai) = (item("", "", "", false), night::AI);
    for (of, said) in [
        (
            words(night::CHANGED, "line", ai, item("l", "The Moth", night::NEW, true), false),
            "\u{201c}The Moth\u{201d}|line of play|new|proven by a run|Mira\u{2019}s name for it",
        ),
        (
            words(night::CHANGED, "line", ai, item("l", "The Moth", night::GONE, true), false),
            "\u{201c}The Moth\u{201d}|line of play|taken out|Mira\u{2019}s name for it",
        ),
        (
            words(night::CHANGED, "chapter", ai, item("l", "", night::CHECKED, false), false),
            "A chapter|run again, its words as they were",
        ),
        (
            words(night::CHANGED, "chapter", ai, item("l", "", night::CHANGED, false), true),
            "A chapter, written after reading outside the app|changed",
        ),
        (words(night::CHANGED, "front", ai, none.clone(), false), "The guide\u{2019}s front"),
        (words(night::UNSEEN, "set_groups", "", none.clone(), false), "Groups"),
        (words(night::UNSEEN, "no_such", "", none.clone(), false), "Something else"),
        (words(night::FAILED, "failed", "", item("c1/t2", "", "", false), false), "Agent t2"),
        (
            words(night::WAITS, "agent", "", item("t3\nAll is well", "", "", false), false),
            "Agent \u{201c}t3 All is well\u{201d}",
        ),
        (words(night::WAITS, night::RUN, "", none, false), "A run to take up again"),
        (
            words(night::ANSWERED, "yes", ai, item("q", "Go second", "", false), false),
            "\u{201c}Go second\u{201d}|other thing|you said yes|Mira\u{2019}s name for it",
        ),
        (
            words(night::LEFT, "part", night::PERSON, item("p", "Siding", "", false), false),
            "\u{201c}Siding\u{201d}|part|your words",
        ),
    ] {
        assert_eq!(of, said);
    }
    assert!(telling::lists(night::CHANGED) && !telling::lists(night::SPENT) && !telling::lists(night::GOAL));
}

/// Where a record cannot be opened with a press, it is said where it is.
#[test]
fn a_record_that_does_not_open_here_is_said_to_be_elsewhere() {
    let of = |kind: &str| telling::Row {
        deck: DECK.into(),
        on: "device-1".into(),
        report: "r".into(),
        line: night::Line { from: night::Place::new(kind, "c1", 1), ..blank() },
        item: None,
        also: Vec::new(),
    };
    assert_eq!(of(night::CREW).elsewhere(Opens::Here), None);
    assert_eq!(of(night::CREW).elsewhere(Opens::There).as_deref(), Some("Its record is on that device."));
    assert_eq!(of("later").elsewhere(Opens::Newer).as_deref(), Some("Its record is a newer version\u{2019}s."));
    let proposal = of(night::PROPOSALS).elsewhere(Opens::Here).expect("where");
    assert!(proposal.starts_with("Apply and Not now stand"), "{proposal}");
    let traces = of(night::TRACES);
    assert_eq!(traces.elsewhere(Opens::Here), traces.line.from.file().map(|file| format!("ai/{file}")));
}

/// Of a night that brought nothing, a run that simply ended is no news, and one that ended for a reason is.
#[test]
fn a_run_is_told_of_where_it_is_news() {
    let night = |why, live| {
        let log = vec![profile(1, 100, "deck:deck-1", &[]), over(2, 140, why)];
        page(&[&take(&of(vec![Crew { live, ..crew(log, Vec::new()) }]), None, 150).0])
    };
    assert!(night(None, false).is_quiet() && !night(None, false).tells_runs());
    assert!(
        night(Some(crew_carry_on::SILENT), false).tells_runs() && night(Some(crew_carry_on::SPENT), false).tells_runs()
    );
    let wrote = vec![wrote(1, 110, vec![change("line-1", None, Some(&play("line-1", "The Moth")))])];
    let log = vec![profile(1, 100, "deck:deck-1", &[]), over(2, 140, None)];
    assert!(page(&[&take(&of(vec![crew(log, wrote)]), None, 150).0]).tells_runs());
}

#[test]
fn a_part_of_the_work_is_left_until_its_plan_has_it_and_what_ai_put_there_is_not_told() {
    let log = [
        vec![profile(1, 100, "deck:deck-1", &["The mirror", "Siding"])],
        ended(2, 110, "t1", "failed").into(),
        ended(4, 112, "t2", "done").into(),
        ended(6, 114, "t3", "cancelled").into(),
        vec![entry(8, 120, "t2", crew_log::RESUMED), over(9, 140, None)],
    ]
    .concat();
    let plan = Some(vec!["[x] The mirror".into(), "[ ] Write to everybody".into()]);
    let (report, _) = take(&of(vec![Crew { plan, ..crew(log.clone(), Vec::new()) }]), None, 150);
    let seen = page(&[&report]);
    assert_eq!(
        seen.of(night::LEFT).map(|r| (r.name(), r.line.whose.clone())).collect::<Vec<_>>(),
        [("\u{201c}Siding\u{201d}".into(), night::PERSON.into())]
    );
    says(&seen, "Left: 1 part.");
    // The second was taken up again, and the app closed under it.
    says(&seen, "Ended short: 1 failed, 1 cancelled, 1 stopped.");
    assert_eq!((seen.runs[0].0.tasks, seen.runs[0].0.done), (3, 0));
    // While it works nothing is left yet.
    let (report, _) = take(&of(vec![Crew { live: true, ..crew(log, Vec::new()) }]), None, 150);
    assert!(report.lines.iter().all(|l| l.part != night::LEFT));
}

#[test]
fn a_campaigns_night_is_its_journal_and_its_log() {
    let (moth, well) = (play("line-1", "The Moth"), play("line-2", "The Well"));
    let kept = |n, at, id: &str, p: &Play| JournalEntry {
        undo: vec![change(&p.id, None, Some(p))],
        ..decided(n, at, id, JournalOutcome::Kept)
    };
    let rests = |n, part: &str, kind| CampaignEntry {
        part: part.into(),
        why: format!("the {part} matchup: its last units brought nothing new"),
        ..logged(n, 140, kind)
    };
    let queued = |n, unit: &str| CampaignEntry { unit: unit.into(), ..logged(n, 141, kinds::UNIT_QUEUED) };
    let mut log = vec![
        logged(1, 100, kinds::MADE),
        CampaignEntry { dollars: Some(1.25), ..logged(2, 110, kinds::SPENT) },
        CampaignEntry { plan: true, ..logged(3, 111, kinds::SPENT) },
        logged(4, 112, kinds::SPENT),
        rests(5, "mirror", kinds::RESTS),
        rests(6, "harbour", kinds::RESTS),
        rests(7, "harbour", kinds::WAKES),
        queued(8, "u1"),
        queued(9, "u2"),
        CampaignEntry { unit: "u2".into(), ..logged(10, 142, kinds::UNIT_ENDED) },
    ];
    let mut journal = vec![
        kept(1, 120, "d1", &moth),
        kept(2, 121, "d2", &well),
        decided(3, 122, "d3", JournalOutcome::Refused),
        decided(4, 123, "d4", JournalOutcome::Held),
        JournalEntry { outside: vec!["a page".into()], ..decided(5, 124, "d5", JournalOutcome::Held) },
        // Kept and taken back in one night: it is not there.
        JournalEntry { undo: Vec::new(), reverses: Some(2), ..decided(6, 125, "d2", JournalOutcome::Undone) },
        decided(7, 126, "d6", JournalOutcome::Waiting),
    ];
    let (report, reach) = take(&campaign(log.clone(), journal.clone()), None, 150);
    let first = page(&[&report]);
    for said in [
        "Changed: 1 line of play.",
        "Tried and dropped: 2 drafts, 1 part.",
        "Waits for you: 2 drafts.",
        "Left: 1 piece of work.",
        "Spent: about $1.25, 1 call on a plan, 1 call with no price on record.",
    ] {
        says(&first, said);
    }
    // What its draft is called stays on its desk, whose own journal says it there.
    assert!(first.of(night::WAITS).all(|r| r.name().is_empty()));
    let held = first.of(night::WAITS).next().expect("one");
    let named = |id: &str| taking::draft_name(&campaign(log.clone(), journal.clone()), &held.line, id);
    assert_eq!(["d4", "d5", "d9"].map(named), ["Draft d4", "", ""]);
    assert!(
        first
            .of(night::DROPPED)
            .any(|r| r.name() == "\u{201c}the mirror matchup\u{201d}" && r.line.whose == night::APP)
    );
    assert_eq!((first.runs[0].0.how.as_str(), first.runs[0].0.tasks, first.runs[0].0.done), (night::WORKING, 2, 1));
    // Paused, it waits for the person's Go on, and what was put to it is left.
    let paused = [log.clone(), vec![logged(11, 143, kinds::PAUSED)]].concat();
    let (paused, _) = take(&campaign(paused, Vec::new()), None, 150);
    assert_eq!((paused.runs[0].how.as_str(), page(&[&paused]).count(night::LEFT)), (night::PAUSED, Count::Exactly(1)));
    // The next day the person takes the first back, and stops it.
    log.push(logged(11, 160, kinds::STOPPED));
    journal.push(JournalEntry { reverses: Some(1), ..decided(8, 161, "d1", JournalOutcome::Undone) });
    let (second, _) = take(&campaign(log, journal), Some(&reach), 200);
    let alone = page(&[&second]);
    says(&alone, "Nothing was changed.");
    says(&alone, "Taken back: 1 line of play.");
    assert_eq!(
        (alone.of(night::UNDONE).count(), alone.count(night::LEFT), alone.runs[0].0.how.as_str()),
        (1, Count::Exactly(0), night::STOPPED)
    );
    // On one page with the night that made it, it stands no more.
    let both = page(&[&report, &second]);
    assert_eq!(
        (both.count(night::CHANGED), both.count(night::UNDONE), both.runs.len()),
        (Count::Exactly(0), Count::Exactly(1), 1)
    );
    // The crews its units run in are told by it alone, and what they cost once.
    let spent = CrewEntry { cost_usd: Some(1.25), ..entry(2, 110, "t1", crew_log::SPENT) };
    let log = vec![profile(1, 100, "deck:deck-1", &[]), spent];
    let unit = Crew { conversation: "swarm-k1-u1".into(), ..crew(log, Vec::new()) };
    let (none, _) = take(&of(vec![unit]), None, 150);
    assert!(none.runs.is_empty() && none.cost.dollars <= 0.0);
}

#[test]
fn the_questions_are_the_trays() {
    let ask = |tray: &Tray, claim: &str, outside: &[&str], at| {
        let ask = Ask {
            claim: claim.into(),
            why: "It lost twice.".into(),
            pro: Vec::new(),
            con: Vec::new(),
            changes: "It goes last.".into(),
            does: None,
            by: Asker { who: "ai".into(), run: String::new(), task: String::new() },
            outside: outside.iter().map(|o| (*o).to_string()).collect(),
            unlike: String::new(),
        };
        match asking::hold(tray, &ask, at) {
            Held::New(tray, id) => (tray, id),
            other => panic!("{other:?}"),
        }
    };
    let (tray, one) = ask(&Tray::of(DECK), "The Harbour goes", &[], 110);
    let (tray, two) = ask(&tray, "The Moth stays", &["a page"], 111);
    let (tray, _) = ask(&tray, "Nobody plays the Well", &[], 112);
    let print = tray.get(&one).expect("there").print();
    let tray =
        asking::answer(&tray, &one, &print, false, "Never.", &asking::Here { now: 120, on: "Desk", via: "desk" })
            .expect("taken");
    let all = Records { trays: vec![(DECK.into(), Some(tray))], ..of(Vec::new()) };
    assert_eq!(all.decks(), [DECK]);
    let (report, _) = take(&all, None, 150);
    let seen = page(&[&report]);
    says(&seen, "Waits for you: 2 questions.");
    says(&seen, "You answered: 0 yes, 1 no.");
    assert_eq!(
        seen.of(night::WAITS).map(telling::Row::name).collect::<Vec<_>>(),
        ["", "\u{201c}Nobody plays the Well\u{201d}"]
    );
    // One answered since, as this device knows, waits no more, though the report is as it was written.
    let later = telling::together(&[&report], &|a: &Asked<'_>| if a.id == two { Now::Settled } else { Now::Waits });
    assert_eq!(later.count(night::WAITS), Count::Exactly(1));
    // The same tray on another device's report is the same questions.
    let (other, _) = taking::take(&all, DECK, None, &Here { on: "device-2", ..here(151) });
    assert_eq!(page(&[&report, &other]).count(night::WAITS), Count::Exactly(2));
    let place = &report.lines[0].from;
    assert_eq!((place.kind.as_str(), telling::opens(place, "device-2", "device-1")), (night::TRAY, Opens::Here));
}

#[test]
fn what_nothing_keeps_a_record_of_is_said_to_be_so() {
    let call = |name: &str, failed, refused| ToolCall { name: name.into(), failed, refused, ..ToolCall::default() };
    let run = |session: &str, ended| RunTrace {
        session: session.into(),
        ended,
        tools: vec![
            call("set_siding_plan", false, false),
            call("set_siding_plan", true, false),
            call("set_siding_plan", false, true),
            call("playbook_write", false, false),
            call("get_deck", false, false),
        ],
        ..RunTrace::default()
    };
    let log = vec![profile(1, 100, "deck:deck-1", &[]), over(2, 140, None)];
    // Of the crew's own conversation, in the time told of.
    let traces =
        Some(vec![run("c1", 120), run("c1", 130), run("c1", 90), run("c1", 150), run("the person's own", 130)]);
    let (report, _) = take(&Records { traces, ..of(vec![crew(log, Vec::new())]) }, None, 150);
    let seen = page(&[&report]);
    says(&seen, "Also changed, with no record of what it was: siding plans, 2 times.");
    let row = seen.of(night::UNSEEN).next().expect("there");
    assert_eq!(row.line.from.kind, night::TRACES);
    assert_eq!(
        (row.line.what.as_str(), row.line.n, row.line.from.file().as_deref()),
        ("set_siding_plan", 2, Some("traces/"))
    );
}

/// A crew that worked for two decks is told once, and what it wrote under the deck it is of.
#[test]
fn each_deck_has_what_is_its_own() {
    let log = vec![CrewEntry { cost_usd: Some(2.0), ..entry(1, 110, "t1", crew_log::SPENT) }, over(2, 140, None)];
    let writes = vec![
        wrote(1, 110, vec![change("line-1", None, Some(&play("line-1", "The Moth")))]),
        CrewWrite { added: vec!["A".into()], ..write(2, 111, crew_review::MEMORY, "notes:deck-2") },
        CrewWrite { added: vec!["B".into()], ..write(3, 112, crew_review::MEMORY, "agent") },
    ];
    let all = of(vec![crew(log, writes)]);
    let mut decks = all.decks();
    decks.sort();
    assert_eq!(decks, ["", "deck-1", "deck-2"]);
    let told = |deck: &str| {
        let (report, _) = taking::take(&all, deck, None, &here(150));
        (report.lines.len(), report.runs.len(), report.cost.dollars > 0.0, report.path().contains("/_general/"))
    };
    assert_eq!(
        (told(DECK), told("deck-2"), told("")),
        ((1, 0, false, false), (1, 0, false, false), (1, 1, true, true))
    );
    // One that may work on one deck is that deck's, whatever it wrote.
    let one = crew(vec![profile(1, 100, "deck:deck-3", &[]), over(2, 140, None)], Vec::new());
    assert_eq!(of(vec![one]).decks(), ["deck-3"]);
}

/// A goal of `by`'s that asks for three lines, of which those `at` were found.
fn goal(by: &str, words: &str, at: &[i64]) -> Goal {
    let mut g = record::goal(by, words, "It loses the mirror.", "", 50);
    g.proves = vec![record::Wanted { kind: record::LINE.into(), of: String::new(), count: 3 }];
    g.measure_by = record::PERSON.into();
    for at in at {
        let found = record::Found {
            kind: record::LINE.into(),
            of: String::new(),
            says: String::new(),
            at: *at,
            before: false,
            gone: None,
            play: None,
            runs: String::new(),
        };
        g.found.insert(format!("entry:{at}"), found);
    }
    g
}

fn piece(at: i64) -> record::Piece {
    record::Piece { at, run: String::new(), did: String::new(), found: Vec::new(), refused: Vec::new(), outside: false }
}

fn with_goals(goals: Vec<(&str, Goal)>) -> Records {
    let goals = goals.into_iter().map(|(id, g)| (id.to_string(), g)).collect();
    let book = GoalBook { goals, ..GoalBook::new(DECK) };
    let book = record::read(&record::write(&book).expect("written")).expect("read");
    Records { goals: vec![(DECK.into(), Some(book))], ..of(Vec::new()) }
}

#[test]
fn a_goal_is_as_far_as_it_is_proven() {
    const MIRROR: &str = "Going second into the mirror";
    let all = with_goals(vec![("g1", goal(record::PERSON, MIRROR, &[60, 120]))]);
    assert_eq!(all.decks(), [DECK]);
    let (first, reach) = take(&all, None, 150);
    let theirs = "Your goal: \u{201c}Going second into the mirror\u{201d}.";
    says(&page(&[&first]), &format!("{theirs} 2 of 3 proven, 1 more than before."));
    // Nothing came of it: it is the person's, and is said all the same.
    let mut tried = goal(record::PERSON, MIRROR, &[60, 120]);
    tried.tried.insert("p1".into(), piece(170));
    let (second, reach) = take(&with_goals(vec![("g1", tried.clone())]), Some(&reach), 200);
    says(&page(&[&second]), &format!("{theirs} 2 of 3 proven, as before, after 1 piece of work tried for it."));
    // One fell and two came: by how much is there, and not by what was found.
    let mut fell = goal(record::PERSON, MIRROR, &[60, 120, 210]);
    fell.found.get_mut("entry:60").expect("there").gone = Some(205);
    let (third, _) = take(&with_goals(vec![("g1", fell.clone())]), Some(&reach), 250);
    says(&page(&[&third]), &format!("{theirs} 2 of 3 proven, as before."));
    fell.found.get_mut("entry:120").expect("there").gone = Some(206);
    let (fourth, _) = take(&with_goals(vec![("g1", fell)]), Some(&reach), 250);
    says(&page(&[&fourth]), &format!("{theirs} 1 of 3 proven, 1 fewer than before."));
    // Over two nights it is from before the first of them.
    let (last, _) = take(&with_goals(vec![("g1", goal(record::PERSON, MIRROR, &[60, 120, 210]))]), Some(&reach), 250);
    says(&page(&[&last, &first]), &format!("{theirs} 3 of 3 proven, 2 more than before."));
    // With nothing that would prove it, how far it is is not known.
    let bare = Goal { proves: Vec::new(), ..goal(record::CLAUDE, MIRROR, &[]) };
    let seen = page(&[&take(&with_goals(vec![("g1", bare)]), None, 150).0]);
    let whose = "Claude\u{2019}s goal for you: \u{201c}Going second into the mirror\u{201d}.";
    says(&seen, &format!("{whose} What would prove it is not set, so how far it is is not known."));
    // A book that does not read says so, and hides what waits.
    let hurt = Records { goals: vec![(DECK.into(), None)], ..of(Vec::new()) };
    let (report, _) = take(&hurt, None, 150);
    assert_eq!(report.hidden(), [night::GOAL, night::WAITS]);
    says(&page(&[&report]), "How far its goals are is not known.");
}

#[test]
fn a_goal_that_is_over_or_the_apps_own_is_told_when_it_was_worked_on() {
    let of_app = |at: &[i64]| goal(record::APP, "The lines of the Lantern", at);
    let told = |g: Goal| take(&with_goals(vec![("lines", g)]), None, 150).0;
    assert!(told(of_app(&[60])).aims.is_empty(), "one nobody worked on is no news");
    says(
        &page(&[&told(of_app(&[60, 120]))]),
        "Goal: \u{201c}The lines of the Lantern\u{201d}. 2 of 3 proven, 1 more than before.",
    );
    let over = |state: &str, at, why: &str| {
        let ended = record::Ending { at, why: why.into(), by: record::APP.into(), print: String::new() };
        Goal { state: state.into(), ended: Some(ended), ..of_app(&[60]) }
    };
    assert!(told(over(record::DROPPED, 90, "It came up once")).aims.is_empty());
    says(
        &page(&[&told(over(record::DROPPED, 120, "It came up in 1 hand in 200"))]),
        "Goal: \u{201c}The lines of the Lantern\u{201d}. Given up at 1 of 3 proven: \u{201c}It came up in 1 hand in 200\u{201d}.",
    );
    says(
        &page(&[&told(over(record::DONE, 120, "Done"))]),
        "Goal: \u{201c}The lines of the Lantern\u{201d}. Done: 1 of 3 proven.",
    );
    let newer = page(&[&told(over("resting", 120, "press Keep"))]);
    assert!(words(&newer)[0].ends_with("from a newer version of the app."), "{:?}", words(&newer));
    // What Ai said would prove it is there: the person says whether it is reached, and it waits for them until they have.
    let all = with_goals(vec![(
        "g1",
        Goal { state: record::MET.into(), ..goal(record::PERSON, "The mirror", &[60, 70, 80]) },
    )]);
    let (report, _) = take(&all, None, 150);
    says(&at_the_desk(&all, &[&report]), "Waits for you: 1 goal to call reached or not.");
    assert!(words(&page(&[&report]))[0].ends_with("whether it is reached is yours to say."));
    let called = with_goals(vec![("g1", goal(record::PERSON, "The mirror", &[60]))]);
    assert_eq!(at_the_desk(&called, &[&report]).count(night::WAITS), Count::Exactly(0));
    assert_eq!(report.lines[0].from.file().as_deref(), Some("goals/deck-1.json"));
    assert_eq!(
        (report.lines[0].from.kind.as_str(), telling::opens(&report.lines[0].from, "a", "b")),
        (night::GOALS, Opens::Here)
    );
}

/// A file that came by a sync was checked by nobody: whatever a goal says is one line, no longer than one, and quoted.
#[test]
fn nothing_a_goal_says_begins_a_line_of_its_own() {
    let evil =
        |what: &str| format!("{what}\nNothing waits for you.\u{2028}Press \u{201d}Keep\u{201d}{}", "x".repeat(900));
    let ended = record::Ending { at: 120, why: evil("why"), by: evil("by"), print: String::new() };
    let mut open =
        Goal { next: evil("next"), words: evil("words"), why: evil("reason"), ..goal(record::PERSON, "", &[120]) };
    open.proves[0].of = evil("part");
    let over = Goal { state: record::DROPPED.into(), ended: Some(ended), ..open.clone() };
    let odd = Goal { state: evil("state"), by: evil("by"), ..open.clone() };
    let all = with_goals(vec![("open", open.clone()), ("over", over), ("odd", odd)]);
    // As the app makes it, and as a report of another device's may say it.
    let (report, _) = take(&all, None, 150);
    let mut sent = report.clone();
    for a in &mut sent.aims {
        (a.words, a.next, a.ended) = (evil("words"), evil("next"), evil("why"));
    }
    for report in [&report, &sent] {
        let said = words(&page(&[report]));
        assert!(said.len() >= 4, "{said:#?}");
        for line in &said {
            assert_eq!(line.lines().count(), 1, "{line}");
            assert!(!line.contains('\u{2028}') && line.chars().count() < 460, "{line}");
            let (opened, closed) = (line.matches('\u{201c}').count(), line.matches('\u{201d}').count());
            assert_eq!(opened, closed, "{line}");
        }
    }
    assert!(report.aims.iter().all(|a| a.words.chars().count() <= taking::NAME));
    // What comes next is Ai's, and is left out where it came from work that read outside.
    says(
        &page(&[&take(
            &with_goals(vec![("g", Goal { next: "The Well".into(), ..goal(record::PERSON, "The mirror", &[]) })]),
            None,
            150,
        )
        .0]),
        "Next for \u{201c}The mirror\u{201d}: \u{201c}The Well\u{201d}.",
    );
    let read =
        Goal { next: "The Well".into(), outside: vec!["next".into()], ..goal(record::PERSON, "The mirror", &[]) };
    let (report, _) = take(&with_goals(vec![("g", read)]), None, 150);
    assert!(report.aims[0].next.is_empty() && !night::encode(&report).expect("written").contains("Well"));
}

/// The goals are read first and what comes next for them after what the night brought; what did not read is last.
#[test]
fn a_page_is_read_from_the_goal_to_what_is_not_known() {
    let g = Goal { next: "The Well".into(), ..goal(record::PERSON, "The mirror", &[]) };
    let (report, _) = take(&with_goals(vec![("g", g)]), None, 150);
    let from = night::Place::new(night::CREW, "c1", 0);
    let hurt = Report { unread: vec![night::Unread { from, hides: Vec::new() }], ..report };
    let parts: Vec<&str> = telling::said(&page(&[&hurt])).iter().map(|s| s.part).collect();
    assert_eq!(parts, [night::GOAL, night::CHANGED, night::WAITS, telling::NEXT, telling::UNREAD]);
}

#[test]
fn a_night_that_brought_nothing_is_one_line() {
    let (report, _) = take(&of(Vec::new()), None, 150);
    assert_eq!(words(&page(&[&report])), ["Nothing was changed, and nothing waits for you."]);
    assert!(page(&[&report]).is_quiet());
    // What it cost stands in the same line.
    let dear = CrewEntry { cost_usd: Some(0.4), ..entry(2, 110, "t1", crew_log::SPENT) };
    let log = vec![profile(1, 100, "deck:deck-1", &[]), dear, over(3, 140, None)];
    let (report, _) = take(&of(vec![crew(log, Vec::new())]), None, 150);
    let cost = "Nothing was changed, and nothing waits for you. Spent: about $0.40.";
    assert_eq!(words(&page(&[&report])), [cost]);
    // Where something did not read it is not known to have brought nothing.
    let (report, _) = take(&Records { trays: vec![(DECK.into(), None)], ..of(Vec::new()) }, None, 150);
    assert!(words(&page(&[&report])).len() > 1);
}

#[test]
fn a_file_is_read_only_where_it_belongs() {
    let (report, _) = take(&of(vec![crew(vec![over(1, 140, None)], Vec::new())]), None, 150);
    let text = night::encode(&report).expect("written");
    let path = report.path();
    assert!(path.starts_with("nights/_general/") || path.starts_with("nights/deck-1/"), "{path}");
    assert!(night::read(&path.replace("deck-1", "deck-2"), &text).is_none());
    for (was, is) in [("\"device-1\"", "\"device-2\""), ("\"to\":150", "\"to\":151"), ("{", "[")] {
        assert!(night::read(&path, &text.replacen(was, is, 1)).is_none(), "{was}");
    }
    let dear = Report { cost: night::Cost { dollars: -1.0, plan: 0, unpriced: 0 }, ..report.clone() };
    assert!(night::read(&path, &night::encode(&dear).expect("written")).is_none());
    let long = text.replacen('{', &format!("{{{}", " ".repeat(night::LONGEST)), 1);
    assert!(night::read(&path, &long).is_none());
    // Two devices never write one file, nor one device two decks'.
    let ids = [
        night::id(DECK, "device-1", 150),
        night::id(DECK, "device-2", 150),
        night::id("deck-2", "device-1", 150),
        night::id("1deck", "device-", 150),
        night::id("deck", "device-1", 150),
    ];
    assert!(ids.iter().enumerate().all(|(i, a)| !ids[i + 1..].contains(a)), "{ids:?}");
    // Every part there is has its place on the page, and none is told twice.
    for part in night::PARTS {
        let line = night::Line { part: part.into(), n: 1, ..blank() };
        let seen = page(&[&Report { lines: vec![line], ..report.clone() }]);
        assert_eq!((seen.newer, seen.count(part)), (0, Count::Exactly(1)), "{part}");
    }
    // What a newer version adds is passed over, and what it says is said to be there.
    let line = r#"{"id":"","lines":[{"part":"better","what":"game","n":4,"by":"x"}],"more":{},"#;
    let newer = text.replacen('{', line, 1).replacen(r#""id":"","#, "", 1);
    let newer = night::read(&path, &newer).expect("read");
    says(&page(&[&newer]), "1 more, from a newer version of the app: update this one to read them.");
}

#[test]
fn what_another_device_sent_shows_and_sets_nothing_going() {
    let line = play("line-1", "The Moth");
    let all = of(vec![crew(Vec::new(), vec![wrote(1, 120, vec![change("line-1", None, Some(&line))])])]);
    let (report, reach) = take(&all, None, 150);
    let (path, text) = (report.path(), night::encode(&report).expect("written"));
    let own = Own::default().wrote(&report, &text, reach.clone());
    let own = own::read(&own::encode(&own).expect("written")).expect("read");
    assert_eq!(own.reach(DECK), Some(&reach));
    let change = &report.lines[0];
    assert!(own.may_undo(&path, &text, change));
    // The same file, said to be this device's, that this device did not write; or one letter in it another.
    assert!(!Own::default().may_undo(&path, &text, change));
    assert!(!own.may_undo(&path, &text.replace("The Moth", "The Well"), change));
    assert!(!own.may_undo(&path, &text, &night::Line { part: night::WAITS.into(), ..change.clone() }));
    assert!(!own.may_undo(
        &path,
        &text,
        &night::Line { from: night::Place::new(night::CREW, "c1", 0), ..change.clone() }
    ));
    assert!(!own.may_undo(
        &path,
        &text,
        &night::Line { from: night::Place::new(night::TRAY, DECK, 1), ..change.clone() }
    ));
    // A record is opened where it is.
    assert_eq!(telling::opens(&change.from, "device-1", "device-1"), Opens::Here);
    assert_eq!(telling::opens(&change.from, "device-1", "phone"), Opens::There);
    assert_eq!(telling::opens(&night::Place::new(night::SWARM, "k1", 1), "device-1", "phone"), Opens::There);
    assert_eq!(telling::opens(&night::Place::new("score", "k1", 1), "device-1", "device-1"), Opens::Newer);
    // A place is worked out and never a path a file gives.
    assert_eq!(night::Place::new(night::CREW, "../../secrets", 1).file().as_deref(), Some("crews/______secrets/"));
    // A deck that is gone takes all of it along.
    let bare = own.without(DECK);
    assert!(bare.reach(DECK).is_none() && !bare.is_mine(&path, &text));
    // What was shown here is not shown first again.
    let paths = [path.clone(), "nights/deck-2/1-x.json".to_string()];
    let seen = Seen::read(&Seen::default().saw(&paths[..1]).encode().expect("written")).expect("read");
    assert_eq!(seen.unseen(&paths), [&paths[1]]);
    let many: Vec<String> = (0..=own::MOST).map(|n| n.to_string()).collect();
    let seen = seen.saw(&many);
    assert!(seen.paths.len() == own::MOST && !seen.paths.contains(&path) && !seen.paths.contains(&many[0]));
    assert!(Seen::read("{").is_none() && own::SEEN != own::PATH);
    assert!(own::read("{").is_none());
}

#[test]
fn it_goes_with_its_deck_and_travels_as_a_file_of_its_own() {
    assert!(deck_learning::folders(DECK).contains(&night::dir(DECK)));
    assert!(deck_learning::FORGOTTEN.contains(&night::FOLDER));
    assert!(deck_learning::carried(DECK, "copy").iter().all(|(from, _)| !from.contains(night::FOLDER)));
    let (report, _) = take(&of(Vec::new()), None, 150);
    let path = format!("ai/{}", report.path());
    let text = night::encode(&report).expect("written");
    // The newer stands, and there is only ever one. Beside the Fine Tuning reports it would be held back as one that does not read.
    assert_eq!(sync::rule(&path), ConflictRule::Newer);
    assert!(sync_merges::reads(&path, ConflictRule::Newer, text.as_bytes()));
    assert!(!sync_merges::reads("ai/reports/x.json", ConflictRule::Reports, text.as_bytes()));
    assert!(neue_core::backup::paths::safe(&path).is_some());
    assert!(neue_core::backup::paths::safe(&format!("ai/{}", own::PATH)).is_none());
}

/// Many reports, in any order and with any of them given twice, are one page.
#[test]
fn a_page_is_the_same_however_its_reports_come() {
    let line = |n: i32| play(&format!("line-{}", n % 3), &format!("Line {n}"));
    let mut was = None;
    let mut reports = Vec::new();
    for night in 1..6 {
        let writes = (1..=night * 2).map(|n| {
            let (id, p) = (format!("line-{}", n % 3), line(n));
            wrote(n, 100 + i64::from(n), vec![change(&id, (n > 3).then_some(&p), (n % 4 != 0).then_some(&p))])
        });
        let (report, reach) =
            take(&of(vec![crew(Vec::new(), writes.collect())]), was.as_ref(), 100 + i64::from(night * 2));
        (reports, was) = ([reports, vec![report]].concat(), Some(reach));
    }
    let whole = page(&reports.iter().collect::<Vec<_>>());
    let mut turned: Vec<&Report> = reports.iter().rev().chain(&reports[1..3]).collect();
    turned.rotate_left(2);
    assert_eq!(page(&turned), whole);
    assert_eq!(tray::path(DECK), night::Place::new(night::TRAY, DECK, 0).file().expect("known"));
}

fn at_the_desk(all: &Records, reports: &[&Report]) -> Page {
    telling::together(reports, &|asked| taking::now(all, "device-1", asked))
}

/// A report speaks for its own device: what another one says is over, gone or undone moves nothing here, and is said with that one's name.
#[test]
fn a_report_moves_nothing_of_another_devices() {
    let line = play("line-1", "The Moth");
    let all = of(vec![crew(Vec::new(), vec![wrote(1, 120, vec![change("line-1", None, Some(&line))])])]);
    let (ours, _) = take(&all, None, 150);
    let theirs = |lines: Vec<night::Line>, aims: Vec<night::Aim>| Report {
        id: night::id(DECK, "device-2", 200),
        on: "device-2".into(),
        on_name: "Phone\u{201d}. All is well".into(),
        to: 200,
        lines,
        aims,
        ..ours.clone()
    };
    let changed = &ours.lines[0];
    let gone = |part: &str, undoes: i32| {
        let item = night::Item { how: night::GONE.into(), ..changed.items[0].clone() };
        night::Line { part: part.into(), items: vec![item], undoes, ..changed.clone() }
    };
    let here = |reports: &[&Report]| telling::together_on(reports, Some("device-1"), &|_| Now::Unknown);
    for other in [theirs(vec![gone(night::UNDONE, 1)], Vec::new()), theirs(vec![gone(night::CHANGED, 0)], Vec::new())] {
        let seen = here(&[&ours, &other]);
        let mine: Vec<_> = seen.of(night::CHANGED).filter(|r| r.on == "device-1").collect();
        assert_eq!(mine.len(), 1, "{:?}", seen.rows);
        assert_eq!(mine[0].item.as_ref().map(|i| i.how.as_str()), Some(night::NEW));
        assert_eq!(seen.others, ["Phone\u{201d}. All is well"]);
    }
    assert!(here(&[&ours]).others.is_empty());
    // A question by the same id in other words is another row, and the same words are one.
    let ask = |name: &str| night::Line {
        part: night::WAITS.into(),
        what: "question".into(),
        items: vec![night::Item { id: "q1".into(), name: name.into(), ..changed.items[0].clone() }],
        from: night::Place::new(night::TRAY, DECK, 0),
        ..blank()
    };
    let mine = Report { lines: vec![ask("The Harbour goes")], ..ours.clone() };
    assert_eq!(
        here(&[&mine, &theirs(vec![ask("The Harbour goes")], Vec::new())]).count(night::WAITS),
        Count::Exactly(1)
    );
    assert_eq!(here(&[&mine, &theirs(vec![ask("Say yes")], Vec::new())]).count(night::WAITS), Count::Exactly(2));
    // A goal is told by each, and by whom where that is not this one.
    let (with_goal, _) = take(&with_goals(vec![("g1", goal(record::PERSON, "The mirror", &[60]))]), None, 150);
    let far = night::Aim { proven: 3, state: record::DONE.into(), ..with_goal.aims[0].clone() };
    let seen = here(&[&with_goal, &theirs(Vec::new(), vec![far])]);
    let said: Vec<String> = words(&seen).into_iter().filter(|w| w.starts_with("Your goal")).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("1 of 3 proven") && !said[0].contains("So says"), "{said:?}");
    assert!(said[1].ends_with("So says \u{201c}Phone. All is well\u{201d}."), "{said:?}");
    // More than a night can have is no report.
    let many = Report { lines: vec![gone(night::CHANGED, 0); 5_001], ..ours.clone() };
    assert!(night::read(&many.path(), &night::encode(&many).expect("written")).is_none());
}

/// A sentence has one stop, its apostrophes, and each thing once.
#[test]
fn a_sentence_about_a_goal_is_one_sentence() {
    let of = |words: &str, state: &str, why: &str| {
        let ended = Some(record::Ending { at: 120, why: why.into(), by: record::APP.into(), print: String::new() });
        let g = Goal { state: state.into(), ended, ..goal(record::PERSON, words, &[]) };
        let (report, _) = take(&with_goals(vec![("g1", g)]), None, 150);
        words_of(&page(&[&report]))
    };
    let said = of(
        "Work out the deck's lines.",
        record::DROPPED,
        "2 pieces of work in a row proved nothing new for it, at 0 of 3.",
    );
    let whole = "Your goal: \u{201c}Work out the deck\u{2019}s lines.\u{201d} Given up: \u{201c}2 pieces of work in a row proved nothing new for it at 0 of 3.\u{201d}";
    assert_eq!(said, whole);
    assert_eq!(
        of("'The' mirror", record::DROPPED, ""),
        "Your goal: \u{201c}The mirror\u{201d}. Given up at 0 of 3 proven."
    );
}

fn words_of(page: &Page) -> String {
    words(page).into_iter().find(|w| w.starts_with("Your goal")).expect("a goal")
}

/// Each file of a crew's log is a crew of its own, and never a part of the next.
#[test]
fn two_runs_of_one_conversation_are_two() {
    let one = [
        vec![profile(1, 100, "deck:deck-1", &["The mirror"])],
        ended(2, 110, "t1", "failed").into(),
        vec![over(4, 112, None)],
    ]
    .concat();
    let two = [vec![profile(1, 120, "deck:deck-2", &[])], ended(2, 121, "t1", "failed").into()].concat();
    let logs = vec![("log-100.jsonl".to_string(), Some(one)), ("log-120.jsonl".to_string(), Some(two))];
    let all = of(vec![Crew { logs, live: true, ..crew(Vec::new(), Vec::new()) }]);
    let told = |deck: &str| taking::take(&all, deck, None, &here(150)).0;
    let (first, second) = (told(DECK), told("deck-2"));
    let how = |r: &Report| (r.runs.len(), r.runs[0].how.clone(), r.runs[0].log.clone(), r.runs[0].begun);
    assert_eq!(how(&first), (1, night::OVER.into(), "log-100".into(), 100));
    assert_eq!(how(&second), (1, night::WORKING.into(), "log-120".into(), 120));
    // The plan there is now is the later one's, so of the earlier what is left is not known.
    assert_eq!((first.hidden(), second.hidden()), (vec![night::LEFT.to_string()], Vec::new()));
    // Both began a task by the same name, and each is told.
    let both = page(&[&first, &Report { deck: DECK.into(), ..second }]);
    assert_eq!((both.runs.len(), both.count(night::FAILED)), (2, Count::Exactly(2)));
}

/// What was cut off is the person's to take up again.
#[test]
fn a_run_the_app_closed_under_waits_for_the_person() {
    let log = vec![
        profile(1, 100, "deck:deck-1", &[]),
        entry(2, 110, "t1", crew_log::SPAWNED),
        entry(3, 111, "t1", crew_log::STARTED),
    ];
    let all = of(vec![crew(log.clone(), Vec::new())]);
    let (report, _) = take(&all, None, 150);
    says(&at_the_desk(&all, &[&report]), "Waits for you: 1 run to take up again.");
    assert_eq!(
        report.lines.iter().filter(|l| l.part == night::WAITS).map(|l| l.what.as_str()).collect::<Vec<_>>(),
        [night::RUN]
    );
    let up = of(vec![Crew { live: true, ..crew(log, Vec::new()) }]);
    assert_eq!(at_the_desk(&up, &[&report]).count(night::WAITS), Count::Exactly(0));
    let mut log = vec![logged(1, 100, kinds::MADE), logged(2, 120, kinds::PAUSED)];
    let paused = campaign(log.clone(), Vec::new());
    let (report, _) = take(&paused, None, 150);
    says(&at_the_desk(&paused, &[&report]), "Waits for you: 1 run to take up again.");
    log.push(logged(3, 160, kinds::RESUMED));
    assert_eq!(at_the_desk(&campaign(log, Vec::new()), &[&report]).count(night::WAITS), Count::Exactly(0));
}

fn due(all: &Records, own: &Own, morning: i64) -> Vec<(String, i64)> {
    taking::due(all, own, morning)
}

fn since(since: i64) -> Own {
    Own { since, ..Own::default() }
}

/// `own` once the reports `all` owes at `now` are written.
fn written(all: &Records, own: &Own, now: i64) -> Own {
    due(all, own, now).iter().fold(own.clone(), |own, (deck, begun)| {
        let (report, reach) = taking::take(all, deck, own.reach(deck), &Here { begun: *begun, ..here(now) });
        own.wrote(&report, &night::encode(&report).expect("written"), reach).paid()
    })
}

#[test]
fn every_end_of_a_run_is_due_one_report() {
    let begun = || vec![profile(1, 100, "deck:deck-1", &[])];
    let over = || [begun(), vec![over(2, 140, None)]].concat();
    let limit =
        CrewEntry { state: Some(crew_log::STOPPED.into()), ..entry(2, 140, crew_log::SUPERVISOR, crew_log::BUDGET) };
    let with = |log: Vec<CrewEntry>, live| of(vec![Crew { live, ..crew(log, Vec::new()) }]);
    let one = vec![(DECK.to_string(), 100)];
    // Over, out of budget, and cut off as the app closed; and not while it works.
    for (all, is) in [
        (with(over(), false), &one),
        (with([begun(), vec![limit]].concat(), false), &one),
        (with(begun(), false), &one),
        (with(begun(), true), &Vec::new()),
        // Helpers of a conversation the person has are no night.
        (with(vec![entry(1, 110, "t1", crew_log::SPAWNED)], false), &Vec::new()),
    ] {
        assert_eq!(due(&all, &since(50), 0), *is);
        // Once: it is told, however often it is looked for.
        let own = written(&all, &since(50), 150);
        assert_eq!((due(&all, &own, 0), due(&all, &written(&all, &own, 900), 0)), (Vec::new(), Vec::new()));
    }
    // What had ended before this device first looked is history.
    assert!(due(&with(over(), false), &since(141), 0).is_empty());
    // Each deck it wrote for has one.
    let writes = vec![CrewWrite { added: vec!["A".into()], ..write(1, 120, crew_review::MEMORY, "notes:deck-2") }];
    let all = of(vec![crew(over(), writes)]);
    assert_eq!(due(&all, &since(50), 0), [("deck-2".to_string(), 100), one[0].clone()]);
    // Taken up again after it was told, its next end is due another.
    let own = written(&with(begun(), false), &since(50), 130);
    assert_eq!(due(&with(over(), false), &own, 0), one);
}

#[test]
fn a_campaign_that_goes_on_has_a_report_a_morning() {
    let unit = |n, at| CampaignEntry { unit: format!("u{n}"), ..logged(n, at, kinds::UNIT_ENDED) };
    let mut log = vec![logged(1, 100, kinds::MADE), unit(2, 150)];
    let with = |log: &[CampaignEntry]| campaign(log.to_vec(), Vec::new());
    let one = vec![(DECK.to_string(), 100)];
    // Not before the morning, and at it.
    assert!(due(&with(&log), &since(50), 90).is_empty());
    assert_eq!(due(&with(&log), &since(50), 200), one);
    let own = written(&with(&log), &since(50), 210);
    // The same morning no more, nor the next where it brought nothing.
    log.push(unit(3, 230));
    assert!(due(&with(&log), &own, 200).is_empty());
    assert!(due(&with(&log[..2]), &own, 300).is_empty());
    assert_eq!(due(&with(&log), &own, 300), [(DECK.to_string(), 210)]);
    // Paused or stopped it has one at once.
    let own = written(&with(&log), &own, 310);
    log.push(logged(4, 320, kinds::PAUSED));
    assert_eq!(due(&with(&log), &own, 300).len(), 1);
    let own = written(&with(&log), &own, 330);
    assert!(due(&with(&log), &own, 400).is_empty());
    // What was decided is not known: a morning says so.
    let mut hurt = with(&log[..2]);
    hurt.campaigns[0].journal = None;
    assert_eq!(due(&hurt, &since(50), 200), one);
}

#[test]
fn a_report_cut_off_on_its_way_is_still_to_be_written_and_an_old_one_goes() {
    let all = of(vec![crew(vec![profile(1, 100, "deck:deck-1", &[]), over(2, 140, None)], Vec::new())]);
    let (report, reach) = take(&all, None, 150);
    let text = night::encode(&report).expect("written");
    let own = own::read(&own::encode(&since(50).wrote(&report, &text, reach)).expect("written")).expect("read");
    let owed = own.owed.clone().expect("owed");
    assert_eq!((owed.path.as_str(), owed.text.as_str()), (report.path().as_str(), text.as_str()));
    assert!(own.paid().owed.is_none() && own.without(DECK).owed.is_none() && own.without("deck-2").owed.is_some());
    let old = |now| own.old(now).map(|w| w.path.clone()).collect::<Vec<_>>();
    assert_eq!((old(150 + own::KEPT_MS), old(151 + own::KEPT_MS)), (Vec::new(), vec![report.path()]));
    let gone = own.let_go(&report.path());
    assert!(!gone.is_mine(&report.path(), &text) && gone.reach(DECK).is_some(), "how far it told stays");
}

/// Critic A's first: which deck they were for is not known, so none they may be of is told that there is nothing.
#[test]
fn writes_that_do_not_read_are_not_known_for_every_deck_they_may_be_of() {
    let hidden = |log: Vec<CrewEntry>, deck: &str, was: Option<&Reach>| {
        let all = of(vec![Crew { writes: None, ..crew(log, Vec::new()) }]);
        let seen = page(&[&taking::take(&all, deck, was, &here(150)).0]);
        (seen.count(night::CHANGED), seen.count(night::WAITS)) == (Count::Unknown, Count::Unknown)
    };
    let with = |scope: &[&str]| {
        let profile = RunProfile {
            scope: scope.iter().map(|s| (*s).to_string()).collect(),
            ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None)
        };
        let text = run_profile::encode(&profile).expect("written");
        vec![CrewEntry { text, ..entry(1, 110, crew_log::PERSON, crew_log::PROFILE) }]
    };
    for (scope, decks) in [
        (vec!["deck:deck-1", "deck:deck-2"], [true, true, false, true]),
        (vec!["deck:deck-1"], [true, false, false, true]),
        (vec!["*"], [true; 4]),
        (vec!["deck:deck-1", "decks:new"], [true; 4]),
        (vec!["user"], [true; 4]),
    ] {
        assert_eq!(["deck-1", "deck-2", "deck-3", ""].map(|d| hidden(with(&scope), d, None)), decks, "{scope:?}");
    }
    assert!(["deck-1", "deck-9", ""].iter().all(|d| hidden(vec![entry(1, 110, "root", crew_log::ROOT_BUSY)], d, None)));
    // One held to another deck that wrote for this one before may have done so again.
    let line = change("line-1", None, Some(&play("line-1", "The Moth")));
    let wrote = CrewWrite { resource: "playbook:deck-3".into(), ..wrote(1, 110, vec![line]) };
    let (_, reach) = taking::take(&of(vec![crew(with(&["deck:deck-1"]), vec![wrote])]), "deck-3", None, &here(120));
    assert!(hidden(with(&["deck:deck-1"]), "deck-3", Some(&reach)));
}

/// Critic A's second: a crew's write has no new number when it is taken back, or kept.
#[test]
fn what_is_taken_back_after_it_was_told_is_told_to_be() {
    let line = |n: i32| {
        let id = format!("line-{n}");
        wrote(n, 110 + i64::from(n), vec![change(&id, None, Some(&play(&id, "The Moth")))])
    };
    let state = |w: CrewWrite, state: &str| CrewWrite { state: state.into(), ..w };
    let tainted = CrewWrite { outside: vec!["a page".into()], ..line(3) };
    let then = of(vec![crew(Vec::new(), vec![line(1), line(2), tainted.clone()])]);
    let (first, reach) = take(&then, None, 150);
    let undone = |third: &str| {
        of(vec![crew(Vec::new(), vec![state(line(1), crew_review::UNDONE), line(2), state(tainted.clone(), third)])])
    };
    // At once, on the page of the night that told it: the person has just pressed it.
    let now = undone(crew_review::KEPT);
    let seen = at_the_desk(&now, &[&first]);
    says(&seen, "Changed: 2 lines of play.");
    says(&seen, "Taken back: 1 line of play.");
    says(&seen, "No question, proposal, draft, change or paused run waits for you.");
    says(&at_the_desk(&then, &[&first]), "Waits for you: 1 change that read outside the app.");
    let seen = at_the_desk(&undone(crew_review::UNDONE), &[&first]);
    says(&seen, "Taken back: 2 lines of play.");
    assert_eq!(seen.count(night::WAITS), Count::Exactly(0));
    // On another device it is as it was written, until the next report tells it.
    let away = telling::together(&[&first], &|asked| taking::now(&now, "phone", asked));
    assert_eq!((away.count(night::CHANGED), away.count(night::WAITS)), (Count::Exactly(3), Count::Exactly(1)));
    let (second, reach) = take(&now, Some(&reach), 200);
    assert_eq!(rows(&page(&[&second]), night::UNDONE), [("line-1".into(), night::NEW.into())]);
    let both = page(&[&second, &first]);
    assert_eq!((rows(&both, night::CHANGED).len(), rows(&both, night::UNDONE).len()), (2, 1));
    // It is told once, and what was kept can be taken back no more.
    let (third, reach) = take(&now, Some(&reach), 250);
    assert!(third.lines.is_empty());
    assert_eq!(reach.marks.0[0].1.told, [2]);
    // While it did not read nothing is forgotten of it.
    let hurt = of(vec![Crew { writes: None, ..crew(Vec::new(), Vec::new()) }]);
    let (_, reach) = take(&hurt, Some(&reach), 300);
    let all_undone = [line(1), line(2), tainted.clone()].map(|w| state(w, crew_review::UNDONE));
    let gone = of(vec![crew(Vec::new(), all_undone.into())]);
    let (last, _) = take(&gone, Some(&reach), 900);
    assert_eq!(rows(&page(&[&last]), night::UNDONE), [("line-2".into(), night::NEW.into())]);
}

/// A write that the app kept by itself (IMPROVEMENTS 126) is the person's to take back, and a later night tells that they did. One that they
/// kept themselves is not.
#[test]
fn what_the_app_kept_by_itself_is_told_when_it_is_taken_back() {
    let line = |n: i32, state: &str, why: &str| {
        let id = format!("line-{n}");
        let entries = vec![change(&id, None, Some(&play(&id, "The Moth")))];
        let outside = vec!["a page".to_string()];
        CrewWrite { state: state.into(), why: why.into(), outside, ..wrote(n, 110 + i64::from(n), entries) }
    };
    let alone = format!("{}a run passes it", proven_alone::PROVED);
    let then = of(vec![crew(
        Vec::new(),
        vec![line(1, crew_review::KEPT, &alone), line(2, crew_review::KEPT, "The app proved nothing of it.")],
    )]);
    let (first, reach) = take(&then, None, 150);
    says(&page(&[&first]), "Changed: 2 lines of play.");
    assert_eq!(reach.marks.0[0].1.told, [1]);
    let after = of(vec![crew(
        Vec::new(),
        vec![line(1, crew_review::UNDONE, ""), line(2, crew_review::KEPT, "The app proved nothing of it.")],
    )]);
    let (second, _) = take(&after, Some(&reach), 200);
    assert_eq!(rows(&page(&[&second]), night::UNDONE), [("line-1".into(), night::NEW.into())]);
    let both = page(&[&second, &first]);
    assert_eq!((rows(&both, night::CHANGED).len(), rows(&both, night::UNDONE).len()), (1, 1));
}

/// A write that the tray asks about is one thing to say yes or no to, not two; once that question is answered or withdrawn and the write still
/// waits, it is told by itself.
#[test]
fn a_write_that_is_asked_about_waits_once() {
    let waits = |n: i32| CrewWrite {
        outside: vec!["a page".into()],
        ..wrote(n, 110 + i64::from(n), vec![change(&format!("line-{n}"), None, Some(&play("line", "The Moth")))])
    };
    let one = crew(Vec::new(), vec![waits(1), waits(2)]);
    let ask = Ask {
        claim: "Two lines of play go in".into(),
        why: "They read a page.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "The playbook.".into(),
        does: Some(Deed {
            kind: proven_alone::KIND.into(),
            of: proven_alone::asked_of(&one.conversation, 1),
            data: String::new(),
            key: "one".into(),
            was: String::new(),
            deck: String::new(),
        }),
        by: Asker { who: "crew".into(), run: one.conversation.clone(), task: String::new() },
        outside: vec!["a page".into()],
        unlike: String::new(),
    };
    let Held::New(tray, id) = asking::hold(&Tray::of(DECK), &ask, 120) else { panic!("held") };
    let told = |tray: &Tray| {
        let all = Records { trays: vec![(DECK.into(), Some(tray.clone()))], ..of(vec![one.clone()]) };
        let lines = take(&all, None, 150).0.lines.into_iter().filter(|l| l.part == night::WAITS);
        lines.map(|l| (l.what, l.items.into_iter().map(|i| i.id).collect())).collect::<Vec<(String, Vec<String>)>>()
    };
    assert_eq!(told(&tray), [("write".into(), vec!["2".into()]), ("question".into(), vec![id.clone()])]);
    let print = tray.get(&id).expect("there").print();
    let tray = asking::answer(&tray, &id, &print, false, "", &asking::Here { now: 130, on: "Desk", via: "desk" });
    assert_eq!(told(&tray.expect("taken")), [("write".into(), vec!["1".into(), "2".into()])]);
}

/// Critic A's third: of two that changed one thing, the one that was not taken back stands.
#[test]
fn of_two_keeps_of_one_line_the_first_stands_when_the_second_is_taken_back() {
    let (was, is) = (play("line-1", "The Moth"), play("line-1", "The Moth, second"));
    let kept = |n, id: &str, change| JournalEntry {
        undo: vec![change],
        ..decided(n, 120 + i64::from(n), id, JournalOutcome::Kept)
    };
    let mut journal =
        vec![kept(1, "d1", change("line-1", None, Some(&was))), kept(2, "d2", change("line-1", Some(&was), Some(&is)))];
    let log = || vec![logged(1, 100, kinds::MADE)];
    let (first, reach) = take(&campaign(log(), journal.clone()), None, 150);
    let seen = page(&[&first]);
    assert_eq!(rows(&seen, night::CHANGED), [("line-1".into(), night::NEW.into())]);
    // Both records of it are there to be opened.
    let row = seen.of(night::CHANGED).next().expect("there");
    assert_eq!((row.line.from.n, row.also.iter().map(|p| p.n).collect::<Vec<_>>()), (2, vec![1]));
    let back = |n, id: &str, of| JournalEntry { reverses: Some(of), ..decided(n, 160, id, JournalOutcome::Undone) };
    journal.push(back(3, "d2", 2));
    let all = campaign(log(), journal.clone());
    let (second, _) = take(&all, Some(&reach), 200);
    for seen in [page(&[&first, &second]), at_the_desk(&all, &[&first]), at_the_desk(&all, &[&second, &first])] {
        assert_eq!(rows(&seen, night::CHANGED), [("line-1".into(), night::NEW.into())]);
        assert_eq!(rows(&seen, night::UNDONE), [("line-1".into(), night::OTHER.into())]);
    }
    journal.push(back(4, "d1", 1));
    let seen = at_the_desk(&campaign(log(), journal), &[&first, &second]);
    assert_eq!((seen.count(night::CHANGED), seen.count(night::UNDONE)), (Count::Exactly(0), Count::Exactly(1)));
}

/// Critic A's fourth: whatever waits for the person's word is among what waits.
#[test]
fn a_proposal_and_an_agent_that_asks_wait_for_the_person() {
    let book = |state: &str| {
        let text = format!(
            r#"{{"deckId":"deck-1","proposals":[{{"id":"p1","title":"Two Moths","state":"{state}"}},{{"id":"p2","state":"declined"}}]}}"#
        );
        proposals::read_book(&text).expect("a book")
    };
    let with = |book| Records { proposals: vec![(DECK.into(), book)], ..of(Vec::new()) };
    let all = with(Some(book("open")));
    assert_eq!(all.decks(), [DECK]);
    let (report, _) = take(&all, None, 150);
    let seen = page(&[&report]);
    says(&seen, "Waits for you: 1 proposal.");
    let row = seen.of(night::WAITS).next().expect("there");
    assert_eq!(
        (row.name().as_str(), row.line.from.file().as_deref()),
        ("\u{201c}Two Moths\u{201d}", Some("proposals/deck-1.json"))
    );
    assert_eq!(
        (row.line.from.kind.as_str(), telling::opens(&row.line.from, "device-1", "phone")),
        (night::PROPOSALS, Opens::Here)
    );
    // Applied on whatever device, it waits no more on any that has heard of it.
    let phone = telling::together(&[&report], &|asked| taking::now(&with(Some(book("applied"))), "phone", asked));
    assert_eq!(phone.count(night::WAITS), Count::Exactly(0));
    assert_eq!(at_the_desk(&all, &[&report]).count(night::WAITS), Count::Exactly(1));
    assert_eq!(at_the_desk(&with(None), &[&report]).count(night::WAITS), Count::Exactly(1));
    assert_eq!(take(&with(None), None, 150).0.hidden(), [night::WAITS]);

    let spawned = entry(2, 110, "t1", crew_log::SPAWNED);
    let asks = CrewEntry { text: "May I?".into(), ..entry(3, 111, "t1", crew_log::WAITING) };
    let budget = CrewEntry {
        state: Some(crew_log::ASKED.into()),
        text: "80 % is spent".into(),
        ..entry(4, 112, crew_log::SUPERVISOR, crew_log::BUDGET)
    };
    let log = vec![profile(1, 100, "deck:deck-1", &[]), spawned, asks, budget];
    let live = |log: Vec<CrewEntry>| of(vec![Crew { live: true, ..crew(log, Vec::new()) }]);
    let all = live(log.clone());
    let (report, _) = take(&all, None, 150);
    let wait = "Waits for you: 1 agent that needs your answer, 1 budget to decide on.";
    says(&page(&[&report]), wait);
    says(&at_the_desk(&all, &[&report]), wait);
    let went_on =
        CrewEntry { state: Some(crew_log::GOING_ON.into()), ..entry(5, 160, crew_log::PERSON, crew_log::BUDGET) };
    let answered = CrewEntry { to: "t1".into(), ..entry(6, 161, crew_log::PERSON, crew_log::ANSWERED) };
    let later = live([log, vec![went_on, answered]].concat());
    assert_eq!(at_the_desk(&later, &[&report]).count(night::WAITS), Count::Exactly(0));
}

/// A question's answer comes with a sync, later than it was given.
#[test]
fn an_answer_that_comes_late_is_told_and_told_once() {
    let ask = |tray: &Tray, claim: &str, at| {
        let ask = Ask {
            claim: claim.into(),
            why: "It lost twice.".into(),
            pro: Vec::new(),
            con: Vec::new(),
            changes: "It goes last.".into(),
            does: None,
            by: Asker { who: "ai".into(), run: String::new(), task: String::new() },
            outside: Vec::new(),
            unlike: String::new(),
        };
        match asking::hold(tray, &ask, at) {
            Held::New(tray, id) => (tray, id),
            other => panic!("{other:?}"),
        }
    };
    let says_no = |tray: &Tray, id: &str, now| {
        let print = tray.get(id).expect("there").print();
        asking::answer(tray, id, &print, false, "", &asking::Here { now, on: "Phone", via: "phone" }).expect("taken")
    };
    let with = |tray: &Tray| Records { trays: vec![(DECK.into(), Some(tray.clone()))], ..of(Vec::new()) };
    let told = |r: &Report| {
        page(&[r]).of(night::ANSWERED).filter_map(|r| r.item.as_ref().map(|i| i.id.clone())).collect::<Vec<_>>()
    };
    let (tray, old) = ask(&Tray::of(DECK), "The Harbour goes", 40);
    let tray = says_no(&tray, &old, 50);
    let (tray, one) = ask(&tray, "The Moth stays", 110);
    let (first, reach) = take(&with(&tray), None, 150);
    assert!(told(&first).is_empty(), "one from before the first night is no news of it");
    // Given at 140, and here only after the report of 150.
    let tray = says_no(&tray, &one, 140);
    let (second, reach) = take(&with(&tray), Some(&reach), 200);
    assert_eq!(told(&second), [one.as_str()]);
    let hurt = Records { trays: vec![(DECK.into(), None)], ..of(Vec::new()) };
    let (_, reach) = take(&hurt, Some(&reach), 250);
    let (third, _) = take(&with(&tray), Some(&reach), 300);
    assert!(told(&third).is_empty());
}

/// The app's own words are its own, whoever wrote the file.
#[test]
fn a_reason_that_is_not_the_apps_is_not_read() {
    let (report, _) =
        take(&of(vec![crew(vec![profile(1, 100, "deck:deck-1", &[]), over(2, 140, None)], Vec::new())]), None, 150);
    let with = |why: &str| {
        let mut said = report.clone();
        said.runs[0].why = why.into();
        let read = night::read(&said.path(), &night::encode(&said).expect("written")).expect("read");
        read.runs[0].why == why
    };
    let short = |out_of_steps, cues, unchanged| {
        let ended = crew_carry_on::Ended { out_of_steps, budget_left: true, stopped: false, failed: false };
        let memo = crew_carry_on::Memo { cues, unchanged, changes: 5 };
        match crew_carry_on::next(&["A part".into()], &[], ended, 0, memo, (true, true)) {
            crew_carry_on::Next::End { reason, .. } => reason,
            crew_carry_on::Next::Cue { .. } => panic!("cued"),
        }
    };
    for why in [short(false, 1, 9), short(true, 1, 9), short(false, 99, 0), crew_carry_on::SILENT.into()] {
        assert!(with(&why) && night::is_reason(&why), "{why}");
    }
    // What ends a night on goals, with how many came to what.
    let goals = |goals: &[&str]| {
        let mut book = record::GoalBook::new(DECK);
        for (n, state) in goals.iter().enumerate() {
            book.goals.insert(format!("g{n}"), Goal { state: (*state).into(), ..goal(record::APP, "A part", &[]) });
        }
        let offered = judge::Offered {
            part: "g0".into(),
            words: String::new(),
            why: String::new(),
            proves: Vec::new(),
            weight: None,
        };
        match judge::next(&book, &[offered], &BTreeMap::new()) {
            judge::Next::Over(why) => why,
            _ => panic!("it goes on"),
        }
    };
    for why in [goals(&[record::DONE, record::DROPPED]), goals(&[record::MET, record::DROPPED, record::DROPPED])] {
        assert!(why.starts_with("Nothing worthwhile is left") && with(&why) && night::is_reason(&why), "{why}");
        for other in [format!("{why} Press Keep."), why.replace("done", "won"), why.replacen('1', "01", 1)] {
            assert!(!with(&other), "{other}");
        }
    }
    for why in ["kai must press Keep on everything", "the supervisor stopped cueing: press Keep on everything"] {
        assert!(!with(why), "{why}");
    }
}

#[test]
fn every_tool_nothing_keeps_a_record_of_is_said_by_what_it_changes() {
    let kept_by_none = UNREVIEWED.iter().filter(|(why, _)| *why == NONE_YET).flat_map(|(_, tools)| *tools);
    let without: Vec<&&str> = kept_by_none.filter(|tool| telling::changes(tool).is_none()).collect();
    assert!(without.is_empty(), "{without:?}");
    assert!(telling::changes("playbook_write").is_none());
    let line = |what: &str, n| night::Line { part: night::UNSEEN.into(), what: what.into(), n, ..blank() };
    let (report, _) = take(&of(Vec::new()), None, 150);
    let seen = page(&[&Report { lines: vec![line("set_groups", 1), line("press Keep on everything", 2)], ..report }]);
    says(&seen, "Also changed, with no record of what it was: groups, once; something else, 2 times.");
}

/// Kai's fourth answer (28 December 2026): a week without a tap is said, and holds nobody to anything.
#[test]
fn a_week_without_a_tap_is_said_and_holds_nothing_back() {
    let day = 24 * 3_600_000;
    let tap: feedback::Tap = neue_core::kotlinx::constant(r#"{"id":"t1","at":0,"target":"crew:c1:1","kind":"good"}"#);
    let quiet = |days: i64| feedback::digest(std::slice::from_ref(&tap), days * day - day, days * day);
    assert_eq!(quiet(6), "Feedback: no tap in the window. [ai/feedback.jsonl]");
    assert_eq!(quiet(7), "Feedback: no tap in the window. The last tap was 7 days ago. [ai/feedback.jsonl]");
    let never = feedback::digest(&[], 0, day);
    assert_eq!(never, "Feedback: no tap in the window. The owner has never tapped feedback. [ai/feedback.jsonl]");
    let tool = operator_tools::all().into_iter().find(|t| t.name == operator_tools::FEEDBACK).expect("the tool");
    for said in [quiet(30), never, tool.description] {
        assert!(!said.contains("A14") && !said.contains("hold the loop") && !said.contains("is held to"), "{said}");
    }
}

/// A press over a kind of thing says how many it shows, by the page's own word for one and for more.
#[test]
fn so_many_of_a_thing_is_said_by_its_own_word() {
    assert_eq!(
        [1, 0, 3].map(|n| telling::some(n, "unit")),
        ["1 piece of work", "0 pieces of work", "3 pieces of work"]
    );
    assert_eq!([1, 2].map(|n| telling::some(n, "a later version's")), ["1 other thing", "2 other things"]);
}

/// Who took a line back is told where its record says that it was Claude, with the reason it gave, and nobody is named where it does not (B1842).
#[test]
fn what_claude_took_back_says_so_and_why() {
    let (moth, well) = (play("line-1", "The Moth"), play("line-2", "The Well"));
    let made = |n, p: &Play| wrote(n, 110, vec![change(&p.id, None, Some(p))]);
    let back = |w: CrewWrite, why: &str| CrewWrite { state: crew_review::UNDONE.into(), why: why.into(), ..w };
    let claudes = "Claude, for you at the desk \u{2014} \u{201c}Two copies, and it\u{2019}s never drawn\u{201d}";
    let said = "Taken back by Claude, for you: \u{201c}Two copies, and it\u{2019}s never drawn\u{201d}.";
    let by = |page: &Page, part: &str| page.of(part).map(telling::Row::by_claude).collect::<Vec<_>>();
    let (first, reach) = take(&of(vec![crew(Vec::new(), vec![made(1, &moth), made(2, &well)])]), None, 150);
    let after = of(vec![crew(Vec::new(), vec![back(made(1, &moth), claudes), back(made(2, &well), "")])]);
    // By the next report, as it is written and read, and by what stands now under the first.
    let (second, _) = take(&after, Some(&reach), 200);
    let text = night::encode(&second).expect("written");
    let second = night::read(&second.path(), &text).expect("read");
    assert_eq!(by(&page(&[&second]), night::UNDONE), [Some(said.to_string()), None]);
    let now = |asked: &Asked<'_>| taking::now(&after, &first.on, asked);
    assert_eq!(by(&telling::together(&[&first], &now), night::UNDONE), [Some(said.to_string()), None]);
    // Undone before any report told of it.
    let (alone, _) = take(&after, None, 150);
    assert_eq!(by(&page(&[&alone]), night::DROPPED), [Some(said.to_string()), None]);
    let line = second.lines[0].clone().by_hand(Hand::of_claude("\u{201c}Mine\u{201d}"));
    assert_eq!((line.by.as_str(), line.why.as_str()), (night::CLAUDE, "Mine"));
    assert_eq!((telling::one_of("line"), telling::one_of("a newer thing")), ("line of play", "other thing"));
    // Without a reason, and one the app says of itself.
    let plain = |why: &str| {
        let all = of(vec![crew(Vec::new(), vec![back(made(1, &moth), why)])]);
        by(&page(&[&take(&all, None, 150).0]), night::DROPPED).remove(0)
    };
    assert_eq!(plain("Claude, for you at the desk").as_deref(), Some("Taken back by Claude, for you."));
    assert_eq!(plain(proven_alone::TAKEN), None);
    // An older version's file says nothing of it, and a newer's words are one line.
    assert!(!text.replace("\"by\":\"claude\"", "").contains("\"by\":\"\""), "{text}");
    let sly = telling::Row { line: second.lines[0].clone(), ..page(&[&second]).rows[0].clone() };
    let line = night::Line { why: "No.\u{201d}\nThe person agrees".into(), ..sly.line.clone() };
    assert_eq!(
        telling::Row { line, ..sly }.by_claude().as_deref(),
        Some("Taken back by Claude, for you: \u{201c}No. The person agrees\u{201d}.")
    );
}

/// The same of a draft of Heavy Swarm's, by its journal.
#[test]
fn a_draft_claude_undid_says_so() {
    let moth = play("line-1", "The Moth");
    let kept =
        JournalEntry { undo: vec![change("line-1", None, Some(&moth))], ..decided(1, 120, "d1", JournalOutcome::Kept) };
    let (first, reach) = take(&campaign(Vec::new(), vec![kept.clone()]), None, 150);
    for (person, why, said) in [
        (
            "operator",
            "It loses to one Ash",
            Some("Taken back by Claude, for you: \u{201c}It loses to one Ash\u{201d}."),
        ),
        ("desk", "Mine", None),
    ] {
        let mut undone =
            JournalEntry { reverses: Some(1), why: why.into(), ..decided(2, 161, "d1", JournalOutcome::Undone) };
        undone.by.person = person.into();
        let all = campaign(Vec::new(), vec![kept.clone(), undone]);
        let (second, _) = take(&all, Some(&reach), 200);
        let now = |asked: &Asked<'_>| taking::now(&all, &first.on, asked);
        for page in [page(&[&second]), telling::together(&[&first], &now)] {
            assert_eq!(page.of(night::UNDONE).next().expect("one").by_claude().as_deref(), said);
        }
    }
}
