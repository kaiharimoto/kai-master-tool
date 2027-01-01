//! What stands of the courses while none of them is being studied: what an address may be, what is offered as the app opens, and what
//! is left of them as Ai is turned off, told to forget, or a deck of theirs goes.

use super::*;

const STOPPED: &str = "Stopped.";

/// A course in `state` with `more` of its own, written where the app keeps it.
fn kept(root: &DataRoot, id: &str, state: &str, more: &Value) -> Value {
    let mut of = json!({
        "id": id, "start": format!("https://guides.example.com/{id}"), "title": id, "deckId": "lantern-deck",
        "listed": true, "state": state, "createdAt": 5, "updatedAt": 5, "distilled": true, "distilDepth": 9,
        "guideBefore": "- Before.", "replaysDistilled": true,
    });
    of.as_object_mut().expect("a course").extend(more.as_object().expect("more").clone());
    root.create_dir(&format!("ai/courses/{id}")).expect("made");
    root.write(&format!("ai/courses/{id}/course.json"), of.to_string().as_bytes()).expect("written");
    of
}

/// The course `id` as its file has it.
fn now(root: &DataRoot, id: &str) -> course::Course {
    let text = root.read(&format!("ai/courses/{id}/course.json")).expect("kept");
    course::read(Some(&String::from_utf8(text).expect("words"))).expect("a course")
}

fn app() -> (Played, Window, DataRoot) {
    let (cards, given, _) = short(&[]);
    let (played, w) = begun(&cards, &given, None);
    let root = root_of(&w);
    (played, w, root)
}

#[test]
fn a_course_begins_at_an_address_of_its_own_and_at_no_other() {
    let (played, mut w, root) = app();
    let problem = |w: &mut Window| studies(w, |s, _| s.shown().problem).unwrap_or_default();
    for address in ["", "  ", "guides.example.com/x", "ftp://guides.example.com/x", "https://", "https:///x", "https:/"]
    {
        assert!(studies(&mut w, |s, app| s.prepare(app, address)).is_none(), "{address:?}");
        assert_eq!(problem(&mut w), "That is not a course's address.", "{address:?}");
    }
    let deck = w.hands.app.builder.deck_id.take();
    assert!(studies(&mut w, |s, app| s.prepare(app, "https://guides.example.com/x")).is_none());
    assert_eq!(problem(&mut w), "Save the deck first: the course is studied for its guide.");
    w.hands.app.builder.deck_id = deck;
    assert!(studies(&mut w, |s, _| s.courses()).is_empty(), "nothing is kept of what did not begin");

    // Another deck's course from the same address, and this deck's from another, are not gone on with.
    kept(&root, "x", "PAUSED", &json!({ "deckId": "other" }));
    kept(&root, "y", "PAUSED", &json!({}));
    let made = studies(&mut w, |s, app| s.prepare(app, " HTTP://guides.example.com/x ")).expect("begun");
    assert_eq!(made.start, "https://guides.example.com/x");
    assert!(made.id != "x" && made.id != "y" && made.guide_before.as_deref() == Some(""));
    assert_eq!(
        (now(&root, &made.id).state, now(&root, &made.id).deck_name.as_str()),
        (CourseState::Paused, "Lanterns")
    );
    let shown = studies(&mut w, |s, _| s.shown());
    assert_eq!(shown.line, "Log in to the course in the browser window, then press Begin.");
    assert!(shown.problem.is_none() && shown.awaiting_login, "what went wrong before is not said any more");
    settle(&mut w, &played, "the browser", |_| {
        played.0.seen.lock().unwrap().log.iter().any(|l| l["did"] == "opened the browser")
    });
    // The same again goes on with it.
    let again = studies(&mut w, |s, app| s.prepare(app, "https://guides.example.com/x")).expect("gone on with");
    assert_eq!(again.id, made.id);
    assert!(studies(&mut w, |s, _| s.shown().line).ends_with("then press Begin: it goes on from where it stopped."));
    assert_eq!(studies(&mut w, |s, _| s.courses()).len(), 3);
}

