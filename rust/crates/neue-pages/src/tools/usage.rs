//! What Ai's runs used (`ai/AiUsageTools.kt`): each connection's spend in a line or two, from the runs' own traces on this
//! device. The budget of a crew the conversation leads is said with the crews (R6.7d).

use neue_core::ai::trace::run_trace::{self as traces, RunTrace};
use neue_core::ai::usage::{plan_usage, spend};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_profile::DataRoot;

use super::{Answer, Desk, Group, Reply, away};
use crate::library::now;

/// The tool for what the runs used.
pub(super) struct Usage;

/// How many days of traces are read.
const DAYS: usize = 8;

impl Group for Usage {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, _: &Object) -> Option<Reply> {
        if name != "usage_status" {
            return None;
        }
        let (root, connections) = (desk.app.folder.clone(), desk.prefs().connections.clone());
        Some(away(desk.app, "usage", move || {
            let runs = root.as_ref().map(read).unwrap_or_default();
            Answer::ok(lines(&runs, now(), &connections).join("\n"), "Read what the runs used")
        }))
    }
}

/// `AiTraces.read(days)`: the runs of the last days there are, the oldest first; a day that does not read is passed by.
fn read(root: &DataRoot) -> Vec<RunTrace> {
    let folder = format!("ai/{}", traces::FOLDER);
    let mut days = root.list(&folder).unwrap_or_default();
    days.retain(|name| name.strip_suffix(".jsonl").is_some());
    days.sort_by(|a, b| kotlin::compare(a, b));
    let last = days.iter().skip(days.len().saturating_sub(DAYS));
    let text = |day: &String| String::from_utf8(root.read(&format!("{folder}/{day}")).ok()?).ok();
    last.filter_map(text).flat_map(|text| traces::read(&text)).collect()
}

/// `usageLines(traces, now, connections)`.
fn lines(runs: &[RunTrace], at: i64, connections: &[AiConnection]) -> Vec<String> {
    if connections.is_empty() {
        return vec!["No connection is set up.".into()];
    }
    let mut out = Vec::new();
    for c in connections {
        let model = Some(c.model.as_str()).filter(|m| !kotlin::is_blank(m));
        let name = if kotlin::is_blank(&c.label) {
            model.map_or_else(|| c.provider.clone(), |m| format!("{} \u{b7} {m}", c.provider))
        } else {
            c.label.clone()
        };
        if spend::is_plan(&c.provider) {
            out.push(format!("{name} (a plan): {}", plan_usage::NONE_WORDS));
            out.push(format!("  {}", spend::plan_words(&spend::plan(runs, at, &c.provider))));
        } else {
            let used = spend::api(runs, at, &c.provider, model);
            out.push(format!("{name}: {}", spend::words(&used.week, "this week")));
            out.push(format!("  Today: {}", spend::words(&used.day, "in the last 24 hours")));
        }
    }
    out.push("Spend is never refunded: Undo takes back writes, not what a run used.".into());
    out
}
