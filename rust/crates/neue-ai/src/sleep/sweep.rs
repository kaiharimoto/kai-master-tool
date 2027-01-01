//! Sleep with Ai (`sleepWithAi`, `sweep`): a light sleep first, then the sweep's model shown one cluster of near-duplicates or
//! one label of the guide a call, offered `sleep_propose` alone — no tool that writes, no check, no advisor — within its
//! minutes. Its proposals are held to the same gate on the same frozen probes; what the minutes did not reach is said.
//! Nothing is written but the record. On the desk it runs as a task of its own crew, seen and stoppable.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::crews::hosted::Stopped;
use neue_core::ai::agent_loop::{Thrown, ToolRunner};
use neue_core::ai::blind_work;
use neue_core::ai::brain::sleep::sleep::{self, COOL, PROPOSED, STANDARD, SleepOp, SleepRecord};
use neue_core::ai::brain::sleep::{sleep_brief, sleep_gate, sleep_ops, sleep_probes, sleep_profile};
use neue_core::ai::chat::{MODE_SLEEP, ToolResult, ToolUse, Usage};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_form::MAX_MINUTES;
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::usage::spend;
use neue_core::json::Object;
use neue_core::stored::generated::{AiConnection, SleepProfile};
use neue_net::live::Stop;

use super::{NO_CONNECTION, STOPPED, Sleep, UNREAD};
use crate::asking::{Asker, Asking, answer};
use crate::crews::hosted::Task;
use crate::helper::bare;

/// The one proposal an ask may make.
#[derive(Default)]
struct Proposal {
    asked: bool,
    got: Option<Object>,
}

/// What answers the sweep's calls: the proposal noted once, and nothing else done.
#[derive(Clone, Default)]
struct Proposing(Arc<Mutex<Proposal>>);

impl Proposing {
    fn held(&self) -> MutexGuard<'_, Proposal> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ToolRunner for Proposing {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut ask = self.held();
        Ok(if !ask.asked {
            answer(call, "Not now.", true)
        } else if bare(&call.name) == sleep_brief::TOOL && ask.got.is_none() {
            ask.got = Some(call.input.clone());
            answer(call, "Noted for the person's review.", false)
        } else {
            answer(call, &format!("One proposal a call, with {} alone.", sleep_brief::TOOL), true)
        })
    }
}

/// How a sleep asks: its connection at its list price, its profile, and how long it may.
#[derive(Clone)]
pub(super) struct Terms {
    pub connection: AiConnection,
    pub profile: SleepProfile,
    pub minutes: i32,
}

impl Terms {
    pub fn price(&self) -> Option<&'static Price> {
        let on = &self.connection;
        prices::of_connection(&on.provider, on.base_url.as_deref(), &on.model)
    }

    /// What one answer that `used` so much cost: by the maker's own word, else by the list; nothing where neither is known, and nothing on a
    /// plan, whose app says what it would have been.
    pub fn cost(&self, used: &Usage) -> f64 {
        if spend::is_plan(&self.connection.provider) {
            return 0.0;
        }
        used.cost_usd.or_else(|| self.price().map(|p| prices::cost(p, used))).unwrap_or(0.0)
    }

    /// Whether what it cost, `spent` in all, is not known.
    pub fn unknown(&self, spent: f64) -> bool {
        self.price().is_none() && spent <= 0.0
    }

    /// Whether `spent` has reached the profile's cap.
    pub fn capped(&self, spent: f64) -> bool {
        sleep_profile::cap_reached(&self.profile, spent)
    }
}

