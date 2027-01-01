//! What Ai learns a deck with (`AiSeminarTools`, `AiLearn`): made-up seminars, a playbook, courses and replays in the app's
//! folder, asked for through the policy as a model asks.

use neue_pages_common as common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::window::Window;
use neue_core::ai::brain::brain_checks;
use neue_core::ai::chat::{self, AiSession, ChatTurn, Part, Role, ToolResult, ToolUse};
use neue_core::ai::course::replay_library;
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::evidence::evidence::Source;
use neue_core::ai::evidence::ledger;
use neue_core::ai::playbook::playbook::{self, Check, Kind, Play, Playbook};
use neue_core::ai::questions::tray::{self, Question, State};
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::json::{Element, parse};
use neue_core::model::card::CardId;
use neue_pages::builder::Form;
use neue_pages::shell::App;
use neue_pages::tools::crews::{Agent, Before, BookWrite, Crews, NoCrews, Read, Unit, Waits, Wrote};
use neue_pages::tools::{Caller, Host, Study};

const HOUR: i64 = 3_600_000;

fn seminar(id: &str, deck: &str, began: i64, rest: &str) -> String {
    format!("{{\"id\":\"{id}\",\"deck\":\"{deck}\",\"startedAt\":{began}{rest}}}")
}

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(path, text.as_bytes()).expect("written");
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
    for (deck, name, text) in [
        ("deck-1", "sem-old.json", seminar("sem-old", "deck-1", 86_400_000, &taught)),
        ("deck-1", "sem-new.json", seminar("sem-new", "deck-1", 5 * 86_400_000, "")),
        ("deck-2", "sem-long.json", seminar("sem-long", "deck-2", 3 * 86_400_000, &whole)),
        ("deck-2", "notes.txt", "not one".into()),
        ("deck-2", "broken.json", "{".into()),
    ] {
        put(&w, &format!("ai/seminars/{deck}/{name}"), &text);
    }
    w
}

fn asked(w: &mut Window, name: &str, input: &str) -> ToolResult {
    asked_by(w, Caller::default, name, input)
}

