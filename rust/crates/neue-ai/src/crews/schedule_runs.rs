//! Standing schedules at work (`CrewSchedules.kt`, O.2c): run only by the desk that confirmed them, only while the app is open, a
//! run missed while it was closed once at the next open. Each run is a new conversation with its crew; one is skipped, and said,
//! while the schedule's last crew still works. And the tool that makes one (`AiScheduleTools.kt`), on the person's yes alone.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use neue_core::ai::chat::{self, AiSession, ChatTurn};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_form::{self, Fields};
use neue_core::ai::crew::run_profile;
use neue_core::ai::crew::schedules::{self as core, Schedule};
use neue_core::ai::{tool_spec, tool_tiers};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::agent::CrewRun;
use super::asked::Ask;
use super::running::Crews;
use super::tools::{Answer, Asks, fail, ok};
use super::{take, uuid};

/// `TICK_MS`: how often what is due is looked for.
const TICK: Duration = Duration::from_mins(1);
/// `WAIT_MS`: how long a run's report is waited for.
const WAIT_MS: i64 = 24 * 60 * 60_000;

/// The tool's name, which is also what its card is about.
const RUN: &str = "schedule_run";

impl Crews {
    /// `schedules.start()`: this desk's clock begins: once a minute while the app is open, what is due here runs. It ticks only
    /// while a schedule of this desk's may run: begun at launch, and again whenever one is made, confirmed, let go on or arrives.
    pub fn start_schedules(&self) {
        if !self.0.schedules.any_here() || self.0.ticking.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = Arc::downgrade(&self.0);
        let clock = thread::Builder::new().name("neue-schedules".into()).spawn(move || {
            loop {
                let Some(shared) = shared.upgrade() else { return };
                let crews = Self(shared);
                crews.tick_schedules(crews.now());
                if !crews.0.schedules.any_here() {
                    crews.0.ticking.store(false, Ordering::SeqCst);
                    // One made in this very moment found the clock ticking, and began none.
                    if !crews.0.schedules.any_here() || crews.0.ticking.swap(true, Ordering::SeqCst) {
                        return;
                    }
                }
                drop(crews);
                thread::sleep(TICK);
            }
        });
        if clock.is_err() {
            self.0.ticking.store(false, Ordering::SeqCst);
        }
    }

    /// `tick(now)`: what is due here at `now` runs; what is due while its last crew still works is skipped, and said.
    pub fn tick_schedules(&self, now: i64) {
        let app = &self.0.app;
        // Ai turned off: nothing of it runs.
        if !app.prefs().enabled {
            return;
        }
        let live = |s: &Schedule| !kotlin::is_blank(&s.last_conversation) && self.working(&s.last_conversation);
        let ran = self.0.schedules.tick(now, &live, &mut |s, conversation| self.run_schedule(s, conversation, now));
        match ran {
            Ok(skipped) => {
                for s in skipped {
                    let last = &s.last_conversation;
                    app.event(&format!("Schedule {} skipped: its last crew ({last}) still works.", s.id));
                }
            }
            Err(why) => app.event(&format!("schedules: {why}")),
        }
    }

    /// `runOne(s, conversation, now)`: a new conversation, its crew under the schedule's profile, and one agent with the brief,
    /// whose report is kept in the conversation when it ends.
    fn run_schedule(&self, s: &Schedule, conversation: &str, now: i64) {
        let app = &self.0.app;
        let mut brief = ChatTurn::user(&s.brief, None, 0, Vec::new());
        brief.by = core::BY.to_string();
        app.keep(&AiSession {
            title: format!("Scheduled: {}", take(&s.brief, 60)),
            created_at: now,
            updated_at: now,
            turns: vec![brief],
            ..AiSession::new(conversation)
        });
        if let Err(why) = self.reviews().outside().begun_here(conversation) {
            app.event(&format!("Schedule {}: its conversation is marked as this desk's for now alone: {why}", s.id));
        }
        let failed = |why: &str| app.event(&format!("Schedule {} could not start: {why}", s.id));
        if let Err(why) = self.begin(conversation, &s.profile) {
            return failed(&why);
        }
        let (scout, panel) = (agent_role::scout(), app.chosen());
        let ask = Ask {
            mode: Some(chat::MODE_CHAT),
            connection: panel.as_ref(),
            ..Ask::new(conversation, Some(&scout), &s.brief)
        };
        let spawned = self.spawn(&ask);
        let Some(task) = spawned.task else { return failed(&spawned.refused.unwrap_or_default()) };
        // No conversation answers above it: its run is over when its agent ends.
        let crew = self.of(conversation);
        crew.root_done(None);
        let (crews, to) = (self.clone(), conversation.to_string());
        let reports = move || {
            let view = crew.wait(&[task], true, WAIT_MS, None, &Stop::new()).ok().and_then(|v| v.into_iter().next());
            let said = view.and_then(|v| [v.report, v.why].into_iter().find(|w| !kotlin::is_blank(w)));
            let words = said.unwrap_or_else(|| "The run ended without a report.".to_string());
            let Some(mut kept) = crews.0.app.session(&to) else { return };
            kept.turns.push(ChatTurn::assistant(&words, 0));
            kept.updated_at = crews.now();
            crews.0.app.keep(&kept);
        };
        if thread::Builder::new().name("neue-schedule".into()).spawn(reports).is_err() {
            failed("no thread could be begun for its report");
        }
    }

