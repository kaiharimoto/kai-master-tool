//! A file of Ai's that is there and could not be read just now is never taken for one that is not there (`UnreadFileTest`):
//! nothing is written over it, and whoever asked is told. Asked for through the policy, as a model asks.

mod common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::brain::brain_checks;
use neue_core::ai::chat::{AiSession, ChatTurn, ToolResult, ToolUse};
use neue_core::ai::course::course;
use neue_core::json::{Element, parse};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host, Study};

const LATER: &str = "could not be read just now, so nothing is written over it. Try again.";

fn asked(w: &mut Window, name: &str, input: &str) -> ToolResult {
    asked_by(w, Caller::default, name, input)
}

fn asked_by(w: &mut Window, caller: impl FnOnce() -> Caller + Send + 'static, name: &str, input: &str) -> ToolResult {
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, caller);
    for _ in 0..5_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

/// A saved deck on the builder, spoken of with `said`; and its id.
fn deck(said: &str) -> (Window, String) {
    let mut w = Window::over(Form::Desk, (1280, 800), 1.0, PageId::Builder);
    neue_pages::library::save_builder(&mut w.hands.app).expect("saved");
    let id = w.hands.app.builder.deck_id.clone().expect("a deck");
    let session = AiSession {
        turns: vec![ChatTurn::user(said, None, 1, Vec::new())],
        deck_id: Some(id.clone()),
        ..AiSession::new("conv-1")
    };
    w.hands.app.with(|host: &mut Host, _| host.talk.session = Some(session));
    (w, id)
}

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(&format!("ai/{}", path.rsplit_once('/').expect("a folder").0)).expect("made");
    root.write(&format!("ai/{path}"), text.as_bytes()).expect("written");
}

fn stood(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.read(&format!("ai/{path}")).ok().map(|bytes| String::from_utf8(bytes).expect("text"))
}

/// What is asked while no read reaches `path`, as while another program holds the file.
fn held(w: &mut Window, path: &str, name: &str, input: &str) -> ToolResult {
    w.hands.app.unread.hold(Some(path));
    let result = asked(w, name, input);
    w.hands.app.unread.hold(None);
    result
}

const OWN: &str = "# Guide\n\n- The person's line\n";

#[test]
fn a_guide_or_its_proofs_that_cannot_be_read_are_not_written_over() {
    let (mut w, deck) = deck("The Lantern opens 40% of my hands.");
    let (guide, proofs) = (format!("guides/{deck}.md"), format!("evidence/{deck}.json"));
    put(&w, &guide, OWN);
    put(&w, &proofs, "[]");
    let add = r#"{"action":"add","scope":"guide","text":"It opens 40% of hands."}"#;
    for path in [&guide, &proofs] {
        let result = held(&mut w, path, "memory", add);
        assert!(result.is_error && result.content.contains(&format!("ai/{path} {LATER}")), "{}", result.content);
        assert_eq!(stood(&w, &guide).as_deref(), Some(OWN), "{path}");
        assert_eq!(stood(&w, &proofs).as_deref(), Some("[]"), "{path}");
    }
    // Readable again, it is read and added to.
    let result = asked(&mut w, "memory", add);
    assert!(!result.is_error, "{}", result.content);
    let now = stood(&w, &guide).expect("a guide");
    assert!(now.contains("The person's line") && now.contains("It opens 40%"), "{now}");
}

