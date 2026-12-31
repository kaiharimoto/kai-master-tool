//! A chapter of the guide written again whole, that Kotlin has no like of: what it would take out is said before it is gone. Every deck
//! and card here is made up.

use neue_core::ai::report::book::book_writer::{Context, Written};
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::ai::report::book::guide_pages;
use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx;

fn context(known: &dyn Fn(&str) -> Option<String>) -> Context<'_> {
    Context {
        known,
        deck: None,
        now: 7,
        deck_print: "p",
        notes_hash: "n",
        extra: None,
        stats: &|_| None,
        app_version: "2.0.0",
        review_deck: None,
        sided: None,
        ruled: None,
    }
}

fn run(book: &GuideBook, input: &str) -> Written {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("no object: {input}") };
    let input: Object = input;
    reader_guide_tool::run(book, &input, &context(&|_| None), &Proofs::default()).expect("an answer")
}

/// A block's id and the block as JSON.
type Read = (String, String);

fn words(n: usize) -> String {
    let words = ["lantern", "bell", "heron", "kiln", "ferry", "anvil", "thimble", "rafter", "compass", "pergola"];
    // A number as letters, so that no figure needs a proof.
    let row: String = n.to_string().bytes().map(|b| char::from(b - b'0' + b'a')).collect();
    let (a, b) = (words[n % 10], words[(n / 10 + 3) % 10]);
    format!("Hold the {a} of row {row} until the {b} has answered, then lead with it.")
}

