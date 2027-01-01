//! What may stand behind a number, asked where a small mistake would let one stand that nobody worked out. What Kotlin answers is held by
//! the lane `ai-evidence`; these are cases it does not ask.

use neue_core::ai::chat::{ChatTurn, Part, Role, ToolResult, ToolUse};
use neue_core::ai::evidence::evidence::{self, CODE_RUN, PERSON, Source, Verdict};
use neue_core::ai::evidence::ledger::{Proof, Proven, Status};
use neue_core::json::{self, Element};

fn judge(entry: &str, sources: &[Source], carried: &[Proven]) -> Option<Proven> {
    match evidence::judge(entry, sources, "print", 9, carried, &|_| true) {
        Verdict::Proved(kept) => Some(kept),
        Verdict::Refused(_) => None,
        Verdict::Words => panic!("{entry} claims no number"),
    }
}

fn proof(tool: &str, code: &str) -> Proof {
    Proof {
        tool: tool.into(),
        input: String::new(),
        excerpt: String::new(),
        at: 1,
        deck: String::new(),
        library: String::new(),
        code: code.into(),
    }
}

fn record(entry: &str, status: Status, proofs: Vec<Proof>) -> Proven {
    Proven { entry: entry.into(), proofs, status, checked_at: 1, note: String::new() }
}

/// What makes an answer the app's own is the tool that gave it, never words another was asked with.
#[test]
fn words_of_another_tools_input_make_nothing_the_apps() {
    let facts = r#"{"action":"facts"}"#;
    let goldfish = r#"{"name":"goldfish"}"#;
    assert!(evidence::computed(&Source::new("reader_guide", facts, "62%")));
    assert!(evidence::goldfish(&Source::new("world_tool", goldfish, "62%")));
    let other = Source::new("memory_read", facts, "It is there in 62% of hands.");
    assert!(!evidence::computed(&other) && evidence::reread(&other));
    assert!(judge("It is there in 62% of hands.", &[other], &[]).is_none());
    let odds = Source::new("hand_odds", goldfish, "62%");
    assert!(!evidence::goldfish(&odds) && judge("It gets there 62% of the time.", &[odds], &[]).is_none());
}

/// A number read back stands as firmly as the record it is of, and on nothing where that record rests on nothing.
#[test]
fn a_number_read_back_is_as_good_as_its_weakest_record() {
    let entry = "It is there in 62% of hands.";
    let back = [Source::new("memory_read", "", entry)];
    let of = |status, tool: &str| record(entry, status, vec![proof(tool, "")]);
    let (firm, old) = (of(Status::Checked, "calculate"), of(Status::Stale, "hand_odds"));
    let wrong = of(Status::Contradicted, "deck_ratios");
    let status = |carried: &[Proven]| judge(entry, &back, carried).map(|p| p.status);
    assert_eq!(status(std::slice::from_ref(&firm)), Some(Status::Checked));
    for (carried, weakest) in [
        (vec![old.clone()], Status::Stale),
        (vec![firm.clone(), old.clone()], Status::Stale),
        (vec![old.clone(), firm.clone()], Status::Stale),
        (vec![old.clone(), wrong.clone(), firm.clone()], Status::Contradicted),
    ] {
        assert_eq!(status(&carried), Some(weakest), "{carried:?}");
    }
    // One number after another: what was weak stays so.
    let two = "It is there in 62% of hands, and in 71% going second.";
    let back = [Source::new("memory_read", "", two)];
    let second = record("71% going second.", Status::Checked, vec![proof("hand_odds", "")]);
    let kept = judge(two, &back, &[old.clone(), second]).expect("both are of a record");
    assert_eq!((kept.status, kept.proofs.len()), (Status::Stale, 1), "one proof of both, kept once");
    assert_eq!(status(&[record(entry, Status::Checked, Vec::new())]), None, "it rests on nothing");
    assert_eq!(status(&[of(Status::Quoted, "web_fetch")]), None, "nobody worked it out");
    assert_eq!(
        status(&[record("It is there in 26 of 40 cards: 62 decks.", Status::Checked, firm.proofs.clone())]),
        None
    );
    // A record vouches for what was read back here, and for no other reading of the number.
    let silent = [Source::new("memory_read", "", "It says nothing of how often.")];
    assert!(judge(entry, &silent, std::slice::from_ref(&firm)).is_none());
    let page = [Source::new("web_fetch", "", entry)];
    assert!(judge(entry, &page, std::slice::from_ref(&firm)).is_none());
    let theirs = judge(&format!("{entry} (per Anna Vale)"), &page, std::slice::from_ref(&firm)).expect("it says whose");
    assert_eq!((theirs.status, &*theirs.proofs[0].tool), (Status::Quoted, "web_fetch"));
    // An estimate keeps what did stand behind it.
    let odds = [Source::new("hand_odds", "", "62%")];
    let guess = judge("62% of hands open it and 80% win (estimate).", &odds, &[]).expect("an estimate");
    assert_eq!((guess.status, guess.proofs.len()), (Status::Estimate, 1));
    // Read back beside another number, it is not the one that is asked for.
    assert!(judge("It is there in 63% of hands.", &[Source::new("memory_read", "", entry)], &[firm]).is_none());
}

