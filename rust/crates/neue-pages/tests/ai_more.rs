//! What is behind More, the context, the quick settings and the words of Ai's panel, in every state each has: what they say,
//! what they offer, and why what cannot be pressed cannot.

mod common;

use common::ai::{DESK, ai, called, draft, found, keep, kept, long, open, results, send, show, window};
use common::window::Window;
use neue_core::ai::chat::{
    AiSession, ChatTurn, MODE_MATCH, MODE_PRINCIPLES, MODE_PROFILE, MODE_REFACTOR, MODE_RUBRIC, MODE_STUDY, MODE_TUNE,
    MODE_WRITE, Usage,
};
use neue_core::ai::trace::run_trace::{self, RunTrace, ToolCall};
use neue_kit::press::Press;
use neue_pages::ai::run::{Problem, Told, Work};
use neue_pages::ai::{AiState, Standing, hands};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::reader::page::CLOSE;
use neue_pages::shell::PageId;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1600), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

/// What is called `name`, as it can be pressed.
fn press(w: &Window, name: &str) -> Press {
    let all = w.hands.page.presses();
    all.into_iter().find(|(press, _)| press.name == name).unwrap_or_else(|| panic!("no {name}")).0.clone()
}

fn tip(w: &Window, name: &str) -> String {
    press(w, name).tip.unwrap_or_default()
}

/// The rows behind More, by what each is called.
fn rows(w: &Window) -> Vec<String> {
    let all = w.hands.page.presses().into_iter().map(|(press, _)| press);
    all.filter(|p| p.name.starts_with("ai:directory:row:")).filter_map(|p| p.caption.clone()).collect()
}

/// Waited until the conversations have been looked through as they are asked for now.
fn looked(w: &mut Window, until: impl Fn(&Window) -> bool) {
    for _ in 0..400 {
        w.settled();
        if until(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never: {:?}", rows(w));
}

/// The row called `name` pressed, and its conversation waited for.
fn read(w: &mut Window, name: &str) {
    w.click(name);
    here(w);
}

/// The conversation being read, waited for as its file is.
fn here(w: &mut Window) {
    looked(w, |w| w.has("ai:directory:back") && !w.says("Opening conversation\u{2026}"));
}

/// The panel's settings changed and the window drawn again.
fn set(w: &mut Window, change: impl FnOnce(&mut neue_core::stored::generated::AiPrefs)) {
    w.hands.app.update_settings(|s| change(&mut s.ai));
    w.settled();
}

fn moded(mode: &str) -> AiSession {
    let mut s = long(1);
    s.mode = mode.into();
    s
}

#[test]
fn more_offers_what_this_device_and_this_conversation_have() {
    let (mut w, _) = open(TALL);
    w.click("ai:more");
    looked(&mut w, |w| !w.mentions("Looking for"));
    let all = [
        "New conversation",
        "Start a Swarm",
        "Record a seminar",
        "Teach this deck",
        "About you",
        "Read the deck guide",
        "Read past seminars",
        "Read Ai\u{2019}s memory",
        "Model settings",
        "Set up a connection",
        "Close",
    ];
    assert_eq!(rows(&w), all);
    for (words, detail) in [
        ("Chat", "Start a fresh chat with your current memory"),
        ("Run", "Agents working at once, within a budget you set"),
        ("Teach", "Talk through the deck and play it"),
        ("Read", "What Ai knows and how it thinks"),
        ("Connect", "Connect Ai to a model"),
        ("Panel", "Close the Ai panel"),
    ] {
        assert!(w.says(words) && w.says(detail), "{words}: {detail}");
    }
    // With a conversation there is its context to see; while a lesson runs, nothing else to teach.
    show(&mut w, moded(MODE_TUNE));
    let now = rows(&w);
    assert!(now.iter().any(|row| row == "Context") && w.says("See what fills the model\u{2019}s window"));
    assert!(!now.iter().any(|row| row == "Teach this deck" || row == "About you"), "{now:?}");
    show(&mut w, long(1));
    w.hands.app.android = true;
    w.settled();
    let now = rows(&w);
    assert!(!now.iter().any(|row| row.contains("Swarm") || row.contains("seminar")), "the desk's alone: {now:?}");
}

#[test]
fn a_conversation_is_not_left_for_another_while_it_is_answered() {
    let (mut w, made) = open(TALL);
    kept(&w, "a", "Lanterns", "How many?");
    send(&mut w, "Go");
    w.click("ai:more");
    found(&mut w, "Lanterns");
    assert!(w.says("Available when the current answer is finished"));
    let fresh = called(&w, "ai:directory:row:")[0].clone();
    assert!(w.why_not(&fresh).is_some());
    let on = ai(&w).session().map(|s| s.id.clone());
    w.typed("new conversation");
    w.key("enter");
    assert_eq!(ai(&w).session().map(|s| s.id.clone()), on, "what is off is not chosen by Enter either");
    w.click("ai:directory:find");
    (0..16).for_each(|_| w.key("backspace"));
    w.typed("lanterns");
    looked(&mut w, |w| rows(w) == ["Lanterns"]);
    w.key("enter");
    here(&mut w);
    assert_eq!(w.why_not("ai:directory:open").as_deref(), Some("Answering"));
    assert_eq!(w.why_not("ai:directory:delete"), None, "it is not the one being answered");
    w.click("ai:directory:back");
    assert!(w.has("ai:directory:find"), "back to the results first");
    let mut s = made.0.borrow().begun[0].session.clone();
    s.title = "Going".into();
    keep(&w, &s);
    w.click("ai:directory:find");
    (0..8).for_each(|_| w.key("backspace"));
    let going = |w: &Window| rows(w).iter().position(|row| row == "Go");
    looked(&mut w, |w| going(w).is_some());
    let at = going(&w).expect("it");
    read(&mut w, &format!("ai:directory:row:{at}"));
    assert_eq!(w.why_not("ai:directory:delete").as_deref(), Some("Answering"));
}

#[test]
fn the_arrows_go_down_the_rows_and_back_and_no_further() {
    let (mut w, _) = open(TALL);
    kept(&w, "a", "Lanterns", "How many?");
    kept(&w, "b", "Kettles", "And of these?");
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 2);
    let order = rows(&w);
    w.click("ai:directory:find");
    let opened = |w: &mut Window| {
        w.key("enter");
        here(w);
        let title = ["Lanterns", "Kettles"].into_iter().find(|title| w.says(title)).expect("one").to_string();
        w.click("ai:directory:back");
        w.click("ai:directory:find");
        title
    };
    w.key("down");
    w.key("down");
    assert_eq!(opened(&mut w), order[1]);
    w.key("down");
    w.key("down");
    assert_eq!(opened(&mut w), order[1], "the last is the last");
    w.key("up");
    assert_eq!(opened(&mut w), order[0]);
    w.key("up");
    assert_eq!(opened(&mut w), order[0], "and the first the first");
    // What is typed next begins from the top again.
    w.key("down");
    w.typed("e");
    looked(&mut w, |w| rows(w).len() == 2);
    assert_eq!(opened(&mut w), order[0]);
}

#[test]
fn words_nobody_said_find_nothing_and_are_cleared() {
    let (mut w, _) = open(TALL);
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| w.says("No conversations yet."));
    assert!(!w.has("ai:directory:clear"));
    w.click("ai:directory:find");
    w.typed("zebra");
    looked(&mut w, |w| w.says("No results."));
    w.click("ai:directory:clear");
    looked(&mut w, |w| w.says("No conversations yet."));
    w.click("ai:directory:scope:1");
    assert!(rows(&w).contains(&"Close".to_string()) && !w.says("No results."));
    w.click("ai:directory:find");
    w.typed("DISMISS panel");
    assert_eq!(rows(&w), ["Close"], "a tool is found by any of its words, whatever their case");
    w.key("enter");
    assert!(!hands::open(&w.hands.app));
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    assert!(w.has("ai:box"), "and it opens on the conversation again");
}

