//! A unit run to its end (`Swarms.runUnit`): an ordinary crew of one worker in a conversation of its own, under a profile that
//! deletes nothing, writing drafts only; and the units the person starts by hand at the desk (`studyLine`).

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use neue_core::ai::chat::{MODE_SWARM, Usage};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_clock;
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::routes::Resolved;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::held;
use neue_core::ai::memory::ai_memory;
use neue_core::ai::swarm::campaign::RUNNING;
use neue_core::ai::swarm::campaign_decisions;
use neue_core::ai::swarm::keep::chapter::{self, Rests};
use neue_core::ai::swarm::keep::draft::{AWAITING_KEEPER, Draft, DraftKind, OPEN, RETRY_MS, UNDONE, WAITING, Who};
use neue_core::ai::tool_tiers::OFF;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::chapters::Teaches;
use super::unit::Unit;
use super::{HAND, Moment, PREFIX, Swarms, held};
use crate::crews::asked::Ask;
use crate::crews::hosted::Stopped;

/// `UNIT_MINUTES`.
pub const UNIT_MINUTES: i32 = 60;
/// `UNIT_WAIT`: how long a unit is waited for before it is frozen and its crew cancelled.
pub const UNIT_WAIT: i64 = 75 * 60_000;
/// `SETTLED`: a unit that did not run because its draft was already settled.
pub const SETTLED: &str = "its draft was already settled, so it was not written again";

/// How a unit is run.
pub(super) struct Runs<'a> {
    pub campaign: &'a str,
    pub deck: &'a str,
    pub unit: &'a str,
    pub brief: &'a str,
    pub connection: &'a AiConnection,
    /// The draft it goes on in, when it is taken over.
    pub carried: Option<Draft>,
    pub against: &'a str,
    pub kind: &'a str,
    /// Its end is a campaign's to write down: until it is, it is among those ending.
    pub ends: bool,
    /// The chapter of the guide it writes, for a unit that writes one.
    pub teaches: Option<&'a Teaches>,
    /// The campaign step's own pinned model, empty for none, where the connection is a campaign order's step: the order decides
    /// the connection and the pin wins over the worker's route. None for a unit started by hand, which is routed as any worker.
    pub pin: Option<&'a str>,
    /// [`crate::crews::Crews::stops`] as the unit was begun.
    pub since: u64,
    /// Told the crew and the task once it has begun.
    pub began: &'a dyn Fn(&str, &str) -> Result<(), String>,
    /// Told what the crew spent, when the unit is stopped or could not go on.
    pub cut: &'a dyn Fn(&AiConnection, &Usage, bool),
}

/// What came of a unit's crew (`Swarms.UnitResult`).
#[derive(Debug, Clone)]
pub(super) struct UnitRan {
    /// Its draft as it stands.
    pub draft: Option<Draft>,
    /// How its task ended.
    pub state: Option<TaskState>,
    pub failure: String,
    pub spent: Usage,
    pub unpriced: bool,
    /// The connection the crew's route came to and the unit ran on: the one benched, priced and named as its writer.
    pub connection: AiConnection,
    /// Its own budget ended it: the unit's limit, never the connection's.
    pub budget_spent: bool,
    /// How long its crew worked: a night the computer slept through is none of it (B485).
    pub worked: i64,
    /// Ai was turned off, or its connection removed, under it: its work is not done.
    pub cut_off: bool,
}

/// Why a unit, or a judging, came to no end of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cut {
    /// It was stopped.
    Stopped,
    /// It failed, or what it came to could not be written down: why.
    Failed(String),
}

impl From<String> for Cut {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

impl From<Stopped> for Cut {
    fn from(Stopped: Stopped) -> Self {
        Self::Stopped
    }
}

/// Off the units' list, and its draft closed to a call still in flight, however the unit ends.
struct AtWork<'a> {
    swarms: &'a Swarms,
    unit: Arc<Unit>,
}

impl Drop for AtWork<'_> {
    fn drop(&mut self) {
        self.unit.freeze();
        held(&self.swarms.0.units).remove(&self.unit.conversation);
    }
}

