//! What no kept answer and no other test of the wires and of Ai's loop noticed when it was wrong (`tools/mistakes`): each of these is a small
//! mistake that got past all of them. Rust's own. Nobody is asked.

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;

use neue_core::ai::agent_loop::{
    AgentEvent, AgentLoop, BackendEvent, ModelBackend, Spent, Thrown, ToolRunner, TurnRequest, ended_by_hand,
    ended_there, unanswered,
};
use neue_core::ai::chat::{ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::queued::Queued;
use neue_core::ai::wire::open_ai_chat::{self, BROKEN_ARGS, OpenAiEndpoint, OpenAiStream};
use neue_core::ai::wire::provider_trouble::{self, PATIENCE, REFUSED, REFUSED_MIDWAY};
use neue_core::ai::wire::wire_dialect::{DEEPSEEK, GEMINI, XAI};
use neue_core::json::{self, Element};

/// A model that answers with `rounds`, one after another, and what it was sent.
struct Model {
    own_loop: bool,
    rounds: Vec<Vec<BackendEvent>>,
    sent: Rc<RefCell<Vec<Vec<ChatTurn>>>>,
}

impl ModelBackend for Model {
    fn runs_own_loop(&self) -> bool {
        self.own_loop
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let mut sent = self.sent.borrow_mut();
        let round = self.rounds[sent.len()].clone();
        sent.push(request.history.clone());
        round.into_iter().try_for_each(emit)
    }
}

struct Tools;

impl ToolRunner for Tools {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        Ok(ToolResult::new(&call.id, &call.name, "So."))
    }
}

fn finished(stop: StopReason, parts: Vec<Part>, served: &str) -> Vec<BackendEvent> {
    let turn = Some(ChatTurn::new(Role::Assistant, parts, 1));
    vec![BackendEvent::Finished { stop, turn, usage: None, text: String::new(), served: served.to_string() }]
}

fn call() -> ToolUse {
    let (id, name) = ("a".to_string(), "app_state".to_string());
    ToolUse { id, name, input: json::Object::default(), extra: None, extra_from: String::new() }
}

/// What the chat hears of `rounds`, and what the model was sent for each.
fn heard(
    agent: &mut AgentLoop,
    own_loop: bool,
    history: Vec<ChatTurn>,
    rounds: Vec<Vec<BackendEvent>>,
) -> (Vec<AgentEvent>, Vec<Vec<ChatTurn>>) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let mut model = Model { own_loop, rounds, sent: sent.clone() };
    let mut events = Vec::new();
    let end = agent.run(&mut model, &mut Tools, &TurnRequest::new("", history, Vec::new()), &mut |event| {
        events.push(event);
        ControlFlow::Continue(())
    });
    assert_eq!(end, ControlFlow::Continue(()));
    (events, sent.take())
}

fn asks() -> Vec<ChatTurn> {
    vec![ChatTurn::user("Go", None, 1, Vec::new())]
}

/// An app with a loop of its own keeps its own memory: its conversation is not cut short for it, as it is for a model.
#[test]
fn only_what_this_loop_sends_is_shortened() {
    let long = "a ".repeat(20_000);
    let mut history = asks();
    history.push(ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call())], 1));
    history.push(ChatTurn::new(Role::User, vec![Part::ToolResult(ToolResult::new("a", "app_state", &long))], 1));
    history.extend((0..8).flat_map(|_| asks()));
    for own_loop in [true, false] {
        let mut agent = AgentLoop { budget: 8_000, ..AgentLoop::default() };
        let round = finished(StopReason::End, vec![Part::of_text("Done.")], "");
        let (_, sent) = heard(&mut agent, own_loop, history.clone(), vec![round]);
        assert_eq!(sent[0] == history, own_loop);
    }
}

/// A refusal is said to have come midway only where something of an answer came before it, and by this loop alone.
#[test]
fn a_refusal_is_said_to_be_midway_only_where_it_is() {
    for (own_loop, stop, words, midway) in [
        (false, StopReason::Refusal, "The lantern", true),
        (false, StopReason::Refusal, " \n", false),
        (false, StopReason::Refusal, REFUSED, false),
        (false, StopReason::End, "The lantern", false),
        (true, StopReason::Refusal, "The lantern", false),
    ] {
        let round = finished(stop, vec![Part::of_text(words)], "");
        let (events, _) = heard(&mut AgentLoop::default(), own_loop, asks(), vec![round]);
        let said = events.contains(&AgentEvent::Notice(REFUSED_MIDWAY.to_string()));
        assert_eq!(said, midway, "{own_loop} {stop:?} {words:?}");
    }
}