#[test]
fn a_conversation_says_what_it_was_and_where_it_was_kept() {
    let (mut w, _) = open(TALL);
    let mut other = long(1);
    (other.id, other.title, other.connection) = ("zz".into(), " ".into(), Some("two".into()));
    other.updated_at = 1_797_975_000_000;
    let picture =
        neue_core::ai::chat::Image { file: "p.png".into(), mime: "image/png".into(), width: 1, height: 1, data: None };
    other.turns.push(ChatTurn::user("", None, 0, vec![picture]));
    keep(&w, &other);
    let mut game = moded(MODE_MATCH);
    (game.id, game.title, game.updated_at) = ("y".into(), "A game".into(), 1);
    keep(&w, &game);
    let mut lesson = moded(MODE_TUNE);
    (lesson.id, lesson.title) = ("z".into(), "A lesson".into());
    keep(&w, &lesson);
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 3);
    assert!(w.says("Back to chat"));
    assert_eq!(rows(&w), ["Untitled", "A game", "A lesson"], "the latest first");
    let day = |w: &Window, more: &str| w.said().iter().any(|said| said.ends_with(more));
    assert!(w.says("2026-12-23 \u{b7} 2 messages") || w.says("2026-12-22 \u{b7} 2 messages"), "{:?}", w.said());
    assert!(day(&w, " \u{b7} Ai vs Ai \u{b7} 1 messages") && day(&w, " \u{b7} Fine Tuning \u{b7} 1 messages"));
    read(&mut w, "ai:directory:row:0");
    assert!(w.says("Delete") && w.says("Open conversation"));
    assert!(w.says("Saved on another connection. Sending here starts a new conversation."));
    assert!(w.says("Untitled") && w.says("Back to results") && w.says("You"));
    assert_eq!(
        w.said().iter().filter(|said| *said == "Picture").count(),
        2,
        "the turn's, and the box's own way to add one"
    );
    w.click("ai:directory:back");
    read(&mut w, "ai:directory:row:1");
    assert!(w.says("Ai vs Ai. Sending a message starts a new conversation."));
    // One gone since the rows were read says so, and cannot be opened.
    w.click("ai:directory:back");
    w.hands.app.folder.as_ref().expect("a folder").remove_file("ai/sessions/z.json").expect("gone");
    read(&mut w, "ai:directory:row:2");
    assert!(w.says("This conversation is no longer available.") && !w.has("ai:directory:open"));
}

#[test]
fn a_match_and_another_connection_s_conversation_are_read_and_never_carried_on() {
    let (mut w, made) = open(DESK);
    let mut other = long(1);
    other.connection = Some("two".into());
    for s in [moded(MODE_MATCH), other] {
        show(&mut w, s);
        send(&mut w, "And now?");
        let begun = made.0.borrow().begun.last().expect("begun").session.clone();
        assert_ne!(begun.id, "long");
        assert_eq!((begun.turns.len(), begun.connection.as_deref()), (1, Some("one")));
        w.click("ai:stop");
    }
    show(&mut w, long(1));
    send(&mut w, "And now?");
    let begun = made.0.borrow().begun.last().expect("begun").session.clone();
    assert_eq!((begun.id.as_str(), begun.turns.len()), ("long", 3));
    assert!(begun.updated_at > 0, "it is the latest now");
}

#[test]
fn an_idea_pressed_is_in_the_box_to_be_sent_or_changed() {
    let (mut w, made) = open(DESK);
    let idea = called(&w, "ai:idea:")[0].clone();
    w.click(&idea);
    assert!(!draft(&w).is_empty() && made.0.borrow().begun.is_empty());
    let words = draft(&w);
    w.typed(" please");
    assert_eq!(draft(&w), format!("{words} please"), "with the keys in the box");
    w.key("enter");
    assert_eq!(made.0.borrow().begun.len(), 1);
}

#[test]
fn with_no_connection_it_says_so_and_teaches_nothing() {
    let (mut w, _) = open(DESK);
    set(&mut w, |s| s.panel_open = true);
    assert!(w.has("ai:teach") && !w.says("Not connected"));
    set(&mut w, |s| s.connections[0].provider = "nobody's".into());
    assert!(w.says("Not connected") && !w.has("ai:model"));
}

