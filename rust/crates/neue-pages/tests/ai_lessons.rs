//! A deck's lesson from its launcher to its end: how each begins and what it is told, the room it has in the guide, the report
//! Finish asks for, and that however it ends what it learned is put before the person.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai::{Made, ai, called, notes_read, open};
use common::window::Window;
use neue_core::ai::chat::ToolUse;
use neue_core::ai::chat::{
    AiSession, ChatTurn, MODE_CHAT, MODE_PRINCIPLES, MODE_REFACTOR, MODE_STUDY, MODE_TUNE, MODE_WRITE, Part, Role, Text,
};
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::playbook::playbook;
use neue_core::ai::report::session_report::{self, SessionReport};
use neue_core::json::{Element, parse};
use neue_pages::ai::hands;
use neue_pages::ai::run::{Problem, Told};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use neue_pages::reader;
use neue_pages::study::Review;
use neue_pages::tools::{Caller, Host as Tools, Study};

const TALL: (Form, (i32, i32), f32) = (Form::Desk, (1920, 2000), 1.0);
const GUIDE: &str = "# Guide\n\n- Plan: Light the red lamp first\n- Plan: Hold two back\n- Lines: One lamp makes two\n";

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    let path = format!("ai/{path}");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(&path, text.as_bytes()).expect("kept");
}

/// The same by a tool of the lesson under way.
fn learns(w: &mut Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    let path = format!("ai/{path}");
    hands::in_a_lesson(&mut w.hands.app, |_| {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
        root.write(&path, text.as_bytes()).expect("kept");
    });
}

