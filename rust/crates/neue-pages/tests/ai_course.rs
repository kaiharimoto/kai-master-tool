//! A course in the panel, its study watched, and the replays kept (`StudyMonitorTest` by name, then what a window does): what is
//! said is read from the files, and nothing of a course begins, stops or is sat by a press here.

use neue_pages_common as common;

use common::ai::{DESK, Made, connection, courses, open, put, window};
use common::window::Window;
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::json;
use neue_pages::ai::course::{Studies, notes, replays};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::study;
use neue_pages::study::monitor::Monitor;
use serde_json::Value;

fn file(name: &str) -> Value {
    let path = common::folder().join("../ai").join(format!("{name}.talk.json"));
    serde_json::from_str(&std::fs::read_to_string(path).expect("the talk")).expect("json")
}

/// The window the shot called `name` is of, once what it reads has been read.
fn shown(name: &str, at: (Form, (i32, i32), f32)) -> (Window, Made) {
    showing(&file(name), at)
}

fn showing(talk: &Value, at: (Form, (i32, i32), f32)) -> (Window, Made) {
    let (mut w, made) = open(at);
    library::save_builder(&mut w.hands.app).expect("saved");
    put(talk, &mut w.hands.app);
    w.settled();
    w.settled();
    (w, made)
}

fn call(name: &str, input: &str) -> ToolUse {
    let input = json::parse_strict(input).expect("json").as_object().cloned().expect("an object");
    ToolUse { id: "c".into(), name: name.into(), input, extra: None, extra_from: String::new() }
}

fn result(name: &str, content: &str, summary: &str, is_error: bool) -> ToolResult {
    ToolResult { is_error, summary: summary.into(), ..ToolResult::new("c", name, content) }
}

