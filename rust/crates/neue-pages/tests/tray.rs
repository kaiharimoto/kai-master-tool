//! The question tray in the window (IMPROVEMENTS 126): Ai asks and goes on, the person answers one question at a time, and only their own
//! controls do.

use neue_pages_common as common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{self, ToolResult, ToolUse};
use neue_core::ai::crew::agent_role;
use neue_core::ai::questions::tray::{self, Question, State, Tray};
use neue_core::json::{Element, parse};
use neue_pages::builder::Form;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::crews::{Agent, Before, BookWrite, Crews, NoCrews, Read, Waits, Wrote};
use neue_pages::tools::{Caller, Host, Study};

const ASK: &str = r#"{"claim":"The Harbour goes before the Lantern.","why":"It lost every game the other way round.",
    "changes":"The first line of the playbook starts with it.","for":["Lost 3 of 3 (duel_records)"],"against":["One seminar says otherwise"]}"#;

/// The deck open on the builder.
const DECK: &str = "deck-1";

fn window(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::over(form, size, density, PageId::Builder);
    w.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.connections =
            vec![neue_core::kotlinx::constant(r#"{"id":"c1","provider":"ollama","label":"Lamp","model":"paper"}"#)];
    });
    w.keep(DECK, "Lanterns", &[1, 2], None);
    w.hands.app.builder.deck_id = Some(DECK.into());
    w.settled();
    w
}

fn desk() -> Window {
    window(Form::Desk, (1920, 1080), 1.0)
}

fn call(w: &mut Window, name: &str, input: &str, caller: impl FnOnce() -> Caller + Send + 'static) -> ToolResult {
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, caller);
    for _ in 0..60_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

fn asks(w: &mut Window, input: &str) -> ToolResult {
    call(w, "hold_question", input, Caller::default)
}

fn other(claim: &str) -> String {
    ASK.replace("The Harbour goes before the Lantern.", claim)
}

/// The file of its questions.
fn file() -> String {
    format!("ai/{}", tray::path(DECK))
}

fn kept(w: &Window) -> Tray {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(&file()).ok().and_then(|b| tray::read(std::str::from_utf8(&b).ok()?)).unwrap_or_else(|| Tray::of(""))
}

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(path, text.as_bytes()).expect("written");
}

/// Presses what is called so now, whatever question it is of.
fn press(w: &mut Window, what: &str) {
    let name = w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with(what));
    w.click(&name.unwrap_or_else(|| panic!("no {what}: {:?}", w.said())));
}

fn states(w: &Window) -> Vec<State> {
    kept(w).all().map(Question::state).collect()
}

#[test]
fn ai_asks_and_goes_on_and_the_person_answers_when_they_are_there() {
    let mut w = desk();
    assert!(!w.has("ai:tray"), "nothing waits");
    let said = asks(&mut w, ASK);
    assert!(!said.is_error && said.content.contains("Go on with other work"), "{}", said.content);
    assert_eq!(states(&w), [State::Open]);
    assert!(w.mentions("1 question for you"), "{:?}", w.said());
    assert!(!asks(&mut w, &other("Two Moths are enough for the deck")).is_error);
    w.click("ai:tray");
    for words in [
        "2 left",
        "The Harbour goes before the Lantern.",
        "It lost every game the other way round.",
        "Lost 3 of 3 (duel_records)",
        "One seminar says otherwise",
        "The first line of the playbook starts with it.",
    ] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    assert!(!w.mentions("Two Moths"), "one at a time");
    w.click("tray:why");
    w.typed("Only going second");
    press(&mut w, "tray:no:");
    let answer = kept(&w).all().find_map(|q| q.answer().cloned()).expect("answered");
    assert_eq!((answer.kind.as_str(), answer.words.as_str(), answer.via.as_str()), ("no", "Only going second", "desk"));
    assert!(!w.mentions("Two Moths") && w.mentions("You said no"), "{:?}", w.said());
    w.click("tray:next");
    assert!(w.mentions("Two Moths") && !w.mentions("Only going second"), "{:?}", w.said());
    // Its words go with the answer they were for.
    press(&mut w, "tray:yes:");
    let words: Vec<String> = kept(&w).all().filter_map(|q| Some(q.answer()?.words.clone())).collect();
    assert_eq!(words, ["Only going second", ""]);
    assert_eq!(states(&w), [State::No, State::Yes]);
    // The same is not asked again, and Ai reads what was said.
    let again = asks(&mut w, ASK);
    assert!(!again.is_error && again.content.contains("no, \u{201c}Only going second\u{201d}"), "{}", again.content);
    let read = call(&mut w, "held_questions", "{}", Caller::default);
    assert!(
        read.content.contains("Only going second") && read.content.contains("the person said yes"),
        "{}",
        read.content
    );
    assert_eq!(read.summary, "Read the questions: 0 questions waiting");
    w.click("tray:close");
    assert!(!w.has("ai:tray"));
}

