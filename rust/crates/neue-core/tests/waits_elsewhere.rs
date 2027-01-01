//! What a question tells another device of a write that waits (`neue_core::ai::crew::waits_elsewhere`): each thing by itself, where it stands
//! as it was written.

use neue_core::ai::crew::crew_review::{self, BOOK, CrewWrite, FILE, MEMORY, PLAYBOOK};
use neue_core::ai::crew::waits_elsewhere;
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::ai::questions::asking::{self, Ask, Held};
use neue_core::ai::questions::tray::{Asker, Deed, Tray, WROTE};

fn write(resource: &str) -> CrewWrite {
    CrewWrite {
        n: 3,
        task: "t1".into(),
        role: "worker".into(),
        tool: "a tool".into(),
        resource: resource.into(),
        words: String::new(),
        at: 0,
        path: String::new(),
        kind: MEMORY.into(),
        added: Vec::new(),
        removed: Vec::new(),
        entries: Vec::new(),
        before: None,
        after: None,
        state: "pending".into(),
        why: String::new(),
        outside: vec!["a made-up page".into()],
    }
}

/// The list of questions with the one about `w`, its prints `printed` or left out as before there were any.
fn asked(w: &CrewWrite, printed: bool) -> Tray {
    let list = |all: &[String]| all.iter().map(|one| format!("{one:?}")).collect::<Vec<_>>().join(",");
    let prints = if printed { format!(r#","prints":[{}]"#, list(&waits_elsewhere::prints(w))) } else { String::new() };
    let data = format!(r#"{{"resource":"{}","added":[{}]{prints}}}"#, w.resource, list(&w.added));
    let (of, key) = ("elsewhere/3".to_string(), "k".to_string());
    let deed = Deed { kind: WROTE.into(), of, data, key, was: String::new(), deck: String::new() };
    let ask = Ask {
        claim: "What it wrote is right".into(),
        why: "It did not say.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "No takes it out again.".into(),
        does: Some(deed),
        by: Asker { who: "crew".into(), run: "elsewhere".into(), task: "t1".into() },
        outside: w.outside.clone(),
        unlike: String::new(),
    };
    let Held::New(tray, _) = asking::hold(&Tray::of("d"), &ask, 5) else { panic!("held") };
    tray
}

/// What of `w` waits for another device whose `path` reads `text`.
fn there(w: &CrewWrite, printed: bool, path: &str, text: &str) -> Option<CrewWrite> {
    let told = waits_elsewhere::told(&asked(w, printed));
    assert_eq!((told.len(), told[0].of.as_str(), told[0].write.n), (1, "elsewhere", 3));
    waits_elsewhere::standing(&told[0], &|of| (of == path).then(|| text.to_string()))
}

fn ids(w: Option<CrewWrite>) -> Vec<String> {
    w.map(|w| w.entries.into_iter().map(|e| e.id).collect()).unwrap_or_default()
}

#[test]
fn a_memorys_entries_each_by_itself() {
    let w = CrewWrite { added: vec!["One.".into(), "Two.".into()], ..write("guide:d") };
    assert!(waits_elsewhere::prints(&w).is_empty(), "the question has them whole");
    let of = |text: &str| there(&w, true, "guides/d.md", text).map(|w| w.added).unwrap_or_default();
    assert_eq!(of("- Mine.\n- One.\n- Two.\n"), ["One.", "Two."]);
    assert_eq!(of("- Mine.\n- One, I say.\n- Two.\n"), ["Two."]);
    assert!(of("- Mine.\n").is_empty());
    // Where it only took something out nothing can be named, and the whole place is read so.
    let took = CrewWrite { removed: vec!["Old.".into()], ..write("guide:d") };
    assert!(there(&took, true, "guides/d.md", "- Mine.\n").is_some());
}

#[test]
fn a_playbooks_entries_each_by_itself() {
    let line = |id: &str, body: &str, more: &str| {
        format!(r#"{{"id":"{id}","kind":"PRINCIPLE","title":"Lanterns","body":"{body}"{more}}}"#)
    };
    let book = |all: &[String]| -> String { format!(r#"{{"deckId":"d","entries":[{}]}}"#, all.join(",")) };
    let read = |text: &str| -> Playbook { playbook::read(Some(text), "d").expect("a playbook") };
    let (own, a, b) = (line("p-1", "Mine.", ""), line("p-2", "Last.", ""), line("p-3", "First.", ""));
    let (was, is) = (read(&book(std::slice::from_ref(&own))), read(&book(&[own.clone(), a.clone(), b.clone()])));
    let w = crew_review::playbook(&write("playbook:d"), Some(&was), Some(&is)).expect("read").expect("changed");
    assert_eq!((w.kind.as_str(), waits_elsewhere::prints(&w).len()), (PLAYBOOK, 2));
    let path = playbook::path("d");
    let of = |printed: bool, all: &[String]| there(&w, printed, &path, &book(all));
    assert_eq!(ids(of(true, &[own.clone(), a.clone(), b.clone()])), ["p-2", "p-3"]);
    assert_eq!(ids(of(true, &[own.clone(), line("p-2", "Last, I say.", ""), b.clone()])), ["p-3"]);
    // A check of the app's own is no change of the person's.
    let checked =
        r#","confidence":"VERIFIED","updatedAt":9,"check":{"tool":"playbook_check","note":"It runs.","at":9}"#;
    assert_eq!(ids(of(true, &[own.clone(), line("p-2", "Last.", checked)])), ["p-2"]);
    assert!(of(true, std::slice::from_ref(&own)).is_none());
    // A question from before there were prints names none: all of it is read so.
    assert!(of(false, &[own]).is_some_and(|w| w.entries.is_empty() && w.path == path));
}

#[test]
fn a_guides_chapters_and_a_whole_file() {
    let chapter = |id: &str, title: &str| format!(r#"{{"id":"{id}","title":"{title}","sections":[]}}"#);
    let book = |all: &[String]| format!(r#"{{"title":"Made up","chapters":[{}]}}"#, all.join(","));
    let (own, new) = (chapter("c-1", "Mine"), chapter("c-2", "Agents"));
    let (was, is) = (book(std::slice::from_ref(&own)), book(&[own.clone(), new.clone()]));
    let w = crew_review::book(&write("deck:d"), Some(&was), Some(&is)).expect("read").expect("changed");
    assert_eq!(
        (w.kind.as_str(), waits_elsewhere::prints(&w).len()),
        (BOOK, 1),
        "never its order, which the person's own chapters are in"
    );
    let path = "guides/d.book.json";
    assert_eq!(ids(there(&w, true, path, &is)), ["c-2"]);
    let moved = book(&[new, chapter("c-9", "Another"), own.clone()]);
    assert_eq!(ids(there(&w, true, path, &moved)), ["c-2"]);
    assert!(there(&w, true, path, &book(&[own, chapter("c-2", "Agents, I say")])).is_none());

    let w = CrewWrite {
        path: "skills/tides/SKILL.md".into(),
        kind: FILE.into(),
        after: Some("# Tides".into()),
        ..write("skill:tides")
    };
    assert!(there(&w, true, "skills/tides/SKILL.md", "# Tides").is_some_and(|w| w.path == "skills/tides/SKILL.md"));
    assert!(there(&w, true, "skills/tides/SKILL.md", "# Tides, I say").is_none());
    assert!(there(&w, false, "skills/tides/SKILL.md", "# Tides, I say").is_some());
}

/// A question of anything else tells nothing, and neither does one that does not read.
#[test]
fn what_is_no_such_question() {
    let mut tray = asked(&CrewWrite { added: vec!["One.".into()], ..write("guide:d") }, true);
    let (_, q) = tray.questions.0.first_mut().expect("one");
    let deed = q.does.as_mut().expect("a change");
    (deed.kind, deed.data) = ("siding".into(), deed.data.clone());
    assert!(waits_elsewhere::told(&tray).is_empty());
}