#[test]
fn the_head_says_what_the_conversation_is_and_which_model_answers() {
    let (mut w, _) = open(TALL);
    for (mode, line, what) in [
        (MODE_PROFILE, "Learn About You \u{b7} paper-lamp-2\u{2026}", "Learning about you"),
        (MODE_REFACTOR, "Refactor guide \u{b7} paper-lamp-2\u{2026}", "Refactoring deck's guide"),
        (MODE_WRITE, "Player's guide \u{b7} paper-lamp-2\u{2026}", "Writing deck's guide"),
        (MODE_STUDY, "Fine Tuning \u{b7} studying \u{b7} paper-lamp-2\u{2026}", "Learning deck"),
        (MODE_PRINCIPLES, "Fine Tuning \u{b7} first principles \u{b7} paper-lamp-2\u{2026}", "Learning deck"),
        (MODE_TUNE, "Fine Tuning \u{b7} being taught \u{b7} paper-lamp-2\u{2026}", "Learning deck"),
        (MODE_RUBRIC, "", "Writing the Shootout rubric"),
    ] {
        show(&mut w, moded(mode));
        assert!(line.is_empty() || w.says(line), "{mode}: {:?}", w.said());
        assert!(w.says(what), "{mode}: {:?}", w.said());
        assert!(w.has("ai:finish") && !w.has("ai:teach"), "{mode}");
        assert_eq!(w.has("ai:read"), mode == MODE_WRITE, "{mode}");
        let guide = mode == MODE_WRITE || mode == MODE_REFACTOR;
        let finish = if guide {
            "Finish: every change to the guide, to keep or undo"
        } else {
            "Finish: its report, and what it learned to keep or undo"
        };
        assert_eq!(tip(&w, "ai:finish"), finish, "{mode}");
        assert!(w.says("Finish") && w.says("Read") == (mode == MODE_WRITE));
    }
    show(&mut w, long(1));
    assert!(w.says("paper-lamp-2\u{2026}"));
    set(&mut w, |s| s.connections[0].model = " ".into());
    assert!(!w.says("\u{2026}") && !w.says(" \u{2026}"), "a connection with no model is called what its maker is");
    set(&mut w, |s| s.connections[0].model = "paper-lamp-2".into());
    let served = |w: &mut Window, id: &str, setting: &str, ran: &str| {
        let served = Some((id.to_string(), setting.to_string(), ran.to_string()));
        w.hands.app.with(|ai: &mut AiState, _| ai.stand(Standing { served, ..Standing::default() }));
        w.settled();
        w.mentions("\u{2192}")
    };
    assert!(served(&mut w, "one", "paper-lamp-2", "paper-lamp-2-mini"));
    assert!(w.says("paper-lamp-2 \u{2192} paper-lamp-2-mini\u{2026}"), "{:?}", w.said());
    assert!(!served(&mut w, "one", "paper-lamp-2", "paper-lamp-2"));
    assert!(!served(&mut w, "two", "paper-lamp-2", "paper-lamp-2-mini"));
    assert!(!served(&mut w, "one", "paper-lamp-1", "paper-lamp-2-mini"), "the setting has changed since");
}

#[test]
fn what_it_is_doing_is_said_beside_its_face() {
    let says = |mode: &str| {
        let (mut w, _) = open(DESK);
        send(&mut w, "Go");
        let id = ai(&w).session().expect("it").id.clone();
        let mut s = moded(mode);
        s.id = id;
        show(&mut w, s);
        // After the face in type, whichever it wears.
        let line = w.said().into_iter().find(|said| said.starts_with('(') && said.contains("  ")).expect("the line");
        line[line.find("  ").expect("a line of both")..].to_string()
    };
    assert_eq!(says("chat"), "  thinking");
    assert_eq!(says(MODE_STUDY), "  studying the deck");
    assert_eq!(says(MODE_PRINCIPLES), "  studying the deck");
    assert_eq!(says(MODE_REFACTOR), "  refactoring the guide");
    assert_eq!(says(MODE_WRITE), "  writing the guide");
    let (mut w, _) = open(DESK);
    w.settled();
    assert!(w.says("(\u{ff3e}_\u{2212})\u{2606}"), "it only winks: {:?}", w.said());
    let problem = Some(Problem { message: "No.".into(), auth: false });
    w.hands.app.with(|ai: &mut AiState, _| ai.stand(Standing { problem, ..Standing::default() }));
    w.settled();
    assert!(w.mentions("could not finish"));
}

#[test]
fn every_word_to_press_says_what_it_is_for() {
    let (mut w, _) = open((Form::Desk, (2560, 1440), 1.0));
    w.go(PageId::Settings);
    set(&mut w, |s| s.panel_width = 720.0);
    show(&mut w, long(1));
    let speak = if cfg!(target_os = "macos") { "\u{21e7}\u{2318}Space" } else { "Ctrl Shift Space" };
    let speak = format!("Speak to Ai \u{b7} {speak}");
    for (name, says) in [
        ("ai:model", "Model, effort and the rest: change them here"),
        ("ai:crew", "Start a swarm: agents working at once, within a budget you set"),
        ("ai:seminar", "Record a seminar: talk through the deck and play it, for Ai to learn from"),
        ("ai:about", "Learn About You: Ai interviews you, and keeps your profile"),
        ("ai:speak", speak.as_str()),
    ] {
        assert_eq!(tip(&w, name), says, "{name}");
    }
    assert_eq!(press(&w, "ai:more").caption.as_deref(), Some("Find tools and past conversations"));
    assert!(tip(&w, "ai:teach").starts_with("Fine Tuning: teach Ai the open deck"));
    assert!(w.says("Swarm") && w.says("Seminar") && !w.has("ai:groups"));
    assert_eq!(w.why_not("ai:send").as_deref(), Some("Write something first"));
    // How full it is: loud and with a warning from six tenths on.
    let of = |w: &mut Window, tokens: i64| {
        let mut s = long(1);
        s.context = tokens;
        show(w, s);
        tip(w, "ai:context")
    };
    set(&mut w, |s| s.connections[0].window = Some(100_000));
    assert_eq!(
        of(&mut w, 59_999),
        "60k of 100k tokens \u{2014} 59% of what the model can read at once. Click to see what it has cost, and what fills it."
    );
    let full = "60k of 100k tokens \u{2014} 60% of what the model can read at once. Nearly full: the start will be summarised soon. Click to see what it has cost, and what fills it.";
    assert_eq!(of(&mut w, 60_000), full);
    assert!(of(&mut w, 0).starts_with("About "));
    assert!(of(&mut w, 900_000).contains(" 100% of what"));
}

