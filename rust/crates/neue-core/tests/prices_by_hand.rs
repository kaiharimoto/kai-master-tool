//! What an answer costs, reckoned by hand from each maker's own page as it stood on the day the table names, beside what the app says of it.
//! Rust's own. Nobody is asked.

use neue_core::ai::agent_loop::BackendEvent;
use neue_core::ai::chat::{SESSION_JSON, Usage};
use neue_core::ai::providers::prices;
use neue_core::ai::trace::run_trace::{RunTrace, RunTracer};
use neue_core::ai::wire::anthropic_stream::AnthropicStream;
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;

/// The dollars of `usage` (new, written, read from a cache, written to it) on `model`.
fn costs(on: (&str, Option<&str>), model: &str, [input, output, cache_read, cache_write]: [i64; 4]) -> f64 {
    let price = prices::of_connection(on.0, on.1, model).unwrap_or_else(|| panic!("no price of {model}"));
    prices::cost(price, &Usage { input, output, cache_read, cache_write, ..Usage::default() })
}

#[test]
fn an_answer_costs_what_its_makers_page_says() {
    let (claude, open_ai, gemini) = (("anthropic", None), ("openai", None), ("gemini", None));
    let grok = ("compatible", Some("https://api.x.ai/v1"));
    let deepseek = ("compatible", Some("https://api.deepseek.com/v1"));
    for (on, model, usage, dollars) in [
        // Anthropic's own example on its page, less the hour of its session: 0.04 and 0.008 and 0.30.
        (claude, "claude-opus-5-6", [10_000, 15_000, 40_000, 0], 0.348),
        // 3,000 at 2; 2,000 at 10; 50,000 at 0.10; 8,000 written for five minutes at 2.50.
        (claude, "claude-sonnet-5-6", [3_000, 2_000, 50_000, 8_000], 0.006 + 0.02 + 0.005 + 0.02),
        // One over 100,000 read, and the whole of it is at the higher price: 0.50, 2.50, 0.05 and 0.625.
        (claude, "claude-haiku-5-5", [1_000, 1_000, 90_000, 9_000], 0.0001 + 0.0005 + 0.0009 + 0.001_125),
        (claude, "claude-haiku-5-5", [1_001, 1_000, 90_000, 9_000], 0.000_500_5 + 0.0025 + 0.0045 + 0.005_625),
        // OpenAI: up to 272,000 read, and one more.
        (open_ai, "gpt-5.6-sol", [2_000, 1_000, 200_000, 70_000], 0.01 + 0.03 + 0.1 + 0.4375),
        (open_ai, "gpt-5.6-sol", [2_001, 1_000, 200_000, 70_000], 0.020_01 + 0.045 + 0.2 + 0.875),
        (open_ai, "gpt-6.2-sol", [300_000, 2_000, 0, 0], 1.2 + 0.03),
        // Google: a Flash since 1 January 2027, one that is sent on to it, and a Pro over 200,000.
        (gemini, "gemini-3.8-flash", [20_000, 4_000, 100_000, 0], 0.03 + 0.03 + 0.015),
        (gemini, "gemini-2.5-pro", [20_000, 4_000, 0, 0], 0.03 + 0.03),
        (gemini, "gemini-3.1-pro-preview", [200_000, 1_000, 0, 0], 0.4 + 0.012),
        (gemini, "gemini-3.1-pro-preview", [200_001, 1_000, 0, 0], 0.800_004 + 0.018),
        // Grok: at 200,000 itself already. DeepSeek: by day, which is the dearer.
        (grok, "grok-4.7", [99_999, 1_000, 100_000, 0], 0.199_998 + 0.006 + 0.05),
        (grok, "grok-4.7", [100_000, 1_000, 100_000, 0], 0.4 + 0.012 + 0.1),
        (grok, "grok-4.20-multi-agent-0309", [10_000, 1_000, 0, 0], 0.0125 + 0.0025),
        (deepseek, "deepseek-v4-pro", [10_000, 1_000, 100_000, 0], 0.0132 + 0.003_96 + 0.0044),
    ] {
        let says = costs(on, model, usage);
        assert!((says - dollars).abs() < 1e-9, "{model} {usage:?}: {says}, and by hand {dollars}");
    }
}

fn near(says: Option<f64>, dollars: f64) -> bool {
    says.is_some_and(|says| (says - dollars).abs() < 1e-9)
}

