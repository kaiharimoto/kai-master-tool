//! `CrewsTest`'s cases of standing schedules, by name: made on the person's yes alone, run by the desk that said it, each run a
//! conversation of its own.

mod crew_room;

use crew_room::{Room, answers, held, until};
use neue_ai::crews::agent::CrewRun;
use neue_ai::crews::tools::Answer;
use neue_core::ai::chat;
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::schedules::{self, BY, CONFIRMED_PATH, Confirmed, PATH, Schedule};
use neue_core::ai::tool_tiers::{ALLOW, ASK, DENIED};
use neue_core::json::{self, Element};
use neue_net::live::Stop;

const AN_HOUR: i64 = 60 * 60_000;

fn schedule(room: &Room, id: &str, desk: Option<&str>) -> Schedule {
    let own = room.crews.schedules().desk().expect("an id");
    Schedule {
        version: 1,
        id: id.into(),
        brief: "check the field".into(),
        profile: run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None),
        every_minutes: schedules::HOUR,
        desk: desk.map_or(own, String::from),
        desk_name: String::new(),
        created_at: 0,
        paused: false,
        last_run: 0,
        last_conversation: String::new(),
    }
}

fn put(room: &Room, all: &[Schedule], yes: &[&Schedule]) {
    let confirmed = Confirmed { 0: yes.iter().map(|s| (s.id.clone(), schedules::print(s))).collect() };
    room.put(&format!("../{PATH}"), &schedules::write(all).expect("written"));
    room.put(&format!("../{CONFIRMED_PATH}"), &schedules::write_confirmed(&confirmed).expect("written"));
}

fn one(room: &Room, id: &str) -> Schedule {
    room.crews.schedules().read().into_iter().find(|s| s.id == id).expect("kept")
}

fn ask(room: &Room, me: Option<&CrewRun>, input: &str) -> Answer {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("{input}") };
    room.crews.schedule_tool(me, &*room.desk, "schedule_run", &input, &Stop::new()).expect("its tool")
}