#[test]
fn a_phone_and_a_tablet_say_how_a_finger_sends() {
    let hint = |at, android: bool| {
        let (mut w, _) = open(at);
        w.hands.app.android = android;
        w.settled();
        (w.says("Tap Send to send"), w.says("Enter sends"), w.has("ai:photo"), w.has("ai:crew"))
    };
    assert_eq!(hint(PHONE, false), (true, false, false, false));
    assert_eq!(hint(PHONE, true), (true, false, true, false), "there is room for it, the words standing together");
    assert!(hint(TALL, false).1);
    let (mut w, _) = open((Form::Tablet, (2560, 1600), 1.0));
    w.go(PageId::Settings);
    set(&mut w, |s| s.panel_width = 720.0);
    assert!(w.says("Tap Send to send \u{b7} Enter for a new line"), "{:?}", w.said());
    let (mut w, _) = open((Form::Desk, (2560, 1440), 1.0));
    w.go(PageId::Settings);
    set(&mut w, |s| s.panel_width = 720.0);
    assert!(w.has("ai:crew") && !w.has("ai:photo"));
    w.hands.app.android = true;
    w.settled();
    assert!(!w.has("ai:crew") && !w.has("ai:seminar") && w.has("ai:photo"), "a crew and a seminar are the desk's");
    assert_eq!(tip(&w, "ai:photo"), "Take a photo for Ai to see");
}

/// On a phone with a camera the line under the box was wider than the screen, and Send was cut to "Se…" (B1032).
#[test]
fn the_word_that_sends_is_whole_on_the_narrowest_phone() {
    let wide = |at, name: &str, busy: bool| {
        let (mut w, _) = open(at);
        w.hands.app.android = true;
        show(&mut w, long(1));
        if busy {
            common::ai::send(&mut w, "Go");
            w.click("ai:box");
            w.typed("And then?");
        }
        w.settled();
        let [left, _, right, _] = w.hands.page.press_at(name).expect("the word");
        (right - left, w.has("ai:photo"))
    };
    // Beside the groups, what it costs has the place of the model's name once there is something to say.
    let (mut w, _) = open((Form::Phone { tall: true }, (360, 800), 1.0));
    show(&mut w, long(1));
    assert!(w.says("Groups") && w.has("ai:context"), "{:?}", w.said());
    // The tablet's panel is narrower still than the phone, and one as wide as the phone has room to spare without a camera.
    for form in [Form::Phone { tall: true }, Form::Tablet] {
        let size = if form == Form::Tablet { (1280, 800) } else { (360, 800) };
        let roomy = if form == Form::Tablet { (2560, 1600) } else { (700, 1600) };
        assert_eq!(wide((form, size, 1.0), "ai:send", false), wide((form, roomy, 1.0), "ai:send", false), "{form:?}");
        for name in ["ai:queue", "ai:stop"] {
            let (narrow, camera) = wide((form, size, 1.0), name, true);
            assert!(narrow >= wide((form, roomy, 1.0), name, true).0 - 0.5 && !camera, "{form:?} {name}: {narrow}");
        }
    }
}