/// Ai turned off lets go of its browser and its login, and of nothing that is kept; told to forget, every course is left stopped
/// with nothing to review, and a finished one finished.
#[test]
fn ai_told_to_forget_leaves_every_course_stopped_and_reviewed() {
    let (_, mut w, root) = app();
    kept(&root, "done", "DONE", &json!({ "note": "All of it." }));
    kept(&root, "going", "STUDYING", &json!({ "retryAt": 77, "tries": 3, "note": "Waiting." }));
    let before = (now(&root, "done"), now(&root, "going"));
    studies(&mut w, |s, app| s.prepare(app, "https://guides.example.com/going")).expect("gone on with");
    assert!(studies(&mut w, |s, _| s.shown().awaiting_login));
    assert_eq!(studies(&mut w, |s, _| s.let_go(false)), 0);
    let shown = studies(&mut w, |s, _| s.shown());
    assert!(!shown.awaiting_login && shown.current.is_some());
    assert_eq!((now(&root, "done"), now(&root, "going")), before);

    assert_eq!(studies(&mut w, |s, _| s.let_go(true)), 0);
    let (done, going) = (now(&root, "done"), now(&root, "going"));
    assert_eq!((done.state, done.note.as_str()), (CourseState::Done, "All of it."));
    assert_eq!((going.state, going.note.as_str()), (CourseState::Blocked, STOPPED));
    assert_eq!((going.retry_at, going.tries), (0, 0));
    for c in [done, going] {
        assert!(c.reviewed && c.guide_before.as_deref() == Some(""), "{}", c.id);
    }
    let shown = studies(&mut w, |s, _| s.shown());
    assert!(shown.current.is_none() && shown.line.is_empty());

    // One that reads, and is held as it is to be written, is told of.
    root.refuse_after("ai/courses/going/course.json", 2, 1);
    assert_eq!(studies(&mut w, |s, _| s.let_go(true)), 1);
}

/// What is offered as the app opens: a study that was going first, else the finished one not reviewed, else what the person can mend.
#[test]
fn the_app_opens_on_the_course_that_was_left() {
    let on = |w: &mut Window| {
        w.hands.app.with(Studies::reopen);
        let shown = studies(w, |s, _| s.shown());
        (shown.current.map(|c| c.id).unwrap_or_default(), shown.line)
    };
    let review = |w: &mut Window| w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().is_some());
    let wrote = |root: &DataRoot| {
        root.create_dir("ai/guides").expect("made");
        root.write("ai/guides/lantern-deck.md", b"- Before.\n- Since.\n").expect("written");
    };

    // Stopped by the person: nothing is offered of it, and what it wrote is reviewed.
    let (_, mut w, root) = app();
    wrote(&root);
    kept(&root, "stopped", "BLOCKED", &json!({ "note": STOPPED }));
    assert_eq!(on(&mut w), (String::new(), String::new()));
    assert!(review(&mut w), "what it wrote is put before the person");

    // Blocked on what can be mended: it is on show with why, and there is nothing to review yet.
    let (_, mut w, root) = app();
    wrote(&root);
    kept(&root, "blocked", "BLOCKED", &json!({ "note": "No key is set." }));
    assert_eq!(on(&mut w), ("blocked".into(), "No key is set.".into()));
    assert!(!review(&mut w));
    // A paused one goes before it, and is begun by nobody.
    kept(&root, "paused", "PAUSED", &json!({ "note": "Waiting for you to log in to the course, then Begin." }));
    let (id, line) = on(&mut w);
    assert_eq!(id, "paused");
    assert!(line.contains("Go on opens it") && !runs(&mut w), "{line}");
    assert_eq!(now(&root, "paused").state, CourseState::Paused);

    // Reviewed already, it is not put before them again.
    let (_, mut w, root) = app();
    wrote(&root);
    kept(&root, "stopped", "BLOCKED", &json!({ "note": STOPPED, "reviewed": true }));
    on(&mut w);
    assert!(!review(&mut w));
}

/// The spending cap there was before 1.1.46 is gone, and a course that it stopped goes on; one that says the same by another state
/// is left.
#[test]
fn a_course_the_old_cap_stopped_goes_on() {
    const CAP: &str = "It has spent what you allowed it. Raise the limit to go on.";
    let (_, mut w, root) = app();
    // With Ai off none is begun, and how each stands can be read.
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    kept(&root, "capped", "BLOCKED", &json!({ "note": CAP }));
    kept(&root, "other", "BLOCKED", &json!({ "note": "No key is set." }));
    kept(&root, "done", "DONE", &json!({ "note": CAP, "reviewed": true }));
    w.hands.app.with(Studies::reopen);
    let stands = |id: &str| (now(&root, id).state, now(&root, id).note);
    assert_eq!(stands("capped"), (CourseState::Studying, String::new()));
    assert_eq!(stands("other"), (CourseState::Blocked, "No key is set.".into()));
    assert_eq!(stands("done"), (CourseState::Done, CAP.into()));
    assert!(!runs(&mut w));
}

/// A deck goes, and with it what the courses for it wrote: none of them is to be reviewed, and no other deck's is touched.
#[test]
fn a_deck_that_goes_takes_the_reviews_of_its_courses_and_no_others() {
    let (_, mut w, root) = app();
    kept(&root, "one", "DONE", &json!({}));
    kept(&root, "two", "DONE", &json!({}));
    kept(&root, "theirs", "DONE", &json!({ "deckId": "other" }));
    let before = now(&root, "theirs");
    library::delete(&mut w.hands.app, "lantern-deck").expect("deleted");
    for id in ["one", "two"] {
        let c = now(&root, id);
        assert!(c.reviewed && c.state == CourseState::Done && c.guide_before.as_deref() == Some(""), "{id}");
    }
    assert_eq!(now(&root, "theirs"), before);
}