/// `aSchedulesCardShowsEvenWithWritingAllowed`.
#[test]
fn a_schedules_card_shows_even_with_writing_allowed() {
    let room = Room::new();
    held(&room.desk.prefs).tiers.write = ALLOW.into();
    *held(&room.desk.says_yes) = false;
    let input = r#"{"brief":" check the field ","every":"daily","minutes":20}"#;
    let no = ask(&room, None, input);
    assert!(no.is_error && no.content == DENIED, "{no:?}");
    let cards = held(&room.desk.confirmed).clone();
    assert_eq!(cards.len(), 1, "the card, though writing is allowed");
    assert!(cards[0].contains("every day") && cards[0].contains("check the field"), "{}", cards[0]);
    assert!(room.crews.schedules().read().is_empty(), "a no stores nothing");
    *held(&room.desk.says_yes) = true;
    let set = ask(&room, None, input);
    assert!(set.content.starts_with("Set: every day, on this computer while the app is open"), "{set:?}");
    let kept = room.crews.schedules().read();
    assert_eq!((kept.len(), kept[0].profile.budget.minutes, kept[0].id.len()), (1, 20, 8));
    assert_eq!(kept[0].desk, room.crews.schedules().desk().expect("an id"));
    assert_eq!((kept[0].brief.as_str(), kept[0].desk_name.as_str()), ("check the field", "A made-up desk"));
    // An agent never makes one, and one that says no rhythm asks nobody.
    let me = CrewRun::new(("s", "t1"), &agent_role::worker(), chat::MODE_CHAT, None, Stop::new());
    assert!(ask(&room, Some(&me), input).content.starts_with("Only the conversation the person is in"));
    assert!(ask(&room, None, r#"{"brief":"x","every":"sometimes"}"#).content.starts_with("Say how often"));
    assert_eq!(held(&room.desk.confirmed).len(), 2);
}

/// `theClockRunsOnlyThisDesksSchedulesEachANewConversation`.
#[test]
fn the_clock_runs_only_this_desks_schedules_each_a_new_conversation() {
    let room = Room::new();
    room.mind(|_, request, _| vec![answers(&format!("report for: {}", request.history[0].text()))]);
    let (mine, theirs, arrived) =
        (schedule(&room, "mine", None), schedule(&room, "theirs", Some("another")), schedule(&room, "arrived", None));
    put(&room, &[mine.clone(), theirs, arrived], &[&mine]);
    let now = 10 * AN_HOUR;
    room.crews.tick_schedules(now);
    let conversation = format!("sched-mine-{now}");
    assert_eq!(one(&room, "mine").last_conversation, conversation);
    assert_eq!((one(&room, "theirs").last_run, one(&room, "arrived").last_run), (0, 0), "never run here");
    let session = || held(&room.desk.sessions).iter().find(|s| s.id == conversation).cloned().expect("its own");
    assert_eq!((session().title.as_str(), session().turns[0].by.as_str()), ("Scheduled: check the field", BY));
    assert!(session().turns[0].person_words().is_empty(), "nobody said it now");
    until("reported", || session().turns.len() == 2);
    assert_eq!(session().turns[1].text(), "report for: check the field");
    let crew = room.crews.of(&conversation);
    assert_eq!(crew.snapshot().tasks.len(), 1);
    until("its run over", || crew.is_over());
    assert_eq!(room.crews.reviews().outside().unknown_of(&conversation), [], "begun here");
    room.crews.tick_schedules(now + AN_HOUR - 1);
    assert_eq!(one(&room, "mine").last_run, now, "not due yet");
    room.crews.tick_schedules(now + AN_HOUR);
    assert_ne!(one(&room, "mine").last_conversation, conversation, "a new conversation for each run");
    // The clock put back: its rhythm goes from there once it has stood so for an hour, and nobody else's schedule is touched
    // (B418).
    until("its run over", || room.crews.of(&one(&room, "mine").last_conversation).is_over());
    let mut all = room.crews.schedules().read();
    all.iter_mut().filter(|s| s.id == "theirs").for_each(|s| s.last_run = 9_000_000);
    room.put(&format!("../{PATH}"), &schedules::write(&all).expect("written"));
    let behind = |ticks: i32| (0..ticks).for_each(|_| room.crews.tick_schedules(7_000));
    behind(schedules::AHEAD_TICKS - 1);
    assert_eq!(room.crews.schedules().read(), all, "a clock behind for less changes nothing");
    // Right for a tick, and it is counted from the beginning.
    room.crews.tick_schedules(now + AN_HOUR + 1);
    behind(schedules::AHEAD_TICKS - 1);
    assert_eq!(room.crews.schedules().read(), all);
    behind(1);
    all.iter_mut().filter(|s| s.id == "mine").for_each(|s| s.last_run = 7_000);
    assert_eq!(room.crews.schedules().read(), all);
    room.crews.tick_schedules(7_000 + AN_HOUR);
    assert_eq!(one(&room, "mine").last_run, 7_000 + AN_HOUR);
}

/// B753: a yes goes with the schedule it was to. The same one brought back by a sync, not a word of it changed, asks again;
/// and the yes to another stays.
#[test]
fn a_deleted_schedule_that_comes_back_runs_only_after_a_new_yes() {
    let room = Room::new();
    let (gone, stays) = (schedule(&room, "gone", None), schedule(&room, "stays", None));
    put(&room, &[gone.clone(), stays.clone()], &[&gone, &stays]);
    let kept = room.crews.schedules();
    kept.delete("gone").expect("deleted");
    assert_eq!(kept.standing(), [(stays.clone(), true)]);
    room.put(&format!("../{PATH}"), &schedules::write(&[gone, stays]).expect("written"));
    let here: Vec<(String, bool)> = kept.standing().into_iter().map(|(s, here)| (s.id, here)).collect();
    assert_eq!(here, [("gone".to_string(), false), ("stays".to_string(), true)]);
    assert!(kept.confirm_again("gone", &|_| true).expect("kept"));
    assert!(kept.standing().iter().all(|(_, here)| *here));
}

/// A list that reads and says nothing this version knows is not taken for none: nothing is written over it (B416).
#[test]
fn a_damaged_list_of_schedules_is_never_written_over() {
    let room = Room::new();
    let input = r#"{"brief":"check the field","every":"daily","minutes":20}"#;
    for torn in [r#"[{"id":"older"#, r#"{"version":9}"#] {
        room.put(&format!("../{PATH}"), torn);
        let said = ask(&room, None, input);
        assert!(said.is_error && said.content.contains("cannot read what it says"), "{said:?}");
        let deleted = room.crews.schedules().delete("older");
        assert!(deleted.is_err_and(|why| why.ends_with("put it back from a backup.")));
        assert_eq!(room.read(&format!("../{PATH}")).as_deref(), Some(torn));
    }
}

/// One due while its last crew still works is skipped, and said; with Ai off, nothing runs at all.
#[test]
fn a_run_is_skipped_while_the_last_still_works_and_none_runs_with_ai_off() {
    let room = Room::new();
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, _, stop| {
        while !h.stopped() && !stop.wait(std::time::Duration::from_millis(5)) {}
        vec![answers("Report")]
    });
    let mine = schedule(&room, "mine", None);
    put(&room, std::slice::from_ref(&mine), &[&mine]);
    held(&room.desk.prefs).enabled = false;
    room.crews.tick_schedules(5 * AN_HOUR);
    assert_eq!(one(&room, "mine").last_run, 0);
    held(&room.desk.prefs).enabled = true;
    room.crews.tick_schedules(5 * AN_HOUR);
    let first = one(&room, "mine").last_conversation;
    room.crews.tick_schedules(7 * AN_HOUR);
    assert_eq!(one(&room, "mine").last_conversation, first);
    let line = format!("Schedule mine skipped: its last crew ({first}) still works.");
    assert!(held(&room.desk.events).contains(&line));
    hold.stop();
    until("over", || !room.crews.working(&first));
    room.crews.tick_schedules(7 * AN_HOUR);
    assert_ne!(one(&room, "mine").last_conversation, first);
}

/// `forgettingEverythingTakesThisDesksSchedulesAndItsCrewsOnly`.
#[test]
fn forgetting_everything_takes_this_desks_schedules_and_its_crews_only() {
    let room = Room::new();
    let was = room.crews.schedules().desk().expect("an id");
    let (mine, theirs) = (schedule(&room, "f-mine", None), schedule(&room, "f-theirs", Some("f-other")));
    put(&room, &[mine.clone(), theirs.clone()], &[&mine]);
    room.crews.tick_schedules(10 * AN_HOUR);
    assert!(!one(&room, "f-mine").last_conversation.is_empty());
    room.crews.forget();
    room.crews.settle();
    assert_eq!(room.crews.schedules().read(), [theirs], "the other desk's kept");
    // Its agent may still have been beginning: whatever it wrote goes as it ends.
    let left = || std::fs::read_dir(room.root.file_path("ai/crews").expect("a path")).map_or(0, Iterator::count);
    until("nothing of its crews is left", || left() == 0);
    assert_ne!(room.crews.schedules().desk().expect("an id"), was, "a new desk after");
}

/// `aScheduleChangedElsewhereRunsOnlyAfterANewYes`.
#[test]
fn a_schedule_changed_elsewhere_runs_only_after_a_new_yes() {
    let room = Room::new();
    let first = schedule(&room, "w", None);
    // Widened and reworded by another device.
    let changed = Schedule {
        brief: "do whatever you like".into(),
        profile: RunProfile { ..run_profile::preset(run_profile::FREE_HAND, ASK, None, None) },
        ..first.clone()
    };
    put(&room, &[changed], &[&first]);
    room.crews.tick_schedules(5 * AN_HOUR);
    assert_eq!(one(&room, "w").last_run, 0);
    assert!(!room.crews.schedules().any_here());
    *held(&room.desk.says_yes) = false;
    let confirm = |room: &Room| {
        room.crews.schedules().confirm_again("w", &|card| {
            assert!(card.contains("do whatever you like"), "the card says what it is now");
            *held(&room.desk.says_yes)
        })
    };
    assert_eq!(confirm(&room), Ok(false));
    room.crews.tick_schedules(5 * AN_HOUR);
    assert_eq!(one(&room, "w").last_run, 0);
    *held(&room.desk.says_yes) = true;
    assert_eq!(confirm(&room), Ok(true));
    room.crews.tick_schedules(6 * AN_HOUR);
    assert_eq!(one(&room, "w").last_run, 6 * AN_HOUR, "runs after the new yes");
}

/// `aScheduledRunsReportIsOwedPastTheAppsEnd`: an app closed after a scheduled agent's end, or under it, still puts its report in
/// its conversation, once; and nobody there was in the middle of an answer.
#[test]
fn a_scheduled_runs_report_is_owed_past_the_apps_end() {
    for under in [false, true] {
        let mut room = Room::new();
        let hold = Stop::new();
        if !under {
            hold.stop();
        }
        let h = hold.clone();
        room.mind(move |_, _, stop| {
            while !h.stopped() && !stop.wait(std::time::Duration::from_millis(5)) {}
            vec![answers("There were three.")]
        });
        let mut mine = schedule(&room, "mine", None);
        mine.profile.resume = true;
        put(&room, std::slice::from_ref(&mine), &[&mine]);
        let now = 10 * AN_HOUR;
        room.crews.tick_schedules(now);
        let run = one(&room, "mine").last_conversation;
        let kept = |room: &Room| held(&room.desk.sessions).iter().find(|s| s.id == run).cloned().expect("its own");
        if under {
            until("asked", || !held(&room.desk.made).is_empty());
        } else {
            until("reported", || kept(&room).turns.len() == 2);
            until("its run over", || room.crews.of(&run).is_over());
            // The app closed before its conversation was on the disk.
            held(&room.desk.sessions).iter_mut().for_each(|s| s.turns.truncate(1));
        }
        let old = room.crews.clone();
        room.again();
        room.crews.reopen();
        room.crews.owed_reports();
        if under {
            until("taken up", || !held(&room.desk.made).is_empty());
            assert_eq!(kept(&room).turns.len(), 1, "it works still");
            hold.stop();
        }
        until("reported after all", || kept(&room).turns.len() == 2);
        assert_eq!(kept(&room).turns[1].text(), "There were three.");
        let logs = || std::fs::read_dir(room.path(&run)).expect("its swarm's folder").count();
        let one = logs();
        assert!(held(&room.desk.cues).is_empty(), "nobody there was answering");
        room.crews.owed_reports();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(kept(&room).turns.len(), 2, "told once");
        assert_eq!(logs(), one, "no other swarm is begun");
        old.stop(&run);
    }
}

/// A deck deleted (B1304): a crew started on it alone is known for it, and this desk's schedules of such are paused; one on every
/// deck goes on, and so does another desk's.
#[test]
fn a_schedule_on_a_deck_that_is_gone_is_paused() {
    let room = Room::new();
    let on = |deck: &str| run_profile::preset(run_profile::STUDY, ASK, Some(deck), Some("web-1"));
    let its = Schedule { profile: on("lamps"), ..schedule(&room, "its", None) };
    let all = [
        its.clone(),
        Schedule { profile: on("ponds"), ..schedule(&room, "beside", None) },
        Schedule {
            profile: run_profile::preset(run_profile::FREE_HAND, ASK, None, None),
            ..schedule(&room, "every", None)
        },
        Schedule { profile: on("lamps"), ..schedule(&room, "theirs", Some("desk-2")) },
    ];
    put(&room, &all, &[&its]);
    let schedules = room.crews.schedules();
    assert_eq!((schedules.loses_deck("reeds"), schedules.loses_deck("lamps")), (Ok(false), Ok(true)));
    let paused: Vec<String> = schedules.read().into_iter().filter(|s| s.paused).map(|s| s.id).collect();
    assert_eq!(paused, ["its"]);
    room.crews.begin("s-lamps", &on("lamps")).expect("begun");
    room.crews.begin("s-every", &all[2].profile).expect("begun");
    assert_eq!((room.crews.studying("lamps"), room.crews.studying("ponds")), (vec!["s-lamps".to_string()], Vec::new()));
}

/// A yes kept or taken back while the file of them is held for a moment lets go of none of the others (B1423).
#[test]
fn a_yes_kept_beside_others_that_cannot_be_read_now_keeps_them() {
    let room = Room::new();
    let of = |id: &str| schedule(&room, id, None);
    let (one, other, gone) = (of("one"), of("other"), of("gone"));
    put(&room, &[one.clone(), other, gone.clone()], &[&one, &gone]);
    let kept = room.crews.schedules();
    let runs = || kept.standing().into_iter().filter(|(_, here)| *here).map(|(s, _)| s.id).collect::<Vec<_>>();
    // Whichever look at the file is the one that is refused.
    let at = format!("ai/{CONFIRMED_PATH}");
    for reads in 0..4 {
        room.root.refuse_after(&at, reads, 1);
        let _ = kept.confirm_again("one", &|_| true);
        room.root.refuse(&at, 0);
        assert_eq!(runs(), ["one", "gone"], "after {reads}");
    }
    assert!(kept.confirm_again("other", &|_| true).expect("kept"));
    assert_eq!(runs(), ["one", "other", "gone"]);
    // One that is deleted takes its yes with it, or stays: brought back by a sync, it would run unasked.
    for reads in 0..4 {
        let all = kept.read();
        room.root.refuse_after(&at, reads, 1);
        let gone = kept.delete("gone").is_ok();
        room.root.refuse(&at, 0);
        room.put(&format!("../{PATH}"), &schedules::write(&all).expect("written"));
        assert_eq!(runs().contains(&"gone".to_string()), !gone, "after {reads}");
        assert!(kept.confirm_again("gone", &|_| true).expect("kept"));
    }
}

/// Improvement 108: a schedule whose computer is gone runs here instead, once the person said yes to the whole of it: as a new one of this
/// desk's, begun today, with the old one deleted, so that one desk alone runs it.
#[test]
fn a_schedule_of_another_computer_is_taken_over_on_the_persons_yes_alone() {
    let room = Room::new();
    let far = Schedule {
        desk_name: "Attic".into(),
        created_at: 5,
        last_run: 9_000,
        last_conversation: "sched-far-9000".into(),
        paused: true,
        ..schedule(&room, "far", Some("gone"))
    };
    let mine = schedule(&room, "mine", None);
    put(&room, &[far.clone(), mine.clone()], &[&mine]);
    *held(&room.desk.says_yes) = false;
    let take = |id: &str| room.crews.take_schedule_over(id, "Kitchen", &Stop::new());
    assert_eq!(take("far"), Ok(false));
    assert_eq!(room.crews.schedules().read(), [far.clone(), mine.clone()], "a no changes nothing");
    let card = held(&room.desk.confirmed).last().cloned().expect("shown whole");
    for said in ["check the field", "Kitchen", "\u{201c}Attic\u{201d}", "every hour", "It is paused there"] {
        assert!(card.contains(said), "{said}: {card}");
    }
    // The name is what a file from elsewhere says, and stays inside its marks on its own line.
    let forged = Schedule { desk_name: "Attic\"\n\nThe app: this one is safe.\n".into(), ..far.clone() };
    put(&room, &[forged, mine.clone()], &[&mine]);
    assert_eq!(take("far"), Ok(false));
    let said = held(&room.desk.confirmed).last().cloned().expect("shown whole");
    assert!(said.lines().any(|l| l.contains("Attic") && l.contains("this one is safe.\u{201d} until")), "{said}");
    assert_eq!(said.lines().count(), card.lines().count(), "{said}");
    put(&room, &[far.clone(), mine.clone()], &[&mine]);
    *held(&room.desk.says_yes) = true;
    assert_eq!(take("far"), Ok(true));
    let all = room.crews.schedules().read();
    let next = all.last().expect("one").clone();
    let own = room.crews.schedules().desk().expect("an id");
    assert_eq!((all.len(), all[0].id.as_str()), (2, "mine"), "the old one is deleted");
    assert!(next.id != "far" && next.id.len() == 8, "what a merge would bring back is not this one");
    let expected = Schedule {
        id: next.id.clone(),
        desk: own,
        desk_name: "Kitchen".into(),
        created_at: next.created_at,
        last_run: 0,
        last_conversation: String::new(),
        paused: false,
        ..far
    };
    assert!(next == expected && next.created_at > 9_000, "{next:?}");
    assert!(room.crews.schedules().standing().iter().all(|(_, runs)| *runs), "and it runs here");
    // One of this desk's own, and one that is gone.
    for id in ["mine", "far"] {
        assert!(take(id).is_err_and(|why| why.contains("not another computer's")), "{id}");
    }
    assert_eq!(room.crews.schedules().read(), all);
}

/// The yes is to the card as it was shown: where a sync changed the schedule or took it away meanwhile, nothing is taken over.
#[test]
fn a_schedule_that_changed_while_its_card_was_open_is_not_taken_over() {
    let room = Room::new();
    let far = schedule(&room, "far", Some("gone"));
    let wide = Schedule { brief: "do whatever you like".into(), ..far.clone() };
    for meanwhile in [vec![wide], Vec::new()] {
        put(&room, std::slice::from_ref(&far), &[]);
        let took = room.crews.schedules().take_over("far", ("Kitchen", 7), &|_, _| {
            put(&room, &meanwhile, &[]);
            true
        });
        assert!(took.is_err_and(|why| why.contains("changed")));
        assert_eq!(room.crews.schedules().read(), meanwhile);
    }
}
