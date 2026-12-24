//! A phone's view of the desk: each press is the message core signs, its print worked out from what is on screen, and one too
//! long to show whole is never signed. With no line to the desk nothing is sent, and it says so.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::ai::{called, open};
use common::window::Window;
use neue_core::ai::feedback;
use neue_core::ai::remote::remote_feed::{self, RemoteFeed};
use neue_core::ai::remote::remote_mail::Reply;
use neue_core::ai::remote::remote_messages::{self as messages, RemoteMessage};
use neue_core::ai::swarm::swarm_feed::{self, SwarmFeed};
use neue_pages::ai::remote::{Line, Remote, panel};
use neue_pages::builder::Form;
use serde_json::{Value, json};

const TALL: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 6000), 2.625);

/// A line that keeps what it is given.
#[derive(Clone, Default)]
struct Kept(Rc<RefCell<Vec<(RemoteMessage, String)>>>);

impl Line for Kept {
    fn send(&mut self, message: RemoteMessage, asked: &str) {
        self.0.borrow_mut().push((message, asked.to_string()));
    }
}

impl Kept {
    /// The one message sent since this was last asked, and what the phone's unlock shows of it.
    fn one(&self) -> (RemoteMessage, String) {
        let mut all = std::mem::take(&mut *self.0.borrow_mut());
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }

    fn none(&self) {
        assert_eq!(*self.0.borrow(), []);
    }
}

const START: &str = "ai:remote:start";

/// The feed of the made-up desk the studio's pictures are of, changed.
fn made_up(name: &str, change: impl FnOnce(&mut Value)) -> RemoteFeed {
    let text =
        std::fs::read_to_string(common::folder().join("../ai").join(format!("{name}.talk.json"))).expect("the talk");
    let mut talk: Value = serde_json::from_str(&text).expect("json");
    change(&mut talk["desk"]["feed"]);
    remote_feed::decode(&talk["desk"]["feed"].to_string()).expect("a feed")
}

fn shown(feed: RemoteFeed) -> (Window, Kept) {
    let (mut w, _) = open(TALL);
    let line = Kept::default();
    let own: Box<dyn Line> = Box::new(line.clone());
    w.hands.app.with(|remote: &mut Remote, _| {
        (remote.feed, remote.connected, remote.line) = (Some(feed), true, Some(own));
    });
    panel::open(&mut w.hands.app);
    w.hands.lay_out();
    (w, line)
}

/// The row of the menu open whose name ends with `row`.
fn pick(w: &mut Window, row: &str) {
    let name = called(w, "menu:").into_iter().find(|name| name.ends_with(row)).expect("its row");
    w.click(&name);
}

fn desk() -> (Window, Kept, RemoteFeed) {
    let feed = made_up("desk", |_| ());
    let (w, line) = shown(feed.clone());
    (w, line, feed)
}

fn change(w: &mut Window, change: impl FnOnce(&mut Remote)) {
    w.hands.app.with(|remote: &mut Remote, _| change(remote));
    w.hands.lay_out();
}

#[test]
fn a_question_is_answered_with_what_was_shown_of_it() {
    let (mut w, line, feed) = desk();
    assert!(w.says("Waiting for you") && w.says("A list from a shop's locals."));
    w.click("ai:remote:yes:0");
    let (RemoteMessage::Answer(yes), asked) = line.one() else { panic!("an answer") };
    assert_eq!((yes.conversation.as_str(), yes.question.as_str(), yes.reply.as_str()), ("c-1", "q-1", "yes"));
    assert_eq!(
        (yes.print, asked.as_str()),
        (messages::print_question(&feed.questions[0]), "May it read a page outside?")
    );
    for (press, reply) in [("ai:remote:no:0", "no"), ("ai:remote:assume:0", "assume")] {
        w.click(press);
        let (RemoteMessage::Answer(said), asked) = line.one() else { panic!("an answer") };
        assert_eq!((said.reply.as_str(), said.print.as_str(), asked.as_str()), (reply, "", ""), "only a yes is signed");
    }
    // One too long to show whole has nothing to press.
    assert!(w.says("A long question") && w.says("Too long for the phone: open it on the desk."));
    assert!(!w.has("ai:remote:yes:1") && !w.has("ai:remote:no:1"));
}