fn get(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(&format!("ai/{path}")).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

/// The launcher over a saved deck beside another, what is written of the first with it.
fn asked(files: &[(&str, &str)]) -> (Window, Made) {
    let (mut w, made) = open(TALL);
    w.keep("other", "Tin Whistle", &[1, 2], None);
    w.hands.app.builder.deck_id = Some("d".into());
    for (path, text) in files {
        put(&w, path, text);
    }
    press(&mut w, "ai:teach");
    (w, made)
}

fn begun(files: &[(&str, &str)], way: &str) -> (Window, Made) {
    let (mut w, made) = asked(files);
    press(&mut w, &format!("ai:tune:way:{way}"));
    press(&mut w, "ai:tune:start");
    (w, made)
}

/// The conversation as the last run was begun with it, and what the person said in it.
fn told(made: &Made) -> (AiSession, String) {
    let session = made.0.borrow().begun.last().expect("begun").session.clone();
    let words = session.turns.last().expect("a message").text();
    (session, words)
}

fn talk<R>(w: &mut Window, of: impl FnOnce(&mut neue_pages::tools::Talk) -> R) -> R {
    w.hands.app.with(|host: &mut Tools, _| of(&mut host.talk))
}

fn tell(w: &mut Window, made: &Made, told: Told) {
    made.0.borrow_mut().tells.push_back(told);
    w.hands.dispatch(Input::Tick);
    w.settled();
}

/// Ai answers, `more` of its turns with it, and its run is over.
fn answers(w: &mut Window, made: &Made, more: usize) {
    let mut session = ai(w).session().expect("a lesson").clone();
    for i in 0..more {
        let role = if i % 2 == 0 { Role::Assistant } else { Role::User };
        session.turns.push(ChatTurn::new(role, vec![Part::Text(Text { text: format!("Turn {i}") })], 5));
    }
    made.0.borrow_mut().tells.push_back(Told::Session(Box::new(session)));
    tell(w, made, Told::Over { problem: None, out_of_steps: false });
}

/// A report that says nothing yet, read as an older app may have written one.
fn blank() -> SessionReport {
    session_report::read(Some(r#"[{"deckId":"d","deckName":"deck","at":1,"mode":"tune"}]"#)).pop().expect("a report")
}

fn report(w: &Window) -> SessionReport {
    let at = ai(w).session().expect("a lesson").created_at + 1;
    SessionReport {
        deck_id: "d".into(),
        deck_name: "deck".into(),
        mode: MODE_TUNE.into(),
        at,
        summary: "It **knows** the lamps.".into(),
        why: "The mirror was never played.".into(),
        understanding: 70,
        playing: 55,
        mirror: 48,
        ..blank()
    }
}

#[test]
fn each_way_begins_a_conversation_of_its_own_and_says_what_it_is_to_do() {
    for (way, mode, starts, says) in [
        ("tune", MODE_TUNE, "Let's do Fine Tuning on \u{201c}deck\u{201d}: I'll teach you how I play it.", "about "),
        (
            "study",
            MODE_STUDY,
            "Study \u{201c}deck\u{201d} yourself, and think out loud",
            "Intensity: Standard \u{2014} ",
        ),
        (
            "principles",
            MODE_PRINCIPLES,
            "Learn \u{201c}deck\u{201d} from first principles",
            " rounds. You may add up to ",
        ),
    ] {
        let (mut w, made) = begun(&[("guides/d.md", GUIDE)], way);
        assert!(!w.has("ai:tune:start"), "{way}: the launcher is gone");
        let (session, words) = told(&made);
        assert_eq!((session.mode.as_str(), session.deck_id.as_deref()), (mode, Some("d")));
        assert_eq!((session.deck_name.as_deref(), session.against_id), (Some("deck"), None));
        assert!(words.starts_with(starts) && words.contains(says), "{way}: {words}");
        assert!(words.contains("You may add up to 20,000 characters to the guide in this run."), "{way}: {words}");
        // Its room is counted from what the guide holds now: three entries, without their marks.
        let room = talk(&mut w, |talk| talk.guide_start.clone()).expect("its room");
        assert_eq!(room, (74, 20_000, "Standard".to_string()), "{way}");
    }
    // What is written of the guide, or rewritten in it, has no room to fill.
    let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "refactor");
    let (session, words) = told(&made);
    assert_eq!(session.mode, MODE_REFACTOR);
    assert_eq!(
        words,
        "Refactor the guide for \u{201c}deck\u{201d}: drop what is not helpful, sharpen what is, and put it in order. It has 3 \
         entries, 74 characters (Game plan 2, Lines 1). Intensity: Standard \u{2014} check the claims that matter against the cards."
    );
    assert_eq!(talk(&mut w, |talk| talk.guide_start.clone()), None);
    let (_, made) = begun(&[], "write");
    let (session, words) = told(&made);
    assert_eq!(session.mode, MODE_WRITE);
    assert!(words.contains("\u{201c}deck\u{201d}") && words.contains("every chapter but 9 to 11"), "{words}");
}

#[test]
fn a_matchup_rides_on_the_lesson_and_what_a_full_one_left_begins_the_next() {
    let last = SessionReport {
        deck_id: "d".into(),
        at: 1,
        open_questions: vec!["Is it fast?".into(), "Next run: the third lamp".into()],
        ..blank()
    };
    let reports = session_report::write(&[last]).expect("written");
    let (mut w, made) = asked(&[(&session_report::path("d"), &reports)]);
    press(&mut w, "ai:tune:way:study");
    press(&mut w, "ai:tune:against");
    let other = called(&w, "menu:").into_iter().find(|name| name.ends_with(":other")).expect("its row");
    w.click(&other);
    w.settled();
    press(&mut w, "ai:tune:start");
    let (session, words) = told(&made);
    assert_eq!((session.against_id.as_deref(), session.against_name.as_deref()), (Some("other"), Some("Tin Whistle")));
    assert!(words.contains("the third lamp") && !words.contains("Is it fast?"), "{words}");
    assert!(
        words.ends_with(
            "The matchup too: \u{201c}Tin Whistle\u{201d} (deck_id other) \u{2014} follow the skill's section on a matchup, with \
             against: \u{201c}Tin Whistle\u{201d} on what is about it. After the deck, learn it to the tee."
        ),
        "{words}"
    );
}

/// A skill Ai rewrote in a lesson that the person takes back whole: what it was stands again, and what Ai wrote is kept (improvement 133).
#[test]
fn a_skill_put_back_with_a_lesson_keeps_what_the_lesson_made_of_it() {
    const SKILL: &str = "skills/pond-folding/SKILL.md";
    let (mut w, made) = begun(&[(SKILL, "Fold once.\n")], "tune");
    answers(&mut w, &made, 3);
    learns(&mut w, SKILL, "Fold twice.\n");
    press(&mut w, "ai:finish");
    let filed = report(&w);
    talk(&mut w, |talk| talk.report = Some(filed));
    answers(&mut w, &made, 1);
    press(&mut w, "ai:review:undo-all");
    assert_eq!(get(&w, SKILL).as_deref(), Some("Fold once.\n"));
    let root = w.hands.app.folder.clone().expect("a folder");
    let kept = root.files("ai/better/skills/pond-folding").expect("listed");
    let texts: Vec<String> =
        kept.iter().map(|at| String::from_utf8(root.read(at).expect("read")).expect("words")).collect();
    assert!(texts.iter().any(|t| t.contains("Fold twice.") && t.contains("found")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("Fold once.") && t.contains("back") && t.contains("person")), "{texts:?}");
}

#[test]
fn finish_asks_for_the_report_and_shows_it_with_what_was_learned() {
    let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "tune");
    answers(&mut w, &made, 3);
    learns(&mut w, "guides/d.md", &format!("{GUIDE}- Fears: The wind\n"));
    press(&mut w, "ai:finish");
    let (session, words) = told(&made);
    assert!(words.starts_with("We're finishing here. File your session report now with session_report"), "{words}");
    assert_eq!(session.mode, MODE_TUNE);
    assert!(!w.has("ai:review:keep"), "the lesson goes on until that answer is done");
    let filed = report(&w);
    talk(&mut w, |talk| talk.report = Some(filed));
    answers(&mut w, &made, 1);
    assert!(
        w.says("Fine Tuning \u{b7} deck") && w.mentions("The report, then 1 change to Ai's memory to keep or undo.")
    );
    for says in ["It knows the lamps.", "The mirror was never played.", "70", "55", "48%", "Fears: The wind"] {
        assert!(w.says(says), "{says}: {:?}", w.said());
    }
    assert!(ai(&w).session().is_none_or(|s| s.mode == MODE_CHAT), "an ordinary conversation is next");
    // The report stays to be read when all it learned is put back.
    press(&mut w, "ai:review:undo-all");
    assert_eq!(get(&w, "guides/d.md").as_deref(), Some(GUIDE));
    assert!(w.says("Done") && !w.has("ai:review:undo-all") && w.says("70"));
    press(&mut w, "ai:review:notes");
    notes_read(&mut w);
    assert!(w.mentions("Teaching notes") && w.mentions("Light the red lamp first"), "{:?}", w.said());
    w.key("escape");
    w.settled();
    w.asked();
    press(&mut w, "ai:review:report");
    let kept = w.asked();
    assert!(
        kept.iter().any(|ask| matches!(ask, Ask::KeepDocument { name, .. } if name.starts_with("deck \u{b7} session")))
    );
    press(&mut w, "ai:review:keep");
    assert!(!w.has("ai:review:keep"));
}

#[test]
fn a_lesson_that_taught_nothing_or_has_reported_ends_at_once() {
    // Only its first message and an answer: there is nothing to report on.
    let (mut w, made) = begun(&[], "tune");
    answers(&mut w, &made, 1);
    press(&mut w, "ai:finish");
    assert_eq!(made.0.borrow().begun.len(), 1);
    assert!(ai(&w).session().is_none_or(|s| s.mode == MODE_CHAT) && !w.has("ai:review:keep"));
    // Finish while it answers stops it and is done.
    let (mut w, made) = begun(&[], "study");
    press(&mut w, "ai:finish");
    assert_eq!((made.0.borrow().begun.len(), made.0.borrow().stops), (1, 1));
    assert!(ai(&w).session().is_none_or(|s| s.mode == MODE_CHAT));
    // A guide's rewriting has no report.
    let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "refactor");
    answers(&mut w, &made, 5);
    learns(&mut w, "guides/d.md", "# Guide\n\n- Plan: Light the red lamp first\n");
    press(&mut w, "ai:finish");
    assert_eq!(made.0.borrow().begun.len(), 1);
    assert!(w.says("What Ai learned") && w.says("Plan: Hold two back"), "{:?}", w.said());
}

