//! `core/ai/swarm/measure/ThreeWay.kt`: three writers on one piece of work, apart, judged in one brief under labels code
//! shuffles, their names withheld. Switched off in the app Kotlin ships ([`ENABLED`]).
//!
//! Parity lane: `swarm-measure`.

use crate::ai::playbook::playbook_search;
use crate::ai::swarm::keep::draft::{self, Draft};
use crate::ai::swarm::keep::keeper_verdict;
use crate::ai::{distinct, tool_spec};
use crate::json::Object;
use crate::kotlin;

/// `ThreeWay.ENABLED`: off.
pub const ENABLED: bool = false;
/// `ThreeWay.SHARE`: the share of the field past which a matchup is worth three writers.
pub const SHARE: f64 = 0.10;
/// `ThreeWay.LABELS`.
pub const LABELS: [&str; 3] = ["A", "B", "C"];

/// `ThreeWay.wanted(mark, matchupShare, heldBySingle, enabled)`.
#[must_use]
pub fn wanted(mark: Option<&str>, matchup_share: Option<f64>, held_by_single: bool, enabled: bool) -> bool {
    let marked = matches!(mark, Some("DEEPER" | "PRIORITY"));
    enabled && (marked || matchup_share.is_some_and(|s| s > SHARE) || held_by_single)
}

/// `ThreeWay.labelled(drafts, seed)`: the first three, labelled in an order the seed shuffles.
#[must_use]
pub fn labelled(drafts: &[Draft], seed: i64) -> Vec<(&'static str, &Draft)> {
    let mut s = u64::from_ne_bytes(if seed == 0 { 1 } else { seed }.to_ne_bytes());
    let mut order: Vec<&Draft> = drafts.iter().take(LABELS.len()).collect();
    for i in (0..order.len()).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let among = u64::try_from(i + 1).unwrap_or(1);
        order.swap(i, usize::try_from((s >> 1) % among).unwrap_or(0));
    }
    LABELS.into_iter().zip(order).collect()
}

/// `ThreeWay.brief(labelled, unitBrief)`: each by its label, its writer never named.
#[must_use]
pub fn brief(labelled: &[(&str, &Draft)], unit_brief: &str) -> String {
    let mut out = format!(
        "# Three drafts of one piece of work\nThe unit's job (the app's words): {unit_brief}\nThree writers drafted it apart; their names are withheld. Pick the one to keep, or none.\n\n"
    );
    for (label, d) in labelled {
        out.push_str(&format!("## Draft {label}\n"));
        for p in d.after() {
            out.push_str(&playbook_search::render(&p, false));
            out.push_str("\n\n");
        }
        let ran: Vec<String> =
            d.runs.iter().map(|r| format!("{} {}", r.reference(), if r.ok { "passed" } else { "failed" })).collect();
        out.push_str(&format!("Runs: {}\n\n", if ran.is_empty() { "none".to_string() } else { ran.join(", ") }));
    }
    out.push_str(&format!("Answer with one call of {}, naming the draft as `pick`.\n", keeper_verdict::TOOL));
    out
}

/// `ThreeWay.pick(call, labelled)`: a label shown, `NONE`, or nothing, which is a Hold.
#[must_use]
pub fn pick(call: Option<&Object>, labelled: &[(&str, &Draft)]) -> Option<String> {
    let p = kotlin::uppercase(kotlin::trim(tool_spec::string(call?, "pick")?));
    (p == "NONE" || labelled.iter().any(|(label, _)| *label == p)).then_some(p)
}

/// `ThreeWay.apart(drafts)`: whether no writer saw another's: no draft read another's ids, and each is its own unit.
#[must_use]
pub fn apart(drafts: &[&Draft]) -> bool {
    let own = |d: &Draft, id: &String| *id == d.id || d.ops.iter().any(|op| *id == draft::item(&op.id));
    distinct(drafts.iter().map(|d| d.unit.as_str())).len() == drafts.len()
        && drafts.iter().enumerate().all(|(i, d)| {
            drafts.iter().enumerate().filter(|(j, _)| *j != i).all(|(_, other)| !d.read.iter().any(|r| own(other, r)))
        })
}
