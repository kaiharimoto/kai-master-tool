//! Ai's brain opened as a person opens it: its files read and edited, what is typed kept as it was typed beside what Ai wrote
//! meanwhile, what it knows of a deck, and everything forgotten.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai::{ai, window};
use common::place::held as held_by_another;
use common::window::Window;
use neue_core::ai::crew::crew_review;
use neue_core::ai::crew::schedules;
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::memory::read_from;
use neue_core::ai::memory::remembered::{self, Marks};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_profile::DataRoot;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (945, 2100), 2.625);

const YOU: &str = "# About you\n\n- [Goals] Wants to win a local\n- Plays on Fridays\n";

fn root(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().expect("a folder")
}

fn put(w: &Window, path: &str, text: &str) {
    let (root, path) = (root(w), format!("ai/{path}"));
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(&path, text.as_bytes()).expect("written");
}

fn get(w: &Window, path: &str) -> String {
    String::from_utf8(root(w).read(&format!("ai/{path}")).expect("read")).expect("words")
}

/// The brain open on `path`, read.
fn open(at: (Form, (i32, i32), f32), files: &[(&str, &str)], path: &str) -> Window {
    let (mut w, _) = window(at);
    for (path, text) in files {
        put(&w, path, text);
    }
    hands::open_brain(&mut w.hands.app, path);
    read(&mut w);
    w
}

fn read(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if !w.says("Reading\u{2026}") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it is still being read");
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    read(w);
}

/// The row of the file called `name`.
fn file(w: &Window, name: &str) -> String {
    let presses = w.hands.page.presses();
    let rows = presses.iter().filter(|(press, _)| press.name.starts_with("ai:memory:file:"));
    // It is called what its words say.
    let said = w.hands.page.readings();
    let says = |at: [f32; 4]| {
        let within = |r: &[f32; 4]| at[0] <= r[0] && at[1] <= r[1] && r[2] <= at[2] && r[3] <= at[3];
        said.iter().any(|r| r.value == name && within(&r.exact))
    };
    let mut rows = rows.filter(|(_, at)| says(*at));
    let found = rows.next().map(|(press, _)| press.name.clone());
    found.unwrap_or_else(|| panic!("no file called {name}: {:?}", w.said()))
}

fn edit(w: &mut Window, words: &str) {
    press(w, "ai:memory:edit");
    w.hands.dispatch(Input::Query(words));
    w.settled();
}

#[test]
fn its_files_stand_by_what_they_are_and_the_one_open_reads_as_a_document() {
    let mut w = open(
        DESK,
        &[
            ("USER.md", YOU),
            ("webs/w1.md", "- A web's note\n"),
            ("skills/tune-siding/SKILL.md", "---\nname: tune-siding\ndescription: Tunes it\n---\nLook first.\n"),
            ("skills/empty/notes.txt", "nothing"),
        ],
        "USER.md",
    );
    for group in ["Who it is", "You", "Its own notes", "Webs", "Skills it wrote"] {
        assert!(w.says(group), "{group}: {:?}", w.said());
    }
    assert!(!w.says("Deck guides") && !w.says("empty"), "nothing is said of what is not there");
    assert!(w.says("USER.md \u{b7} 0% full") && w.says("Plays on Fridays"), "{:?}", w.said());
    let voice = file(&w, "Voice");
    press(&mut w, &voice);
    // The voice it has until one is written.
    assert!(w.mentions("the dueling partner who lives inside this deck builder"), "{:?}", w.said());
    let notes = file(&w, "Its own notes");
    press(&mut w, &notes);
    assert!(w.mentions("Empty: Ai writes here as it learns"));
    let skill = file(&w, "tune-siding");
    press(&mut w, &skill);
    assert!(w.mentions("Look first."));
}

