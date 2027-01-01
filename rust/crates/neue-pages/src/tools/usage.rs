//! What Ai's runs used, by connection, read from this device's traces (`AiUsageTools`): an API's dollars at list prices, a plan's
//! use as the app counted it, said as an estimate. The conversation's swarm says its budget beside them.

use neue_core::ai::trace::run_trace::{self, RunTrace};
use neue_core::ai::usage::{plan_usage, spend};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;

use super::{Answer, Desk, Group, Reply, files};
use crate::library::now;
use crate::shell::App;

/// `usage_status`.
pub(super) struct Usage;

impl Group for Usage {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, _: &Object) -> Option<Reply> {
        if name != "usage_status" {
            return None;
        }
        let mut said = usage_lines(&traces(desk.app, 8), now(), &desk.prefs().connections);
        if let Some(session) = &desk.talk.session {
            said.extend(crate::ai::crews::budget_lines(desk.app, &session.id));
        }
        Some(Answer::ok(said.join("\n"), "Read what the runs used").into())
    }
}

/// `AiTraces.read(days)`: the runs of the last days there are.
fn traces(app: &App, days: usize) -> Vec<RunTrace> {
    let Some(root) = &app.folder else { return Vec::new() };
    let mut names = root.list(&format!("ai/{}", run_trace::FOLDER)).unwrap_or_default();
    names.retain(|name| name.strip_suffix(".jsonl").is_some());
    names.sort();
    let last = names.len().saturating_sub(days);
    let read = |name: &String| files::read(app, &format!("{}/{name}", run_trace::FOLDER));
    names[last..].iter().filter_map(read).flat_map(|text| run_trace::read(&text)).collect()
}

/// `usageLines(traces, now, connections)`.
fn usage_lines(traces: &[RunTrace], now: i64, connections: &[AiConnection]) -> Vec<String> {
    if connections.is_empty() {
        return vec!["No connection is set up.".into()];
    }
    let mut out = Vec::new();
    for c in connections {
        let model = Some(c.model.as_str()).filter(|m| !kotlin::is_blank(m));
        let name = if kotlin::is_blank(&c.label) {
            c.provider.clone() + &model.map(|m| format!(" \u{b7} {m}")).unwrap_or_default()
        } else {
            c.label.clone()
        };
        if spend::is_plan(&c.provider) {
            out.push(format!("{name} (a plan): {}", plan_usage::NONE_WORDS));
            out.push(format!("  {}", spend::plan_words(&spend::plan(traces, now, &c.provider))));
            if let Some(paid) = spend::by_key(traces, now, &c.provider) {
                out.push(format!("{name}, paid by an API key: {}", spend::words(&paid.week, "this week")));
                out.push(format!("  Today: {}", spend::words(&paid.day, "in the last 24 hours")));
            }
        } else {
            let s = spend::api(traces, now, &c.provider, model);
            out.push(format!("{name}: {}", spend::words(&s.week, "this week")));
            out.push(format!("  Today: {}", spend::words(&s.day, "in the last 24 hours")));
        }
    }
    for (name, spent) in spend::others(traces, now, connections) {
        out.push(format!("{name}: {}", spend::words(&spent.week, "this week")));
        out.push(format!("  Today: {}", spend::words(&spent.day, "in the last 24 hours")));
    }
    out.push("Spend is never refunded: Undo takes back writes, not what a run used.".into());
    out
}
