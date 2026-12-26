//! The documents Ai keeps, opened as a person opens them: how a deck plays and what it knows about the person, where each
//! number came from, the ways on from them, and the notes and a session's report as files to keep.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai::window;
use common::window::Window;
use neue_core::ai::evidence::ledger::{self, Proven};
use neue_core::ai::report::session_report::{self, SessionReport};
use neue_core::kotlinx;
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::menus::Ask;
use neue_pages::reader::page::CLOSE;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (945, 2100), 2.625);

const NOTES: &str = "# How it plays\n\n- Goals: Win by turn three with [[Made-up Lantern]]\n- Lines: Lantern then \
                     [[Made-up Heron]] is 62%\n- Lines: A second line\n- Something of no label\n";

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    let path = format!("ai/{path}");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(&path, text.as_bytes()).expect("written");
}

fn report(at: i64, scores: [i32; 3]) -> SessionReport {
    let [understanding, playing, mirror] = scores;
    let text = format!(
        r#"{{"deckId":"d1","deckName":"Lantern: one","at":{at},"mode":"tune","summary":"It came to [[Made-up Lantern]].",
        "understanding":{understanding},"playing":{playing},"mirror":{mirror},"why":"Two lines were tried."}}"#
    );
    kotlinx::constant(&text)
}

fn scored(w: &Window, reports: &[SessionReport]) {
    put(w, &session_report::path("d1"), &session_report::write(reports).expect("json"));
}