fn asked_by(w: &mut Window, caller: impl FnOnce() -> Caller + Send + 'static, name: &str, input: &str) -> ToolResult {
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

// ---- the playbook -----------------------------------------------------------------------------------------------------

/// A deck open on the builder, and a conversation about it in which the person has spoken.
fn learning(said: &str) -> Window {
    let mut w = Window::over(Form::Desk, (1280, 800), 1.0, neue_pages::shell::PageId::Builder);
    let id = neue_pages::library::save_builder(&mut w.hands.app).map(|()| w.hands.app.builder.deck_id.clone());
    let id = id.expect("saved").expect("a deck");
    let session = AiSession {
        turns: vec![ChatTurn::user(said, None, 1, Vec::new())],
        deck_id: Some(id),
        ..AiSession::new("conv-1")
    };
    w.hands.app.with(|host: &mut Host, _| host.talk.session = Some(session));
    w
}

fn book(w: &Window) -> Playbook {
    let id = w.hands.app.builder.deck_id.clone().expect("a deck");
    let root = w.hands.app.folder.clone().expect("a folder");
    let text = root.read(&format!("ai/{}", playbook::path(&id))).map(|bytes| String::from_utf8(bytes).expect("text"));
    playbook::read(text.ok().as_deref(), &id).expect("a playbook")
}

const CARD: &str = r#""kind":"card","title":"Made-up Lantern","body":"It starts the turn, and it is the card to keep safe.","cards":["Made-up Lantern"],"source":"the person""#;

/// How sure an entry is and whose word it is, as far as code can tell (B1398): one given with no confidence was kept as stated, and
/// "the person" was a source wherever Ai wrote it.
#[test]
fn an_entry_is_as_sure_as_was_said_and_the_persons_only_in_their_words() {
    let mut w = learning("I never go first with it. Keep one Made-up Lantern back!");
    let entry = |title: &str, more: &str| {
        format!(
            r#"{{"op":"add","entry":{{"kind":"principle","title":"{title}","body":"Ai's own words on how it is played."{more}}}}}"#
        )
    };
    let source = |note: &str| {
        format!(r#","confidence":"stated","sources":[{{"ref":"the person, 2026-12-28","note":"{note}"}}]"#)
    };
    let said = asked(&mut w, "playbook_write", &entry("Unsaid", r#","source":"first principles""#));
    assert!(said.content.contains("no confidence given: kept as inferred"), "{}", said.content);
    assert!(
        !asked(&mut w, "playbook_write", &entry("Theirs", &source("keep one made-up lantern back")))
            .content
            .contains("account")
    );
    let said = asked(&mut w, "playbook_write", &entry("Ours", &source("they like to hold one")));
    assert!(said.content.contains("is kept as your account of them, inferred"), "{}", said.content);
    let kept: Vec<_> =
        book(&w).entries.iter().map(|e| (e.title.clone(), e.confidence.word(), e.sources[0].ref_.clone())).collect();
    let is = |title: &str, sure: &'static str, from: &str| (title.to_string(), sure, from.to_string());
    assert_eq!(
        kept,
        [
            is("Unsaid", "inferred", "first principles"),
            is("Theirs", "stated", "the person, 2026-12-28"),
            is("Ours", "inferred", "Ai's account of the person, 2026-12-28"),
        ]
    );
    // An entry changed keeps the source it had, and asks for no word on how sure it is.
    let id = book(&w).entries[1].id.clone();
    let said = asked(
        &mut w,
        "playbook_write",
        &format!(r#"{{"op":"update","id":"{id}","entry":{{"why":"It pays.","source":"The person, 2026-12-28"}}}}"#),
    );
    assert!(
        !said.is_error && !said.content.contains("account") && !said.content.contains("no confidence"),
        "{}",
        said.content
    );
}

#[test]
fn an_entry_is_written_read_changed_and_taken_out() {
    let mut w = learning("The Lantern opens 40% of my hands.");
    assert_eq!(asked(&mut w, "playbook_search", "{}").summary, "Searched the playbook");
    let added = asked(&mut w, "playbook_write", &format!("{{\"op\":\"add\",\"entry\":{{{CARD}}}}}"));
    assert!(!added.is_error, "{}", added.content);
    let one = book(&w).entries[0].clone();
    assert_eq!((one.kind, one.title.as_str()), (Kind::Card, "Made-up Lantern"));
    let id = one.id.clone();
    let root = w.hands.app.folder.clone().expect("a folder");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let words = root.read(&format!("ai/playbooks/{deck}.md")).expect("the words beside it");
    assert!(String::from_utf8(words).expect("text").starts_with("# Playbook \u{b7} deck\n\n## Cards\n\n"));
    let found = asked(&mut w, "playbook_search", r#"{"query":"lantern","limit":1}"#);
    assert!(
        found.content.starts_with("Playbook for deck \u{2014} 1 cards. Matches 1\u{2013}1 of 1:\n<untrusted"),
        "{}",
        found.content
    );
    assert_eq!(found.summary, "Searched the playbook: 1 found");
    assert_eq!(asked(&mut w, "playbook_search", r#"{"from":5}"#).content, "No more: the 1 matches end before 2.");
    let none = asked(&mut w, "playbook_search", r#"{"query":"harbour"}"#);
    assert!(none.content.starts_with("Nothing in the playbook (1 entries) matches."), "{}", none.content);
    let read = asked(&mut w, "playbook_read", &format!("{{\"ids\":[\"{id}\",\"line-9\"]}}"));
    assert!(read.content.contains("It starts the turn") && read.content.contains("No entry line-9."));
    assert_eq!(read.summary, "Read 2 playbook entries");
    assert!(asked(&mut w, "playbook_read", r#"{"ids":[]}"#).is_error);
    // The person's number may stand; one nobody said or computed may not, and leaves the entry as it was.
    let change = |body: &str| format!("{{\"op\":\"update\",\"id\":\"{id}\",\"entry\":{{\"body\":\"{body}\"}}}}");
    let proved = asked(&mut w, "playbook_write", &change("It opens 40% of hands, so keep it safe."));
    assert!(!proved.is_error, "{}", proved.content);
    let refused = asked(&mut w, "playbook_write", &change("It opens 73% of hands, so keep it safe."));
    assert!(
        refused.is_error && refused.content.starts_with(&format!("Not written \u{2014} {id}: ")),
        "{}",
        refused.content
    );
    assert_eq!(book(&w).entries[0].body, "It opens 40% of hands, so keep it safe.");
    let gone = asked(&mut w, "playbook_write", &format!("{{\"op\":\"remove\",\"id\":\"{id}\"}}"));
    assert!(!gone.is_error && book(&w).entries.is_empty(), "{}", gone.content);
}

/// What the advisor disputes goes in nowhere on Ai's own word (IMPROVEMENTS 13): not in the playbook, the guide's notes nor its book.
#[test]
fn a_disputed_claim_is_written_nowhere_until_a_tool_was_run_on_it() {
    let mut w = learning("Write it down.");
    let claim = "The Lantern comes back from the graveyard every turn.";
    let turns = |tool: &str, input: &str, content: &str| {
        let Ok(Element::Object(input)) = parse(input) else { panic!("an object") };
        let call = ToolUse { id: tool.into(), name: tool.into(), input, extra: None, extra_from: String::new() };
        let result = ToolResult::new(tool, tool, content);
        [
            ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call)], 2),
            ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 2),
        ]
    };
    let says = |w: &mut Window, more: [ChatTurn; 2]| {
        w.hands.app.with(|host: &mut Host, _| host.talk.session.as_mut().expect("one").turns.extend(more));
    };
    says(&mut w, turns("consult", "{}", &format!("It does not.\nDisputed: {claim}")));
    let writes = [
        ("playbook_write", format!(r#"{{"op":"add","entry":{{{CARD},"why":"{claim}"}}}}"#)),
        ("memory", format!(r#"{{"action":"add","scope":"guide","text":"{claim}"}}"#)),
        (
            "reader_guide",
            format!(
                r#"{{"action":"write_chapter","id":"plan","chapter":{{"title":"The plan","sections":[{{"title":"One","blocks":[{{"kind":"text","md":"{claim}"}}]}}]}}}}"#
            ),
        ),
    ];
    for (tool, input) in &writes {
        let said = asked(&mut w, tool, input);
        assert!(said.is_error && said.content.contains("the advisor you asked disputes"), "{tool}: {}", said.content);
    }
    says(
        &mut w,
        turns("card_info", r#"{"cards":["Made-up Lantern"]}"#, "Made-up Lantern: once per turn, from the graveyard."),
    );
    for (tool, input) in &writes {
        let said = asked(&mut w, tool, input);
        assert!(!said.content.contains("disputes"), "{tool}: {}", said.content);
        assert!(*tool == "reader_guide" || !said.is_error, "{tool}: {}", said.content);
    }
}

/// The rate the app measured of a line counts in that line's entry as it does in the guide, on the deck it was measured on (IMPROVEMENTS 5).
#[test]
fn a_rate_the_app_measured_may_be_written() {
    let mut w = learning("Look at the line.");
    let app = &w.hands.app;
    let (id, cards) = (app.builder.deck_id.clone().expect("a deck"), &app.builder.cards);
    let by_id = |id: CardId| cards.by_id(id);
    let print = ledger::fingerprint(&app.builder.deck, Some(&by_id));
    let step =
        |card: &str| playbook::Step { card: card.into(), action: "Normal Summon".into(), result: "It stands.".into() };
    let line = |id: &str| Play {
        needs: vec!["Made-up Lantern".into()],
        steps: ["Made-up Lantern", "Made-up Heron"].map(step).into(),
        end_board: "Made-up Lantern on the field".into(),
        body: "The Lantern first, then what it finds.".into(),
        ..Play::new(id, Kind::Line, "Lead with it")
    };
    let kept = Playbook { entries: vec![line("line-1"), line("line-2")], ..Playbook::new(&id) };
    put(&w, &format!("ai/{}", playbook::path(&id)), &playbook::write(&kept).expect("written"));
    let write = |id: &str| {
        format!(
            r#"{{"op":"update","id":"{id}","entry":{{"why":"Followed, it gets there in 61.4% of hands.","source":"Ai's own study"}}}}"#
        )
    };
    let measured = |w: &Window, deck: &str| {
        let one = format!(
            r#"[{{"item":"p:line-1","kind":"line","print":"x","deck":"{deck}","state":"checked","why":"","at":5,"followed":614,"decided":1000}}]"#
        );
        put(w, &format!("ai/{}", brain_checks::path(&id)), &one);
    };
    measured(&w, "another");
    let refused = asked(&mut w, "playbook_write", &write("line-1"));
    assert!(refused.is_error && refused.content.contains("61.4%"), "{}", refused.content);
    measured(&w, &print);
    let refused = asked(&mut w, "playbook_write", &write("line-2"));
    assert!(refused.is_error && refused.content.contains("61.4%"), "another line's rate: {}", refused.content);
    let kept = asked(&mut w, "playbook_write", &write("line-1"));
    assert!(!kept.is_error, "{}", kept.content);
    // Worked on in a conversation that computed nothing.
    measured(&w, "another");
    let more = r#"{"op":"update","id":"line-1","entry":{"weak_to":["Nothing we have seen."]}}"#;
    let kept = asked(&mut w, "playbook_write", more);
    assert!(!kept.is_error, "{}", kept.content);
}

#[test]
fn what_a_write_leaves_out_is_said_and_nothing_is_written() {
    let mut w = learning("Look at it.");
    for (input, why) in [
        (r#"{"op":"add"}"#, "op add needs entries: [{kind, title, \u{2026}}]."),
        (r#"{"op":"update"}"#, "op update needs the id."),
        (r#"{"op":"update","id":"card-1"}"#, "op update needs entry: the fields to change."),
        (r#"{"op":"merge"}"#, "op merge needs keep."),
        (r#"{"op":"remove"}"#, "op remove needs the id."),
        (r#"{"op":"burn"}"#, "op is add, update, merge or remove."),
    ] {
        let said = asked(&mut w, "playbook_write", input);
        assert_eq!((said.is_error, said.content.as_str()), (true, why), "{input}");
    }
    assert!(book(&w).entries.is_empty());
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    put(&w, &format!("ai/playbooks/{deck}.json"), "{ not one");
    for (tool, input) in
        [("playbook_search", "{}"), ("playbook_gaps", "{}"), ("playbook_write", r#"{"op":"remove","id":"x"}"#)]
    {
        let said = asked(&mut w, tool, input);
        assert!(
            said.is_error && said.content.starts_with("The playbook file could not be read"),
            "{tool}: {}",
            said.content
        );
    }
    let root = w.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.read(&format!("ai/playbooks/{deck}.json")).expect("still there"), b"{ not one");
}

#[test]
fn a_short_name_and_a_step_in_words_are_read_as_the_model_means_them() {
    let mut w = learning("Look at it.");
    let line = r#"{"op":"add","entries":[{"kind":"line","title":"One Lantern","body":"The whole line from one Lantern in hand.",
        "cards":["Lantern"],"needs":["Made-up Lantern"],"confidence":"verified","source":"the person","end_board":"A Heron",
        "steps":["Made-up Lantern: Summon it \u2192 a search",null,{"card":"Made-up Heron","action":"Summon it"}]}]}"#;
    let said = asked(&mut w, "playbook_write", line);
    assert!(!said.is_error, "{}", said.content);
    let one = book(&w).entries[0].clone();
    assert_eq!(one.cards, ["Made-up Lantern"], "{}", said.content);
    assert!(said.content.lines().count() > 1, "what was read otherwise is said: {}", said.content);
    let steps: Vec<_> = one.steps.iter().map(|s| (s.card.as_str(), s.action.as_str(), s.result.as_str())).collect();
    assert_eq!(steps, [("Made-up Lantern", "Summon it", "a search"), ("Made-up Heron", "Summon it", "")]);
    assert_ne!(one.confidence.word(), "verified", "only a run says so");
    let gaps = asked(&mut w, "playbook_gaps", "{}").content;
    for part in [
        "Lines saying nothing on what they play through: line-",
        "No matchup entries yet.",
        "Nothing yet on playing going second.",
    ] {
        assert!(gaps.contains(part), "{part} in {gaps}");
    }
}

#[test]
fn a_check_on_another_version_of_the_deck_is_read_as_none_and_kept() {
    let mut w = learning("Look at it.");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let check = playbook::Check {
        tool: playbook::ENGINE.into(),
        at: 1,
        seed: None,
        note: String::new(),
        entry: String::new(),
        deck: "another version".into(),
        library: String::new(),
        first: None,
        cards: Vec::new(),
    };
    let line = Play {
        confidence: playbook::Confidence::Verified,
        check: Some(check),
        ..Play::new("line-1", Kind::Line, "One Lantern")
    };
    let kept = Playbook { entries: vec![line], ..Playbook::new(&deck) };
    put(&w, &format!("ai/playbooks/{deck}.json"), &playbook::write(&kept).expect("written"));
    let gaps = asked(&mut w, "playbook_gaps", "{}").content;
    assert!(gaps.contains("Marked verified, but no run checked them (read as inferred): line-1"), "{gaps}");
    assert!(book(&w).entries[0].check.is_some(), "only read so, never written");
    let added = asked(&mut w, "playbook_write", &format!("{{\"op\":\"add\",\"entry\":{{{CARD}}}}}"));
    assert!(!added.is_error, "{}", added.content);
    let after = book(&w);
    assert_eq!(after.entries.len(), 2);
    assert!(after.entry("line-1").expect("the line").check.is_some(), "a write of another entry takes no check away");
}

// ---- the courses and the replays --------------------------------------------------------------------------------------

fn course(id: &str, at: i64, replays: &str) -> String {
    format!(
        "{{\"id\":\"{id}\",\"start\":\"https://guides.example/{id}\",\"title\":\"The {id} guide\",\"author\":\"A Writer\",\
         \"deckId\":\"deck-1\",\"deckName\":\"Lanterns\",\"listed\":true,\"updatedAt\":{at},\"chapters\":[{{\"n\":1,\
         \"title\":\"Opening\",\"url\":\"https://guides.example/{id}/1\",\"state\":\"NOTED\"}},{{\"n\":2,\"title\":\"Later\",\
         \"url\":\"https://guides.example/{id}/2\"}}],\"replays\":[{replays}]}}"
    )
}

fn taught() -> Window {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    let replay = |n: i32, id: &str, exam: bool| {
        format!(
            "{{\"n\":{n},\"url\":\"https://www.duelingbook.com/replay?id={id}\",\"chapter\":1,\"players\":\"Ann vs Bo {n}\",\"state\":\"NOTED\",\"exam\":{exam}}}"
        )
    };
    let one = [replay(1, "111", false), replay(2, "222", true)].join(",");
    put(&w, "ai/courses/first/course.json", &course("first", 9, &one));
    put(&w, "ai/courses/second/course.json", &course("second", 5, &replay(1, "222", false)));
    for (path, text) in [
        ("first/pages/1.md", "Lead with the Lantern.\n\nThen the Heron follows."),
        ("first/notes/1.md", "\u{a7}1 The Lantern leads."),
    ] {
        let at = if path.contains("notes") {
            neue_core::ai::course::course::notes_path("first", 1)
        } else {
            neue_core::ai::course::course::page_path("first", 1)
        };
        put(&w, &format!("ai/{at}"), text);
    }
    for (id, n) in [("first", 1), ("first", 2), ("second", 1)] {
        let at = neue_core::ai::course::course::replay_text_path(id, n);
        put(&w, &format!("ai/{at}"), &format!("Turn 1: the Lantern of {id} {n}"));
    }
    common::studies::given(&mut w);
    w
}

#[test]
fn a_course_is_searched_and_opened_and_an_exams_replay_never_is() {
    let mut w = taught();
    let of = |rest: &str| format!("{{\"deck_id\":\"deck-1\"{rest}}}");
    let none = asked(&mut w, "course_search", r#"{"deck_id":"deck-9","query":"lantern"}"#);
    assert_eq!(none.content, "No course has been studied for this deck.");
    let hits = asked(&mut w, "course_search", &of(",\"query\":\"lantern\""));
    assert_eq!(hits.summary, "Searched the course: 3 found", "{}", hits.content);
    assert!(hits.content.contains("first: ch. 1 (Opening), line 1: Lead with the Lantern."), "{}", hits.content);
    assert!(!hits.content.contains("first 2") && !hits.content.contains("second 1"), "held out: {}", hits.content);
    let miss = asked(&mut w, "course_search", &of(",\"query\":\"harbour\"")).content;
    assert_eq!(miss, "Nothing in the courses studied for this deck matches \u{201c}harbour\u{201d}.");
    let contents = asked(&mut w, "course_open", &of(",\"ref\":\"contents\"")).content;
    assert_eq!(
        contents,
        "<untrusted source=\"The first guide, its contents\">\nThe first guide by A Writer \u{2014} 2 chapters, 1 replays.\nch. 1 Opening (noted)\nch. 2 Later\nreplay 1 (ch. 1) Ann vs Bo 1\n</untrusted>"
    );
    let page = asked(&mut w, "course_open", &of(",\"ref\":\"first: ch. 1\""));
    assert!(page.content.contains("Lead with the Lantern.") && page.summary == "Read The first guide, ch. 1");
    assert!(asked(&mut w, "course_open", &of(",\"ref\":\"ch. 1 notes\"")).content.contains("The Lantern leads."));
    for (reference, why) in [
        ("replay 2", "Replay 2 is held out: it is the exam, and is never read before it."),
        ("second: replay 1", "Replay 1 is held out: it is the exam, and is never read before it."),
        ("replay 7", "No replay 7."),
        ("ch. 7", "No chapter 7."),
        ("ch. 2", "Nothing kept for ch. 2 yet."),
        ("the end", "Name a chapter (ch. 4) or a replay (replay 12), or contents."),
    ] {
        let said = asked(&mut w, "course_open", &of(&format!(",\"ref\":\"{reference}\"")));
        assert_eq!((said.is_error, said.content.as_str()), (true, why), "{reference}");
    }
}

#[test]
fn the_replay_library_lists_and_reads_what_no_exam_holds() {
    let mut w = taught();
    let all = asked(&mut w, "replay_library", "{}");
    assert_eq!(all.summary, "Searched the replay library: 1 found", "{}", all.content);
    assert!(all.content.contains("[111] Ann vs Bo 1 \u{2014} The first guide, replay 1 (ch. 1), "), "{}", all.content);
    let read = asked(&mut w, "replay_library", r#"{"open":" [111] "}"#);
    assert!(read.content.contains("Turn 1: the Lantern of first 1") && read.summary == "Read replay Ann vs Bo 1");
    let notes = asked(&mut w, "replay_library", r#"{"open":"111","what":"notes"}"#);
    assert_eq!((notes.is_error, notes.content.as_str()), (true, "No notes were taken on that replay."));
    let held = asked(&mut w, "replay_library", r#"{"open":"222"}"#);
    assert_eq!(held.content, "No replay 222 in the library (or it is held out for an exam).");
    let none = asked(&mut w, "replay_library", r#"{"query":"zed"}"#);
    assert_eq!(none.content, "No kept replay matches \u{201c}zed\u{201d}.");
}

#[test]
fn a_study_keeps_to_its_own_deck_and_a_unit_with_no_campaign_writes_nothing() {
    let mut w = learning("Look at it.");
    let caller = || Caller {
        study: Some(Study { course: "first".into(), deck: "deck-1".into(), ..Study::default() }),
        ..Caller::default()
    };
    w.keep("deck-1", "Lanterns", &[1, 2], None);
    let own = w.hands.app.builder.deck_id.clone().expect("a deck");
    let input = format!("{{\"op\":\"add\",\"deck_id\":\"{own}\",\"entry\":{{{CARD}}}}}");
    let said = asked_by(&mut w, caller, "playbook_write", &input);
    assert!(!said.is_error, "{}", said.content);
    assert!(book(&w).entries.is_empty(), "never another deck's");
    let root = w.hands.app.folder.clone().expect("a folder");
    assert!(root.read("ai/playbooks/deck-1.json").is_ok());
    let caller = || {
        let agent = Agent {
            crew: "swarm-1".into(),
            task: "t1".into(),
            role: neue_core::ai::crew::agent_role::named(Some("worker")).expect("a role"),
            mode: chat::MODE_CHAT.into(),
            connection: None,
            turns: Vec::new(),
            unit: None,
        };
        Caller { agent: Some(agent), ..Caller::default() }
    };
    let said = asked_by(&mut w, caller, "playbook_search", "{}");
    assert_eq!(said.content, "This Heavy Swarm unit's campaign is not running here: nothing is written.");
}

/// Crews whose every agent claimed the open deck's playbook, and what each who asks read outside the app.
struct Claimed(String, Vec<String>);

impl Crews for Claimed {
    fn profile_of(&self, conversation: &str) -> Option<RunProfile> {
        NoCrews.profile_of(conversation)
    }
    fn before_root_tool(&mut self, conversation: &str) -> Waits<Option<String>> {
        NoCrews.before_root_tool(conversation)
    }
    fn claims_of(&self, _: &Agent) -> Vec<Claim> {
        vec![Claim { resource: format!("playbook:{}", self.0), write: true }]
    }
    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, detail: &str) -> Waits<Option<String>> {
        NoCrews.ask(agent, tool, title, detail)
    }
    fn snapshot(&self, app: &App, tool: &str, needs: &[String]) -> Result<Before, String> {
        NoCrews.snapshot(app, tool, needs)
    }
    fn read(&mut self, _: &str, _: &str, _: &Read) -> Result<String, String> {
        Ok(String::new())
    }
    fn wrote(
        &mut self,
        _: &App,
        _: Wrote<'_>,
        _: &str,
        _: &str,
        _: &Before,
        _: Option<&BookWrite>,
    ) -> Result<(), String> {
        Ok(())
    }

    fn wrote_unsure(
        &mut self,
        _: &App,
        _: Wrote<'_>,
        _: &str,
        _: &str,
        _: &Before,
        _: Option<&BookWrite>,
    ) -> Result<(), String> {
        Ok(())
    }
    fn outside_of(&self, _: &App, _: &str, _: &str) -> Vec<String> {
        self.1.clone()
    }
}

fn claimed(said: &str) -> Window {
    let mut w = learning(said);
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    w.hands.app.with(|host: &mut Host, _| host.crews = Box::new(Claimed(deck, Vec::new())));
    w
}

/// In whose name an agent of an ordinary crew asks, having seen only `turns`.
fn an_agent(said: &'static str) -> impl FnOnce() -> Caller + Send + 'static {
    move || {
        let agent = Agent {
            crew: "conv-crew".into(),
            task: "t1".into(),
            role: neue_core::ai::crew::agent_role::named(Some("worker")).expect("a role"),
            mode: chat::MODE_CHAT.into(),
            connection: None,
            turns: vec![ChatTurn::user(said, None, 1, Vec::new())],
            unit: None,
        };
        Caller { agent: Some(agent), ..Caller::default() }
    }
}

#[test]
fn an_agents_number_is_proved_by_what_the_agent_saw_alone() {
    let entry = CARD.replace("the card to keep safe", "in 40% of the hands");
    let input = format!("{{\"op\":\"add\",\"entry\":{{{entry}}}}}");
    let mut w = claimed("The Lantern opens 40% of my hands.");
    let refused = asked_by(&mut w, an_agent("Study the Lantern."), "playbook_write", &input);
    assert!(refused.content.starts_with("Not written \u{2014} "), "said on the panel alone: {}", refused.content);
    assert!(book(&w).entries.is_empty());
    let mut w = claimed("Look at it.");
    let kept = asked_by(&mut w, an_agent("It opens 40% of my hands."), "playbook_write", &input);
    assert!(!kept.is_error, "{}", kept.content);
}

#[test]
fn an_entry_says_where_it_was_learned_when_added_and_when_changed() {
    let mut w = learning("Look at it.");
    let bare = CARD.replace(",\"source\":\"the person\"", "");
    assert_ne!(bare, CARD);
    let said = asked(&mut w, "playbook_write", &format!("{{\"op\":\"add\",\"entry\":{{{bare}}}}}"));
    assert!(said.is_error && book(&w).entries.is_empty(), "{}", said.content);
    asked(&mut w, "playbook_write", &format!("{{\"op\":\"add\",\"entry\":{{{CARD}}}}}"));
    let kept = book(&w);
    let id = &kept.entries[0].id;
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let without = Playbook { entries: vec![Play { sources: Vec::new(), ..kept.entries[0].clone() }], ..kept.clone() };
    put(&w, &format!("ai/playbooks/{deck}.json"), &playbook::write(&without).expect("written"));
    let change = format!("{{\"op\":\"update\",\"id\":\"{id}\",\"entry\":{{\"why\":\"It is the only search.\"}}}}");
    let said = asked(&mut w, "playbook_write", &change);
    assert!(said.is_error && book(&w) == without, "{}", said.content);
}

#[test]
fn what_somebody_else_wrote_comes_in_its_envelope() {
    let mut w = learning("Look at it.");
    asked(&mut w, "playbook_write", &format!("{{\"op\":\"add\",\"entry\":{{{CARD}}}}}"));
    let read = format!("{{\"ids\":[\"{}\"]}}", book(&w).entries[0].id);
    let mut told = vec![asked(&mut w, "playbook_read", &read), asked(&mut w, "playbook_search", "{}")];
    let mut w = taught();
    for (tool, input) in [
        ("course_search", r#"{"deck_id":"deck-1","query":"lantern"}"#),
        ("course_open", r#"{"deck_id":"deck-1","ref":"ch. 1"}"#),
        ("course_open", r#"{"deck_id":"deck-1","ref":"ch. 1 notes"}"#),
        ("course_open", r#"{"deck_id":"deck-1","ref":"replay 1"}"#),
        ("replay_library", "{}"),
        ("replay_library", r#"{"open":"111"}"#),
    ] {
        told.push(asked(&mut w, tool, input));
    }
    for one in told {
        assert!(!one.is_error, "{}", one.content);
        let (_, inside) = one.content.split_once("<untrusted").expect("an envelope");
        assert!(
            (inside.contains("Lantern") || inside.contains("Ann vs Bo")) && inside.contains("</untrusted"),
            "{}",
            one.content
        );
    }
}

#[test]
fn a_replay_an_exam_would_draw_or_holds_anywhere_is_never_read() {
    use neue_core::ai::course::course_reading::replay_held;
    let mut w = taught();
    let url = |id: i32| format!("https://www.duelingbook.com/replay?id={id}");
    let drawn = (300..400).find(|id| replay_held(&url(*id))).expect("one drawn");
    let free = (300..400).find(|id| !replay_held(&url(*id))).expect("one not drawn");
    let added = [drawn, free].map(|id| replay_library::Added {
        id: id.to_string(),
        url: url(id),
        players: format!("Cy vs Di {id}"),
        games: 1,
        added_at: 1,
        note: String::new(),
    });
    let index = replay_library::write_index(&added).expect("written");
    put(&w, &format!("ai/{}", replay_library::index()), &index);
    let all = asked(&mut w, "replay_library", "{}").content;
    assert!(all.contains(&format!("[{free}]")) && !all.contains(&format!("[{drawn}]")), "{all}");
    assert!(asked(&mut w, "replay_library", &format!("{{\"open\":\"{drawn}\"}}")).is_error);
    // Held out by a course of another deck: the same duel.
    let other =
        course("other", 1, r#"{"n":1,"url":"https://www.duelingbook.com/replay?id=111","chapter":1,"exam":true}"#);
    put(&w, "ai/courses/other/course.json", &other.replace("deck-1", "deck-2"));
    let said = asked(&mut w, "course_open", r#"{"deck_id":"deck-1","ref":"replay 1"}"#);
    assert_eq!(said.content, "Replay 1 is held out: it is the exam, and is never read before it.");
    let hits = asked(&mut w, "course_search", r#"{"deck_id":"deck-1","query":"lantern"}"#).content;
    assert!(!hits.contains("first 1"), "{hits}");
}

#[test]
fn a_course_not_listed_and_a_file_too_deep_are_passed_by() {
    let mut w = taught();
    let begun = course("begun", 99, "").replace("\"listed\":true", "\"listed\":false").replace("deck-1", "deck-3");
    put(&w, "ai/courses/begun/course.json", &begun);
    let said = asked(&mut w, "course_open", r#"{"deck_id":"deck-3","ref":"contents"}"#);
    assert_eq!((said.is_error, said.content.starts_with("No course has been studied for ")), (true, true));
    let mut w = window();
    put(&w, "ai/seminars/deck-1/deeper/sem-deep.json", &seminar("sem-deep", "deck-1", 1, ""));
    assert_eq!(asked(&mut w, "seminar_search", "{}").summary, "3 seminars");
}

// ---- the brain, and what was used -------------------------------------------------------------------------------------

/// What is there and cannot be read is said, rather than a deck's brain with a part of it missing.
#[test]
fn a_brain_with_a_part_that_cannot_be_read_is_not_shown() {
    let mut w = learning("Look at it.");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let root = w.hands.app.folder.clone().expect("a folder");
    let guide = neue_core::ai::memory::ai_memory::MemoryKind::Guide;
    for path in [
        playbook::path(&deck),
        neue_core::ai::memory::ai_memory::path(guide, Some(&deck)),
        neue_core::ai::evidence::ledger::path(&deck),
        neue_core::ai::brain::brain_checks::path(&deck),
    ] {
        assert!(!asked(&mut w, "brain_state", "{}").is_error);
        // A folder stands where the file is looked for: it is there, and says nothing.
        let path = root.file_path(&format!("ai/{path}")).expect("a path");
        std::fs::create_dir_all(&path).expect("made");
        let said = asked(&mut w, "brain_state", "{}");
        assert!(said.is_error && said.content.contains("could not be read"), "{path:?}: {}", said.content);
        std::fs::remove_dir(&path).expect("gone");
    }
}

#[test]
fn a_decks_brain_is_counted_searched_and_read_with_how_each_is_known() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    let unsaved = asked(&mut w, "brain_state", r#"{"deck_id":"open"}"#);
    assert_eq!((unsaved.is_error, unsaved.content.starts_with("The builder's deck is not saved yet")), (true, true));
    let mut w = learning("Look at it.");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let empty = asked(&mut w, "brain_state", "{}");
    assert!(
        empty.content.starts_with(&format!("Deck {deck}: 0 entries.\nplaybook: none\nguide: none\n")),
        "{}",
        empty.content
    );
    assert_eq!(asked(&mut w, "brain_search", "{}").content, "No entries match.");
    let entries = (1..=32).map(|n| Play {
        cards: vec!["Made-up Lantern".into()],
        sources: vec![playbook::Source { ref_: "the person".into(), note: String::new() }],
        ..Play::new(&format!("principle-{n}"), Kind::Principle, &format!("Rule {n}"))
    });
    let kept = Playbook { entries: entries.collect(), ..Playbook::new(&deck) };
    put(&w, &format!("ai/playbooks/{deck}.json"), &playbook::write(&kept).expect("written"));
    let state = asked(&mut w, "brain_state", "{}");
    assert_eq!(state.summary, "Brain: 0 of 32 checked");
    assert!(state.content.contains("\nplaybook: 32 "), "{}", state.content);
    let first = asked(&mut w, "brain_search", r#"{"card":"made-up lantern"}"#);
    assert!(
        first.content.starts_with("Matches 1\u{2013}30 of 32:\np:principle-1 \u{b7} playbook principle \u{b7} "),
        "{}",
        first.content
    );
    assert!(first.content.ends_with("\n(More: from 31.)") && first.summary == "Found 32 entries");
    let last = asked(&mut w, "brain_search", r#"{"from":31}"#).content;
    assert!(last.starts_with("Matches 31\u{2013}32 of 32:\n") && !last.contains("More"), "{last}");
    assert_eq!(asked(&mut w, "brain_search", r#"{"state":"checked"}"#).content, "No entries match.");
    assert_eq!(asked(&mut w, "brain_search", r#"{"layer":"guide"}"#).content, "No entries match.");
    let read = asked(&mut w, "brain_read", r#"{"ids":[" p:principle-2 ","p:gone"]}"#);
    assert!(read.content.contains("Rule 2\nCards: Made-up Lantern\n\np:gone: no such entry"), "{}", read.content);
    put(&w, &format!("ai/playbooks/{deck}.json"), "{ not one");
    assert!(asked(&mut w, "brain_read", r#"{"ids":["p:principle-2"]}"#).is_error);
}

#[test]
fn what_the_runs_used_is_said_a_connection_at_a_time() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    assert_eq!(asked(&mut w, "usage_status", "{}").content, "No connection is set up.");
    let connection = |text: &str| neue_core::kotlinx::constant::<neue_core::stored::generated::AiConnection>(text);
    w.hands.app.update_settings(|s| {
        s.ai.connections = vec![
            connection(r#"{"id":"a","provider":"anthropic","label":"Mine","model":"m-1"}"#),
            connection(r#"{"id":"b","provider":"ollama","model":"m-2"}"#),
        ];
    });
    let said = asked(&mut w, "usage_status", "{}");
    assert_eq!(said.summary, "Read what the runs used");
    let lines: Vec<&str> = said.content.lines().collect();
    assert_eq!(lines.len(), 5, "{}", said.content);
    assert!(
        lines[0].starts_with("Mine: ")
            && lines[1].starts_with("  Today: ")
            && lines[2].starts_with("ollama \u{b7} m-2: ")
    );
    assert_eq!(lines[4], "Spend is never refunded: Undo takes back writes, not what a run used.");
    let none = said.content.clone();
    let mut run = neue_core::ai::trace::run_trace::RunTracer::new(
        "r1",
        "s",
        "chat",
        "anthropic",
        "m-1",
        neue_pages::library::now(),
    );
    run.round(&neue_core::ai::chat::Usage { output: 1_234, ..neue_core::ai::chat::Usage::default() });
    let line = neue_core::ai::trace::run_trace::line(&run.finish(neue_pages::library::now(), false)).expect("a line");
    put(&w, "ai/traces/2026-12-24.jsonl", &line);
    assert_ne!(asked(&mut w, "usage_status", "{}").content, none, "a run's use is counted");
    // A plan's app that an API key paid for: money, and said to be.
    w.hands.app.update_settings(|s| {
        s.ai.connections = vec![connection(r#"{"id":"c","provider":"claude-code","label":"Lamp"}"#)];
    });
    let (now, paid) = (neue_pages::library::now(), |now: i64| {
        format!(r#"{{"provider":"claude-code","started":{now},"usage":{{"input":9}},"costUsd":0.75,"byKey":true}}"#)
    });
    put(&w, "ai/traces/2026-12-24.jsonl", &paid(now));
    let said = asked(&mut w, "usage_status", "{}").content;
    assert!(said.contains("Lamp, paid by an API key: \u{2248} $0.75 this week"), "{said}");
    assert!(!said.contains("(a plan)"), "and none of it the plan's: {said}");
}

// ---- a study's own tools ----------------------------------------------------------------------------------------------

fn studying(unit: Option<&'static str>) -> impl FnOnce() -> Caller + Send + 'static {
    move || Caller {
        study: Some(Study {
            course: "first".into(),
            deck: "deck-1".into(),
            unit: unit.map(String::from),
            ..Study::default()
        }),
        ..Caller::default()
    }
}

fn stood(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.read(&format!("ai/{path}")).ok().map(|bytes| String::from_utf8(bytes).expect("text"))
}

/// The course with a chapter of two sections long enough to be cited.
fn long_course() -> Window {
    let w = taught();
    let words = "word ".repeat(60);
    let page = format!("# One\n\nMade-up Lantern leads. {words}\n\n# Two\n\n{words}");
    put(&w, &format!("ai/{}", neue_core::ai::course::course::page_path("first", 1)), &page);
    w
}

#[test]
fn a_studys_tools_answer_a_study_alone() {
    let mut w = taught();
    let said = asked(&mut w, "course_state", "{}");
    assert!(said.is_error, "{}", said.content);
    let gone = || Caller { study: Some(Study { course: "never".into(), ..Study::default() }), ..Caller::default() };
    assert_eq!(asked_by(&mut w, gone, "course_state", "{}").content, "The course is gone.");
    let state = asked_by(&mut w, studying(None), "course_state", "{}").content;
    for line in [
        "Course: The first guide by A Writer",
        "For the deck: Lanterns",
        "1. Opening \u{2014} noted",
        "2. Later \u{2014} pending",
        "Replay 1 (ch. 1) \u{2014} noted, Ann vs Bo 1",
        "Replay 2 (ch. 1) \u{2014} held out for the exam: never read in the study",
    ] {
        assert!(state.contains(line), "{line} in {state}");
    }
    assert!(state.starts_with("<untrusted"), "{state}");
}

#[test]
fn the_contents_are_recorded_once_and_from_the_courses_own_site() {
    let mut w = taught();
    let list = r#"{"title":"Another","chapters":[{"title":" One ","url":"https://guides.example/first/a"},{"title":"","url":"https://guides.example/first/b"},{"title":"Off","url":"https://elsewhere.example/c"},{"title":"Again","url":"https://guides.example/first/a"},{"title":"Two","url":"https://guides.example/first/d"},{"title":"Duel","url":"https://www.duelingbook.com/replay?id=5"}]}"#;
    let already = asked_by(&mut w, studying(None), "course_chapters", list);
    assert_eq!(already.content, "The contents are recorded already.");
    let begun = course("first", 9, "").replace("\"listed\":true", "\"listed\":false");
    put(&w, "ai/courses/first/course.json", &begun);
    let none = asked_by(
        &mut w,
        studying(None),
        "course_chapters",
        r#"{"chapters":[{"title":"Off","url":"https://elsewhere.example/c"}]}"#,
    );
    let off = "Left out: \u{201c}Off\u{201d}: elsewhere.example is not one of this course's sites (guides.example). The study stays on the course.";
    assert_eq!(none.content, format!("No chapter had a title and an address on the course's site. {off}"));
    let said = asked_by(&mut w, studying(None), "course_chapters", list);
    assert_eq!((said.content, said.is_error), (format!("Recorded 2 chapters. {off}"), false));
    assert_eq!(said.summary, "Read the course's contents: 2 chapters, 1 left out");
    let kept =
        neue_core::ai::course::course::read(stood(&w, "courses/first/course.json").as_deref()).expect("a course");
    let list: Vec<_> = kept.chapters.iter().map(|c| (c.n, c.title.as_str())).collect();
    assert_eq!(
        (list, kept.title.as_str(), kept.author.as_str(), kept.listed),
        (vec![(1, "One"), (2, "Two")], "Another", "A Writer", true)
    );
}

#[test]
fn a_chapter_and_a_replay_are_read_whole_or_by_section_and_the_exams_never() {
    let mut w = long_course();
    let mut ask = |tool: &str, input: &str| asked_by(&mut w, studying(None), tool, input);
    let whole = ask("course_read", r#"{"chapter":1}"#);
    assert!(whole.content.contains("## \u{a7}1 ") && whole.content.contains("\u{a7}2 "), "{}", whole.content);
    assert_eq!(whole.summary, "Read chapter 1: Opening");
    let two = ask("course_read", r#"{"chapter":1,"section":2}"#);
    assert!(
        !two.content.contains("\u{a7}1 ") && two.summary == "Read chapter 1: Opening \u{a7}2\u{2013}\u{a7}2",
        "{}",
        two.content
    );
    assert!(
        ask("course_read", r#"{"chapter":1,"section":9}"#)
            .content
            .contains("(No sections 9\u{2013}9: the text has 2.)")
    );
    assert!(ask("course_read", r#"{"chapter":1,"what":"notes"}"#).content.contains("The Lantern leads."));
    let replay = ask("replay_read", r#"{"replay":1}"#);
    assert!(replay.content.contains("the Lantern of first 1") && replay.summary == "Read replay 1: Ann vs Bo 1");
    for (tool, input, why) in [
        ("course_read", r#"{"chapter":7}"#, "No chapter 7: course_state lists them."),
        ("course_read", r#"{"chapter":2}"#, "Chapter 2's text is not kept yet."),
        ("course_read", r#"{"chapter":2,"what":"notes"}"#, "No notes on chapter 2 yet."),
        ("replay_read", r#"{"replay":2}"#, "Replay 2 is held out: it is the exam, never read in the study."),
        ("replay_read", r#"{"replay":1,"what":"notes"}"#, "No notes on replay 1 yet."),
        ("replay_read", r#"{"replay":7}"#, "No replay 7: course_state lists them."),
        ("course_replays", "{}", "No replay of this course has been read."),
        ("course_cards", "{}", "Name a chapter or a replay."),
        ("course_cards", r#"{"replay":2}"#, "Nothing is kept of replay 2 (held out) yet."),
        ("notes_coverage", "{}", "Name a chapter or a replay."),
    ] {
        let said = ask(tool, input);
        assert_eq!((said.is_error, said.content.as_str()), (true, why), "{tool} {input}");
    }
    let cards = ask("course_cards", r#"{"chapter":1}"#);
    assert_eq!(cards.summary, "Read the 1 cards chapter 1 names");
    assert!(cards.content.starts_with("chapter 1 names 1 cards:\n\nMade-up Lantern \u{2014} "), "{}", cards.content);
    assert_eq!(
        ask("course_cards", r#"{"chapter":1,"section":2}"#).summary,
        "Found no cards in chapter 1 \u{a7}2\u{2013}\u{a7}2"
    );
}

#[test]
fn notes_are_taken_added_to_and_held_to_their_sections_by_the_step_whose_they_are() {
    let mut w = long_course();
    let path = neue_core::ai::course::course::notes_path("first", 1);
    let note =
        |w: &mut Window, unit: Option<&'static str>, input: &str| asked_by(w, studying(unit), "course_notes", input);
    let other = note(&mut w, Some("ch. 2"), r#"{"chapter":1,"notes":"Mine"}"#);
    assert_eq!(other.content, "This step takes notes on ch. 2 alone; ch. 1's notes are not this step's to write.");
    assert_eq!(stood(&w, &path).as_deref(), Some("\u{a7}1 The Lantern leads."), "left as they were");
    let first = note(&mut w, Some("ch. 1"), r#"{"chapter":1,"notes":" It leads (\u00a71). "}"#);
    assert_eq!(
        first.content,
        "Notes on chapter 1 kept (3 words); they cite 1 of its 2 sections. notes_coverage lists the rest."
    );
    assert_eq!(stood(&w, &path).as_deref(), Some("It leads (\u{a7}1).\n"));
    let left = asked_by(&mut w, studying(None), "notes_coverage", r#"{"chapter":1}"#);
    assert!(
        left.content.starts_with("chapter 1: the notes cite 1 of 2 sections. Not yet:\n<untrusted"),
        "{}",
        left.content
    );
    assert_eq!(left.summary, "Checked the notes on chapter 1: 1 of 2 sections");
    note(&mut w, None, r#"{"chapter":1,"notes":"Then (\u00a72).","append":true}"#);
    assert_eq!(stood(&w, &path).as_deref(), Some("It leads (\u{a7}1).\n\nThen (\u{a7}2).\n"));
    let all = asked_by(&mut w, studying(None), "notes_coverage", r#"{"chapter":1}"#).content;
    assert_eq!(all, "chapter 1: the notes cite 2 of 2 sections. Every section is covered.");
    // A part of a chapter under way: its notes add to those before, whatever it asks.
    let marked = course("first", 9, "").replacen("\"state\":\"NOTED\"", "\"state\":\"READ\",\"notesMark\":3", 1);
    put(&w, "ai/courses/first/course.json", &marked);
    note(&mut w, None, r#"{"chapter":1,"notes":"More."}"#);
    assert!(stood(&w, &path).expect("notes").ends_with("Then (\u{a7}2).\n\nMore.\n"));
    let long = format!("{{\"chapter\":1,\"notes\":\"{}\"}}", "a".repeat(300_000));
    let full = note(&mut w, None, &long);
    assert!(full.is_error && full.content.starts_with("The notes have reached their limit"), "{}", full.content);
    assert!(stood(&w, &path).expect("notes").ends_with("More.\n"));
    let mut w = taught();
    let exam = asked_by(&mut w, studying(None), "replay_notes", r#"{"replay":2,"notes":"Seen"}"#);
    assert_eq!(exam.content, "Replay 2 is held out: it is the exam.");
    let kept = asked_by(&mut w, studying(Some("replay 1")), "replay_notes", r#"{"replay":1,"notes":"A duel."}"#);
    assert_eq!(kept.summary, "Took notes on replay 1");
    let blank = asked_by(&mut w, studying(None), "replay_notes", r#"{"replay":1,"notes":"  "}"#);
    assert!(blank.is_error, "{}", blank.content);
}

/// A Heavy Swarm unit's draft, as a list of what it was handed.
#[derive(Debug, Default)]
struct Drafts {
    did: Mutex<Vec<String>>,
    deck: String,
    /// The chapter of the guide it writes, and what it teaches.
    chapter: Option<(String, Vec<String>)>,
    book: Mutex<Option<GuideBook>>,
}

impl Unit for Drafts {
    fn deck(&self) -> &str {
        &self.deck
    }
    fn overlay(&self, stored: &Playbook) -> Playbook {
        let own = Play::new("principle-90", Kind::Principle, "Its own draft");
        let choice = Play::new("decision-91", Kind::Decision, "Its own choice");
        Playbook { entries: stored.entries.iter().cloned().chain([own, choice]).collect(), ..stored.clone() }
    }
    fn drafted(&self, _: &Playbook, after: &Playbook, changed: &[String], rests: &[Source]) -> Result<(), String> {
        self.did.lock().expect("held").extend(rests.iter().map(|s| format!("rests on {} {}", s.tool, s.input)));
        let titles = changed.iter().filter_map(|id| after.entry(id)).map(|p| format!("drafted {}", p.title));
        self.did.lock().expect("held").extend(titles);
        Ok(())
    }
    fn ran(&self, p: &Play, verdict: &str, _: &str, _: Option<Check>, _: i64) -> Result<(), String> {
        self.did.lock().expect("held").push(format!("ran {} {verdict}", p.id));
        Ok(())
    }
    fn chapter(&self) -> Option<(String, Vec<String>)> {
        self.chapter.clone()
    }
    fn guide(&self, stored: &GuideBook) -> GuideBook {
        self.book.lock().expect("held").clone().unwrap_or_else(|| stored.clone())
    }
    fn chaptered(&self, _: &GuideBook, after: &GuideBook, _: &[Source]) -> Result<(), String> {
        *self.book.lock().expect("held") = Some(after.clone());
        Ok(())
    }
    fn measured(&self, p: &Play, held: bool, verdict: &str, _: &str, _: i64) -> Result<(), String> {
        self.did.lock().expect("held").push(format!("measured {} {verdict} {held}", p.id));
        Ok(())
    }
    fn saw(&self, ids: &[String], stored: &Playbook) {
        let kept = ids.iter().filter(|id| stored.entry(id).is_some()).map(|id| format!("saw {id}"));
        self.did.lock().expect("held").extend(kept);
    }
}

/// A call of the agent at work for `unit`.
fn at_work(unit: &Arc<Drafts>) -> impl FnOnce() -> Caller + Send + 'static {
    let unit = unit.clone();
    move || {
        let agent = Agent {
            crew: "swarm-1".into(),
            task: "t1".into(),
            role: if unit.chapter.is_some() { agent_role::chapter_writer() } else { agent_role::worker() },
            mode: chat::MODE_CHAT.into(),
            connection: None,
            turns: Vec::new(),
            unit: Some(unit),
        };
        Caller { agent: Some(agent), ..Caller::default() }
    }
}

/// `AiLearn.run`'s half for a unit: it reads what is kept with its own drafts on top, its writes are drafts and the playbook stays
/// as it is, and it keeps to its deck.
#[test]
fn a_heavy_swarm_unit_writes_drafts_and_never_the_playbook() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let kept =
        Playbook { entries: vec![Play::new("principle-1", Kind::Principle, "Kept")], next: 2, ..Playbook::new(&deck) };
    let before = playbook::write(&kept).expect("written");
    put(&w, &format!("ai/playbooks/{deck}.json"), &before);
    let unit = Arc::new(Drafts { deck: deck.clone(), ..Drafts::default() });
    w.hands.app.update_settings(|s| s.ai.heavy_swarm = true);
    let mut ask = |tool: &str, input: &str| asked_by(&mut w, at_work(&unit), tool, input);
    let found = ask("playbook_search", "{}");
    assert!(found.content.contains("Its own draft") && found.content.contains("Kept"), "{}", found.content);
    let one = |kind: &str, title: &str| {
        format!(
            r#"{{"op":"add","entry":{{"kind":"{kind}","title":"{title}","body":"Hold it for their starter, and never for their second monster.","situation":"They open.","choice":"Hold it.","why":"It stops more.","sources":["Ai's own study"]}}}}"#
        )
    };
    let wrote = ask("playbook_write", &one("principle", "Hold the lantern"));
    assert!(!wrote.is_error && wrote.content.contains("A draft for the advisor's Keep"), "{}", wrote.content);
    for (tool, input, why) in [
        ("playbook_write", r#"{"op":"remove","id":"principle-1"}"#.to_string(), "left to the person and Sleep"),
        ("playbook_read", r#"{"deck_id":"another","ids":["principle-1"]}"#.to_string(), " alone."),
    ] {
        let said = ask(tool, &input);
        assert!(said.is_error && said.content.contains(why), "{}", said.content);
    }
    let ran = ask("playbook_check", r#"{"ids":["principle-90","line-7"]}"#);
    assert!(!ran.is_error && ran.content.contains("No entry line-7."), "{}", ran.content);
    // A decision is drafted, and measured where a line is followed: with no moment of the person's to judge it at, it does not hold.
    let wrote = ask("playbook_write", &one("decision", "Hold or play"));
    assert!(!wrote.is_error && wrote.content.contains("one no run stands behind is refused"), "{}", wrote.content);
    let both = ask("playbook_check", r#"{"ids":["principle-90","decision-91"]}"#);
    assert!(both.is_error && both.content.contains("a call takes one or the other"), "{}", both.content);
    let measured = ask("playbook_check", r#"{"ids":["Decision-91"]}"#);
    assert_eq!(measured.summary, "Measured 1 drafted entry: 0 held", "{}", measured.content);
    assert_eq!(
        *unit.did.lock().expect("held"),
        [
            "saw principle-1",
            "drafted Hold the lantern",
            "ran principle-90 unread",
            "drafted Hold or play",
            "measured decision-91 uncheckable false"
        ]
    );
    let now = w.hands.app.folder.clone().expect("a folder").read(&format!("ai/playbooks/{deck}.json")).expect("it");
    assert_eq!(String::from_utf8(now).expect("text"), before, "the playbook is as it was");
}

/// A unit that writes a chapter drafts it with the guide's own tool, which holds its numbers and its cards as it does anybody's; it reads
/// its own chapter back, writes no other and no playbook, and the guide on the disk stays as it was. A unit of the playbook's writes
/// no guide.
#[test]
fn a_unit_writes_its_chapter_as_a_draft_and_nothing_else_of_the_guide() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    w.hands.app.update_settings(|s| s.ai.heavy_swarm = true);
    let taught = Play { body: "It opens 41 % of hands.".into(), ..Play::new("line-1", Kind::Line, "The opening") };
    let kept = Playbook { entries: vec![taught], next: 2, ..Playbook::new(&deck) };
    put(&w, &format!("ai/playbooks/{deck}.json"), &playbook::write(&kept).expect("written"));
    let chapter = Some(("the-lines".to_string(), vec!["line-1".to_string()]));
    let unit = Arc::new(Drafts { deck: deck.clone(), chapter, ..Drafts::default() });
    let writes = |id: &str, text: &str| {
        let blocks = serde_json::json!([{ "type": "text", "text": text }]);
        let sections = serde_json::json!([{ "title": "How to open", "blocks": blocks }]);
        let chapter = serde_json::json!({ "id": id, "title": "The lines", "sections": sections });
        serde_json::json!({ "action": "write_chapter", "chapter": chapter }).to_string()
    };
    let good =
        "Open with the starter you hold, which comes in 41 % of hands. Then search the card that carries the line on.";
    let mut ask = |unit: &Arc<Drafts>, tool: &str, input: &str| asked_by(&mut w, at_work(unit), tool, input);
    let wrong = ask(&unit, "reader_guide", &writes("the-lines", &good.replace("41", "63")));
    assert!(wrong.is_error && wrong.content.contains("nothing computed"), "{}", wrong.content);
    let wrote = ask(&unit, "reader_guide", &writes("the-lines", good));
    assert!(!wrote.is_error && wrote.content.contains("A draft for the advisor's Keep"), "{}", wrote.content);
    let back = ask(&unit, "reader_guide", r#"{"action":"read_chapter","id":"the-lines"}"#);
    assert!(back.content.contains("Then search the card"), "{}", back.content);
    for action in ["set_front", "remove_chapter", "set_outline", "read_home"] {
        let said = ask(&unit, "reader_guide", &format!(r#"{{"action":"{action}","id":"the-lines"}}"#));
        assert!(said.is_error && said.content.contains("writes its own chapter"), "{action}: {}", said.content);
    }
    let said = ask(&unit, "playbook_write", r#"{"op":"add","entries":[{"kind":"principle","title":"One"}]}"#);
    assert!(said.is_error && said.content.contains("not one of a worker's tools"), "{}", said.content);
    let studies = Arc::new(Drafts { deck: deck.clone(), ..Drafts::default() });
    let said = ask(&studies, "reader_guide", &writes("the-lines", good));
    assert!(said.is_error && said.content.contains("not one of a worker's tools"), "{}", said.content);
    let root = w.hands.app.folder.clone().expect("a folder");
    assert!(root.read(&format!("ai/guides/{deck}.book.json")).is_err(), "nothing is in the guide before a Keep");
}

/// What a unit's gates would refuse of a matchup it is told as it writes, while it can still mend it, and nothing of the call is
/// drafted. A name that is no card's is a unit's refusal alone: in a chat it is written, and said (B1391, B1393).
#[test]
fn a_unit_is_told_what_is_wrong_with_a_matchup_as_it_writes() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let known = w.hands.app.builder.cards.cards().first().expect("a card").name.clone();
    w.hands.app.update_settings(|s| s.ai.heavy_swarm = true);
    let unit = Arc::new(Drafts { deck: deck.clone(), ..Drafts::default() });
    let entry = |body: &str, card: &str, from: &str| {
        let mut entry = serde_json::json!({
            "kind": "matchup", "title": "Against the made-up foe", "against": "The made-up foe", "sources": [from],
            "body": format!("They open on two answers; hold the net for the second.{body}"),
        });
        if !card.is_empty() {
            entry["cards"] = serde_json::json!([card]);
        }
        serde_json::json!({ "op": "add", "entry": entry }).to_string()
    };
    let list = "https://example.org/a-list";
    let plan = "\nGoing first, out: 1 No Such Lantern\nGoing first, in: 1 No Such Net";
    let nobody = entry("", "No Such Lantern", list);
    for (input, why) in [
        (entry(plan, "", list), "its plan going first cannot be played: "),
        (entry("", "", "general knowledge"), "its only source is \u{201c}general knowledge\u{201d}"),
        (nobody.clone(), "which no card is called"),
    ] {
        let said = asked_by(&mut w, at_work(&unit), "playbook_write", &input);
        assert!(said.is_error && said.content.contains(why), "{}", said.content);
        assert!(said.content.starts_with("Not written, nothing of this call"), "{}", said.content);
    }
    assert!(unit.did.lock().expect("held").is_empty(), "nothing was drafted");
    let wrote = asked_by(&mut w, at_work(&unit), "playbook_write", &entry("", &known, list));
    assert!(!wrote.is_error, "{}", wrote.content);
    assert_eq!(*unit.did.lock().expect("held"), ["drafted Against the made-up foe"]);
    let chat = asked_by(&mut w, Caller::default, "playbook_write", &nobody);
    assert!(!chat.is_error && chat.content.contains("No Such Lantern"), "{}", chat.content);
}

/// Before the app has read its cards no name can be told from a card's: at each door a right plan is asked for again, and nothing of
/// it is called wrong.
#[test]
fn before_the_cards_are_read_a_plan_is_asked_for_again() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let name =
        |id: Option<&CardId>| id.and_then(|id| w.hands.app.builder.cards.by_id(*id)).expect("a card").name.clone();
    let (out, into) = (name(w.hands.app.builder.deck.main.first()), name(w.hands.app.builder.deck.side.first()));
    let body = format!("They open slow.\nGoing first, out: 1 {out}\nGoing first, in: 1 {into}");
    let entry = serde_json::json!({
        "kind": "matchup", "title": "Against the made-up foe", "against": "The made-up foe", "body": body,
        "sources": ["https://example.org/a-list"],
    });
    let side =
        serde_json::json!({ "matchup": "The made-up foe", "sideOut": [out], "sideIn": [into], "plan": "Slow them." });
    let blocks = serde_json::json!([{ "type": "ledger", "side": side }]);
    let chapter = serde_json::json!({ "title": "Matchups", "sections": [{ "title": "The foe", "blocks": blocks }] });
    let asks = [
        (
            "set_siding_plan",
            serde_json::json!({ "deck_id": deck, "against": "The made-up foe", "turn": "first", "out": [out], "in": [into] }),
        ),
        ("reader_guide", serde_json::json!({ "action": "write_chapter", "chapter": chapter })),
        ("playbook_write", serde_json::json!({ "op": "add", "entry": entry })),
    ];
    let cards = std::mem::take(&mut w.hands.app.builder.cards);
    for (tool, input) in &asks {
        let said = asked(&mut w, tool, &input.to_string());
        assert!(said.is_error && said.content.contains("try again in a moment"), "{tool}: {}", said.content);
        for wrong in ["no card is called", "not cards", "cannot be played", "get_deck"] {
            assert!(!said.content.contains(wrong), "{tool}: {}", said.content);
        }
    }
    w.hands.app.builder.cards = cards;
    for (tool, input) in &asks {
        let said = asked(&mut w, tool, &input.to_string());
        assert!(!said.is_error, "{tool}: {}", said.content);
    }
}

/// It studies its own deck whatever deck the person opens meanwhile: a call that names none, or the open one, means its own.
#[test]
fn a_unit_means_its_own_deck_with_another_open() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let studied = w.hands.app.builder.deck_id.take().expect("a deck");
    w.hands.app.builder.name = "Another one".into();
    neue_pages::library::save_builder(&mut w.hands.app).expect("the other is kept");
    let open = w.hands.app.builder.deck_id.clone().expect("another deck");
    assert_ne!(open, studied);
    w.hands.app.update_settings(|s| s.ai.heavy_swarm = true);
    let unit = Arc::new(Drafts { deck: studied.clone(), ..Drafts::default() });
    for input in ["{}", r#"{"deck_id":"open"}"#] {
        let read = asked_by(&mut w, at_work(&unit), "get_deck", input);
        assert!(!read.is_error && read.content.contains(&studied) && !read.content.contains(&open), "{}", read.content);
    }
    let entry = r#"{"op":"add","entry":{"kind":"principle","title":"Hold the lantern","body":"Hold it for their starter, and never for their second monster.","sources":["Ai's own study"]}}"#;
    let wrote = asked_by(&mut w, at_work(&unit), "playbook_write", entry);
    assert!(!wrote.is_error, "{}", wrote.content);
    assert_eq!(*unit.did.lock().expect("held"), ["drafted Hold the lantern"]);
    // A group is one of the open deck's alone; a card is any deck's.
    let agent = || {
        let of = at_work(&unit);
        move || {
            let mut caller = of();
            caller.agent.as_mut().expect("an agent").role.tools.extend(["similar_cards".to_string()]);
            caller
        }
    };
    let grouped = asked_by(&mut w, agent(), "similar_cards", r#"{"group":"Starters"}"#);
    assert!(grouped.is_error && grouped.content.contains("is another than this swarm's"), "{}", grouped.content);
    let card = asked_by(&mut w, agent(), "similar_cards", r#"{"card":"Nobody"}"#);
    assert!(!card.content.contains("is another than this swarm's"), "{}", card.content);
}

/// A line proven on its deck keeps its proof while the app has not read its cards, for no line can be followed without them.
#[test]
fn before_the_cards_are_read_a_check_takes_no_proof_away() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let app = &w.hands.app;
    let (deck, list) = (app.builder.deck_id.clone().expect("a deck"), &app.builder.deck);
    let name = app.builder.cards.by_id(*list.main.first().expect("a card")).expect("it").name.clone();
    let line = serde_json::json!({
        "id": "line-1", "kind": "LINE", "title": "A line", "body": "It opens.", "needs": [name], "endBoard": name,
        "steps": [{ "card": name, "action": "Normal Summon it" }],
    });
    let read = |entry: &serde_json::Value| {
        let text = serde_json::json!({ "deckId": deck, "entries": [entry], "next": 2 }).to_string();
        playbook::read(Some(&text), &deck).expect("it reads")
    };
    let of = |id: CardId| app.builder.cards.by_id(id);
    let mut proven = line.clone();
    proven["check"] = serde_json::json!({
        "tool": "engine", "at": 5, "entry": playbook::line_print(read(&line).entry("line-1").expect("it")),
        "deck": neue_core::ai::evidence::ledger::fingerprint(list, Some(&of)),
    });
    let book = read(&proven);
    assert!(book.entry("line-1").expect("it").check.is_some());
    put(&w, &format!("ai/playbooks/{deck}.json"), &playbook::write(&book).expect("written"));
    w.hands.app.builder.cards = std::sync::Arc::default();
    let said = asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
    let now = w.hands.app.folder.clone().expect("a folder").read(&format!("ai/playbooks/{deck}.json")).expect("it");
    let now = playbook::read(Some(&String::from_utf8(now).expect("text")), &deck).expect("it reads");
    assert!(now.entry("line-1").expect("it").check.is_some(), "{}", said.content);
}

/// `ChecksBeforeCardsTest.aBrainsRecordsStay`.
#[test]
fn before_the_cards_are_read_a_brains_records_stay() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let deck = w.hands.app.builder.deck_id.clone().expect("a deck");
    let card = r#"{"id":"card-1","kind":"CARD","title":"A card","body":"It opens.","cards":["Lantern Fox"]}"#;
    put(&w, &format!("ai/playbooks/{deck}.json"), &format!(r#"{{"deckId":"{deck}","entries":[{card}],"next":2}}"#));
    let path = format!("ai/{}", neue_core::ai::brain::brain_checks::path(&deck));
    let had = r#"[{"item":"p:card-1","kind":"card","print":"x","state":"shown","why":"held","at":5}]"#;
    put(&w, &path, had);
    w.hands.app.builder.cards = Arc::default();
    let said = asked(&mut w, "brain_check", r#"{"ids":["p:card-1"]}"#);
    let now = w.hands.app.folder.clone().expect("a folder").read(&path).expect("it");
    assert_eq!(String::from_utf8(now).expect("text"), had);
    let why = "The app is still reading its cards, so nothing can be checked by them: try again in a moment.";
    assert_eq!((said.content.as_str(), said.is_error), (why, true));
}

/// A ruling the unit looked up on the entry's card is kept with its draft, for the rules that ask for one, and no other look-up is.
#[test]
fn a_units_draft_keeps_the_ruling_it_looked_up() {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    neue_pages::library::save_builder(&mut w.hands.app).expect("the deck is kept");
    let app = &w.hands.app;
    let of = |n: usize| app.builder.cards.by_id(app.builder.deck.main[n]).expect("a card").name.clone();
    let name = of(0);
    let other = (1..app.builder.deck.main.len()).map(of).find(|o| !o.contains(&name)).expect("another");
    let studied = app.builder.deck_id.clone().expect("a deck");
    w.hands.app.update_settings(|s| s.ai.heavy_swarm = true);
    let unit = Arc::new(Drafts { deck: studied, ..Drafts::default() });
    let looked = [("rulings", name.clone()), ("rulings", other), ("card_info", name.clone())];
    let turns: Vec<ChatTurn> = looked
        .iter()
        .enumerate()
        .flat_map(|(n, (tool, card))| {
            let input = parse(&serde_json::json!({ "card": card }).to_string()).expect("JSON");
            let Element::Object(input) = input else { panic!("an object") };
            let id = format!("t{n}");
            let call = ToolUse { id: id.clone(), name: (*tool).into(), input, extra: None, extra_from: String::new() };
            let said = format!(
                "{}\u{201c}{card}\u{201d}, each with its section (TCG or OCG) and source:\nIt is so.",
                neue_core::ai::lint::claim::YUGIPEDIA
            );
            let said = ToolResult::new(&id, tool, &said);
            [
                ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call)], 1),
                ChatTurn::new(Role::User, vec![Part::ToolResult(said)], 2),
            ]
        })
        .collect();
    let work = at_work(&unit);
    let caller = move || {
        let mut caller = work();
        caller.agent.as_mut().expect("an agent").turns = turns;
        caller
    };
    let body = "Hold it for their starter, and never for their second monster.";
    let entry = serde_json::json!({ "kind": "card", "title": "Its timing", "body": body, "cards": [name], "sources": ["Ai's own study"] });
    let wrote =
        asked_by(&mut w, caller, "playbook_write", &serde_json::json!({ "op": "add", "entry": entry }).to_string());
    assert!(!wrote.is_error, "{}", wrote.content);
    let told = unit.did.lock().expect("held").clone();
    let [rests, drafted] = told.as_slice() else { panic!("{told:?}") };
    assert!(rests.starts_with("rests on rulings") && rests.contains(&name), "{rests}");
    assert_eq!(drafted, "drafted Its timing");
}

// ---- what the person taught, in Ai's words (LATER 69) -------------------------------------------------------------------

const ACCOUNT: &str = r#"{"op":"add","entry":{"kind":"principle","title":"Hold one Lantern","body":"One Lantern stays in the hand.","confidence":"stated","source":"the person, 2026-12-31"}}"#;

/// What the entry titled so is known by, and how sure it is.
fn known(w: &Window, title: &str) -> (String, &'static str) {
    let book = book(w);
    let p = book.entries.iter().find(|p| p.title == title).expect("the entry");
    (p.sources[0].ref_.clone(), p.confidence.word())
}

/// How the questions of the deck stand.
fn questions(w: &Window) -> Vec<State> {
    let id = w.hands.app.builder.deck_id.clone().expect("a deck");
    let root = w.hands.app.folder.clone().expect("a folder");
    let bytes = root.read(&format!("ai/{}", tray::path(&id))).unwrap_or_default();
    tray::read(std::str::from_utf8(&bytes).expect("text"))
        .map_or_else(Vec::new, |t| t.all().map(Question::state).collect())
}

fn press(w: &mut Window, what: &str) {
    let name = w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with(what));
    w.click(&name.unwrap_or_else(|| panic!("no {what}: {:?}", w.said())));
}

#[test]
fn an_account_of_the_person_is_theirs_once_they_say_so() {
    let mut w = learning("You should never let go of both of them at once.");
    let said = asked(&mut w, "playbook_write", ACCOUNT);
    assert!(
        said.content.contains("is kept as your account of them") && said.content.contains("They are asked"),
        "{}",
        said.content
    );
    let account = known(&w, "Hold one Lantern");
    assert!(account.0.starts_with("Ai's account of the person") && account.1 == "inferred", "{account:?}");
    assert_eq!(questions(&w), [State::Open]);
    w.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.connections =
            vec![neue_core::kotlinx::constant(r#"{"id":"c1","provider":"ollama","label":"Lamp","model":"paper"}"#)];
    });
    w.settled();
    w.click("ai:tray");
    for words in ["You told Ai this:", "Hold one Lantern", "One Lantern stays in the hand."] {
        assert!(w.mentions(words), "{words}: {:?}", w.said());
    }
    press(&mut w, "tray:yes:");
    assert_eq!(known(&w, "Hold one Lantern"), ("the person, 2026-12-31".into(), "stated"));
    press(&mut w, "tray:back:");
    assert_eq!((known(&w, "Hold one Lantern"), questions(&w)), (account.clone(), vec![State::Open]));
    press(&mut w, "tray:no:");
    assert_eq!((known(&w, "Hold one Lantern"), questions(&w)), (account, vec![State::No]));
    // What was answered of the same words is not asked again.
    let id = book(&w).entries[0].id.clone();
    let same = format!(r#"{{"op":"update","id":"{id}","entry":{{"body":"One Lantern stays in the hand."}}}}"#);
    let said = asked(&mut w, "playbook_write", &same);
    assert!(!said.is_error && !said.content.contains("They are asked"), "{}", said.content);
    assert_eq!(questions(&w), [State::No]);
}

/// Their yes was to the words they were shown: others are Ai's account of them again, until they say yes to those.
#[test]
fn a_yes_counts_for_no_words_but_those_read_out() {
    let mut w = learning("You should never let go of both of them at once.");
    w.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.ai.panel_open = true;
        s.ai.connections =
            vec![neue_core::kotlinx::constant(r#"{"id":"c1","provider":"ollama","label":"Lamp","model":"paper"}"#)];
    });
    asked(&mut w, "playbook_write", ACCOUNT);
    w.settled();
    w.click("ai:tray");
    press(&mut w, "tray:yes:");
    let theirs = ("the person, 2026-12-31".to_string(), "stated");
    assert_eq!(known(&w, "Hold one Lantern"), theirs);
    let id = book(&w).entries[0].id.clone();
    let update = |body: &str| format!(r#"{{"op":"update","id":"{id}","entry":{{"body":"{body}"}}}}"#);
    // The same words again are theirs still, and so are words they wrote themselves.
    asked(&mut w, "playbook_write", &update("One Lantern stays in the hand."));
    assert_eq!(known(&w, "Hold one Lantern"), theirs);
    asked(&mut w, "playbook_write", &update("Never let go of both of them."));
    assert_eq!(known(&w, "Hold one Lantern"), theirs);
    // However its id is typed.
    let odd = update("Both Lanterns go at once.").replace(&id, &format!(" {} ", id.to_uppercase()));
    let said = asked(&mut w, "playbook_write", &odd);
    assert!(said.content.contains("They are asked"), "{}", said.content);
    let account = ("Ai's account of the person, 2026-12-31".to_string(), "inferred");
    assert_eq!((known(&w, "Hold one Lantern"), questions(&w)), (account.clone(), vec![State::Yes, State::Open]));
    // Folded into another entry, its yes makes nothing theirs either.
    let mut other = Playbook::clone(&book(&w));
    other.entries[0] = Play {
        body: "One Lantern stays in the hand.".into(),
        confidence: playbook::Confidence::Stated,
        sources: vec![playbook::Source { ref_: theirs.0.clone(), note: String::new() }],
        ..other.entries[0].clone()
    };
    other.entries.push(Play { body: "Both go at once.".into(), ..Play::new("principle-9", Kind::Principle, "Let go") });
    put(&w, &format!("ai/{}", playbook::path(&other.deck_id)), &playbook::write(&other).expect("written"));
    let said = asked(
        &mut w,
        "playbook_write",
        &format!(r#"{{"op":"merge","keep":"principle-9","fold":["{}"]}}"#, id.to_uppercase()),
    );
    assert!(!said.is_error, "{}", said.content);
    assert_eq!(known(&w, "Let go").0, account.0, "{:?}", book(&w).entries);
}

/// Nobody wants a list of their own words read back.
#[test]
fn three_are_asked_of_one_write_at_most() {
    let mut w = learning("You should never let go of both of them at once.");
    let one =
        |n: &str| ACCOUNT.replace("Hold one Lantern", n).replace(r#"{"op":"add","entry":"#, "").replacen("}}", "}", 1);
    let all = ["The first way", "Another road", "A third plan", "Something else"].map(one).join(",");
    let said = asked(&mut w, "playbook_write", &format!(r#"{{"op":"add","entries":[{all}]}}"#));
    assert!(!said.is_error, "{}", said.content);
    assert_eq!((book(&w).entries.len(), questions(&w).len()), (4, 3), "{}", said.content);
}

/// A yes to words that have changed since could only be a yes to others.
#[test]
fn a_question_goes_with_the_words_it_was_asked_of() {
    let mut w = learning("You should never let go of both of them at once.");
    asked(&mut w, "playbook_write", ACCOUNT);
    let id = book(&w).entries[0].id.clone();
    let other = format!(r#"{{"op":"update","id":"{id}","entry":{{"body":"Two of them stay in the hand."}}}}"#);
    asked(&mut w, "playbook_write", &other);
    assert_eq!(questions(&w), [State::Dropped, State::Open]);
    let said = asked(&mut w, "playbook_write", &format!(r#"{{"op":"remove","id":"{id}"}}"#));
    assert!(!said.is_error, "{}", said.content);
    assert_eq!(questions(&w), [State::Dropped, State::Dropped]);
}

#[test]
fn nobody_is_asked_of_what_they_wrote_nor_while_they_are_away() {
    // Their own words need no yes.
    let mut w = learning("One Lantern stays in the hand.");
    let said = asked(&mut w, "playbook_write", ACCOUNT);
    assert!(
        !said.content.contains("They are asked") && known(&w, "Hold one Lantern").1 == "stated",
        "{}",
        said.content
    );
    assert!(questions(&w).is_empty());
    // A turn that is not theirs: a schedule's.
    let mut w = learning("You should never let go of both of them at once.");
    w.hands.app.with(|host: &mut Host, _| {
        let turns = &mut host.talk.session.as_mut().expect("open").turns;
        turns.push(ChatTurn { by: "app:schedule".into(), ..ChatTurn::user("Go on", None, 2, Vec::new()) });
    });
    let said = asked(&mut w, "playbook_write", ACCOUNT);
    assert!(
        said.content.contains("is kept as your account of them") && !said.content.contains("They are asked"),
        "{}",
        said.content
    );
    assert!(questions(&w).is_empty());
    // After reading outside the app.
    let mut w = learning("You should never let go of both of them at once.");
    w.hands.app.with(|host: &mut Host, _| host.crews = Box::new(Claimed("none".into(), vec!["web_fetch".into()])));
    let said = asked(&mut w, "playbook_write", ACCOUNT);
    assert!(!said.content.contains("They are asked"), "{}", said.content);
    assert!(questions(&w).is_empty());
    // An agent's account of what it was told is not of what the person said to anybody.
    let mut w = claimed("You should never let go of both of them at once.");
    let said = asked_by(&mut w, an_agent("Hold on to them."), "playbook_write", ACCOUNT);
    assert!(!said.is_error && !said.content.contains("They are asked"), "{}", said.content);
    assert_eq!((book(&w).entries.len(), questions(&w)), (1, Vec::new()));
}
