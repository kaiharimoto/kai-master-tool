//! What a paired phone's messages do at the desk (`RemoteDesk`), and the desk's own switch for its remote (`RemoteDoor`).
//! `RemoteAiOffTest` and `RemoteInsideOnlyTest` are transcribed by name; the crew itself, which runs on a model, waits for
//! the app's crews, so what it is started with is held here. Every name, id and key is made up.
#![allow(clippy::disallowed_types)] // Whether anything listens is asked by knocking.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_ai::remote::desk::{self, AI_OFF, App, Go, Live, OpenDeck, RemoteDesk, Reversed, Swarm, Waiting};
use neue_ai::remote::remote_door::{self, Around, RemoteDoor};
use neue_ai::remote::{Files, mail_desk};
use neue_core::ai::crew::crew_fold;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::crew_review::{CrewWrite, EntryChange, KEPT};
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::crew::schedules::{self, Schedule};
use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed::{self, Ask, RemoteFeed};
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::{self, Decide, RemoteMessage};
use neue_core::ai::remote::remote_pairing;
use neue_core::ai::swarm::keep::keep_journal::{JournalEntry, JournalOutcome};
use neue_core::ai::swarm::swarm_feed::{self, CampaignCard, ClassCard, SwarmFeed};
use neue_core::ai::tool_tiers::OFF;
use neue_core::kotlinx::{self, Config, Typed};
use neue_net::identity::{self, Identity, Signs};
use neue_net::phone_link::{self, PhoneLink};

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().expect("mine")
}

#[derive(Default)]
struct Kept(Mutex<BTreeMap<String, String>>, AtomicBool, Mutex<&'static str>);

impl Files for Kept {
    fn read(&self, path: &str) -> Option<String> {
        if *held(&self.2) == path { None } else { held(&self.0).get(path).cloned() }
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        if self.1.load(Ordering::SeqCst) {
            return Err("The disk is full.".into());
        }
        match text {
            Some(text) => drop(held(&self.0).insert(path.to_string(), text.to_string())),
            None => drop(held(&self.0).remove(path)),
        }
        Ok(())
    }

    fn size(&self, path: &str) -> Option<u64> {
        held(&self.0).get(path).map(|t| t.len() as u64)
    }

    fn list(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
}

/// An app that keeps what it was asked to do.
#[derive(Default)]
struct Desk {
    off: AtomicBool,
    did: Mutex<Vec<String>>,
    waiting: Mutex<Vec<Waiting>>,
    reviews: Mutex<Vec<CrewWrite>>,
    schedules: Mutex<Vec<(Schedule, bool)>>,
    deck: Mutex<Option<OpenDeck>>,
    started: Mutex<Option<RunProfile>>,
    address: Mutex<String>,
    busy: AtomicBool,
    swarm: Option<Campaigns>,
}

#[derive(Default)]
struct Campaigns {
    now: SwarmFeed,
    /// What the phone's line last read, when that is something else.
    before: Option<SwarmFeed>,
    journal: Vec<JournalEntry>,
    did: Mutex<Vec<String>>,
}

impl Desk {
    fn does(&self, what: impl Debug) {
        held(&self.did).push(format!("{what:?}"));
    }

    fn done(&self) -> Vec<String> {
        std::mem::take(&mut *held(&self.did))
    }
}

impl App for Desk {
    fn ai_on(&self) -> bool {
        !self.off.load(Ordering::SeqCst)
    }

    fn crews(&self) -> Vec<Live> {
        let mut spawned = CrewEntry::new(1, "t1", crew_log::SPAWNED);
        (spawned.seq, spawned.role, spawned.text) = (1, Some("scout".into()), "look".into());
        let mut report = CrewEntry::new(2, "t1", crew_log::REPORT);
        (report.seq, report.text) = (2, "Three lines checked.".into());
        let mut ended = CrewEntry::new(3, "t1", crew_log::ENDED);
        (ended.seq, ended.state) = (3, Some(crew_log::DONE.into()));
        let crew = crew_fold::fold(&[spawned, report, ended], true);
        let live = |id: &str, title: Option<&str>, limit: Option<&str>| {
            let mut crew = crew.clone();
            (crew.over, crew.limit) = (limit.is_some(), limit.map(String::from));
            Live { conversation: id.into(), title: title.map(String::from), crew }
        };
        vec![live("s1", Some("A made-up study"), None), live("s2", Some(" "), Some("Its minutes are spent."))]
    }

    fn waiting(&self) -> Vec<Waiting> {
        held(&self.waiting).clone()
    }

    fn reply(&self, question: &str, yes: bool) {
        self.does(("reply", question, yes));
    }

    fn schedules(&self) -> Vec<(Schedule, bool)> {
        held(&self.schedules).clone()
    }

    fn pause(&self, schedule: &str, paused: bool) -> Result<(), String> {
        self.does(("pause", schedule, paused));
        Ok(())
    }

    fn confirm(&self, schedule: &str, print: &str) -> Result<(), String> {
        self.does(("confirm", schedule, print));
        if print == "right" { Ok(()) } else { Err("That schedule is not as your phone showed it.".into()) }
    }

    fn deck(&self) -> Option<OpenDeck> {
        held(&self.deck).clone()
    }

    fn address(&self) -> String {
        held(&self.address).clone()
    }

    fn stop(&self, conversation: &str) {
        self.does(("stop", conversation));
    }

    fn cancel(&self, conversation: &str, task: &str) {
        self.does(("cancel", conversation, task));
    }

    fn start(&self, brief: &str, profile: &RunProfile) -> Result<(), String> {
        if self.busy.load(Ordering::SeqCst) {
            return Err(desk::BUSY.into());
        }
        self.does(("start", brief));
        *held(&self.started) = Some(profile.clone());
        Ok(())
    }

    fn reviews(&self, conversation: &str) -> Vec<CrewWrite> {
        if conversation == "s1" { held(&self.reviews).clone() } else { Vec::new() }
    }

    fn keep(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.does(("keep", conversation, n));
        Ok(())
    }

    fn undo(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.does(("undo", conversation, n));
        if n == 1 { Ok(()) } else { Err("It changed since.".into()) }
    }

    fn tap(&self, target: &str, kind: &str, via: &str) -> bool {
        self.does(("tap", target, kind, via));
        kind != "not_now"
    }

    fn asks(&self) -> Vec<Ask> {
        let q = r#"{"id":"q-1","at":1,"claim":"Three come in"}"#;
        vec![Ask {
            deck: "d1".into(),
            deck_name: "One".into(),
            question: Some(read(q)),
            change: String::new(),
            earlier: Vec::new(),
            title: String::new(),
            too_long: false,
            parts: Vec::new(),
            proved: 0,
            over: 0,
            mixed: false,
        }]
    }

    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String> {
        self.does(("decide", &answer.id, answer.yes, device));
        no("That question is not as your phone showed it any more.")
    }

    fn swarm(&self) -> Option<&dyn Swarm> {
        self.swarm.as_ref().map(|s| s as &dyn Swarm)
    }
}

impl Campaigns {
    fn does(&self, what: impl Debug) -> String {
        held(&self.did).push(format!("{what:?}"));
        "As it says.".into()
    }
}

impl Swarm for Campaigns {
    fn shown(&self) -> SwarmFeed {
        self.before.clone().unwrap_or_else(|| self.now.clone())
    }

    fn feed(&self) -> SwarmFeed {
        self.now.clone()
    }

    fn journals(&self) -> Vec<(String, Vec<JournalEntry>)> {
        vec![("c/1".into(), self.journal.clone())]
    }

    fn has(&self, campaign: &str) -> bool {
        campaign == "c1"
    }

    fn agree(&self, row: (&str, i32), device: &str, sampled: bool, print: &str) -> Result<String, String> {
        let said = self.does(("agree", row, device, sampled, print));
        if print == "p4" { Ok(said) } else { Err("It moved.".into()) }
    }

    fn reverse(&self, row: (&str, i32), keep: bool, by: Reversed<'_>) -> String {
        self.does(("reverse", row, keep, by.device, by.why, by.sampled, by.print))
    }

    fn reverse_batch(&self, rows: (&str, &[i32]), keep: bool, sampled: &[i32], by: Reversed<'_>) -> String {
        assert!(!by.sampled, "a batch says which apart");
        self.does(("batch", rows, keep, sampled, by.device, by.why, by.print))
    }

    fn steer(&self, campaign: &str, deck: &str, target: &str, mark: &str, words: &str) -> String {
        self.does(("steer", campaign, deck, target, mark, words))
    }

    fn route(&self, campaign: &str, order: &str) -> String {
        self.does(("route", campaign, order))
    }

    fn class(&self, campaign: &str, class: &str, op: &str) -> String {
        self.does(("class", campaign, class, op))
    }

    fn go(&self, campaign: &str, to: Go) -> Result<(), String> {
        self.does(("go", campaign, to));
        Ok(())
    }
}

fn phone() -> RemoteDevice {
    RemoteDevice {
        name: "A made-up phone".into(),
        fingerprint: "0123456789abcdef0123".into(),
        approval_key: "key".into(),
        paired_at: 0,
        last_seen: 0,
    }
}

fn m(text: &str) -> RemoteMessage {
    remote_messages::decode(text).unwrap_or_else(|| panic!("no message: {text}"))
}

fn read<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config::DEFAULT).unwrap_or_else(|why| panic!("{why:?}: {text}"))
}

