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
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile;
use neue_core::ai::crew::schedules::{self as core, Schedule};
use neue_core::ai::web::one_line;
use neue_core::ai::{tool_spec, tool_tiers};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::agent::CrewRun;
use super::asked::Ask;
use super::running::{Crews, held};
use super::tools::{Answer, Asks, fail, ok};
use super::{take, uuid};

/// `TICK_MS`: how often what is due is looked for.
const TICK: Duration = Duration::from_mins(1);
/// `WAIT_MS`: how long a run's report is waited for.
const WAIT_MS: i64 = 24 * 60 * 60_000;
/// How often a run that stands as the app closed under it is looked at, until it goes on.
const LOOK: Duration = Duration::from_secs(1);

/// The tool's name, which is also what its card is about.
const RUN: &str = "schedule_run";
/// How much of another computer's name is said.
const NAMED: usize = 60;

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
        if spawned.task.is_none() {
            return failed(&spawned.refused.unwrap_or_default());
        }
        // No conversation answers above it: its run is over when its agent ends.
        self.of(conversation).root_done(None);
        self.report_of(conversation);
    }

    /// A run's report, kept in its conversation when its agent ends. One that never came in this run of the app is still owed.
    fn report_of(&self, conversation: &str) {
        // One whose run is over, or that has no swarm at all, is not opened again: that would begin another.
        match self.left(conversation) {
            Ok(Some(left)) if !left.over => {}
            Ok(left) => {
                if let Some(words) = core::report(&left.unwrap_or_default()) {
                    self.0.app.report(conversation, &words, self.now());
                }
                return;
            }
            Err(why) => {
                let said = format!("{conversation}: its swarm's log could not be read, so its report waits: {why}");
                return self.0.app.event(&said);
            }
        }
        let (crews, to, crew) = (self.clone(), conversation.to_string(), self.of(conversation));
        let until = crews.now().saturating_add(WAIT_MS);
        let reports = move || {
            loop {
                let now = crew.snapshot();
                if let Some(words) = core::report(&now) {
                    return crews.0.app.report(&to, &words, crews.now());
                }
                let left = until.saturating_sub(crews.now());
                if left <= 0 {
                    return;
                }
                match now.tasks.first() {
                    Some(agent) if !agent.state.ended() => {
                        let _ = crew.wait(std::slice::from_ref(&agent.id), true, left, None, &Stop::new());
                    }
                    // It stands as the app closed under it, until it goes on.
                    _ => thread::sleep(LOOK),
                }
            }
        };
        if thread::Builder::new().name("neue-schedule".into()).spawn(reports).is_err() {
            self.0.app.event(&format!("{conversation}: no thread could be begun for its report"));
        }
    }

    /// `owed()`: the reports the app closed before. A run whose conversation holds its brief alone is waited for again, or told at
    /// once where its swarm's log has the end. At launch, once what the app closed under is taken up, and before any new run
    /// takes the place of a schedule's last one.
    pub fn owed_reports(&self) {
        let own = self.0.schedules.id();
        let mine = self.0.schedules.read().into_iter().filter(|s| Some(&s.desk) == own.as_ref());
        for run in mine.map(|s| s.last_conversation).filter(|c| !kotlin::is_blank(c)) {
            if self.0.app.session(&run).is_some_and(|kept| core::owed(&kept)) {
                self.report_of(&run);
            }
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
                "Set: {}, on this computer while the app is open, each run a new conversation. It is listed in Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Schedules, where the person pauses or deletes it.",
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
    /// *Run it here instead*: the person asked on the whole card, and its clock begun when they said yes ([`super::schedules::Schedules::take_over`]).
    ///
    /// # Errors
    ///
    /// Why it runs where it did.
    pub fn take_schedule_over(&self, id: &str, device: &str, stop: &Stop) -> Result<bool, String> {
        let ask = |was: &Schedule, card: &str| {
            // The name came by a sync, and says nothing here in the app's voice.
            let from = if kotlin::is_blank(&was.desk_name) {
                "another computer".to_string()
            } else {
                one_line::quoted(&was.desk_name, NAMED)
            };
            let paused = if was.paused { " It is paused there: a yes has it run again." } else { "" };
            let words = format!(
                "It ran on {from} until now. If that computer is still in use, it stops there once both have synced.{paused}\n\n{card}"
            );
            self.0.app.confirm("Run it on this computer instead?", &words, RUN, stop)
        };
        let yes = self.0.schedules.take_over(id, (device, self.now()), &ask)?;
        if yes {
            self.start_schedules();
        }
        Ok(yes)
    }
    /// The person, or whoever speaks for them, goes on in a scheduled run's `conversation` (B477): its root has read the report from here on, and
    /// all that the run's agents had. The profile was the run's: once that is over what is done here goes by the person's own tiers, as it
    /// would with the app opened again.
    ///
    /// # Errors
    ///
    /// It could not be written down: true while the app runs, and gone after. The report is not to be given to it.
    pub fn gone_on_in(&self, conversation: &str) -> Result<(), String> {
        let outside = self.reviews().outside();
        outside.taint(conversation, crew_log::ROOT, &[core::REPORT.to_string()])?;
        let crew = self.left(conversation)?.unwrap_or_default();
        let agents: Vec<String> = crew.tasks.iter().map(|t| t.id.clone()).collect();
        outside.inherit(conversation, crew_log::ROOT, &agents)?;
        if crew.over {
            held(&self.0.open).remove(conversation);
        }
        Ok(())
    }
}