#[test]
fn a_report_that_does_not_come_never_keeps_a_lesson_open() {
    // Stopped, or failed, while it was being filed.
    for fails in [false, true] {
        let (mut w, made) = begun(&[], "tune");
        answers(&mut w, &made, 3);
        press(&mut w, "ai:finish");
        if fails {
            let problem = Some(Problem { message: "No answer".into(), auth: false });
            tell(&mut w, &made, Told::Over { problem, out_of_steps: false });
        } else {
            press(&mut w, "ai:stop");
            w.hands.dispatch(Input::Tick);
        }
        assert!(ai(&w).session().is_none_or(|s| s.mode == MODE_CHAT), "failed {fails}");
    }
    // Another conversation opened meanwhile is not the lesson, and is left as it is.
    let (mut w, made) = begun(&[], "tune");
    answers(&mut w, &made, 3);
    press(&mut w, "ai:finish");
    common::ai::show(&mut w, common::ai::long(1));
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert_eq!(ai(&w).session().map(|s| s.id.as_str()), Some("long"));
    // A report filed before this lesson began is not its own.
    let (mut w, made) = begun(&[], "tune");
    let old = SessionReport { at: 1, ..report(&w) };
    talk(&mut w, |talk| talk.report = Some(old));
    answers(&mut w, &made, 1);
    press(&mut w, "ai:finish");
    assert!(!w.has("ai:review:keep"));
}

