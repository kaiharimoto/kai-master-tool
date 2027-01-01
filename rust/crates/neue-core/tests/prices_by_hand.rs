//! What an answer costs, reckoned by hand from each maker's own page as it stood on the day the table names, beside what the app says of it.
//! Rust's own. Nobody is asked.

use neue_core::ai::chat::Usage;
use neue_core::ai::providers::prices;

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