#[test]
fn an_answer_is_taken_back_where_it_was_given_and_among_the_others() {
    let mut w = desk();
    asks(&mut w, ASK);
    asks(&mut w, &other("Two Moths are enough for the deck"));
    w.click("ai:tray");
    press(&mut w, "tray:yes:");
    press(&mut w, "tray:back:");
    assert_eq!(states(&w), [State::Open, State::Open]);
    press(&mut w, "tray:later:");
    assert!(w.mentions("It comes after all the others now."), "{:?}", w.said());
    w.click("tray:next");
    assert!(w.mentions("Two Moths"), "put off, it comes last: {:?}", w.said());
    press(&mut w, "tray:no:");
    w.click("tray:next");
    press(&mut w, "tray:yes:");
    assert!(w.mentions("Nothing else waits for you.") && !w.has("tray:next"));
    w.click("tray:answered");
    assert!(w.mentions("The Harbour goes before the Lantern.") && w.mentions("Two Moths"), "{:?}", w.said());
    press(&mut w, "tray:back:");
    assert_eq!(states(&w).iter().filter(|s| **s == State::Open).count(), 1);
    w.click("tray:waiting");
    assert!(w.mentions("The Harbour goes"), "the last one answered is the first there");
}

/// A second press in the same place answers nothing: the next question comes when it is asked for, on every screen there is.
#[test]
fn a_double_click_answers_one_question() {
    let screens = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1366, 768), 1.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ];
    for (form, size, density) in screens {
        let mut w = window(form, size, density);
        for claim in ["The Harbour goes", "Two Moths are enough", "Nobody plays the Well", "The Loom beats the Gate"] {
            asks(&mut w, &other(claim));
        }
        w.click("ai:tray");
        let mut answered = 0;
        for what in ["tray:no:", "tray:yes:", "tray:later:"] {
            let stands = |w: &Window| {
                let all = w.hands.page.presses();
                all.iter().find(|(p, _)| p.name.starts_with(what)).map(|(_, at)| *at).expect("there")
            };
            let before = stands(&w);
            let at = (f32::midpoint(before[0], before[2]), f32::midpoint(before[1], before[3]));
            for click in 0..3 {
                w.click_at(at, neue_pages::desk::Button::Primary);
                let moved = stands(&w).iter().zip(&before).any(|(now, was)| (now - was).abs() > 0.5);
                assert!(!moved, "{size:?} {what} moved at click {click}");
                assert!(!w.mentions("already"), "{size:?} {what} pressed something at click {click}");
            }
            // What was answered can still be read.
            assert!(w.mentions("It lost every game the other way round."), "{size:?} {what}");
            answered += usize::from(what != "tray:later:");
            assert_eq!(states(&w).iter().filter(|s| **s != State::Open).count(), answered, "{size:?} {what}");
            let put_off = kept(&w).all().filter(|q| q.put_off().is_some()).count();
            assert_eq!(put_off, usize::from(what == "tray:later:"), "{size:?} {what}");
            w.click("tray:next");
        }
    }
}

