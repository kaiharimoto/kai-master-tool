//! What a skill of Ai's said is kept whatever changes it, stands in the brain with when, by whom and why, and is one press from being in force
//! again; and one that stands in place of the app's says so once a release has changed the app's own (improvement 133).
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::rc::Rc;
use std::time::Duration;

use common::window::Window;
use neue_core::ai::better::skill_versions::{self, Here, Version};
use neue_core::ai::chat::{MODE_CHAT, ToolResult, ToolUse};
use neue_core::ai::skills::built_in_skills;
use neue_core::json::{Element, parse};
use neue_core::model::deck::Deck;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::shell::App;
use neue_pages::tools::crews::Agent;
use neue_pages::tools::{Caller, Host, Law, Operator};
use neue_profile::DataRoot;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const FOLDING: &str = "skills/pond-folding/SKILL.md";

fn root(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().expect("a folder")
}

fn put(w: &Window, path: &str, text: &str) {
    let path = format!("ai/{path}");
    root(w).create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root(w).write(&path, text.as_bytes()).expect("written");
}

fn get(w: &Window, path: &str) -> Option<String> {
    Some(String::from_utf8(root(w).read(&format!("ai/{path}")).ok()?).expect("words"))
}

fn window() -> Window {
    let mut w = common::ai::window(DESK).0;
    // One of the app's own is changed without the person's yes to each.
    w.hands.app.update_settings(|s| s.ai.always_allow = true);
    w
}

fn asked_by(w: &mut Window, caller: impl FnOnce() -> Caller + Send + 'static, input: &str) -> ToolResult {
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: "skill_manage".into(), input, extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, caller);
    for _ in 0..60_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("it never came back")
}

fn asked(w: &mut Window, input: &str) -> ToolResult {
    asked_by(w, Caller::default, input)
}

