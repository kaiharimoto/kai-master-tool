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
    assert!(
        facts
            .contains("in percent, for a line that names the deck and says it is its share: Paper Lanterns 22; Ash 9."),
        "{facts}"
    );
    let kept = judged(
        "Paper lanterns are 22% of the field, so the second answer stays in for them.",
        (&[], &[]),
        "write_chapter",
    );
    assert!(kept.ok, "{}", kept.message);
    for line in [
        "You open the bell in 22% of hands, and lead with whatever else the hand has then.",
        "Hold it for the crashing wave, which comes in 9% of hands and ends the turn there.",
        "You win 22% of the games against Paper Lanterns, so the second answer stays in.",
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
    use neue_core::ai::report::book::chapter_past::{self, ChapterPast};
    use neue_core::ai::report::book::guide_book::{self, GuideBook};
    use neue_core::ai::report::book::guide_pages;
    use neue_core::ai::report::book::reader_guide_tool::{self, Proofs};
    use neue_core::json::{self, Element};
    use neue_core::kotlinx;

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

    /// What a person reads before they put one back: what comes with it, and what goes.
    #[test]
    fn a_version_says_what_it_has_that_the_chapter_has_not() {
        let first = begun(3);
        let other = mended(&first, "Another first line, said at some length, so that it is one.");
        let (back, gone) = chapter_past::differs(only(&first), Some(only(&other)));
        assert_eq!(
            (back, gone),
            (vec![words(0)], vec!["Another first line, said at some length, so that it is one.".into()])
        );
        assert_eq!(chapter_past::differs(only(&first), Some(only(&first))), (Vec::new(), Vec::new()));
        let (back, gone) = chapter_past::differs(only(&first), None);
        // Put back where it is, and behind the others where it is not.
        let past = chapter_past::remember(&ChapterPast::default(), (&first, &other), "write_chapter", 5 * HOUR);
        let was = past.kept.values().next().expect("one");
        let gone_from = GuideBook { chapters: Vec::new(), ..other.clone() };
        for book in [&other, &gone_from] {
            assert_eq!(only(&chapter_past::put_back(book, was, 9)), only(&first));
        }
        // Its words, and not what the app stamps on it.
        assert_eq!(back.len(), only(&first).blocks().count() + 3, "{back:?}");
        assert!(back.contains(&"High water".to_string()) && back.contains(&words(2)) && gone.is_empty(), "{back:?}");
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
        for n in 0..5 {
            past = change(&past, "write_chapter", 40 + n, 9 * HOUR + i64::try_from(n).expect("small"));
        }
        assert_eq!(chapter_past::versions(&past, &id).len(), 5);
        let same = chapter_past::remember(&past, (&book, &book), "write_chapter", 99 * HOUR);
        assert_eq!(same, past, "what is as it was is no version");
    }

    /// What the person wrote between two small mends is a version of its own: the next mend would take it with nothing kept of it.
    #[test]
    fn what_somebody_else_wrote_in_between_is_kept_though_the_mends_are_small() {
        let book = begun(2);
        let id = only(&book).id.clone();
        let one = mended(&book, &words(20));
        let past = chapter_past::remember(&ChapterPast::default(), (&book, &one), "replace_block", HOUR);
        let theirs = mended(&one, "What the person wrote by hand, and would not have back.");
        let two = mended(&theirs, &words(21));
        let kept = chapter_past::remember(&past, (&theirs, &two), "replace_block", HOUR + 60_000);
        let versions = chapter_past::versions(&kept, &id);
        assert_eq!((versions.len(), &versions[0].text), (2, only(&theirs)));
        let three = mended(&two, &words(22));
        let kept = chapter_past::remember(&kept, (&two, &three), "replace_block", HOUR + 120_000);
        assert_eq!(chapter_past::versions(&kept, &id).len(), 2, "Ai's own is one with the last");
    }

    /// Reviewer A's: what a review took back came back by a later run, which had read nothing and waited for nobody.
    #[test]
    fn what_a_review_took_back_is_no_version_any_more() {
        let dated = |book: GuideBook, at: i64| GuideBook { updated_at: at, ..book };
        let older = dated(begun(2), HOUR);
        let id = only(&older).id.clone();
        let was = dated(mended(&older, &words(20)), 2 * HOUR);
        let bad = dated(mended(&was, "Words from a page nobody vouches for."), 5 * HOUR);
        let last = dated(mended(&bad, &words(21)), 6 * HOUR);
        let past = chapter_past::remember(&ChapterPast::default(), (&older, &was), "write_chapter", 2 * HOUR);
        let past = chapter_past::remember(&past, (&was, &bad), "write_chapter", 5 * HOUR);
        let past = chapter_past::remember(&past, (&bad, &last), "write_chapter", 6 * HOUR);
        let texts = |past: &ChapterPast| -> Vec<_> {
            chapter_past::versions(past, &id).into_iter().map(|w| w.text.clone()).collect()
        };
        let all = [only(&bad), only(&was), only(&older)].map(Clone::clone);
        assert_eq!(texts(&past), all);
        // A lesson's review, all of it undone: what stood before it, and before that, stays.
        let back = chapter_past::taken_back(&past, Some(&was), (&last, &was));
        assert_eq!(texts(&back), all[1..]);
        // Nothing of the chapter put back: nothing goes.
        assert_eq!(chapter_past::taken_back(&past, Some(&was), (&last, &last)), past);
        // A chapter the run began leaves nothing.
        let gone = GuideBook { chapters: Vec::new(), ..last.clone() };
        assert!(texts(&chapter_past::taken_back(&past, None, (&last, &gone))).is_empty());
        // One write of a swarm's, by what it wrote.
        let wrote = kotlinx::encode(only(&bad), &guide_book::JSON).expect("its text");
        assert_eq!(texts(&chapter_past::undone(&past, &[(&id, &wrote)])), all[1..]);
        assert_eq!(chapter_past::undone(&past, &[("another", &wrote)]), past);
        // The clock behind the book: a version is later than the book it was in all the same.
        let early = chapter_past::remember(&ChapterPast::default(), (&was, &bad), "write_chapter", 5);
        let early = chapter_past::remember(&early, (&dated(bad.clone(), 6), &last), "write_chapter", 7);
        assert_eq!(texts(&chapter_past::taken_back(&early, Some(&was), (&last, &was))), all[1..2]);
    }

    #[test]
    fn a_list_that_a_later_app_wrote_is_not_read_as_empty() {
        assert_eq!(chapter_past::read(None), Some(ChapterPast::default()));
        for text in ["{", r#"{"version":2,"kept":{}}"#] {
            assert_eq!(chapter_past::read(Some(text)), None, "{text}");
        }
        assert_eq!(chapter_past::path("a/b"), "brain/a_b/chapters.json");
    }
}