/// `CARDS_MS`: how soon the hand's drafts are looked at again while there are no cards.
const CARDS_MS: u64 = 2_000;

impl Swarms {
    /// `unitProfile(deck)`: its deck, writing drafts, the web for reading, deleting Off, never asking, never taken up again.
    #[must_use]
    pub fn unit_profile(deck: &str) -> RunProfile {
        let mut profile = run_profile::preset(run_profile::OVERNIGHT, OFF, Some(deck), None);
        profile.name = run_profile::CAMPAIGN.to_string();
        profile.scope = vec![format!("deck:{deck}")];
        profile.asks = run_profile::ASSUME.to_string();
        profile.resume = false;
        profile.budget = RunBudget::of_minutes(UNIT_MINUTES);
        profile.write_effects = OFF.to_string();
        profile.sanitised()
    }

    /// `studyLineBrief(focus)`.
    #[must_use]
    pub fn study_line_brief(focus: &str) -> String {
        let focus = kotlin::trim(focus);
        let focus =
            if focus.is_empty() { "Find a line the playbook lacks: an opener the deck makes often." } else { focus };
        kotlin::trim_indent(&format!(
            "
        Study one deck's lines for its playbook. {focus}
        - Read the deck and the playbook first (playbook_search, get_deck); never repeat a kept line.
        - Write each line with playbook_write (kind line: needs, its steps card by card, its end board, its sources), then run
          playbook_check on it. A line whose check fails is rewritten or left out.
        - What you write is a draft: the advisor keeps or undoes it after the app's gates. Save your work as you go; what is
          only in this conversation is lost.
    "
        ))
    }

    /// `studyLine(deck, focus)`: one unit on the deck, started by the person at the desk; its draft judged once it ends. What
    /// came of it is [`Self::last_unit`].
    pub fn study_line(&self, deck: &str, focus: &str) {
        self.found(deck);
        self.say("A unit is studying a line…");
        let (own, deck, focus) = (self.clone(), deck.to_string(), focus.to_string());
        self.off_the_window("a unit by hand", move || {
            let stop = own.0.closing.clone();
            if let Ok(words) = own.run_study_line(&deck, &focus, &stop) {
                own.say(&words);
            }
        });
    }

    fn say(&self, words: &str) {
        *held(&self.0.last_unit) = words.to_string();
        self.0.home.changed();
    }

    /// A thread of its own for `work`; said in the log where the system gives none.
    pub(super) fn off_the_window(&self, what: &str, work: impl FnOnce() + Send + 'static) {
        if let Err(why) = thread::Builder::new().name("heavy-swarm".to_string()).spawn(work) {
            self.0.home.note(&format!("{what} could not begin: {why}"));
        }
    }