/// Of an entry several things prove, one by Ai's code is enough for it to go stale with that code.
#[test]
fn one_proof_by_ais_code_among_others_makes_the_entry_its() {
    let mixed = record("62%", Status::Checked, vec![proof("calculate", ""), proof(CODE_RUN, "odds@1#0123456789ab")]);
    assert!(
        evidence::by_code(&mixed) && !evidence::by_code(&record("62%", Status::Checked, vec![proof("calculate", "")]))
    );
    let status = |all: Vec<Proven>| all[0].status;
    let list = std::slice::from_ref(&mixed);
    assert_eq!(status(evidence::code_off(list)), Status::Stale);
    assert_eq!(status(evidence::unmounted(list, &[])), Status::Stale);
    assert_eq!(status(evidence::unmounted(list, &["odds@1#0123456789ab".into()])), Status::Checked);
}

/// The book's words that say whose number it is may rest on what was heard; plain words may not, and neither may its estimates be asked.
#[test]
fn what_was_heard_stands_behind_words_that_say_whose_it_is_alone() {
    let missing = |text: &str| {
        let texts = [text.to_string()];
        evidence::unsourced(&texts, &["71%".into()], &[], &["62%".into()]).len()
    };
    assert_eq!(missing("It opens in 62% of hands."), 1);
    assert_eq!(missing("It opens in 62% of hands (per Anna Vale)."), 0);
    assert_eq!(missing("It opens in 71% of hands (per Anna Vale)."), 0);
    assert_eq!(missing("It opens in 55% of hands (per Anna Vale)."), 1);
    assert_eq!(missing("It opens in 55% of hands (estimate)."), 0);
}

fn asked(id: &str, name: &str, input: &str) -> Part {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("{input}") };
    Part::ToolUse(ToolUse { id: id.into(), name: name.into(), input, extra: None, extra_from: String::new() })
}

fn told(name: &str, input: &str, content: &str) -> Vec<Source> {
    let calls = ChatTurn::new(Role::Assistant, vec![asked("a", name, input)], 1);
    let answer = ChatTurn::new(Role::User, vec![Part::ToolResult(ToolResult::new("a", name, content))], 2);
    evidence::sources(&[calls, answer])
}

#[test]
fn whose_words_an_answer_holds_goes_by_the_tool_that_gave_it() {
    // What the person queued while Ai worked is theirs, beside the answer it came with.
    let mut result = ToolResult::new("a", "hand_odds", "at least one: 62%");
    result.queued = vec!["I win 71% of those".into()];
    let turn = ChatTurn::new(Role::User, vec![Part::ToolResult(result)], 2);
    let all = evidence::sources(&[turn]);
    assert_eq!(all, [Source::new(PERSON, "", "I win 71% of those"), Source::new("hand_odds", "", "at least one: 62%")]);
    // Ai's own words are nobody's proof.
    assert_eq!(evidence::sources(&[ChatTurn::assistant("You win 71% of those", 1)]), []);
    // The guide's: its queue and the private style prove nothing. Another tool asked with the same words is read.
    for input in [r#"{"action":"review_queue"}"#, r#"{"for":"writing_style"}"#] {
        assert_eq!(told("reader_guide", input, "It opens in 62% of hands."), [], "{input}");
        assert_eq!(told("memory_read", input, "It opens in 62% of hands.").len(), 1, "{input}");
    }
    assert_eq!(told("reader_guide", "{}", r#"{"review_queue":true,"passage":"62%"}"#), []);
    assert_eq!(told("reader_guide", "{}", r#"{"private_writing_style":true,"text":"62%"}"#), []);
    // Where the person said nothing, nothing is theirs.
    assert_eq!(told("reader_guide", r#"{"action":"suggestions"}"#, "Pass one\nAn answer: 62%"), []);
    assert_eq!(told("memory_read", r#"{"action":"suggestions"}"#, "62%")[0].tool, "memory_read");
}
