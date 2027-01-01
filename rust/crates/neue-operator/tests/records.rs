//! What the reading tools say of the files a run leaves, beyond Kotlin's own tests: a large log's end, crews that work and
//! crews that stopped, decisions and digests by their days, a guide by its chapters, and keys at the edge of a page.

mod desk;

use desk::{FakeDesk, SECRET, ask, now, tools};
use neue_core::ai::crew::crew_clearing::{self, Around, Logged, Looks, Unit};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::questions::asking::{self, Ask, Held, Here};
use neue_core::ai::questions::tray::{self, Asker, Tray};
use neue_core::ai::swarm::campaign::{self, Campaign};
use neue_core::ai::swarm::campaign_log::{self, kinds};
use neue_core::operator::campaign_seat;
use neue_core::operator::desk_sight::SightNode;
use neue_core::operator::operator_log::{self, OperatorCall};
use neue_core::operator::operator_tools as names;
use neue_operator::keys::WITHHELD;

const DAY: i64 = 86_400_000;

#[test]
fn a_large_file_is_read_by_its_end() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let mut text = String::from("only at the start\n");
    // Past four megabytes, the first line of which is cut.
    for n in 0..90_000 {
        text.push_str(&format!("line {n:>6} {}\n", "x".repeat(40)));
    }
    desk.write("logs/neue.log", &text);
    let of = |input: &str| ask(&tools, names::READ, input).content;
    assert!(of(r#"{"path":"logs/neue.log","tail":2}"#).contains("line  89999"));
    let first = of(r#"{"path":"logs/neue.log","tail":100000}"#);
    let line = first.lines().nth(1).expect("a line");
    assert!(line.starts_with("line ") && line.len() == 52, "its first line is whole: {line}");
    assert!(!of(r#"{"path":"logs/neue.log","tail":100000,"grep":"at the start"}"#).contains("only at the start"));
    // Whole, it is searched whole.
    assert!(of(r#"{"path":"logs/neue.log","grep":"AT THE START"}"#).contains("only at the start"));
    assert!(ask(&tools, names::READ, r#"{"path":"logs/neue.log","tail":-1}"#).is_error);
}

#[test]
fn a_key_that_begins_another_leaves_nothing_of_it() {
    let desk = FakeDesk::new();
    let (short, long) = ("made-up-key-0123", "made-up-key-0123-and-its-end");
    *desk.more.lock().expect("the keys") = vec![short.to_string(), long.to_string(), "tiny".to_string()];
    desk.write("ai/both.md", format!("one {long} two {short} tiny"));
    let said = ask(&tools(&desk), names::READ, r#"{"path":"ai/both.md"}"#).content;
    assert!(said.contains(&format!("one {WITHHELD} two {WITHHELD} tiny")), "{said}");
}

#[test]
fn a_token_inside_a_kept_document_is_withheld_too() {
    let desk = FakeDesk::new();
    let (refresh, access) = ("1//made-up-0123456789abcdef", "ya29.made-up/0123456789abcdefghijklmnop");
    *desk.more.lock().expect("the keys") = vec![format!(r#"{{"refresh":"{refresh}","access":"{access}"}}"#)];
    let address = access.replace('/', "%2F");
    desk.write(
        "logs/neue.log",
        format!("refused {access}\nat a?key={address}&x=1\nand {{\"r\":\"1\\/\\/{}\"}}\n", &refresh[3..]),
    );
    let said = ask(&tools(&desk), names::LOG, "{}").content;
    let left = format!("refused {WITHHELD}\nat a?key={WITHHELD}&x=1\nand {{\"r\":\"{WITHHELD}\"}}");
    assert!(said.contains(&left), "{said}");
}

/// Every place that cuts a text short, each tried with the cut at every letter of the key.
#[test]
fn a_key_across_a_cut_leaves_nothing_of_itself() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let said = |name: &str, input: &str| ask(&tools, name, input).content;
    let of = |seq: i32, kind: &str, text: String| CrewEntry {
        seq,
        text,
        ..CrewEntry::new(1_000 + i64::from(seq), "t1", kind)
    };
    for cut in [80, 100, 120, 140, 160, 200, 300, 400, 600] {
        for kept in [1, 9, 20, SECRET.len() - 1] {
            let text = format!("{}{SECRET} and more words after it", "x".repeat(cut - kept));
            let state = Some(crew_log::FAILED.to_string());
            let mut all = vec![
                of(1, crew_log::SPAWNED, text.clone()),
                of(2, crew_log::STARTED, String::new()),
                of(3, crew_log::PROGRESS, text.clone()),
                of(4, crew_log::REPORT, text.clone()),
            ];
            for ended in [false, true] {
                if ended {
                    all.push(CrewEntry { state: state.clone(), ..of(5, crew_log::ENDED, text.clone()) });
                }
                let lines: Vec<String> = all.iter().map(|e| crew_log::line(e).expect("a line") + "\n").collect();
                desk.write("ai/crews/c2/log-2000.jsonl", lines.concat());
                *desk.live.lock().expect("the crews") = vec!["c2".to_string()];
                *desk.tree.lock().expect("the tree") = Ok(SightNode {
                    role: "button".to_string(),
                    name: text.clone(),
                    description: format!("y{text}"),
                    ..SightNode::default()
                });
                for (name, input) in [
                    (names::STATUS, "{}"),
                    (names::RUNS, "{}"),
                    (names::RUNS, r#"{"brief":true}"#),
                    (names::RUNS, r#"{"id":"c2"}"#),
                    (names::RUNS, r#"{"id":"c2","brief":true}"#),
                    (names::DIGEST, "{}"),
                    (names::TREE, "{}"),
                ] {
                    let answer = said(name, input);
                    assert!(!answer.contains("xs"), "{name} {input} cut at {cut}, {kept} of it before: {answer}");
                }
                assert!(
                    said(names::RUNS, r#"{"id":"c2"}"#).contains("xxxx") && said(names::TREE, "{}").contains("xxxx")
                );
            }
        }
    }
}

#[test]
fn a_large_files_end_tells_nothing_of_a_key_by_what_is_looked_for_or_by_where_it_is_cut() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let line = "x".repeat(99) + "\n";
    desk.write("logs/neue.log", format!("{}{SECRET} is the end", line.repeat(45_000)));
    let of = |more: &str| ask(&tools, names::READ, &format!(r#"{{"path":"logs/neue.log","tail":1,{more}}}"#)).content;
    assert!(of(r#""limit":60"#).contains(&format!("{WITHHELD} is the end")));
    for limit in [1, 7, 8, SECRET.len() - 1] {
        assert!(!of(&format!(r#""limit":{limit}"#)).contains("sk-"), "{limit}");
    }
    assert!(!of(r#""grep":"sk-PLANTED""#).contains("is the end"), "whoever looks for it learns nothing");
}

#[test]
fn a_key_that_was_cut_short_before_it_was_kept_is_not_sent() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    for (from, to) in [(0, 12), (9, 30), (20, SECRET.len())] {
        desk.write("logs/neue.log", format!("refused {} and no more", &SECRET[from..to]));
        let said = ask(&tools, names::LOG, "{}").content;
        assert!(said.contains(&format!("refused {WITHHELD} and no more")), "{said}");
        // Nor a letter at a time, nor by asking whether it is there.
        let letters: String = (0..to + 8)
            .map(|n| ask(&tools, names::READ, &format!(r#"{{"path":"logs/neue.log","offset":{n},"limit":1}}"#)).content)
            .filter_map(|said| said.lines().nth(1).map(str::to_string))
            .collect();
        assert!(letters.starts_with("refused [a key"), "{letters}");
        let there =
            |part: &str| ask(&tools, names::LOG, &format!(r#"{{"grep":"{part}"}}"#)).content.contains("refused");
        assert!(there("no more") && !there(&SECRET[from..to]) && !there(&SECRET[from..from + 9]));
    }
}

#[test]
fn a_large_file_of_one_line_is_read_from_well_after_the_cut() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    // The last four megabytes begin inside the key.
    desk.write("ai/one.md", format!("{SECRET}{}", "x".repeat(4 * 1024 * 1024 - 10)));
    let said = ask(&tools, names::READ, r#"{"path":"ai/one.md","tail":1}"#).content;
    assert!(said.contains("xxxx") && !said.contains("6789"), "{}", &said[..200]);
    assert!(ask(&tools, names::READ, r#"{"path":"ai/one.md","limit":60}"#).content.contains(&format!("{WITHHELD}xxx")));
}

#[test]
fn a_key_is_out_of_a_page_before_the_page_is_cut() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let trace = format!("{}{SECRET}{}", "a".repeat(14_600), "b".repeat(20_000));
    desk.write(
        "crashes/20260101-000000.json",
        format!(r#"{{"kind":"caught","at":7,"version":"1.0.0","trace":"{trace}","fingerprint":"f","id":"abcd"}}"#),
    );
    for offset in (0..200).step_by(5) {
        let said = ask(&tools, names::CRASHES, &format!(r#"{{"fingerprint":"abcd","offset":{offset}}}"#)).content;
        assert!(said.contains("aaaa") && !said.contains("sk-PLAN") && !said.contains("0123456789b"), "{offset}");
    }
    // Nor is one in what is refused.
    let refused = ask(&tools, names::READ, &format!(r#"{{"path":"ai/{SECRET}"}}"#));
    assert!(refused.is_error && !refused.content.contains(SECRET), "{}", refused.content);
}

#[test]
fn a_crew_works_only_by_its_newest_log_and_only_while_the_app_says_so() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    for (began, task) in [(2_000, "old"), (3_000, "new")] {
        let spawned = format!(
            r#"{{"seq":1,"at":{began},"from":"{task}","kind":"spawned","text":"Work","role":"worker","parent":"root","steps":4}}"#
        );
        let started = format!(r#"{{"seq":2,"at":{began},"from":"{task}","kind":"started"}}"#);
        desk.write(&format!("ai/crews/c2/log-{began}.jsonl"), format!("{spawned}\n{started}\n"));
    }
    let state = |task: &str| {
        let said = ask(&tools, names::RUNS, r#"{"id":"c2"}"#).content;
        let line = said.lines().find(|l| l.starts_with(&format!("- {task} "))).expect("the task").to_string();
        line.split(" \u{b7} ").nth(2).expect("its state").to_string()
    };
    let stopped = state("new");
    assert_eq!(state("old"), stopped);
    *desk.live.lock().expect("the crews") = vec!["c2".to_string()];
    assert_ne!(state("new"), stopped, "at work now");
    assert_eq!(state("old"), stopped, "its launch before stopped with it");
    // The one that ended last is told first, whichever crew it was of.
    let ended = r#"{"seq":2,"at":99000,"from":"x","kind":"ended","state":"failed","text":"Late"}"#;
    let spawned = r#"{"seq":1,"at":10,"from":"x","kind":"spawned","text":"Work","role":"worker","parent":"root"}"#;
    desk.write("ai/crews/c0/log-10.jsonl", format!("{spawned}\n{ended}\n"));
    let all = ask(&tools, names::RUNS, "{}").content;
    let ends = all.split_once("Ends lately:\n").expect("the ends").1;
    assert!(ends.starts_with("- 1970-01-01 00:01:39 \u{b7} crew c0 \u{b7} x (worker) failed: Late"), "{ends}");
    // Briefly, the ones that work, and then the last ends.
    let brief = ask(&tools, names::RUNS, r#"{"brief":true}"#).content;
    assert!(brief.contains("c2") && !brief.contains("No crew is working") && brief.contains("Ends lately:"), "{brief}");
    let kinds = |kind: &str| ask(&tools, names::RUNS, &format!(r#"{{"kind":"{kind}"}}"#)).content;
    assert!(kinds("campaign").contains("Overnight") && !kinds("campaign").contains("Crews ("));
    assert!(kinds("study").contains("study1") && !kinds("study").contains("Overnight"));
    assert!(kinds("crew").contains("- c1 ") && !kinds("crew").contains("study1"));
}

/// An argument nobody reads was dropped in silence: a budget in dollars, and the night ran on its usual clock (B1766).
#[test]
fn an_argument_no_tool_knows_is_refused_and_named() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    for spec in neue_operator::tools::served() {
        let said = ask(&tools, &spec.name, r#"{"dollars":5,"seconds":1}"#);
        assert!(said.is_error && said.content.contains("does not know \u{201c}dollars\u{201d}"), "{}", said.content);
    }
    let said = ask(&tools, names::CREW, r#"{"op":"start","brief":"Tonight","dollars":5}"#).content;
    assert!(said.contains("nothing was done. A crew's budget here is minutes. It takes op, "), "{said}");
    // Nor one inside an object whose fields are named.
    let proof = r#"{"op":"set","words":"A line","proves":[{"kind":"line"},{"kind":"line","number":3}]}"#;
    let said = ask(&tools, names::GOAL, proof).content;
    assert!(said.contains("\u{201c}number\u{201d}") && said.contains("It takes kind, about, count."), "{said}");
    // Nothing given is nothing unknown, and a reader's name and a request's id go with any.
    let fine = ask(&tools, names::LOG, r#"{"reader":"claude","request_id":"r1","lines":null,"tail":5}"#);
    assert!(!fine.is_error, "{}", fine.content);
}

/// A crew whose root worked alone has no task: "Ends lately: none" was said of a night that had stopped at a limit, and of its writes
/// that they wait, nowhere by what number (B1769).
#[test]
fn a_crew_that_is_over_says_why_and_what_it_wrote() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let entry = |seq: i32, at: i64, state: &str, more: &str| {
        format!(r#"{{"seq":{seq},"at":{at},"from":"supervisor","kind":"budget","state":"{state}"{more}}}"#)
    };
    let why = r#","text":"The swarm's run is over.","why":"its provider's limit""#;
    let over = format!("{}\n{}\n", entry(1, 90_000, "set", ""), entry(2, 99_000, "over", why));
    desk.write("ai/crews/night/log-90000.jsonl", &over);
    desk.write("ai/crews/swarm-c1-u1/log-90000.jsonl", &over);
    let write = |n: i32, state: &str, outside: &str| {
        format!(
            r#"{{"n":{n},"task":"root","role":"root","tool":"playbook_write","resource":"playbook:d","words":"Line {n}","at":1,"path":"p","kind":"playbook","state":"{state}","outside":[{outside}]}}"#
        )
    };
    let proved = write(4, "kept", "").replace(r#""outside""#, r#""why":"The app proved it: a line","outside""#);
    let why = r#""why":"Claude, for you at the desk — “It isn't so, going first”","outside""#;
    let undone = write(5, "undone", "").replace(r#""outside""#, why);
    let all = [write(1, "kept", ""), undone, proved, write(2, "pending", r#""web: made up""#), write(3, "pending", "")]
        .join(",");
    desk.write("ai/crews/night/wrote.json", format!("[{all}]"));
    let full = ask(&tools, names::RUNS, r#"{"id":"night"}"#).content;
    assert!(full.contains("The run is over: its provider's limit"), "{full}");
    assert!(full.contains("- n 1 \u{b7} kept \u{b7} playbook_write said \u{201c}Line 1\u{201d}\n"), "{full}");
    assert!(full.contains("- n 4 \u{b7} kept by the app itself, and may be undone \u{b7} "), "{full}");
    assert!(full.contains("- n 3 \u{b7} stands, and may be undone \u{b7} "), "{full}");
    let reason = "- n 5 \u{b7} undone by Claude, because \u{201c}It isn't so, going first\u{201d} \u{b7} ";
    assert!(full.contains(reason), "{full}");
    let outside = "- n 2 \u{b7} waits for a keep \u{b7} playbook_write said \u{201c}Line 2\u{201d} \u{b7} its task had read from outside the app\n";
    assert!(full.contains(outside), "{full}");
    let list = ask(&tools, names::RUNS, r#"{"kind":"crew"}"#).content;
    let line = list.lines().find(|l| l.starts_with("- night ")).expect("its line");
    assert!(line.contains(" \u{b7} its root alone \u{b7} "), "{line}");
    assert!(
        line.ends_with(
            "over: its provider's limit \u{b7} 1 write waits for a keep or an undo, 1 write stands and may be undone"
        ),
        "{line}"
    );
    let ends = list.split_once("Ends lately:\n").expect("the ends").1;
    let end = "- 1970-01-01 00:01:39 \u{b7} crew night \u{b7} the run is over: its provider's limit\n";
    assert!(ends.contains(end) && !ends.contains("swarm-c1"), "{ends}");
    assert!(ask(&tools, names::STATUS, "{}").content.contains(end));
    let brief = ask(&tools, names::RUNS, r#"{"id":"night","brief":true}"#).content;
    assert!(brief.contains("1 write stands and may be undone: desk_runs night"), "{brief}");
}

/// A campaign leaves a log a unit, and a listing is asked for all night: what was last written before the ends told is not read.
#[test]
fn the_last_ends_are_read_from_the_logs_last_written() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let logged = |crew: &str, written: u64, lines: String| {
        let at = format!("ai/crews/{crew}/log-1.jsonl");
        desk.write(&at, lines);
        let file = std::fs::File::options().write(true).open(desk.path(&at)).expect("the log");
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(written)).expect("its time");
    };
    let log = |crew: &str, written: u64, ended: i64| {
        let spawned = r#"{"seq":1,"at":1,"from":"x","kind":"spawned","text":"Work","role":"worker","parent":"root"}"#;
        let ends = format!(r#"{{"seq":2,"at":{ended},"from":"x","kind":"ended","state":"failed","text":"Late"}}"#);
        logged(crew, written, format!("{spawned}\n{ends}\n"));
    };
    let over = |crew: &str, written: u64, at: i64| {
        let line = format!(r#"{{"seq":1,"at":{at},"from":"supervisor","kind":"budget","state":"over","text":"Over"}}"#);
        logged(crew, written, line + "\n");
    };
    for n in 1..=30u32 {
        log(&format!("m{n:02}"), u64::from(n) * 1_000 + 500, i64::from(n) * 1_000);
    }
    // No log can hold an end later than itself: one that says so was not opened.
    log("m00", 500, 90_000);
    let ends = |input: &str| -> Vec<String> {
        let said = ask(&tools, names::RUNS, input).content;
        let ends = said.split_once("Ends lately:\n").expect("the ends").1.to_string();
        ends.lines().filter_map(|l| Some(l.split_once("crew ")?.1.split(' ').next()?.to_string())).collect()
    };
    let last: Vec<String> = (21..=30).rev().map(|n| format!("m{n}")).collect();
    assert_eq!(ends("{}"), last);
    // So is a crew's own end: with thirty that were over later, the older log is not opened for its.
    for n in 1..=30u32 {
        over(&format!("n{n:02}"), u64::from(n) * 1_000 + 100_500, i64::from(n) * 1_000 + 100_000);
    }
    over("n00", 100_000, 900_000);
    let last: Vec<String> = (21..=30).rev().map(|n| format!("n{n}")).collect();
    assert_eq!(ends("{}"), last);
    assert_eq!(ends(r#"{"brief":true}"#), last[..5]);
}

/// B814: what a list of crews says is the same after the old ones were cleared as before, read from the line kept of each.
#[test]
fn a_crew_that_was_cleared_is_listed_as_it_was() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let old = now() - 40 * DAY;
    let mut logs = Vec::new();
    for n in 0..25_i64 {
        let began = if n % 2 == 0 { old - n * DAY } else { now() - n * 60_000 };
        let entry = |at: i64, from: &str, kind: &str, rest: &str| {
            format!(r#"{{"seq":{at},"at":{},"from":"{from}","kind":"{kind}"{rest}}}"#, began + at) + "\n"
        };
        let text = entry(1, "a1", "spawned", r#","text":"Count the reeds","role":"scout","parent":"root""#)
            + &entry(2, "a1", "spent", r#","input":1000,"output":50,"costUsd":0.25"#)
            + &entry(
                3,
                "a1",
                "ended",
                if n % 4 == 0 { r#","state":"done""# } else { r#","state":"failed","text":"No reeds""# },
            );
        let (of, run) = (format!("k{n:02}"), format!("log-{began}"));
        desk.write(&format!("ai/crews/{of}/{run}.jsonl"), &text);
        logs.push((of, Logged { run, began, text: Some(text) }));
    }
    let said = |input: &str| ask(&tools, names::RUNS, input).content;
    let before = said(r#"{"kind":"crew"}"#);
    let mut lines = String::new();
    for (of, log) in &logs {
        let around = Around { unit: Unit::None, ..Around::default() };
        if let Ok(crew) = &crew_clearing::judge(of, std::slice::from_ref(log), &around, now())[0].1 {
            lines += &(crew_clearing::line_of(crew).expect("a line") + "\n");
            std::fs::remove_file(desk.path(&format!("ai/crews/{of}/{}.jsonl", log.run))).expect("cleared");
        }
    }
    assert_eq!(lines.lines().count(), 13);
    let looks = Looks { since: 1, looked: 1, whose: "abc".into(), told: true };
    desk.write(&format!("ai/{}", crew_clearing::LOOKS), looks.words());
    desk.write(&format!("ai/{}", crew_clearing::file("def", now())), &lines);
    assert_ne!(said(r#"{"kind":"crew"}"#), before, "another device's crews are not this desk's");
    std::fs::remove_file(desk.path(&format!("ai/{}", crew_clearing::file("def", now())))).expect("gone");
    desk.write(&format!("ai/{}", crew_clearing::file("abc", now())), &lines);
    assert_eq!(said(r#"{"kind":"crew"}"#), before);
    // By its name too, with what it was for.
    let one = said(r#"{"id":"k02"}"#);
    assert!(one.contains("one line kept") && one.contains("Count the reeds") && one.contains("1 failed"), "{one}");
}

#[test]
fn decisions_are_told_by_their_days_their_kind_and_their_deck() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let at = |days: i64| now() - days * DAY;
    let proposal = |id: &str, days: i64| {
        format!(
            r#"{{"id":"{id}","deckId":"d1","title":"Change {id}","at":{0},"state":"applied","decidedAt":{0}}}"#,
            at(days)
        )
    };
    desk.write(
        "ai/proposals/d1.json",
        format!(r#"{{"deckId":"d1","proposals":[{},{}]}}"#, proposal("near", 2), proposal("far", 40)),
    );
    // Claude's settings: the store's, and of the log only what is before it.
    let first = at(3);
    desk.write(
        "operator/settings.json",
        format!(r#"{{"changes":[{{"at":{first},"path":"scale","before":"1.0","after":"1.1"}}]}}"#),
    );
    let logged = |at: i64, path: &str| {
        let mut call = OperatorCall::new(at, "here", "127.0.0.1", names::SET_PREFS);
        call.input = format!(r#"patch: {{"{path}":2}}"#);
        operator_log::line(&call) + "\n"
    };
    desk.write("operator/log.1.jsonl", logged(first - 5, "before"));
    desk.write("operator/log.jsonl", logged(first, "together") + &logged(first + 5, "after"));
    let of = |input: &str| ask(&tools, names::DECISIONS, input).content;
    let month = of("{}");
    assert!(month.contains("Change near") && !month.contains("Change far"), "{month}");
    assert!(month.contains("scale") && month.contains("before"), "{month}");
    assert!(!month.contains("together") && !month.contains("after:"), "{month}");
    assert!(of(r#"{"days":60}"#).contains("Change far"));
    let settings = of(r#"{"kind":"setting"}"#);
    assert!(settings.contains("scale") && !settings.contains("Change near"), "{settings}");
    assert!(of(r#"{"deck":"d1"}"#).contains("Change near") && !of(r#"{"deck":"d2"}"#).contains("Change near"));
    // A campaign's own: who started it and who paused it, read off its log.
    let c = Campaign { name: "Lanterns".into(), ..Campaign::new("c-1", "d1") };
    desk.write("ai/swarm/c-1/campaign.json", campaign::write(&c).expect("written"));
    let log = [(kinds::MADE, String::new()), (kinds::PAUSED, campaign_seat::led("nothing new"))];
    let line = |(n, (kind, why)): (i32, &(&str, String))| {
        campaign_log::line(&campaign_log::entry(n, at(1), kind, why)).expect("a line")
    };
    desk.write("ai/swarm/c-1/log.jsonl", (1..).zip(&log).map(line).collect::<String>());
    let campaigns = of(r#"{"kind":"campaign"}"#);
    assert!(campaigns.contains("started") && campaigns.contains("by the owner"), "{campaigns}");
    assert!(campaigns.contains("paused") && campaigns.contains("by Claude, for the owner at the desk"), "{campaigns}");
    // What kai answered to a question held for them, read off its tray.
    let empty = Tray::of("d1");
    let asked = Ask {
        claim: "The bell line goes first".into(),
        why: "It won twice.".into(),
        changes: "It goes first.".into(),
        ..nothing_asked()
    };
    let Held::New(tray, id) = asking::hold(&empty, &asked, at(2)) else { panic!("held") };
    let here = Here { now: at(1), on: "desk-1", via: "desk" };
    let print = tray.get(&id).expect("there").print();
    let tray = asking::answer(&tray, &id, &print, false, "", &here).expect("taken");
    desk.write("ai/questions/d1.json", tray::encode(&tray).expect("written"));
    desk.write("ai/questions/d2.json", "not one");
    let answers = of(r#"{"kind":"question","deck":"d1"}"#);
    assert!(answers.contains("question \u{b7} no \u{b7} \u{201c}The bell line goes first\u{201d}"), "{answers}");
    assert!(answers.contains("by the owner") && answers.contains("ai/questions/d1.json q-"), "{answers}");
}

fn nothing_asked() -> Ask {
    Ask {
        claim: String::new(),
        why: String::new(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: String::new(),
        does: None,
        by: Asker { who: "crew".into(), run: String::new(), task: String::new() },
        outside: Vec::new(),
        unlike: String::new(),
    }
}

#[test]
fn a_digest_begins_where_the_last_one_that_was_answered_did() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let line = |hours: i64, ok: bool| {
        let mut call = OperatorCall::new(now() - hours * 3_600_000, "here", "127.0.0.1", names::DIGEST);
        call.ok = ok;
        operator_log::line(&call) + "\n"
    };
    desk.write("operator/log.jsonl", line(9, true) + &line(1, false));
    let hello = ask(&tools, names::HELLO, "{}").content;
    assert!(hello.contains("last digest 9 h ago"), "{hello}");
    // Knocks are counted from there on, and not those before.
    let refused = |hours: i64, count: i32| {
        let minute = now() - hours * 3_600_000;
        format!(r#"{{"minute":{minute},"door":"here","address":"127.0.0.1","count":{count},"why":"No token"}}"#) + "\n"
    };
    desk.write("operator/refused.jsonl", refused(20, 700) + &refused(8, 31));
    let digest = |input: &str| ask(&tools, names::DIGEST, input).content;
    let since = digest("{}");
    assert!(since.contains("(9 h)") && since.contains("31") && !since.contains("731"), "{since}");
    assert!(digest(r#"{"hours":30}"#).contains("731"));
    // One read longer ago than a week is where nothing begins.
    desk.write("operator/log.jsonl", line(200, true));
    assert!(digest("{}").contains("(24 h)"), "{}", digest("{}"));
}

#[test]
fn a_guide_is_read_by_its_chapters_and_never_out_of_its_folder() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let of = |input: &str| ask(&tools, names::GUIDE, input);
    assert!(of("{}").content.contains("No deck has a guide book yet."));
    desk.write(
        "ai/guides/d1.book.json",
        r#"{"title":"The made-up guide","chapters":[{"id":"c1","title":"Openings","summary":"How it starts.","sections":[]}]}"#,
    );
    desk.write("ai/guides/d2.book.json", "cut sho");
    let all = of("{}").content;
    assert!(all.contains("- d1 \u{b7} The made-up guide") && all.contains("- d2 \u{b7} (unreadable)"), "{all}");
    assert!(of(r#"{"deck":"d1"}"#).content.contains("Openings"));
    assert!(of(r#"{"deck":"d1","chapter":"openings"}"#).content.contains("How it starts."));
    assert!(of(r#"{"deck":"d1","chapter":"none"}"#).content.starts_with("No chapter none."));
    assert!(of(r#"{"deck":"d2"}"#).content.contains("cannot be read by this version"));
    assert!(of(r#"{"deck":"d3"}"#).content.contains("has no guide book"));
    for deck in ["../guides/d1", "a/b", "..", "x y"] {
        let said = of(&format!(r#"{{"deck":"{deck}"}}"#));
        assert!(said.is_error && said.content.contains("A deck id is"), "{deck}: {}", said.content);
    }
}

#[test]
fn a_listing_goes_so_deep_and_fits_its_pattern() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let of = |input: &str| ask(&tools, names::FILES, input).content;
    let two = of(r#"{"path":"ai"}"#);
    assert!(!two.contains("log-1000.jsonl") && two.contains("    c1/"), "{two}");
    assert!(of(r#"{"path":"ai","depth":3}"#).contains("log-1000.jsonl"));
    let notes = of(r#"{"path":"ai","depth":4,"glob":"NOT?S.*"}"#);
    assert!(notes.contains("notes.md") && !notes.contains("campaign.json"), "{notes}");
    let one = of(r#"{"path":"ai/notes.md"}"#);
    assert!(one.starts_with("notes.md  ") && !one.contains('\n'), "{one}");
    let missing = ask(&tools, names::FILES, r#"{"path":"ai/none"}"#);
    assert!(missing.is_error && missing.content.contains("No such file or folder"), "{}", missing.content);
}

#[test]
fn a_picture_with_nothing_behind_it_is_sent_on_paper() {
    use skia_safe::{Color, Data, EncodedImageFormat, Image, surfaces};
    let mut surface = surfaces::raster_n32_premul((8, 8)).expect("a surface");
    surface.canvas().clear(Color::TRANSPARENT);
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a picture");
    let jpeg = neue_operator::sight::fit_file(png.as_bytes(), 1_280).expect("a JPEG");
    let shown = Image::from_encoded(Data::new_copy(&jpeg)).expect("it reads");
    let fitted = neue_operator::sight::fit(&shown, None, 1_280).expect("its pixels");
    assert!(fitted.pixels.iter().all(|p| *p == 0xffff_ffff), "{:x}", fitted.pixels[0]);
}

/// A course's picture may be a WebP, which Skia does not read here (B1588).
#[test]
fn a_webp_is_sent_as_any_other_picture() {
    let file = include_bytes!("../../neue-pages/tests/answers/webp/lossless.webp");
    let jpeg = neue_operator::sight::fit_file(file, 200).expect("a JPEG");
    let shown = skia_safe::Image::from_encoded(skia_safe::Data::new_copy(&jpeg)).expect("it reads");
    assert_eq!((shown.width(), shown.height()), (200, 100));
}

#[test]
fn a_small_file_that_holds_a_great_many_points_is_not_drawn() {
    let mut surface = skia_safe::surfaces::raster_n32_premul((4, 4)).expect("a surface");
    let png = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, 100).expect("a PNG");
    let of = |wide: u32, high: u32| {
        // Its first part says its size, and ends with a sum over itself.
        let mut png = png.as_bytes().to_vec();
        png[16..20].copy_from_slice(&wide.to_be_bytes());
        png[20..24].copy_from_slice(&high.to_be_bytes());
        let sum = png[12..29].iter().fold(u32::MAX, |sum, byte| {
            (0..8).fold(sum ^ u32::from(*byte), |s, _| if s & 1 == 1 { (s >> 1) ^ 0xEDB8_8320 } else { s >> 1 })
        });
        png[29..33].copy_from_slice(&(!sum).to_be_bytes());
        neue_operator::sight::fit_file(&png, 1_280)
    };
    assert!(of(4, 4).is_ok());
    assert_eq!(of(30_000, 30_000), Err("It is 30000\u{d7}30000 points: too large to send".to_string()));
}

/// Twenty drafts held for the person: the campaign's line, its own page and the digest say what it waits for, and at nineteen
/// none of them does. The digest's reader is Claude, so there it is what the app tells the owner.
#[test]
fn a_campaign_that_waits_for_review_is_said_so() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let draft = |n: usize, state: &str| {
        let text = format!(r#"{{"id":"d{n}","campaign":"camp1","resource":"playbook:d1","state":"{state}"}}"#);
        desk.write(&format!("ai/swarm/camp1/drafts/d{n}.json"), text);
    };
    (1..=19).for_each(|n| draft(n, "held"));
    draft(20, "waiting");
    let told = "tells the owner \u{201c}Waiting for you: 20 drafts to review\u{201d}";
    let said = || {
        [(names::RUNS, r#"{"kind":"campaign"}"#), (names::RUNS, r#"{"id":"camp1"}"#), (names::DIGEST, "{}")]
            .map(|(tool, input)| ask(&tools, tool, input).content)
    };
    assert!(said().iter().all(|text| !text.contains("tells the owner")), "{:?}", said());
    draft(20, "held");
    assert!(said().iter().all(|text| text.contains(told)), "{:?}", said());
    let line = format!("Waiting for review: Overnight (camp1) {told}. [ai/swarm/]");
    assert!(said()[2].contains(&line), "{}", said()[2]);
    // One the person paused waits for their Go on, not for a review.
    desk.write("ai/swarm/camp1/log.jsonl", "{\"n\":1,\"at\":1,\"kind\":\"paused\"}\n");
    assert!(said().iter().all(|text| !text.contains("tells the owner")), "{:?}", said());
}

/// A campaign's file says how it was made; whether it runs, is paused or was stopped is in its log alone, and Claude was told that a
/// paused one ran (B1399).
#[test]
fn a_campaign_is_told_as_its_log_leaves_it() {
    let desk = FakeDesk::new();
    let tools = tools(&desk);
    let made = r#"{"id":"camp1","name":"Overnight","deck":"d1","state":"running"}"#;
    desk.write("ai/swarm/camp1/campaign.json", made);
    let mut log = String::new();
    for (n, kind, state) in
        [(1, "cycle-began", "running"), (2, "paused", "paused"), (3, "resumed", "running"), (4, "stopped", "stopped")]
    {
        log += &format!("{{\"n\":{n},\"at\":{n},\"kind\":\"{kind}\"}}\n");
        desk.write("ai/swarm/camp1/log.jsonl", &log);
        let all = ask(&tools, names::RUNS, r#"{"kind":"campaign"}"#).content;
        assert!(all.contains(&format!("deck d1 \u{b7} {state} \u{b7} touched")), "{all}");
        let one = ask(&tools, names::RUNS, r#"{"id":"camp1"}"#).content;
        assert!(one.contains(&format!("deck d1 \u{b7} {state} \u{b7} made")), "{one}");
        let status = ask(&tools, names::STATUS, "{}").content;
        let marked = if state == "running" { "camp1 (Overnight)" } else { "none" };
        assert!(status.contains(&format!("Campaigns marked running: {marked}\n")), "{status}");
    }
}