/// What Ai wrote by itself after a chat says so under its entry for as long as it stands, with its own way back; what it took out can be
/// put back; and what the person wrote themselves, or changed since, is marked by nothing.
#[test]
fn what_ai_wrote_by_itself_after_a_chat_is_found_later_and_taken_back() {
    let change = |added: &[&str], removed: &[&str]| MemoryChange {
        path: "USER.md".into(),
        added: added.iter().map(ToString::to_string).collect(),
        removed: removed.iter().map(ToString::to_string).collect(),
    };
    let day = 86_400_000;
    let wrote = [
        change(&["Plays on Fridays"], &["Plays on Mondays"]),
        change(&["Likes made-up lamps"], &[]),
        change(&[], &["Owns two sleeves"]),
        change(&["[Goals] Wants to win"], &[]),
    ];
    let marks = wrote.iter().zip(0..).map(|(change, n)| remembered::of(change, "one", (20_000 + n) * day)).collect();
    let marks = remembered::write(&Marks { marks }).expect("written");
    let files = [("USER.md", format!("{YOU}- Likes made-up lamps\n")), ("remembered/USER.json", marks)];
    let files = files.each_ref().map(|(path, text)| (*path, text.as_str()));
    let mut w = open(DESK, &files, "USER.md");
    for line in [
        "From a chat on 2024-10-04, in the place of \u{201c}Plays on Mondays\u{201d}",
        "From a chat on 2024-10-05",
        "Taken out after a chat on 2024-10-06: \u{201c}Owns two sleeves\u{201d}",
    ] {
        assert!(w.says(line), "{line}: {:?}", w.said());
    }
    assert!(!w.mentions("2024-10-07"), "changed since, it is the person's");
    // Beside its entry, not at the end.
    let at = |w: &Window, words: &str| {
        let said = w.hands.page.readings();
        said.iter().find(|r| r.value == words).map_or_else(|| panic!("{words}: {:?}", w.said()), |r| r.exact[1])
    };
    let lamps = at(&w, "Likes made-up lamps");
    assert!(at(&w, "Plays on Fridays") < lamps && at(&w, "From a chat on 2024-10-05") > lamps);
    press(&mut w, "ai:memory:unmark:0");
    assert_eq!(
        get(&w, "USER.md"),
        "# About you\n\n- [Goals] Wants to win a local\n- Likes made-up lamps\n- Plays on Mondays\n"
    );
    assert!(!w.mentions("2024-10-04") && w.says("From a chat on 2024-10-05"), "{:?}", w.said());
    press(&mut w, "ai:memory:unmark:1");
    assert!(get(&w, "USER.md").ends_with("- Owns two sleeves\n"), "{}", get(&w, "USER.md"));
    assert!(!w.mentions("Taken out"));
    // Put back and deleted by hand later, it went by the person's own hand.
    let text = get(&w, "USER.md").replace("- Owns two sleeves\n", "");
    put(&w, "USER.md", &text);
    hands::open_brain(&mut w.hands.app, "USER.md");
    read(&mut w);
    assert!(!w.mentions("Taken out"), "{:?}", w.said());
}

/// What was taken out is told of until the person says that it is well so, and its words go with that.
#[test]
fn what_ai_took_out_can_be_left_out() {
    let gone = MemoryChange { path: "USER.md".into(), added: Vec::new(), removed: vec!["Owns two sleeves".into()] };
    let marks = Marks::default().with(remembered::of(&gone, "one", 86_400_000 * 20_000));
    let marks = remembered::write(&marks).expect("written");
    let mut w = open(PHONE, &[("USER.md", YOU), ("remembered/USER.json", &marks)], "USER.md");
    assert!(w.mentions("Taken out after a chat on 2024-10-04"), "{:?}", w.said());
    press(&mut w, "ai:memory:let-be:0");
    assert!(!w.mentions("Taken out") && get(&w, "USER.md") == YOU, "{:?}", w.said());
    assert!(!get(&w, "remembered/USER.json").contains("sleeves"));
}