/// The question on show stays the one on show, whatever comes while its reason is written; and the reason is for that one alone.
#[test]
fn no_question_takes_anothers_place_under_the_persons_hand() {
    let mut w = desk();
    asks(&mut w, ASK);
    w.click("ai:tray");
    w.click("tray:why");
    w.typed("Only the Harbour");
    // An older one comes by a sync, and the trays are read again as another is asked.
    let text = tray::encode(&kept(&w)).expect("written");
    let q = kept(&w).all().next().expect("there").clone();
    let claim = "Nobody plays the Well";
    let older = Question { id: tray::id(claim, None), at: 1, claim: claim.into(), ..q };
    let older =
        tray::encode(&Tray { questions: neue_core::kotlinx::Map(vec![(older.id.clone(), older)]), ..Tray::of(DECK) });
    let both = tray::join(&tray::read(&text).expect("read"), &tray::read(&older.expect("written")).expect("read"));
    put(&w, &file(), &tray::encode(&both).expect("written"));
    asks(&mut w, &other("Two Moths are enough for the deck"));
    assert!(w.mentions("The Harbour goes") && w.mentions("3 left") && !w.mentions("Well"), "{:?}", w.said());
    press(&mut w, "tray:yes:");
    let said: Vec<(String, String)> =
        kept(&w).all().filter_map(|q| Some((q.claim.clone(), q.answer()?.words.clone()))).collect();
    assert_eq!(said, [("The Harbour goes before the Lantern.".to_string(), "Only the Harbour".to_string())]);
    w.click("tray:next");
    assert!(w.mentions("Well") && !w.mentions("Only the Harbour"), "{:?}", w.said());
}

/// What another device wrote while the dialog is open is what is answered, and what does not read is never written over.
#[test]
fn what_comes_from_another_device_is_shown_and_what_does_not_read_is_left() {
    let mut w = desk();
    asks(&mut w, ASK);
    let text = tray::encode(&kept(&w)).expect("written");
    w.click("ai:tray");
    let more = text.replacen("\"against\":[", "\"against\":[{\"text\":\"Won once on the phone\",\"at\":1},", 1);
    put(&w, &file(), &more);
    // The press is of the question as it was drawn: there is more to it now, so it is shown again.
    press(&mut w, "tray:yes:");
    assert_eq!(states(&w), [State::Open]);
    assert!(w.mentions("not as you were shown it"), "{:?}", w.said());
    w.click("tray:close");
    let broken = &text[..text.len() / 2];
    put(&w, &file(), broken);
    let said = asks(&mut w, ASK);
    assert!(said.is_error && said.content.contains("cannot read what it says"), "{}", said.content);
    let root = w.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.read(&file()).expect("there"), broken.as_bytes());
}

/// A crew whose task read a page.
struct Outside(NoCrews);

impl Crews for Outside {
    fn profile_of(&self, _: &str) -> Option<neue_core::ai::crew::run_profile::RunProfile> {
        None
    }
    fn before_root_tool(&mut self, id: &str) -> Waits<Option<String>> {
        self.0.before_root_tool(id)
    }
    fn claims_of(&self, _: &Agent) -> Vec<neue_core::ai::crew::claim_board::Claim> {
        vec![neue_core::ai::crew::claim_board::Claim { resource: format!("deck:{DECK}"), write: true }]
    }
    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, detail: &str) -> Waits<Option<String>> {
        self.0.ask(agent, tool, title, detail)
    }
    fn snapshot(&self, app: &App, tool: &str, needs: &[String]) -> Result<Before, String> {
        self.0.snapshot(app, tool, needs)
    }
    fn outside_of(&self, _: &App, _: &str, task: &str) -> Vec<String> {
        if task == "t1" { vec!["web_fetch a page".into()] } else { Vec::new() }
    }
    fn read(&mut self, crew: &str, task: &str, read: &Read) -> Result<String, String> {
        self.0.read(crew, task, read)
    }
    fn wrote(
        &mut self,
        app: &App,
        by: Wrote<'_>,
        tool: &str,
        words: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String> {
        self.0.wrote(app, by, tool, words, before, book)
    }
    fn wrote_unsure(
        &mut self,
        app: &App,
        by: Wrote<'_>,
        tool: &str,
        words: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String> {
        self.0.wrote_unsure(app, by, tool, words, before, book)
    }
}

fn agent(role: &'static str, task: &'static str) -> impl FnOnce() -> Caller + Send + 'static {
    move || {
        let agent = Agent {
            crew: "crew-1".into(),
            task: task.into(),
            role: agent_role::named(Some(role)).expect("a role"),
            mode: chat::MODE_CHAT.into(),
            connection: None,
            turns: Vec::new(),
            unit: None,
        };
        Caller { agent: Some(agent), ..Caller::default() }
    }
}

