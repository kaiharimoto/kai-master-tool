//! Which crews may be cleared (B814): each thing that keeps one, by itself, and the line kept of one.

use neue_core::ai::crew::crew_clearing::{
    self as crew_clearing, Around, Campaigned, EndedCrew, Had, Logged, Looks, Stays, Unit, Writes,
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
    // Any crew these tests make was had long enough, but for where they say otherwise.
    let long = (0..4).map(|n| format!("log-{}", THEN + n)).collect();
    Around { unit: Unit::None, long, ..Around::default() }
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
fn an_open_crew_stays() {
    assert_eq!(one(&whole(), &Around { open: true, ..free() }), Err(Stays::Open));
}

#[test]
fn a_units_crew_ends_with_its_unit() {
    let of = |unit| Around { unit, ..free() };
    assert_eq!(one(&whole(), &of(Unit::Stays(Stays::Campaign))), Err(Stays::Campaign));
    assert_eq!(Around::default().unit, Unit::Stays(Stays::Campaign), "what nobody asked is no end");
    // Its log never says that its run is over. A task cut off could be taken up again only while the unit is not over.
    for state in ["done", "stopped"] {
        let unit = profile() + &task("a1", state);
        assert_eq!((one(&unit, &of(Unit::None)), one(&unit, &of(Unit::Ended)).is_ok()), (Err(Stays::NotOver), true));
    }
    let begun = profile() + &entry(2, "a1", "spawned", r#","role":"scout""#) + &entry(3, "a1", "started", "");
    assert_eq!(one(&begun, &of(Unit::Ended)), Err(Stays::NotOver));
}

/// A campaign's log: a unit `u1` that ran in two crews, and ended.
const LOG: [&str; 5] = [
    r#"{"n":1,"at":100,"kind":"unit-queued","unit":"u1","draft":"d1"}"#,
    r#"{"n":2,"at":200,"kind":"unit-began","unit":"u1","crew":"swarm-c-u1-1"}"#,
    r#"{"n":3,"at":300,"kind":"requeued","unit":"u1"}"#,
    r#"{"n":4,"at":400,"kind":"unit-began","unit":"u1","crew":"swarm-c-u1-2"}"#,
    r#"{"n":5,"at":500,"kind":"unit-ended","unit":"u1","drafts":["d1"]}"#,
];

fn draft(state: &str) -> String {
    format!(r#"{{"id":"d1","unit":"u1","resource":"playbook:d","at":150,"state":"{state}"}}"#)
}

fn campaign(log: &[&str], state: &str) -> Campaigned {
    let log = log.join("\n") + "\n";
    Campaigned { log: Some(log), drafts: vec![("d1".into(), Some(draft(state)))], journal: Some(String::new()) }
}

/// How the second crew's unit stands of it, its draft last written at `changed`.
fn stands(of: &Campaigned, changed: i64, now: i64) -> Unit {
    let units = crew_clearing::units(of);
    let crew = units.get("swarm-c-u1-2");
    let read = |id: &String| {
        of.drafts.iter().find(|(name, _)| name == id).and_then(|(_, text)| Some((text.clone()?, changed)))
    };
    let drafts: Vec<_> = crew.iter().flat_map(|crew| &crew.drafts).map(read).collect();
    crew_clearing::unit(crew, &drafts, now)
}

#[test]
fn a_unit_has_ended_once_its_campaigns_log_says_so_and_nothing_it_drafted_waits() {
    let later = 600 + crew_clearing::AFTER_MS;
    for state in ["kept", "undone", "refused"] {
        let of = campaign(&LOG, state);
        assert_eq!(stands(&of, 600, later), Unit::Ended, "{state}");
        assert_eq!(stands(&of, 600, later - 1), Unit::Stays(Stays::Recent), "thirty days from the last of it");
        assert_eq!(stands(&of, 600, 500), Unit::Stays(Stays::Future));
        // The crew it was cut off in ends with it.
        assert_eq!(crew_clearing::units(&of).len(), 2);
    }
    for state in ["open", "waiting", "awaiting-keeper", "held", "of a newer app"] {
        assert_eq!(stands(&campaign(&LOG, state), 600, later), Unit::Stays(Stays::Waiting), "{state}");
    }
    // It has not ended, or is queued again; and a campaign the person stopped has ended every unit of it.
    let stays = Unit::Stays(Stays::Campaign);
    assert_eq!(stands(&campaign(&LOG[..4], "kept"), 600, later), stays);
    let again = [&LOG[..], &[r#"{"n":6,"at":600,"kind":"requeued","unit":"u1"}"#]].concat();
    assert_eq!(stands(&campaign(&again, "kept"), 600, later), stays);
    let stopped = [&LOG[..4], &[r#"{"n":5,"at":500,"kind":"stopped"}"#]].concat();
    assert_eq!(stands(&campaign(&stopped, "kept"), 600, later), Unit::Ended);
    let after =
        [&LOG[..4], &[r#"{"n":5,"at":500,"kind":"stopped"}"#, r#"{"n":6,"at":510,"kind":"requeued","unit":"u1"}"#]];
    assert_eq!(stands(&campaign(&after.concat(), "kept"), 600, later), Unit::Ended, "queued again as it stopped");
    assert_eq!(stands(&campaign(&after.concat(), "open"), 600, later), Unit::Stays(Stays::Waiting));
    let paused = [&LOG[..4], &[r#"{"n":5,"at":500,"kind":"paused"}"#]].concat();
    assert_eq!(stands(&campaign(&paused, "kept"), 600, later), stays);
    assert_eq!(crew_clearing::unit(None, &[], later), stays, "no campaign tells of it");
}

#[test]
fn a_campaigns_records_that_do_not_read_keep_its_crews() {
    let later = 600 + crew_clearing::AFTER_MS;
    let whole = campaign(&LOG, "kept");
    let waits = Unit::Stays(Stays::Waiting);
    assert_eq!(stands(&Campaigned { log: None, ..whole.clone() }, 600, later), Unit::Stays(Stays::Campaign));
    let cut = whole.log.as_ref().map(|log| log[..log.len() - 1].to_string());
    assert_eq!(stands(&Campaigned { log: cut, ..whole.clone() }, 600, later), Unit::Stays(Stays::Unread));
    assert_eq!(stands(&Campaigned { journal: None, ..whole.clone() }, 600, later), waits);
    // A draft of any unit's that does not read, one that is gone, and one there is no word of.
    let other = ("d2".to_string(), None);
    assert_eq!(
        stands(&Campaigned { drafts: [&whole.drafts[..], &[other]].concat(), ..whole.clone() }, 600, later),
        waits
    );
    assert_eq!(stands(&Campaigned { drafts: Vec::new(), ..whole.clone() }, 600, later), waits);
    let bare = [
        r#"{"n":1,"at":1,"kind":"unit-queued","unit":"u1"}"#,
        LOG[3],
        r#"{"n":5,"at":500,"kind":"unit-ended","unit":"u1"}"#,
    ];
    assert_eq!(stands(&Campaigned { drafts: Vec::new(), ..campaign(&bare, "kept") }, 600, later), waits);
    // Another of the unit's drafts, of which the log says nothing.
    let more = ("d3".to_string(), Some(draft("held").replace("d1", "d3")));
    assert_eq!(
        stands(&Campaigned { drafts: [&whole.drafts[..], &[more]].concat(), ..whole.clone() }, 600, later),
        waits
    );
    // What was decided of it since, as the journal has it.
    let decided = "{\"n\":1,\"at\":900,\"campaign\":\"c\",\"draft\":\"d1\",\"outcome\":\"KEPT\"}\n";
    let decided = Campaigned { journal: Some(decided.into()), ..whole };
    assert_eq!(stands(&decided, 600, later), Unit::Stays(Stays::Recent));
    assert_eq!(stands(&decided, 600, later + 300), Unit::Ended);
}

#[test]
fn a_crew_stays_until_this_device_has_had_it_ended_for_thirty_days() {
    let new = Around { long: [].into(), ..free() };
    assert_eq!(one(&whole(), &new), Err(Stays::Recent), "whatever its log says of when");
    assert_eq!(one(&whole(), &Around { unit: Unit::Ended, ..new }), Err(Stays::Recent));
    // The last of a conversation stays with an earlier one that is counted still.
    let at = |n: i64| Logged { run: format!("log-{}", THEN + n), began: THEN + n, text: Some(whole()) };
    let around = Around { long: [format!("log-{}", THEN + 2)].into(), ..free() };
    let judged = crew_clearing::judge("c", &[at(1), at(2)], &around, NOW);
    assert_eq!(
        judged.into_iter().map(|(_, one)| one.err()).collect::<Vec<_>>(),
        [Some(Stays::Recent), Some(Stays::Earlier)]
    );
}

#[test]
fn a_crew_is_counted_from_when_only_its_age_kept_it() {
    let crew = Had { id: "c/log-1".into(), said: 10, decided: 5, from: 0 };
    let empty =
        Looks { since: 0, looked: NOW, whose: "abc".into(), told: false, counted: 7, highest: NOW, had: Vec::new() };
    assert!(!empty.long(&crew));
    let from = Some(Had { from: 7, ..crew.clone() });
    for why in [Ok(()), Err(Stays::Recent), Err(Stays::Earlier)] {
        assert_eq!(empty.note(&crew, why), from, "{why:?}");
    }
    let held = |counted| Looks { counted, had: from.clone().into_iter().collect(), ..empty.clone() };
    let thirty = 7 + crew_clearing::AFTER_MS;
    assert!(!held(thirty - 1).long(&crew) && held(thirty).long(&crew));
    // It is the same crew while nothing was added and nothing decided, earlier or later.
    for other in [
        Had { said: 11, ..crew.clone() },
        Had { decided: 4, ..crew.clone() },
        Had { decided: 6, ..crew.clone() },
        Had { id: "c/log-2".into(), ..crew.clone() },
    ] {
        assert!(!held(thirty).long(&other));
        assert_eq!(held(99).note(&other, Ok(())), Some(Had { from: 99, ..other.clone() }));
    }
    assert_eq!(held(99).note(&crew, Err(Stays::Recent)), from);
    // Open in the app it goes on and is not begun; whatever else keeps it ends the count.
    assert_eq!((held(99).note(&crew, Err(Stays::Open)), empty.note(&crew, Err(Stays::Open))), (from.clone(), None));
    for why in [Stays::Unread, Stays::Newer, Stays::NotOver, Stays::Future, Stays::Waiting, Stays::Campaign] {
        assert_eq!(held(99).note(&crew, Err(why)), None, "{why:?}");
    }
    assert_eq!(Looks::read(&held(99).words()), Some(held(99)));
}

#[test]
fn a_look_counts_the_days_since_the_highest_time_seen_and_seven_at_most() {
    let day = crew_clearing::DAY_MS;
    let mut looks =
        Looks { since: 0, looked: NOW, whose: "abc".into(), told: false, counted: 0, highest: NOW, had: Vec::new() };
    // Each look by its clock, in days from the first, and what is counted then in all.
    for (at, counted) in [
        (1, 1),
        (3, 3),
        (10, 10),
        (20, 17),
        // Put back and on again: nothing until the highest is passed.
        (12, 17),
        (20, 17),
        (18, 17),
        (21, 18),
        // Away for long, and ahead for a while: begun again from what it says now.
        (61, 18),
        (62, 19),
        (500, 19),
        (63, 19),
        (64, 20),
    ] {
        looks = looks.next(NOW + at * day, None).expect("a look").0;
        assert_eq!(looks.counted, counted * day, "{at}");
    }
    assert_eq!(crew_clearing::COUNTS_MS, 7 * day);
    // Hours that are less than a day are not lost.
    let (next, _) = looks.next(looks.looked + day + day / 2, None).expect("a look");
    assert_eq!(next.counted, 21 * day + day / 2);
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
    let looks = |since, looked| Looks {
        since,
        looked,
        whose: "abc".into(),
        told: false,
        counted: 0,
        highest: looked,
        had: Vec::new(),
    };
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
    assert!(
        !no && jumped.looked == NOW
            && jumped.counted == 0
            && jumped.next(NOW + crew_clearing::DAY_MS, None).expect("a look").1
    );
    let (back, no) =
        looks(NOW + 900 * crew_clearing::DAY_MS, NOW + 900 * crew_clearing::DAY_MS).next(NOW, None).expect("a look");
    assert!(
        !no && back.since == NOW
            && back.counted == 0
            && !back.next(NOW + crew_clearing::DAY_MS, None).expect("a look").1
    );
    assert_eq!(looks(since, looked).next(NOW, None).expect("a look").0.counted, crew_clearing::DAY_MS);
    assert_eq!(Looks::read(&back.words()), Some(back));
    assert_eq!((Looks::read("{"), crew_clearing::LOOKS), (None, "crews/clearing.json"));
    assert_eq!(TaskState::Done.word(), "done");
}
