//! Small things of a course that no lane's case asks: each was a mistake that could be made in the reading of a guide, its replays or its
//! addresses with every other test still passing.

use neue_core::ai::course::browse_guard::{login_page, open_refusal};
use neue_core::ai::course::chapters::{self, from_links, part};
use neue_core::ai::course::course::{Chapter, Course};
use neue_core::ai::course::course_export;
use neue_core::ai::course::course_reading::{Doc, cited, coverage, mentions, numbered, search, sections};
use neue_core::ai::course::db_replay;
use neue_core::ai::course::replay_library;
use neue_core::ai::course::replay_stats;
use neue_core::ai::course::study_queue::{self, Step};
use neue_core::ai::course::transcript::{Line, Transcript};
use neue_core::ai::exam::author_exam;
use neue_core::kotlinx;

fn course(start: &str) -> Course {
    kotlinx::constant(&format!(r#"{{"id":"c","start":"{start}"}}"#))
}

fn doc(reference: &str, text: &str) -> Doc {
    Doc { reference: reference.into(), title: "Lanterns".into(), text: text.into() }
}

#[test]
fn an_address_that_does_something_is_not_opened_however_it_is_written() {
    let own = course("https://guides.example/lanterns");
    let refused = |url: &str| open_refusal(url, &own).is_some();
    for url in [
        "https://guides.example/lanterns/../x",
        "https://guides.example/x?a=b&do=buy",
        "https://guides.example/x?next=1,buy",
        "https://guides.example/x?go=cart:add",
        "https://guides.example/x?go=1&2=cart",
        "https://guides.example/addToCart",
        "https://guides.example/add-2Cart",
        "https://guides.example/%62%75%79",
        "https://guides.example/%2562uy",
        "https://guides.example/a%zzb/buy",
        "https://guides.example/#/buy",
        "https://guides.example/#!/buy",
        "https://guides.example/ buy /",
        "https://buy.guides.example/x",
        "https:///x",
        "https:// /x",
    ] {
        assert!(refused(url), "{url}");
    }
    for url in [
        "https://guides.example/",
        "https://guides.example/lanterns/tip-3",
        "https://guides.example/lanterns/the-order-of-the-lantern",
        "https://guides.example/buyers-3rd-lantern",
        "https://guides.example/x?ref=buy",
        "https://guides.example/100%/x",
        "https://guides.example/#buy",
        "https://deep.guides.example/x",
    ] {
        assert_eq!(open_refusal(url, &own), None, "{url}");
    }
    // What is said of a long one is cut at sixty.
    let long = format!("https://guides.example/buy-{}", "1".repeat(80));
    let said = open_refusal(&long, &own).expect("refused");
    assert!(said.starts_with(&format!("\u{201c}buy-{}\u{201d}", "1".repeat(56))), "{said}");
}

#[test]
fn a_login_is_known_by_its_address() {
    for url in [
        "https://a.example/#/login",
        "https://a.example\\login",
        "https://login.a.example/",
        "https://a.example/login?x",
    ] {
        assert!(login_page(url, false), "{url}");
    }
    for url in ["https://a.example/logins", "https://a.example/#login", "https://a.example/x?login"] {
        assert!(!login_page(url, false), "{url}");
    }
}

#[test]
fn the_links_of_a_guide_are_its_chapters_and_no_other_s() {
    let start = "https://guides.example/lanterns";
    let links = |all: &[(&str, &str)]| {
        let all: Vec<_> = all.iter().map(|(text, href)| ((*text).to_string(), (*href).to_string())).collect();
        from_links(&all, start).into_iter().map(|c| (c.title, c.url)).collect::<Vec<_>>()
    };
    let at = |n: &str| format!("{start}/{n}");
    let three = [("One", "/lanterns/1"), ("Two", "/lanterns/2"), ("Three", "/lanterns/3")];
    let plain = [("One", "1"), ("Two", "2"), ("Three", "3")].map(|(title, n)| (title.to_string(), at(n)));
    assert_eq!(links(&three), plain);
    // Another site's, the guide itself, one beside it and one with no words are none.
    let more = [
        ("Away", "https://other.example/lanterns/4"),
        ("The guide", "/lanterns/"),
        ("Beside", "/lanterns-2/5"),
        ("\u{a0}", "/lanterns/6"),
    ];
    assert_eq!(links(&[&three[..], &more[..]].concat()), plain);
    // Each way of being sent on is no chapter's name: the link beside it with one has it.
    for word in [
        "Continue",
        "Resume",
        "Start",
        "Begin",
        "Next",
        "Previous",
        "Prev",
        "Back",
        "Go  to",
        "Read  more",
        "Read",
        "View",
        "Open",
        "Watch",
        "Up  next",
        "\u{2039} Next",
        "\u{ab} Next",
        "< Next",
        "\u{2190}",
    ] {
        let twice = [(word, "/lanterns/1"), three[0], three[1], three[2]];
        assert_eq!(links(&twice), plain, "{word}");
    }
    let named = [("Not to view", "/lanterns/1"), three[0], three[1], three[2]];
    assert_eq!(links(&named)[0].0, "Not to view", "a word that stands in it is its name");
}

#[test]
fn a_part_of_a_text_is_as_long_as_was_asked_within_its_bounds() {
    let text = "a".repeat(100_000);
    let said = |count| part(&text, 0, count).lines().next().unwrap_or_default().to_string();
    assert_eq!(said(1), "Characters 0\u{2013}500 of 100000.");
    assert_eq!(said(90_000), "Characters 0\u{2013}40000 of 100000.");
}

#[test]
fn a_text_is_cut_into_sections_where_it_says_so() {
    let of = |text: &str| sections(text).into_iter().map(|s| (s.title, s.text)).collect::<Vec<_>>();
    let pair = |title: &str, text: &str| (title.to_string(), text.to_string());
    // A number sign inside a line is no heading, and those at its end are not its title's.
    let text = "Before\n## One ##\nwords # not one\n##\tTwo\n\n";
    assert_eq!(of(text), [pair("Opening", "Before"), pair("One", "words # not one"), pair("Two", "")]);
    assert_eq!(of("\u{a0}\n# One\nx\n# Two\ny"), [pair("Opening", ""), pair("One", "x"), pair("Two", "y")]);
    // A long one is cut at its last blank line past the half, whatever white space the line holds.
    let words = |n: usize| "word ".repeat(n);
    let limit = neue_core::ai::course::course_reading::LONGEST;
    let long = format!("# One\n{}\n \t\r\n{}\n# Two\ny", words(limit - 10), words(100));
    let cut = of(&long);
    assert_eq!(cut.iter().map(|(title, _)| title.as_str()).collect::<Vec<_>>(), ["One", "One, part 2", "Two"]);
    assert_eq!(cut.iter().map(|(_, text)| chapters::words(text)).collect::<Vec<_>>(), [limit - 10, 100, 1]);
    // A blank line before the half is passed over, and with none the last line's end does.
    let long = format!("# One\n{}\n\n{}\n{}\n# Two\ny", words(10), words(limit - 30), words(100));
    let cut = of(&long);
    assert_eq!(cut.iter().map(|(_, text)| chapters::words(text)).collect::<Vec<_>>(), [limit - 20, 100, 1]);
    // One of just so many words is whole.
    assert_eq!(of(&format!("# One\n{}\n# Two\ny", words(limit))).len(), 2);
}

#[test]
fn what_the_notes_cite_is_the_chapter_s_own() {
    let set = |notes: &str, unit| cited(notes, unit).into_iter().collect::<Vec<_>>();
    let notes = "Open so \u{a7}1 (Chapter 7 \u{a7} 2) [ch. 8 \u{a7}3] (replay 7 \u{a7}4) (\u{a7}5) and \u{a7}6.";
    assert_eq!(set(notes, Some("ch. 7")), [1, 2, 5, 6]);
    assert_eq!(set(notes, Some("replay 7")), [1, 4, 5, 6]);
    assert_eq!(set(notes, None), [1, 2, 3, 4, 5, 6]);
    let forty = |n: usize| "word ".repeat(n);
    let text = format!("# One\n{}\n# Two\n{}\n# Three\n{}", forty(38), forty(39), forty(40));
    assert_eq!(coverage(&text, "\u{a7}3", None), (1, 1), "{}", numbered(&text));
}

#[test]
fn a_card_is_found_by_its_whole_name() {
    let names = ["Ash", "Lamp", "Lamp Oil", "Ember"].map(String::from);
    assert_eq!(mentions("ash, a lamp, some lamp oil: ember", &names), ["Lamp", "Lamp Oil", "Ember"]);
    assert_eq!(mentions("lamplight and members", &names), [""; 0]);
}

#[test]
fn a_search_wants_what_was_asked_and_no_less() {
    let docs = [
        doc("ch. 1", "Open the lamp\nthen draw one\nthen go to end"),
        doc("ch. 1 notes", "Open the lamp"),
        doc("ch. 2", "A lamp opens"),
    ];
    let hits =
        |query: &str| search(&docs, query, 60).into_iter().map(|h| (h.reference, h.line, h.score)).collect::<Vec<_>>();
    let hit = |reference: &str, line, score| (reference.to_string(), line, score);
    assert_eq!(hits("\"the lamp\""), [hit("ch. 1 notes", 1, 5), hit("ch. 1", 1, 4)]);
    assert_eq!(hits("\"the lamp\" \"open the\""), [hit("ch. 1 notes", 1, 9), hit("ch. 1", 1, 8)], "every one of them");
    assert_eq!(hits("\"the lamp\"open"), [hit("ch. 1 notes", 1, 7), hit("ch. 1", 1, 6)]);
    assert_eq!(hits("go"), [hit("ch. 1", 3, 2)], "a word of two letters is one");
    assert!(hits("a the \"\" \"!\"").is_empty(), "nothing was asked");
    let long = [doc("ch. 1", &"lamp\n".repeat(70))];
    assert_eq!((search(&long, "lamp", 90).len(), search(&long, "lamp", 0).len()), (60, 1));
}

/// A replay as `DuelingBook` gives one, of these plays: what was played, by whom, and what the log says.
fn replay(plays: &[(&str, &str, &str)]) -> String {
    let plays: Vec<String> = plays
        .iter()
        .map(|(play, who, log)| format!(r#"{{"play":"{play}","username":"{who}","log":{{"public_log":"{log}"}}}}"#))
        .collect();
    format!(r#"{{"player1":{{"username":"Ann"}},"player2":{{"username":"Bo"}},"plays":[{}]}}"#, plays.join(","))
}

fn turns(plays: &[(&str, &str, &str)]) -> Vec<(i32, String, usize)> {
    let replay = db_replay::parse(&replay(plays)).expect("a replay");
    let turns = replay.games.iter().flat_map(|g| &g.turns);
    turns.map(|t| (t.n, t.player.clone(), t.actions.len())).collect()
}

#[test]
fn a_replay_is_cut_where_its_turns_begin() {
    let turn = |n, who: &str, many| (n, who.to_string(), many);
    // Before anybody's turn, a turn by its first phase, one by a Draw Phase after another's, and two by one player in a row.
    assert_eq!(
        turns(&[("Shuffle", "Ann", "Shuffled"), ("Enter M1", "Ann", "")]),
        [turn(0, "Ann", 1), turn(1, "Ann", 1)].map(|(n, who, many)| if n == 0 {
            (n, String::new(), many)
        } else {
            (n, who, many)
        })
    );
    let phase = [("Enter M1", "Ann", ""), ("Enter DP", "Bo", ""), ("Draw", "Bo", "Drew"), ("Enter DP", "Bo", "")];
    assert_eq!(turns(&phase), [turn(1, "Ann", 1), turn(2, "Bo", 2), turn(3, "Bo", 1)]);
    for words in ["Entered the Draw  Phase", "enter  the DP", "Entered  Draw Phase"] {
        let said = [("Enter M1", "Ann", ""), ("Say", "Bo", words)];
        assert_eq!(turns(&said), [turn(1, "Ann", 1), turn(2, "Bo", 1)], "{words}");
    }
    for words in ["Ended their turn", "Ended his turn", "Ended her turn", "Ended the turn"] {
        let said = [("Enter M1", "Ann", ""), ("Say", "Ann", words), ("Draw", "Bo", "Drew")];
        assert_eq!(turns(&said), [turn(1, "Ann", 2), turn(2, "Bo", 1)], "{words}");
    }
    // A Draw Phase in one's own turn, said twice, is one turn.
    let twice = [("Enter M1", "Ann", ""), ("Enter DP", "Bo", ""), ("Enter M1", "Bo", ""), ("Draw", "Bo", "Drew")];
    assert_eq!(turns(&twice), [turn(1, "Ann", 1), turn(2, "Bo", 3)]);
}

#[test]
fn a_replay_s_loser_is_who_gave_up() {
    let lost = |words: &str| {
        let plays = [("Enter M1", "Ann", ""), ("Say", "Bo", words)];
        db_replay::parse(&replay(&plays)).expect("a replay").games[0].loser.clone()
    };
    for words in ["Admitted defeat", "Surrendered", "CONCEDED"] {
        assert_eq!(lost(words).as_deref(), Some("Bo"), "{words}");
    }
    assert_eq!(lost("Preconceded"), None);
    let refused = r#"{"action":"Error","message":"No such replay","plays":[{"play":"Enter M1","username":"Ann"}]}"#;
    assert_eq!(
        (db_replay::parse(refused).is_none(), db_replay::error(refused).as_deref()),
        (true, Some("No such replay"))
    );
}

#[test]
fn a_new_chapter_and_new_notes_begin_with_nothing_of_the_old() {
    let new = Chapter::new(1, "One", "https://guides.example/1");
    assert_eq!((new.error.as_str(), new.video_note.as_str(), new.words, new.attempts, new.depth), ("", "", 0, 0, 0));
    assert_eq!((new.noted_through, new.sections, new.notes_mark, new.pictures), (0, 0, -1, 0));
    assert!(!(new.scanned || new.video_checked || new.has_video || new.watched || new.saved));
    let done = Course {
        consolidated: true,
        distilled: true,
        consolidate_done: vec!["lines".into()],
        distil_done: vec!["plan".into()],
        part_begun: "plan".into(),
        ..course("https://guides.example/x")
    };
    let again = done.renoted();
    assert!(!again.consolidated && !again.distilled && again.consolidate_done.is_empty());
    assert!(again.distil_done.is_empty() && again.part_begun.is_empty());
}

/// Captions that roll on hold the one before them: the more alone is kept, and none of a word that only begins as the last one ended.
#[test]
fn captions_that_roll_are_kept_once_and_by_whole_words() {
    let of = |pieces: &[&str], target| {
        let pieces: Vec<Line> =
            (0..).zip(pieces).map(|(at, text)| Line { at_ms: at * 1_000, text: (*text).into() }).collect();
        Transcript::of(&pieces, target).lines.into_iter().map(|l| (l.at_ms, l.text)).collect::<Vec<_>>()
    };
    let line = |at, text: &str| (at, text.to_string());
    assert_eq!(
        of(&["Open", "Open the lamp", "Open the lamp.", "Then draw"], 240),
        [line(0, "Open the lamp . Then draw")]
    );
    assert_eq!(of(&["So", "Some lamps", "a", "and then"], 240), [line(0, "So Some lamps a and then")]);
    assert_eq!(of(&["ラン", "ランプを"], 240), [line(0, "ラン プを")]);
    assert_eq!(of(&["One", "One", " ", "Two"], 240), [line(0, "One Two")]);
    // A line is over at its length, or past the half of it with a sentence.
    assert_eq!(of(&["12345678", "next"], 8), [line(0, "12345678"), line(1_000, "next")]);
    assert_eq!(of(&["123.", "next"], 8), [line(0, "123."), line(1_000, "next")]);
    assert_eq!(of(&["12.", "next"], 8), [line(0, "12. next")]);
}

#[test]
fn nothing_said_in_talk_is_a_play() {
    // Talk that names a phase, an end or a defeat moves nothing on.
    let plays = [
        r#"{"play":"Enter M1","username":"Ann"}"#,
        r#"{"play":"Duel message","message":"Entered Draw Phase","username":"Bo"}"#,
        r#"{"play":"Duel message","message":"I conceded, ended my turn","username":"Bo"}"#,
    ];
    let raw =
        format!(r#"{{"player1":{{"username":"Ann"}},"player2":{{"username":"Bo"}},"plays":[{}]}}"#, plays.join(","));
    let read = db_replay::parse(&raw).expect("a replay");
    assert!(read.talk() == 2, "{read:?}");
    assert_eq!((read.games[0].turns.len(), read.games[0].loser.clone()), (1, None));
    // And its cards are nobody's plays.
    let entry = replay_stats::Entry { n: 1, chapter: 1, replay: read };
    let summary = replay_stats::of(&[entry], Some("Ann"), 9);
    assert!(summary.used.is_empty() && summary.faced.is_empty() && summary.openers.is_empty());
}

#[test]
fn whose_exam_it_is_is_who_plays_the_most() {
    let entry = |players: &[&str]| {
        let replay = db_replay::DbReplay {
            players: players.iter().map(|p| (*p).to_string()).collect(),
            format: String::new(),
            games: Vec::new(),
        };
        replay_stats::Entry { n: 1, chapter: 1, replay }
    };
    let all = [entry(&["Bo", "Ann"]), entry(&["Cy", "Ann"])];
    assert_eq!(author_exam::lead(&all).as_deref(), Some("Ann"));
    assert_eq!(author_exam::lead(&all[..1]), None, "none is ahead");
}

#[test]
fn two_sittings_say_where_they_were_not_sat_alike() {
    let run = |model: &str, effort: &str, control: bool| {
        let answers = r#"[{"id":"1","replay":1,"game":1,"turn":1,"target":["Lamp"]}]"#;
        let text = format!(
            r#"[{{"at":1,"deckId":"d","model":"{model}","effort":"{effort}","control":{control},"answers":{answers}}}]"#
        );
        author_exam::read(Some(&text)).remove(0)
    };
    let now = run("model-a", "high", false);
    let differs = |before| author_exam::compare(&now, Some(&before), None).contains("some of the change is that");
    assert!(!differs(run("model-a", "high", false)));
    assert!(differs(run("model-b", "high", false)) && differs(run("model-a", "low", false)));
    let beside = |control| author_exam::compare(&now, None, Some(&control)).contains("different models or efforts");
    assert!(!beside(run("model-a", "high", true)));
    assert!(beside(run("model-b", "high", true)) && beside(run("model-a", "low", true)));
    assert_eq!(author_exam::order(&["A".into(), "B".into()], &["B".into(), "A".into()]), Some(0.0));
}

#[test]
fn the_study_looks_at_every_page_it_could_open() {
    let at = |state: &str, more: &str| {
        let chapter =
            format!(r#"{{"n":1,"title":"One","url":"https://guides.example/x/1","state":"{state}","depth":9{more}}}"#);
        let text = format!(r#"{{"id":"c","start":"https://guides.example/x","listed":true,"chapters":[{chapter}]}}"#);
        study_queue::next(&kotlinx::constant::<Course>(&text), false)
    };
    assert_eq!(at("WAITING", ""), Step::Save(1));
    assert_eq!(at("WAITING", r#","saved":true"#), Step::Scan(1));
    assert_eq!(at("WAITING", r#","saved":true,"scanned":true"#), Step::Watch(1));
    assert!(matches!(at("FAILED", r#","saved":true,"scanned":true,"attempts":9"#), Step::Waiting(_)));
}

#[test]
fn a_page_is_written_out_with_its_lists_closed() {
    let pictures = [(1, "one.png".to_string()), (2, "two.png".to_string())];
    let html = |text: &str| course_export::body(text, &pictures);
    assert_eq!(html("- a\n# b"), "<ul><li>a</li></ul><h3>b</h3>");
    assert_eq!(html("word\n# b"), "<p>word</p><h3>b</h3>");
    assert!(html("- a\n[Picture 2]").starts_with("<ul><li>a</li></ul>") && html("[Picture 2]").contains("two.png"));
    assert_eq!(html("- a\nword"), "<ul><li>a</li></ul><p>word</p>");
    assert!(html("word [Picture 1] more").starts_with("<p>word [Picture 1] more"));
}

#[test]
fn the_library_is_searched_by_what_each_replay_is() {
    let entry = |id: &str, chapter| replay_library::Entry {
        id: id.into(),
        url: String::new(),
        players: "Ann vs Bo".into(),
        games: 1,
        course: "c".into(),
        course_label: "Lanterns".into(),
        n: 1,
        chapter,
        state: "NOTED".into(),
        held_out: false,
        added_at: 0,
        note: "long".into(),
    };
    let all = [entry("12-345", 4), entry("67-890", 0)];
    let found = |query: &str| {
        let hits = replay_library::search(&all, query, &|_| vec!["Lamp Oil".into()]);
        hits.into_iter().map(|e| e.id).collect::<Vec<_>>()
    };
    assert_eq!(found(""), ["12-345", "67-890"]);
    assert_eq!(found("ch 4"), ["12-345"]);
    assert_eq!(
        (found("345"), found("67"), found("lamp"), found("ann lant")),
        (vec!["12-345".to_string()], vec!["67-890".to_string()], found(""), found(""))
    );
    assert!(found("ch 0").is_empty() && found("90").is_empty() && found("4th").is_empty());
}
