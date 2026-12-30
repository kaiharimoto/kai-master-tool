//! Sleep over a deck's brain, pressed as a person presses it: what each way asks of it, that a Deep one's cost is said before it
//! begins, each change kept or undone by the person alone, and that a sleep ends as what it was begun from is closed.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use common::ai::window;
use common::window::Window;
use neue_core::ai::brain::brain_checks;
use neue_core::ai::brain::insight::hypotheses;
use neue_core::ai::brain::sleep::sleep::{COOL, KEPT, MERGE, REFUSED, SleepOp, SleepRecord, UNDONE};
use neue_pages::ai::crews::{self, Sleeps};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::tools::Until;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Each is a thing a test makes it do.
struct Kept {
    asked: Vec<String>,
    newest: Option<SleepRecord>,
    /// A Deep one whose batch has ended meanwhile.
    ended: Option<SleepRecord>,
    fails: Option<String>,
    alone: bool,
    stopped: bool,
    /// Whether a sleep goes on until it is stopped or let go.
    holds: bool,
    /// Whether a sleep's own thread has yet to begin.
    late: bool,
}

/// A Sleep that does what it is told.
#[derive(Clone, Default)]
struct Made(Arc<(Mutex<Kept>, Condvar)>);

impl Made {
    fn at<R>(&self, does: impl FnOnce(&mut Kept) -> R) -> R {
        let done = does(&mut self.0.0.lock().expect("held"));
        self.0.1.notify_all();
        done
    }

    /// `does`, told to stop by `until`, once its thread has begun.
    fn until<R>(&self, until: &Until, does: impl FnOnce() -> R) -> R {
        let (lock, moved) = &*self.0;
        drop(moved.wait_while(lock.lock().expect("held"), |kept| kept.late).expect("held"));
        let own = self.clone();
        let _held = until(Box::new(move || {
            own.at(|kept| {
                kept.asked.push("stop".into());
                kept.stopped = true;
            });
        }));
        does()
    }

    fn slept(&self, how: String) -> Result<SleepRecord, String> {
        let (lock, moved) = &*self.0;
        let mut kept = lock.lock().expect("held");
        kept.asked.push(how);
        while kept.holds && !kept.stopped {
            kept = moved.wait(kept).expect("held");
        }
        if let Some(why) = &kept.fails {
            return Err(why.clone());
        }
        let n = kept.newest.as_ref().map_or(0, |r| r.n) + 1;
        let mut record = SleepRecord::new(n, "d1", 1);
        let op = |n, kind: &str, id: &str, why: &str| {
            let mut op = SleepOp::new(n, kind, vec![id.to_string()]);
            op.why = why.to_string();
            op
        };
        record.ops =
            vec![op(1, MERGE, "p:l1", "said twice"), op(2, COOL, "p:l2", "others cover it"), op(3, COOL, "p:l3", "x")];
        (record.ops[2].status, record.ops[2].refused) = (REFUSED.to_string(), "It is pinned.".to_string());
        kept.newest = Some(record.clone());
        Ok(record)
    }
}

impl Sleeps for Made {
    fn connected(&self) -> bool {
        self.at(|kept| !kept.alone)
    }
    fn sleeps(&self, _: &str) -> Vec<SleepRecord> {
        self.at(|kept| kept.newest.clone().into_iter().collect())
    }
    fn resume(&self, _: &str, until: &Until) -> Result<Option<SleepRecord>, String> {
        if self.at(|kept| kept.ended.is_some() && kept.holds) {
            // What its batch left out is asked anew.
            self.until(until, || {
                let mut kept = self.0.0.lock().expect("held");
                kept.asked.push("the rest".into());
                drop(self.0.1.wait_while(kept, |kept| !kept.stopped).expect("held"));
            });
            return Err("Stopped.".into());
        }
        self.at(|kept| {
            if kept.ended.is_some() {
                kept.newest = kept.ended.take();
                return Ok(kept.newest.clone());
            }
            Ok(None)
        })
    }
    fn suggestion(&self, _: &str) -> Option<String> {
        Some("nine entries since the last".into())
    }
    fn light(&self, deck: &str) -> Result<SleepRecord, String> {
        self.slept(format!("light {deck}"))
    }
    fn with_ai(&self, deck: &str, minutes: i32, until: &Until) -> Result<SleepRecord, String> {
        self.until(until, || self.slept(format!("with ai {deck} {minutes}")))
    }
    fn estimate(&self, deck: &str) -> String {
        self.at(|kept| kept.asked.push(format!("estimate {deck}")));
        "About a coin at list prices.".into()
    }
    fn deep(&self, deck: &str, minutes: i32, until: &Until) -> Result<SleepRecord, String> {
        self.until(until, || self.slept(format!("deep {deck} {minutes}")))
    }
    fn decide(&self, deck: &str, n: i32, op: i32, keep: bool) -> Result<SleepRecord, String> {
        self.at(|kept| {
            kept.asked.push(format!("decide {deck} {n} {op} {keep}"));
            if let Some(why) = &kept.fails {
                return Err(why.clone());
            }
            let record = kept.newest.as_mut().expect("a sleep");
            record.ops.iter_mut().find(|o| o.n == op).expect("a change").status =
                if keep { KEPT } else { UNDONE }.to_string();
            Ok(record.clone())
        })
    }
}