#[test]
fn a_change_is_kept_undone_or_marked_as_it_was_shown() {
    let (mut w, line, feed) = desk();
    assert!(w.says("The playbook \u{2014} a line added") && w.says("a worker \u{b7} it read outside the app"));
    let print = messages::print_change(&feed.reviews[0]);
    for (press, keep) in [("ai:remote:keep:0", true), ("ai:remote:undo:0", false)] {
        w.click(press);
        let (RemoteMessage::Review(said), asked) = line.one() else { panic!("a review") };
        assert_eq!((said.keep, &said.print, said.change.as_str()), (keep, &print, "1"));
        assert_eq!(asked, "The playbook, a line added");
    }
    for (press, kind) in [("ai:remote:good:0", feedback::GOOD), ("ai:remote:bad:0", feedback::NOT_GOOD)] {
        w.click(press);
        let (RemoteMessage::Feedback(said), _) = line.one() else { panic!("a tap") };
        assert_eq!((said.kind.as_str(), &said.print), (kind, &print));
    }
}

#[test]
fn only_what_goes_on_can_be_stopped() {
    let (mut w, line, _) = desk();
    assert!(w.says("scout \u{b7} working \u{b7} reading the second list") && w.says("Yesterday's \u{b7} over"));
    assert!(w.has("ai:remote:stop:0:0") && !w.has("ai:remote:stop:0:1"), "a task that is done is over");
    assert!(!w.has("ai:remote:stop:1") && !w.has("ai:remote:stop:1:0"), "and so is all of a crew that is");
    w.click("ai:remote:stop:0:0");
    let (RemoteMessage::Stop(said), _) = line.one() else { panic!("a stop") };
    assert_eq!((said.conversation.as_str(), said.task.as_str()), ("c-1", "t-1"));
    w.click("ai:remote:stop:0");
    let (RemoteMessage::Stop(said), _) = line.one() else { panic!("a stop") };
    assert_eq!((said.conversation.as_str(), said.task.as_str()), ("c-1", ""));
}

#[test]
fn a_crew_is_started_under_a_profile_the_desk_keeps() {
    let (mut w, line, _) = desk();
    assert!(w.says("On Paper lanterns, the deck open on your desk."));
    assert_eq!(w.why_not(START).as_deref(), Some("Say what to do."));
    w.click("ai:remote:brief");
    w.typed(" Read the lists. ");
    w.hands.lay_out();
    assert_eq!(w.why_not(START), None);
    w.click("ai:remote:minutes");
    w.typed("99x9");
    w.hands.lay_out();
    assert_eq!(w.why_not(START).as_deref(), Some("Between 1 and 1440 minutes."), "4599, four figures");
    // Another profile has minutes of its own.
    w.click("ai:remote:profile");
    pick(&mut w, ":Overnight");
    assert!(w.says("480") && w.why_not(START).is_none());
    w.click("ai:remote:inside");
    w.click(START);
    let (RemoteMessage::Start(said), _) = line.one() else { panic!("a start") };
    assert_eq!((said.profile.as_str(), said.brief.as_str(), said.minutes), ("Overnight", "Read the lists.", 480));
    assert_eq!((said.deck.as_str(), said.deck_name.as_str(), said.inside_only), ("made-up", "Paper lanterns", true));
    assert_eq!(w.why_not(START).as_deref(), Some("Say what to do."), "what was asked is not asked twice");
}

#[test]
fn a_schedule_is_turned_by_the_whole_of_its_card() {
    let (mut w, line, feed) = desk();
    assert!(w.says("every day \u{b7} not confirmed on the desk"));
    assert!(w.says("Update Neue on your computer to act on this schedule from here.") && !w.has("ai:remote:turn:1"));
    let whole = feed.schedules[0].schedule.as_ref().expect("whole");
    let (print, card) = (neue_core::ai::crew::schedules::print(whole), neue_core::ai::crew::schedules::card(whole));
    for (press, op, shows) in [("ai:remote:turn:0", "pause", ""), ("ai:remote:confirm:0", "confirm", card.as_str())] {
        w.click(press);
        let (RemoteMessage::Schedule(said), asked) = line.one() else { panic!("a schedule") };
        assert_eq!((said.id.as_str(), said.op.as_str(), &said.print, asked.as_str()), ("m-1", op, &print, shows));
    }
    let paused = made_up("desk", |feed| feed["schedules"][0]["paused"] = json!(true));
    change(&mut w, |remote| remote.feed = Some(paused));
    w.click("ai:remote:turn:0");
    let (RemoteMessage::Schedule(said), _) = line.one() else { panic!("a schedule") };
    assert_eq!(said.op, "resume");
}

