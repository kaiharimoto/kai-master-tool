//! What Ai's runs used on this device, by connection (`AiUsageTools.usageLines`): an API's dollars at list prices, and a
//! plan's use as the app counted it, said as the estimate it is. It is read from the runs kept, away from the window.

use neue_core::ai::trace::run_trace::{self, RunTrace};
use neue_core::ai::usage::{plan_usage, spend};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_profile::DataRoot;

use crate::library;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// How many days of runs are read: a week, whatever hour it is.
const DAYS: usize = 8;

/// What the runs used, as it was last read.
#[derive(Default)]
pub struct Usage {
    /// The connections it was read for; none until it has been asked.
    of: Option<Vec<AiConnection>>,
    lines: Vec<String>,
    work: Option<Work<Vec<String>>>,
}

impl Held for Usage {
    fn make(_: &App) -> Self {
        Usage::default()
    }
}

impl Usage {
    /// Each connection's use in a line or two; empty while it is being read.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

/// Said of runs that are counted as a plan's because no key was named: a guess, which it is called.
const TAKEN_FOR: &str = "No API key was named for these, so they are taken for a plan's. A sign-in that is billed by use would look the same here.";

/// What ran in `provider`'s command-line app, in lines, and whether each stands under the one before: what a plan is taken to cover, and what an API
/// key paid for. Where a key paid for all of the week's, nothing is said of a plan that nobody may have.
pub(crate) fn of_a_plans_app(name: &str, traces: &[RunTrace], now: i64, provider: &str) -> Vec<(bool, String)> {
    let (plan, paid) = (spend::plan(traces, now, provider), spend::by_key(traces, now, provider));
    let mut out = Vec::new();
    if plan.week.runs > 0 || paid.is_none() {
        out.push((false, format!("{name} (a plan): {}", plan_usage::NONE_WORDS)));
        out.push((true, spend::plan_words(&plan)));
    }
    if plan.week.runs > 0 {
        out.push((true, TAKEN_FOR.to_string()));
    }
    if let Some(paid) = paid {
        out.push((false, format!("{name}, paid by an API key: {}", spend::words(&paid.week, "this week"))));
        out.push((true, format!("Today: {}", spend::words(&paid.day, "in the last 24 hours"))));
    }
    out
}

/// `usageLines`.
fn lines(traces: &[RunTrace], now: i64, connections: &[AiConnection]) -> Vec<String> {
    if connections.is_empty() {
        return vec!["No connection is set up.".to_string()];
    }
    let mut out = Vec::new();
    for c in connections {
        let model = (!kotlin::is_blank(&c.model)).then_some(c.model.as_str());
        let name = if kotlin::is_blank(&c.label) {
            model.map_or_else(|| c.provider.clone(), |model| format!("{} \u{b7} {model}", c.provider))
        } else {
            c.label.clone()
        };
        if spend::is_plan(&c.provider) {
            out.extend(of_a_plans_app(&name, traces, now, &c.provider).into_iter().map(|(_, line)| line));
        } else {
            let spent = spend::api(traces, now, &c.provider, model);
            out.push(format!("{name}: {}", spend::words(&spent.week, "this week")));
            out.push(format!("Today: {}", spend::words(&spent.day, "in the last 24 hours")));
        }
    }
    for (name, spent) in spend::others(traces, now, connections) {
        out.push(format!("{name}: {}", spend::words(&spent.week, "this week")));
        out.push(format!("Today: {}", spend::words(&spent.day, "in the last 24 hours")));
    }
    out.push("Spend is never refunded: Undo takes back writes, not what a run used.".to_string());
    out
}

/// The runs of the last days kept here, oldest first; a day that cannot be read is left out.
fn kept(root: &DataRoot) -> Vec<RunTrace> {
    let folder = format!("ai/{}", run_trace::FOLDER);
    let mut days = root.list(&folder).unwrap_or_default();
    days.retain(|name| name.strip_suffix(".jsonl").is_some());
    days.sort();
    let last = days.split_off(days.len().saturating_sub(DAYS));
    let read = |name: &String| String::from_utf8(root.read(&format!("{folder}/{name}")).ok()?).ok();
    last.iter().filter_map(read).flat_map(|text| run_trace::read(&text)).collect()
}

/// `AiTraces.of(session)`: the runs of the conversation called `session` that began at `since` or after, oldest first. Only the
/// lines that name it are read.
pub(super) fn of(root: &DataRoot, session: &str, since: i64) -> Vec<RunTrace> {
    let folder = format!("ai/{}", run_trace::FOLDER);
    let mut days = root.list(&folder).unwrap_or_default();
    days.retain(|name| name.strip_suffix(".jsonl").is_some());
    days.sort();
    // The app may have been open for longer than a day or two, and its list is of the newest.
    let last = days.split_off(days.len().saturating_sub(2));
    let read = |name: &String| String::from_utf8(root.read(&format!("{folder}/{name}")).ok()?).ok();
    let named = |text: String| text.lines().filter(|line| line.contains(session)).collect::<Vec<_>>().join("\n");
    let runs = last.iter().filter_map(read).map(named).flat_map(|text| run_trace::read(&text));
    runs.filter(|run| run.session == session && run.started >= since).collect()
}

/// To be read again the next time it is on show.
pub fn forget(app: &mut App) {
    app.with(|usage: &mut Usage, _| usage.of = None);
}

/// It is on show: read when it has not been, or when the connections are others. Whether there is more to show.
pub fn settle(app: &mut App) -> bool {
    app.with(|usage: &mut Usage, app| {
        let connections = &app.settings().ai.connections;
        if usage.of.as_ref() != Some(connections) {
            usage.of = Some(connections.clone());
            let (root, connections, now) = (app.folder.clone(), connections.clone(), library::now());
            let work = Work::begin("Ai's usage", app.waker.clone(), move |_, tell| {
                tell.say(lines(&root.as_ref().map(kept).unwrap_or_default(), now, &connections));
            });
            usage.work = work.map_err(|why| usage.lines = vec![why]).ok();
        }
        let mut heard = false;
        while let Some(came) = usage.work.as_ref().and_then(Work::next) {
            match came {
                Came::Found(lines) => usage.lines = lines,
                Came::Died(why) => usage.lines = vec![format!("What the runs used could not be read: {why}")],
                Came::Over => usage.work = None,
            }
            heard = true;
        }
        heard
    })
}
