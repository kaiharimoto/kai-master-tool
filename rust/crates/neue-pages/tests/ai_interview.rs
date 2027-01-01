//! Learn About You from its launcher to its review: how the interview begins and what it is told, that however it is left what Ai
//! learned is put before the person, and what Keep and Undo do to its files.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai::{Made, ai, open};
use common::window::Window;
use neue_core::ai::chat::{MODE_CHAT, MODE_PROFILE};
use neue_pages::ai::hands;
use neue_pages::ai::run::Told;
use neue_pages::builder::Form;
use neue_pages::desk::Input;

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2000), 1.0);
const YOU: &str = "# About you\n\n- Goals: Wants to win a local\n";

/// The same by a tool of the lesson under way.
fn learns(w: &mut Window, path: &str, text: &[u8]) {
    let (root, path) = (w.hands.app.folder.clone().expect("a folder"), format!("ai/{path}"));
    hands::in_a_lesson(&mut w.hands.app, |_| {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
        root.write(&path, text).expect("kept");
    });
}

fn put(w: &Window, path: &str, text: &[u8]) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let path = format!("ai/{path}");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(&path, text).expect("kept");
}

fn get(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(&format!("ai/{path}")).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

/// The Undo beside the entry that says `words`.
fn undo(w: &mut Window, words: &str) {
    let said = w.hands.page.readings();
    let at = said.iter().find(|r| r.value == words).unwrap_or_else(|| panic!("no {words}: {:?}", w.said())).exact;
    let presses = w.hands.page.presses();
    let of = presses.iter().rev().filter(|(press, _)| press.name.starts_with("ai:review:undo:"));
    let mut beside = of.filter(|(_, r)| r[1] < at[3] && r[3] > at[1]).map(|(press, _)| press.name.clone());
    let name = beside.next().unwrap_or_else(|| panic!("nothing undoes {words}"));
    w.click(&name);
    w.settled();
}

/// An interview begun over what Ai knew.
fn interviewed(files: &[(&str, &str)]) -> (Window, Made) {
    let (mut w, made) = open(TALL);
    for (path, text) in files {
        put(&w, path, text.as_bytes());
    }
    hands::learn_about(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:tune:start");
    (w, made)
}

/// The answer comes to its end.
fn answered(w: &mut Window, made: &Made) {
    let session = ai(w).session().expect("the interview").clone();
    made.0.borrow_mut().tells.push_back(Told::Session(Box::new(session)));
    made.0.borrow_mut().tells.push_back(Told::Over { problem: None, out_of_steps: false });
    w.hands.dispatch(Input::Tick);
    w.settled();
}

#[test]
fn an_interview_is_a_conversation_of_its_own_that_starts_where_the_profile_is_thin() {
    let (mut w, made) = open(TALL);
    put(&w, "USER.md", YOU.as_bytes());
    common::ai::show(&mut w, common::ai::long(1));
    w.click("ai:box");
    w.typed("half a thought");
    hands::learn_about(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:tune:intensity:2");
    press(&mut w, "ai:tune:start");
    assert!(!w.has("ai:tune:start"), "the launcher is gone");
    let begun = &made.0.borrow().begun;
    let session = &begun.last().expect("begun").session;
    assert_eq!((session.mode.as_str(), session.turns.len()), (MODE_PROFILE, 1));
    assert_ne!(session.id, "long");
    let words = session.turns[0].text();
    assert!(words.starts_with("Let's do Learn About You: interview me so you understand my goals"), "{words}");
    assert!(
        words.contains("Start from what you already know and fill the gaps. What my profile already covers"),
        "{words}"
    );
    assert!(words.contains("Goals: 1 (") && words.contains("Intensity: Deep, about "), "{words}");
    assert_eq!(w.hands.app.settings().ai.tune_intensity, "deep");
    assert_eq!(common::ai::draft(&w), "half a thought", "what was being written stays");
    // With nothing known, nothing is said of what is.
    let (_, made) = interviewed(&[]);
    let words = made.0.borrow().begun[0].session.turns[0].text();
    assert!(!words.contains("what you already know"), "{words}");
}

#[test]
fn what_it_learned_is_kept_or_undone_an_entry_at_a_time() {
    let (mut w, made) = interviewed(&[("USER.md", YOU), ("MEMORY.md", "- Old\n")]);
    learns(&mut w, "USER.md", format!("{YOU}- Plays on Fridays\n- Likes long games\n").as_bytes());
    learns(&mut w, "MEMORY.md", b"- New\n");
    learns(&mut w, "skills/ask-first/SKILL.md", b"---\nname: ask-first\ndescription: Asks first\n---\nAsk.\n");
    answered(&mut w, &made);
    assert!(!w.has("ai:review:keep"), "the interview goes on");
    press(&mut w, "ai:finish");
    assert!(w.says("What Ai learned") && w.mentions("changes to its memory. Keep them, or put its memory back"));
    for says in ["About you (your profile)", "Plays on Fridays", "Its own notes", "New", "Old", "ask-first"] {
        assert!(w.says(says), "{says}: {:?}", w.said());
    }
    // A skill is one thing, with no Undo of its own beside a line of it.
    let undos = w.hands.page.presses().into_iter().filter(|(press, _)| press.name.starts_with("ai:review:undo:"));
    assert_eq!(undos.count(), 4);
    undo(&mut w, "Plays on Fridays");
    assert_eq!(get(&w, "USER.md").as_deref(), Some(&*format!("{YOU}- Likes long games\n")));
    assert!(!w.says("Plays on Fridays"), "it is listed no longer");
    undo(&mut w, "Old");
    assert_eq!(get(&w, "MEMORY.md").as_deref(), Some("- New\n- Old\n"));
    undo(&mut w, "New");
    assert!(!w.says("Its own notes"), "a file with nothing left to undo is gone: {:?}", w.said());
    // A skill is no list of entries: it goes with Undo all alone, and what was undone already is not undone twice.
    press(&mut w, "ai:review:undo-all");
    assert!(!w.has("ai:review:keep"));
    assert_eq!((get(&w, "USER.md").as_deref(), get(&w, "MEMORY.md").as_deref()), (Some(YOU), Some("- Old\n")));
    assert_eq!(get(&w, "skills/ask-first/SKILL.md"), None);
    // And an ordinary conversation is next.
    assert!(ai(&w).session().is_none_or(|s| s.mode == MODE_CHAT));
}

/// A way out of an interview.
type Way = (&'static str, fn(&mut Window));

#[test]
fn however_an_interview_is_left_what_it_learned_is_put_before_the_person() {
    let ways: [Way; 3] = [
        ("a new conversation", |w| hands::new_chat(&mut w.hands.app)),
        ("another from the history", |w| common::ai::show(w, common::ai::long(1))),
        ("another interview", |w| {
            hands::learn_about(&mut w.hands.app);
            w.settled();
            w.click("ai:tune:start");
        }),
    ];
    for (way, leave) in ways {
        let (mut w, _) = interviewed(&[("USER.md", YOU)]);
        learns(&mut w, "USER.md", format!("{YOU}- Plays on Fridays\n").as_bytes());
        leave(&mut w);
        w.settled();
        assert!(w.says("What Ai learned") && w.says("Plays on Fridays"), "{way}: {:?}", w.said());
        // Esc is Keep.
        w.key("escape");
        w.settled();
        assert!(!w.has("ai:review:keep"), "{way}");
        assert!(get(&w, "USER.md").expect("there").contains("Fridays"), "{way}");
    }
    // One that learned nothing has nothing to show.
    let (mut w, _) = interviewed(&[("USER.md", YOU)]);
    press(&mut w, "ai:finish");
    assert!(!w.has("ai:review:keep"));
}

#[test]
fn the_person_s_own_words_are_never_listed_and_never_undone() {
    let (mut w, _) = interviewed(&[("USER.md", YOU)]);
    learns(&mut w, "USER.md", format!("{YOU}- Plays on Fridays\n").as_bytes());
    hands::open_brain(&mut w.hands.app, "USER.md");
    w.until("the file is read", |w| w.mentions("Plays on Fridays"));
    press(&mut w, "ai:memory:edit");
    w.hands.dispatch(Input::Query(&format!("{YOU}- Plays on Fridays\n- Mine alone\n")));
    w.settled();
    press(&mut w, "ai:memory:save");
    press(&mut w, "ai:memory:close");
    press(&mut w, "ai:finish");
    assert!(w.says("Plays on Fridays") && !w.says("Mine alone"), "{:?}", w.said());
    press(&mut w, "ai:review:undo-all");
    assert_eq!(get(&w, "USER.md").as_deref(), Some(&*format!("{YOU}- Mine alone\n")));
}

#[test]
fn a_file_that_did_not_read_is_not_listed_and_one_that_will_not_be_undone_stays() {
    let (mut w, _) = open(TALL);
    put(&w, "USER.md", &[0xff, 0xfe]);
    put(&w, "MEMORY.md", b"- Old\n");
    hands::learn_about(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:tune:start");
    put(&w, "USER.md", YOU.as_bytes());
    learns(&mut w, "MEMORY.md", b"- Old\n- New\n");
    press(&mut w, "ai:finish");
    assert!(w.says("New") && !w.mentions("Wants to win a local"), "what changed in it is not known: {:?}", w.said());
    put(&w, "MEMORY.md", &[0xff, 0xfe]);
    press(&mut w, "ai:review:undo-all");
    assert!(w.has("ai:review:keep") && w.says("New") && w.mentions("Its own notes was not put back"), "{:?}", w.said());
    put(&w, "MEMORY.md", b"- Old\n- New\n- Another's\n");
    press(&mut w, "ai:review:undo-all");
    assert!(!w.has("ai:review:keep"));
    assert_eq!(get(&w, "MEMORY.md").as_deref(), Some("- Old\n- Another's\n"), "what came meanwhile stays");
}

#[test]
fn everything_forgotten_is_not_offered_back() {
    let (mut w, _) = interviewed(&[("USER.md", YOU)]);
    hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:forget:everything");
    assert!(!w.has("ai:review:keep") && get(&w, "USER.md").is_none());
}

#[test]
fn a_web_s_notes_and_a_guide_s_chapters_are_reviewed_too() {
    let book = |titles: &[&str]| {
        let chapter = |t: &&str| {
            format!(
                r#"{{"id":"{t}","title":"{t}","sections":[{{"id":"{t}/a","title":"A","blocks":[{{"type":"text","id":"{t}/0","text":"Words of {t}."}}]}}]}}"#
            )
        };
        format!(
            r#"{{"title":"Reeds","updatedAt":1,"chapters":[{}]}}"#,
            titles.iter().map(chapter).collect::<Vec<_>>().join(",")
        )
    };
    let (mut w, _) = interviewed(&[("webs/w1.md", "- One\n"), ("guides/d9.book.json", &book(&["first", "second"]))]);
    learns(&mut w, "webs/w1.md", b"- One\n- Two\n");
    learns(&mut w, "guides/d9.book.json", book(&["first", "third"]).as_bytes());
    press(&mut w, "ai:finish");
    assert!(w.says("Deleted deck \u{b7} d9 \u{b7} the guide"), "{:?}", w.said());
    assert!(w.says("Web: w1.md") && w.says("Two") && w.mentions("third") && w.mentions("second"), "{:?}", w.said());
    press(&mut w, "ai:review:undo-all");
    assert_eq!(get(&w, "webs/w1.md").as_deref(), Some("- One\n"));
    let now = get(&w, "guides/d9.book.json").expect("a book");
    assert!(now.contains("Words of second.") && !now.contains("Words of third."), "{now}");
}

#[test]
fn an_interview_begins_with_the_name_ai_has_now() {
    let (mut w, made) = open(TALL);
    common::ai::show(&mut w, common::ai::long(1));
    hands::rename(&mut w.hands.app, "Lantern");
    hands::learn_about(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:tune:start");
    let begun = &made.0.borrow().begun;
    assert!(!format!("{:?}", begun[0].session.turns).contains("renamed you"), "it is told in what it is begun with");
}