/// B732: a lesson that ended took the place of a study's review, whose Undo was then nowhere.
#[test]
fn a_lessons_review_leaves_the_one_it_came_over() {
    let studied = format!("{GUIDE}- Study: Three lamps make four\n");
    // Shown already, or left by the study since the window last looked.
    for shown in [true, false] {
        for answer in ["ai:review:keep", "ai:review:undo-all", "ai:review:undo:0:1:0"] {
            let (mut w, made) = begun(&[("guides/d.md", &studied)], "study");
            answers(&mut w, &made, 1);
            learns(&mut w, "guides/d.md", &format!("{studied}- Fears: The wind\n"));
            let added = vec!["Study: Three lamps make four".to_string()];
            let change = MemoryChange { path: "guides/d.md".into(), added, removed: Vec::new() };
            let review = Review { before: vec![("guides/d.md".into(), Some(GUIDE.into()))], changes: vec![change] };
            talk(&mut w, |talk| *talk.review.lock().expect("held") = Some(review));
            if shown {
                w.settled();
                assert!(w.says("Study: Three lamps make four"));
            }
            common::ai::show(&mut w, common::ai::long(1));
            w.settled();
            assert!(w.says("Fears: The wind") && !w.says("Study: Three lamps make four"), "{answer}: {:?}", w.said());
            press(&mut w, answer);
            w.settled();
            assert!(!w.says("Fears: The wind") && w.says("Study: Three lamps make four"), "{answer}: {:?}", w.said());
            press(&mut w, "ai:review:undo-all");
            w.settled();
            assert!(!w.has("ai:review:keep"), "{answer}");
            let guide = get(&w, "guides/d.md").expect("a guide");
            assert!(!guide.contains("Three lamps") && guide.contains("One lamp makes two"), "{guide}");
            assert_eq!(guide.contains("The wind"), answer == "ai:review:keep", "{guide}");
        }
    }
}