    /// `runStudyLine(deck, focus)`: what came of it, in words.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn run_study_line(&self, deck: &str, focus: &str, stop: &Stop) -> Result<String, Stopped> {
        let campaign = Self::hand_campaign(deck);
        if !self.on() {
            return Ok("Heavy Swarm is off.".to_string());
        }
        if !self.0.here {
            return Ok("A campaign's units run on the desk.".to_string());
        }
        if self.0.home.sitting(deck) {
            return Ok("The deck's exam is sitting: a unit starts once it ends.".to_string());
        }
        // As a campaign's step waits for them: nothing it wrote could be checked, and it would be paid for (LATER 70).
        if self.no_cards() {
            return Ok("The app has not read its cards yet: a unit starts once it has.".to_string());
        }
        let Some(connection) = self.0.app.chosen() else { return Ok("No connection is set up.".to_string()) };
        let unit = format!("u{}", self.now());
        let ran = self.run_unit(
            &Runs {
                campaign: &campaign,
                deck,
                unit: &unit,
                brief: &Self::study_line_brief(focus),
                connection: &connection,
                carried: None,
                against: "",
                kind: "",
                ends: false,
                teaches: None,
                pin: None,
                since: self.0.crews.stops(),
                began: &|_, _| Ok(()),
                cut: &|on, used, unpriced| {
                    self.say_unwritten(self.spent_on(&campaign, on, used, unpriced, "a unit stopped"));
                },
            },
            stop,
        );
        let ran = match ran {
            Ok(ran) => ran,
            Err(Cut::Stopped) => return Err(Stopped),
            Err(Cut::Failed(why)) => return Ok(format!("The unit failed: {why}")),
        };
        // What it cost, in the hand campaign's log like a campaign's unit.
        self.say_unwritten(self.spent_on(&campaign, &ran.connection, &ran.spent, ran.unpriced, "a unit"));
        let nothing = "The unit drafted nothing.".to_string();
        let Some(ended) = ran.draft else {
            return Ok(if kotlin::is_blank(&ran.failure) { nothing } else { ran.failure });
        };
        if ended.ops.is_empty() {
            return Ok(self.save_draft(&Draft { state: UNDONE.to_string(), ..ended }).err().unwrap_or(nothing));
        }
        let id = ended.id.clone();
        if let Err(why) = self.save_draft(&Draft { state: WAITING.to_string(), ..ended }) {
            return Ok(format!("The unit's draft could not be kept: {why}"));
        }
        let said = match self.judge(&campaign, &id, stop) {
            Ok(said) => said,
            Err(Cut::Stopped) => return Err(Stopped),
            Err(Cut::Failed(why)) => {
                format!("The unit's draft waits: what it came to could not be written down. {why}")
            }
        };
        if self.draft(&campaign, &id).is_some_and(|d| waits(&d)) {
            self.judge_hand_waiting();
        }
        Ok(said)
    }

    /// `judgeHandWaiting()`: drafts of units started by hand left waiting judged again once what each waited on has changed, and
    /// the Keeps of campaigns that do not run finished where the app ended in the middle (B481): one loop, over when none waits
    /// or Heavy Swarm is off, and never while a look is asked for that it has not had (B1159).
    pub fn judge_hand_waiting(&self) {
        let Some(mut looking) = self.0.hand_waits.ask() else { return };
        let own = self.clone();
        self.off_the_window("the hand's drafts", move || {
            let stop = own.0.closing.clone();
            let wait = || Duration::from_millis(if own.no_cards() { CARDS_MS } else { RETRY_MS.unsigned_abs() });
            while !stop.stopped() {
                looking.begins();
                let left = if own.on() { own.judge_hand_once(&stop) } else { Ok(0) };
                match left {
                    Ok(0) => {
                        own.0.home.moment(Moment::HandLoopEnds);
                        if looking.is_over() {
                            break;
                        }
                    }
                    Err(Stopped) => break,
                    Ok(_) if stop.wait(wait()) => break,
                    Ok(_) => {}
                }
            }
        });
    }

    /// How many of the hand's drafts waited, those that may be judged again judged.
    pub(super) fn judge_hand_once(&self, stop: &Stop) -> Result<usize, Stopped> {
        let mut left = 0;
        let (hands, campaigns): (Vec<_>, Vec<_>) = self.campaign_ids().into_iter().partition(|id| id.starts_with(HAND));
        // One that runs looks at its own.
        for id in campaigns.into_iter().filter(|id| self.view(id).state != RUNNING) {
            for d in self.drafts_of(&id).iter().filter(|d| d.state == WAITING) {
                if !self.on() {
                    return Ok(left);
                }
                match self.finish_decided(&id, &d.id, stop) {
                    Ok(decided) => {
                        left += usize::from(decided && self.draft(&id, &d.id).is_some_and(|d| waits(&d)));
                    }
                    Err(Cut::Stopped) => return Err(Stopped),
                    Err(Cut::Failed(why)) => self.0.home.note(&format!("the draft {} waits: {why}", d.id)),
                }
            }
        }
        for id in hands {
            let mut waiting = self.drafts_of(&id);
            waiting.retain(waits);
            left += waiting.len();
            for d in waiting.iter().filter(|d| self.ready_again(d)).take(4) {
                if !self.on() {
                    return Ok(left);
                }
                match self.judge(&id, &d.id, stop) {
                    Ok(_) => {}
                    Err(Cut::Stopped) => return Err(Stopped),
                    // It waits, and is tried again with the others.
                    Err(Cut::Failed(why)) => self.0.home.note(&format!("the draft {} waits: {why}", d.id)),
                }
            }
        }
        Ok(left)
    }

    /// What a unit is told, and the rules of its deck.
    fn with_rules(&self, of: &Runs<'_>) -> String {
        match self.0.home.rules_told(of.deck) {
            told if told.is_empty() => of.brief.to_string(),
            told => format!("{}\n\n{told}", of.brief),
        }
    }

    /// `runUnit(…)`: waited for to its end; the draft is left open for the caller to judge.
    pub(super) fn run_unit(&self, of: &Runs<'_>, stop: &Stop) -> Result<UnitRan, Cut> {
        // A unit whose draft is settled never runs again over it: queued again after a restart between its draft's save and its
        // end, it ends with none of its own, and the settled one stands.
        if of.carried.is_none() && self.settled(of.campaign, of.unit) {
            return Ok(nothing(SETTLED.to_string(), of.connection));
        }
        let worker = if of.teaches.is_some() { agent_role::chapter_writer() } else { agent_role::worker() };
        let (crews, at) = (&self.0.crews, self.now());
        let named = |id: &str| ai_memory::safe_id(id);
        let conversation = format!("{PREFIX}{}-{}-{at}", named(of.campaign), named(of.unit));
        // The worker's route as the spawn resolves it: the connection it really runs on is its writer.
        let on = match crews.route(Some(&worker), of.connection, of.pin) {
            Resolved::To(to) => AiConnection { model: to.model, ..to.connection },
            Resolved::Not(_) => of.connection.clone(),
        };
        let start = start_of(of, &on, &worker.name, at);
        let keeps = self.clone();
        let unit = Unit::new(
            (of.campaign, of.unit, of.deck),
            &conversation,
            start.clone(),
            of.teaches.map(|t| t.chapter.clone()),
            Box::new(move |d| {
                keeps.save_draft(d)?;
                Ok(keeps.draft(&d.campaign, &d.id))
            }),
        );
        self.save_draft(&start)?;
        let unit = Arc::new(unit);
        held(&self.0.units).insert(conversation.clone(), unit.clone());
        self.works(of.unit);
        let at_work = AtWork { swarms: self, unit: unit.clone() };
        let cut = || {
            let crew = crews.of(&conversation).snapshot();
            (of.cut)(&on, &crew.spent, crew.unpriced);
        };

        // A unit's conversation is made here by code: begun on this desk before anything can spawn.
        if let Err(why) = crews.reviews().outside().begun_here(&conversation) {
            self.0.home.note(&format!("{conversation} is marked as this desk's for now alone: {why}"));
        }
        self.0.home.moment(Moment::UnitStarts);
        if let Err(why) = crews.begin(&conversation, &Self::unit_profile(of.deck)) {
            cut();
            return Err(Cut::Failed(why));
        }
        // No claim to write: its writes are its own draft's, so units on one deck never wait for each other; the playbook is
        // claimed only by the Keep, briefly, as it writes.
        let brief = self.with_rules(of);
        let spawned = crews.spawn(&Ask {
            mode: Some(MODE_SWARM),
            connection: Some(of.connection),
            campaign_pin: of.pin,
            ..Ask::new(&conversation, Some(&worker), &brief)
        });
        let Some(task) = spawned.task else {
            let why = spawned.refused.unwrap_or_else(|| "no reason given".to_string());
            let failure = format!("{}: {why}.", campaign_decisions::COULD_NOT_START);
            return Ok(UnitRan { draft: Some(unit.draft()), ..nothing(failure, &on) });
        };
        let ids = [task];
        let outside = || unit.outside(&crews.reviews().outside().of(&conversation, &ids[0]));
        // One that is not in its campaign's log as begun would be begun again beside itself.
        if let Err(why) = (of.began)(&conversation, &ids[0]) {
            unit.freeze();
            crews.cancel(&conversation, &ids[0]);
            cut();
            return Err(Cut::Failed(why));
        }
        // Ai was turned off as it started, and no crew of its was there yet to be stopped: it is now, though Ai is on again (B1407).
        let missed = crews.stops() != of.since;
        if missed {
            crews.cancel(&conversation, &ids[0]);
        }
        let Ok(views) = crews.of(&conversation).wait(&ids, true, UNIT_WAIT, Some(crew_log::ROOT), stop) else {
            // What it read outside is on its draft before the draft is carried on.
            outside();
            unit.freeze();
            crews.cancel(&conversation, &ids[0]);
            cut();
            crews.forget_crew(&conversation);
            return Err(Cut::Stopped);
        };
        let view = views.into_iter().next();
        // Whatever did not end is cancelled, and the unit frozen first, so that a call still in flight writes nothing into it.
        unit.freeze();
        let state = view.as_ref().map(|v| v.state);
        if state != Some(TaskState::Done) {
            crews.cancel(&conversation, &ids[0]);
        }
        outside();
        if of.ends {
            held(&self.0.campaigns.ending).insert(of.unit.to_string());
        }
        drop(at_work);
        self.0.home.moment(Moment::UnitEnds);
        let crew = crews.of(&conversation).snapshot();
        let at_it = crew_clock::worked(&crews.of(&conversation).entries(), self.now(), true);
        crews.forget_crew(&conversation);
        let failure = view.map_or_else(String::new, |v| v.why);
        let cut_off = crews.was_cut_off(&conversation) || missed || held::cut_off(&failure);
        Ok(UnitRan {
            draft: Some(unit.draft()),
            cut_off: cut_off && state != Some(TaskState::Done),
            state,
            failure,
            spent: crew.spent,
            unpriced: crew.unpriced,
            connection: on,
            budget_spent: crew.limit.is_some(),
            worked: at_it,
        })
    }
}