impl Sleep {
    /// `sleepWithAi(deck, minutes, profile)`. Its proposals become changes the person keeps one by one.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    pub fn with_ai(
        &self,
        deck: &str,
        minutes: i32,
        profile: &SleepProfile,
        stop: &Stop,
    ) -> Result<SleepRecord, String> {
        let terms = self.terms(minutes, profile, "Sleep with Ai")?;
        let _job = self.job(deck, true)?;
        self.with_ai_now(deck, &terms, stop)
    }

    /// What it would ask on: never where the model can read this computer's disk, which the frozen probes are on, and a cap
    /// needs a price.
    pub(super) fn terms(&self, minutes: i32, profile: &SleepProfile, what: &str) -> Result<Terms, String> {
        let connection = self.connection(profile).ok_or(NO_CONNECTION)?;
        if let Some(why) = blind_work::refusal(Some(&connection.provider), what) {
            return Err(why);
        }
        let terms = Terms { connection, profile: profile.clone(), minutes };
        match sleep_profile::refusal(profile, terms.price().is_some()) {
            Some(why) => Err(why.to_string()),
            None => Ok(terms),
        }
    }

    pub(super) fn with_ai_now(&self, deck: &str, terms: &Terms, stop: &Stop) -> Result<SleepRecord, String> {
        // Stopped before it had begun, it leaves nothing; stopped later, the light one that comes first stands.
        Self::on(stop)?;
        let light = self.light_now(deck)?;
        Self::on(stop)?;
        let brief = format!("Sleep {}: Ai tidies this deck's brain for your review", light.n);
        let (own, of) = (terms.clone(), light.clone());
        let record = self.as_a_task((deck, light.n), &brief, move |sleep, stop| sleep.sweep(&of, &own, stop), stop)?;
        self.keep(&record)?;
        Ok(record)
    }

    /// `work` as the sleep's own task on the desk, seen in its crew's block and ended by its Stop; elsewhere where it stands.
    pub(super) fn as_a_task(
        &self,
        (deck, n): (&str, i32),
        brief: &str,
        work: impl FnOnce(&Self, &Stop) -> Result<SleepRecord, String> + Send + 'static,
        stop: &Stop,
    ) -> Result<SleepRecord, String> {
        if !self.0.here {
            return work(self, stop);
        }
        let (conversation, own) = (format!("sleep-{deck}-{n}"), self.clone());
        let work = move |task: &Task| {
            work(&own, &task.stop).and_then(|record| sleep::write_record(&record).map_err(|why| why.to_string()))
        };
        let said = self.0.crews.code_task((&conversation, None), (&agent_role::sleeper(), brief), work, stop)?;
        sleep::read_record(Some(&said)).ok_or_else(|| "The sleep's record could not be read.".to_string())
    }

    /// `connection`'s model, ready to be asked with `tools` and no others.
    pub(super) fn asker<'a>(
        &'a self,
        connection: &'a AiConnection,
        tools: Vec<ToolSpec>,
        runner: &(impl ToolRunner + Clone + Send + Sync + 'static),
        stop: &'a Stop,
    ) -> Result<Asker<'a>, String> {
        let cannot = "The app could not open the sleep's tool to the command-line app.";
        Asker::new(&self.0.crews, connection, (tools, runner), cannot, stop)
    }

    fn sweep(&self, light: &SleepRecord, terms: &Terms, stop: &Stop) -> Result<SleepRecord, String> {
        let runner = Proposing::default();
        let mut model = self.asker(&terms.connection, vec![sleep_brief::SPEC.clone()], &runner, stop)?;
        let sight = self.sight(&light.deck).ok_or(UNREAD)?;
        let read = |v: &_| sight.read(v);
        let (view, _) = read(&sight.view);
        let limit = self.limit(terms.minutes.clamp(1, MAX_MINUTES));
        // A part the profile leaves out is neither shown nor counted as not reached.
        let clusters = if terms.profile.merges { sleep_brief::clusters(&view) } else { Vec::new() };
        let labels = if terms.profile.distils { sleep_brief::labels(&view) } else { Vec::new() };
        let total = clusters.len() + labels.len();
        let trace = format!("sleep-{}-{}", light.deck, light.n);
        let (mut shown, mut spent) = (0, 0.0);
        let mut proposed: Vec<SleepOp> = Vec::new();
        let mut n = light.ops.iter().map(|o| o.n).max().unwrap_or(0).wrapping_add(1);
        let mut ask = |brief: &str, spent: &mut f64| -> Result<Option<Object>, String> {
            *runner.held() = Proposal { asked: true, got: None };
            let of = Asking {
                mode: MODE_SLEEP,
                system: sleep_brief::SYSTEM,
                user: brief,
                tools: vec![sleep_brief::SPEC.clone()],
                effort: &terms.profile.effort,
                steps: 3,
                trace: &trace,
            };
            let came = model.ask(of, &mut runner.clone()).map_err(|Stopped| STOPPED)?;
            *spent += terms.cost(&came.used);
            Ok(runner.held().got.clone())
        };
        // The cap at list prices, looked at before each ask: a sleep stops at the first past it, and what is left is said.
        let over = |spent: f64| limit.over() || terms.capped(spent);
        for group in &clusters {
            if over(spent) {
                break;
            }
            shown += 1;
            let said = ask(&sleep_brief::cluster(&view, group), &mut spent)?;
            if let Some(op) = said.and_then(|input| sleep_brief::read(&input, group, n)) {
                proposed.push(op);
                n = n.wrapping_add(1);
            }
        }
        for (label, entries) in &labels {
            if over(spent) {
                break;
            }
            shown += 1;
            let said = ask(&sleep_brief::label(label, entries), &mut spent)?;
            if let Some(op) = said.and_then(|input| sleep_brief::read_distil(&input, entries, n)) {
                proposed.push(op);
                n = n.wrapping_add(1);
            }
        }
        // Held to the gate on the probes frozen before any of it, beside the code's own that passed.
        let (mut ordered, mut ops): (Vec<SleepOp>, Vec<SleepOp>) =
            light.ops.iter().cloned().partition(|o| o.status == PROPOSED);
        ordered.extend(proposed);
        // Cools last: when changes clash the gate refuses the last first, and cooling is worth least.
        ordered.sort_by_key(|o| o.kind == COOL);
        let judged = sleep_gate::judge(&view, &ordered, &light.probes, light.n, &read);
        let passing = judged.iter().filter(|o| o.status == PROPOSED);
        let kept = passing.cloned().collect::<Vec<_>>();
        let after = kept.iter().try_fold(view, |v, op| sleep_ops::apply(&v, op, light.n, 0))?;
        let (after, items) = read(&after);
        ops.extend(judged);
        ops.sort_by_key(|o| o.n);
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        Ok(SleepRecord {
            level: STANDARD.to_string(),
            ops,
            after: sleep_probes::score(&after, &items, &light.probes),
            spent,
            cost_unknown: terms.unknown(spent),
            ai_shown: count(shown),
            not_reached: count(total - shown),
            ..light.clone()
        })
    }
}