/// Any agent may ask, a look-only one too, and needs no claim for it. Who asks and what they read is the app's to say.
#[test]
fn an_agent_asks_and_what_it_read_outside_is_said() {
    let mut w = desk();
    w.hands.app.with(|host: &mut Host, _| host.crews = Box::new(Outside(NoCrews)));
    let said = call(&mut w, "hold_question", ASK, agent("scout", "t1"));
    assert!(!said.is_error, "{}", said.content);
    let said = call(&mut w, "hold_question", &other("Two Moths are enough for the deck"), agent("worker", "t2"));
    assert!(!said.is_error, "{}", said.content);
    let tray = kept(&w);
    let of: Vec<_> =
        tray.all().map(|q| (q.by.who.as_str(), q.by.task.as_str(), q.outside.len(), q.pro[0].outside)).collect();
    assert_eq!(of, [("crew", "t1", 1, true), ("crew", "t2", 0, false)]);
    // Until the person has read it, no words of it reach another conversation.
    let read = call(&mut w, "held_questions", "{}", Caller::default).content;
    assert!(read.contains("Two Moths") && read.contains("from outside the app") && !read.contains("Harbour"), "{read}");
    w.click("ai:tray");
    assert!(w.mentions("Asked after reading outside the app: \u{201c}a page\u{201d}."), "{:?}", w.said());
}

/// Which deck a question is about is the run's to say: not the model's, and never no deck at all.
#[test]
fn a_question_is_about_the_deck_the_run_is_of() {
    let mut w = desk();
    w.keep("deck-7", "Harbours", &[1, 2], None);
    let on = |deck: &str| ASK.replacen('{', &format!("{{\"deck_id\":\"{deck}\","), 1);
    let said = asks(&mut w, &on("deck-7"));
    assert!(said.is_error && said.content.contains("takes no deck_id"), "{}", said.content);
    assert!(!asks(&mut w, ASK).is_error);
    let root = w.hands.app.folder.clone().expect("a folder");
    let files = || {
        let mut names = root.list("ai/questions").unwrap_or_default();
        names.sort();
        names
    };
    assert_eq!(files(), ["deck-1.json"]);
    // A study's own deck, whichever is open.
    let study = || Caller {
        study: Some(Study { deck: "deck-7".into(), course: "c1".into(), ..Study::default() }),
        ..Caller::default()
    };
    let said = call(&mut w, "hold_question", ASK, study);
    assert!(!said.is_error, "{}", said.content);
    assert_eq!(files(), ["deck-1.json", "deck-7.json"]);
    // One that is not saved, or is gone, has none.
    for (deck, says) in [(None, "no saved deck"), (Some("deck-8"), "not in the library")] {
        w.hands.app.builder.deck_id = deck.map(str::to_string);
        let said = asks(&mut w, ASK);
        assert!(said.is_error && said.content.contains(says), "{}", said.content);
    }
    assert_eq!(files().len(), 2, "{:?}", files());
    w.click("ai:tray");
    assert!(w.mentions("Lanterns"), "{:?}", w.said());
}

/// The person's earlier no stands beside a question like it, and a yes that lapsed says what is new.
#[test]
fn what_was_said_before_stands_beside_the_question() {
    let mut w = desk();
    asks(&mut w, ASK);
    w.click("ai:tray");
    w.click("tray:why");
    w.typed("Never going second");
    press(&mut w, "tray:no:");
    w.click("tray:close");
    let like = other("The Harbour goes after the Lantern.").replacen('{', "{\"unlike\":\"The other way round\",", 1);
    let said = asks(&mut w, &like);
    assert!(!said.is_error, "{}", said.content);
    w.click("ai:tray");
    for words in ["Like it, asked before", "you said no", "Never going second", "The other way round"] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    let before = tray::encode(&kept(&w)).expect("written");
    press(&mut w, "tray:yes:");
    let yes = kept(&w);
    // A device that had not heard of the yes brought more.
    let more = "\"against\":[{\"text\":\"Won once on the phone\",\"at\":9000000000000},";
    let at = before.rfind("\"against\":[").expect("points");
    let more = format!("{}{more}{}", &before[..at], &before[at + "\"against\":[".len()..]);
    let joined = tray::join(&yes, &tray::read(&more).expect("read"));
    put(&w, &file(), &tray::encode(&joined).expect("written"));
    w.click("tray:close");
    // The files are read again as anything of them is written.
    assert!(!asks(&mut w, &other("Two Moths are enough for the deck")).is_error);
    w.click("ai:tray");
    assert!(w.mentions("You said yes to it before") && w.mentions("New since then"), "{:?}", w.said());
}