#[test]
fn while_one_is_on_its_way_nothing_else_is_pressed() {
    let (mut w, line, _) = desk();
    change(&mut w, |remote| remote.busy = true);
    for press in ["ai:remote:yes:0", "ai:remote:keep:0", "ai:remote:stop:0", "ai:remote:turn:0"] {
        w.click(press);
    }
    line.none();
    change(&mut w, |remote| (remote.busy, remote.line) = (false, None));
    w.click("ai:remote:yes:0");
    assert!(w.mentions("Reaching your desk from a phone"), "with no line it says so");
}

#[test]
fn with_no_line_the_desk_is_as_sync_last_brought_it() {
    let (mut w, _, feed) = desk();
    let reply = |seq: i64| Reply { seq, at: 0, done: true, said: format!("Taken {seq}") };
    change(&mut w, |remote| {
        (remote.feed, remote.connected, remote.synced) = (None, false, Some(feed));
        remote.replies = (1..=5).map(reply).collect();
    });
    assert!(w.mentions("Not reachable now: through sync instead.") && w.has("ai:remote:again"));
    assert!(!w.says("Letter 2: Taken 2") && w.says("Letter 3: Taken 3") && w.says("Letter 5: Taken 5"));
    assert!(w.has("ai:remote:yes:0"));
    change(&mut w, |remote| (remote.synced, remote.problem) = (None, Some("Not signed by your desk.".into())));
    assert!(w.says("Not signed by your desk.") && !w.has("ai:remote:yes:0"), "nothing the desk did not seal is shown");
    change(&mut w, |remote| (remote.connected, remote.problem) = (true, None));
    assert!(w.says("Waiting for the desk") && !w.has("ai:remote:again"));
}

fn swarm() -> (Window, Kept, SwarmFeed) {
    let feed = made_up("desk-swarm", |_| ());
    let (w, line) = shown(feed.clone());
    (w, line, feed.swarm.expect("a swarm"))
}

#[test]
fn a_campaign_is_paused_and_stopped_by_what_was_shown_of_it() {
    let (mut w, line, feed) = swarm();
    assert!(w.says("2 running \u{b7} 3 queued \u{b7} 4 drafts waiting for the advisor \u{b7} 1 held for you"));
    assert!(w.says("7 kept \u{b7} 2 undone") && !w.has("ai:remote:op:start"));
    for op in ["pause", "stop"] {
        w.click(&format!("ai:remote:op:{op}"));
        let (RemoteMessage::SwarmStart(said), asked) = line.one() else { panic!("a campaign's") };
        assert_eq!((said.op.as_str(), said.campaign.as_str(), asked.as_str()), (op, "c1", "Paper lanterns"));
        assert_eq!(said.print, swarm_feed::print_campaign(&feed.campaigns[0]));
    }
    w.click("ai:remote:order:0");
    let (RemoteMessage::SwarmRoute(said), _) = line.one() else { panic!("an order") };
    assert_eq!(said.order, "Paper first");
    // The other campaign, which waits.
    w.click("ai:remote:campaign");
    pick(&mut w, ":c2");
    w.click("ai:remote:op:start");
    let (RemoteMessage::SwarmStart(said), _) = line.one() else { panic!("a campaign's") };
    assert_eq!((said.op.as_str(), said.campaign.as_str()), ("start", "c2"));
}

#[test]
fn a_mark_goes_on_one_of_the_campaign_s_parts() {
    let (mut w, line, _) = swarm();
    w.click("ai:remote:tab:1");
    assert!(w.says("Draft \u{b7} not kept \u{2014} Against tin, going second (waiting)"));
    assert_eq!(w.why_not("ai:remote:mark:3").as_deref(), Some("Choose what it is on first"));
    w.click("ai:remote:target:1");
    w.click("ai:remote:words");
    w.typed(" Tin sides ropes ");
    w.click("ai:remote:mark:3");
    let (RemoteMessage::SwarmSteer(said), asked) = line.one() else { panic!("a mark") };
    assert_eq!((said.mark.as_str(), said.target.as_str(), said.words.as_str()), ("WRONG", "side", "Tin sides ropes"));
    assert_eq!((said.deck.as_str(), asked.as_str()), ("made-up", "side"));
    w.click("ai:remote:mark:0");
    let (RemoteMessage::SwarmSteer(said), _) = line.one() else { panic!("a mark") };
    assert_eq!((said.mark.as_str(), said.words.as_str()), ("PRIORITY", ""), "the words went with the first");
}

