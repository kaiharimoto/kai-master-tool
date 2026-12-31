//! An account with nothing left on it, as each maker says it, and what a campaign makes of that (LATER 46): Rust's own. Nobody is asked.

use neue_core::ai::agent_loop::BackendEvent;
use neue_core::ai::crew::crew_failure;
use neue_core::ai::swarm::campaign_decisions as decisions;
use neue_core::ai::swarm::failover::Out;
use neue_core::ai::wire::{anthropic_stream, open_ai_chat, provider_trouble};

const ADVICE: &str = "There is no credit left with the provider: add some there, or choose another model.";

fn ended(message: &str, auth: bool, retryable: bool) -> decisions::Ended {
    decisions::ended(&crew_failure::word(message, auth, retryable), false, None, 5)
}

/// What a refusal comes to: the words, whether it is asked again, and why its connection is out.
fn refused(status: i32, body: &str) -> (String, bool, Option<Out>) {
    let message = open_ai_chat::error_message(status, body);
    let again = provider_trouble::passes(status) && !provider_trouble::no_credit_in(status, body);
    let out = decisions::outage(&ended(&message, false, again));
    (message, again, out)
}

#[test]
fn an_empty_account_is_out_at_once_however_its_maker_says_it() {
    for (status, body) in [
        (402, r#"{"error":{"message":"Insufficient Balance"}}"#),
        (429, r#"{"error":{"type":"insufficient_quota","message":"You exceeded your current quota."}}"#),
        (
            429,
            r#"{"error":{"code":429,"message":"Your prepayment credits are depleted. Please go on in the studio.","status":"RESOURCE_EXHAUSTED"}}"#,
        ),
        (
            429,
            r#"[{"error":{"code":429,"message":"Your prepayment credits are depleted.","status":"RESOURCE_EXHAUSTED"}}]"#,
        ),
    ] {
        let (message, again, out) = refused(status, body);
        assert!(message.ends_with(ADVICE), "{message}");
        assert_eq!((again, out), (false, Some(Out::Spent)), "{message}");
    }
    let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low to access the API."}}"#;
    let BackendEvent::Failed { message, auth, retryable } =
        anthropic_stream::failed(&anthropic_stream::refused(400, body), "m", None)
    else {
        panic!("a failure")
    };
    assert!(message.ends_with(ADVICE) && !auth && !retryable, "{message}");
    let failure = crew_failure::word(&message, auth, retryable);
    assert_eq!(decisions::outage(&ended(&message, auth, retryable)), Some(Out::Spent));
    assert!(!decisions::pauses(&failure), "another account can go on: {failure}");
}

/// Busy, wrong or refused in words that only sound like it: as before.
#[test]
fn what_is_no_empty_account_is_not_taken_for_one() {
    for (status, body, again) in [
        (429, r#"{"error":{"code":429,"message":"Quota for requests a minute.","status":"RESOURCE_EXHAUSTED"}}"#, true),
        (429, r#"{"error":{"message":"Your prepayment credits are depleted."}}"#, true),
        (400, r#"{"error":{"status":"INVALID_ARGUMENT","message":"credits are depleted"}}"#, false),
        (503, r#"{"error":{"message":"Your credit balance is too low."}}"#, true),
    ] {
        let (message, asked, out) = refused(status, body);
        assert!(!message.contains(ADVICE), "{message}");
        assert_eq!((asked, out), (again, None), "{message}");
    }
    let body = r#"{"type":"error","error":{"type":"invalid_request_error","message":"max_tokens: too low"}}"#;
    let BackendEvent::Failed { message, auth, retryable } =
        anthropic_stream::failed(&anthropic_stream::refused(400, body), "m", None)
    else {
        panic!("a failure")
    };
    assert!(decisions::pauses(&crew_failure::word(&message, auth, retryable)), "{message}");
}

/// Its kind is told by what the app's own code put in front, and never by what is said further on.
#[test]
fn a_models_words_empty_no_account() {
    let said = format!("It wrote: The provider answered 429: {ADVICE}");
    assert_ne!(decisions::outage(&decisions::ended(&said, false, None, 5)), Some(Out::Spent));
    // Once is enough.
    let once = crew_failure::word(&format!("HTTP 402. {ADVICE}"), false, false);
    assert_eq!(crew_failure::word(&once, false, false), once);
}

/// Told in the middle of an answer, too, with a number that is one of the busy.
#[test]
fn one_told_in_the_middle_of_an_answer_is_one() {
    let mut stream = open_ai_chat::OpenAiStream::new(Box::new(String::new), "");
    let line = r#"data: {"error":{"code":429,"message":"Your prepayment credits are depleted.","status":"RESOURCE_EXHAUSTED"}}"#;
    assert_eq!(stream.line(line).ok(), Some(Vec::new()));
    let BackendEvent::Failed { message, auth, retryable } = stream.finish(5) else { panic!("a failure") };
    assert!(message.ends_with(ADVICE) && !retryable, "{message}");
    assert_eq!(decisions::outage(&ended(&message, auth, retryable)), Some(Out::Spent));
}
