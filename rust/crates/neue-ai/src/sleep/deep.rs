//! A Deep sleep (`AiSleepDeep.kt`): Sleep with Ai first, then the answer probes on both sides — the brain as it was, and with
//! the changeset applied — each ask one message of its side's own brain. In a batch at half price where the connection has
//! batches (the record keeps the batch's id, and the sleep is resumed by it after a restart); else asked one at a time, a
//! plan's app through a tool server of its own that serves nothing. The paired reading decides what is said of it.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::awake::{Limit, of_minutes};
use crate::crews::hosted::Stopped;
use neue_core::ai::agent_loop::{Thrown, ToolRunner};
use neue_core::ai::blind_work;
use neue_core::ai::brain::sleep::sleep::{DEEP, PROPOSED, SleepRecord};
use neue_core::ai::brain::sleep::sleep_answers::{self, AFTER, ASKS, Asked, BEFORE, Question};
use neue_core::ai::brain::sleep::sleep_ops;
use neue_core::ai::chat::{MODE_SLEEP, ToolResult, ToolUse, Usage};
use neue_core::ai::providers::prices;
use neue_core::stored::generated::SleepProfile;
use neue_net::live::Stop;

use super::sweep::Terms;
use super::{NO_CONNECTION, STOPPED, Sleep, UNREAD};
use crate::asking::{Asking, answer};

/// Each ask's answer by its key, none when it errored, expired or was not reached; and what it used.
pub type Answers = BTreeMap<String, (Option<String>, Usage)>;

/// How long asks that came to nothing are asked again.
const AGAIN: Duration = Duration::from_mins(10);

/// No tools: whatever is called.
#[derive(Clone)]
struct NoTools;

impl ToolRunner for NoTools {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        Ok(answer(call, "No tools here.", true))
    }
}

/// Every ask of a sleep's probes, its key and its message, and the questions.
struct Probed {
    asks: Vec<(String, String)>,
    questions: Vec<Question>,
}

fn place(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX)
}