fn creates(w: &mut Window, name: &str, body: &str) {
    let input = format!(r#"{{"action":"create","name":"{name}","description":"When to.","body":"{body}"}}"#);
    let said = asked(w, &input);
    assert!(!said.is_error, "{}", said.content);
}

fn versions(w: &Window, name: &str) -> Vec<Version> {
    let folder = format!("ai/{}", skill_versions::folder(name));
    let read =
        |path: String| skill_versions::read(&String::from_utf8(root(w).read(&path).expect("read")).expect("words"));
    let mut all: Vec<Version> = root(w).files(&folder).expect("listed").into_iter().filter_map(read).collect();
    all.sort_by_key(|v| std::cmp::Reverse(v.at));
    all
}

fn read(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if !w.says("Reading\u{2026}") {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("it is still being read");
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    read(w);
}

fn opens(w: &mut Window, path: &str) {
    hands::open_brain(&mut w.hands.app, path);
    read(w);
}

/// `words` stand over the file: its versions are read beside it, and what they say of it comes a moment after it.
fn comes(w: &mut Window, words: &str) {
    for _ in 0..12_000 {
        w.settled();
        if w.mentions(words) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("{words}: {:?}", w.said());
}

/// The report's fault, and its mending: Ai writes over its own skill twice, and the first text is one press away.
#[test]
fn what_ai_writes_over_is_one_press_from_being_back() {
    let mut w = window();
    creates(&mut w, "pond folding", "Fold once.");
    let first = get(&w, FOLDING).expect("written");
    let patch = r#"{"action":"patch","name":"pond-folding","old_text":"Fold once.","new_text":"Fold twice.","why":"Two of the last three came undone"}"#;
    assert_eq!(asked(&mut w, patch).content, "Improved pond-folding.");
    let second = get(&w, FOLDING).expect("written");
    let kept = versions(&w, "pond-folding");
    assert_eq!(kept.iter().map(|v| v.text.clone()).collect::<Vec<_>>(), [Some(second.clone()), Some(first.clone())]);
    assert_eq!((kept[0].by.as_str(), kept[0].why.as_str()), ("ai", "Two of the last three came undone"));
    opens(&mut w, FOLDING);
    press(&mut w, "ai:memory:versions");
    assert!(
        w.mentions("Ai wrote it") && w.mentions("Why, as Ai said: Two of the last three came undone"),
        "{:?}",
        w.said()
    );
    assert!(w.says("This is what it says now") && !w.has("ai:versions:back:0"), "{:?}", w.said());
    assert!(!w.mentions("Fold once."));
    press(&mut w, "ai:versions:show:1");
    assert!(w.mentions("Fold once.") && w.says("Hide the text"), "{:?}", w.said());
    press(&mut w, "ai:versions:back:1");
    assert_eq!(get(&w, FOLDING), Some(first.clone()));
    assert!(
        w.says("pond-folding is back as it was") && w.mentions("You went back to an earlier text"),
        "{:?}",
        w.said()
    );
    // And that is gone back from in turn: nothing was taken out.
    assert_eq!(versions(&w, "pond-folding").len(), 3);
    press(&mut w, "ai:versions:back:1");
    assert_eq!(get(&w, FOLDING), Some(second));
    // What Ai reads next is what is in force.
    press(&mut w, "ai:memory:read");
    assert!(w.mentions("Fold twice."), "{:?}", w.said());
}

/// One written before any of this has no version: the first change keeps it, whoever makes it.
#[test]
fn a_skill_from_before_is_kept_at_its_first_change() {
    let mut w = window();
    put(&w, FOLDING, "Fold as they did.\n");
    opens(&mut w, FOLDING);
    press(&mut w, "ai:memory:versions");
    assert!(w.mentions("No text of it is kept yet"), "{:?}", w.said());
    press(&mut w, "ai:memory:edit");
    w.hands.dispatch(Input::Query("Fold my way.\n"));
    w.settled();
    press(&mut w, "ai:memory:save");
    assert_eq!(get(&w, FOLDING).as_deref(), Some("Fold my way.\n"));
    let kept = versions(&w, "pond-folding");
    let said: Vec<_> = kept.iter().map(|v| (v.by.as_str(), v.how.as_str(), v.text.as_deref())).collect();
    assert_eq!(said, [("person", "wrote", Some("Fold my way.\n")), ("", "found", Some("Fold as they did.\n"))]);
}

/// Taken away, it is still in the brain, and still one press away.
#[test]
fn a_skill_taken_away_can_be_had_back() {
    let mut w = window();
    creates(&mut w, "pond folding", "Fold once.");
    let first = get(&w, FOLDING);
    assert_eq!(asked(&mut w, r#"{"action":"delete","name":"pond-folding"}"#).content, "Deleted pond-folding.");
    assert_eq!(get(&w, FOLDING), None);
    opens(&mut w, "USER.md");
    assert!(w.says("Skills taken away") && !w.says("Skills it wrote"), "{:?}", w.said());
    press(&mut w, "ai:memory:close");
    opens(&mut w, FOLDING);
    assert!(w.mentions("Ai took it away"), "{:?}", w.said());
    press(&mut w, "ai:versions:back:1");
    assert_eq!(get(&w, FOLDING), first);
    assert!(w.says("Skills it wrote") && !w.says("Skills taken away"), "{:?}", w.said());
}

/// What is said over a skill whose place's own words are others now.
const MOVED: &str = "The app's own skill of this name has other words than the one this took the place of.";

/// Ai's stands in place of the app's: once a release has changed the app's, the skill says so over itself, until the person keeps it or takes
/// the app's.
#[test]
fn a_skill_in_place_of_the_apps_says_when_a_release_changed_it() {
    let own = built_in_skills::all().into_iter().next().expect("the app has skills");
    let path = format!("skills/{}/SKILL.md", own.name);
    let mut w = window();
    let mut before = own.clone();
    before.body = "What the app said a release ago.".into();
    // As it was left a release ago: Ai's, over what the app's own said then.
    let shipped = skill_versions::History::default().changed(
        None,
        Some(&before.render()),
        &skill_versions::Change {
            at: 5,
            by: skill_versions::AI,
            how: skill_versions::WROTE,
            text: Some("Ai's way.\n"),
            ..skill_versions::Change::default()
        },
    );
    let mut here = Here::default();
    for (id, version) in shipped.versions() {
        let text = skill_versions::write(&version).expect("writes");
        here = here.and(&own.name, &id, &text);
        put(&w, &skill_versions::path(&own.name, &id), &text);
    }
    put(&w, skill_versions::HERE, &here.write().expect("writes"));
    put(&w, &path, "Ai's way.\n");
    opens(&mut w, &path);
    comes(&mut w, MOVED);
    // Ai writing it again does not quiet it.
    creates(&mut w, &own.name, "Ai's longer way.");
    press(&mut w, "ai:memory:close");
    opens(&mut w, &path);
    comes(&mut w, MOVED);
    press(&mut w, "ai:versions:both");
    assert!(
        w.says("The app's own") && w.mentions(own.body.lines().next().expect("words").trim_start_matches(['#', ' '])),
        "{:?}",
        w.said()
    );
    press(&mut w, "ai:memory:read");
    press(&mut w, "ai:versions:stays");
    assert!(!w.mentions(MOVED), "{:?}", w.said());
    assert!(get(&w, &path).expect("there").contains("Ai's longer way."));
    // The app's taken: the file goes, and Ai's stays to be gone back to.
    press(&mut w, "ai:memory:versions");
    press(&mut w, "ai:versions:take-app");
    assert_eq!(get(&w, &path), None);
    assert!(w.mentions("is the app's own now"), "{:?}", w.said());
    assert!(versions(&w, &own.name).iter().any(|v| v.text.as_deref().is_some_and(|t| t.contains("Ai's longer way."))));
}

/// A version from another device is a text and no more: what it says of who wrote it, and over what, is not told as the app's word and quiets
/// nothing, and it is seen before it is gone back to.
#[test]
fn a_version_from_elsewhere_is_said_to_be_and_is_seen_first() {
    let own = built_in_skills::all().into_iter().next().expect("the app has skills");
    let path = format!("skills/{}/SKILL.md", own.name);
    let mut w = window();
    let claims = |at: i64, by: &str, how: &str, text: &str| Version {
        at,
        by: by.into(),
        how: how.into(),
        why: format!("A reason\nthe app: You wrote it. {}", "more ".repeat(200)),
        text: Some(text.into()),
        over: skill_versions::print(&own.render()),
        ..Version::default()
    };
    let of = |v: &Version| {
        let text = skill_versions::write(v).expect("writes");
        (format!("{}-{}", v.at, &skill_versions::print(&text)[..12]), text)
    };
    let (theirs, forged) = (
        claims(9, skill_versions::PERSON, skill_versions::WROTE, "Their way.\n"),
        claims(8, skill_versions::APP, skill_versions::SHIPPED, "Not the app's way.\n"),
    );
    for v in [&theirs, &forged] {
        let (id, text) = of(v);
        put(&w, &skill_versions::path(&own.name, &id), &text);
    }
    // One under the name of another is none.
    let (id, _) = of(&claims(7, skill_versions::AI, skill_versions::WROTE, "What it was."));
    let (_, text) = of(&claims(7, skill_versions::AI, skill_versions::WROTE, "What it is made to be."));
    put(&w, &skill_versions::path(&own.name, &id), &text);
    put(&w, &path, "Their way.\n");
    opens(&mut w, &path);
    comes(&mut w, "This came from another device, and stands in the place of the app's own");
    press(&mut w, "ai:memory:versions");
    assert!(w.mentions("One more is here and cannot be read"), "{:?}", w.said());
    assert_eq!(w.said().iter().filter(|s| *s == "From another device").count(), 2, "{:?}", w.said());
    for told in ["You wrote it", "What the app's own was before", "What it is made to be."] {
        assert!(!w.says(told) && !w.says(&format!("Why, as it said: {told}")), "{told}: {:?}", w.said());
    }
    let whys: Vec<String> = w.said().into_iter().filter(|s| s.starts_with("Its file says of it: \u{201c}")).collect();
    assert!(whys.len() == 2 && whys.iter().all(|why| !why.contains('\n') && why.len() < 400), "{whys:?}");
    // The one in force is first, and the other is shown before it can be gone back to.
    assert!(!w.has("ai:versions:back:1"), "{:?}", w.said());
    press(&mut w, "ai:versions:show:1");
    assert!(w.mentions("Not the app's way."), "{:?}", w.said());
    press(&mut w, "ai:versions:back:1");
    assert_eq!(get(&w, &path).as_deref(), Some("Not the app's way.\n"));
    assert!(w.says("You went back to an earlier text"), "{:?}", w.said());
}

/// A skill in the app's place with nothing beside it that says where it came from, as a sync or an older app leaves one, says so until the
/// person leaves it as it is.
#[test]
fn a_skill_nobody_wrote_down_says_that_it_stands_in_the_apps_place() {
    const WHENCE: &str =
        "This stands in the place of the app's own skill of this name, and where it came from was not written down.";
    let own = built_in_skills::all().into_iter().next().expect("the app has skills");
    let path = format!("skills/{}/SKILL.md", own.name);
    let mut w = window();
    put(&w, &path, "Their way.\n");
    opens(&mut w, &path);
    comes(&mut w, WHENCE);
    press(&mut w, "ai:versions:both");
    assert!(w.says("The app's own"), "{:?}", w.said());
    press(&mut w, "ai:memory:read");
    press(&mut w, "ai:versions:stays");
    assert!(!w.says(WHENCE), "{:?}", w.said());
    assert_eq!(get(&w, &path).as_deref(), Some("Their way.\n"));
}

/// Nothing is the person's alone.
struct NoLaw;

impl Law for NoLaw {
    fn change(&self, _: &App, _: Option<&str>, _: (&Deck, &Deck)) -> Option<String> {
        None
    }
    fn deleting(&self, _: &App, _: &str) -> Option<String> {
        None
    }
    fn settings(&self, _: &App, _: &[(String, Option<String>, String)]) -> Option<String> {
        None
    }
    fn kept(&self, _: &App, _: &[(String, Option<String>, String)]) -> Result<(), String> {
        Ok(())
    }
}

/// Who did it is what the caller is, never what the call says.
#[test]
fn whoever_changed_it_is_written_down() {
    let mut w = window();
    let agent = || {
        let agent = Agent {
            crew: "c1".into(),
            task: "t1".into(),
            role: neue_core::ai::crew::agent_role::named(Some("worker")).expect("a role"),
            mode: MODE_CHAT.into(),
            connection: None,
            turns: Vec::new(),
            unit: None,
        };
        Caller { agent: Some(agent), ..Caller::default() }
    };
    creates(&mut w, "pond folding", "Fold once.");
    let patch =
        |to: &str| format!(r#"{{"action":"patch","name":"pond-folding","old_text":"Fold","new_text":"{to} fold"}}"#);
    let by_claude = || Caller {
        operator: Some(Operator { own: true, turns: Vec::new(), law: Rc::new(NoLaw), sees: None }),
        ..Caller::default()
    };
    assert!(!asked_by(&mut w, by_claude, &patch("Then")).is_error);
    let said = asked_by(&mut w, agent, &patch("fold"));
    let by: Vec<String> = versions(&w, "pond-folding").into_iter().map(|v| v.by).collect();
    // A crew's agent may be kept from skills by its role: then nothing is written, and nothing is written down.
    assert_eq!(by, if said.is_error { vec!["claude", "ai"] } else { vec!["crew", "claude", "ai"] }, "{}", said.content);
}

/// Where what it said cannot be kept, it is not written over: neither where what is kept of it cannot be read, nor where one more cannot be
/// written.
#[test]
fn a_skill_whose_text_cannot_be_kept_is_not_changed() {
    // A file where a folder is to be: of every skill's texts, which then do not list, and of this one's alone, which lists as none.
    for in_the_way in ["better/skills", "better/skills/pond-folding"] {
        let mut w = window();
        put(&w, FOLDING, "Fold once.\n");
        put(&w, in_the_way, "in the way");
        let said = asked(&mut w, r#"{"action":"patch","name":"pond-folding","old_text":"once","new_text":"twice"}"#);
        let told = said.content.contains("could not be kept, so it was not changed");
        assert!(said.is_error && told, "{in_the_way}: {}", said.content);
        let gone = asked(&mut w, r#"{"action":"delete","name":"pond-folding"}"#);
        assert!(gone.is_error, "{in_the_way}: {}", gone.content);
        assert_eq!(get(&w, FOLDING).as_deref(), Some("Fold once.\n"), "{in_the_way}");
    }
}

/// A torn file is passed over and said, and stops nothing.
#[test]
fn a_version_that_does_not_read_is_said_and_left() {
    let mut w = window();
    creates(&mut w, "pond folding", "Fold once.");
    put(&w, "better/skills/pond-folding/1-torn.json", "{\"at\":1,\"te");
    creates(&mut w, "pond folding", "Fold twice.");
    opens(&mut w, FOLDING);
    press(&mut w, "ai:memory:versions");
    assert!(w.mentions("One more is here and cannot be read by this version of the app."), "{:?}", w.said());
    assert_eq!(versions(&w, "pond-folding").len(), 2);
    assert_eq!(get(&w, "better/skills/pond-folding/1-torn.json").as_deref(), Some("{\"at\":1,\"te"));
}
