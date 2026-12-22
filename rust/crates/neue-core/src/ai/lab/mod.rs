//! `core/ai/lab`: the harness lab (R6.4b), Ai's own harness improved by measured A/B trials: an arm of a trial as data
//! ([`harness_variant`]), the prompt, the tools, the history and the wire it changes ([`lab_prompt`], [`lab_tools`],
//! [`lab_history`], [`lab_wire`]), the trial and what is kept of it ([`lab_trial`], [`lab_snapshot`], [`lab_log`],
//! [`guide_measures`]), what a run may spend ([`lab_budget`]), what it is asked and handed ([`lab_briefs`],
//! [`lab_facts`], [`lab_start`]), who judges it and how it is read ([`lab_judge`], [`lab_pick_page`], [`lab_reading`]),
//! and the operator's door ([`lab_desk`]).
//!
//! What reads or writes the guide's book waits for the book itself (`core/ai/report/book`, R6.2): `LabBook`, `LabVerify`,
//! `LabStart.own`, `LabJudge.text` and `brief`, and `GuideMeasures.of`.
//!
//! Parity lane: `harness-lab`.

pub mod guide_measures;
pub mod harness_variant;
pub mod lab_briefs;
pub mod lab_budget;
pub mod lab_desk;
pub mod lab_facts;
pub mod lab_history;
pub mod lab_judge;
pub mod lab_log;
pub mod lab_pick_page;
pub mod lab_prompt;
pub mod lab_reading;
pub mod lab_snapshot;
pub mod lab_start;
pub mod lab_tools;
pub mod lab_trial;
pub mod lab_wire;

/// A list joined as Kotlin's `joinToString()` joins it.
pub(crate) fn joined<S: AsRef<str>>(list: &[S]) -> String {
    list.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(", ")
}

/// Each value once, where it was first.
pub(crate) fn distinct<'a>(list: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for one in list {
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}
