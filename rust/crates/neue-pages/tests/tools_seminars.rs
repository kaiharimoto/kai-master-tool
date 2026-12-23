//! The seminars as Ai's tools read them (`AiSeminarTools`): what is listed, found and read out of made-up ones in the app's
//! folder, asked through the policy as a model asks.

mod common;

use std::time::Duration;

use common::window::Window;
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::json::{Element, parse};
use neue_pages::builder::Form;
use neue_pages::tools::{Caller, Host};

const HOUR: i64 = 3_600_000;

fn seminar(id: &str, deck: &str, began: i64, rest: &str) -> String {
    format!("{{\"id\":\"{id}\",\"deck\":\"{deck}\",\"startedAt\":{began}{rest}}}")
}

fn window() -> Window {
    let w = Window::bare(Form::Desk, (1280, 800), 1.0);
    let line = "word ".repeat(1_500);
    let speech = |from: i64, text: &str| format!("{{\"from\":{from},\"to\":{},\"text\":\"{text}\"}}", from + 4_000);
    let long = [speech(0, &line), speech(61_000, &line), speech(HOUR + 5_000, "Lanterns last")].join(",");
    let taught = format!(
        ",\"deckName\":\"Lanterns\",\"durationMs\":95000,\"events\":[{{\"at\":3000,\"kind\":\"deck-edit\",\"words\":\"Added a \
         Lantern\"}}],\"speech\":[{}],\"transcription\":{{\"state\":\"done\"}}",
        speech(2_000, "The Lantern opens the turn")
    );
    let whole = format!(
        ",\"durationMs\":{},\"speech\":[{long}],\"transcription\":{{\"state\":\"partial\",\"upToMs\":61000}}",
        HOUR + 9_000
    );
    let root = w.hands.app.folder.clone().expect("a folder");
    for (deck, name, text) in [
        ("deck-1", "sem-old.json", seminar("sem-old", "deck-1", 86_400_000, &taught)),
        ("deck-1", "sem-new.json", seminar("sem-new", "deck-1", 5 * 86_400_000, "")),
        ("deck-2", "sem-long.json", seminar("sem-long", "deck-2", 3 * 86_400_000, &whole)),
        ("deck-2", "notes.txt", "not one".into()),
        ("deck-2", "broken.json", "{".into()),
    ] {
        let dir = format!("ai/seminars/{deck}");
        root.create_dir(&dir).expect("made");
        root.write(&format!("{dir}/{name}"), text.as_bytes()).expect("written");
    }
    w
}

fn asked(w: &mut Window, name: &str, input: &str) -> ToolResult {
    let Element::Object(input) = parse(input).expect("JSON") else { panic!("not an object") };
    let call = ToolUse { id: "t1".into(), name: name.into(), input, extra: None, extra_from: String::new() };
    let calls = w.hands.app.with(|host: &mut Host, _| host.calls());
    let waiting = calls.ask(call, Caller::default);
    for _ in 0..5_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

#[test]
fn the_seminars_kept_are_listed_newest_first_and_a_search_reads_the_deck_in_view() {
    let mut w = window();
    let all = asked(&mut w, "seminar_search", "{}");
    assert_eq!(all.summary, "3 seminars", "no deck in view: every deck's");
    let lines: Vec<&str> = all.content.lines().collect();
    assert_eq!(
        lines[1..],
        [
            "- sem-new · deck-1 · 1970-01-06 · 0:00 · 0 things done · not written out · no sound here",
            "- sem-long · deck-2 · 1970-01-04 · 1:00:09 · 0 things done · written out to 1:01 · no sound here",
            "- sem-old · Lanterns · 1970-01-02 · 1:35 · 1 things done · written out, 1 lines · no sound here",
        ]
    );
    let one = asked(&mut w, "seminar_search", r#"{"deck_id":"deck-2","query":"  "}"#);
    assert_eq!(one.summary, "1 seminars");
    assert_eq!(
        asked(&mut w, "seminar_search", r#"{"deck_id":"deck-9"}"#).content,
        "No seminars are kept for this deck."
    );
    let hits = asked(&mut w, "seminar_search", r#"{"deck_id":"all","query":"lantern"}"#);
    assert_eq!(hits.summary, "3 hits");
    assert_eq!(
        hits.content.lines().nth(1),
        Some("seminar:sem-old@00:02 — [00:02–00:06] You: \"The Lantern opens the turn\"")
    );
    let first = asked(&mut w, "seminar_search", r#"{"deck_id":"all","query":"lantern","limit":1}"#);
    assert_eq!(first.summary, "1 hits");
    let none = asked(&mut w, "seminar_search", r#"{"query":"harbour"}"#);
    assert_eq!(
        (none.content.as_str(), none.summary.as_str()),
        ("Nothing in the seminars matches “harbour”.", "No hits")
    );
}

#[test]
fn a_seminar_is_read_a_part_or_a_stretch_at_a_time() {
    let mut w = window();
    let head = "Seminar sem-old · Lanterns · 1:35 · 1 things done · written out, 1 lines · no sound here";
    let whole = asked(&mut w, "seminar_read", r#"{"id":"sem-old"}"#);
    assert_eq!(
        whole.content,
        format!(
            "{head}\nPart 1 of 1, 00:02–00:03; cite as seminar:sem-old@00:02 and so on.\n\n[00:02–00:06] You: \"The Lantern \
             opens the turn\"\n[00:03] Builder · Added a Lantern\n\n(part 1 of 1: the end)"
        )
    );
    let stretch = asked(&mut w, "seminar_read", r#"{"id":"sem-old","from":" 00:03 "}"#);
    assert_eq!(stretch.content, format!("{head}\n\n[00:03] Builder · Added a Lantern"));
    assert_eq!(stretch.summary, "Read sem-old from 00:03");
    let quiet = asked(&mut w, "seminar_read", r#"{"id":"sem-old","from":"1:00:00","to":"2:00:00"}"#);
    assert!(quiet.content.ends_with("(nothing in that stretch)"), "{}", quiet.content);
    for (key, at) in [("from", "soon"), ("to", "9")] {
        let bad = asked(&mut w, "seminar_read", &format!("{{\"id\":\"sem-old\",\"{key}\":\"{at}\"}}"));
        assert_eq!((bad.is_error, bad.content), (true, format!("{key} is mm:ss or h:mm:ss")));
    }
    let gone = asked(&mut w, "seminar_read", r#"{"id":"sem-9"}"#);
    assert_eq!(
        (gone.is_error, gone.summary.as_str()),
        (true, "No seminar sem-9 is kept here; seminar_search lists them.")
    );
    assert_eq!(asked(&mut w, "seminar_read", r#"{"id":"sem-new"}"#).summary, "Empty");
    let part = asked(&mut w, "seminar_read", r#"{"id":"sem-long"}"#);
    assert!(part.content.ends_with("(part 1 of 2: write what this part taught, then read part 2)"));
    let last = asked(&mut w, "seminar_read", r#"{"id":"sem-long","part":99}"#);
    assert_eq!(last.summary, "Part 2 of 2");
    assert!(last.content.contains("Part 2 of 2, 01:01–1:00:05; cite as seminar:sem-long@01:01 and so on."));
    let cut = asked(&mut w, "seminar_read", r#"{"id":"sem-long","to":"1:00:00"}"#);
    assert!(cut.content.ends_with("\n… (cut: read on from a later moment)"));
}