/// The model that answered is the last one named: a round that names none, or a blank one, takes no name away.
#[test]
fn a_round_that_names_no_model_leaves_the_last_ones_name() {
    let rounds = vec![
        finished(StopReason::ToolUse, vec![Part::ToolUse(call())], "paper-lamp-2"),
        finished(StopReason::End, vec![Part::of_text("Done.")], " "),
    ];
    let (events, _) = heard(&mut AgentLoop::default(), false, asks(), rounds);
    let Some(AgentEvent::Done { served, out_of_steps, .. }) = events.last() else { panic!("{events:?}") };
    assert_eq!((served.as_str(), *out_of_steps), ("paper-lamp-2", false));
}

/// Asked again after one second and then after four; a wait it asks for that is no longer than this waits is no advice to the person.
#[test]
fn a_provider_that_stumbles_is_asked_again_after_one_second_and_after_four() {
    let busy = |asks: i64| {
        let message = "Busy".to_string();
        vec![BackendEvent::AsksToWait(asks), BackendEvent::Failed { message, auth: false, retryable: true }]
    };
    for (wait, slept, more) in [
        (0, vec![1_000, 4_000], ""),
        (PATIENCE, vec![PATIENCE * 1_000; 2], ""),
        (PATIENCE + 1, vec![], "It asks to wait 61 seconds."),
    ] {
        let pauses = Rc::new(RefCell::new(Vec::new()));
        let to = pauses.clone();
        let mut agent = AgentLoop { sleep: Box::new(move |ms| to.borrow_mut().push(ms)), ..AgentLoop::default() };
        let (events, _) = heard(&mut agent, false, asks(), vec![busy(wait); 3]);
        let Some(AgentEvent::Failed { message, .. }) = events.last() else { panic!("{events:?}") };
        assert_eq!(*pauses.borrow(), slept);
        let says = if more.is_empty() { "Busy".to_string() } else { format!("Busy. {more}") };
        assert_eq!(*message, says);
    }
}

/// What a call was told whose answer was ended: by the person, by the end of the answer, or by neither.
#[test]
fn a_call_ended_by_hand_is_known_by_what_it_was_told() {
    let call = call();
    for (running, stopped, by_hand, there) in
        [(false, true, true, true), (true, true, true, true), (false, false, false, true), (true, false, false, false)]
    {
        let told = unanswered(&call, None, running, stopped);
        assert_eq!((ended_by_hand(&told), ended_there(&told)), (by_hand, there), "{}", told.content);
        // The same words in an answer of a tool's that went well say nothing of the kind.
        let well = ToolResult { is_error: false, ..told };
        assert!(!ended_by_hand(&well) && !ended_there(&well), "{}", well.content);
    }
    let failed = ToolResult { is_error: true, ..ToolResult::new("a", "app_state", "It is broken.") };
    assert!(!ended_by_hand(&failed) && !ended_there(&failed));
}

/// The budget is told to the model itself, however it is held: one with a loop of its own ends by it.
#[test]
fn a_budget_reaches_a_model_held_in_a_box() {
    struct Told(Rc<RefCell<usize>>);
    impl ModelBackend for Told {
        fn runs_own_loop(&self) -> bool {
            true
        }
        fn held_to(&mut self, _: &Spent) {
            *self.0.borrow_mut() += 1;
        }
        fn turn(
            &mut self,
            _: &TurnRequest,
            _: Option<&mut dyn FnMut() -> Vec<Queued>>,
            _: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
        ) -> ControlFlow<()> {
            ControlFlow::Continue(())
        }
    }
    fn tells(mut model: impl ModelBackend) {
        model.held_to(&Spent::default());
    }
    let told = Rc::new(RefCell::new(0));
    let boxed: Box<dyn ModelBackend> = Box::new(Told(told.clone()));
    tells(boxed);
    tells(&mut Told(told.clone()));
    assert_eq!(*told.borrow(), 2);
}