    /// `AiScheduleTools.run(name, i)`: a standing schedule, made only on the person's yes to its card, shown every time whatever
    /// the write tier is. An agent never makes one. None when `name` is not its tool.
    #[must_use]
    pub fn schedule_tool(
        &self,
        me: Option<&CrewRun>,
        asks: &dyn Asks,
        name: &str,
        input: &Object,
        stop: &Stop,
    ) -> Option<Answer> {
        (name == RUN).then(|| self.make_schedule(me, asks, input, stop).unwrap_or_else(fail))
    }

    fn make_schedule(
        &self,
        me: Option<&CrewRun>,
        asks: &dyn Asks,
        input: &Object,
        stop: &Stop,
    ) -> Result<Answer, String> {
        let no = |why: &str| Err(why.to_string());
        if me.is_some() {
            return no("Only the conversation the person is in sets a schedule: say it in your report.");
        }
        let Some(every) = core::rhythm(tool_spec::string(input, "every")) else {
            return no("Say how often: 'daily', 'weekly' or 'every N hours'.");
        };
        if self.0.app.chosen().is_none() {
            return no("No connection is set up.");
        }
        let brief = tool_spec::string(input, "brief").unwrap_or_default();
        let preset = tool_spec::string(input, "preset").filter(|p| crew_form::OFFERED.contains(p));
        let (deck, deck_web) = asks.deck();
        // The same form the person's own dialog reads: a budget the engine can hold, or why not.
        let profile = crew_form::read(
            &Fields {
                brief: brief.to_string(),
                preset: preset.unwrap_or(run_profile::LOOK_ONLY).to_string(),
                kind: run_profile::CLOCK.to_string(),
                minutes: tool_spec::int(input, "minutes").unwrap_or(30).to_string(),
                deck,
                deck_web,
                dollars: String::new(),
                write_effects: tool_tiers::ASK.to_string(),
                effects_cards: String::new(),
                inside_only: false,
            },
            false,
            false,
        )?;
        let made = Schedule {
            version: 1,
            id: take(&uuid()?, 8),
            brief: kotlin::trim(brief).to_string(),
            profile,
            every_minutes: every,
            desk: self.0.schedules.desk()?,
            desk_name: asks.device(),
            created_at: self.now(),
            last_run: 0,
            last_conversation: String::new(),
            paused: false,
        };
        // The person's yes, on the whole card, every time.
        if !self.0.app.confirm("Run this on a schedule?", &core::card(&made), RUN, stop) {
            return no(tool_tiers::DENIED);
        }
        self.0.schedules.add(&made)?;
        self.start_schedules();
        Ok(ok(
            format!(
                "Set: {}, on this computer while the app is open, each run a new conversation. It is listed in Settings \u{203a} Ai \u{203a} Schedules, where the person pauses or deletes it.",
                core::rhythm_words(every)
            ),
            "Set a schedule",
        ))
    }

    /// `schedules.confirmAgain(id)`: the person asked on its whole card, and its clock begun when they said yes.
    ///
    /// # Errors
    ///
    /// Their yes was not kept.
    pub fn confirm_schedule(&self, id: &str, stop: &Stop) -> Result<bool, String> {
        let ask = |card: &str| self.0.app.confirm("Run this on a schedule?", card, RUN, stop);
        let yes = self.0.schedules.confirm_again(id, &ask)?;
        if yes {
            self.start_schedules();
        }
        Ok(yes)
    }
}