#[test]
fn the_context_says_what_was_done_to_it_and_what_it_cost() {
    let (mut w, made) = open(TALL);
    let mut s = long(4);
    s.turns.push(results(&[]));
    (s.summary, s.summarized, s.cleared_before) = ("Before.".into(), 2, 1);
    s.carried_from = Some("before".into());
    s.usage = Usage { cost_usd: Some(1.235), input: 1_000, output: 200, ..Usage::default() };
    show(&mut w, s.clone());
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    for words in [
        "The first 2 messages are summarised. Ai can still recall their words.",
        "This conversation carries on from an earlier one, with its summary.",
        "Old tool results are sent cut short.",
        "An estimate, until the next answer is counted.",
        "Already done",
    ] {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
    assert!(w.mentions(" written \u{b7} about $1.2"), "{:?}", w.said());
    assert!(w.mentions("\u{2248} "), "an estimate says it is one");
    assert_eq!(w.why_not("ai:context:compact"), None);
    w.click("ai:context:focus");
    w.typed("The siding");
    w.click("ai:context:compact");
    let asked = made.0.borrow().begun.last().map(|b| b.work.clone());
    assert_eq!(asked, Some(Work::Summary(Some("The siding".into()))), "what must be kept goes with it");
    assert!(!w.has("ai:context:done"), "and the panel is there to watch it");
    let over = Told::Over { problem: None, out_of_steps: false };
    made.0.borrow_mut().tells.push_back(over);
    w.settled();
    assert!(w.says("There was not enough to summarise yet."), "{:?}", w.said());
    // Nothing done yet, nothing said of it, and too short for a summary.
    show(&mut w, long(2));
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(!w.says("Already done"));
    assert_eq!(w.why_not("ai:context:compact").as_deref(), Some("Too short to summarise yet"));
    assert_eq!(w.why_not("ai:context:clear").as_deref(), Some("No tool results to clear"));
    assert_eq!(w.why_not("ai:context:fresh"), None);
    w.click("ai:context:done");
    let mut five = long(2);
    five.turns.push(ChatTurn::user("One more", None, 0, Vec::new()));
    show(&mut w, five);
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert_eq!(w.why_not("ai:context:compact"), None, "five are enough");
    w.click("ai:context:done");
    // A command-line app keeps its own history and makes its own room.
    for provider in ["claude-code", "codex"] {
        set(&mut w, |s| s.connections[0].provider = provider.into());
        show(&mut w, long(4));
        w.click("ai:context");
        if w.has("ai:context:whole") {
            w.click("ai:context:whole");
        }
        assert!(w.mentions("keeps its own history") && !w.has("ai:context:compact"), "{provider}: {:?}", w.said());
        w.click("ai:context:done");
    }
}

#[test]
fn what_it_remembers_is_said_by_its_size() {
    let (mut w, _) = open(TALL);
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir("ai").expect("a folder");
    root.write("ai/USER.md", "x".repeat(4_000).as_bytes()).expect("kept");
    root.write("ai/MEMORY.md", "x".repeat(4_000_000).as_bytes()).expect("kept");
    show(&mut w, long(1));
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(w.says("About you") && w.says("1.0k tokens"), "{:?}", w.said());
    assert!(w.said().iter().any(|said| said.ends_with(" of 1M tokens")), "{:?}", w.said());
    // Its files are read as it opens, not each time it is drawn.
    let root = w.hands.app.folder.clone().expect("a folder");
    root.write("ai/USER.md", "x".repeat(8_000).as_bytes()).expect("kept");
    w.settled();
    assert!(w.says("1.0k tokens") && !w.mentions("2.0k tokens"));
    w.click("ai:context:done");
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(w.mentions("2.0k tokens"), "{:?}", w.said());
}

#[test]
fn the_quick_settings_say_what_each_choice_is() {
    let (mut w, _) = open((Form::Desk, (1920, 2400), 1.0));
    w.click("ai:model");
    for words in [
        "Ai \u{b7} settings",
        "Changes apply at once, and the conversation carries on.",
        "English, quick and accurate on most machines. 147 MB.",
        "Its thinking in the conversation",
        "Paper Lamp: the key, the address and the program stay as set up. Change them with New connection.",
    ] {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
    assert!(!w.mentions(" offered") && !w.has("ai:quick:model"), "its maker offers none to choose from");
    assert!(!w.has("ai:quick:connection"), "with one connection there is none to choose");
    assert!(!w.has("ai:quick:use"), "what is typed is what is in use");
    set(&mut w, |s| s.voice_model = "tiny.en".into());
    assert!(w.says("Quickest, English only; fine for short commands. 77 MB."));
    w.click("ai:quick:typed");
    (0..12).for_each(|_| w.key("backspace"));
    assert!(
        w.says("Or type a model's id") && w.says("Use the default") && w.says("Enter does the same."),
        "{:?}",
        w.said()
    );
    w.key("enter");
    assert_eq!(w.hands.app.settings().ai.connections[0].model, "");
    set(&mut w, |s| s.connections[0].label = " ".into());
    assert!(!w.mentions(" : the key") && !w.mentions("Paper Lamp"), "a connection of no name is its maker's");
    w.click("ai:quick:brain");
    w.settled();
    assert!(w.has("ai:memory:close") && !w.has("ai:quick:brain"), "{:?}", w.said());
    w.click("ai:memory:close");
    hands::open_settings(&mut w.hands.app);
    w.settled();
    // A window of fewer tokens than any has is none.
    w.click("ai:quick:window");
    w.typed("1999");
    assert_eq!(w.hands.app.settings().ai.connections[0].window, None);
    w.key("backspace");
    w.key("backspace");
    w.key("backspace");
    w.key("backspace");
    w.typed("2000");
    assert_eq!(w.hands.app.settings().ai.connections[0].window, Some(2_000));
}

#[test]
fn a_provider_s_models_and_how_hard_it_thinks_are_chosen_from_its_own() {
    let (mut w, _) = window((Form::Desk, (1920, 2400), 1.0));
    set(&mut w, |s| {
        let other = s.connections[0].clone();
        s.connections[0].provider = "claude-code".into();
        s.connections[0].model = "made-up-model".into();
        s.connections.push(neue_core::stored::generated::AiConnection { id: "two".into(), ..other });
    });
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    w.click("ai:model");
    assert!(w.says("How hard it thinks: higher is slower and costs more."), "{:?}", w.said());
    assert!(w.says("Xhigh") && !w.has("ai:quick:window"), "{:?}", w.said());
    assert!(w.says("Low") && w.says("Default") && w.mentions(" offered"), "{:?}", w.said());
    let provider = neue_core::ai::providers::providers::by_id(Some("claude-code")).expect("it");
    w.click("ai:quick:choice:0:1");
    assert_eq!(w.hands.app.settings().ai.effort, provider.efforts[0]);
    w.is_set(&[("tm", "Low"), ("tq", "How hard it thinks: higher is slower and costs more.")]);
    w.click("ai:quick:choice:0:0");
    assert_eq!(w.hands.app.settings().ai.effort, "");
    w.click("ai:quick:model");
    assert_eq!(w.chosen().len(), 1, "the one in use, though it is none of the provider's");
    assert_eq!(w.menu().len(), 2 + provider.preset_models.iter().filter(|m| !m.is_empty()).count());
    let first = called(&w, "menu:").into_iter().find(|name| name.ends_with(":1")).expect("a row");
    w.click(&first);
    w.settled();
    let now = w.hands.app.settings().ai.connections.clone();
    let offered = provider.preset_models.iter().find(|m| !m.is_empty()).expect("one");
    assert_eq!((now[0].model.as_str(), now[1].model.as_str()), (*offered, "paper-lamp-2"), "the one in use alone");
    assert!(w.says(offered) && !w.has("ai:quick:use"), "and the field says it: {:?}", w.said());
    set(&mut w, |s| s.connections[0].model = " ".into());
    w.click("ai:quick:model");
    assert_eq!(w.menu().len(), 1 + provider.preset_models.iter().filter(|m| !m.is_empty()).count());
    w.key("escape");
    w.click("ai:quick:connection");
    assert_eq!(w.chosen(), ["Paper Lamp"]);
}

#[test]
fn a_conversation_is_found_by_its_title_and_its_words_together() {
    let (mut w, _) = open(TALL);
    let words = format!("{} Then the PAPER one goes first. {}", "a".repeat(60), "b".repeat(200));
    kept(&w, "a", "Lanterns", &words);
    kept(&w, "b", "Kettles", "Nothing of it");
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 2);
    w.click("ai:directory:find");
    w.typed("paper lanterns");
    looked(&mut w, |w| rows(w) == ["Lanterns"]);
    let letters: Vec<char> = words.chars().collect();
    let from = words.find("PAPER").expect("it") - 40;
    let shown: String = letters[from..from + 150].iter().collect();
    assert!(w.says(&format!("\u{2026}{shown}\u{2026}")), "{:?}", w.said());
    (0..14).for_each(|_| w.key("backspace"));
    w.typed("nothing");
    looked(&mut w, |w| w.says("Nothing of it"));
    // One that no longer matches is found again once the words are cleared.
    w.typed(" zebra");
    looked(&mut w, |w| w.says("No results."));
    assert!(w.says("Clear search"));
    w.click("ai:directory:clear");
    looked(&mut w, |w| rows(w).len() == 2);
    w.click("ai:directory:scope:1");
    assert!(!rows(&w).iter().any(|row| row == "Kettles"), "a conversation is no tool");
    w.click("ai:directory:back");
    w.typed("Hello");
    assert_eq!(draft(&w), "Hello", "back in the conversation the box has the keys");
}

#[test]
fn a_conversation_read_says_whose_each_turn_is() {
    use neue_core::ai::crew::{crew_carry_on, schedules};
    use neue_core::ai::operator_words;
    let (mut w, _) = open(TALL);
    let mut s = long(0);
    let by = |by: &str, words: String| ChatTurn { by: by.into(), ..ChatTurn::user(&words, None, 0, Vec::new()) };
    s.turns = vec![
        by(operator_words::BY, format!("{}Look.", operator_words::LEAD)),
        by(schedules::BY, "Read the field.".into()),
        by(crew_carry_on::BY, format!("{}Go on.", crew_carry_on::LEAD)),
        ChatTurn::assistant("So I will.", 0),
    ];
    keep(&w, &s);
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 1);
    read(&mut w, "ai:directory:row:0");
    let said = w.said();
    for (who, words) in
        [("Claude", "Look."), ("Scheduled", "Read the field."), ("The app", "Go on."), ("Ai", "So I will.")]
    {
        let at = said.iter().position(|s| s == words).unwrap_or_else(|| panic!("{words}: {said:?}"));
        assert_eq!(said[at - 1], who);
    }
}