/// Ticks until `done`, since what is kept is read on threads of their own.
fn until(w: &mut Window, done: impl Fn(&Window) -> bool) {
    for _ in 0..12_000 {
        w.settled();
        if done(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it never came: {:?}", w.said());
}

#[test]
fn reads_go_left_and_writes_go_right_as_they_happen() {
    let mut m = Monitor::default();
    let read = "<untrusted source=\"x\">\n## \u{a7}1 Going first\nOpen with the lantern.\n</untrusted>";
    m.saw(
        &call("course_read", r#"{"chapter":4}"#),
        &result("course_read", read, "Read chapter 4: Going first", false),
        0,
    );
    let reading = m.reading.as_ref().expect("something read");
    assert_eq!((reading.place.as_str(), reading.title.as_str()), ("ch. 4", "Read chapter 4: Going first"));
    assert_eq!(reading.text, "## \u{a7}1 Going first\nOpen with the lantern.");
    let notes = call("course_notes", r#"{"chapter":4,"notes":"- Open with the lantern."}"#);
    m.saw(&notes, &result("course_notes", "kept", "", false), 0);
    let line = r#"{"op":"add","entries":[{"kind":"line","title":"Lantern line","needs":["Lantern"],"steps":[{"card":"Lantern","action":"Normal Summon","result":"search Kettle"},"\"end\""],"end_board":"Heron","weak_to":["Tin","Rope"]}]}"#;
    m.saw(&call("mcp__neue__playbook_write", line), &result("playbook_write", "Kept line-1", "", false), 0);
    let refused = result("playbook_write", "Entry 1 not kept: it needs a title.", "", true);
    m.saw(&call("playbook_write", r#"{"op":"add","entries":[]}"#), &refused, 0);
    let kinds: Vec<&str> = m.written.iter().map(|w| w.kind.as_str()).collect();
    assert_eq!(kinds, ["notes", "playbook", "refused"]);
    assert_eq!((m.written[0].place.as_str(), m.written[0].text.as_str()), ("ch. 4 notes", "- Open with the lantern."));
    assert_eq!((m.written[1].place.as_str(), m.written[1].title.as_str()), ("line", "Lantern line"));
    let steps = "Ends on: Heron\nNeeds: Lantern\n1. Lantern: Normal Summon \u{2192} search Kettle\n2. \\\"end\\\nWeak to: Tin; Rope";
    assert_eq!(m.written[1].text, steps);
    m.thinks("The lantern first, ");
    m.thinks("then the kettle.");
    assert_eq!(m.thinking, "The lantern first, then the kettle.");
    m.step();
    assert_eq!(m.thinking, "");
}

#[test]
fn what_a_study_reads_and_writes_is_told_by_the_tool_it_used() {
    let mut m = Monitor::default();
    m.saw(&call("course_read", r#"{"chapter":4}"#), &result("course_read", "gone", "", true), 0);
    assert!(m.reading.as_ref().is_none(), "what could not be read is not read");
    m.saw(&call("card_info", r#"{"ref":"Lantern"}"#), &result("card_info", "Its words.", " ", false), 0);
    assert_eq!(m.reading.as_ref().map(|r| (r.title.as_str(), r.place.as_str())), Some(("card_info", "Lantern")));
    m.saw(&call("rulings", "{}"), &result("rulings", "<b>words</b>", "", false), 0);
    let reading = m.reading.as_ref().expect("read");
    assert_eq!(
        (reading.place.as_str(), reading.text.as_str()),
        ("rulings", "<b>words"),
        "Kotlin's own reading of a tag"
    );
    m.saw(&call("deck_state", "{}"), &result("deck_state", "a deck", "", false), 0);
    assert_eq!(m.reading.as_ref().map(|r| r.place.as_str()), Some("rulings"), "any other tool is not told");
    let more = call("replay_notes", r#"{"replay":7,"notes":"more","append":"yes"}"#);
    m.saw(&more, &result("replay_notes", "kept", "", false), 0);
    m.saw(&more, &result("replay_notes", "too long", "", true), 0);
    m.saw(
        &call("playbook_write", r#"{"op":"remove","id":"line-1"}"#),
        &result("playbook_write", "Gone.", "", false),
        0,
    );
    m.saw(
        &call("playbook_write", r#"{"op":"edit","id":"line-1","entry":{"body":"Words."}}"#),
        &result("playbook_write", "Kept.", "", false),
        0,
    );
    m.saw(&call("memory", r#"{"scope":"user","text":"theirs"}"#), &result("memory", "kept", "", false), 0);
    let guide = call("memory", r#"{"scope":"guide","action":"add"}"#);
    m.saw(&guide, &result("memory", "kept", "Added a line", false), 0);
    m.saw(&guide, &result("memory", "no", "", true), 0);
    m.note("exam", "2.1.1", "Yours", "Lantern", 0);
    let told: Vec<_> =
        m.written.iter().map(|w| (w.kind.as_str(), w.place.as_str(), w.title.as_str(), w.text.as_str())).collect();
    assert_eq!(
        told,
        [
            ("notes", "replay 7 notes", "Notes, continued", "more"),
            ("refused", "replay 7 notes", "Notes not kept", "too long"),
            ("playbook", "playbook", "Playbook: remove", "Gone."),
            ("playbook", "edit", "line-1", "Words."),
            ("guide", "guide", "Guide: add", "Added a line"),
            ("refused", "guide", "Not written to the guide", "no"),
            ("exam", "2.1.1", "Yours", "Lantern"),
        ]
    );
}

#[test]
fn a_long_study_keeps_its_latest_and_no_more_of_each() {
    let mut m = Monitor::default();
    m.reads("Long", &"\u{e9}".repeat(70_000), "ch. 1", 0);
    assert_eq!(m.reading.as_ref().map(|r| r.text.chars().count()), Some(60_000));
    m.thinks(&"a".repeat(5_000));
    m.thinks("end");
    assert!(m.thinking.len() == 4_000 && m.thinking.ends_with("aend"));
    for n in 0..310 {
        m.note("notes", &n.to_string(), "", &"w".repeat(7_000), 0);
    }
    assert_eq!((m.written.len(), m.written[0].place.as_str(), m.written[0].text.len()), (300, "10", 6_000));
}

/// A video that was not heard is told to the person too, and not to Ai alone.
#[test]
fn a_course_says_which_videos_were_not_heard() {
    let said = "Chapter 1's video was not heard, so its notes come from the page alone. Its sound could not be read.";
    let mut talk = file("course");
    let place = "ai/courses/lanterns/course.json";
    let mut course: Value = serde_json::from_str(talk["files"][place].as_str().expect("the course")).expect("json");
    (course["chapters"][0]["watched"], course["chapters"][0]["videoNote"]) = (true.into(), said.into());
    talk["files"][place] = course.to_string().into();
    let (w, _) = showing(&talk, DESK);
    assert!(w.says(said), "{:?}", w.said());
}

#[test]
fn a_paused_course_says_where_it_is_and_what_is_kept() {
    let (mut w, made) = shown("course", DESK);
    assert!(w.says("Studying \u{b7} Lanterns from the beginning"));
    assert!(w.says("Paused. \u{b7} 2 of 4 chapters \u{b7} 2 of 3 replays"), "{:?}", w.said());
    assert!(w.says("Kept on this device: 3 of 4 pages, 6 pictures, 2 replays."));
    assert!(w.mentions("Last exam: ") && w.mentions("1 chapter video without captions waits to be heard"));
    for name in ["resume", "exam", "control", "replays", "copy", "stop"] {
        assert!(w.has(&format!("ai:course:{name}")), "{name}");
    }
    for name in ["begin", "deeper", "now", "pause", "notnow", "endexam", "watch"] {
        assert!(!w.has(&format!("ai:course:{name}")), "{name}");
    }
    let before = read(&w);
    w.click("ai:course:resume");
    assert!(w.says("no browser here"), "why it cannot go on: {:?}", w.said());
    assert_eq!(read(&w), before, "nothing of it was changed");
    w.click("ai:course:copy");
    assert!(w.says("Writing the copy\u{2026}"));
    until(&mut w, |w| !w.hands.app.asked.is_empty());
    let asked = w.asked();
    let [Ask::KeepDocument { name, bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert!(
        name.strip_suffix(".html").is_some() && String::from_utf8_lossy(bytes).contains("Lanterns from the beginning")
    );
    assert!(study::copies(&w.hands.app, name) && !study::copies(&w.hands.app, "deck.ydk"));
    study::copied(&mut w.hands.app, Some(format!("Saved {name}")));
    w.settled();
    assert!(w.says(&format!("Saved {name}")) && !study::copies(&w.hands.app, name));
    for name in ["exam", "control"] {
        w.click(&format!("ai:course:{name}"));
        assert!(w.has("ai:monitor:close"), "it is watched from its beginning");
        w.click("ai:monitor:close");
        until(&mut w, |w| w.mentions("no model here"));
        w.click("ai:course:endexam");
        until(&mut w, |w| w.has("ai:course:exam"));
        assert!(w.says("The exam was stopped."), "{:?}", w.said());
    }
    w.click("ai:course:stop");
    until(&mut w, |w| !w.says("Studying \u{b7} Lanterns from the beginning"));
    assert!(w.says("Exam \u{b7} Lanterns from the beginning"), "{:?}", w.said());
    assert!(String::from_utf8(read(&w)).expect("words").contains("Stopped."));
    assert!(made.0.borrow().begun.is_empty(), "the panel's own conversation is asked nothing");
}

/// The course's own document as it is kept.
fn read(w: &Window) -> Vec<u8> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read("ai/courses/lanterns/course.json").expect("the course")
}

#[test]
fn what_can_be_done_follows_what_the_study_is_doing() {
    let (mut w, _) = shown("course", DESK);
    let with = |w: &mut Window, change: &dyn Fn(&mut Studies)| {
        w.hands.app.with(|studies: &mut Studies, _| change(studies));
        w.hands.lay_out();
    };
    with(&mut w, &|s| s.running = true);
    assert!(
        w.has("ai:course:pause") && w.has("ai:course:watch") && !w.has("ai:course:resume") && !w.has("ai:course:now")
    );
    assert!(w.why_not("ai:course:exam").expect("it waits").starts_with("The study is going: the exam waits"));
    with(&mut w, &|s| s.current.as_mut().expect("a course").retry_at = 9);
    assert!(w.has("ai:course:now"), "a study waiting out a limit may try at once");
    with(&mut w, &|s| (s.running, s.exam.running, s.exam.course) = (false, true, "lanterns".into()));
    assert_eq!(
        w.why_not("ai:course:resume").as_deref(),
        Some("The exam is being sat: stop it first, or let it finish.")
    );
    assert!(w.says("Stop the exam") && !w.has("ai:course:exam") && !w.mentions("Last exam"));
    with(&mut w, &|s| (s.exam.control, s.exam.line) = (true, "Position 3 of 12".into()));
    assert!(w.says("Stop the exam") && w.says("Position 3 of 12"));
    with(&mut w, &|s| s.exam = study::Sat::default());
    with(&mut w, &|s| (s.awaiting_login, s.line) = (true, " ".into()));
    assert!(w.has("ai:course:begin") && !w.has("ai:course:resume") && w.mentions("Ready \u{b7} 2 of 4 chapters"));
    w.is_set(&[("tm", "Begin")]);
    with(&mut w, &|s| (s.problem, s.copy_said) = (Some("The browser did not open.".into()), Some("Not saved.".into())));
    w.is_set(&[("tm", "The browser did not open."), ("t", "Not saved.")]);
    with(&mut w, &|s| s.line = "The browser did not open.".into());
    assert!(!w.set().contains(&"tm The browser did not open.".to_string()), "a stop is said once");
    w.hands.app.update_settings(|s| {
        s.ai.connections = vec![connection("codex")];
        s.ai.connections[0].provider = "codex".into();
        s.ai.active = Some("codex".into());
    });
    with(&mut w, &|s| s.awaiting_login = false);
    assert!(w.why_not("ai:course:exam").expect("refused").starts_with("The exam does not run on Codex"));
}

#[test]
fn a_finished_course_is_offered_in_depth_or_put_aside() {
    let (mut w, _) = shown("course-more", DESK);
    assert!(w.mentions("It can take 1 chapter again from what it kept, without loading a page, and 1 replay."));
    w.is_set(&[("tm", "Study it in depth"), ("t", "Not now")]);
    assert!(!w.has("ai:course:stop") && !w.has("ai:course:resume"));
    w.click("ai:course:deeper");
    assert!(w.says("no browser here"), "{:?}", w.said());
    w.click("ai:course:notnow");
    assert!(w.says("Exam \u{b7} Lanterns from the beginning") && !w.has("ai:course:deeper"), "{:?}", w.said());
    w.hands.app.builder.deck_id = Some("another".into());
    w.hands.lay_out();
    assert!(!w.has("ai:course:exam"), "another deck's exam is not this one's");
}

#[test]
fn a_course_that_waits_for_the_login_says_so_and_begins_nothing() {
    let (w, _) = shown("course-login", DESK);
    let says = "Log in to the course in the browser window \u{2014} Go on opens it \u{2014} then press Begin.";
    assert!(w.says(says), "{:?}", w.said());
    assert!(w.has("ai:course:resume") && w.has("ai:course:stop") && !w.has("ai:course:begin"));
    assert!(!w.has("ai:course:exam") && !w.has("ai:course:replays") && !w.has("ai:course:copy"));
}

fn wheel(w: &mut Window, list: &str, notches: f32) {
    let r = w.hands.page.targets(list).first().unwrap_or_else(|| panic!("no {list}")).1;
    w.point((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    w.hands.dispatch(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
    w.hands.lay_out();
}

#[test]
fn a_study_is_watched_from_its_latest_and_left_where_the_hand_leaves_it() {
    let (mut w, _) = shown("course-watch", DESK);
    assert!(
        w.says("Studying \u{b7} Lanterns from the beginning") && w.says("Reading \u{b7} ch. 3") && w.says("Writing")
    );
    assert!(
        w.says("Not kept \u{b7} playbook") && w.says("Thinking") && w.mentions("Open on [[Made-up Lantern]] alone")
    );
    let monitor = |w: &mut Window, change: &dyn Fn(&mut Monitor)| {
        w.hands.app.with(|studies: &mut Studies, _| change(&mut studies.monitor));
        w.settled();
    };
    monitor(&mut w, &|m| (0..300).for_each(|n| m.note("exam", &format!("p{n}"), "", "A play.\nAnd another.", 0)));
    assert!(w.says("Exam \u{b7} p299") && !w.says("Exam \u{b7} p200"), "it follows the newest: {:?}", w.said());
    wheel(&mut w, "scroll:dialog:ai:writing", -200.0);
    let left = w.said();
    assert!(!w.says("Exam \u{b7} p299"));
    w.settled();
    assert_eq!(w.said(), left, "while nothing is written it stays");
    monitor(&mut w, &|m| m.note("guide", "guide", "Newest", "Words.", 0));
    assert!(w.says("Newest"), "and goes on with what is");
    assert_eq!(w.drags("Words.").as_deref(), Some("Words."), "what is written is picked out by dragging");
    monitor(&mut w, &|m| m.reads("A short page", "Four words are here.", "ch. 4", 0));
    assert_eq!(w.drags("Four words are here.").as_deref(), Some("Four words are here."), "and what is read");
    monitor(&mut w, &|m| m.reads("A long page", &"Words of a page. ".repeat(3_000), "ch. 4", 0));
    let at = |w: &Window| w.hands.page.scroll("scroll:dialog:ai:reading").expect("a page");
    assert_eq!(at(&w).0, 0);
    wheel(&mut w, "scroll:dialog:ai:reading", 20.0);
    assert!(at(&w).0 > 200);
    monitor(&mut w, &|m| m.reads("Another", &"Other words here. ".repeat(3_000), "ch. 5", 0));
    w.settled();
    assert_eq!(at(&w).0, 0, "a new page is read from its top");
    let time = w.hands.clock;
    assert_eq!(w.hands.shell.wakes(&w.hands.app, time).filter(|at| *at <= time + 1_000), None, "it asks for no frames");
    w.click("ai:monitor:close");
    assert!(!w.has("ai:monitor:close") && w.has("ai:course:watch"));
    w.click("ai:course:watch");
    assert!(w.says("Another") && w.says("Newest"), "it still tells the truth");
}

/// B843, as Present's card picker does.
#[test]
fn a_replay_is_looked_for_over_the_keyboard_of_a_phone_lying_down() {
    let (mut w, _) = shown("replays", DESK);
    until(&mut w, |w| w.has("ai:replays:row:100-0001"));
    w.hands.low("ai:replays:find", Some("ai:replays:close"));
}

/// Its turns had no height, and what is done with it was out of sight.
#[test]
fn a_replay_is_read_and_played_from_on_a_phone_held_either_way() {
    let lying = (Form::Phone { tall: false }, (800, 360));
    let upright = (Form::Phone { tall: true }, (360, 740));
    for ((form, size), letters) in [lying, upright].into_iter().flat_map(|at| [(at, 1.0), (at, 1.3)]) {
        let (mut w, _) = shown("replays", DESK);
        until(&mut w, |w| w.has("ai:replays:row:100-0001"));
        w.click("ai:replays:row:100-0001");
        until(&mut w, |w| w.has("ai:replays:game:1"));
        for name in ["ai:replays:game:2", "ai:replays:play", "ai:replays:browse", "ai:replays:close"] {
            w.hands.brings(form, size, letters, name);
        }
        let turns = w.hands.page.whole("scroll:dialog:ai:turns").expect("its turns");
        assert!(turns[3] - turns[1] >= 60.0, "{size:?} at {letters}: {turns:?}");
    }
}

#[test]
fn a_replay_is_found_and_read_a_turn_at_a_time() {
    let (mut w, _) = shown("replays", DESK);
    until(&mut w, |w| w.has("ai:replays:row:100-0001"));
    assert!(w.says("Every DuelingBook replay kept on this device: 3. Read here, never from DuelingBook again."));
    assert!(w.says("2 games \u{b7} Lanterns from the beginning \u{b7} replay 1, ch. 1 \u{b7} noted"));
    assert!(
        w.says("1 game \u{b7} added \u{b7} locals")
            && w.mentions("replay 2, ch. 2 \u{b7} read \u{b7} held out for Ai's exam")
    );
    w.click("ai:replays:row:100-0001");
    until(&mut w, |w| w.has("ai:replays:game:1"));
    assert!(
        w.mentions("Game 1: Robin won (Robin went first) \u{b7} Game 2: result not recorded (Noor went first)"),
        "{:?}",
        w.said()
    );
    assert!(w.says("Robin played most: Made-up Kettle \u{d7}2, Made-up Lantern"));
    assert!(w.says("Turn 1 \u{b7} Robin") && w.says("Noor: \u{201c}Nothing on that.\u{201d}"));
    let said = "Noor: \u{201c}Nothing on that.\u{201d}";
    assert_eq!(w.drags(said).as_deref(), Some(said));
    w.is_set(&[("tm", "Robin vs Noor"), ("tm", "Game 1")]);
    w.click("ai:replays:game:2");
    assert!(w.says("Turn 1 \u{b7} Noor") && w.says("Play game 2 on the table"));
    w.click("ai:replays:notes");
    assert!(w.says("- Robin holds the kettle until the heron is out.") && !w.says("Turn 1 \u{b7} Noor"));
    assert!(
        w.drags("- Robin holds the kettle until the heron is out.").is_some_and(|words| words.starts_with("- Robin"))
    );
    assert_eq!(w.why_not("ai:replays:play").as_deref(), Some("Choose a game where cards were played"));
    w.click("ai:replays:browse");
    assert_eq!(w.asked(), [Ask::Browse("https://www.duelingbook.com/replay?id=100-0001".into())]);
    w.click("ai:replays:row:100-0002");
    until(&mut w, |w| w.has("ai:replays:game:1"));
    let why = "Held out for Ai's exam: read it here, but it is not put on the table";
    assert_eq!(w.why_not("ai:replays:play").as_deref(), Some(why));
    assert!(!w.has("ai:replays:notes") && !w.has("ai:replays:remove"));
    w.click("ai:replays:find");
    w.typed("heron noor");
    until(&mut w, |w| !w.has("ai:replays:row:100-0002"));
    assert!(w.has("ai:replays:row:100-0001") && !w.has("ai:replays:row:200-0001"), "by a card and a player");
    assert!(w.has("ai:replays:game:1"), "the one being read stays");
}

#[test]
fn a_replay_is_put_on_the_duel_page_and_not_kept() {
    let (mut w, _) = shown("replays", DESK);
    until(&mut w, |w| w.has("ai:replays:row:100-0001"));
    w.click("ai:replays:row:100-0001");
    until(&mut w, |w| w.has("ai:replays:play"));
    w.click("ai:replays:play");
    until(&mut w, |w| w.hands.shell.page() == PageId::Duel);
    assert!(!w.has("ai:replays:close"), "the library has made way");
    w.settled();
    assert!(w.mentions("Playing Robin vs Noor"), "{:?}", w.said());
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert_eq!(root.files("duel/replays").unwrap_or_default(), Vec::<String>::new());
}

#[test]
fn a_replay_is_added_by_its_address_and_only_an_added_one_is_taken_out() {
    let (mut w, _) = shown("replays", DESK);
    until(&mut w, |w| w.has("ai:replays:row:200-0001"));
    assert_eq!(w.why_not("ai:replays:add").as_deref(), Some("Paste a replay's address first"));
    let add = |w: &mut Window, words: &str| {
        w.click("ai:replays:address");
        w.typed(words);
        w.key("enter");
        w.hands.lay_out();
    };
    add(&mut w, "https://guides.example.com/lanterns");
    assert!(w.says("That is not a DuelingBook replay's address."));
    add(&mut w, "https://www.duelingbook.com/replay?id=200-0001");
    assert!(w.says("Already in the library: Noor vs Sasha."));
    add(&mut w, "https://www.duelingbook.com/replay?id=300-0001");
    assert!(w.says("no browser here"), "{:?}", w.said());
    w.hands.app.with(|studies: &mut Studies, _| studies.running = true);
    w.hands.lay_out();
    assert_eq!(
        w.why_not("ai:replays:add").as_deref(),
        Some("A course is being studied in the browser: pause it first")
    );
    w.click("ai:replays:row:200-0001");
    until(&mut w, |w| w.mentions("This replay could not be read"));
    assert!(!w.says("Reading it\u{2026}"), "Kotlin reads one whose words are gone for good; here it is said");
    write(&w, "ai/replays/200-0001.json", &sent());
    w.click("ai:replays:row:100-0001");
    until(&mut w, |w| w.has("ai:replays:game:1"));
    w.click("ai:replays:row:200-0001");
    until(&mut w, |w| w.has("ai:replays:remove"));
    w.click("ai:replays:remove");
    until(&mut w, |w| !w.has("ai:replays:row:200-0001"));
    let root = w.hands.app.folder.as_ref().expect("a folder");
    assert!(root.read("ai/replays/200-0001.json").is_err() && !w.has("ai:replays:game:1"));
}

#[test]
fn a_list_of_replays_that_does_not_read_is_left_as_it_is() {
    let (mut w, _) = shown("replays", DESK);
    write(&w, "ai/replays/200-0001.json", &sent());
    until(&mut w, |w| w.has("ai:replays:row:200-0001"));
    w.click("ai:replays:row:200-0001");
    until(&mut w, |w| w.has("ai:replays:remove"));
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let whole = root.read("ai/replays/library.json").expect("the list");
    let mut spoilt = whole.clone();
    spoilt[10] = 0xff;
    let torn = whole[..whole.len() / 2].to_vec();
    for bytes in [spoilt, torn] {
        let root = w.hands.app.folder.as_ref().expect("a folder");
        root.write("ai/replays/library.json", &bytes).expect("kept");
        w.click("ai:replays:remove");
        w.settled();
        assert!(w.mentions("That replay could not be taken out") && w.mentions("it is left as it is"));
        let root = w.hands.app.folder.as_ref().expect("a folder");
        assert_eq!(root.read("ai/replays/library.json").expect("the list"), bytes, "nothing is written over it");
        assert!(root.read("ai/replays/200-0001.json").is_ok(), "and the replay itself stays");
    }
}

/// The first replay's document, to stand for another's.
fn sent() -> String {
    file("replays")["files"]["ai/courses/lanterns/replays/1.json"].as_str().expect("a replay").to_string()
}

fn write(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("kept");
}

#[test]
fn a_course_whose_deck_is_gone_is_pointed_at_the_open_one_by_a_press() {
    let (mut w, _) = open((Form::Desk, (1920, 2000), 1.0));
    let text = file("course")["files"]["ai/courses/lanterns/course.json"]
        .as_str()
        .expect("a course")
        .replace("<deck>", "gone");
    write(&w, "ai/courses/lanterns/course.json", &text);
    courses(&mut w.hands.app);
    let asked = |w: &mut Window| {
        hands::teach(&mut w.hands.app, None);
        w.settled();
        w.settled();
        w.click("ai:tune:way:course");
    };
    asked(&mut w);
    assert!(w.says("Lanterns from the beginning \u{b7} was for \u{201c}deck\u{201d}"), "{:?}", w.said());
    assert_eq!(w.why_not("ai:tune:point:lanterns").as_deref(), Some("Save this deck to your library first"));
    w.click("ai:tune:cancel");
    library::save_builder(&mut w.hands.app).expect("saved");
    asked(&mut w);
    assert_eq!(read(&w), text.as_bytes(), "nothing is done by itself");
    w.click("ai:tune:point:lanterns");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    assert!(String::from_utf8(read(&w)).expect("words").contains(&deck));
    assert!(!w.has("ai:tune:point:lanterns"), "it has a deck again");
    w.click("ai:tune:replays");
    assert!(w.says("Replays") && w.has("ai:replays:close"));
}

/// Neither the panel's first frame nor the library waits for the files: both show the courses once they are read.
#[test]
fn the_courses_come_in_once_they_are_read() {
    let (mut w, _) = window((Form::Desk, (1920, 1080), 1.0));
    let course = file("course")["files"]["ai/courses/lanterns/course.json"].as_str().expect("a course").to_string();
    write(&w, "ai/courses/lanterns/course.json", &course);
    common::studies::given(&mut w);
    study::goes_with_ai(&mut w.hands.app);
    hands::set_open(&mut w.hands.app, true);
    replays::open(&mut w.hands.app);
    let known = |w: &Window| w.hands.app.held::<Studies>().map(|s| (s.being_read(), s.courses().len()));
    assert_eq!(known(&w), Some((true, 0)), "nothing is read in the frame that asks");
    for _ in 0..30_000 {
        if known(&w) == Some((false, 1)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
        w.settled();
    }
    assert_eq!(known(&w), Some((false, 1)));
    let current = |w: &Window| w.hands.app.held::<Studies>().is_some_and(|s| s.current.is_some());
    assert!(current(&w), "the one to go on with is on screen");
}

/// B1900: what is written down of a course for hours could be read by Ai and by nobody else.
#[test]
fn a_courses_notes_are_read_a_chapter_at_a_time() {
    let (mut w, _) = shown("course-notes", DESK);
    until(&mut w, |w| w.says("The plan"));
    assert!(w.says("Lanterns from the beginning") && w.says("What the deck is for"));
    let of = "Ai's notes on chapter 1 of \u{201c}Lanterns from the beginning\u{201d} by Robin, last written on 22 December 2026.";
    assert!(w.says(of) && w.says("https://guides.example.com/lanterns/1"), "{:?}", w.said());
    // What is not there yet is said, and is nothing to press.
    assert!(w.says("Read, no notes yet") && w.says("Not read yet"));
    assert!(w.has("ai:notes:row:2") && !w.has("ai:notes:row:3") && !w.has("ai:notes:row:4"));
    assert_eq!(w.why_not("ai:notes:before").as_deref(), Some("These are the first notes"));
    let line = "Light the lantern before anything is shown.";
    assert_eq!(w.drags(line).as_deref(), Some(line), "what is read is picked out by dragging");

    w.click("ai:notes:open");
    assert_eq!(w.asked(), [Ask::Browse("https://guides.example.com/lanterns/1".into())]);
    w.click("ai:notes:after");
    until(&mut w, |w| w.mentions("The heron goes back for the kettle"));
    assert!(w.says("One lantern, step by step") && !w.says("The plan"));
    assert_eq!(w.why_not("ai:notes:after").as_deref(), Some("There are no notes after these"));
    w.click("ai:notes:row:1");
    until(&mut w, |w| w.says("The plan"));
    w.click("ai:notes:close");
    assert!(!w.has("ai:notes:close"));

    // From the strip of the course, and from where a course is begun.
    w.click("ai:course:notes");
    until(&mut w, |w| w.says("The plan"));
    w.click("ai:notes:close");
}

#[test]
fn notes_are_read_on_a_phone_in_the_place_of_their_contents() {
    let (mut w, _) = shown("course-notes", (Form::Phone { tall: true }, (1080, 2400), 2.625));
    until(&mut w, |w| w.has("ai:notes:row:1"));
    assert!(!w.says("The plan") && !w.has("ai:notes:contents") && !w.has("ai:notes:after"));
    w.tap("ai:notes:row:1");
    until(&mut w, |w| w.says("The plan"));
    assert!(!w.has("ai:notes:row:1"));
    w.tap("ai:notes:contents");
    assert!(w.has("ai:notes:row:1") && !w.says("The plan"));
    w.tap("ai:notes:row:2");
    until(&mut w, |w| w.mentions("The heron goes back for the kettle"));
    // Back leads to the contents first, and then out.
    w.key("escape");
    assert!(w.has("ai:notes:row:1") && w.has("ai:notes:close"));
    w.key("escape");
    assert!(!w.has("ai:notes:close"));
}

#[test]
fn a_courses_notes_have_room_to_be_read_on_a_phone_held_either_way() {
    let lying = (Form::Phone { tall: false }, (800, 360));
    let upright = (Form::Phone { tall: true }, (360, 740));
    for ((form, size), letters) in [lying, upright].into_iter().flat_map(|at| [(at, 1.0), (at, 1.3)]) {
        let (mut w, _) = shown("course-notes", DESK);
        until(&mut w, |w| w.says("The plan"));
        w.click("ai:notes:row:1");
        for name in ["ai:notes:after", "ai:notes:close"] {
            w.hands.brings(form, size, letters, name);
        }
        let page = w.hands.page.whole("scroll:dialog:ai:notes-page").expect("its page");
        assert!(page[3] - page[1] >= 100.0, "{size:?} at {letters}: {page:?}");
    }
}

/// Notes that are on another computer, or do not read, are said to be; and so is that no course was studied here at all.
#[test]
fn notes_that_are_not_here_are_said_to_be_elsewhere() {
    let mut talk = file("course-notes");
    talk["files"].as_object_mut().expect("files").remove("ai/courses/lanterns/notes/1.md");
    let (mut w, _) = showing(&talk, DESK);
    until(&mut w, |w| w.says("These notes are on the computer that studied this course."));
    assert!(w.mentions("Ai's notes on chapter 1") && !w.mentions("last written"));
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/courses/lanterns/notes/1.md").expect("what does not read as a file");
    w.click("ai:notes:row:1");
    until(&mut w, |w| w.mentions("These notes could not be read just now."));

    let (mut w, _) = window(DESK);
    notes::open(&mut w.hands.app, None);
    w.settled();
    assert!(
        w.mentions("No course has been studied on this device. Notes stay on the computer that studied the course.")
    );
}

/// A study writes on while its notes are read: what it has written since is there, and the reader stays where they are.
#[test]
fn notes_grow_as_the_study_goes_on() {
    let (mut w, _) = shown("course-notes", DESK);
    until(&mut w, |w| w.says("The plan"));
    let root = w.hands.app.folder.clone().expect("a folder");
    root.write("ai/courses/lanterns/notes/1.md", b"- Something written since.\n").expect("kept");
    w.hands.app.with(|studies: &mut Studies, _| {
        let mut now = studies.courses()[0].clone();
        now.updated_at += 1;
        now.chapters[2].noted_through = 1;
        studies.current = Some(now);
    });
    until(&mut w, |w| w.says("Something written since."));
    assert!(w.says("Notes on part of it so far") && w.has("ai:notes:row:3"));
}