impl Sleep {
    /// `sleepDeep(deck, minutes, profile)`.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    pub fn deep(&self, deck: &str, minutes: i32, profile: &SleepProfile, stop: &Stop) -> Result<SleepRecord, String> {
        let terms = self.terms(minutes, profile, "A Deep sleep")?;
        let _job = self.job(deck, true)?;
        // The profile's cap is the sweep's first; the probes have what is left of it.
        let standard = self.with_ai_now(deck, &terms, stop)?;
        let Probed { asks, questions } = self.probe_asks(&standard)?;
        let batches = self.0.home.batches(&terms.connection, stop);
        let estimate = sleep_answers::estimate(questions.len(), terms.price(), batches.is_some());
        let spent = standard.spent;
        let mut record = SleepRecord { level: DEEP.to_string(), questions, estimate, ..standard };
        // A batch whose estimate is past what is left is not sent: they are asked one at a time instead, stopping at the cap.
        let left = (profile.dollars > 0.0).then_some(profile.dollars - spent);
        let fits = left.is_none_or(|left| estimate.is_some_and(|e| e <= left));
        if let Some(batches) = batches.filter(|_| fits) {
            record.batch = batches.create(&terms.connection.model, sleep_answers::SYSTEM, &asks)?;
            self.keep(&record)?;
            return Ok(record);
        }
        // Asked as the sleep's own task: seen in the crew's block and ended by its Stop, like the sweep before it.
        let brief = format!("Sleep {}, Deep: the answer probes asked, before and after", record.n);
        let (of, own) = (record.clone(), terms.clone());
        let work = move |sleep: &Self, stop: &Stop| {
            let limit = Limit::begin(of_minutes(own.minutes.max(1)));
            let answered = sleep.ask_inline(&own, &asks, &limit, of.spent, stop)?;
            sleep.finish(&of, &answered, false, &own, stop)
        };
        self.as_a_task((deck, record.n), &brief, work, stop)
    }

    /// `sleepResume(deck)`: a Deep sleep waiting for its batch looked at again, on opening the brain or after a restart:
    /// finished when the batch has ended, an ask that errored or expired asked once more, and still waiting otherwise.
    ///
    /// # Errors
    ///
    /// The batch has ended and could not be read, or what it left could not be asked.
    pub fn resume(&self, deck: &str, stop: &Stop) -> Result<Option<SleepRecord>, String> {
        let Some(record) = self.sleeps(deck).into_iter().next() else { return Ok(None) };
        if record.level != DEEP || record.batch.is_empty() || record.answers.is_some() {
            return Ok(Some(record));
        }
        let profile = self.0.app.prefs().sleep;
        // Sleep's own connection, which the batch was made on, never the panel's.
        let Some(connection) = self.connection(&profile) else { return Ok(Some(record)) };
        let Some(batches) = self.0.home.batches(&connection, stop) else { return Ok(Some(record)) };
        if !batches.ended(&record.batch).unwrap_or(false) {
            return Ok(Some(record));
        }
        // One hand finishes it: a brain opened twice would ask what the batch left out twice, and pay twice. Kotlin does.
        let Ok(_job) = self.job(deck, false) else { return Ok(Some(record)) };
        let Some(record) = self.sleeps(deck).into_iter().find(|r| r.n == record.n) else { return Ok(None) };
        if record.answers.is_some() {
            return Ok(Some(record));
        }
        let got = batches.results(&record.batch)?;
        let terms = Terms { connection, minutes: profile.minutes, profile };
        self.finish(&record, &got, true, &terms, stop).map(Some)
    }

    /// `probeAsks(deck, r)`: every ask, each side from its own brain; and the questions, frozen.
    fn probe_asks(&self, r: &SleepRecord) -> Result<Probed, String> {
        let sight = self.sight(&r.deck).ok_or(UNREAD)?;
        let (before, items_before) = sight.read(&sight.view);
        let passing = r.ops.iter().filter(|op| op.status == PROPOSED).cloned().collect::<Vec<_>>();
        let after = passing.iter().try_fold(before.clone(), |v, op| sleep_ops::apply(&v, op, r.n, 0))?;
        let (after, items_after) = sight.read(&after);
        let questions = sleep_answers::draw(&before);
        let mut asks = Vec::new();
        for (i, q) in questions.iter().enumerate() {
            let sides = [
                (BEFORE, sleep_answers::message(&before, &items_before, q)),
                (AFTER, sleep_answers::message(&after, &items_after, q)),
            ];
            for k in 1..=ASKS {
                asks.extend(sides.iter().map(|(side, m)| (sleep_answers::key(place(i), side, k), m.clone())));
            }
        }
        Ok(Probed { asks, questions })
    }

    /// `askInline(…)`: one at a time, with no tools; past its `limit` or the cap, not answered.
    fn ask_inline(
        &self,
        terms: &Terms,
        asks: &[(String, String)],
        limit: &Limit,
        spent: f64,
        stop: &Stop,
    ) -> Result<Answers, String> {
        let mut model = self.asker(&terms.connection, Vec::new(), &NoTools, stop)?;
        let (mut out, mut total) = (Answers::new(), Usage::default());
        for (id, user) in asks {
            let answered = if limit.over() || terms.capped(spent, &total) {
                (None, Usage::default())
            } else {
                let system = sleep_answers::SYSTEM;
                let of = Asking {
                    mode: MODE_SLEEP,
                    system,
                    user,
                    tools: Vec::new(),
                    effort: "low",
                    steps: 1,
                    trace: "sleep-probes",
                };
                {
                    let came = model.ask(of, &mut NoTools).map_err(|Stopped| STOPPED)?;
                    (came.said, came.used)
                }
            };
            total = total.plus(&answered.1);
            out.insert(id.clone(), answered);
        }
        Ok(out)
    }

    /// `finishDeep(…)`: every ask graded by its key; one not answered asked once more, else not answered; then read, priced
    /// and kept. Worse than before: its changes stay proposed, and the reading says so.
    fn finish(
        &self,
        r: &SleepRecord,
        got: &Answers,
        batched: bool,
        terms: &Terms,
        stop: &Stop,
    ) -> Result<SleepRecord, String> {
        let mut missing = self.probe_asks(r)?.asks;
        missing.retain(|(id, _)| got.get(id).is_none_or(|(said, _)| said.is_none()));
        let sum = |of: &Answers| of.values().fold(Usage::default(), |sum, (_, used)| sum.plus(used));
        let price = terms.price();
        let cost = |used: &Usage| price.map_or(0.0, |p| prices::cost(p, used));
        // What the first asks cost, a batch's at half: what is asked again stops at what is left of the cap.
        let first = cost(&sum(got)) * if batched { 0.5 } else { 1.0 };
        let again = if missing.is_empty() {
            Answers::new()
        } else {
            self.ask_inline(terms, &missing, &Limit::begin(AGAIN), r.spent + first, stop)?
        };
        let said = |key: &str| {
            let of = |answers: &Answers| answers.get(key).and_then(|(said, _)| said.clone());
            of(got).or_else(|| of(&again))
        };
        let mut asked = Vec::new();
        for (i, q) in r.questions.iter().enumerate() {
            for k in 1..=ASKS {
                for side in [BEFORE, AFTER] {
                    let said = said(&sleep_answers::key(place(i), side, k));
                    let pass = said.as_ref().is_some_and(|said| sleep_answers::grade(q, said));
                    let (question, side) = (q.id.clone(), side.to_string());
                    asked.push(Asked { question, side, k, answered: said.is_some(), pass });
                }
            }
        }
        let done = SleepRecord {
            answers: Some(sleep_answers::read(&asked)),
            asked,
            spent: r.spent + (first + cost(&sum(&again))),
            cost_unknown: r.cost_unknown || price.is_none(),
            ..r.clone()
        };
        self.keep(&done)?;
        Ok(done)
    }

    /// `deepEstimate(deck)`: what a Deep sleep of it will cost, said before it starts: dollars at list prices, halved in a
    /// batch, or a plan's calls.
    #[must_use]
    pub fn deep_estimate(&self, deck: &str) -> String {
        let Some(connection) = self.connection(&self.0.app.prefs().sleep) else { return NO_CONNECTION.to_string() };
        if let Some(why) = blind_work::refusal(Some(&connection.provider), "A Deep sleep") {
            return why;
        }
        let Some(sight) = self.sight(deck) else { return UNREAD.to_string() };
        let questions = sleep_answers::draw(&sight.read(&sight.view).0).len();
        if questions == 0 {
            return "Nothing in this brain makes a question code can grade yet: a Deep sleep would be underpowered."
                .to_string();
        }
        let (calls, batched) =
            (sleep_answers::calls(questions), self.0.home.batches(&connection, &Stop::new()).is_some());
        let price = prices::of_connection(&connection.provider, connection.base_url.as_deref(), &connection.model);
        let cost = sleep_answers::estimate(questions, price, batched).map_or_else(
            || format!("about {calls} calls of your plan."),
            |dollars| format!("\u{2248} {} at list prices.", prices::dollars(dollars)),
        );
        let batch = if batched { " in a batch at half price (up to a day)" } else { "" };
        format!("Deep: {questions} questions, {calls} answers{batch}, besides Ai's tidying: {cost}")
    }
}