#[test]
fn a_playbook_that_cannot_be_read_is_no_empty_one() {
    let (mut w, deck) = deck("The person says so.");
    let path = format!("playbooks/{deck}.json");
    let entry = |title: &str| {
        format!(
            "{{\"op\":\"add\",\"entry\":{{\"kind\":\"card\",\"title\":\"{title}\",\"body\":\"It starts the turn, and it is the \
             card to keep safe.\",\"cards\":[\"{title}\"],\"source\":\"the person\"}}}}"
        )
    };
    assert!(!asked(&mut w, "playbook_write", &entry("Made-up Lantern")).is_error);
    let had = stood(&w, &path).expect("a playbook");
    let write = held(&mut w, &path, "playbook_write", &entry("Made-up Heron"));
    assert!(write.is_error && write.content.starts_with("The playbook file could not be read"), "{}", write.content);
    assert_eq!(stood(&w, &path).as_deref(), Some(had.as_str()));
    let check = held(&mut w, &path, "playbook_check", r#"{"ids":["card-1"]}"#);
    assert!(check.content.starts_with("The playbook file could not be read"), "{}", check.content);
    assert!(!asked(&mut w, "playbook_write", &entry("Made-up Heron")).is_error);
}

#[test]
fn a_decks_brain_is_read_whole_or_not_at_all() {
    let (mut w, deck) = deck("Look at it.");
    let kept = [format!("guides/{deck}.md"), format!("evidence/{deck}.json"), brain_checks::path(&deck)];
    put(&w, &kept[0], OWN);
    put(&w, &kept[1], "[]");
    put(&w, &kept[2], "[]");
    let whole = asked(&mut w, "brain_state", "{}");
    assert!(!whole.is_error && whole.content.contains("guide: 1"), "{}", whole.content);
    for path in kept.iter().chain([&format!("playbooks/{deck}.json")]) {
        if stood(&w, path).is_none() {
            put(&w, path, &format!("{{\"deck\":\"{deck}\",\"entries\":[]}}"));
        }
        let part = held(&mut w, path, "brain_state", "{}");
        assert!(part.is_error && !part.content.contains("entries."), "{path}: {}", part.content);
    }
}

#[test]
fn notes_are_never_added_to_what_could_not_be_read() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    let text = "{\"id\":\"first\",\"start\":\"https://guides.example/first\",\"title\":\"Lanterns\",\"deckId\":\"deck-1\",\
                \"listed\":true,\"chapters\":[{\"n\":1,\"title\":\"Opening\",\"url\":\"https://guides.example/first/1\"}]}";
    put(&w, "courses/first/course.json", text);
    put(&w, &course::page_path("first", 1), "Lead with the Lantern.");
    let path = course::notes_path("first", 1);
    put(&w, &path, "Taken before.\n");
    let study = || Caller {
        study: Some(Study { course: "first".into(), deck: "deck-1".into(), ..Study::default() }),
        ..Caller::default()
    };
    w.hands.app.unread.hold(Some(&path));
    let added = asked_by(&mut w, study, "course_notes", r#"{"chapter":1,"notes":"More.","append":true}"#);
    assert!(added.is_error && added.content.contains(&format!("ai/{path} {LATER}")), "{}", added.content);
    assert_eq!(stood(&w, &path).as_deref(), Some("Taken before.\n"));
    // Notes taken again whole are made of nothing that was there: they are written whatever it is.
    let whole = asked_by(&mut w, study, "course_notes", r#"{"chapter":1,"notes":"Whole."}"#);
    w.hands.app.unread.hold(None);
    assert!(!whole.is_error, "{}", whole.content);
    assert_eq!(stood(&w, &path).as_deref(), Some("Whole.\n"));
}

#[test]
fn a_deck_copied_never_loses_what_the_copy_had() {
    let w = Window::bare(Form::Desk, (1280, 800), 1.0);
    put(&w, "guides/one.md", "- from\n");
    put(&w, "guides/copy.md", OWN);
    let app = &w.hands.app;
    app.unread.hold(Some("guides/copy.md"));
    neue_pages::tools::carry_learning(app, "one", "copy");
    assert!(app.unread.is("guides/copy.md"));
    app.unread.hold(None);
    assert_eq!(stood(&w, "guides/copy.md").as_deref(), Some(OWN));
    // Gone meanwhile, there is nothing to lose.
    app.folder.as_ref().expect("a folder").remove_file("ai/guides/copy.md").expect("gone");
    neue_pages::tools::carry_learning(app, "one", "copy");
    assert_eq!(stood(&w, "guides/copy.md").as_deref(), Some("- from\n"));
}

/// `Evidence.forBook`: a number the notes say is somebody's stands in the reader's guide only where its words say whose.
#[test]
fn a_chapters_number_somebody_said_is_said_to_be_theirs() {
    let (mut w, deck) = deck("Write it.");
    put(
        &w,
        &format!("guides/{deck}.md"),
        "# Guide\n\n- The deck wins 64.5% of games (per A Writer)\n- It draws 12.5% more\n",
    );
    let outline = asked(&mut w, "reader_guide", r#"{"action":"set_outline","chapters":[{"title":"In numbers"}]}"#);
    assert!(!outline.is_error, "{}", outline.content);
    let chapter = |text: &str| {
        format!(
            "{{\"action\":\"write_chapter\",\"chapter\":{{\"title\":\"In numbers\",\"summary\":\"Odds.\",\"sections\":[{{\
             \"title\":\"What is said\",\"blocks\":[{{\"type\":\"text\",\"text\":\"{text}\"}}]}}]}}}}"
        )
    };
    let bare = asked(&mut w, "reader_guide", &chapter("The deck wins 64.5% of games against the field."));
    assert!(bare.is_error && bare.content.contains("64.5"), "{}", bare.content);
    // The notes' own, stated as checked, stands as it is; the other with whose it is.
    let both = "The deck wins 64.5% of games against the field (per A Writer).";
    let said = asked(&mut w, "reader_guide", &chapter(both));
    assert!(!said.is_error, "{}", said.content);
}