/// Between two tools of a lesson a sync, the person's own hand and another of Ai's write where it writes: none of that is what it learned,
/// and its Undo leaves it (B1719).
#[test]
fn what_anybody_else_wrote_in_the_middle_of_a_lesson_is_none_of_it() {
    let chapter = |id: &str, says: &str| {
        format!(
            r#"{{"id":"{id}","title":"{id}","sections":[{{"id":"{id}-s","title":"Said","blocks":[{{"kind":"text","id":"{id}-b","text":"{says}"}}]}}]}}"#
        )
    };
    let book = |all: &[String]| format!(r#"{{"title":"Lamps","chapters":[{}]}}"#, all.join(","));
    let (plan, fears) = (chapter("Plan", "Hold two back."), chapter("Fears", "The wind."));
    let (path, skill) = ("guides/d.book.json", "skills/lamps/SKILL.md");
    let (mut w, made) =
        begun(&[("guides/d.md", GUIDE), ("USER.md", "- Plays on Fridays\n"), (path, &book(&[plan, fears]))], "study");
    w.keep("d", "deck", &[1, 2], None);
    answers(&mut w, &made, 1);
    learns(&mut w, "guides/d.md", &format!("{GUIDE}- Fears: The wind\n"));
    learns(&mut w, path, &book(&[chapter("Plan", "Hold one."), chapter("Fears", "The wind.")]));
    learns(&mut w, skill, "---\nname: lamps\n---\nBlow them out.\n");
    // A sync: a line more and one gone in the guide, a chapter more and another changed in the book, and the skill written anew.
    put(
        &w,
        "guides/d.md",
        "# Guide\n\n- Plan: Light the red lamp first\n- Lines: One lamp makes two\n- Fears: The wind\n- Plan: From the other desk\n",
    );
    put(
        &w,
        path,
        &book(&[
            chapter("Plan", "Hold one."),
            chapter("Fears", "Theirs, the hail."),
            chapter("Theirs", "Of the other desk."),
        ]),
    );
    put(&w, skill, "---\nname: lamps\n---\nTheirs.\n");
    // Another conversation of Ai's, which runs beside it.
    let beside = || Caller { of: Some("another".into()), ..Caller::default() };
    let note = r#"{"action":"add","scope":"user","text":"Likes long games"}"#;
    does(&mut w, beside, "memory", note);
    does(&mut w, beside, "playbook_write", &adds("Theirs to hold"));
    learns(&mut w, "USER.md", "- Plays on Fridays\n- Likes long games\n- Sits by the door\n");
    let now = get(&w, path).expect("a book");
    learns(&mut w, path, &now.replace("]}]}]}", &format!("]}}]}},{}]}}", chapter("Ends", "Dark."))));
    common::ai::show(&mut w, common::ai::long(1));
    w.settled();
    assert!(w.has("ai:review:keep"), "{:?}", w.said());
    for its in ["Fears: The wind", "Sits by the door", "New: Ends"] {
        assert!(w.says(its), "{its}: {:?}", w.said());
    }
    for theirs in ["other desk", "Likes long games", "Theirs", "Hold two back", "lamps"] {
        assert!(!w.mentions(theirs), "{theirs}: {:?}", w.said());
    }
    press(&mut w, "ai:review:undo-all");
    let guide = get(&w, "guides/d.md").expect("a guide");
    assert!(
        guide.contains("From the other desk") && !guide.contains("The wind") && !guide.contains("Hold two"),
        "{guide}"
    );
    assert_eq!(get(&w, "USER.md").as_deref(), Some("- Plays on Fridays\n- Likes long games\n"));
    let book = get(&w, path).expect("a book");
    assert!(
        book.contains("Theirs, the hail.") && book.contains("Of the other desk.") && !book.contains("Dark."),
        "{book}"
    );
    assert!(book.contains("Hold two back.") && !book.contains("Hold one."), "{book}");
    assert!(get(&w, skill).is_some_and(|text| text.contains("Theirs.")));
    assert!(get(&w, PLAYED).is_some_and(|text| text.contains("Theirs to hold")));
}

/// The same while a tool of the lesson waits, for a page of the web or a run of the engine, and writes what it found when it comes back.
#[test]
fn what_a_sync_puts_there_while_a_tool_of_the_lesson_waits_is_none_of_it() {
    let (skill, mut now) = ("skills/lamps/SKILL.md", String::new());
    let (mut w, made) = begun(&[("guides/d.md", GUIDE), (skill, "---\nname: lamps\n---\nOurs.\n")], "study");
    answers(&mut w, &made, 1);
    learns(&mut w, "guides/d.md", &format!("{GUIDE}- Fears: The wind\n"));
    let root = w.hands.app.folder.clone().expect("a folder");
    hands::in_a_lesson(&mut w.hands.app, |app| {
        // One line comes, one of the deck's goes, and the skill is written anew there; then the tool writes in both.
        let theirs = GUIDE.replace("- Plan: Hold two back\n", "") + "- Fears: The wind\n- Plan: From the other desk\n";
        hands::comes(app, "ai/guides/d.md", &theirs);
        hands::comes(app, "ai/skills/lamps/SKILL.md", "---\nname: lamps\n---\nTheirs.\n");
        root.write("ai/guides/d.md", format!("{theirs}- Lines: Found on the web\n").as_bytes()).expect("kept");
        root.write("ai/skills/lamps/SKILL.md", b"---\nname: lamps\n---\nOf the lesson.\n").expect("kept");
        now = theirs;
    });
    common::ai::show(&mut w, common::ai::long(1));
    w.settled();
    for its in ["Fears: The wind", "Lines: Found on the web"] {
        assert!(w.says(its), "{its}: {:?}", w.said());
    }
    assert!(!w.mentions("other desk") && !w.mentions("Hold two back"), "{:?}", w.said());
    press(&mut w, "ai:review:undo-all");
    let guide = get(&w, "guides/d.md").expect("a guide");
    assert!(guide.contains("From the other desk") && !guide.contains("Hold two back"), "{guide}");
    assert!(!guide.contains("The wind") && !guide.contains("Found on the web"), "{guide}");
    assert!(get(&w, skill).is_some_and(|text| text.contains("Theirs.")), "as the other device has it");
}

/// A chapter somebody went on with once the review was there is theirs: Undo leaves it, says so, and takes back the rest (B1355).
#[test]
fn undo_leaves_a_chapter_that_was_changed_since_the_review() {
    let chapter = |id: &str, says: &str| {
        format!(
            r#"{{"id":"{id}","title":"{id}","sections":[{{"id":"{id}-s","title":"Said","blocks":[{{"kind":"text","id":"{id}-b","text":"{says}"}}]}}]}}"#
        )
    };
    let book = |all: &[String]| format!(r#"{{"title":"Lamps","chapters":[{}]}}"#, all.join(","));
    let was = book(&[chapter("Plan", "Hold two back."), chapter("Fears", "The wind.")]);
    for all in [true, false] {
        let path = "guides/d.book.json";
        let (mut w, made) = begun(&[(path, &was)], "study");
        answers(&mut w, &made, 1);
        learns(
            &mut w,
            path,
            &book(&[chapter("Plan", "Hold one."), chapter("Fears", "The rain."), chapter("Ends", "Dark.")]),
        );
        // What each chapter was meanwhile, as the tool keeps it.
        let version = |id: &str, at: i64, says: &str| {
            format!(r#""{id}@{at}":{{"chapter":"{id}","at":{at},"text":{}}}"#, chapter(id, says))
        };
        let versions =
            [version("Plan", 5, "Hold none."), version("Fears", 5, "The wind."), version("Fears", 9, "The hail.")];
        put(&w, "brain/d/chapters.json", &format!(r#"{{"version":1,"kept":{{{}}}}}"#, versions.join(",")));
        common::ai::show(&mut w, common::ai::long(1));
        w.settled();
        assert!(w.says("New: Ends"), "{:?}", w.said());
        // From another device, or a crew, while the review waits.
        let mine =
            [chapter("Plan", "Hold three, I say."), chapter("Fears", "The rain."), chapter("Ends", "Dark, I say.")];
        put(&w, path, &book(&mine));
        if all {
            press(&mut w, "ai:review:undo-all");
        } else {
            for _ in 0..3 {
                press(&mut w, "ai:review:undo:0:1:0");
            }
        }
        assert!(!w.has("ai:review:keep"));
        let now = get(&w, path).expect("a guide");
        assert!(
            now.contains("Hold three, I say.") && now.contains("Dark, I say.") && now.contains("The wind."),
            "{now}"
        );
        assert!(w.mentions("changed since, and left as the guide has it now."), "{:?}", w.said());
        let past = get(&w, "brain/d/chapters.json").expect("the versions");
        assert!(past.contains("Hold none.") && past.contains("The wind.") && !past.contains("The hail."), "{past}");
    }
}

/// The review of what was learned of a deck alone goes with the deck, on screen or under another: its Undo would write the
/// deck's files again.
#[test]
fn a_deck_deleted_takes_its_review_with_it() {
    for under in [false, true] {
        let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "study");
        answers(&mut w, &made, 1);
        let added = vec!["Plan: Hold two back".to_string()];
        let change = MemoryChange { path: "guides/d.md".into(), added, removed: Vec::new() };
        talk(&mut w, |talk| {
            *talk.review.lock().expect("held") = Some(Review { before: Vec::new(), changes: vec![change] });
        });
        w.settled();
        assert!(w.says("Plan: Hold two back"));
        if under {
            learns(&mut w, "USER.md", "- Plays on Fridays\n");
        }
        common::ai::show(&mut w, common::ai::long(1));
        w.settled();
        neue_pages::library::delete(&mut w.hands.app, "d").expect("deleted");
        w.settled();
        assert_eq!(w.has("ai:review:keep"), under, "{:?}", w.said());
        if under {
            assert!(w.says("Plays on Fridays"));
            press(&mut w, "ai:review:keep");
        }
        w.settled();
        assert!(!w.has("ai:review:keep") && get(&w, "guides/d.md").is_none());
    }
}

/// A lesson whose deck is deleted while it goes on (B1303): it was answered to its end, a round paid for after another.
#[test]
fn a_lesson_ends_with_its_deck() {
    let (mut w, _made) = begun(&[("guides/d.md", GUIDE)], "study");
    let answering = |w: &Window| ai(w).running();
    assert!(answering(&w));
    neue_pages::library::delete(&mut w.hands.app, "other").expect("deleted");
    assert!(answering(&w), "another deck's deletion is nothing to it");
    neue_pages::library::delete(&mut w.hands.app, "d").expect("deleted");
    assert!(!answering(&w));
    w.settled();
    assert!(w.mentions("was deleted."), "{:?}", w.said());
    assert!(!w.has("ai:review:keep") && get(&w, "guides/d.md").is_none());
    // Left now, it puts nothing of that deck before the person, whose Undo would write its guide again.
    neue_pages::ai::hands::new_chat(&mut w.hands.app);
    w.settled();
    assert!(!w.has("ai:review:keep"), "{:?}", w.said());
}

/// A review of that deck's files and of another together keeps the other alone (B1356): its Undo wrote the guide again.
#[test]
fn a_review_keeps_what_is_of_others_when_a_deck_goes() {
    for open in [true, false] {
        let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "study");
        answers(&mut w, &made, 1);
        learns(&mut w, "USER.md", "- Plays on Fridays\n- Sits by the door\n");
        // One that is put back whole, from how it was before.
        let (skill, was) = ("skills/lamps/SKILL.md", "---\nname: lamps\n---\nCount them.\n");
        learns(&mut w, skill, "---\nname: lamps\n---\nBlow them out.\n");
        let of =
            |path: &str, added: &str| MemoryChange { path: path.into(), added: vec![added.into()], removed: vec![] };
        let changes = vec![
            of("guides/d.md", "Plan: Hold two back"),
            of("USER.md", "Sits by the door"),
            of(skill, "Blow them out."),
        ];
        let before = vec![
            ("guides/d.md".into(), Some("# Guide\n\n- As it was\n".into())),
            ("USER.md".into(), Some("- Plays on Fridays\n".into())),
            (skill.into(), Some(was.into())),
        ];
        let waits = |w: &mut Window| {
            talk(w, |talk| *talk.review.lock().expect("held") = Some(Review { before, changes }));
        };
        waits(&mut w);
        if open {
            w.settled();
            assert!(w.says("Plan: Hold two back"));
        }
        neue_pages::library::delete(&mut w.hands.app, "d").expect("deleted");
        w.settled();
        assert!(w.says("Sits by the door") && !w.says("Plan: Hold two back"), "{open}: {:?}", w.said());
        press(&mut w, "ai:review:undo-all");
        assert_eq!((get(&w, "guides/d.md"), get(&w, "USER.md").as_deref()), (None, Some("- Plays on Fridays\n")));
        assert_eq!(get(&w, skill).as_deref(), Some(was), "{open}");
    }
}

#[test]
fn a_lesson_that_filled_its_room_says_so_however_it_is_left() {
    for finishes in [true, false] {
        let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "study");
        answers(&mut w, &made, 1);
        talk(&mut w, |talk| talk.guide_filled = Some("This run used all of its room.".into()));
        w.hands.dispatch(Input::Tick);
        w.settled();
        assert!(w.says("This run used all of its room."), "at once, in the lesson");
        learns(&mut w, "guides/d.md", &format!("{GUIDE}- Fears: The wind\n"));
        if finishes {
            press(&mut w, "ai:finish");
        } else {
            common::ai::show(&mut w, common::ai::long(1));
            w.settled();
        }
        assert!(w.says("Fears: The wind"), "{finishes}: what it learned is put before the person");
        assert!(w.says("This run used all of its room."), "{finishes}: {:?}", w.said());
        assert_eq!(talk(&mut w, |talk| (talk.guide_start.clone(), talk.guide_filled.clone())), (None, None));
    }
}

#[test]
fn the_reader_is_left_for_the_launcher_and_only_once_there_is_a_deck_to_write_of() {
    let (mut w, made) = open(TALL);
    w.keep("d", "Lamps", &[1, 2], None);
    w.hands.app.builder.deck_id = Some("d".into());
    w.settled();
    reader::page::open(&mut w.hands.app, Some("d"));
    w.settled();
    press(&mut w, "reader:write");
    assert!(!w.has("reader:write"), "{:?}", w.said());
    assert_eq!(told(&made).0.mode, MODE_WRITE);
}

/// The launcher reached from the teaching notes, which stand over the reader: the lesson leaves both.
#[test]
fn a_lesson_begun_from_the_notes_over_the_reader_leaves_the_reader() {
    let (mut w, made) = open(TALL);
    w.keep("d", "Lamps", &[1, 2], None);
    w.hands.app.builder.deck_id = Some("d".into());
    put(&w, "guides/d.md", GUIDE);
    w.settled();
    reader::page::open(&mut w.hands.app, Some("d"));
    w.settled();
    let row = |w: &Window, of: &str, says: &str| {
        called(w, of)
            .into_iter()
            .find(|name| name.contains(says))
            .unwrap_or_else(|| panic!("no {says}: {:?}", w.said()))
    };
    press(&mut w, reader::page::TOOLS);
    let notes = row(&w, "", "teaching");
    press(&mut w, &notes);
    notes_read(&mut w);
    let more = row(&w, "ai:living", "teach");
    press(&mut w, &more);
    assert!(w.says("Start teaching"), "{:?}", w.said());
    press(&mut w, "ai:tune:start");
    assert_eq!(told(&made).0.mode, MODE_TUNE);
    assert!(!w.has(reader::page::CLOSE) && !w.hands.app.dialog_open(), "{:?}", w.said());
}

/// One of Ai's own calls, as the panel's run makes it.
fn does(w: &mut Window, by: impl FnOnce() -> Caller + Send + 'static, name: &str, input: &str) -> String {
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let waiting = w.hands.app.with(|host: &mut Tools, _| host.calls()).ask(call, by);
    for _ in 0..60_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            assert!(!result.is_error, "{name}: {}", result.content);
            return result.content;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

fn writes(op: &str, more: &str) -> String {
    format!(r#"{{"op":"{op}",{more}}}"#)
}

fn adds(title: &str) -> String {
    let of = format!(
        r#""kind":"principle","title":"{title}","body":"In words enough to be kept.","source":"first principles""#
    );
    writes("add", &format!(r#""entry":{{{of}}}"#))
}

const PLAYED: &str = "playbooks/d.json";

/// Undo all takes back what a lesson wrote in the playbook, as it does Ai's memory (B1396): only the words drawn from it went back,
/// and Ai went on playing from what the person had refused. What somebody else wrote meanwhile stays, and a siding plan is said.
#[test]
fn undo_all_puts_the_playbook_back_too() {
    let entry = |id: &str, title: &str| {
        format!(
            r#"{{"id":"{id}","kind":"PRINCIPLE","title":"{title}","body":"Held to.","sources":[{{"ref":"first principles"}}]}}"#
        )
    };
    let was = format!(
        r#"{{"deckId":"d","entries":[{},{}],"next":3}}"#,
        entry("principle-1", "Go first"),
        entry("principle-2", "Keep one back")
    );
    for since in [false, true] {
        let (mut w, made) = begun(&[(PLAYED, &was)], "study");
        w.keep("d", "deck", &[1, 2], None);
        does(&mut w, Caller::default, "playbook_write", &adds("Never play around it"));
        does(&mut w, Caller::default, "playbook_write", &adds("Always play around it"));
        does(
            &mut w,
            Caller::default,
            "playbook_write",
            &writes("update", r#""id":"principle-1","entry":{"body":"The other way about."}"#),
        );
        does(&mut w, Caller::default, "playbook_write", &writes("remove", r#""id":"principle-2""#));
        // A study beside it writes for its own review.
        let study = Study { course: "made-up".into(), deck: "d".into(), deck_name: "deck".into(), ..Study::default() };
        let study = move || Caller { study: Some(study), ..Caller::default() };
        does(&mut w, study, "playbook_write", &adds("A study's"));
        does(
            &mut w,
            Caller::default,
            "set_siding_plan",
            r#"{"deck_id":"d","against":"Mirrors","turn":"first","why":"To see"}"#,
        );
        answers(&mut w, &made, 1);
        common::ai::show(&mut w, common::ai::long(1));
        w.settled();
        assert!(w.says("deck \u{b7} its playbook") && w.mentions("Never play around it"), "{:?}", w.said());
        assert!(w.mentions("It also wrote siding plans: deck against Mirrors."), "{:?}", w.said());
        assert!(!w.mentions("A study's"), "{:?}", w.said());
        if since {
            let now = get(&w, PLAYED).expect("a playbook");
            let theirs = now.replacen("Always play around it", "Always, I say", 1);
            put(&w, PLAYED, &theirs);
        }
        press(&mut w, "ai:review:undo-all");
        assert!(!w.has("ai:review:keep"));
        let now = playbook::read(get(&w, PLAYED).as_deref(), "d").expect("a playbook");
        let mut left: Vec<&str> = now.entries.iter().map(|e| e.title.as_str()).collect();
        left.sort_unstable();
        let theirs = if since {
            &["A study's", "Always, I say", "Go first", "Keep one back"][..]
        } else {
            &["A study's", "Go first", "Keep one back"]
        };
        assert_eq!(left, theirs);
        assert_eq!(now.entry("principle-1").expect("it").body, "Held to.");
        assert_eq!(w.mentions("was changed since, and left as the playbook has it now."), since, "{:?}", w.said());
        assert!(!get(&w, "playbooks/d.md").expect("its words").contains("Never play around it"));
    }
}

/// Everything forgotten, nothing of it waits in a review: Undo all would write it back, and the lesson under way would offer it (B1381).
#[test]
fn what_is_forgotten_is_in_no_review() {
    let (mut w, made) = begun(&[("USER.md", "- words\n")], "study");
    w.keep("d", "deck", &[1, 2], None);
    does(&mut w, Caller::default, "playbook_write", &adds("Learned first"));
    put(&w, "USER.md", "- other words\n");
    answers(&mut w, &made, 1);
    common::ai::show(&mut w, common::ai::long(1));
    w.settled();
    assert!(w.has("ai:review:undo-all"), "{:?}", w.said());
    let waits = w.hands.app.with(|host: &mut Tools, _| std::sync::Arc::clone(&host.talk.review));
    neue_pages::ai::hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:forget:everything");
    assert!(waits.lock().expect("held").is_none());
    for _ in 0..3 {
        w.settled();
        assert!(!w.has("ai:review:undo-all"), "{:?}", w.said());
    }
    assert!(get(&w, "USER.md").is_none() && get(&w, PLAYED).is_none());
}

/// Two of them, one under the other: neither is there once everything is forgotten.
#[test]
fn what_is_forgotten_is_in_no_review_under_another() {
    let (mut w, made) = begun(&[("guides/d.md", GUIDE)], "study");
    answers(&mut w, &made, 1);
    let change =
        |path: &str, what: &str| MemoryChange { path: path.into(), added: vec![what.into()], removed: Vec::new() };
    let review = |change| Review { before: Vec::new(), changes: vec![change] };
    talk(&mut w, |talk| {
        *talk.review.lock().expect("held") = Some(review(change("guides/d.md", "Plan: Hold two back")));
    });
    w.settled();
    learns(&mut w, "USER.md", "- Plays on Fridays\n");
    common::ai::show(&mut w, common::ai::long(1));
    w.settled();
    assert!(w.says("Plays on Fridays") && !w.says("Plan: Hold two back"), "{:?}", w.said());
    neue_pages::ai::hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    press(&mut w, "ai:forget:everything");
    for _ in 0..3 {
        w.settled();
        assert!(!w.has("ai:review:undo-all") && !w.says("Plan: Hold two back"), "{:?}", w.said());
    }
    // Nor does it come up once another is kept.
    talk(&mut w, |talk| {
        *talk.review.lock().expect("held") = Some(review(change("USER.md", "Plays on Sundays")));
    });
    w.settled();
    press(&mut w, "ai:review:keep");
    w.settled();
    assert!(!w.has("ai:review:keep") && !w.says("Plan: Hold two back"), "{:?}", w.said());
}

/// A study writes days apart: kept with its course, in no lesson's review.
#[test]
fn a_studys_playbook_is_kept_with_its_course() {
    let (mut w, made) = begun(&[], "study");
    w.keep("d", "deck", &[1, 2], None);
    let study = Study { course: "made-up".into(), deck: "d".into(), deck_name: "deck".into(), ..Study::default() };
    does(
        &mut w,
        move || Caller { study: Some(study), ..Caller::default() },
        "playbook_write",
        &adds("From the course"),
    );
    assert!(get(&w, "courses/made-up/wrote.json").expect("written down").contains("From the course"));
    answers(&mut w, &made, 1);
    common::ai::show(&mut w, common::ai::long(1));
    w.settled();
    assert!(!w.has("ai:review:keep"), "{:?}", w.said());
}