/// A unit that asked no model.
fn nothing(failure: String, connection: &AiConnection) -> UnitRan {
    UnitRan {
        draft: None,
        state: None,
        failure,
        spent: Usage::default(),
        unpriced: false,
        connection: connection.clone(),
        budget_spent: false,
        worked: 0,
        cut_off: false,
    }
}

/// The draft a unit begins with: its own, or the one it takes over, whoever wrote that before kept as its writers.
fn start_of(of: &Runs<'_>, on: &AiConnection, role: &str, at: i64) -> Draft {
    let writer = Who::new(&on.id, &on.provider, &on.model);
    let or = |own: &str, was: fn(&Draft) -> &String| {
        if kotlin::is_blank(own) { of.carried.as_ref().map(was).cloned().unwrap_or_default() } else { own.to_string() }
    };
    let (against, unit_kind) = (or(of.against, |d| &d.against), or(of.kind, |d| &d.unit_kind));
    let mut writers = of.carried.as_ref().map_or_else(Vec::new, Draft::all_writers);
    writers.retain(|w| *w != writer);
    let store = of.teaches.map_or_else(|| format!("playbook:{}", of.deck), |_| chapter::store(of.deck));
    let mut start = of.carried.clone().unwrap_or_else(|| Draft {
        campaign: of.campaign.to_string(),
        unit: of.unit.to_string(),
        role: role.to_string(),
        at,
        deck: of.deck.to_string(),
        ..Draft::new(of.unit, &store)
    });
    // What a chapter is written on is written down by the app, as it was handed to the unit, and never as the unit says.
    if let Some(t) = of.teaches {
        start.kind = DraftKind::Chapter.word().to_string();
        start.proofs = t.rests.iter().map(Rests::word).collect();
        start.read = t.rests.iter().map(|r| format!("p:{}", r.id)).collect();
    }
    Draft { writer, writers, state: OPEN.to_string(), against, unit_kind, ..start }
}

/// Whether a draft waits for the advisor.
pub(super) fn waits(d: &Draft) -> bool {
    d.state == WAITING || d.state == AWAITING_KEEPER
}