fn said(desk: &Desk, text: &str) -> Result<String, String> {
    RemoteDesk::new(desk, &Kept::default()).apply(&phone(), &m(text))
}

#[allow(clippy::unnecessary_wraps)] // Set beside `no`, for what a message comes to.
fn yes(text: &str) -> Result<String, String> {
    Ok(text.to_string())
}

fn no(text: &str) -> Result<String, String> {
    Err(text.to_string())
}

fn feed(desk: &Desk) -> RemoteFeed {
    RemoteDesk::new(desk, &Kept::default()).feed()
}

/// `aiOffRefusesEveryMessage`: here of every kind there is.
#[test]
fn ai_off_refuses_every_message() {
    let desk = Desk { swarm: Some(Campaigns::default()), ..Desk::default() };
    desk.off.store(true, Ordering::SeqCst);
    let all = include_str!("../../../../fixtures/remote/messages.txt");
    assert_eq!(all.lines().count(), 14);
    for text in all.lines() {
        assert_eq!(said(&desk, text), no(AI_OFF), "{text}");
    }
    assert!(desk.done().is_empty() && held(&desk.swarm.as_ref().expect("one").did).is_empty());
}

/// `thePhonesSwitchStartsACrewThatReadsNothingFromOutside`.
#[test]
fn the_phones_switch_starts_a_crew_that_reads_nothing_from_outside() {
    let desk = Desk::default();
    let start = r#"{"type":"start","profile":"free-hand","brief":"Write my notes in.","minutes":20,"insideOnly":true}"#;
    let said = said(&desk, start).expect("started");
    assert_eq!(said, "Started under 'free-hand', for 20 minutes, reading nothing from outside the app.");
    let profile = held(&desk.started).take().expect("a profile");
    assert!(profile.inside_only && profile.bars_outside("web_search") && profile.bars_outside("rulings"));
    assert_eq!((profile.tiers.outward.as_str(), profile.budget.minutes), (OFF, 20));
    assert_eq!(desk.done(), [r#"("start", "Write my notes in.")"#]);
}

/// `withoutItThePhonesStartIsAsItWas`.
#[test]
fn without_it_the_phones_start_is_as_it_was() {
    let desk = Desk::default();
    let start = r#"{"type":"start","profile":"free-hand","brief":"Find what beats the deck.","minutes":20}"#;
    assert_eq!(said(&desk, start), yes("Started under 'free-hand', for 20 minutes."));
    let profile = held(&desk.started).take().expect("a profile");
    assert!(!profile.inside_only && !profile.bars_outside("web_search") && profile.tiers.outward != OFF);
}

/// The same Start pressed twice on the phone, its first answer lost: the second begins nothing for ten minutes and says what is at work;
/// one that began nothing, or asks for something else, is no first (LATER 43).
#[test]
fn a_start_pressed_twice_begins_one_swarm() {
    const MINUTE: i64 = 60_000;
    let (desk, files) = (Desk::default(), Kept::default());
    let start = |brief: &str, profile: &str, at: i64| {
        let text = format!(r#"{{"type":"start","profile":"{profile}","brief":"{brief}","minutes":20}}"#);
        RemoteDesk::new(&desk, &files).at(1_000_000 + at * MINUTE).apply(&phone(), &m(&text))
    };
    desk.busy.store(true, Ordering::SeqCst);
    assert!(start("Find what beats the deck.", "look-only", 0).is_err());
    desk.busy.store(false, Ordering::SeqCst);
    let begun = |said: Result<String, String>| said.is_ok_and(|words| words.starts_with("Started under"));
    assert!(begun(start("Find what beats the deck.", "look-only", 0)));
    let twice = "Your desk began this swarm 3 minutes ago: \u{201c}Find what beats the deck.\u{201d}, under 'look-only'. To begin another \
                 like it, change its words or wait ten minutes.";
    assert_eq!(start(" Find what beats the deck. ", "look-only", 3), no(twice));
    assert!(begun(start("Find what beats the deck.", "free-hand", 3)));
    assert!(begun(start("Find what the deck beats.", "look-only", 3)));
    assert!(
        start("Find what beats the deck.", "look-only", 9).is_err()
            && begun(start("Find what beats the deck.", "look-only", 10))
    );
    assert_eq!(desk.done().len(), 4);
}

#[test]
fn a_start_is_of_the_deck_and_the_budget_the_phone_signed() {
    let desk = Desk::default();
    let study =
        r#"{"type":"start","profile":"study","brief":"read","minutes":45,"deck":"d1","deckName":"A made-up deck"}"#;
    let other = "The deck open on your desk changed since your phone showed it: open your desk again.";
    assert_eq!(said(&desk, study), no(other), "none is open");
    *held(&desk.deck) = Some(OpenDeck { id: "d2".into(), name: "Another".into(), web: None });
    assert_eq!(said(&desk, study), no(other));
    *held(&desk.deck) = Some(OpenDeck { id: "d1".into(), name: "A made-up deck".into(), web: Some("w1".into()) });
    desk.busy.store(true, Ordering::SeqCst);
    assert_eq!(said(&desk, study), no("The desk is answering something now; try again when it is done."));
    desk.busy.store(false, Ordering::SeqCst);
    assert!(held(&desk.started).is_none() && desk.done().is_empty());
    assert_eq!(said(&desk, study), yes("Started under 'study', for 45 minutes."));
    let profile = held(&desk.started).take().expect("a profile");
    let own = run_profile::preset("study", "ask", Some("d1"), Some("w1"));
    assert_eq!(profile, RunProfile { budget: RunBudget::of_minutes(45), ..own }.sanitised());
    // What the desk's own dialog would not start.
    for (from, to, why) in [
        ("45", "0", "Say how many minutes it may take."),
        ("45", "1441", "At most 24 hours."),
        (r#""read""#, r#"" ""#, "Say what the swarm should do."),
        (r#""study""#, r#""everything""#, "Choose where to start from."),
    ] {
        assert_eq!(said(&desk, &study.replace(from, to)), no(why));
    }
    assert!(held(&desk.started).is_none());
}

/// The tray's questions stand in the feed, and a signed answer to one goes to the window with the phone's name: what it comes to is the window's to say.
#[test]
fn an_answer_to_the_tray_is_the_windows_to_take() {
    let desk = Desk::default();
    let asks = feed(&desk).asks;
    assert_eq!(asks.iter().filter_map(|a| Some(a.question.as_ref()?.id.as_str())).collect::<Vec<_>>(), ["q-1"]);
    let told = said(&desk, r#"{"type":"decide","deck":"d1","id":"q-1","yes":false,"print":"p"}"#);
    assert_eq!(told, no("That question is not as your phone showed it any more."));
    assert_eq!(desk.done(), [r#"("decide", "q-1", false, "A made-up phone")"#]);
}

#[test]
fn an_answer_is_to_the_question_the_phone_showed() {
    let desk = Desk::default();
    let row = |id: &str, title: &str| Waiting {
        conversation: "s1".into(),
        id: id.into(),
        who: "scout".into(),
        title: title.into(),
        detail: "a made-up deck".into(),
    };
    *held(&desk.waiting) = vec![row("q1", "Write to it?"), row("q2", "Read it?")];
    let shown = feed(&desk).questions;
    assert_eq!(shown.iter().map(|q| (q.id.as_str(), q.too_long)).collect::<Vec<_>>(), [("q1", false), ("q2", false)]);
    let answer = |reply: &str, print: &str| {
        format!(r#"{{"type":"answer","conversation":"s1","question":"q1","reply":"{reply}","print":"{print}"}}"#)
    };
    assert_eq!(said(&desk, &answer("yes", &shown[0].print)), yes("Allowed."));
    assert_eq!(desk.done(), [r#"("reply", "q1", true)"#]);
    // A no, and what is only assumed, never grant, whatever was shown.
    for reply in ["no", "assume"] {
        assert_eq!(said(&desk, &answer(reply, "")), yes("Not allowed."));
        assert_eq!(desk.done(), [r#"("reply", "q1", false)"#]);
    }
    // A yes to anything else: another question's, or this one with other words by now.
    let moved = "That question is not the one your phone showed: open your desk again.";
    assert_eq!(said(&desk, &answer("yes", &shown[1].print)), no(moved));
    held(&desk.waiting)[0].detail = "another deck".into();
    assert_eq!(said(&desk, &answer("yes", &shown[0].print)), no(moved));
    let gone = "That question is no longer waiting.";
    assert_eq!(said(&desk, &answer("no", "").replace("s1", "s2")), no(gone));
    held(&desk.waiting).remove(0);
    assert_eq!(said(&desk, &answer("no", "")), no(gone));
    assert!(desk.done().is_empty());
}

fn write(n: i32, words: &str) -> CrewWrite {
    let text = r#"{"n":0,"task":"t1","role":"worker","tool":"memory_add","resource":"guide:d1","words":"","at":1,"path":"guides/d1.md","kind":"memory"}"#;
    CrewWrite { n, words: words.into(), ..read(text) }
}

#[test]
fn a_change_is_kept_or_undone_only_as_the_phone_showed_it() {
    let desk = Desk::default();
    let mut second = write(2, "Adds two lines");
    (second.added, second.removed, second.outside) = (vec!["a".into(), "b".into()], vec!["c".into()], vec!["x".into()]);
    let mut third = write(3, "One play");
    third.entries = vec![read::<EntryChange>(r#"{"id":"e1"}"#)];
    *held(&desk.reviews) = vec![write(1, "Writes the guide"), second, third];
    held(&desk.reviews).push(CrewWrite { state: KEPT.into(), ..write(4, "Kept already") });
    held(&desk.reviews).push(CrewWrite { added: vec!["a".into()], ..write(5, "Adds one") });

    let shown = feed(&desk).reviews;
    let is: Vec<_> = shown.iter().map(|c| (c.n.as_str(), c.summary.as_str(), c.outside)).collect();
    assert_eq!(
        is,
        [
            ("1", "the file changed", false),
            ("2", "+2 \u{2212}1 entries", true),
            ("3", "1 playbook entries", false),
            ("5", "+1 \u{2212}0 entries", false)
        ]
    );
    assert!(shown.iter().all(|c| !c.too_long));
    let one = &shown[0];
    assert_eq!(
        (one.who.as_str(), one.on.as_str(), one.words.as_str()),
        ("worker (t1)", "memory_add · guide:d1", "Writes the guide")
    );

    let review = |n: &str, keep: bool, print: &str| {
        format!(r#"{{"type":"review","conversation":"s1","change":"{n}","keep":{keep},"print":"{print}"}}"#)
    };
    assert_eq!(said(&desk, &review("1", true, &one.print)), yes("Kept."));
    assert_eq!(said(&desk, &review("1", false, &one.print)), yes("Undone."));
    assert_eq!(said(&desk, &review("2", false, &shown[1].print)), no("It changed since."));
    assert_eq!(desk.done(), [r#"("keep", "s1", 1)"#, r#"("undo", "s1", 1)"#, r#"("undo", "s1", 2)"#]);

    let moved = "That change is not the one your phone showed: open the review again.";
    let none = "That change is not in this swarm's review.";
    let kept = desk::change("s1", &held(&desk.reviews)[3]).print;
    for keep in [true, false] {
        assert_eq!(said(&desk, &review("1", keep, &shown[1].print)), no(moved));
        assert_eq!(said(&desk, &review("9", keep, &one.print)), no(none));
        assert_eq!(said(&desk, &review("1", keep, &one.print).replace("s1", "s2")), no(none));
        assert_eq!(said(&desk, &review("one", keep, &one.print)), no("A change is named by its number."));
        assert_eq!(said(&desk, &review("4", keep, &kept)), no("That change is decided already."));
    }
    assert!(desk.done().is_empty());

    // A word on it may be said once it is decided too; and is on the very change the phone showed.
    let tap = |n: &str, kind: &str, print: &str| {
        format!(r#"{{"type":"feedback","conversation":"s1","change":"{n}","kind":"{kind}","print":"{print}"}}"#)
    };
    assert_eq!(said(&desk, &tap("4", "not_good", &kept)), yes("Marked not good."));
    assert_eq!(desk.done(), [r#"("tap", "crew:s1/4", "not_good", "phone:A made-up phone")"#]);
    assert_eq!(said(&desk, &tap("4", "not_now", &kept)), no("That could not be marked."));
    assert_eq!(desk.done().len(), 1);
    assert_eq!(said(&desk, &tap("4", "good", &one.print)), no(moved));
    assert_eq!(said(&desk, &tap("9", "good", &one.print)), no(none));
    assert_eq!(said(&desk, &tap("x", "good", &one.print)), no("A change is named by its number."));
    assert!(desk.done().is_empty());
    // A long name is kept short.
    let long = RemoteDevice { name: "n".repeat(99), ..phone() };
    let _ = RemoteDesk::new(&desk, &Kept::default()).apply(&long, &m(&tap("4", "good", &kept)));
    assert_eq!(desk.done(), [format!(r#"("tap", "crew:s1/4", "good", "phone:{}")"#, "n".repeat(60))]);
}

#[test]
fn a_stop_and_a_schedule_are_done_by_the_desks_own_means() {
    let desk = Desk::default();
    assert_eq!(said(&desk, r#"{"type":"stop","conversation":"s1"}"#), yes("Stopping."));
    assert_eq!(said(&desk, r#"{"type":"stop","conversation":"s1","task":"scout-2"}"#), yes("Stopping."));
    let op = |op: &str, print: &str| format!(r#"{{"type":"schedule","id":"n1","op":"{op}","print":"{print}"}}"#);
    assert_eq!(said(&desk, &op("pause", "p")), yes("Paused."));
    assert_eq!(said(&desk, &op("resume", "p")), yes("Resumed."));
    assert_eq!(said(&desk, &op("confirm", "right")), yes("Confirmed to run on this desk."));
    assert_eq!(said(&desk, &op("confirm", "p")), no("That schedule is not as your phone showed it."));
    let want = [
        r#"("stop", "s1")"#,
        r#"("cancel", "s1", "scout-2")"#,
        r#"("pause", "n1", true)"#,
        r#"("pause", "n1", false)"#,
        r#"("confirm", "n1", "right")"#,
        r#"("confirm", "n1", "p")"#,
    ];
    assert_eq!(desk.done(), want);
}

#[test]
fn heavy_swarm_moves_only_as_the_phone_showed_it() {
    let off = Desk::default();
    for text in include_str!("../../../../fixtures/remote/messages.txt").lines().filter(|l| l.contains("swarm-")) {
        assert_eq!(said(&off, text), no("Heavy Swarm is off on the desk: turn it on there."), "{text}");
    }
    let mut card: CampaignCard = read(r#"{"id":"c1","name":"A made-up campaign","deck":"d1","state":"running"}"#);
    card.print = swarm_feed::print_campaign(&card);
    let mut class: ClassCard = read(r#"{"cls":"plays","words":"Plays","paused":false,"campaign":"c1"}"#);
    class.print = swarm_feed::print_class(&class);
    let (whole, part) = (card.print.clone(), class.print.clone());
    let now = SwarmFeed { campaigns: vec![card], classes: vec![class], ..SwarmFeed::default() };
    let desk = Desk { swarm: Some(Campaigns { now: now.clone(), ..Campaigns::default() }), ..Desk::default() };
    assert_eq!(feed(&desk).swarm, Some(now));
    assert_eq!(feed(&off).swarm, None);
    let did = || std::mem::take(&mut *held(&desk.swarm.as_ref().expect("one").did)).join("; ");
    let as_it_says = || yes("As it says.");

    // The journal's own, held to its print under its lock: handed on whole, the phone by its fingerprint's beginning.
    let undo =
        r#"{"type":"swarm-reverse","campaign":"c1","n":4,"to":"undo","why":"made up","print":"p4","sampled":true}"#;
    assert_eq!(said(&desk, undo), as_it_says());
    assert_eq!(did(), r#"("reverse", ("c1", 4), false, "0123456789abcdef", "made up", true, "p4")"#);
    assert_eq!(said(&desk, &undo.replace("undo", "keep")), as_it_says());
    assert!(did().starts_with(r#"("reverse", ("c1", 4), true,"#));
    assert_eq!(said(&desk, &undo.replace("undo", "agree")), as_it_says());
    assert_eq!(did(), r#"("agree", ("c1", 4), "0123456789abcdef", true, "p4")"#);
    assert_eq!(said(&desk, &undo.replace("undo", "agree").replace("p4", "p9")), no("It moved."));
    did();
    let batch = r#"{"type":"swarm-reverse-batch","campaign":"c1","ns":[4,5],"to":"keep","print":"p5","sampled":[5]}"#;
    assert_eq!(said(&desk, batch), as_it_says());
    assert_eq!(did(), r#"("batch", ("c1", [4, 5]), true, [5], "0123456789abcdef", "", "p5")"#);
    assert_eq!(said(&desk, &batch.replace("keep", "undo")), as_it_says());
    assert!(did().starts_with(r#"("batch", ("c1", [4, 5]), false,"#));

    // The campaign's, held to its card.
    let steer = format!(
        r#"{{"type":"swarm-steer","campaign":"c1","deck":"d1","target":"a play","mark":"DEEPER","words":"why","print":"{whole}"}}"#
    );
    let route = format!(r#"{{"type":"swarm-route","campaign":"c1","order":"cheap","print":"{whole}"}}"#);
    let go = format!(r#"{{"type":"swarm-start","campaign":"c1","op":"pause","print":"{whole}"}}"#);
    let class = format!(r#"{{"type":"swarm-class","campaign":"c1","cls":"plays","op":"pause","print":"{part}"}}"#);
    assert_eq!(said(&desk, &steer), as_it_says());
    assert_eq!(said(&desk, &route), as_it_says());
    assert_eq!(said(&desk, &class), as_it_says());
    assert_eq!(
        did(),
        r#"("steer", "c1", "d1", "a play", "DEEPER", "why"); ("route", "c1", "cheap"); ("class", "c1", "plays", "pause")"#
    );
    for (op, to, words) in [("pause", "Pause", "Paused."), ("stop", "Stop", "Stopped."), ("start", "On", "Running.")] {
        assert_eq!(said(&desk, &go.replace("pause", op)), yes(words));
        assert_eq!(did(), format!(r#"("go", "c1", {to})"#));
    }
    let moved = "That campaign is not as your phone showed it: open it again.";
    for text in [&steer, &route, &go] {
        assert_eq!(said(&desk, &text.replace(&whole, &part)), no(moved));
    }
    let elsewhere = |text: &str| text.replace("c1", "c2");
    assert_eq!(said(&desk, &elsewhere(&steer)), no("No campaign c2 on this desk."));
    assert_eq!(said(&desk, &elsewhere(&route)), no("No campaign c2 on this desk."));
    assert_eq!(said(&desk, &elsewhere(&class)), no("No campaign c2 on this desk."));
    assert_eq!(said(&desk, &elsewhere(&go)), no("A campaign is saved on the desk before the phone starts it."));
    assert_eq!(said(&desk, &class.replace("plays", "lines")), no("No class lines in that campaign."));
    assert!(
        said(&desk, &class.replace(&part, &whole)).expect_err("moved").starts_with("That class is not as your phone")
    );
    assert_eq!(did(), "");
}

#[test]
fn a_phone_is_shown_the_desk_as_it_is() {
    let (desk, files) = (Desk::default(), Kept::default());
    let nightly = Schedule {
        paused: true,
        ..read(&format!(
            r#"{{"id":"n1","brief":"Read the field.","profile":{},"everyMinutes":1440,"desk":"k1"}}"#,
            kotlinx::encode(&run_profile::preset("study", "ask", None, None), &Config::DEFAULT).expect("a profile")
        ))
    };
    *held(&desk.schedules) = vec![(nightly.clone(), true)];
    let feed = RemoteDesk::new(&desk, &files).feed();
    let crews: Vec<_> =
        feed.crews.iter().map(|c| (c.conversation.as_str(), c.title.as_str(), c.over, c.limit.as_str())).collect();
    assert_eq!(crews, [("s1", "A made-up study", false, ""), ("s2", "s2", true, "Its minutes are spent.")]);
    let task = &feed.crews[0].tasks[0];
    let is = (task.id.as_str(), task.role.as_str(), task.state.as_str(), task.report.as_str());
    assert_eq!(is, ("t1", "scout", "done", "Three lines checked."));
    let sched = &feed.schedules[0];
    assert!(!sched.too_long);
    assert_eq!(
        (sched.id.as_str(), sched.brief.as_str(), sched.paused, sched.runs_here),
        ("n1", "Read the field.", true, true)
    );
    assert_eq!((&sched.rhythm, &sched.print), (&schedules::rhythm_words(1440), &schedules::print(&nightly)));
    assert_eq!(sched.schedule, Some(nightly));
    assert_eq!((feed.deck.as_str(), feed.deck_name.as_str(), feed.door.as_str()), ("", "", ""));
    let minutes = |feed: &RemoteFeed| feed.profiles.iter().map(|p| (p.name.clone(), p.minutes)).collect::<Vec<_>>();
    assert_eq!(
        minutes(&feed),
        [("look-only", 30), ("study", 30), ("free-hand", 30), ("overnight", 480)].map(|(n, m)| (n.to_string(), m))
    );

    // What the person last gave each preset here, by the clock alone.
    let ran = |name: &str, budget: RunBudget| RunProfile { budget, ..run_profile::preset(name, "ask", None, None) };
    desk::remember(&files, &ran("study", RunBudget::of_minutes(50)));
    desk::remember(&files, &ran("overnight", RunBudget::of_minutes(480)));
    desk::remember(&files, &ran("study", RunBudget::of_minutes(75)));
    desk::remember(&files, &ran("overnight", RunBudget::of_dollars(4.0)));
    assert_eq!(files.read(desk::LAST_MINUTES).as_deref(), Some(r#"{"study":75,"overnight":480}"#));
    *held(&desk.deck) = Some(OpenDeck { id: "d1".into(), name: "A made-up deck".into(), web: None });
    *held(&desk.address) = "https://made-up.example/".into();
    assert_eq!(RemoteDesk::new(&desk, &files).feed().door, "", "told only while phones may come through it");
    let feed = RemoteDesk::new(&desk, &files).through(true).feed();
    assert_eq!(minutes(&feed)[1..], [("study".to_string(), 75), ("free-hand".into(), 30), ("overnight".into(), 480)]);
    assert_eq!((feed.deck.as_str(), feed.deck_name.as_str()), ("d1", "A made-up deck"));
    assert_eq!(feed.door, "wss://made-up.example/remote");
    files.write(desk::LAST_MINUTES, Some("{")).expect("written");
    assert!(desk::last_minutes(&files).0.is_empty());
}

/// What the desk's mail holds for a phone with no line: Heavy Swarm read now, and its journal a page at a time.
#[test]
fn the_desks_mail_holds_the_feed_and_the_journals_pages() {
    let entry = |n: i32, draft: &str, reverses: Option<i32>| JournalEntry {
        title: format!("Entry {n}"),
        reverses,
        ..JournalEntry::new(n, 5, "c/1", draft, JournalOutcome::Kept)
    };
    let mut journal: Vec<JournalEntry> = (1..=59).map(|n| entry(n, &format!("d{n}"), None)).collect();
    journal.push(JournalEntry { outcome: JournalOutcome::Undone, ..entry(60, "d3", Some(3)) });
    let now = SwarmFeed { at: 9, ..SwarmFeed::default() };
    let campaigns = Campaigns { now: now.clone(), before: Some(SwarmFeed::default()), journal, ..Campaigns::default() };
    let desk = Desk { swarm: Some(campaigns), ..Desk::default() };
    let files = Kept::default();
    let mut its = RemoteDesk::new(&desk, &files);
    let shown = mail_desk::Desk::shown(&mut its);
    let paths: Vec<_> = shown.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, [remote_mail::FEED, "mail/desk/swarm/c1/page-0.json", "mail/desk/swarm/c1/page-1.json"]);
    assert_eq!(remote_feed::decode(&shown[0].1).expect("a feed").swarm, Some(now));
    assert_eq!(its.feed().swarm, Some(SwarmFeed::default()), "a line waits for no read");
    let page = |k: usize| swarm_feed::decode_page(Some(&shown[k].1));
    let (newest, rest) = (page(1), page(2));
    assert_eq!((newest.len(), newest[0].n, rest.len(), rest[9].n), (50, 60, 10, 1));
    let third = rest.iter().find(|r| r.n == 3).expect("the third");
    assert_eq!((third.reversed, third.standing, third.standing_outcome.as_str()), (true, 60, "undone"));
    let fourth = rest.iter().find(|r| r.n == 4).expect("the fourth");
    assert_eq!((fourth.reversed, fourth.standing, fourth.title.as_str()), (false, 4, "Entry 4"));
    assert_eq!(mail_desk::Desk::profiles(&its), desk::profiles());

    desk.off.store(true, Ordering::SeqCst);
    assert!(mail_desk::Desk::shown(&mut its).is_empty(), "off, the phone is shown nothing");
    let stop = m(r#"{"type":"stop","conversation":"s1"}"#);
    assert_eq!(mail_desk::Desk::apply(&mut its, &phone(), &stop), no(AI_OFF));
}

// ---- The switch ----

struct Room {
    who: Arc<Identity>,
    logged: Mutex<Vec<String>>,
    at: Mutex<Vec<(String, IpAddr)>>,
    /// The phones it was told were paired.
    paired: Mutex<Vec<String>>,
}

impl Around for Room {
    fn addresses(&self) -> Vec<(String, IpAddr)> {
        held(&self.at).clone()
    }

    fn identity(&self) -> Result<Arc<dyn Signs>, String> {
        Ok(self.who.clone())
    }

    fn log(&self, line: &str) {
        held(&self.logged).push(line.to_string());
    }

    fn paired(&self, device: &RemoteDevice) {
        held(&self.paired).push(device.fingerprint.clone());
    }

    fn now(&self) -> i64 {
        now()
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_millis() as i64
}

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

struct Switch {
    app: Arc<Desk>,
    files: Arc<Kept>,
    room: Arc<Room>,
    door: RemoteDoor,
}

fn a_switch() -> Switch {
    let who = Arc::new(Identity::make("made up", now()).expect("made"));
    let (app, files) = (Arc::<Desk>::default(), Arc::<Kept>::default());
    let at = Mutex::new(vec![("Made-up".into(), HERE)]);
    let room = Arc::new(Room { who, logged: Mutex::default(), at, paired: Mutex::default() });
    let door = RemoteDoor::new(app.clone(), files.clone(), room.clone());
    Switch { app, files, room, door }
}

fn answers(port: u16) -> bool {
    TcpStream::connect_timeout(&SocketAddr::new(HERE, port), Duration::from_secs(2)).is_ok()
}

fn goes(what: &str, so: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_mins(1);
    while !so() {
        assert!(Instant::now() < until, "not in time: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_desk_listens_where_the_person_says_and_not_at_all_while_shut() {
    let Switch { app, files, room, door } = a_switch();
    assert!(!door.is_open() && door.door_end().is_none() && door.window_left() == 0 && door.devices().is_empty());
    assert!(!door.through_door(), "at home alone until the person says otherwise");
    assert_eq!(door.pairing_code(), Err("Open the door first.".into()));
    // Turned on while the door is shut, it opens nothing.
    assert_eq!(door.set_through_door(true), Ok(()));
    assert!(!door.is_open() && door.through_door());
    assert_eq!(door.set_through_door(false), Ok(()));
    assert_eq!(files.read(remote_door::THROUGH_DOOR).as_deref(), Some("off"));

    app.off.store(true, Ordering::SeqCst);
    assert_eq!(door.open(), Err(AI_OFF.into()));
    app.off.store(false, Ordering::SeqCst);
    held(&room.at).clear();
    let none = "This computer has no private network address (Wi-Fi or a cable at home) to listen on.";
    assert_eq!(door.open(), Err(none.into()));
    assert!(!door.is_open());

    // Several, and none chosen, or one that is no longer here: never guessed.
    let cable = IpAddr::from([192, 168, 1, 20]);
    *held(&room.at) = vec![("Cable".into(), cable), ("Made-up".into(), HERE)];
    let several = "This computer is on several networks: choose the one your phone is on, then open the door.";
    assert_eq!((door.open(), door.chosen()), (Err(several.into()), None));
    door.choose("192.168.7.7").expect("kept");
    assert_eq!((door.open(), door.is_open()), (Err(several.into()), false));
    door.choose("127.0.0.1\n").expect("kept");
    assert_eq!((door.open(), door.chosen().as_deref()), (Ok(()), Some("127.0.0.1")));
    assert!(door.is_open() && door.door_end().is_none());
    let code = remote_pairing::read(&door.pairing_code().expect("a window")).expect("a code");
    assert_eq!(
        (code.address.as_str(), &code.desk_fingerprint),
        ("127.0.0.1", &identity::fingerprint(room.who.certificate()))
    );
    assert!((1..=600).contains(&door.window_left()));
    let port = u16::try_from(code.port).expect("a port");
    assert!(answers(port));

    // Through the person's own door only while they say so, and at once.
    assert_eq!(door.set_through_door(true), Ok(()));
    let end = door.door_end().expect("an end");
    assert!(answers(end) && answers(port), "turned on, nobody at home is let go of");
    assert_eq!(door.set_through_door(false), Ok(()));
    assert!(door.is_open() && door.door_end().is_none());
    goes("the end shut", || !answers(end));
    assert_eq!(door.set_through_door(true), Ok(()));
    let end = door.door_end().expect("an end");
    door.close();
    assert!(!door.is_open() && door.door_end().is_none() && door.window_left() == 0);
    goes("nothing listens", || !answers(end) && !answers(port));
    // It opens again with its end, as the person left it; and a door that will not open leaves none open.
    assert_eq!(door.open(), Ok(()));
    let end = door.door_end().expect("an end");
    app.off.store(true, Ordering::SeqCst);
    assert_eq!((door.open(), door.is_open()), (Err(AI_OFF.into()), false));
    goes("nothing listens", || !answers(end));
    app.off.store(false, Ordering::SeqCst);
    // One that is of no home network is refused by the server itself.
    *held(&room.at) = vec![("Out there".into(), IpAddr::from([203, 0, 113, 7]))];
    assert!(door.open().expect_err("refused").starts_with("The door could not open: the remote listens on a private"));
    assert!(!door.is_open());
}

/// What cannot be written is said, and a door the person shut to the outside is not left open to it.
#[test]
fn a_switch_that_cannot_be_kept_says_so() {
    let Switch { files, door, .. } = a_switch();
    let full = || Err::<(), String>("The disk is full.".into());
    door.set_through_door(true).expect("kept");
    door.open().expect("open");
    assert!(door.door_end().is_some());
    // Phones that are there and are not read are not written over with fewer.
    let list = kotlinx::encode(&vec![phone()], &Config::DEFAULT).expect("written");
    files.write(remote_devices::PATH, Some(&list)).expect("written");
    *held(&files.2) = remote_devices::PATH;
    let print = phone().fingerprint;
    assert_eq!(door.revoke(&print), Err("What this app kept could not be read. Try again.".into()));
    *held(&files.2) = "";
    assert_eq!(door.devices(), [phone()]);
    files.1.store(true, Ordering::SeqCst);
    assert_eq!((door.choose("127.0.0.1"), door.revoke("ab")), (full(), full()));
    assert_eq!(door.set_through_door(true), full());
    assert!(door.is_open());
    assert_eq!(door.set_through_door(false), full());
    assert!(!door.is_open() && door.door_end().is_none());
}

#[test]
fn a_phone_is_let_go_of_whether_the_door_is_open_or_shut() {
    let Switch { app, door, room, .. } = a_switch();
    door.open().expect("open");
    let mine = Arc::new(Identity::make("made up too", now()).expect("made"));
    let print = identity::fingerprint(mine.certificate());
    let desk = identity::fingerprint(room.who.certificate());
    let tls = Arc::new(identity::phone_end(mine.clone(), &desk).expect("an end"));
    let paired = |code: &str| {
        let code = remote_pairing::read(code).expect("a code");
        phone_link::pair(&code, &tls, "A made-up phone", &print, &mine.public().expect("a key")).expect("paired");
        u16::try_from(code.port).expect("a port")
    };
    let port = paired(&door.pairing_code().expect("a window"));
    assert_eq!(door.devices().into_iter().map(|d| d.fingerprint).collect::<Vec<_>>(), std::slice::from_ref(&print));
    assert_eq!(*held(&room.paired), std::slice::from_ref(&print), "the person is told of it at once");
    // Its message is done by this desk, in the app's own words.
    let mut link = PhoneLink::open("127.0.0.1", port, &tls, Box::new(|_| {})).expect("a line");
    let stop = m(r#"{"type":"stop","conversation":"s1"}"#);
    let mut never = |_: &[u8]| Err("not asked".to_string());
    let reply = link.send(&stop, now(), &mut never).expect("answered");
    assert_eq!((reply.ok.as_deref(), reply.refused), (Some("Stopping."), None));
    assert_eq!(app.done(), [r#"("stop", "s1")"#]);
    let logged = held(&room.logged).join("\n");
    assert!(logged.contains("Remote: a phone was paired") && logged.contains("Remote: a paired phone: accepted"));
    door.revoke(&print).expect("let go");
    assert!(door.devices().is_empty() && link.send(&stop, now(), &mut never).is_err());
    assert!(held(&room.logged).join("\n").contains("a phone was unpaired; its connections were closed"));

    paired(&door.pairing_code().expect("a window"));
    door.close();
    assert_eq!(door.devices().len(), 1);
    door.revoke(&print).expect("let go");
    assert!(door.devices().is_empty() && app.done().is_empty());
}

/// B1190: what the phones are shown is written before a look where the desk is another than it was, and only then.
#[test]
fn the_door_tells_its_phones_what_is_new_and_nothing_else() {
    let Switch { app, files, door, .. } = a_switch();
    let told = || files.read(remote_mail::FEED);
    assert_eq!((door.tells(false), told()), (Ok(()), None), "no phone is paired");
    files.write(remote_devices::PATH, Some(&remote_devices::write(&[phone()]).expect("written"))).expect("kept");
    app.off.store(true, Ordering::SeqCst);
    assert_eq!((door.tells(false), told()), (Ok(()), None), "Ai is off");
    app.off.store(false, Ordering::SeqCst);
    door.tells(false).expect("told");
    let first = told().expect("written");
    door.tells(false).expect("told");
    door.take_letters().expect("taken");
    assert_eq!(told().as_ref(), Some(&first));
    *held(&app.deck) = Some(OpenDeck { id: "d1".into(), name: "Fern".into(), web: None });
    door.tells(false).expect("told");
    assert!(told().is_some_and(|text| text != first && text.contains("Fern")));
    // The way in from outside is said while there is one: not where the door is shut, nor where it lets nobody in from there.
    *held(&app.address) = "made-up.example".into();
    let outside = || {
        door.tells(false).expect("told");
        told().is_some_and(|text| text.contains("wss://made-up.example"))
    };
    door.open().expect("open");
    assert!(!outside());
    door.set_through_door(true).expect("on");
    assert!(outside());
    door.close();
    assert!(!outside());
    door.open().expect("open again, as it was left");
    assert!(outside());
    door.set_through_door(false).expect("off");
    assert!(!outside());
}