fn read(w: &mut Window) {
    for _ in 0..12_000 {
        w.settled();
        if !w.says("Reading the guide\u{2026}") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("it is still being read");
}

/// The notes of the deck on the builder, saved as `d1`.
fn notes(at: (Form, (i32, i32), f32), text: &str, reports: &[SessionReport]) -> Window {
    let (mut w, _) = window(at);
    w.hands.app.builder.deck_id = Some("d1".into());
    put(&w, "guides/d1.md", text);
    if !reports.is_empty() {
        scored(&w, reports);
    }
    hands::open_notes(&mut w.hands.app, None);
    read(&mut w);
    w
}

#[test]
fn a_deck_s_notes_are_read_by_their_labels_with_the_cards_they_name() {
    let w = notes(DESK, NOTES, &[]);
    let name = w.hands.app.builder.name.clone();
    assert!(w.says(&format!("How {name} plays")) && w.mentions("No sessions scored yet. 4 entries, all of them here."));
    let said = w.said();
    let at = |words: &str| said.iter().position(|said| said == words).unwrap_or_else(|| panic!("{words}: {said:?}"));
    assert!(at("Goals") < at("Lines") && at("Lines") < at("A second line"));
    assert!(w.says("Win by turn three with Made-up Lantern") && !w.mentions("Goals:"), "{said:?}");
    assert!(w.mentions("each Fine Tuning session ends with Ai's confidence"));
    assert!(w.says("Key cards") && w.has("ai:card:900000001"), "{said:?}");
}

#[test]
fn its_scores_say_how_they_moved_and_show_the_last_sessions() {
    let w = notes(DESK, NOTES, &[report(1_000, [40, 30, 50]), report(2_000, [55, 30, 45])]);
    for words in ["55", "+15", "30", "\u{b1}0", "45%", "\u{2212}5", "Two lines were tried.", "2 sessions"] {
        assert!(w.says(words), "{words}: {:?}", w.said());
    }
    assert!(w.mentions("2 sessions so far") && w.says("Session by session"));
    let w = notes(DESK, NOTES, &[report(1_000, [40, 30, 50])]);
    assert!(w.mentions("One session so far") && !w.says("Session by session") && !w.mentions("+"));
}

#[test]
fn a_number_says_where_it_came_from_and_one_from_another_deck_that_it_is_old() {
    let (mut w, _) = window(DESK);
    w.hands.app.builder.deck_id = Some("d1".into());
    put(&w, "guides/d1.md", NOTES);
    let proof = |entry: &str, deck: &str| -> Proven {
        kotlinx::constant(&format!(
            r#"{{"entry":"{entry}","status":"CHECKED","proofs":[{{"tool":"hand_odds","input":"","deck":"{deck}"}}]}}"#
        ))
    };
    let entry = "Lines: Lantern then [[Made-up Heron]] is 62%";
    let state = &w.hands.app.builder;
    let find = |id| state.cards.by_id(id);
    let now = ledger::fingerprint(&state.deck, Some(&find));
    put(&w, &ledger::path("d1"), &ledger::write(&[proof(entry, &now)]).expect("json"));
    hands::open_notes(&mut w.hands.app, None);
    read(&mut w);
    assert!(w.mentions("Checked \u{b7} computed by the app: hand_odds"), "{:?}", w.said());
    w.key("escape");
    put(&w, &ledger::path("d1"), &ledger::write(&[proof(entry, "another")]).expect("json"));
    hands::open_notes(&mut w.hands.app, None);
    read(&mut w);
    assert!(!w.mentions("Checked \u{b7}"), "{:?}", w.said());
}

#[test]
fn from_the_notes_they_are_edited_taught_refactored_or_read_as_a_book() {
    let mut w = notes(DESK, NOTES, &[]);
    w.click("ai:living:edit");
    w.settled();
    assert!(w.has("ai:memory:close") && w.mentions("guides/d1.md"), "{:?}", w.said());
    for _ in 0..12_000 {
        w.settled();
        if !w.says("Reading\u{2026}") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    w.click("ai:memory:document");
    read(&mut w);
    assert!(w.has("ai:living:pdf") && !w.has("ai:memory:close"));
    w.click("ai:living:teach");
    w.settled();
    assert!(!w.has("ai:living:pdf") && w.says("Start teaching"), "{:?}", w.said());
    // Of another deck than the builder's, nothing is taught, and its notes are still read.
    let mut w = notes(DESK, NOTES, &[]);
    w.key("escape");
    w.hands.app.builder.deck_id = Some("d2".into());
    hands::open_notes(&mut w.hands.app, Some("d1"));
    read(&mut w);
    let why = Some("Open the deck in the builder first");
    assert_eq!((w.why_not("ai:living:teach").as_deref(), w.why_not("ai:living:refactor").as_deref()), (why, why));
    let w = notes(DESK, "", &[]);
    assert!(w.mentions("Ai has noted nothing about this deck yet."));
    assert_eq!(w.why_not("ai:living:refactor").as_deref(), Some("Nothing to refactor yet"));
}

#[test]
fn a_deck_that_was_never_saved_has_no_notes_and_says_so() {
    let (mut w, _) = window(DESK);
    w.hands.app.builder.deck_id = None;
    hands::open_notes(&mut w.hands.app, None);
    w.settled();
    assert!(!w.has("ai:living:pdf") && w.mentions("Save the deck first"));
}

#[test]
fn the_notes_and_a_session_s_report_are_kept_as_documents_under_a_name_a_file_may_have() {
    let mut w = notes(DESK, NOTES, &[report(1_000, [40, 30, 50])]);
    w.hands.app.builder.name = "Lantern: one".into();
    w.asked();
    w.key("escape");
    hands::open_notes(&mut w.hands.app, None);
    read(&mut w);
    w.click("ai:living:pdf");
    hands::deliver_report(&mut w.hands.app, &report(86_400_000, [40, 30, 50]));
    let asked = w.asked();
    let kept: Vec<(&str, bool)> = asked
        .iter()
        .map(|ask| match ask {
            Ask::KeepDocument { name, bytes, .. } => {
                (name.as_str(), bytes.starts_with(b"%PDF-") && bytes.len() > 10_000)
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kept,
        [("Lantern- one \u{b7} guide.pdf", true), ("Lantern- one \u{b7} session report 2 January 1970.pdf", true)]
    );
}

#[test]
fn what_it_knows_about_the_person_is_read_and_learned_more_of() {
    let (mut w, _) = window(DESK);
    hands::open_profile(&mut w.hands.app);
    read(&mut w);
    assert!(w.says("What Ai knows about you") && w.mentions("Nothing yet. Learn About You is an interview"));
    w.key("escape");
    put(&w, "USER.md", "# About you\n\n- Goals: Win a local\n- How you play: Slowly\n");
    hands::open_profile(&mut w.hands.app);
    read(&mut w);
    assert!(
        w.says("Goals") && w.says("Win a local") && w.says("Slowly") && !w.mentions("Fine Tuning"),
        "{:?}",
        w.said()
    );
    w.click("ai:living:learn");
    w.settled();
    assert!(w.says("Start the interview"), "{:?}", w.said());
    w.hands.app.update_settings(|s| s.ai.connections.clear());
    w.key("escape");
    w.hands.app.update_settings(|s| s.ai.panel_open = false);
    hands::open_profile(&mut w.hands.app);
    read(&mut w);
    assert_eq!(w.why_not("ai:living:learn").as_deref(), Some("Set up Ai first"));
}

#[test]
fn notes_of_any_length_scroll_and_a_phone_keeps_the_footer_on_screen() {
    let many = (0..600).map(|n| format!("- Lines: line {n}\n")).collect::<Vec<_>>().concat();
    for at in [DESK, PHONE] {
        let mut w = notes(at, &many, &[]);
        let (wide, tall) = (at.1.0 as f32, at.1.1 as f32);
        assert!(w.hands.page.press_at("ai:living:pdf").expect("its foot")[3] <= tall);
        assert!(!w.says("line 599"));
        w.point((wide / 2.0, tall / 2.0));
        let wheel = Wheel { notches: 9_000.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
        w.hands.dispatch(Input::Wheel(wheel));
        w.settled();
        assert!(w.says("line 599") && !w.says("line 0"), "{:?}", w.said().len());
    }
}

#[test]
fn the_player_s_guide_is_opened_from_the_notes_or_gone_back_to_and_never_twice() {
    let mut w = notes(DESK, NOTES, &[]);
    w.click("ai:living:book");
    w.settled();
    assert!(w.has(CLOSE) && !w.has("ai:living:pdf"), "{:?}", w.said());
    hands::open_notes(&mut w.hands.app, None);
    read(&mut w);
    assert!(w.says("Back to guide"));
    w.click("ai:living:book");
    w.settled();
    assert!(w.has(CLOSE) && !w.has("ai:living:pdf"));
    w.key("escape");
    w.settled();
    assert!(!w.has(CLOSE), "there was one of it");
}