/// A yes that the app does nothing by says so, before it and after; and the question says how many are left.
#[test]
fn a_yes_that_carries_nothing_out_says_so() {
    let mut w = desk();
    asks(&mut w, ASK);
    asks(&mut w, &other("Two Moths are enough for the deck"));
    w.click("ai:tray");
    assert!(w.mentions("would do then") && !w.mentions("A yes changes") && w.mentions("2 left"), "{:?}", w.said());
    assert!(!w.mentions("goes on meanwhile"), "nothing is at work: {:?}", w.said());
    press(&mut w, "tray:yes:");
    assert!(w.mentions("You said yes. The app has changed nothing:"), "{:?}", w.said());
    w.click("tray:next");
    assert!(!w.mentions(" left"), "the last: {:?}", w.said());
}

/// The narrowest phone: No and Yes stand beside each other, neither under the other.
#[test]
fn no_and_yes_stand_side_by_side_on_a_narrow_phone() {
    let mut w = window(Form::Phone { tall: true }, (1080, 2400), 3.0);
    asks(&mut w, ASK);
    asks(&mut w, &other("Two Moths are enough for the deck"));
    w.click("ai:tray");
    let top = |w: &Window, what: &str| {
        let all = w.hands.page.presses();
        all.iter().find(|(p, _)| p.name.starts_with(what)).map_or_else(|| panic!("{what}"), |(_, at)| at[1])
    };
    let tops = ["tray:later:", "tray:no:", "tray:yes:"].map(|what| top(&w, what));
    assert!(tops.iter().all(|at| (at - tops[0]).abs() < 1.0), "{tops:?}");
    press(&mut w, "tray:no:");
    assert_eq!(states(&w), [State::No, State::Open]);
    w.click("tray:answered");
    assert!(w.mentions("The Harbour goes before the Lantern."), "{:?}", w.said());
}