#[test]
fn a_decision_is_turned_by_its_own_words_and_the_spot_check_comes_first() {
    let (mut w, line, feed) = swarm();
    w.click("ai:remote:tab:2");
    let said = w.said();
    let place = |words: &str| said.iter().position(|s| s == words).unwrap_or_else(|| panic!("no {words}: {said:?}"));
    assert!(place("Today's spot check") < place("2. Always open on the bell"));
    assert!(place("2. Always open on the bell") < place("Everything else"));
    assert!(place("Everything else") < place("3. The kettle after the lantern"));
    assert!(place("3. The kettle after the lantern") < place("1. One lantern opens the whole board"));
    w.click("ai:remote:why:1");
    w.typed(" It stops at one. ");
    w.click("ai:remote:reverse:1");
    let (RemoteMessage::SwarmReverse(one), asked) = line.one() else { panic!("a reversal") };
    assert_eq!((one.n, one.to.as_str(), one.why.as_str(), one.sampled), (1, "undo", "It stops at one.", false));
    assert_eq!(
        (one.print, asked.as_str()),
        (swarm_feed::print_row(&feed.journal[0]), "One lantern opens the whole board")
    );
    w.click("ai:remote:reverse:2");
    let (RemoteMessage::SwarmReverse(two), _) = line.one() else { panic!("a reversal") };
    assert_eq!((two.to.as_str(), two.why.as_str(), two.sampled), ("keep", "", true), "one of the day's is said to be");
    w.click("ai:remote:agree:1");
    let (RemoteMessage::SwarmReverse(agreed), _) = line.one() else { panic!("a reversal") };
    assert_eq!((agreed.to.as_str(), agreed.why.as_str()), ("agree", ""), "agreeing says nothing else");
    w.click("ai:remote:let:0");
    let (RemoteMessage::SwarmClass(class), _) = line.one() else { panic!("a class") };
    assert_eq!((class.cls.as_str(), class.op.as_str()), ("line", "resume"));
    assert_eq!(class.print, swarm_feed::print_class(&feed.classes[0]));
    for (filter, shows) in [(1, 2), (2, 3), (3, 2)] {
        w.click(&format!("ai:remote:filter:{filter}"));
        let on: Vec<i32> = (1..=3).filter(|n| w.has(&format!("ai:remote:agree:{n}"))).collect();
        assert_eq!(on, [shows], "filter {filter}");
        assert!(!w.says("Today's spot check"));
    }
}

#[test]
fn what_is_held_is_answered_together() {
    let (mut w, line, feed) = swarm();
    w.click("ai:remote:tab:3");
    assert!(w.says("3. The kettle after the lantern") && w.says("Keep these 1"));
    w.click("ai:remote:batch:keep");
    let (RemoteMessage::SwarmReverseBatch(said), asked) = line.one() else { panic!("a batch") };
    assert_eq!((said.ns, said.to.as_str(), said.sampled), (vec![3], "keep", Vec::new()));
    assert_eq!(
        (said.print, asked.as_str()),
        (swarm_feed::batch_print(&feed.journal[2..]), "3. The kettle after the lantern")
    );
    // No more than one signature covers.
    let many = made_up("desk-swarm", |feed| {
        let one = feed["swarm"]["journal"][2].clone();
        let all = (1..=25).rev().map(|n| {
            let mut row = one.clone();
            row["n"] = json!(n);
            row
        });
        feed["swarm"]["journal"] = all.collect();
    });
    change(&mut w, |remote| remote.feed = Some(many));
    w.click("ai:remote:batch:undo");
    let (RemoteMessage::SwarmReverseBatch(said), asked) = line.one() else { panic!("a batch") };
    assert_eq!((said.ns, said.sampled, asked.lines().count()), ((1..=20).collect(), vec![2], 20));
}