/// B843, as every dialog that scrolls itself does.
#[test]
fn a_file_is_edited_over_the_keyboard_of_a_phone_lying_down() {
    let mut w = open(DESK, &[("USER.md", YOU)], "USER.md");
    press(&mut w, "ai:memory:edit");
    w.hands.low("ai:memory:text", Some("ai:memory:save"));
}

#[test]
fn a_file_says_it_opens_unless_it_is_the_one_open() {
    let w = open(DESK, &[("USER.md", YOU), ("MEMORY.md", "- a\n")], "USER.md");
    let caption = |name: &str| {
        let row = file(&w, name);
        let all = w.hands.page.presses();
        all.into_iter().find(|(press, _)| press.name == row).and_then(|(press, _)| press.caption.clone())
    };
    assert_eq!((caption("About you (your profile)"), caption("Its own notes").as_deref()), (None, Some("Open")));
}

#[test]
fn what_is_typed_is_kept_as_it_was_typed_and_what_ai_wrote_meanwhile_stays() {
    let mut w = open(DESK, &[("USER.md", YOU)], "USER.md");
    assert_eq!(w.why_not("ai:memory:save").as_deref(), Some("Nothing changed"));
    edit(&mut w, "# About you\n\n- Plays on Fridays\n- hates   LOSING ,truly\n");
    assert_eq!(w.why_not("ai:memory:save"), None);
    // Ai adds an entry while it is being written.
    put(&w, "USER.md", &format!("{YOU}- Owns two sleeves\n"));
    press(&mut w, "ai:memory:save");
    assert_eq!(get(&w, "USER.md"), "# About you\n\n- Plays on Fridays\n- Owns two sleeves\n- hates   LOSING ,truly\n");
    // What the person wrote is theirs: of what stood there before it alone nobody knows where it comes from.
    let marks = read_from::read(Some(&get(&w, "read/USER.json"))).expect("they read");
    let place = ("USER.md", crew_review::MEMORY);
    let stood = read_from::begun(place, Some("- Plays on Fridays\n- Owns two sleeves\n"));
    assert!(stood.old.iter().all(|print| marks.old.contains(print)) && !stood.old.is_empty(), "{marks:?}");
    let theirs = read_from::begun(place, Some("- hates   LOSING ,truly\n"));
    assert!(!marks.old.contains(&theirs.old[0]), "{marks:?}");
    assert!(w.has("ai:memory:text") && w.why_not("ai:memory:save").is_some(), "it is still being edited");
}

#[test]
fn nothing_typed_is_lost_to_another_file_to_reading_or_to_esc() {
    let mut w = open(DESK, &[("USER.md", YOU)], "USER.md");
    edit(&mut w, "- One\n");
    let notes = file(&w, "Its own notes");
    press(&mut w, &notes);
    assert_eq!(get(&w, "USER.md"), "- One\n");
    edit(&mut w, "- Two\n");
    press(&mut w, "ai:memory:read");
    assert_eq!(get(&w, "MEMORY.md"), "- Two\n", "a file is made where there was none");
    assert!(w.says("Two") && w.says("MEMORY.md \u{b7} 1 entry \u{b7} 3 characters \u{b7} no cap"), "{:?}", w.said());
    edit(&mut w, "- Three\n");
    w.key("escape");
    w.settled();
    assert!(!w.has("ai:memory:close"));
    assert_eq!(get(&w, "MEMORY.md"), "- Three\n");
}