#[test]
fn a_conversation_deleted_takes_its_pictures_and_no_other_s() {
    let (mut w, _) = open(TALL);
    kept(&w, "a", "Lanterns", "How many?");
    kept(&w, "b", "Kettles", "And these?");
    let root = w.hands.app.folder.clone().expect("a folder");
    for of in ["a", "b"] {
        root.create_dir(&format!("ai/images/{of}")).expect("a folder");
        root.write(&format!("ai/images/{of}/p.png"), b"p").expect("kept");
    }
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 2);
    let row = |w: &Window, title: &str| {
        format!("ai:directory:row:{}", rows(w).iter().position(|row| row == title).expect("it"))
    };
    let at = row(&w, "Lanterns");
    read(&mut w, &at);
    w.click("ai:directory:delete");
    w.click("ai:directory:really");
    looked(&mut w, |w| w.has("ai:directory:find") && rows(w) == ["Kettles"]);
    assert!(root.read("ai/images/a/p.png").is_err() && root.read("ai/images/b/p.png").is_ok());
    let at = row(&w, "Kettles");
    read(&mut w, &at);
    assert!(w.has("ai:directory:delete") && !w.has("ai:directory:really"), "each is asked of by itself");
    // One that cannot be deleted says so.
    root.remove_file("ai/sessions/b.json").expect("gone");
    w.click("ai:directory:delete");
    w.click("ai:directory:really");
    assert!(w.mentions("The conversation could not be deleted."), "{:?}", w.said());
    assert!(root.read("ai/images/b/p.png").is_ok(), "nor are its pictures, then");
}

#[test]
fn a_fresh_conversation_opens_the_panel_ready_to_be_written_in() {
    let (mut w, made) = open(TALL);
    show(&mut w, long(1));
    w.click("ai:groups");
    assert!(!w.has("ai:box"));
    hands::set_open(&mut w.hands.app, false);
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    assert!(w.has("ai:box"), "it opens on the conversation, not the groups");
    hands::set_open(&mut w.hands.app, false);
    hands::new_chat(&mut w.hands.app);
    w.settled();
    assert!(hands::open(&w.hands.app) && ai(&w).session().is_none());
    w.click("ai:more");
    let fresh = called(&w, "ai:directory:row:")[0].clone();
    w.click(&fresh);
    assert!(w.has("ai:box"));
    w.typed("Hello");
    assert_eq!(draft(&w), "Hello", "with the keys in the box");
    // Neither Ctrl's Enter nor nothing at all is sent; what is sent has no space round it.
    w.hands.dispatch(Input::Key("enter", true, false, false));
    assert!(made.0.borrow().begun.is_empty());
    (0..5).for_each(|_| w.key("backspace"));
    w.typed("  ");
    w.key("enter");
    assert!(made.0.borrow().begun.is_empty());
    w.typed("Go ");
    w.key("enter");
    assert_eq!(made.0.borrow().begun[0].session.turns[0].text(), "Go");
    w.typed(" ");
    w.key("enter");
    assert!(ai(&w).waiting().is_empty(), "nothing is not queued either");
}

#[test]
fn a_finger_opens_more_with_the_keyboard_down() {
    let (mut w, _) = open(PHONE);
    w.tap("ai:more");
    assert_eq!(hands::field(&w.hands.app), None);
    let (mut w, _) = open(TALL);
    w.click("ai:more");
    assert_eq!(hands::field(&w.hands.app), Some(""));
}

