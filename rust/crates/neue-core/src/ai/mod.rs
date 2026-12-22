//! `core/ai`: Ai's harness. R6.1a ports its core: the conversation and its codec ([`chat`]), the loop with the model and
//! the app's tools as seams ([`agent_loop`]), the tools' specs and tiers ([`tool_spec`], [`tool_tiers`], [`ai_modes`]),
//! keeping a conversation inside a model's window ([`compaction`], [`context_windows`]), the wire to an
//! OpenAI-compatible model ([`wire`]), a run's trace ([`trace`]) and the calculator ([`calc`]).
//!
//! R6.1b ports what Ai is offered and told: the tool catalogue ([`ai_tools`] and every `*_tools` module), every setting
//! as Ai reads and sets it ([`ai_settings`]), the prompt ([`prompt`]), memory ([`memory`]), the evidence ledger
//! ([`evidence`]), the providers and the setup wizard's words ([`providers`], [`blind_work`]), the chat's markdown,
//! charts and tables ([`text`]), and cards as a player writes them, the phone's notice and a deck's files of what Ai
//! learned ([`card_words`], [`work_notice`], [`deck_learning`]).
//!
//! R6.2 ports the reader's guide without its drawing ([`report`]), with the writing style it is measured by ([`style`])
//! and the one-line rule ([`web`]) that keeps a writer's words from reading as the person's.
//!
//! Each borrows the least of the rest of `core/ai` it needs, said where it is: a fact-check's stored shape
//! ([`check`]), the rules primer and the duel table's skill ([`rules`], [`skills`]), and the constants the catalogue names.

pub mod agent_loop;
pub mod ai_modes;
pub mod ai_settings;
pub mod ai_tools;
pub mod blind_work;
pub mod brain_tools;
pub mod calc;
pub mod card_words;
pub mod chat;
pub mod check;
pub mod claude_tools;
pub mod code;
pub mod compaction;
pub mod context_windows;
pub mod course;
pub mod course_tools;
pub mod crew;
pub mod crew_tools;
pub mod deck_learning;
pub mod evidence;
pub mod exam;
pub mod fx_tools;
pub mod lab;
pub mod learn_tools;
pub mod mapper_tools;
pub mod memory;
pub mod meta;
pub mod operator_words;
pub mod playbook;
pub mod predict;
pub mod prompt;
pub mod proposals;
pub mod providers;
pub mod queued;
pub mod report;
pub mod rules;
pub mod schedule_tools;
pub mod seminar;
pub mod seminar_tools;
pub mod shootout_tools;
pub mod skills;
pub mod style;
pub mod text;
pub mod tool_spec;
pub mod tool_tiers;
pub mod trace;
pub mod train_tools;
pub mod tune_intensity;
pub mod usage_tools;
pub mod web;
pub mod wire;
pub mod work_notice;

/// `Double.toLong()`: towards zero, saturating, a NaN 0.
pub(crate) fn double_to_long(x: f64) -> i64 {
    if x.is_nan() {
        0
    } else if x >= 9_223_372_036_854_775_807.0 {
        i64::MAX
    } else if x <= -9_223_372_036_854_775_808.0 {
        i64::MIN
    } else {
        crate::kotlin::round_to_long(x.trunc())
    }
}

/// `Long.toDouble()`: the nearest double, ties to even, which reading the number's text gives.
pub(crate) fn long_to_double(x: i64) -> f64 {
    x.to_string().parse().unwrap_or(0.0)
}

/// A text's UTF-16 units, as a Kotlin `String` holds them.
pub(crate) fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Units back into text. Half of a pair cut in two, which a Kotlin `String` holds and a Rust one cannot, is `?`: what
/// the JVM writes for it to a file.
pub(crate) fn text_of(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('?')).collect()
}

/// `String.take(n)`: the first `n` UTF-16 units.
pub(crate) fn take(text: &str, n: usize) -> String {
    let all = units(text);
    if all.len() <= n { text.to_string() } else { text_of(&all[..n]) }
}

/// `String.takeLast(n)`: the last `n` UTF-16 units.
pub(crate) fn take_last(text: &str, n: usize) -> String {
    let all = units(text);
    if all.len() <= n { text.to_string() } else { text_of(&all[all.len() - n..]) }
}