/// The answer of a stream of `deltas`, from a server of `dialect`.
fn answer(dialect: &str, deltas: &[&str]) -> ChatTurn {
    let mut stream = OpenAiStream::new(Box::new(|| "call-1".to_string()), dialect);
    for delta in deltas {
        stream.line(&format!(r#"data: {{"choices":[{{"delta":{delta}}}]}}"#)).expect("read");
    }
    stream.line("data: [DONE]").expect("its end");
    let BackendEvent::Finished { turn: Some(turn), .. } = stream.finish(1) else { panic!("no turn") };
    turn
}

/// Google wants its own keys back, a list and an object in them too; any other server is sent none that it did not ask for.
#[test]
fn keys_of_its_own_are_kept_for_google_alone() {
    let own = r#"{"content":"So.","extra_content":{"marks":["\ud83c\udccf","x\ud83c"],"on":{"n":1}}}"#;
    let kept = answer(GEMINI, &[own]);
    let extra = json::to_text(&Element::Object(kept.extra.expect("kept")));
    assert_eq!(extra, "{\"extra_content\":{\"marks\":[\"\u{1f0cf}\",\"x?\"],\"on\":{\"n\":1}}}");
    assert_eq!(kept.wire_from, GEMINI);
    for other in ["", DEEPSEEK] {
        let turn = answer(other, &[own]);
        assert!(turn.extra.is_none() && turn.wire_from == other, "{other}: {turn:?}");
    }
    // One call with a mark of its own beside one without: the answer is Google's all the same.
    let calls = r#"{"tool_calls":[{"index":0,"id":"a","function":{"name":"undo","arguments":"{}"},"mark":"m"},
        {"index":1,"id":"b","function":{"name":"undo","arguments":"{}"}}]}"#
        .replace('\n', " ");
    let turn = answer(GEMINI, &[&calls]);
    assert_eq!(turn.wire_from, GEMINI);
    assert_eq!(turn.tool_uses().iter().map(|call| call.extra.is_some()).collect::<Vec<_>>(), [true, false]);
}

/// Arguments that end in half a character are broken, and kept as they came.
#[test]
fn half_a_character_at_the_end_of_a_calls_arguments_is_kept() {
    let call = r#"{"tool_calls":[{"index":0,"id":"a","function":{"name":"undo","arguments":"{}\ud83c"}}]}"#;
    let turn = answer("", &[call]);
    assert_eq!(turn.tool_uses()[0].input.get(BROKEN_ARGS), Some(&Element::string("{}?")));
}