#[test]
fn an_idea_takes_the_keys_from_wherever_they_were() {
    let (mut w, _) = open(DESK);
    w.click("ai:name");
    let idea = called(&w, "ai:idea:")[0].clone();
    w.click(&idea);
    w.typed("!");
    assert!(draft(&w).ends_with('!'));
    assert_eq!(w.hands.app.settings().ai.name, "Ai");
}

#[test]
fn what_is_not_here_yet_says_so_by_its_name() {
    let (mut w, _) = open((Form::Desk, (2560, 1440), 1.0));
    w.go(PageId::Settings);
    set(&mut w, |s| s.panel_width = 720.0);
    // Where nothing hears, that is said.
    for press in ["ai:speak", "ai:talk"] {
        w.click(press);
        w.settled();
        assert!(w.says("No microphone could be found") && !w.has("ai:voice:later"));
        w.hands.app.notes = neue_pages::shell::Notes::default();
    }
    // A lesson that is no deck's is finished: an ordinary conversation stands in its place.
    show(&mut w, moded(MODE_WRITE));
    w.click("ai:finish");
    w.settled();
    assert!(!w.has("ai:finish") && w.says("Assess this deck"), "{:?}", w.said());
    show(&mut w, moded(MODE_TUNE));
    let problem = Some(Problem { message: "The key was refused.".into(), auth: true });
    w.hands.app.with(|ai: &mut AiState, _| ai.stand(Standing { problem, ..Standing::default() }));
    w.settled();
    // What is wrong with the connection is put right in the setup, which is on the ones already made.
    w.click("ai:fix");
    assert!(w.says("Your connections"));
    w.click("ai:setup:close");
}

#[test]
fn a_guide_is_read_as_it_is_written_and_it_is_the_one_the_conversation_is_about() {
    let (mut w, _) = open(TALL);
    let mut s = moded(MODE_WRITE);
    s.deck_id = Some("another".into());
    show(&mut w, s);
    w.click("ai:read");
    assert!(w.has(CLOSE), "the reader, though the deck on the builder is not saved: {:?}", w.said());
    w.key("escape");
    show(&mut w, moded(MODE_WRITE));
    w.hands.app.builder.deck_id = None;
    w.click("ai:read");
    assert!(!w.has(CLOSE) && w.says("Save the deck first to open its guide"));
}

#[test]
fn the_context_waits_while_it_answers_and_says_when_there_is_none() {
    let (mut w, _) = open(TALL);
    hands::open_context(&mut w.hands.app);
    w.settled();
    assert!(w.says("No conversation yet."));
    w.click("ai:context:done");
    show(&mut w, long(4));
    send(&mut w, "Go");
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert_eq!(w.why_not("ai:context:compact").as_deref(), Some("Answering"));
    assert_eq!(w.why_not("ai:context:fresh").as_deref(), Some("Answering"));
    assert!(!w.says("Its notes on this deck"), "the deck is in no library yet");
    w.click("ai:context:memory:0");
    w.settled();
    assert!(w.has("ai:memory:close") && !w.has("ai:context:done"));
    w.click("ai:memory:close");
    hands::open_context(&mut w.hands.app);
    w.settled();
    w.click("ai:context:done");
    w.hands.app.builder.deck_id = Some("d".into());
    w.settled();
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(w.says("Its notes on this deck") && w.has("ai:context:memory:2"));
}

#[test]
fn a_name_of_nothing_leaves_it_called_what_it_was() {
    let (mut w, _) = open(TALL);
    w.click("ai:name");
    w.key("backspace");
    w.key("backspace");
    w.key("enter");
    assert_eq!(w.hands.app.settings().ai.name, "Ai");
    w.click("ai:model");
    w.click("ai:quick:name");
    w.key("backspace");
    w.key("backspace");
    w.click("ai:quick:done");
    assert_eq!(w.hands.app.settings().ai.name, "Ai");
}

#[test]
fn the_row_the_arrows_are_on_is_always_in_sight() {
    let (mut w, _) = open(DESK);
    for i in 0..60 {
        let mut s = long(1);
        (s.id, s.title, s.updated_at) = (format!("s{i:02}"), format!("Talk {i:02}"), i64::from(100 - i));
        keep(&w, &s);
    }
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| w.says("Talk 00"));
    assert!(rows(&w).len() < 40, "only what is on show is laid out");
    w.click("ai:directory:find");
    for i in 0..60 {
        w.key("down");
        assert!(w.says(&format!("Talk {i:02}")), "{i}: {:?}", rows(&w));
    }
    w.key("up");
    assert!(w.says("Talk 58"));
    // Read and come back from, it is still in sight; asked for something else, the rows begin again from the top.
    w.key("enter");
    here(&mut w);
    assert!(w.says("Talk 58"));
    w.click("ai:directory:back");
    assert!(w.says("Talk 58") && !w.says("Talk 00"));
    w.click("ai:directory:find");
    w.typed("talk");
    looked(&mut w, |w| w.says("Talk 00"));
    // The wheel moves them, held to both ends.
    let list = w.hands.page.targets("scroll:ai:directory")[0].1;
    let at = (f32::midpoint(list[0], list[2]), f32::midpoint(list[1], list[3]));
    let wheel = |w: &mut Window, notches: f32| {
        w.point(at);
        let system = neue_pages::desk::WheelSystem::Linux;
        w.hands.dispatch(Input::Wheel(neue_pages::desk::Wheel { notches, shift: false, system, lines: 3.0 }));
        w.hands.lay_out();
    };
    wheel(&mut w, 200.0);
    assert!(w.says("Talk 59"));
    let end = rows(&w);
    wheel(&mut w, 1.0);
    assert_eq!(rows(&w), end);
    wheel(&mut w, -200.0);
    assert!(w.says("Talk 00") && w.says("Conversations"));
}