/// On a phone the same, and with Ai off nothing says that anything was asked.
#[test]
fn it_is_on_a_phone_too_and_goes_with_ai() {
    let mut w = window(Form::Phone { tall: true }, (1080, 2400), 2.625);
    asks(&mut w, ASK);
    w.click("ai:tray");
    press(&mut w, "tray:yes:");
    assert_eq!(states(&w), [State::Yes]);
    w.click("tray:close");
    asks(&mut w, &other("Two Moths are enough for the deck"));
    assert!(w.has("ai:tray"));
    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    assert!(!w.has("ai:tray") && !w.mentions("for you"));
}

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// **Only the person answers.** Which files of the app may put a yes, a no or a taking back in a tray: the dialog's presses, and what they go
/// through. A tool, an action or a tick that did would let Ai answer itself.
#[test]
fn only_the_persons_own_controls_answer() {
    const LAW: [(&str, &[&str]); 14] = [
        ("asking::answer(", &["neue-pages/src/tray/mod.rs"]),
        ("asking::take_back(", &["neue-pages/src/tray/mod.rs"]),
        ("asking::later(", &["neue-pages/src/tray/mod.rs"]),
        ("super::answer(app", &["neue-pages/src/tray/dialog.rs"]),
        ("super::take_back(app", &["neue-pages/src/tray/dialog.rs"]),
        ("tray::answer(", &[]),
        // The person's own Apply of a change they had said no to: from its card's press alone, and no tool's.
        ("tray::applied(", &["neue-pages/src/tools/edits.rs"]),
        ("tools::apply_proposal(", &["neue-pages/src/ai/proposed.rs"]),
        // A phone's, whose signature its desk has checked: the one road from there to the window.
        ("remote::decided(", &["neue-runs/src/crews.rs"]),
        ("tray::decided(", &[]),
        ("app.decide(", &["neue-ai/src/remote/desk.rs"]),
        // What a yes and a no do, which keeps and takes back what Ai wrote: named in the table of kinds, and called by the answer alone.
        ("writes::does", &["neue-pages/src/tray/deeds.rs"]),
        ("writes::refuses", &["neue-pages/src/tray/deeds.rs"]),
        ("deeds::of(", &["neue-pages/src/tray/mod.rs"]),
    ];
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in fs::read_dir(&crates).expect("the crates").flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 900, "{}", files.len());
    let mut met = [false; LAW.len()];
    let mut wrong = Vec::new();
    for file in files {
        let name = file.strip_prefix(&crates).expect("beneath").to_string_lossy().replace('\\', "/");
        if name.contains("/tests/") || name.ends_with("tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).expect("read");
        let text: String = text.lines().filter(|l| !neue_core::kotlin::trim_start(l).starts_with("//")).collect();
        let text: String = text.split_whitespace().collect();
        for (at, (call, may)) in LAW.iter().enumerate() {
            if text.contains(&call.replace(' ', "")) {
                met[at] = true;
                if !may.contains(&name.as_str()) {
                    wrong.push(format!("{name} calls {call}"));
                }
            }
        }
        // Another name for the same would be another way round the list.
        let brought = [
            "questions::asking::{answer",
            "questions::asking::answer;",
            "usecrate::tray::{answer",
            "crate::tray::answer",
        ];
        if brought.iter().any(|way| text.contains(way)) {
            wrong.push(format!("{name} brings the answer in"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(met, [true, true, true, true, true, false, true, true, true, false, true, true, true, true]);
}

/// The deck of the window's own cards, three of the first and two of the second, open on the builder; and their names.
fn with_cards() -> (Window, String, String) {
    let mut w = desk();
    let cards = w.hands.app.builder.cards.clone();
    let main = |c: &&neue_core::model::card::Card| !c.is_extra_deck();
    let of: Vec<_> = cards.cards().iter().filter(main).take(2).collect();
    let main = [&of[0], &of[0], &of[0], &of[1], &of[1]].map(|c| c.id).to_vec();
    w.hands.app.builder.deck = neue_core::model::deck::Deck { main, ..neue_core::model::deck::Deck::default() };
    w.settled();
    (w, of[0].name.clone(), of[1].name.clone())
}

fn cuts(card: &str, n: i32) -> String {
    format!(r#"[{{"op":"remove","card":"{card}","count":{n}}}]"#)
}

fn about(claim: &str, ops: &str) -> String {
    format!(r#"{{"claim":"{claim}","why":"It is slow.","changes":"The deck.","ops":{ops}}}"#)
}

fn proposes(w: &mut Window, ops: &str, unlike: &str) -> ToolResult {
    let input = format!(r#"{{"title":"One less","ops":{ops},"why":"It is slow. (judgment)","unlike":"{unlike}"}}"#);
    call(w, "deck_propose", &input, Caller::default)
}

/// A no to a change of the deck holds for that change in any words, and no card is made of it; and a yes changes no deck.
#[test]
fn a_no_to_a_change_of_the_deck_holds_for_it_in_any_words_and_on_a_card() {
    let (mut w, one, two) = with_cards();
    let said = asks(&mut w, &about(&format!("{one} should be at two"), &cuts(&one, 1)));
    assert!(!said.is_error, "{}", said.content);
    // While it waits there is no card of it either.
    let card = proposes(&mut w, &cuts(&one, 1), "");
    assert!(card.is_error && card.content.contains("waits for them as a question already"), "{}", card.content);
    w.click("ai:tray");
    assert!(w.mentions(&format!("Out of the main deck: 1 {one}")) && w.mentions("Apply is yours"), "{:?}", w.said());
    press(&mut w, "tray:no:");
    w.click("tray:close");
    let again = asks(&mut w, &about("Two do the work of three here", &cuts(&one, 1)));
    assert!(again.content.starts_with("The person has answered that."), "{}", again.content);
    let card = proposes(&mut w, &cuts(&one, 1), "Another reason");
    assert!(card.is_error && card.content.contains("they have said no to that very change"), "{}", card.content);
    // The other card's is another change, and a yes to it is the person's word alone.
    assert!(!asks(&mut w, &about("Fewer of the other", &cuts(&two, 1))).is_error);
    let deck = w.hands.app.builder.deck.clone();
    w.click("ai:tray");
    press(&mut w, "tray:yes:");
    assert!(!w.mentions("Do it now") && !w.mentions("could not be"), "{:?}", w.said());
    assert_eq!((states(&w), w.hands.app.builder.deck == deck), (vec![State::No, State::Yes], true));
    let root = w.hands.app.folder.clone().expect("a folder");
    assert!(root.read("ai/run/questions.json").is_err(), "nothing is left to be done for it");
    let card = proposes(&mut w, &cuts(&two, 1), "");
    assert!(!card.is_error, "{}", card.content);
    // Ops that do not hold are no question.
    let said = asks(&mut w, &about("One that is not there", &cuts("Made-up Nothing At All", 1)));
    assert!(said.is_error, "{}", said.content);
}

/// A no in words binds nothing: what is new about its card is asked and proposed, and the person sees their no beside it.
#[test]
fn a_no_in_words_stands_beside_a_question_and_a_card_about_the_same_card() {
    let (mut w, one, _) = with_cards();
    asks(&mut w, &other(&format!("One {one} should go out of the deck")));
    w.click("ai:tray");
    w.click("tray:why");
    w.typed("I like three");
    press(&mut w, "tray:no:");
    w.click("tray:close");
    let said = asks(&mut w, &other(&format!("Do we need all of the {one}s?")));
    assert!(!said.is_error && said.content.contains("They see beside it"), "{}", said.content);
    w.click("ai:tray");
    let no = format!(
        "\u{201c}One {one} should go out of the deck\u{201d} \u{2014} you said no: \u{201c}I like three\u{201d}"
    );
    for words in ["Like it, asked before", &no, "How this is another", "It did not say."] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    w.click("tray:close");
    // The card of the very change is made all the same, with the no and Ai's silence on it.
    let card = proposes(&mut w, &cuts(&one, 1), "");
    assert!(!card.is_error && card.content.contains("The card shows what they have said no to"), "{}", card.content);
    let shows = |w: &mut Window, content: &str| {
        let part = |more: serde_json::Value| serde_json::json!({ "role": "USER", "at": 0, "parts": [more] });
        let told = part(
            serde_json::json!({ "type": "tool_result", "id": "t", "name": "deck_propose", "content": content, "summary": "It" }),
        );
        let of = serde_json::json!({ "id": "a", "createdAt": 0, "updatedAt": 0, "connection": "c1", "turns": [told] });
        common::ai::show(w, neue_core::kotlinx::decode(&of.to_string(), &chat::SESSION_JSON).expect("a session"));
        w.settled();
    };
    shows(&mut w, &card.content);
    for words in ["You said no before", &no, "How this is another", "It did not say.", "Apply"] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    // Said once more with its word, it is the same card.
    let more = proposes(&mut w, &cuts(&one, 1), "Three jam\\nthe hand");
    assert!(!more.is_error && !more.content.contains("did not say"), "{}", more.content);
    shows(&mut w, &card.content);
    assert!(w.mentions("Three jam the hand") && !w.mentions("It did not say."), "{:?}", w.said());
    let root = w.hands.app.folder.clone().expect("a folder");
    let book = String::from_utf8(root.read(&format!("ai/proposals/{DECK}.json")).expect("kept")).expect("text");
    assert_eq!(book.matches("\"prop-").count(), 1, "{book}");
    // A no that is taken back stands beside nothing.
    let kept_no = kept(&w).all().next().expect("the no").id.clone();
    w.click("ai:tray");
    w.click("tray:answered");
    press(&mut w, &format!("tray:back:{kept_no}"));
    w.click("tray:close");
    shows(&mut w, &card.content);
    assert!(!w.mentions("You said no before"), "{:?}", w.said());
}

/// A conversation whose last word is `turn`'s, on the panel.
fn talks(w: &mut Window, turns: &serde_json::Value, mode: &str) {
    let of = serde_json::json!({ "id": "a", "createdAt": 0, "updatedAt": 0, "connection": "c1", "mode": mode, "turns": turns });
    common::ai::show(w, neue_core::kotlinx::decode(&of.to_string(), &chat::SESSION_JSON).expect("a session"));
    w.settled();
}

/// The person's newer word goes before their older one: what they ask for in the panel is proposed though they said no to it, and their Apply takes
/// the no back. Nobody else's turn does that.
#[test]
fn what_the_person_asks_for_themselves_is_proposed_over_their_earlier_no() {
    let (mut w, one, _) = with_cards();
    assert!(!asks(&mut w, &about(&format!("{one} should be at two"), &cuts(&one, 1))).is_error);
    w.click("ai:tray");
    press(&mut w, "tray:no:");
    w.click("tray:close");
    let turn = |by: &str, words: &str| serde_json::json!({ "role": "USER", "at": 1, "by": by, "parts": [{ "type": "text", "text": words }] });
    let mine = turn("", "Cut one after all");
    let refused = |w: &mut Window, who: &str| {
        let said = proposes(w, &cuts(&one, 1), "");
        assert!(
            said.is_error && said.content.contains("they have said no to that very change"),
            "{who}: {}",
            said.content
        );
    };
    // Claude's turn, the supervisor's, a schedule's and one the app wrote; and the brief a study begins with.
    for by in ["operator:claude", "app:crew", "app:schedule"] {
        talks(&mut w, &serde_json::json!([mine, turn(by, "Propose that cut")]), "chat");
        refused(&mut w, by);
    }
    let context =
        serde_json::json!({ "role": "USER", "at": 2, "parts": [{ "type": "context", "text": "A claim was wrong" }] });
    talks(&mut w, &serde_json::json!([mine, context]), "chat");
    refused(&mut w, "the app");
    talks(&mut w, &serde_json::json!([mine]), "study");
    refused(&mut w, "a study's brief");
    // An agent of a crew's, whatever the panel's last word is.
    talks(&mut w, &serde_json::json!([mine]), "chat");
    let input = format!(r#"{{"title":"One less","ops":{},"why":"It is slow. (judgment)"}}"#, cuts(&one, 1));
    let study = || Caller { lab: true, ..Caller::default() };
    assert!(call(&mut w, "deck_propose", &input, study).is_error);
    // A held question is for one who is not there.
    let held = asks(&mut w, &about("Is one fewer enough", &cuts(&one, 1)));
    assert!(held.content.starts_with("The person has answered that."), "{}", held.content);
    let card = proposes(&mut w, &cuts(&one, 1), "");
    assert!(!card.is_error && card.content.contains("only if they asked for this change now"), "{}", card.content);
    let told = serde_json::json!({ "role": "USER", "at": 3, "parts": [{ "type": "tool_result", "id": "t", "name": "deck_propose", "content": card.content, "summary": "It" }] });
    talks(&mut w, &serde_json::json!([mine, told]), "chat");
    for words in ["You said no before", "in answer to your last message. Apply takes your no back.", "Apply"] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    assert!(!w.mentions("It did not say."), "{:?}", w.said());
    // Put aside, the no stands; applied, it is taken back and nothing waits.
    assert_eq!(states(&w), [State::No]);
    let before = w.hands.app.builder.deck.main.len();
    press(&mut w, "ai:apply:");
    w.settled();
    assert_eq!((w.hands.app.builder.deck.main.len(), states(&w)), (before - 1, vec![State::Dropped]), "{:?}", w.said());
    assert!(!w.mentions("Apply takes your no back") && !w.has("ai:tray"), "{:?}", w.said());
}

/// Simulated matches an agent asks for wait here, and no page is turned for it: a yes opens the comparison of that deck, whatever was opened meanwhile,
/// and plays nothing (LATER 99).
#[test]
fn matches_a_swarm_asks_for_wait_and_a_yes_opens_them() {
    let mut w = desk();
    let (id, one) = {
        let card = &w.hands.app.builder.cards.cards()[1];
        (card.id.0, card.name.clone())
    };
    w.hands.app.with(|host: &mut Host, _| host.crews = Box::new(Outside(NoCrews)));
    let asked = format!(r#"{{"cut":{id},"copies":2}}"#);
    let of = |task: &'static str| {
        let agent = agent("worker", task);
        move || {
            let mut caller = agent();
            caller.agent.as_mut().expect("an agent").role.tools.push("match_request".into());
            caller
        }
    };
    let said = call(&mut w, "match_request", &asked, of("t1"));
    assert!(!said.is_error && said.content.contains("The person is asked"), "{}", said.content);
    assert!(w.hands.app.page() == PageId::Builder, "their page stays");
    assert!(!call(&mut w, "match_request", &asked, of("t2")).is_error);
    assert_eq!(states(&w), [State::Open], "asked twice, it is one question");
    w.keep("deck-2", "Glass Bells", &[3, 4], None);
    assert!(neue_pages::library::load(&mut w.hands.app, "deck-2"));
    w.settled();
    w.click("ai:tray");
    for words in [
        "with itself after a change: out 2 ",
        one.as_str(),
        "Nothing is played until you press Play the matches there.",
    ] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    press(&mut w, "tray:yes:");
    w.settled();
    assert_eq!(states(&w), [State::Yes]);
    let app = &w.hands.app;
    assert_eq!((app.page(), app.builder.deck_id.as_deref()), (PageId::Mapper, Some(DECK)));
    assert!(w.has(&format!("compare:out:{id}")) && w.mentions("Simulated matches"), "{:?}", w.said());
}