/// A way out of the brain, by what a person would call it.
type Way = (&'static str, fn(&mut Window));

/// A phone ends an app that is out of sight and says nothing, so nothing of Ai's memory is closed first.
#[test]
fn what_is_typed_is_saved_as_the_app_goes_out_of_sight_and_goes_on_from_there() {
    let mut w = open(PHONE, &[("USER.md", YOU)], "USER.md");
    edit(&mut w, "- Plays on Sundays\n");
    w.hands.app.out_of_sight();
    assert!(get(&w, "USER.md").contains("Plays on Sundays"), "{}", get(&w, "USER.md"));
    read(&mut w);
    edit(&mut w, "- Plays on Mondays\n");
    w.hands.app.out_of_sight();
    let kept = get(&w, "USER.md");
    assert!(kept.contains("Mondays") && !kept.contains("Sundays"), "{kept}");
}

#[test]
fn words_that_cannot_be_saved_stop_whoever_leaves_them_once() {
    let ways: [Way; 3] = [
        ("Close", |w| press(w, "ai:memory:close")),
        ("Esc", |w| {
            w.key("escape");
            w.settled();
        }),
        ("another file", |w| {
            let other = file(w, "Voice");
            press(w, &other);
        }),
    ];
    for (way, leave) in ways {
        let mut w = open(DESK, &[("USER.md", YOU), ("SOUL.md", "- a\n")], "USER.md");
        edit(&mut w, "- Mine\n");
        // Something wrote over it meanwhile what is no text, and nothing is put in its place.
        root(&w).write("ai/USER.md", &[0xff, 0xfe, 0x00]).expect("written");
        leave(&mut w);
        assert!(w.says("- Mine") || w.mentions("- Mine"), "{way}: they are still there: {:?}", w.said());
        assert!(w.mentions("was not saved"), "{way}: {:?}", w.said());
        // More of it typed, it is stopped again.
        press(&mut w, "ai:memory:text");
        w.hands.dispatch(Input::Query("- Mine, still\n"));
        w.settled();
        leave(&mut w);
        assert!(w.mentions("- Mine, still"), "{way}: {:?}", w.said());
        leave(&mut w);
        assert!(!w.mentions("- Mine, still"), "{way}: and the second time they are let go: {:?}", w.said());
        assert_eq!(root(&w).read("ai/USER.md").expect("there"), [0xff, 0xfe, 0x00], "{way}");
    }
}

#[test]
fn words_let_go_are_on_no_other_page_and_are_not_written_later() {
    let entry = |n: usize| format!("- entry {n} {}\n", ["word"; 60].join(" "));
    let all = (1..=450).map(entry).collect::<Vec<_>>().concat();
    let mut w = open(DESK, &[("MEMORY.md", &all)], "MEMORY.md");
    edit(&mut w, "- Mine\n");
    root(&w).write("ai/MEMORY.md", &[0xff, 0xfe, 0x00]).expect("written");
    press(&mut w, "ai:memory:after");
    assert!(w.mentions("- Mine") && w.says("Entries 1\u{2013}200 of 450"), "stopped once");
    press(&mut w, "ai:memory:after");
    assert!(w.says("Entries 201\u{2013}400 of 450") && !w.mentions("- Mine") && w.mentions("entry 201 "));
    // The file reads again: what was let go is let go.
    put(&w, "MEMORY.md", "- Theirs\n");
    press(&mut w, "ai:memory:close");
    assert_eq!(get(&w, "MEMORY.md"), "- Theirs\n");
}

#[test]
fn a_file_that_does_not_read_is_said_and_never_written_over() {
    let (mut w, _) = window(DESK);
    put(&w, "USER.md", "");
    let bytes = [0xff, 0xfe, 0x2d];
    root(&w).write("ai/USER.md", &bytes).expect("written");
    hands::look_into(&mut w.hands.app);
    read(&mut w);
    assert!(w.mentions("This file cannot be read, and nothing is written over it"), "{:?}", w.said());
    press(&mut w, "ai:memory:edit");
    assert!(!w.has("ai:memory:text") && w.why_not("ai:memory:save").is_some());
    press(&mut w, "ai:memory:close");
    assert_eq!(root(&w).read("ai/USER.md").expect("read"), bytes);
}

#[test]
fn a_very_large_file_is_edited_a_page_of_entries_at_a_time_and_read_whole() {
    let entry = |n: usize| format!("- entry {n} {}\n", ["word"; 60].join(" "));
    let all = (1..=450).map(entry).collect::<Vec<_>>().concat();
    let mut w = open(DESK, &[("MEMORY.md", &format!("# Notes\n\n{all}"))], "MEMORY.md");
    assert!(w.mentions("450 entries \u{b7}") && w.mentions("entry 1 "));
    // Only what is in sight is made; the wheel brings the rest.
    assert!(!w.mentions("entry 60 "));
    let wheel = |w: &mut Window, notches| {
        w.point((1_300.0, 600.0));
        let wheel = Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 };
        w.hands.dispatch(Input::Wheel(wheel));
        w.settled();
    };
    wheel(&mut w, 4_000.0);
    assert!(w.mentions("entry 450 ") && !w.mentions("entry 1 "));
    press(&mut w, "ai:memory:edit");
    assert!(w.says("Entries 1\u{2013}200 of 450"), "{:?}", w.said().len());
    assert!(w.why_not("ai:memory:before").is_some());
    press(&mut w, "ai:memory:after");
    press(&mut w, "ai:memory:after");
    assert!(w.says("Entries 401\u{2013}450 of 450") && w.why_not("ai:memory:after").is_some());
    // One between two others leaves every entry of theirs.
    press(&mut w, "ai:memory:before");
    press(&mut w, "ai:memory:text");
    w.hands.dispatch(Input::Query("- the page between\n"));
    press(&mut w, "ai:memory:save");
    let of = |from: usize, to: usize| (from..=to).map(entry).collect::<Vec<_>>().concat();
    assert_eq!(get(&w, "MEMORY.md"), format!("# Notes\n\n{}- the page between\n{}", of(1, 200), of(401, 450)));
    put(&w, "MEMORY.md", &format!("# Notes\n\n{all}"));
    press(&mut w, "ai:memory:close");
    hands::open_brain(&mut w.hands.app, "MEMORY.md");
    read(&mut w);
    press(&mut w, "ai:memory:edit");
    press(&mut w, "ai:memory:after");
    press(&mut w, "ai:memory:after");
    press(&mut w, "ai:memory:text");
    w.hands.dispatch(Input::Query("- the last page\n"));
    press(&mut w, "ai:memory:save");
    let kept = (1..=400).map(entry).collect::<Vec<_>>().concat();
    assert_eq!(get(&w, "MEMORY.md"), format!("# Notes\n\n{kept}- the last page\n"));
    // Turned back, what was typed on the page left is kept first, and once it is saved the field has the keys no longer.
    w.typed("never");
    w.settled();
    assert_eq!(w.why_not("ai:memory:save").as_deref(), Some("Nothing changed"));
    press(&mut w, "ai:memory:text");
    w.hands.dispatch(Input::Query("- the last page, mended\n"));
    press(&mut w, "ai:memory:before");
    assert!(w.says("Entries 201\u{2013}400 of 401"), "{:?}", w.said().len());
    assert_eq!(get(&w, "MEMORY.md"), format!("# Notes\n\n{kept}- the last page, mended\n"));
}

