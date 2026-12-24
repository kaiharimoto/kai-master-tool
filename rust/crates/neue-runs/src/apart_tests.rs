//! An exam sat on a phone, by a model it reaches itself, and what a phone cannot run.

use std::sync::Arc;

use neue_core::ai::blind_work;
use neue_core::ai::exam::author_exam;
use neue_core::ai::exam::exam_brief;
use neue_pages::ai::setup::secret_name;
use neue_pages::study::ways::Phone;
use neue_pages::study::{self, Studies};
use neue_store::secrets::Secrets;
use serde_json::Value;

use super::Apart;
use crate::crews::tests::{Room, Says};

fn no_hold(_: &'static str, _: Option<(&str, &str)>) {}

/// A phone with a course the desk studied, and what its model was asked.
fn phone(mind: impl Fn(&str) -> Says + Send + Sync + 'static) -> (Room, Arc<std::sync::Mutex<Vec<String>>>) {
    let (mut room, asked) = Room::on(Some(no_hold), mind);
    let talk = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ui/ai/course.talk.json");
    let talk: Value = serde_json::from_str(&std::fs::read_to_string(talk).expect("the course")).expect("JSON");
    for (path, text) in talk["files"].as_object().expect("files") {
        if path.starts_with("ai/exams/") {
            continue;
        }
        room.root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        let text = text.as_str().expect("text").replace("<deck>", "deck-1");
        room.root.write(path, text.as_bytes()).expect("written");
    }
    let secrets = Secrets::new(room.root.clone(), None);
    assert!(secrets.get(&secret_name("c")).is_some());
    let apart = Apart::new(room.root.clone(), secrets, "1.2.3", false);
    let ways = Phone { says: |_| {}, models: Box::new(move |wanted| apart.model(wanted)) };
    study::opened_by(&mut room.host.app, Arc::new(ways));
    (room, asked)
}

fn sat(room: &mut Room) -> String {
    room.host.app.with(|studies: &mut Studies, app| {
        let course = studies.courses().remove(0);
        studies.sit(app, &course, false);
    });
    room.until("the exam's end", |room| {
        let studies = room.host.app.held::<Studies>()?;
        (!studies.sits()).then(|| studies.exam().line)
    })
}

#[test]
fn an_exam_is_sat_on_a_phone_by_a_model_it_reaches_itself() {
    let (mut room, asked) = phone(|body| {
        if body.contains("\"role\":\"tool\"") {
            Says::Words("Done.")
        } else {
            Says::Calls("exam_answer", r#"{"plays":[{"card":"Made-up Kettle"}],"why":"It searches."}"#)
        }
    });
    assert_eq!(exam_brief::answer().name, "exam_answer");
    let line = sat(&mut room);
    let kept = room.root.read(&format!("ai/{}", author_exam::path("deck-1"))).expect("its result is kept");
    let runs = author_exam::read(Some(&String::from_utf8(kept).expect("words")));
    let [run] = &runs[..] else { panic!("one sitting: {runs:?}") };
    assert!(!run.answers.is_empty() && run.answers.iter().all(|a| !a.missed && a.why == "It searches."), "{line}");
    assert!(line.contains(&run.words()), "{line}");
    let asked = asked.lock().expect("held");
    assert!(asked.len() >= run.answers.len() && asked.iter().all(|body| !body.contains("browser_open")));
}

/// A plan's command-line app is not a phone's, and says so in the words the panel does; Codex is refused before that.
#[test]
fn a_command_line_app_sits_none_on_a_phone() {
    let (mut room, asked) = phone(|_| Says::Words("Never asked."));
    let on = |room: &mut Room, provider: &str| {
        room.host.app.update_settings(|s| s.ai.connections[0].provider = provider.into());
    };
    on(&mut room, "codex");
    assert_eq!(sat(&mut room), blind_work::refusal(Some("codex"), "The exam").expect("refused"));
    on(&mut room, "claude-code");
    room.host.app.with(|studies: &mut Studies, app| {
        let course = studies.courses().remove(0);
        studies.sit(app, &course, false);
    });
    room.until("why", |room| {
        let line = room.host.app.held::<Studies>()?.exam().line;
        line.contains("runs on the desktop app only.").then_some(())
    });
    room.host.app.with(|studies: &mut Studies, _| studies.stop_exam());
    assert!(asked.lock().expect("held").is_empty());
}