/// What an answer of Anthropic's is counted as that ends with `usage`.
fn claudes(model: &str, advised: bool, usage: &str) -> Usage {
    let mut stream = AnthropicStream::new(model, advised);
    for (name, data) in [
        (
            "message_start",
            r#"{"type":"message_start","message":{"model":"m","usage":{"input_tokens":412,"output_tokens":1}}}"#
                .to_string(),
        ),
        (
            "message_delta",
            format!(r#"{{"type":"message_delta","delta":{{"stop_reason":"end_turn"}},"usage":{usage}}}"#),
        ),
        ("message_stop", r#"{"type":"message_stop"}"#.to_string()),
    ] {
        for line in [format!("event: {name}"), format!("data: {data}"), String::new()] {
            stream.line(&line).unwrap_or_else(|why| panic!("{why:?}"));
        }
    }
    match stream.finish(1).pop() {
        Some(BackendEvent::Finished { usage: Some(usage), .. }) => usage,
        other => panic!("{other:?}"),
    }
}

/// A search that Anthropic runs itself is a cent, and no token says it.
#[test]
fn a_search_of_anthropics_own_is_paid_for() {
    let of = |searches: &str| format!(r#"{{"input_tokens":10000,"output_tokens":2000{searches}}}"#);
    let (none, three) = (of(""), of(r#","server_tool_use":{"web_search_requests":3,"web_fetch_requests":4}"#));
    // 10,000 at 4 and 2,000 at 20 a million, and three cents.
    assert!(near(claudes("claude-opus-5-6", false, &three).cost_usd, 0.04 + 0.04 + 0.03));
    assert!(near(claudes("claude-opus-5-6", true, &three).cost_usd, 0.04 + 0.04 + 0.03));
    assert_eq!(claudes("claude-opus-5-6", false, &none).cost_usd, None, "its tokens say it");
    // Of a model without a price it is not known, and never three cents.
    assert_eq!(claudes("claude-made-up", false, &three).cost_usd, None);
}

/// Where another model took over, each is paid for at its own price, and the one that declined was not the answer's.
#[test]
fn an_answer_that_another_model_took_over_costs_what_both_used() {
    let attempt = |kind: &str, model: &str, input: u32, output: u32| {
        format!(
            r#"{{"type":"{kind}","model":"{model}","input_tokens":{input},"output_tokens":{output},"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}"#
        )
    };
    let usage =
        |tries: &[String]| format!(r#"{{"input_tokens":412,"output_tokens":264,"iterations":[{}]}}"#, tries.join(","));
    let took = attempt("fallback_message", "claude-opus-4-8", 412, 264);
    let both = [attempt("message", "claude-opus-5-6", 535, 100), took.clone()];
    let answered = (412.0 * 5.0 + 264.0 * 25.0) / 1e6;
    for advised in [false, true] {
        let used = claudes("claude-opus-5-6", advised, &usage(&both));
        assert!(near(used.cost_usd, answered + (535.0 * 4.0 + 100.0 * 20.0) / 1e6), "{used:?}");
        assert_eq!((used.input, used.output, used.window()), (947, 364, 412));
        // Later turns may go to it at once: nobody declined, and it is still the dearer one.
        let used = claudes("claude-opus-5-6", advised, &usage(std::slice::from_ref(&took)));
        assert!(near(used.cost_usd, answered), "{used:?}");
        // One model in several steps is counted in the message itself.
        let steps = [attempt("message", "claude-opus-5-6", 200, 200), attempt("message", "claude-opus-5-6", 212, 64)];
        let used = claudes("claude-opus-5-6", advised, &usage(&steps));
        let own = (412.0 * 4.0 + 264.0 * 20.0) / 1e6;
        assert!(
            if advised { near(used.cost_usd, own) } else { used.cost_usd.is_none() && used.output == 264 },
            "{used:?}"
        );
    }
}

/// The trace of a run on `provider` at `base` whose rounds used `rounds`.
fn traced(provider: &str, base: Option<&str>, model: &str, rounds: &[Usage]) -> RunTrace {
    let mut tracer = RunTracer::new("r", "s", "chat", provider, model, 0).at(base);
    let whole = rounds.iter().fold(Usage::default(), |sum, used| sum.plus(used));
    for used in rounds {
        tracer.round(used);
    }
    tracer.done(&whole, false);
    tracer.finish(1, false)
}

/// A run's rounds are priced one by one: several short ones are no long one, and one with a cost of its own is not the whole of them.
#[test]
fn a_run_costs_what_its_rounds_cost() {
    let read = |input: i64| Usage { input, output: 1_000, ..Usage::default() };
    let haiku = traced("anthropic", None, "claude-haiku-5-5", &[read(60_000), read(60_000), read(120_000)]);
    assert!(near(haiku.cost_usd, 2.0 * (0.006 + 0.0005) + 0.06 + 0.0025), "{:?}", haiku.cost_usd);
    let searched = Usage { cost_usd: Some(0.5), ..read(10_000) };
    let mixed = traced("anthropic", None, "claude-opus-5-6", &[read(10_000), searched.clone(), read(10_000)]);
    assert!(near(mixed.cost_usd, 2.0 * 0.06 + 0.5), "{:?}", mixed.cost_usd);
    // By where it is asked, as a budget counts it; and not at all where no price is known for one of them.
    let at = Some("https://api.deepseek.com/v1");
    assert!(near(traced("compatible", at, "deepseek-flash", &[read(100_000)]).cost_usd, 0.03 + 0.0012));
    assert_eq!(traced("compatible", None, "made-up", &[read(1_000), searched]).cost_usd, Some(0.5));
}

fn connection() -> AiConnection {
    let kept = r#"{"id":"c","provider":"anthropic","label":"","model":"claude-opus-5-6"}"#;
    kotlinx::decode(kept, &SESSION_JSON).expect("a connection")
}

/// A conversation shows a cost once a part of it says one: then it is the cost of all of it.
#[test]
fn a_cost_said_is_the_cost_of_all_of_it() {
    let on = connection();
    let plain = Usage { input: 10_000, output: 2_000, ..Usage::default() };
    let costed = Usage { cost_usd: Some(0.11), ..plain.clone() };
    assert_eq!(prices::with(&plain, &plain, &on).cost_usd, None);
    assert!(near(prices::with(&Usage::default(), &costed, &on).cost_usd, 0.11));
    assert!(near(prices::with(&plain, &costed, &on).cost_usd, 0.08 + 0.11));
    assert!(near(prices::with(&costed, &plain, &on).cost_usd, 0.11 + 0.08));
}

/// Many requests together are not one long request.
#[test]
fn an_estimate_of_many_is_at_the_ordinary_price() {
    let price = prices::of("openai", "gpt-6.2-sol").expect("a price");
    assert!(near(Some(prices::estimate(price, 2_000_000)), 1.8 * 2.0 + 0.2 * 10.0));
}