fn block(id: &str, words: &str) -> Read {
    let id_too = if id.is_empty() { String::new() } else { format!(r#""id":"{id}","#) };
    (id.to_string(), format!(r#"{{"type":"text",{id_too}"text":"{words}"}}"#))
}

fn chapter(id: &str, blocks: &[Read]) -> String {
    let blocks: Vec<&str> = blocks.iter().map(|(_, b)| b.as_str()).collect();
    let id = if id.is_empty() { String::new() } else { format!(r#""id":"{id}","#) };
    format!(
        r#"{{{id}"title":"High water","summary":"How it is held.","sections":[{{"title":"How","blocks":[{}]}}]}}"#,
        blocks.join(",")
    )
}

fn writes(book: &GuideBook, chapter: &str, more: &str) -> Written {
    run(book, &format!(r#"{{"action":"write_chapter","chapter":{chapter}{more}}}"#))
}

fn begun(n: usize) -> GuideBook {
    let blocks: Vec<Read> = (0..n).map(|n| block("", &words(n))).collect();
    let wrote = writes(&GuideBook::new("Made"), &chapter("", &blocks), "");
    assert!(wrote.ok, "{}", wrote.message);
    wrote.book
}

fn only(book: &GuideBook) -> &Chapter {
    &book.chapters[0]
}

/// The chapter as it is read, block by block.
fn as_read(book: &GuideBook) -> Vec<Read> {
    only(book).blocks().map(|b| (b.id(), kotlinx::encode(b, &guide_book::JSON).expect("json"))).collect()
}

fn again(book: &GuideBook, blocks: &[Read], drops: &[&str]) -> Written {
    let base = guide_pages::stamp(only(book)).expect("a stamp");
    let drops: Vec<String> = drops.iter().map(|d| format!("\"{d}\"")).collect();
    writes(book, &chapter(&only(book).id, blocks), &format!(r#","base":"{base}","drops":[{}]"#, drops.join(",")))
}

/// The night of the report: a long read came cut in its middle, its end with the base, and the chapter was written again from what was seen.
#[test]
fn a_rewrite_that_leaves_out_what_it_never_saw_is_refused_and_told_what() {
    let book = begun(12);
    let all = as_read(&book);
    assert_eq!(all.len(), 12);
    let seen: Vec<Read> = all[..3].iter().chain(&all[9..]).cloned().collect();
    let wrote = again(&book, &seen, &[]);
    assert!(!wrote.ok && wrote.book == book, "{}", wrote.message);
    assert!(wrote.message.contains("6 of the 12 blocks out of \"High water\""), "{}", wrote.message);
    for (id, _) in &all[3..9] {
        assert!(wrote.message.contains(&format!("- {id} (text: \u{201c}Hold the")), "{id}: {}", wrote.message);
    }
    // Some of them named is not all of them.
    let ids: Vec<&str> = all[3..9].iter().map(|(id, _)| id.as_str()).collect();
    let some = again(&book, &seen, &ids[..5]);
    assert!(
        !some.ok && some.message.contains("1 of the 12 blocks") && some.message.contains(ids[5]),
        "{}",
        some.message
    );
    // Said to be meant, they go.
    let meant = again(&book, &seen, &ids);
    assert!(meant.ok, "{}", meant.message);
    assert_eq!(only(&meant.book).blocks().count(), 6);
}

/// What stays, by its id with other words or word for word without one, is not asked after, wherever it stands now.
#[test]
fn a_rewrite_of_every_block_is_kept_as_before() {
    let book = begun(4);
    let mut all = as_read(&book);
    all[0] = block(
        &all[0].0,
        "Lead with the lantern when they hold nothing, and keep the rest of the hand for the turn after.",
    );
    all[1] = block("", &words(1));
    all.swap(2, 3);
    all.push(block("", &words(77)));
    let wrote = again(&book, &all, &[]);
    assert!(wrote.ok, "{}", wrote.message);
    assert_eq!(only(&wrote.book).blocks().count(), 5);
}

/// A chapter only planned loses nothing, and a list of many shows the first by their words and every one by its id.
#[test]
fn a_plan_loses_nothing_and_every_block_lost_is_named() {
    let outline = r#"{"action":"set_outline","chapters":[{"title":"High water","summary":"Soon."}]}"#;
    let planned = run(&GuideBook::new("Made"), outline);
    assert!(planned.ok, "{}", planned.message);
    let wrote = writes(&planned.book, &chapter("", &[block("", &words(1))]), "");
    assert!(wrote.ok, "{}", wrote.message);
    let book = begun(30);
    let all = as_read(&book);
    let wrote = again(&book, &all[..1], &[]);
    assert!(all[1..].iter().all(|(id, _)| wrote.message.contains(&format!("\n- {id}"))), "{}", wrote.message);
    assert_eq!(wrote.message.matches("(text: ").count(), 12);
}

/// A write judged by what was worked out, read, and the web's shares.
fn judged(text: &str, (sources, heard): (&[&str], &[&str]), action: &str) -> Written {
    let own = |of: &[&str]| of.iter().map(ToString::to_string).collect::<Vec<_>>();
    let (sources, heard) = (own(sources), own(heard));
    let field = [("Paper Lanterns".to_string(), 22.0), ("Ash".to_string(), 9.0)];
    let proofs = Proofs { sources: &sources, heard: &heard, field: &field, ..Proofs::default() };
    let input = if action == "facts" {
        r#"{"action":"facts"}"#.to_string()
    } else {
        format!(r#"{{"action":"write_chapter","chapter":{}}}"#, chapter("", &[block("", text)]))
    };
    let Ok(Element::Object(input)) = json::parse(&input) else { panic!("no object: {input}") };
    let known = |_: &str| None;
    reader_guide_tool::run(&GuideBook::new("Made"), &input, &context(&known), &proofs).expect("an answer")
}

/// The same line with the same number was kept in one conversation and refused in the next, and nothing said why.
#[test]
fn a_refused_number_is_told_where_it_was_looked_for() {
    let line = "You open the lantern in 63% of hands, so plan for the turn when it is not there.";
    let first = judged(line, (&["63.2% of hands", "0.632"], &[]), "write_chapter");
    assert!(first.ok, "{}", first.message);
    let next = judged(line, (&[], &[]), "write_chapter");
    assert!(!next.ok && next.message.starts_with("Not written: the book's numbers"), "{}", next.message);
    for said in
        ["which has worked nothing out yet", "the chapter as it stands", "- \u{201c}63%\u{201d}: nothing here has it."]
    {
        assert!(next.message.contains(said), "{said}: {}", next.message);
    }
    let read = judged(line, (&["41% of hands"], &["They open it in 63% of hands"]), "write_chapter");
    assert!(read.message.contains("the 1 answers and notes"), "{}", read.message);
    assert!(
        read.message.contains("it was read here or stands in the notes, and nothing worked it out"),
        "{}",
        read.message
    );
    let whose =
        judged("It is 63% of hands (per a made-up writer), so plan for the rest of them.", (&[], &[]), "write_chapter");
    assert!(whose.message.contains("the line says whose it is, and nothing read here has it"), "{}", whose.message);
}

/// The web's shares are the app's own, listed with the facts. One stands behind a line that names its deck, and behind no other.
#[test]
fn a_share_of_the_web_stands_behind_a_line_that_names_its_deck() {
    let facts = judged("", (&[], &[]), "facts").message;
    assert!(facts.contains("in percent, for a line that names the deck: Paper Lanterns 22; Ash 9."), "{facts}");
    let kept = judged(
        "Paper lanterns are 22% of the field, so the second answer stays in for them.",
        (&[], &[]),
        "write_chapter",
    );
    assert!(kept.ok, "{}", kept.message);
    for line in [
        "You open the bell in 22% of hands, and lead with whatever else the hand has then.",
        "Hold it for the crashing wave, which comes in 9% of hands and ends the turn there.",
    ] {
        // Read back with the facts among the answers, as a conversation has them.
        let wrote = judged(line, (&[&facts], &[]), "write_chapter");
        assert!(!wrote.ok, "{line}: {}", wrote.message);
    }
    let near = judged(
        "Paper Lanterns are 25% of the field, so the second answer stays in for them.",
        (&[], &[]),
        "write_chapter",
    );
    assert!(near.message.contains("in your web Paper Lanterns has a share of 22, in percent"), "{}", near.message);
}

mod past_tests {
    use super::{as_read, begun, block, chapter, context, only, words};
    use neue_core::ai::report::book::book_writer::Written;
    use neue_core::ai::report::book::chapter_past::{self, ChapterPast, MOST};
    use neue_core::ai::report::book::guide_book::GuideBook;
    use neue_core::ai::report::book::guide_pages;
    use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
    use neue_core::json::{self, Element};

    const HOUR: i64 = 3_600_000;

    fn asks(book: &GuideBook, past: Option<&ChapterPast>, input: &str) -> Written {
        let Ok(Element::Object(input)) = json::parse(input) else { panic!("no object: {input}") };
        let proofs = Proofs { past, ..Proofs::default() };
        reader_guide_tool::run(book, &input, &context(&|_| None), &proofs).expect("an answer")
    }

    /// `book` with its one chapter's first words as `first`.
    fn mended(book: &GuideBook, first: &str) -> GuideBook {
        let mut blocks = as_read(book);
        blocks[0] = block(&blocks[0].0, first);
        let Ok(Element::Object(_)) = json::parse(&chapter("x", &blocks)) else { panic!("no chapter") };
        let id = &only(book).id;
        let with = &blocks[0].1;
        let input = format!(r#"{{"action":"replace_block","id":"{id}","block":"{}","with":{with}}}"#, blocks[0].0);
        let wrote = asks(book, None, &input);
        assert!(wrote.ok, "{}", wrote.message);
        wrote.book
    }

    #[test]
    fn a_chapter_written_over_is_put_back_and_what_it_replaces_is_kept() {
        let first = begun(3);
        let bad = mended(&first, "Hold everything until the last turn, whatever they do and whatever you hold.");
        let past = chapter_past::remember(&ChapterPast::default(), (&first, &bad), "write_chapter", 5 * HOUR);
        let text = chapter_past::write(&past).expect("written");
        assert_eq!(chapter_past::read(Some(&text)).as_ref(), Some(&past));
        let id = only(&first).id.clone();
        let list = asks(&bad, Some(&past), &format!(r#"{{"action":"restore_chapter","id":"{id}"}}"#));
        assert!(
            list.ok && list.book == bad && list.message.starts_with("- 1: \"High water\", 3 blocks"),
            "{}",
            list.message
        );
        // Over a chapter that is there only by who has read what is there now.
        let one = |book: &GuideBook, base: &str| {
            asks(book, Some(&past), &format!(r#"{{"action":"restore_chapter","id":"High water","version":1{base}}}"#))
        };
        let blind = one(&bad, "");
        assert!(!blind.ok && blind.message.contains("give its base"), "{}", blind.message);
        let base = format!(r#","base":"{}""#, guide_pages::stamp(only(&bad)).expect("a stamp"));
        let back = one(&bad, &base);
        assert!(back.ok, "{}", back.message);
        assert_eq!(only(&back.book), only(&first));
        let after = chapter_past::remember(&past, (&bad, &back.book), "restore_chapter", 5 * HOUR);
        let kept = chapter_past::versions(&after, &id);
        assert_eq!((kept.len(), &kept[0].text), (2, only(&bad)), "the bad one can be had again too");
        // One taken out has nothing in its place to read.
        let out = GuideBook { chapters: Vec::new(), ..first.clone() };
        let back = one(&out, "");
        assert!(back.ok && only(&back.book) == only(&first), "{}", back.message);
        for (past, version) in [(Some(&past), 2), (Some(&past), 0), (None, 1)] {
            let input = format!(r#"{{"action":"restore_chapter","id":"{id}","version":{version}}}"#);
            assert!(!asks(&bad, past, &input).ok);
        }
        assert!(
            !asks(&bad, Some(&ChapterPast::default()), &format!(r#"{{"action":"restore_chapter","id":"{id}"}}"#)).ok
        );
    }

    #[test]
    fn small_mends_of_an_hour_are_one_version_and_a_few_are_kept() {
        let mut book = begun(2);
        let id = only(&book).id.clone();
        let mut past = ChapterPast::default();
        let mut change = |past: &ChapterPast, by: &str, n: usize, now: i64| {
            let next = mended(&book, &words(n));
            let kept = chapter_past::remember(past, (&book, &next), by, now);
            book = next;
            kept
        };
        for n in 0..6 {
            past = change(&past, "replace_block", 20 + n, HOUR + i64::try_from(n).expect("small") * 60_000);
        }
        assert_eq!(chapter_past::versions(&past, &id).len(), 1, "six words mended in six minutes");
        past = change(&past, "write_chapter", 30, HOUR + 400_000);
        assert_eq!(chapter_past::versions(&past, &id).len(), 2, "a rewrite is one of its own");
        // The clock set back: still the newest.
        past = change(&past, "write_chapter", 31, 5);
        let newest = chapter_past::versions(&past, &id)[0];
        assert!(newest.text.blocks().next().is_some_and(|b| format!("{b:?}").contains(&words(30))));
        for n in 0..MOST {
            past = change(&past, "write_chapter", 40 + n, 9 * HOUR + i64::try_from(n).expect("small"));
        }
        assert_eq!(chapter_past::versions(&past, &id).len(), MOST);
        let same = chapter_past::remember(&past, (&book, &book), "write_chapter", 99 * HOUR);
        assert_eq!(same, past, "what is as it was is no version");
    }

    #[test]
    fn a_list_that_a_later_app_wrote_is_not_read_as_empty() {
        assert_eq!(chapter_past::read(None), Some(ChapterPast::default()));
        for text in ["{", r#"{"version":2,"kept":{}}"#] {
            assert_eq!(chapter_past::read(Some(text)), None, "{text}");
        }
        assert_eq!(chapter_past::path("a/b"), "chapters/a_b.json");
    }
}
