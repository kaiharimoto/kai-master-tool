//! The ends of what reckons and says a cost: dated names, answers priced beside others that are not, what nobody's connection spent, a day's
//! file that ends in the middle of a line. Each was a small mistake that nothing noticed. Rust's own. Nobody is asked.

use neue_core::ai::advisor;
use neue_core::ai::chat::{MODE_CHAT, SESSION_JSON, Usage};
use neue_core::ai::providers::prices;
use neue_core::ai::trace::run_trace::{
    self, Round, RunTrace, RunTracer, ToolCall, VIDEO, day_number, read_strict, run_words, seconds, tokens,
};
use neue_core::ai::usage::spend::{self, DAY, WEEK};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;

fn on(provider: &str, model: &str) -> AiConnection {
    let text = format!(r#"{{"id":"c","provider":"{provider}","label":"Made-up","model":"{model}"}}"#);
    kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
}

fn used(input: i64, output: i64, cost_usd: Option<f64>) -> Usage {
    Usage { input, output, cost_usd, ..Usage::default() }
}

fn near(says: Option<f64>, dollars: f64) -> bool {
    says.is_some_and(|says| (says - dollars).abs() < 1e-9)
}

#[test]
fn a_model_by_a_day_s_name_is_priced_as_the_model_and_nothing_else_is() {
    let price = |model: &str| prices::of("anthropic", model);
    let haiku = price("claude-haiku-4-5").expect("a price");
    for same in ["claude-haiku-4-5-20251001", " Claude-Haiku-4-5 ", "x/claude-haiku-4-5-20251001[1m]"] {
        assert_eq!(price(same), Some(haiku), "{same}");
    }
    for other in [
        "claude-haiku-4-5-19991001",
        "claude-haiku-4-5-21251001",
        "claude-haiku-4-5-2025100x",
        "claude-haiku-4-5-20x51001",
        "claude-haiku-4-5-x0251001",
        "claude-haiku-4-5_20251001",
        "claude-haiku-4-5-2025100",
        "-20251001",
        "",
        " ",
        "x/",
    ] {
        assert_eq!(price(other), None, "{other}");
    }
    let grok = |model: &str| prices::of_connection("compatible", Some("https://api.x.ai/v1"), model);
    assert!(grok(" grok-4.7 ").is_some() && grok(" grok-4.7 ") == grok("grok-4.7"));
    assert_eq!(prices::of_connection("compatible", None, "grok-4.7"), None, "no address, and so nobody's");
}

/// Two dollars a million read and ten written, on the model the connection names.
#[test]
fn answers_with_and_without_a_cost_are_added_at_the_price_they_have() {
    let sonnet = on("anthropic", "claude-sonnet-5-6");
    let (free, told) = (used(1_000, 1_000, None), used(1_000, 1_000, Some(0.5)));
    let sums = |sum: &Usage, spent: &Usage| prices::with(sum, spent, &sonnet);
    let both = sums(&told, &free);
    assert!(near(both.cost_usd, 0.512) && (both.input, both.output) == (2_000, 2_000), "{both:?}");
    assert!(near(sums(&free, &told).cost_usd, 0.512), "the other way round");
    assert!(near(sums(&told, &told).cost_usd, 1.0) && sums(&free, &free).cost_usd.is_none(), "alike, they are added");
    // Nothing yet, and so nothing to price: what the first cost is all that it cost. What only read, or only wrote, is something.
    assert!(near(sums(&Usage::default(), &told).cost_usd, 0.5));
    assert!(near(sums(&used(1_000, 0, None), &told).cost_usd, 0.502));
    assert!(near(sums(&used(0, 1_000, None), &told).cost_usd, 0.51));
    assert!(
        near(sums(&used(1, 0, None), &told).cost_usd, 0.500_002)
            && near(sums(&used(0, 1, None), &told).cost_usd, 0.500_01)
    );
    // Beside a conversation: its own word stands, and it is priced only where the conversation is.
    let beside = |spent: &Usage, among: &Usage| prices::beside(spent.clone(), among, &sonnet).cost_usd;
    assert!(near(beside(&free, &told), 0.012) && near(beside(&told, &told), 0.5) && near(beside(&told, &free), 0.5));
    assert_eq!(beside(&free, &free), None);
}

/// A run on `model` of `provider` that began `ago` before now.
fn run(provider: &str, model: &str, mode: &str, ago: i64) -> RunTrace {
    RunTrace {
        provider: provider.into(),
        model: model.into(),
        mode: mode.into(),
        started: NOW - ago,
        usage: used(10, 10, None),
        cost_usd: Some(0.25),
        ..RunTrace::default()
    }
}

const NOW: i64 = 1_798_761_600_000;

#[test]
fn what_no_connection_says_is_told_once_by_its_own_name() {
    let others = |runs: &[RunTrace], connections: &[AiConnection]| -> Vec<(String, i32, i32)> {
        let all = spend::others(runs, NOW, connections);
        for (_, api) in &all {
            assert!(api.model.is_some(), "each is one model's: {api:?}");
        }
        all.into_iter().map(|(name, api)| (name, api.day.runs, api.week.runs)).collect()
    };
    let runs = [
        run("anthropic", "paper-a", MODE_CHAT, 1),
        run("anthropic", "paper-b", MODE_CHAT, 1),
        run("anthropic", "paper-a", VIDEO, 2 * DAY),
        run("gemini", "paper-a", VIDEO, 2 * DAY),
        run("gemini", "paper-b", VIDEO, 1),
        run("gemini", "paper-old", MODE_CHAT, WEEK),
        run("anthropic", "paper-b", MODE_CHAT, 1),
        run("claude-code", "paper-a", MODE_CHAT, 1),
    ];
    let row = |name: &str, day: i32, week: i32| (name.to_string(), day, week);
    let gone = |on: &str| format!("{on} (no connection now)");
    let all = [
        row(&gone("anthropic \u{b7} paper-a"), 1, 2),
        row(&gone("anthropic \u{b7} paper-b"), 2, 2),
        row("Videos watched by paper-a", 0, 1),
        row("Videos watched by paper-b", 1, 1),
    ];
    assert_eq!(others(&runs, &[]), all);
    // A connection says its own provider's model and no other's; one that names no model says all of its provider's.
    let (a, any) = (on("anthropic", "paper-a"), on("gemini", " "));
    assert_eq!(others(&runs, std::slice::from_ref(&a)), [all[1].clone(), all[2].clone(), all[3].clone()]);
    assert_eq!(others(&runs, std::slice::from_ref(&any)), all[..2]);
    assert_eq!(others(&runs, &[a, any]), all[1..2]);
}

#[test]
fn a_run_that_used_one_token_and_has_no_price_is_said_to_have_none() {
    let one = |usage: Usage| {
        let run = RunTrace { usage, cost_usd: None, ..run("anthropic", "paper-a", MODE_CHAT, 1) };
        spend::window([&run], NOW, DAY).unpriced
    };
    assert_eq!((one(used(1, 0, None)), one(used(0, 1, None)), one(Usage::default())), (1, 1, 0));
}

#[test]
fn a_day_s_file_may_end_in_a_line_half_written_and_no_other_may_be() {
    let line = kotlinx::encode(&run("gemini", "paper-a", MODE_CHAT, 1), &run_trace::TRACE_JSON).expect("a line");
    let half = &line[..line.len() / 2];
    let runs = |text: &str| read_strict(text).map(|all| all.len());
    assert_eq!(runs(&format!("{line}\n{half}")), Ok(1), "cut off as it was written");
    assert_eq!(runs(&format!("{line}\n \n\t\n{line}")), Ok(2), "lines of nothing");
    for whole in [format!("{line}\n{half}\n"), format!("{half}\n{line}"), format!("{half}\n"), format!("\n{half}\n")] {
        let why = runs(&whole).expect_err("a whole line that does not read");
        assert!(why.starts_with("A trace line does not read: "), "{why}");
    }
}

#[test]
fn a_video_s_line_says_who_watched_it_and_that_its_price_is_not_known() {
    let watched = |usage: Usage, cost_usd: Option<f64>| {
        run_words(&RunTrace {
            usage,
            cost_usd,
            ended: NOW + 2_000,
            end: run_trace::DONE.into(),
            ..run("gemini", "paper-eye", VIDEO, 0)
        })
    };
    let (head, none) =
        ("A video watched by paper-eye \u{b7} 2 s \u{b7} ", " \u{b7} no price known, counted as nothing");
    assert_eq!(watched(used(1, 5, None), None), format!("{head}1 read, 5 written{none}"));
    assert_eq!(watched(used(0, 5, None), None), format!("{head}0 read, 5 written"), "nothing came of it");
    assert_eq!(watched(used(0, 0, None), None), format!("{head}0 read, 0 written"));
    let priced = watched(used(1, 5, None), Some(0.25));
    assert!(priced.starts_with(head) && priced.ends_with("$0.25"), "{priced}");
    let talk = RunTrace { cost_usd: None, ..run("gemini", "paper-eye", MODE_CHAT, 0) };
    assert!(!run_words(&talk).contains("no price"), "{}", run_words(&talk));
}

#[test]
fn a_run_s_notes_times_and_tokens_are_said_to_the_last_one() {
    let call = |name: &str, ms: i64, failed: bool, refused: bool| ToolCall {
        name: name.into(),
        ms,
        failed,
        refused,
        chars: 0,
    };
    let tools = vec![call("a", 10, true, false), call("a", 20, true, true), call("b", 9, false, false)];
    let run = RunTrace { tools, rounds: vec![Round::default()], ..run("gemini", "paper-a", MODE_CHAT, 0) };
    assert!(run_words(&run).starts_with("1 round \u{b7} 3 tools (1 failed, 1 refused) \u{b7} "), "{}", run_words(&run));
    assert_eq!(run_trace::slowest(&[run], 2), ["a 2 \u{d7} 15 ms", "b 1 \u{d7} 9 ms"]);
    assert_eq!([seconds(60_000), seconds(119_999), seconds(120_000)], ["1 min 0 s", "1 min 59 s", "2 min 0 s"]);
    assert_eq!([tokens(999_940), tokens(999_999), tokens(1_000_000)], ["999.9k", "1000k", "1M"]);
    // By the calendar: 1 March 1900 is the day after 28 February, as no century's year leaps but the fourth's.
    assert_eq!(day_number("1900-03-01") - day_number("1900-02-28"), 1);
    assert_eq!(day_number("2000-03-01") - day_number("2000-02-28"), 2);
    assert_eq!(day_number("2100-03-01") - day_number("2100-02-28"), 1);
    assert_eq!(
        [day_number("1970-01-01"), day_number("1970-01-02"), day_number("2027-00-01"), day_number("2027-01-00")],
        [0, 1, 0, 0]
    );
}

#[test]
fn a_run_with_a_total_alone_is_priced_by_it_and_one_told_at_once_has_no_time() {
    let tracer = || RunTracer::new("r", "s", MODE_CHAT, "anthropic", "claude-sonnet-5-6", 5);
    let mut bare = tracer();
    bare.done(&used(0, 0, Some(0.75)), false);
    assert!(near(bare.finish(9, false).cost_usd, 0.75), "what its end said, where no round was told");
    let mut whole = tracer();
    whole.done(&used(1_000, 1_000, None), false);
    assert!(near(whole.finish(9, false).cost_usd, 0.012));
    let mut two = tracer();
    two.tool_started("x", "first", 1);
    two.tool_started("y", "second", 2);
    two.tool_started("x", "again", 3);
    two.tool_done("x", "", false, "", 7);
    let run = two.finish(4, false);
    let said: Vec<_> = run.tools.iter().map(|t| (t.name.as_str(), t.ms, t.failed)).collect();
    assert_eq!(said, [("again", 4, false), ("second", 2, true)]);
    let mut early = tracer();
    early.tool_started("x", "first", 9);
    assert_eq!(early.finish(9, true).tools[0].ms, 0);
}

#[test]
fn an_advisor_that_is_blank_is_none() {
    let offer = |chosen: &str, used: Option<&str>, answered: bool| {
        advisor::offer(("anthropic", "claude-sonnet-5-5"), chosen, used, MODE_CHAT, answered, &|_| true)
    };
    let valid =
        advisor::offer(("anthropic", "claude-sonnet-5-5"), "claude-opus-5-5", None, MODE_CHAT, false, &|_| true);
    assert_eq!((offer("", None, false), offer(" ", Some(" "), false)), (None, None));
    assert_eq!(offer(" claude-opus-5-5 ", None, false), valid);
    assert!(valid.is_some() && offer("claude-opus-5-5", None, true).is_none());
}