/// A server may send a call's name whole in one piece, in parts, or again with every piece of its arguments: it is one call of that name.
#[test]
fn a_name_said_again_with_every_piece_is_one_name() {
    let piece = |id: &str, name: &str, arguments: &str| {
        format!(r#"{{"tool_calls":[{{"index":0{id},"function":{{"name":"{name}","arguments":"{arguments}"}}}}]}}"#)
    };
    let id = r#","id":"a""#;
    for pieces in [
        [piece(id, "undo", "{"), piece(id, "undo", "}"), piece(id, "undo", "")],
        [piece(id, "undo", "{"), piece("", "undo", "}"), piece("", "undo", "")],
        [piece(id, "un", ""), piece(id, "do", "{"), piece(id, "", "}")],
    ] {
        let turn = answer("", &[&pieces[0], &pieces[1], &pieces[2]]);
        let calls = turn.tool_uses();
        assert!(calls.len() == 1 && calls[0].name == "undo" && calls[0].input == json::Object::default(), "{turn:?}");
    }
}

/// What a stream that ends in `usage` is counted as.
fn counted(usage: &str) -> Usage {
    counted_of("", usage)
}

fn counted_of(dialect: &str, usage: &str) -> Usage {
    let mut stream = OpenAiStream::new(Box::new(String::new), dialect);
    stream.line(r#"data: {"choices":[{"delta":{"content":"So."},"finish_reason":"stop"}]}"#).expect("read");
    stream.line(&format!(r#"data: {{"choices":[],"usage":{usage}}}"#)).expect("read");
    let BackendEvent::Finished { usage: Some(usage), .. } = stream.finish(1) else { panic!("no use") };
    usage
}

/// Thinking is paid for as writing is, and two makers say it in the total alone: it is counted, and once.
#[test]
fn what_was_thought_is_counted_however_its_maker_says_it() {
    for (usage, output) in [
        // As Grok's own documents have it, and as Google answers.
        (
            r#"{"prompt_tokens":32,"completion_tokens":9,"total_tokens":151,"completion_tokens_details":{"reasoning_tokens":110}}"#,
            119,
        ),
        (r#"{"prompt_tokens":32,"completion_tokens":18,"total_tokens":192}"#, 160),
        // As the others do: it is in what was written already.
        (
            r#"{"prompt_tokens":7,"completion_tokens":11,"total_tokens":18,"prompt_tokens_details":{"cached_tokens":0},"prompt_cache_hit_tokens":0,"prompt_cache_miss_tokens":7}"#,
            11,
        ),
        (
            r#"{"prompt_tokens":32,"completion_tokens":119,"total_tokens":151,"completion_tokens_details":{"reasoning_tokens":110}}"#,
            119,
        ),
        (r#"{"prompt_tokens":32,"completion_tokens":119}"#, 119),
        (r#"{"prompt_tokens":32,"completion_tokens":119,"total_tokens":0}"#, 119),
    ] {
        let now = counted(usage);
        assert_eq!((now.output, now.cache_read), (output, 0), "{usage}");
    }
}

/// What `OpenAI` wrote to its cache is a part of what it read, at a price of its own.
#[test]
fn what_was_written_to_the_cache_is_counted_apart() {
    let usage = r#"{"prompt_tokens":12000,"completion_tokens":5,"total_tokens":12005,
        "prompt_tokens_details":{"cached_tokens":4000,"cache_write_tokens":7000}}"#;
    let is = Usage { input: 1_000, output: 5, cache_read: 4_000, cache_write: 7_000, ..Usage::default() };
    assert_eq!(counted(&usage.replace('\n', " ")), is);
    // Counted beside the prompt by another server, what is new is never less than nothing.
    let beside = r#"{"prompt_tokens":1000,"completion_tokens":5,"prompt_tokens_details":{"cache_write_tokens":7000}}"#;
    assert_eq!((counted(beside).input, counted(beside).cache_write), (0, 7_000));
}

/// Grok says what a request cost: its own word, and nobody else's under that name.
#[test]
fn what_grok_says_it_cost_is_taken_from_it_alone() {
    let usage = |ticks: &str| format!(r#"{{"prompt_tokens":32,"completion_tokens":9,"total_tokens":151{ticks}}}"#);
    let said = r#","cost_in_usd_ticks":28896000"#;
    assert_eq!(counted_of(XAI, &usage(said)).cost_usd, Some(0.002_889_6));
    assert_eq!(counted_of("", &usage(said)).cost_usd, None);
    for none in ["", r#","cost_in_usd_ticks":0"#, r#","cost_in_usd_ticks":null"#] {
        assert_eq!(counted_of(XAI, &usage(none)).cost_usd, None, "{none}");
    }
}

/// Words that were shown count as said, whatever the answer ends in.
#[test]
fn an_answer_whose_words_were_shown_has_said_something() {
    let mut stream = OpenAiStream::new(Box::new(String::new), "");
    stream.line(r#"data: {"choices":[{"delta":{"reasoning":"Hm."}}]}"#).expect("read");
    assert_eq!((stream.so_far().begun, stream.so_far().said), (true, false));
    stream.line(r#"data: {"choices":[{"delta":{"content":"So."}}]}"#).expect("read");
    assert!(stream.so_far().said);
}

/// Many servers refuse a key they do not know: how hard to think is sent only where it is taken, and only where it was chosen.
#[test]
fn how_hard_to_think_is_sent_only_where_it_is_taken() {
    let effort = |sends_effort: bool, effort: &str| {
        let endpoint = OpenAiEndpoint { sends_effort, ..OpenAiEndpoint::new("http://127.0.0.1:1/v1") };
        let request = TurnRequest { effort: effort.to_string(), ..TurnRequest::new("", asks(), Vec::new()) };
        let body = open_ai_chat::body(&request, &endpoint);
        assert!(body.get("stream_options").is_some(), "what it cost is asked for");
        body.get("reasoning_effort").is_some()
    };
    assert_eq!([effort(true, "high"), effort(false, "high"), effort(true, " ")], [true, false, false]);
    assert!(!OpenAiEndpoint::new("http://127.0.0.1:1/v1").sends_effort);
}

/// How long a provider asks to wait, and which of its failures pass.
#[test]
fn a_wait_and_a_passing_failure_are_read_to_the_second() {
    let after = ["0.0", "3", "3.0", "3.01", "3.5"].map(|header| provider_trouble::after(Some(header)));
    assert_eq!(after, [Some(0), Some(3), Some(3), Some(4), Some(4)]);
    let hours = [8_999, 9_000].map(provider_trouble::asks);
    assert_eq!(hours, ["It asks to wait about 2 hours.", "It asks to wait about 3 hours."]);
    let passing = |error: &str| {
        let Ok(Element::Object(error)) = json::parse_strict(error) else { panic!("{error}") };
        provider_trouble::passing(&error)
    };
    assert_eq!(passing(r#"{"type":"SERVER_ERROR"}"#), Some(503));
    assert_eq!(passing(r#"{"code":"Rate_Limit_Exceeded"}"#), Some(429));
    assert_eq!(passing(r#"{"type":"invalid_request_error"}"#), None);
    let (words, passes) = provider_trouble::of_a_program(r#"API Error: 529: {"error":{"message":"Overloaded"}}"#);
    assert!(words.starts_with("API Error: 529: Overloaded. ") && passes, "{words}");
}
