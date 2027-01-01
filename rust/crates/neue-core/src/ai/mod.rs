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
//! R6.4a ports what Ai learns of a deck: the playbook ([`playbook`]), its proposals and how they fared ([`proposals`]),
//! what is known of a deck, item by item, and what keeps it compact ([`brain`]), Ai's own code and what admits it
//! ([`code`]), its stated chances and their score ([`predict`]), the person's one-tap word on its work ([`feedback`]),
//! its skills ([`skills`]), and where its rulings come from ([`rules`]). R6.4b ports how it studies: a course
//! ([`course`]), the exam ([`exam`]) and the harness lab ([`lab`]).
//!
//! Each borrows the least of the rest of `core/ai` it needs, said where it is: a fact-check's stored shape ([`check`]),
//! the names a picture's words are matched to ([`vision`]), and the constants the catalogue names.

pub mod advisor;
pub mod agent_loop;
pub mod ai_demo;
pub mod ai_modes;
pub mod ai_settings;
pub mod ai_tools;
pub mod asked;
pub mod asked_first;
pub mod avatar;
pub mod better;
pub mod blind_work;
pub mod brain;
pub mod brain_tools;
pub mod calc;
pub mod card_words;
pub mod chat;
pub mod check;
pub mod chessy;
pub mod claude_tools;
pub mod cli;
pub mod code;
pub mod compaction;
pub mod context_windows;
pub mod course;
pub mod course_tools;
pub mod crew;
pub mod crew_tools;
pub mod deck_learning;
pub mod drafts;
pub mod eval;
pub mod evidence;
pub mod exam;
pub mod feedback;
pub mod fx_tools;
pub mod goal;
pub mod goal_tools;
pub mod held;
pub mod helping;
pub mod kept_numbers;
pub mod lab;
pub mod latest_writes;
pub mod learn_tools;
pub mod library;
pub mod lint;
pub mod mapper_tools;
pub mod mcp;
pub mod memory;
pub mod meta;
pub mod operator;
pub mod operator_words;
pub mod playbook;
pub mod predict;
pub mod prompt;
pub mod proposals;
pub mod providers;
pub mod question_tools;
pub mod questions;
pub mod queued;
pub mod remote;
pub mod report;
pub mod rules;
pub mod schedule_tools;
pub mod seminar;
pub mod seminar_tools;
pub mod shootout_tools;
pub mod siding_judge;
pub mod skills;
pub mod style;
pub mod swarm;
pub mod text;
pub mod tool_spec;
pub mod tool_tiers;
pub mod trace;
pub mod train_tools;
pub mod tune_intensity;
pub mod unanswered;
pub mod unsent;
pub mod usage;
pub mod usage_tools;
pub mod video;
pub mod vision;
pub mod voice;
pub mod web;
pub mod wire;
pub mod withheld;
pub mod work_notice;

use crate::kotlin;

/// `Double.toLong()`: towards zero, saturating, a NaN 0.
pub(crate) fn double_to_long(x: f64) -> i64 {
    if x.is_nan() {
        0
    } else if x >= 9_223_372_036_854_775_807.0 {
        i64::MAX
    } else if x <= -9_223_372_036_854_775_808.0 {
        i64::MIN
    } else {
        kotlin::round_to_long(x.trunc())
    }
}

/// `Double.toInt()`: towards zero, saturating, a NaN 0.
pub(crate) fn double_to_int(x: f64) -> i32 {
    long_to_int(double_to_long(x))
}

/// `Double.roundToInt()`: a half up, saturating.
pub(crate) fn round_to_int(x: f64) -> i32 {
    long_to_int(kotlin::round_to_long(x))
}

fn long_to_int(n: i64) -> i32 {
    i32::try_from(n).unwrap_or(if n > 0 { i32::MAX } else { i32::MIN })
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

/// `distinctBy`: the first of each key, in order.
pub(crate) fn distinct_by<T, K: PartialEq>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen: Vec<K> = Vec::new();
    let mut out = Vec::new();
    for item in items {
        let k = key(&item);
        if !seen.contains(&k) {
            seen.push(k);
            out.push(item);
        }
    }
    out
}

/// `distinct()`, and `toSet()` in the order a `LinkedHashSet` keeps.
pub(crate) fn distinct<T: PartialEq + Clone>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    distinct_by(items, Clone::clone)
}

/// A count as a double.
pub(crate) fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// `maxByOrNull`: the first of the greatest.
pub(crate) fn first_max<T, K: PartialOrd>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Option<T> {
    items.into_iter().fold(None, |best, item| match best {
        Some(b) if key(&item) <= key(&b) => Some(b),
        _ => Some(item),
    })
}

/// `minByOrNull`: the first of the least.
pub(crate) fn first_min<T, K: PartialOrd>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Option<T> {
    items.into_iter().fold(None, |best, item| match best {
        Some(b) if key(&item) >= key(&b) => Some(b),
        _ => Some(item),
    })
}

/// The app's own sixty-four bit FNV-1a, over a text's UTF-16 units: a guide entry's id, a line's seed, a package's.
pub(crate) fn fnv(text: &str) -> i64 {
    units(text).iter().fold(-0x340d_631b_7bdd_dcdb, |h: i64, c| (h ^ i64::from(*c)).wrapping_mul(0x100_0000_01b3))
}

/// `split(' ')` with its blank pieces left out, as every reading of a name does.
pub(crate) fn spaced(text: &str) -> impl Iterator<Item = &str> {
    kotlin::split(text, ' ').filter(|w| !kotlin::is_blank(w))
}
