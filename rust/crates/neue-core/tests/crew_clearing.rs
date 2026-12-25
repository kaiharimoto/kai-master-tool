//! Which crews may be cleared (B814): each thing that keeps one, by itself, and the line kept of one.

use neue_core::ai::crew::crew_clearing::{
    self as crew_clearing, Around, Campaign, EndedCrew, Logged, Looks, Stays, Writes,
};
use neue_core::ai::crew::crew_fold::{self, TaskState};
use neue_core::ai::crew::crew_log;

const NOW: i64 = 1_800_000_000_000;
/// When the made-up crews began: forty days before.
const THEN: i64 = NOW - 40 * crew_clearing::DAY_MS;

fn entry(seq: i64, from: &str, kind: &str, rest: &str) -> String {
    format!(r#"{{"seq":{seq},"at":{},"from":"{from}","kind":"{kind}"{rest}}}"#, THEN + seq) + "\n"
}

fn profile() -> String {
    entry(1, "person", "profile", r#","text":"{\"id\":\"study\",\"name\":\"Study\"}""#)
}

fn task(id: &str, ended: &str) -> String {
    [
        entry(2, id, "spawned", r#","text":"Read the\n\"Moss\" pages","role":"scout","parent":"root","steps":3"#),
        entry(3, id, "started", ""),
        entry(
            4,
            id,
            "spent",
            r#","input":100,"output":20,"cacheRead":7,"cacheWrite":3,"costUsd":0.25,"served":"made-up""#,
        ),
        entry(5, id, "report", r#","to":"root","text":"All of it.""#),
        entry(6, id, "ended", &format!(r#","to":"root","state":"{ended}","text":"It took\ntoo long""#)),
    ]
    .concat()
}

fn over() -> String {
    entry(9, "supervisor", "budget", r#","state":"over","text":"The swarm's run is over.""#)
}

fn whole() -> String {
    profile() + &task("a1", "done") + &task("a2", "failed") + &over()
}

fn log(text: &str) -> Logged {
    Logged { run: format!("log-{THEN}"), began: THEN, text: Some(text.to_string()) }
}

fn free() -> Around {
    Around { campaign: Campaign::None, ..Around::default() }
}

fn one(text: &str, around: &Around) -> Result<EndedCrew, Stays> {
    let mut all = crew_clearing::judge("c", &[log(text)], around, NOW);
    assert_eq!(all.len(), 1);
    all.remove(0).1
}

#[test]
fn a_crew_that_ended_long_ago_leaves_one_line_that_says_the_same_of_it() {
    let line = one(&whole(), &free()).expect("it goes");
    assert_eq!((line.id.as_str(), line.began, line.ended), (&*format!("c/log-{THEN}"), THEN, THEN + 9));
    assert_eq!((line.profile.as_str(), line.what.as_str()), ("Study", "Read the \"Moss\" pages"));
    let text = crew_clearing::line_of(&line).expect("words");
    assert!(!text.contains('\n') && !text.contains("All of it"), "{text}");
    assert_eq!(crew_clearing::read(&format!("{text}\n")), std::slice::from_ref(&line));
    // What its readers count is what they counted of its log.
    let (was, is) = (crew_fold::fold(&crew_log::read(&whole()), false), line.snapshot());
    assert_eq!((was.spent, was.unpriced, was.over, was.limit), (is.spent, is.unpriced, is.over, is.limit));
    let told = |s: &[crew_fold::TaskView]| -> Vec<_> {
        s.iter().map(|t| (t.id.clone(), t.role.clone(), t.state, t.ended_at)).collect()
    };
    assert_eq!(told(&was.tasks), told(&is.tasks));
    assert_eq!(is.tasks[1].why, "It took too long");
    let words = crew_clearing::words(&line, "2 May");
    assert!(words.starts_with("2 May") && words.contains("1 done, 1 failed") && words.contains("Moss"), "{words}");
    // The panel's own scouts have no profile, and no other end than their own.
    assert!(one(&task("a1", "done"), &free()).is_ok());
}

#[test]
fn a_crew_with_no_end_of_its_own_stays() {
    let begun = entry(2, "a1", "spawned", r#","role":"scout""#);
    for (what, text) in [
        ("it runs", profile() + &begun + &entry(3, "a1", "started", "")),
        ("it waits its turn", profile() + &begun + &over()),
        ("its run is not over", profile() + &task("a1", "done")),
        ("it may be taken up again", profile() + &task("a1", "stopped") + &over()),
        ("it was taken up again", profile() + &task("a1", "done") + &over() + &entry(11, "a1", "resumed", "")),
        (
            "its budget asks",
            profile() + &over() + &entry(11, "supervisor", "budget", r#","state":"asked","text":"More?""#),
        ),
        ("nothing was begun", entry(2, "root", "root-busy", "")),
    ] {
        assert_eq!(one(&text, &free()), Err(Stays::NotOver), "{what}");
    }
    // One that stopped for good does not.
    let full = entry(8, "a1", "transcript-full", "");
    assert!(one(&(profile() + &task("a1", "stopped") + &full + &over()), &free()).is_ok());
}

#[test]
fn a_log_that_does_not_read_whole_stays() {
    let cut = whole();
    for (what, text) in [
        ("nothing in it", String::new()),
        ("its last line cut short", cut[..cut.len() - 9].to_string()),
        ("its last line without its end", cut[..cut.len() - 1].to_string()),
        ("a line cut in the middle of it", profile() + "{\"seq\":2,\"at\n" + &over()),
        ("a letter spoiled", cut.replace("Moss", "M\u{fffd}ss")),
        ("a day before any", cut.replace(&format!("\"at\":{}", THEN + 3), "\"at\":0")),
    ] {
        assert!(one(&text, &free()).is_err_and(|why| [Stays::Unread, Stays::NotOver].contains(&why)), "{what}");
    }
    let unread = Logged { text: None, ..log("") };
    assert_eq!(crew_clearing::judge("c", &[unread], &free(), NOW)[0].1, Err(Stays::Unread));
}

#[test]
fn a_log_a_newer_app_wrote_stays() {
    for more in [
        entry(8, "a1", "paused-by-the-moon", ""),
        entry(8, "a1", "note", r#","mood":"well""#),
        entry(8, "a1", "note", r#","mood":null"#),
        entry(8, "a1", "ended", r#","state":"half-done""#),
    ] {
        assert_eq!(one(&(whole() + &more), &free()), Err(Stays::Newer), "{more}");
    }
}

#[test]
fn a_crew_is_kept_thirty_days_from_the_last_word_of_its_log() {
    let at = |now| crew_clearing::judge("c", &[log(&whole())], &free(), now).remove(0).1;
    let last = THEN + 9;
    assert!(at(last + crew_clearing::AFTER_MS).is_ok());
    assert_eq!(at(last + crew_clearing::AFTER_MS - 1), Err(Stays::Recent));
    assert_eq!(at(last - 1), Err(Stays::Future));
    // One that began by its name after its last word began when its name says.
    let later = Logged { began: NOW + 1, ..log(&whole()) };
    assert_eq!(crew_clearing::judge("c", &[later], &free(), NOW)[0].1, Err(Stays::Future));
}

fn write(state: &str, at: i64) -> String {
    format!(
        r#"[{{"n":1,"task":"a1","role":"worker","tool":"t","resource":"playbook:d","words":"w","at":{at},"path":"p","kind":"playbook","state":"{state}"}}]"#
    )
}

#[test]
fn a_crew_stays_while_anything_its_conversation_wrote_waits() {
    let with = |writes| one(&whole(), &Around { writes, ..free() });
    let read = |state: &str, at, changed| Writes::Read(write(state, at), changed);
    assert!(with(read("kept", THEN, Some(THEN))).is_ok() && with(read("undone", THEN, Some(THEN))).is_ok());
    for state in ["pending", "held", "a newer state"] {
        assert_eq!(with(read(state, THEN, Some(THEN))), Err(Stays::Waiting), "{state}");
    }
    assert_eq!(with(Writes::Unread), Err(Stays::Waiting));
    assert_eq!(with(Writes::Read("[{".into(), Some(THEN))), Err(Stays::Waiting));
    assert_eq!(with(read("kept", THEN, None)), Err(Stays::Waiting), "nobody knows when it was decided");
    // The last Keep or Undo wrote the record.
    assert_eq!(with(read("kept", THEN, Some(NOW - crew_clearing::AFTER_MS + 1))), Err(Stays::Recent));
    assert_eq!(with(read("kept", THEN, Some(NOW + 1))), Err(Stays::Future));
    assert_eq!(with(read("kept", NOW - crew_clearing::DAY_MS, Some(THEN))), Err(Stays::Recent));
}

#[test]
fn an_open_crew_and_a_campaigns_stay() {
    assert_eq!(one(&whole(), &Around { open: true, ..free() }), Err(Stays::Open));
    let of = |campaign| Around { campaign, ..free() };
    assert_eq!(one(&whole(), &of(Campaign::Going)), Err(Stays::Campaign));
    assert_eq!(Around::default().campaign, Campaign::Going, "what nobody asked is no end");
    // A unit's log never says that its run is over: that its campaign ended is its end, and a task of it still has its own.
    let unit = profile() + &task("a1", "done");
    assert_eq!(
        (one(&unit, &of(Campaign::None)), one(&unit, &of(Campaign::Ended)).is_ok()),
        (Err(Stays::NotOver), true)
    );
    let cut = profile() + &task("a1", "stopped");
    assert_eq!(one(&cut, &of(Campaign::Ended)), Err(Stays::NotOver));
    let campaign = |id: &str, state: &str| {
        let line = |n, kind| format!("{{\"n\":{n},\"at\":{n},\"kind\":\"{kind}\"}}\n");
        (id.to_string(), Some(line(1, "resumed") + &line(2, state) + "{\"n\":3,\"a"))
    };
    let is = |folder: &str, all: &[_]| crew_clearing::campaign_of("swarm-", folder, all);
    assert_eq!(is("s-1", &[]), Campaign::None);
    assert_eq!(is("swarm-a-u1-5", &[campaign("a", "stopped"), campaign("b", "resumed")]), Campaign::Ended);
    for state in ["resumed", "paused"] {
        assert_eq!(is("swarm-a-u1-5", &[campaign("a", state)]), Campaign::Going);
    }
    // Its campaign is not there, does not read, or may be another of nearly the same name.
    for all in [vec![], vec![("a".into(), None)], vec![campaign("a", "stopped"), campaign("a-u1", "resumed")]] {
        assert_eq!(is("swarm-a-u1-5", &all), Campaign::Going);
    }
}

#[test]
fn of_a_conversations_crews_the_last_goes_only_with_all_before_it() {
    let at = |n: i64, text: &str| Logged { run: format!("log-{}", THEN + n), began: THEN + n, text: Some(text.into()) };
    let judge = |crews: &[Logged]| -> Vec<_> {
        crew_clearing::judge("c", crews, &free(), NOW).into_iter().map(|(_, one)| one.err()).collect()
    };
    let stays = profile() + &task("a1", "stopped") + &over();
    assert_eq!(judge(&[at(2, &whole()), at(1, &whole())]), [None, None]);
    assert_eq!(
        judge(&[at(1, &stays), at(2, &whole()), at(3, &whole())]),
        [Some(Stays::NotOver), None, Some(Stays::Earlier)]
    );
    assert_eq!(judge(&[at(1, &whole()), at(2, &stays)]), [None, Some(Stays::NotOver)]);
    // One that does not read may name any task.
    assert_eq!(judge(&[at(1, &whole()), at(2, "{")]), [Some(Stays::Unread), Some(Stays::Unread)]);
}

#[test]
fn every_devices_lines_are_one_list_by_id() {
    let line = one(&whole(), &free()).expect("it goes");
    let words = |l: &EndedCrew| crew_clearing::line_of(l).expect("words");
    let other = EndedCrew { id: crew_clearing::id("e", "log-5"), ..line.clone() };
    let (a, b) = (format!("{}\n{{\"id\":\n", words(&line)), format!("{}\n{}\n", words(&other), words(&line)));
    assert_eq!(crew_clearing::all([a.as_str(), b.as_str()]), [line, other]);
    let (now, later) = (crew_clearing::file("abc", NOW), crew_clearing::file("abc", NOW + crew_clearing::AFTER_MS));
    assert!(now != later && now.starts_with("crewhistory/"));
    let name = now.rsplit_once('/').expect("a file").1;
    assert!(crew_clearing::is_file(name) && !crew_clearing::is_file("a-conversation"));
    let of = |name: &str, whose: &str| crew_clearing::is_of(name, whose);
    assert!(of(name, "abc") && !of(name, "ab") && !of(name, "") && !of("ended-abc-x.jsonl", "abc"));
    assert_eq!(crew_clearing::FOLDER, "crewhistory");
    assert_eq!(crew_clearing::folder_of("a b/c"), "a_b_c");
}

#[test]
fn a_look_clears_once_a_day_and_never_by_a_clock_that_jumped() {
    let looks = |since, looked| Looks { since, looked, whose: "abc".into(), told: false };
    let (since, looked) = (NOW - 20 * crew_clearing::DAY_MS, NOW - crew_clearing::DAY_MS);
    let may = |l: Looks, began| l.next(NOW, began).map(|(_, may)| may);
    assert_eq!(may(looks(since, looked), None), Some(true));
    assert_eq!(may(looks(since, looked + 1), None), None, "a day is not over");
    // Fourteen days from the first look here, and from the first start over the Kotlin app's data.
    assert_eq!(may(looks(NOW - crew_clearing::FIRST_MS + 1, looked), None), Some(false));
    assert_eq!(may(looks(since, looked), Some(NOW - crew_clearing::FIRST_MS + 1)), Some(false));
    assert_eq!(may(looks(since, looked), Some(NOW - crew_clearing::FIRST_MS)), Some(true));
    // Years on, or back from a day that had not come: looked at, and nothing cleared until the next day.
    let (jumped, no) = looks(since, NOW - crew_clearing::FIRST_MS - 1).next(NOW, None).expect("a look");
    assert!(!no && jumped.looked == NOW && jumped.next(NOW + crew_clearing::DAY_MS, None).expect("a look").1);
    let (back, no) =
        looks(NOW + 900 * crew_clearing::DAY_MS, NOW + 900 * crew_clearing::DAY_MS).next(NOW, None).expect("a look");
    assert!(!no && back.since == NOW && !back.next(NOW + crew_clearing::DAY_MS, None).expect("a look").1);
    assert_eq!(Looks::read(&back.words()), Some(back));
    assert_eq!((Looks::read("{"), crew_clearing::LOOKS), (None, "crews/clearing.json"));
    assert_eq!(TaskState::Done.word(), "done");
}