#[test]
fn a_conversation_found_by_its_words_opens_where_they_are() {
    let (mut w, _) = open(DESK);
    let mut s = long(300);
    s.title = "Lanterns".into();
    keep(&w, &s);
    let mut end = long(300);
    (end.id, end.title) = ("end".into(), "Kettles".into());
    end.turns.push(ChatTurn::user("And the zebra?", None, 0, Vec::new()));
    keep(&w, &end);
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 2);
    w.click("ai:directory:find");
    w.typed("question 150");
    looked(&mut w, |w| rows(w).len() == 2);
    read(&mut w, "ai:directory:row:0");
    assert!(w.says("Question 150") && !w.says("Question 0"), "{:?}", w.said());
    assert!(w.said().iter().filter(|said| said.starts_with("Question ")).count() < 20, "only what is on show");
    w.click("ai:directory:back");
    w.click("ai:directory:find");
    (0..12).for_each(|_| w.key("backspace"));
    w.typed("zebra");
    looked(&mut w, |w| rows(w) == ["Kettles"]);
    read(&mut w, "ai:directory:row:0");
    assert!(w.says("And the zebra?") && w.says("Question 299"), "the last stands at the foot: {:?}", w.said());
    w.click("ai:directory:back");
    w.click("ai:directory:find");
    (0..5).for_each(|_| w.key("backspace"));
    w.typed("kettles");
    looked(&mut w, |w| rows(w) == ["Kettles"]);
    read(&mut w, "ai:directory:row:0");
    assert!(w.says("Question 0"), "one found by its title opens at its beginning");
}

#[test]
fn letters_typed_one_after_another_ask_once() {
    let (mut w, _) = open(DESK);
    kept(&w, "a", "Lanterns", "How many?");
    w.click("ai:more");
    w.click("ai:directory:scope:2");
    looked(&mut w, |w| rows(w).len() == 1);
    w.click("ai:directory:find");
    let begun = std::time::Instant::now();
    w.typed("zebra");
    looked(&mut w, |w| w.says("No results."));
    assert!(begun.elapsed().as_millis() >= 140, "the words are left a moment to be typed on");
    // A conversation written again since is read again.
    let mut s = long(1);
    (s.id, s.title) = ("a".into(), "Zebras".into());
    keep(&w, &s);
    w.typed("s");
    looked(&mut w, |w| rows(w) == ["Zebras"]);
}

#[test]
fn a_window_is_its_provider_s_and_what_is_typed_for_it_is_figures_alone() {
    let (mut w, _) = open((Form::Desk, (1920, 2400), 1.0));
    show(&mut w, long(1));
    let read = |w: &mut Window, provider: &str| {
        set(w, |s| s.connections[0].provider = provider.into());
        tip(w, "ai:context").split(" of ").nth(1).expect("a window").split(" tokens").next().expect("it").to_string()
    };
    assert_ne!(read(&mut w, "ollama"), read(&mut w, "compatible"), "a model on this computer reads less at once");
    w.click("ai:model");
    w.click("ai:quick:window");
    w.typed("6x4,000");
    assert!(w.says("64000") && !w.mentions("6x4"), "{:?}", w.said());
    assert!(w.says("Speech model"));
    w.hands.app.android = true;
    w.settled();
    assert!(!w.says("Speech model"), "a phone's own hears for it");
}

#[test]
fn a_provider_says_how_many_models_it_offers() {
    let (mut w, _) = open((Form::Desk, (1920, 2400), 1.0));
    set(&mut w, |s| s.connections[0].provider = "claude-code".into());
    w.click("ai:model");
    let provider = neue_core::ai::providers::providers::by_id(Some("claude-code")).expect("it");
    let many = provider.preset_models.iter().filter(|model| !model.is_empty()).count();
    assert!(w.mentions(&format!(" \u{b7} {many} offered")), "{:?}", w.said());
}

#[test]
fn a_face_has_its_room_on_a_desk_and_on_a_phone() {
    let wide = |at, typing: bool| {
        let (mut w, _) = open(at);
        if !typing {
            hands::lets_go(&mut w.hands.app);
        }
        w.settled();
        let all = w.hands.page.readings().into_iter().filter(|r| r.value.starts_with("Ai, "));
        all.map(|r| r.exact[2] - r.exact[0]).next_back().expect("the box's")
    };
    assert!((wide(DESK, true) - 44.0).abs() < 0.6);
    assert!((wide(PHONE, false) - 105.0).abs() < 0.6);
    assert!((wide(PHONE, true) - 73.5).abs() < 0.6, "smaller while the keyboard is up");
}

/// Its context says what each run of the conversation came to (B364).
#[test]
fn the_context_lists_the_conversations_runs() {
    let (mut w, _) = open(TALL);
    show(&mut w, long(4));
    let id = w.hands.app.held::<AiState>().and_then(|ai| ai.session()).expect("a conversation").id.clone();
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(!w.says("Its runs since the app opened"), "none yet");
    w.click("ai:context:done");
    let now = neue_pages::library::now();
    let run = |session: &str, started: i64, ms: i64| {
        let tool = ToolCall { name: "search_cards".into(), ms, ..ToolCall::default() };
        let run = RunTrace { session: session.into(), started, ended: started + 12_000, ..RunTrace::default() };
        run_trace::line(&RunTrace { tools: vec![tool], end: "done".into(), ..run }).expect("a line")
    };
    let mut kept: Vec<String> = (0..8).map(|i| run(&id, now + 60_000 + i, 2_000)).collect();
    // One of a run of the app before this one, and one of another conversation.
    kept.extend([run(&id, 1_000, 9_000), run("another", now + 60_000, 9_000), "not a run".into()]);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/traces").expect("made");
    root.write("ai/traces/2026-12-25.jsonl", kept.join("\n").as_bytes()).expect("written");
    w.click("ai:context");
    if w.has("ai:context:whole") {
        w.click("ai:context:whole");
    }
    assert!(w.says("Its runs since the app opened") && w.says("2 before these."), "{:?}", w.said());
    let each = "0 rounds \u{b7} 1 tool \u{b7} 12 s \u{b7} 0 read, 0 written";
    assert_eq!(w.said().iter().filter(|said| *said == each).count(), 6, "{:?}", w.said());
    assert!(w.says("Slowest tools: search_cards 8 \u{d7} 2 s"), "{:?}", w.said());
}