#[test]
fn a_deck_s_notes_and_the_profile_open_as_documents_with_what_was_typed_kept() {
    for (path, title) in [("guides/d1.md", "plays"), ("USER.md", "What Ai knows about you")] {
        let mut w = open(DESK, &[(path, "- Goals: One thing\n")], path);
        edit(&mut w, "- Goals: Another thing\n");
        press(&mut w, "ai:memory:document");
        assert!(!w.has("ai:memory:close") && w.mentions(title), "{path}: {:?}", w.said());
        assert_eq!(get(&w, path), "- Goals: Another thing\n");
    }
}

#[test]
fn an_entry_says_why_it_stands_as_it_does_and_whose_word_it_is() {
    let check = r#""check":{"tool":"goldfish","at":1,"deck":"another"}"#;
    let one = format!(r#"{{"id":"a","kind":"PRINCIPLE","title":"Open on the lamp",{check}}}"#);
    let book = format!(r#"{{"deckId":"d1","entries":[{one}]}}"#);
    let (mut w, _) = window(DESK);
    w.hands.app.builder.deck_id = Some("d1".into());
    w.hands.app.builder.dirty = false;
    put(&w, "playbooks/d1.json", &book);
    let why = "checked on another version of the deck";
    let mut stands = |dirty: bool| {
        w.hands.app.builder.dirty = dirty;
        hands::open_brain(&mut w.hands.app, "brain/d1");
        read(&mut w);
        assert!(w.says("Open on the lamp"), "{:?}", w.said());
        let said: Vec<String> = w.said().into_iter().filter(|said| said.contains("playbook \u{b7} ")).collect();
        w.key("escape");
        said
    };
    let kept = stands(false);
    assert!(kept[0].contains(why) && kept[0].ends_with("'s word"), "{kept:?}");
    // Changed and not kept, nobody can say which version of the deck it is.
    let changed = stands(true);
    assert!(!changed[0].contains(why), "{changed:?}");
}

#[test]
fn the_line_the_caret_is_on_stays_in_sight_and_the_wheel_moves_it_away() {
    let lines = (0..80).map(|n| format!("- line {n}\n")).collect::<Vec<_>>().concat();
    let mut w = open(DESK, &[("USER.md", &lines)], "USER.md");
    press(&mut w, "ai:memory:edit");
    let down = |w: &Window| w.hands.page.scroll("scroll:dialog:memory:writing").expect("the words").0;
    let end = down(&w);
    assert!(end > 0, "it is written in from its end");
    for _ in 0..79 {
        w.key("up");
    }
    w.settled();
    assert!(down(&w) < 40, "{}", down(&w));
}

#[test]
fn what_it_knows_of_a_deck_is_each_entry_and_how_it_is_known() {
    let book = r#"{"deckId":"d1","entries":[{"id":"l1","kind":"LINE","title":"Open on the lamp"}]}"#;
    let mut w =
        open(DESK, &[("playbooks/d1.json", book), ("guides/d1.md", "- [Plan] Wins by turn three\n")], "USER.md");
    assert!(w.says("What it knows, checked") && w.says("Deck guides"));
    assert!(w.says("Deleted deck \u{b7} d1"), "{:?}", w.said());
    let known = file(&w, "Deleted deck \u{b7} d1");
    press(&mut w, &known);
    assert!(w.says("Open on the lamp") && w.mentions("Only checked is proven"), "{:?}", w.said());
    assert!(w.mentions("Wins by turn three"));
    assert!(!w.has("ai:memory:edit"), "it is worked out, never written");
}

#[test]
fn on_a_phone_the_files_stand_over_the_one_read_and_the_footer_is_on_screen() {
    let lines = (0..200).map(|n| format!("- line {n}\n")).collect::<Vec<_>>().concat();
    let mut w = open(PHONE, &[("USER.md", &lines)], "USER.md");
    let foot = |w: &Window| w.hands.page.press_at("ai:memory:close").expect("its foot")[3];
    assert!(foot(&w) <= 2_100.0, "{}", foot(&w));
    let list = w.hands.page.press_at("ai:memory:file:0").expect("a file");
    assert!(list[1] < w.hands.page.press_at("ai:memory:edit").expect("its head")[1]);
    w.tap("ai:memory:edit");
    w.settled();
    assert!(foot(&w) <= 2_100.0);
    w.key("escape");
    w.settled();
    assert!(!w.has("ai:memory:close"));
}

#[test]
fn everything_is_forgotten_only_when_asked_twice_and_the_connection_stays() {
    let files = [
        ("USER.md", YOU),
        ("SOUL.md", "# Ai\n"),
        ("guides/d1.md", "- a\n"),
        ("skills/x/SKILL.md", "y\n"),
        ("better/skills/x/1-a.json", "{}"),
    ];
    // What is no memory, no skill and no conversation of its own is not what was asked.
    let others = [("credentials.json", "a login"), ("schedules.json", "[]"), ("swarm/c1/campaign.json", "{}")];
    let (mut w, made) = common::ai::open(DESK);
    for (path, text) in others {
        put(&w, path, text);
    }
    // What sync put aside of Ai's own files goes with them, and of nobody else's.
    let aside = ["sync/kept/ai/SOUL (from Desk) 1a2b3c4d.md", "sync/kept/present/p (from Desk) 1a2b3c4d.json"];
    for path in aside {
        root(&w).create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
        root(&w).write(path, b"the other version").expect("written");
    }
    common::ai::show(&mut w, common::ai::long(1));
    common::ai::send(&mut w, "Go");
    for (path, text) in files {
        put(&w, path, text);
    }
    // Words lie half written beside their places too, as either app was ended; with nothing beside them, some (B1375).
    let halves =
        ["ai/.SOUL.md.tmp", "ai/.MEMORY.md.tmp", "ai/guides/.d1.md.0a1b2c3d.ahead.tmp", "ai/guides/.guide-12.tmp"];
    let halves = halves.into_iter().chain(["ai/guides/.d7.md.tmp", "ai/skills/x/SKILL.md.writing-1-2.tmp"]);
    let halves: Vec<_> = halves.map(|half| root(&w).file_path(half).expect("inside")).collect();
    let own = root(&w).file_path("ai/guides/my list.tmp").expect("inside");
    for half in halves.iter().chain([&own]) {
        std::fs::write(half, "words").expect("left");
    }
    let there = |w: &Window| files.iter().filter(|(path, _)| root(w).read(&format!("ai/{path}")).is_ok()).count();
    hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    assert!(w.mentions("the skills it wrote and every conversation will be deleted. Its connections stay."));
    press(&mut w, "ai:forget:cancel");
    assert_eq!(there(&w), 5);
    hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:forget:everything");
    assert_eq!((there(&w), w.hands.app.settings().ai.connections.len()), (0, 1));
    assert!(ai(&w).session().is_none() && w.says("Ai forgot everything"), "{:?}", w.said());
    assert_eq!(aside.map(|path| root(&w).read(path).is_ok()), [false, true]);
    assert_eq!(halves.iter().filter(|half| half.exists()).collect::<Vec<_>>(), Vec::<&std::path::PathBuf>::new());
    assert!(own.exists(), "nobody's half");
    assert_eq!(made.0.borrow().forgets, [1], "stopped, and then nothing of it is kept any more");
    for (path, text) in others {
        assert_eq!(get(&w, path), text, "{path}");
    }
}

/// A file the app does not touch, one somebody else holds, kept its whole folder from going, and nobody was told.
#[test]
fn one_file_that_stays_keeps_no_other_of_its_folder() {
    let (mut w, _) = window(DESK);
    let gone = ["sessions/a.json", "sessions/more/b.json", "skills/x/SKILL.md", "guides/d1.md"];
    for path in gone.into_iter().chain(["sessions/more/held.json"]) {
        put(&w, path, "words");
    }
    let held = root(&w).file_path("ai/sessions/more/held.json").expect("a path");
    let _open = held_by_another(&root(&w), "ai/sessions/more/held.json");
    hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:forget:everything");
    assert!(w.says("Ai forgot everything but one file, which would not go"), "{:?}", w.said());
    assert!(held.exists());
    for path in gone {
        assert!(!root(&w).file_path(&format!("ai/{path}")).expect("a path").exists(), "{path}");
    }
}

#[test]
fn forgetting_everything_takes_this_desk_s_schedules_out_of_the_shared_list_and_leaves_the_others() {
    let list = |of: &[(&str, &str)]| {
        let one = |(id, desk): &(&str, &str)| {
            format!(r#"{{"id":"{id}","brief":"b","profile":{{}},"everyMinutes":60,"desk":"{desk}"}}"#)
        };
        format!("[{}]", of.iter().map(one).collect::<Vec<_>>().join(","))
    };
    let forget = |w: &mut Window| {
        hands::ask_to_forget(&mut w.hands.app);
        w.settled();
        press(w, "ai:forget:everything");
    };
    let left =
        |w: &Window| schedules::read(Some(&get(w, "schedules.json"))).into_iter().map(|s| s.id).collect::<Vec<_>>();
    let (mut w, _) = window(DESK);
    put(&w, "schedules.json", &list(&[("a", "here"), ("b", "there"), ("c", "here")]));
    put(&w, "run/desk-id", "here\n");
    forget(&mut w);
    assert_eq!(left(&w), ["b"]);
    assert!(!root(&w).file_path("ai/run/desk-id").expect("a path").exists(), "the next id is a new one");
    // A desk that never had a schedule has no id, and takes nobody's.
    let all = list(&[("a", "here"), ("b", "")]);
    put(&w, "schedules.json", &all);
    forget(&mut w);
    assert_eq!(get(&w, "schedules.json"), all, "not written at all");
    // One that does not read is left, and it is said that something was.
    put(&w, "run/desk-id", "here");
    root(&w).write("ai/schedules.json", &[0xff, 0xfe]).expect("written");
    forget(&mut w);
    assert!(w.says("Ai forgot everything but one file, which would not go"), "{:?}", w.said());
}

#[test]
fn what_is_changed_above_the_first_entry_is_kept_beside_what_ai_wrote_meanwhile() {
    let mut w = open(DESK, &[("USER.md", YOU)], "USER.md");
    let theirs = format!("{YOU}- Owns two sleeves\n");
    edit(&mut w, &YOU.replace("# About you", "# About me\n\nRead this first."));
    put(&w, "USER.md", &theirs);
    press(&mut w, "ai:memory:save");
    assert_eq!(get(&w, "USER.md"), theirs.replace("# About you", "# About me\n\nRead this first."));
    // What the person left as it was is as the file has it now.
    let without = get(&w, "USER.md").replace("- Plays on Fridays\n", "");
    edit(&mut w, &without);
    put(&w, "USER.md", "# Ai's own title\n\n- Plays on Fridays\n");
    press(&mut w, "ai:memory:save");
    assert!(!get(&w, "USER.md").contains("Fridays"), "{}", get(&w, "USER.md"));
}

#[test]
fn on_a_phone_lying_down_the_line_written_on_is_in_sight() {
    let lines = (0..60).map(|n| format!("- line {n}\n")).collect::<Vec<_>>().concat();
    let lying = (Form::Phone { tall: false }, (1_280, 720), 2.0);
    let mut w = open(lying, &[("USER.md", &lines)], "USER.md");
    w.tap("ai:memory:edit");
    w.settled();
    let words = w.hands.page.press_at("ai:memory:text").expect("the words");
    // Some lines of it, and not the one there was room for over the foot.
    assert!(words[3] - words[1] >= 160.0, "{words:?}");
    let caret = w.hands.page.caret_place().expect("a caret");
    assert!(caret[1] >= words[1] && caret[1] + caret[3] <= words[3] + 1.0, "{caret:?} in {words:?}");
    w.hands.brings(lying.0, lying.1, 1.0, "ai:memory:close");
}

/// B1314: a skill saved from here took away what Ai had made better in it since it was opened. Two changes to one piece of
/// writing are not laid together: the later one is stopped, and said.
#[test]
fn a_skill_changed_since_it_was_opened_is_not_written_over() {
    let path = "skills/tune-siding/SKILL.md";
    let mut w = open(DESK, &[(path, "Look first.\n")], path);
    edit(&mut w, "Look last.\n");
    put(&w, path, "Look first, and twice.\n");
    press(&mut w, "ai:memory:save");
    assert_eq!(get(&w, path), "Look first, and twice.\n");
    assert!(w.mentions("was changed since you opened it"), "{:?}", w.said());
    assert!(w.has("ai:memory:text"), "what was typed is still there");
}