fn until(w: &mut Window, words: &str) {
    for _ in 0..20_000 {
        w.settled();
        if w.mentions(words) {
            return;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    panic!("never {words:?}: {:?}", w.said());
}

/// The same for what is not in the words alone.
fn until_it(w: &mut Window, is: impl Fn(&Window) -> bool) {
    for _ in 0..20_000 {
        w.settled();
        if is(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    panic!("never: {:?}", w.said());
}

/// The brain open on what is known of a deck, with three entries.
fn open(at: (Form, (i32, i32), f32)) -> (Window, Made) {
    let (mut w, _) = window(at);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/playbooks").expect("made");
    let entry = |n: i32| format!(r#"{{"id":"l{n}","kind":"LINE","title":"Line {n}"}}"#);
    let book = format!(r#"{{"deckId":"d1","entries":[{},{},{}]}}"#, entry(1), entry(2), entry(3));
    root.write("ai/playbooks/d1.json", book.as_bytes()).expect("kept");
    let made = Made::default();
    crews::sleeps_by(&mut w.hands.app, Arc::new(made.clone()));
    hands::open_brain(&mut w.hands.app, "brain/d1");
    until(&mut w, "Line 1");
    until(&mut w, "Sleep suggested: nine entries since the last.");
    (w, made)
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

fn asked(made: &Made) -> Vec<String> {
    made.at(|kept| kept.asked.clone())
}

#[test]
fn a_sleep_is_begun_by_a_press_and_its_changes_are_kept_or_undone_one_at_a_time() {
    let (mut w, made) = open(DESK);
    assert!(asked(&made).is_empty(), "nothing sleeps by itself");
    assert!(w.mentions("nothing changes until you keep it") && w.mentions("10 min \u{b7} merges and distils"));
    assert!(!w.has("ai:sleep:review"));
    press(&mut w, "ai:sleep:light");
    until(&mut w, "Sleep 1: 2 changes to review, 1 refused by the checks.");
    // Its changes are read on a thread, and come a moment after the word of them.
    until(&mut w, "It is pinned.");
    assert_eq!(asked(&made), ["light d1"]);
    assert!(w.mentions("said twice") && w.says("refused") && w.says("It is pinned."), "{:?}", w.said());
    assert!(!w.says("Line 1"), "the review stands in its place");
    assert!(!w.has("ai:sleep:decide:3"), "what the checks refused is nobody's to keep");
    press(&mut w, "ai:sleep:decide:1");
    until(&mut w, "Kept.");
    // Its changes are read again after the word of it: until they are, the same press would keep it once more.
    until_it(&mut w, |w| w.says("kept"));
    assert!(w.says("Undo"));
    press(&mut w, "ai:sleep:decide:1");
    until(&mut w, "Undone.");
    assert_eq!(asked(&made)[1..], ["decide d1 1 1 true", "decide d1 1 1 false"]);
    // Why one could not be is said, and it stands.
    made.at(|kept| kept.fails = Some("The brain moved meanwhile.".into()));
    press(&mut w, "ai:sleep:decide:2");
    until(&mut w, "The brain moved meanwhile.");
    press(&mut w, "ai:sleep:review");
    assert!(w.says("Line 1") && w.says("Review sleep 1"));
}

/// On a phone lying down the brain had no height at all, and on a tablet with larger letters *Deep* ran off its row's end.
#[test]
fn what_sleep_offers_is_reached_on_a_phone_held_either_way_and_a_tablet() {
    let lying = (Form::Phone { tall: false }, (800, 360));
    let upright = (Form::Phone { tall: true }, (360, 740));
    let tablets = [(1280, 800), (800, 1280)].map(|size| (Form::Tablet, size));
    for ((form, size), letters) in [lying, upright].into_iter().chain(tablets).flat_map(|at| [(at, 1.0), (at, 1.3)]) {
        let (mut w, _) = open(DESK);
        for name in ["ai:sleep:light", "ai:sleep:with-ai", "ai:sleep:minutes", "ai:sleep:deep"] {
            w.hands.brings(form, size, letters, name);
        }
    }
}

#[test]
fn with_ai_it_sleeps_the_minutes_given_and_a_deep_one_says_its_cost_first() {
    let (mut w, made) = open(DESK);
    press(&mut w, "ai:sleep:minutes");
    (0..2).for_each(|_| w.key("backspace"));
    w.typed("2x5");
    w.settled();
    press(&mut w, "ai:sleep:with-ai");
    until(&mut w, "Sleep 1: ");
    press(&mut w, "ai:sleep:deep");
    until(&mut w, "About a coin at list prices.");
    assert_eq!(asked(&made), ["with ai d1 25", "estimate d1"], "nothing began");
    assert!(w.says("Start Deep sleep"));
    press(&mut w, "ai:sleep:deep");
    until(&mut w, "Sleep 2: ");
    assert_eq!(asked(&made).last().map(String::as_str), Some("deep d1 25"));
    assert!(w.says("Deep") && !w.mentions("About a coin"));
}

#[test]
fn without_a_connection_it_tidies_by_code_alone() {
    let (mut w, made) = open(DESK);
    made.at(|kept| kept.alone = true);
    w.hands.lay_out();
    w.settled();
    for off in ["ai:sleep:with-ai", "ai:sleep:deep"] {
        assert_eq!(w.why_not(off).as_deref(), Some("No connection for Sleep"));
    }
    assert!(w.why_not("ai:sleep:light").is_none());
}

#[test]
fn a_sleep_under_way_waits_for_no_other_and_ends_as_the_brain_is_closed() {
    let (mut w, made) = open(DESK);
    made.at(|kept| kept.holds = true);
    press(&mut w, "ai:sleep:with-ai");
    assert!(w.says("Sleeping\u{2026}"));
    until_it(&mut w, |_| !asked(&made).is_empty());
    for off in ["ai:sleep:light", "ai:sleep:with-ai", "ai:sleep:deep"] {
        assert_eq!(w.why_not(off).as_deref(), Some("Sleeping"));
    }
    press(&mut w, "ai:memory:close");
    assert_eq!(asked(&made), ["with ai d1 10", "stop"]);
    // Closed before the sleep's own thread had begun, it is stopped as it begins (B1218).
    let (mut w, made) = open(DESK);
    made.at(|kept| (kept.holds, kept.late) = (true, true));
    press(&mut w, "ai:sleep:with-ai");
    press(&mut w, "ai:memory:close");
    assert!(asked(&made).is_empty());
    made.at(|kept| kept.late = false);
    until_it(&mut w, |_| asked(&made).len() == 2);
    assert_eq!(asked(&made), ["stop", "with ai d1 10"]);
    // One that is not under way has nothing to stop.
    let (mut w, made) = open(DESK);
    press(&mut w, "ai:memory:close");
    assert!(asked(&made).is_empty());
}

#[test]
fn a_deep_sleep_whose_batch_has_ended_is_finished_as_the_brain_opens() {
    let (mut w, made) = open(DESK);
    press(&mut w, "ai:memory:close");
    made.at(|kept| {
        (kept.newest, kept.ended) = (Some(SleepRecord::new(4, "d1", 1)), Some(SleepRecord::new(5, "d1", 2)));
    });
    hands::open_brain(&mut w.hands.app, "brain/d1");
    until(&mut w, "Review sleep 5");
    // What its batch left out is asked anew, for as long as the brain it is looked at from is open.
    press(&mut w, "ai:memory:close");
    made.at(|kept| (kept.ended, kept.holds) = (Some(SleepRecord::new(6, "d1", 3)), true));
    hands::open_brain(&mut w.hands.app, "brain/d1");
    until_it(&mut w, |_| asked(&made) == ["the rest"]);
    press(&mut w, "ai:memory:close");
    until_it(&mut w, |_| asked(&made) == ["the rest", "stop"]);
}

#[test]
fn on_a_phone_every_way_is_in_reach_and_the_list_goes_on_under_them() {
    let (mut w, _) = open(PHONE);
    for name in ["light", "with-ai", "minutes", "deep"] {
        let at = w.hands.page.press_at(&format!("ai:sleep:{name}")).expect("there");
        assert!(at[0] >= 0.0 && at[2] <= 1_080.0 && at[2] - at[0] > 40.0, "{name}: {at:?}");
    }
    w.tap("ai:sleep:light");
    until(&mut w, "Sleep 1: ");
}

/// A hypothesis the person's later games supported is made an entry by their click, once, and only while the brain's insights
/// are on (B357).
#[test]
fn what_later_games_bore_out_is_added_to_the_playbook_by_a_press() {
    for on in [false, true] {
        let (mut w, _) = window(DESK);
        w.hands.app.update_settings(|s| s.ai.brain_insights = on);
        let root = w.hands.app.folder.clone().expect("a folder");
        let card = w.hands.app.builder.deck.main[0];
        let name = w.hands.app.builder.cards.by_id(card).expect("a card").name.clone();
        root.create_dir("ai/playbooks").expect("made");
        root.write(
            "ai/playbooks/d1.json",
            br#"{"deckId":"d1","entries":[{"id":"l1","kind":"LINE","title":"Line 1"}]}"#,
        )
        .expect("kept");
        let of = |id: &str, status: &str| {
            format!(
                r#"{{"id":"{id}","candidate":"c","statement":"It costs games.","shows":"x","card":{},"registeredAt":1,"alpha":0.025,"status":"{status}","withLost":18,"withGames":20,"withoutLost":4,"withoutGames":20,"p":0.0001,"decidedAt":2}}"#,
                card.0
            )
        };
        let path = format!("ai/{}", hypotheses::path("d1"));
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(&path, format!("[{},{}]", of("h1", "supported"), of("h2", "refuted")).as_bytes()).expect("kept");
        crews::sleeps_by(&mut w.hands.app, Arc::new(Made::default()));
        hands::open_brain(&mut w.hands.app, "brain/d1");
        until(&mut w, "Line 1");
        assert_eq!(w.mentions("Supported by your games: It costs games."), on);
        assert!(!w.has("ai:insight:add:h2"));
        if !on {
            continue;
        }
        // The brain's checks that say nothing this version knows are not taken for none: neither they nor the playbook is written.
        let (checks, torn) = (format!("ai/{}", brain_checks::path("d1")), br#"[{"item":"older"#);
        root.write(&checks, torn).expect("torn");
        let book = root.read("ai/playbooks/d1.json").expect("kept");
        press(&mut w, "ai:insight:add:h1");
        until(&mut w, "this version of Neue cannot read what it says, so nothing was written");
        assert_eq!(root.read(&checks).expect("there"), torn);
        assert_eq!(root.read("ai/playbooks/d1.json").expect("there"), book);
        root.remove_file(&checks).expect("gone");
        press(&mut w, "ai:insight:add:h1");
        until(&mut w, "measured by your games since h1 was registered.");
        until(&mut w, &format!("Games with {name} in the opening hand went worse"));
        assert!(w.mentions("In the playbook as ") && !w.has("ai:insight:add:h1"), "{:?}", w.said());
        let kept = |path: &str| String::from_utf8(root.read(path).expect("kept")).expect("text");
        assert!(kept("ai/playbooks/d1.json").contains("hypothesis h1"));
        assert!(kept(&format!("ai/{}", brain_checks::path("d1"))).contains(r#""kind":"insight""#));
        let after = hypotheses::read(Some(&kept(&path)));
        assert!(!after[0].promoted.is_empty() && after[1].promoted.is_empty(), "{after:?}");
    }
}
