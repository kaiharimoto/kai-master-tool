//! Crews that keep going (`AiCarryOn.kt`, G1): when a profiled crew's root ends an answer with budget left, the supervisor, the
//! app's code, cues it again while its plan or its profile's parts are open, or when it ran out of rounds in the middle of its
//! work: bounded by the budget, a stop after cues that change nothing, and a cap on cues. The cue is the app's turn, never the
//! person's words. And what a crew's root is told as the person starts it (`AiState.startCrew`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::ai_tools;
use neue_core::ai::chat::{AiSession, ChatTurn, Role};
use neue_core::ai::crew::crew_carry_on::{self as core, Ended, Memo, Next};
use neue_core::ai::crew::crew_clock;
use neue_core::ai::crew::crew_log::CrewEntry;
use neue_core::ai::crew::crew_review::{BOOK, KEPT, UNDONE};
use neue_core::ai::crew::run_profile::{NONE, RunProfile};
use neue_core::ai::crew::schedules;
use neue_core::ai::crew::{crew_log, crew_reading};
use neue_core::ai::goal::judge;
use neue_core::ai::goal::manager::{self, GoalRun, Turn};
use neue_core::ai::goal::record::{self, Piece};
use neue_core::ai::operator_words;
use neue_core::ai::report::book::{guide_book, read_back};
use neue_core::ai::tool_tiers::{self, OFF, ToolTier};
use neue_core::kotlin;

use super::hosted::Crew;
use super::running::{Crews, Panel, held, kind};

/// `CUE_DELAY_MS`: a moment after the answer lands, so that it is read before the next turn.
const CUE_DELAY: Duration = Duration::from_millis(1_500);

/// `ChannelThread.writes(turns)`: the writes they made that went through: a tool of Changes or Deleting whose result was no
/// error.
fn writes(turns: &[ChatTurn]) -> i64 {
    let results = || turns.iter().flat_map(ChatTurn::tool_results);
    let calls = turns.iter().flat_map(ChatTurn::tool_uses).filter(|call| {
        let changes = |tier: ToolTier| matches!(tier, ToolTier::Write | ToolTier::Destructive);
        ai_tools::named(&call.name)
            .is_some_and(|spec| tool_tiers::tiers_of(spec, Some(&call.input)).into_iter().any(changes))
            && !results().any(|r| r.is_error && r.id == call.id)
    });
    i64::try_from(calls.count()).unwrap_or(i64::MAX)
}

const MOVED: &str =
    "its conversation is on another connection than the swarm began on, so the app does not carry it on by itself";
const UNSENT: &str = "the supervisor's cue could not be sent";

/// How often a turn of Claude's that nobody answers is waited for.
const CLAUDES_TURN: i32 = 10;

/// Each look's own number.
static LOOKS: AtomicU64 = AtomicU64::new(1);

/// What is done once a root is idle.
enum Then {
    /// It is cued with these words, and the cue counted so.
    Cue(String, Memo),
    /// What it was cut off in is gone on with.
    Resume,
    /// What came of its work is judged by its deck's goals, and that says what comes next; `or` does where they
    /// cannot, and where they are over while `parts` of the profile are open.
    Judged(Box<Judging>),
    /// Its provider, on this connection, had time to come back: cued, and the cue not counted.
    Waited(Option<String>),
    /// Its run is over, given up on (why) or not, for this reason: words that waited for its answer's end were not sent after all.
    Over(Option<String>, String),
}

/// A piece of work as it is to be judged.
struct Judging {
    run: GoalRun,
    piece: Piece,
    /// How many turns there are by now, and whether it answered words the app did not say.
    turns: (i32, bool),
    /// What comes next by the run's own plan.
    or: Next,
    /// Whether a part the person set in the start dialog is open.
    parts: bool,
}

/// How a root's answer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)] // Each is asked alone.
pub struct Answered {
    /// It ran out of rounds.
    pub out_of_steps: bool,
    /// The person stopped it.
    pub stopped: bool,
    /// It ended in an error.
    pub failed: bool,
    /// The error is one that passes by itself: the provider busy, limited or out of reach.
    pub passes: bool,
    /// Words of the person's wait for its end, and are answered next.
    pub waits: bool,
    /// What kind of error it was, where it is one the person has to do something about: the account empty, the key refused.
    pub error: Option<&'static str>,
}

impl Crews {
    /// `workDone(s)`: the changes that landed in a conversation so far, counted by code: its own writes that went through and
    /// its crew's not undone. Never agents started or ended: one that only looks would count as progress for ever.
    #[must_use]
    pub fn work_done(&self, session: &AiSession) -> i64 {
        let crew = self.reviews().of(&session.id).iter().filter(|w| w.state != UNDONE).count();
        writes(&session.turns).saturating_add(i64::try_from(crew).unwrap_or(i64::MAX))
    }

    /// How much a conversation and its agents read so far, each thing once.
    fn has_read(&self, session: &AiSession) -> i64 {
        let agents = self.of(&session.id).snapshot().tasks;
        let agents: Vec<_> = agents.iter().filter_map(|task| self.transcript(&session.id, &task.id)).collect();
        let all: Vec<&[ChatTurn]> = agents.iter().map(Vec::as_slice).chain([session.turns.as_slice()]).collect();
        crew_reading::read(&all)
    }

    /// Whether a swarm of the person's works now, or is about to: its root answers or is to be cued, an agent of it is at work, or its last
    /// answer is still looked at once its run is over (B1693).
    #[must_use]
    pub fn any_at_work(&self) -> bool {
        let ids: Vec<String> = held(&self.0.open).keys().cloned().collect();
        let works = |id: &String| {
            self.budgeted(id).is_some_and(|crew| {
                let due = held(&self.0.looks).contains_key(id) || held(&self.0.waits).contains_key(id);
                due || crew.snapshot().active().next().is_some() || self.0.app.panel_is(id) == Panel::Working
            })
        };
        // And while the last answer of one that is over is looked at, which the sleep would cut off.
        ids.iter().any(works) || !held(&self.0.looked_at).is_empty()
    }

    /// `keptWork(s)`: its crew's writes kept, and nothing else.
    #[must_use]
    pub fn kept_work(&self, conversation: &str) -> i64 {
        let kept = self.reviews().of(conversation).iter().filter(|w| w.state == KEPT).count();
        i64::try_from(kept).unwrap_or(i64::MAX)
    }

    /// What moved in `conversation`, for a thread between Claude and Ai: its writes kept, and what it proved of its deck's goals, which the app
    /// wrote down. Both only rise.
    #[must_use]
    pub fn moved(&self, conversation: &str) -> i64 {
        let book = self.deck_of(conversation).and_then(|(deck, _)| self.0.files.read(&record::path(&deck)));
        let proved = book.and_then(|text| record::read(&text)).map_or(0, |book| judge::proved_by(&book, conversation));
        self.kept_work(conversation).saturating_add(i64::try_from(proved).unwrap_or(i64::MAX))
    }

    /// `finish`'s end for a crew's root: cued to carry on (`carryOn`), or its run over once no agent works, and why.
    pub fn root_answered(&self, session: &AiSession, how: Answered) {
        if let Some(why) = self.carry_on(session, how) {
            let why = how.error.filter(|_| why == core::FAILED).unwrap_or(&why);
            self.root_done(&session.id, Some(why));
        }
    }

    /// The root of `conversation` begins an answer, before its thread does: a look still to come lets go (`letsLook`,
    /// B1301).
    pub fn root_begins(&self, conversation: &str) {
        held(&self.0.looks).remove(conversation);
        held(&self.0.waits).remove(conversation);
    }

    /// None when the supervisor cued the root to carry on; else why the crew's run ends, which its log keeps.
    fn carry_on(&self, session: &AiSession, how: Answered) -> Option<String> {
        let (app, conversation) = (&self.0.app, session.id.as_str());
        let refused = held(&self.0.spent).remove(conversation).is_some_and(|spent| spent.refused() > 0);
        let Some(crew) = self.budgeted(conversation) else { return Some(core::DONE.to_string()) };
        // One refused as it began is over before the window has said that its conversation is the panel's: it ended in its error.
        if !how.failed && app.panel_is(conversation) == Panel::Elsewhere {
            return Some("its conversation was no longer the one in the panel".to_string());
        }
        let profile = self.profile_of(conversation).map(|profile| profile.sanitised()).unwrap_or_default();
        let writes = profile.tiers.write != OFF;
        // One started for a question, that only looks, is over with its answer, as a lesson's own is: only a night's goes on.
        let may = (writes, profile.budget.kind != NONE && (writes || !profile.asks_near_end()));
        let ended = Ended {
            out_of_steps: how.out_of_steps,
            // One that was refused a tool for it is not cued again, though the budget could only not be read.
            budget_left: !crew.is_over() && crew.limited().is_none() && !refused,
            stopped: how.stopped,
            failed: how.failed,
        };
        let unattended = |profile: &RunProfile| core::waits_out(profile, how.passes, how.stopped, ended.budget_left);
        if how.failed && self.profile_of(conversation).as_ref().is_some_and(unattended) {
            let in_row = {
                let mut waits = held(&self.0.waits_in_row);
                let own = waits.entry(conversation.to_string()).or_default();
                *own += 1;
                *own
            };
            if in_row > self.0.waits_most.load(Ordering::Relaxed) {
                return Some(self.ends(conversation, Some(core::SILENT.to_string()), core::SILENT.to_string()));
            }
            let time = *held(&self.0.waits_for);
            app.event(&format!(
                "crew {conversation}: its provider is busy or out of reach; the root is cued again in {} minutes (wait {in_row})",
                time.as_secs() / 60
            ));
            let unbegun = self.waits_for_it(conversation, session.connection.clone(), time);
            return unbegun.then(|| core::FAILED.to_string());
        }
        let memo = held(&self.0.memos).get(conversation).copied().unwrap_or_default();
        let plan = app.plan(conversation);
        // A night that may write nothing is counted by what it reads, its agents' reading too.
        let next = if !writes && self.goes_on_by_itself(conversation) {
            crew_reading::next(&profile.parts, &plan, ended, self.has_read(session), memo)
        } else {
            core::next(&profile.parts, &plan, ended, self.work_done(session), memo, may)
        };
        // A stop, an error and a spent budget are over whatever its goals say.
        let goes = !ended.stopped && !ended.failed && ended.budget_left;
        if let Some(run) = self.works_on(conversation).filter(|_| goes) {
            // One this desk does not know all of may have read outside too.
            let outside = !self.reviews().outside().of(conversation, crew_log::ROOT).is_empty()
                || !self.reviews().is_known(conversation);
            let piece = manager::piece(&session.turns, run.turns, conversation, outside, self.now());
            let count = i32::try_from(session.turns.len()).unwrap_or(i32::MAX);
            let turns = (count, manager::answers(&session.turns, run.turns));
            // The parts the person set in the start dialog are asked after, whatever became of the goals.
            let open = core::open(&profile.parts, &plan);
            let parts = profile.parts.iter().any(|part| open.iter().any(|o| o == kotlin::trim(part)));
            let then = Then::Judged(Box::new(Judging { run, piece, turns, or: next, parts }));
            return self.looks(conversation, then).then_some(UNSENT.to_string());
        }
        match self.reads_back(conversation, next, memo) {
            // Done, or given up on: what the person wrote meanwhile is still this run's to answer, and at that answer's end it is asked
            // again, by the same count of cues (B1302).
            Next::End { why, reason } if how.waits && (why.is_some() || reason == core::DONE) => {
                let begun = !self.looks(conversation, Then::Over(why.clone(), reason.clone()));
                (!begun).then(|| self.ends(conversation, why, reason))
            }
            Next::End { why, reason } => Some(self.ends(conversation, why, reason)),
            Next::Cue { words, memo } => self.looks(conversation, Then::Cue(words, memo)).then_some(UNSENT.to_string()),
        }
    }

    /// The goal a run works on, where it is one on a deck's goals.
    fn works_on(&self, conversation: &str) -> Option<GoalRun> {
        self.kept_run(conversation).filter(|run| run.works)
    }

    fn kept_run(&self, conversation: &str) -> Option<GoalRun> {
        manager::read(&self.0.files.read(&manager::path(conversation))?)
    }

    /// The deck `conversation`'s swarm was begun on, and whether it works on that deck's goals.
    #[must_use]
    pub fn deck_of(&self, conversation: &str) -> Option<(String, bool)> {
        self.kept_run(conversation).filter(|run| !run.deck.is_empty()).map(|run| (run.deck, run.works))
    }

    /// `conversation`'s swarm is about `deck`, whichever is opened meanwhile.
    pub fn is_about(&self, conversation: &str, deck: &str) {
        self.keeps(conversation, &GoalRun { on: self.began_on(conversation), ..GoalRun::about(deck) });
    }

    /// `conversation`'s swarm begins on the connection `on`, and is carried on by itself on no other. False where that could not be kept.
    #[must_use]
    pub fn begins_on(&self, conversation: &str, on: &str) -> bool {
        self.keeps(conversation, &GoalRun { on: on.to_string(), ..GoalRun::default() })
    }

    /// The connection `conversation`'s swarm began on, by its id; empty where that is not known.
    #[must_use]
    pub fn began_on(&self, conversation: &str) -> String {
        self.kept_run(conversation).map(|run| run.on).unwrap_or_default()
    }

    /// Whether `conversation` is by now one of another connection than its swarm began on: its file goes between devices, and which of
    /// the person's connections is paid is no file's to say.
    fn changed_hands(&self, conversation: &str) -> bool {
        let on = self.began_on(conversation);
        !on.is_empty() && self.0.app.session(conversation).is_some_and(|s| s.connection.as_deref() != Some(&on))
    }

    /// Whether `conversation` is a run on a deck's goals that is not over.
    #[must_use]
    pub fn works_on_goals(&self, conversation: &str) -> bool {
        self.budgeted(conversation).is_some() && self.works_on(conversation).is_some()
    }

    /// The run that `conversation` begins works on `deck`'s goals, the first of them what was asked for with the words of `by`. What its
    /// orchestrator is told of it; none where the deck's goals cannot be read, and the run then goes by its own plan. Waits for the window.
    #[must_use]
    pub fn works_for(&self, conversation: &str, deck: &str, by: (&str, &str)) -> Option<String> {
        let run = self.0.app.begins_goal((deck, &format!("night:{conversation}")), by, self.now());
        let on = self.began_on(conversation);
        let kept = run.is_some_and(|run| self.keeps(conversation, &GoalRun { on, ..run }));
        if !kept {
            self.0
                .app
                .event(&format!("crew {conversation}: the deck's goals cannot be kept, and it goes by its own plan"));
        }
        kept.then(|| format!("{} {}", manager::OPENING, manager::on_deck(deck)))
    }

    fn keeps(&self, conversation: &str, run: &GoalRun) -> bool {
        let kept = self.0.files.write(&manager::path(conversation), Some(&manager::write(run)));
        if let Err(why) = &kept {
            self.0.app.event(&format!("crew {conversation}: the goal it works on could not be written: {why}"));
        }
        kept.is_ok()
    }

    /// `next`, or, where that is the end of a run whose work is done, the guide it wrote on read back to its root first: once a run, and
    /// only where there is something to answer.
    fn reads_back(&self, conversation: &str, next: Next, memo: Memo) -> Next {
        let done = matches!(&next, Next::End { why: None, reason } if reason == core::DONE);
        if !done || held(&self.0.read_back).contains(conversation) {
            return next;
        }
        let mut wrote: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for w in self.reviews().of(conversation).into_iter().filter(|w| w.kind == BOOK && w.state != UNDONE) {
            wrote.entry(w.path).or_default().extend(w.entries.into_iter().map(|e| e.id));
        }
        let mut found = Vec::new();
        for (path, chapters) in &wrote {
            // One that cannot be read says nothing here: the tool says so to whoever writes it.
            let book = self.0.files.read(path).and_then(|text| guide_book::read(Some(&text)));
            found.extend(book.map(|book| read_back::of(&book, chapters)).unwrap_or_default());
        }
        let words = read_back::cue(&found);
        if words.is_empty() {
            return next;
        }
        held(&self.0.read_back).insert(conversation.to_string());
        let line = format!("crew {conversation}: the guide was read back, {} to answer", found.len());
        self.0.app.event(&line);
        Next::Cue { words: format!("{}{words}", core::LEAD), memo: Memo { cues: memo.cues.wrapping_add(1), ..memo } }
    }

    /// The reason a run ends for, said to Claude where the supervisor gave it up.
    fn ends(&self, conversation: &str, why: Option<String>, reason: String) -> String {
        if let Some(why) = why {
            let line = format!("crew {conversation}: {why}");
            self.0.app.event(&line);
            self.0.app.tell(kind::NOTICE, &line, &[format!("crew:{conversation}")]);
        }
        reason
    }

    /// Looks a moment later whether `conversation`'s root is idle, and does `then` once it is. An answer begun meanwhile is looked
    /// at as it ends, and this look lets go (B1301). A summary under way is waited for, and so is the answer to a turn of Claude's
    /// just written. Whether it could not be begun.
    fn looks(&self, conversation: &str, then: Then) -> bool {
        let look = LOOKS.fetch_add(1, Ordering::Relaxed);
        held(&self.0.looks).insert(conversation.to_string(), look);
        let (crews, to) = (self.clone(), conversation.to_string());
        let looks = move || {
            let mut waited = 0;
            let on = loop {
                thread::sleep(CUE_DELAY);
                if !crews.still_looks(&to, look) {
                    return;
                }
                match crews.0.app.panel_is(&to) {
                    Panel::Working => {}
                    Panel::Idle if waited < CLAUDES_TURN && crews.claude_waits(&to) => waited += 1,
                    on => break on,
                }
            };
            crews.looked(&to, look, on == Panel::Idle, then);
            held(&crews.0.looks).retain(|of, own| *of != to || *own != look);
        };
        thread::Builder::new().name("neue-crew-cue".into()).spawn(looks).is_err()
    }

    /// `waitsOut(conversation, …)`: its root cued again once its provider had `time` to come back, and its conversation is in the
    /// panel, for a wait is long and another may be opened meanwhile. What the person writes there is answered at once, and that
    /// answer's end decides anew. Over before that at a stop, where its budget is spent, and where its connection `on` is gone.
    /// Whether the wait could not be begun.
    fn waits_for_it(&self, conversation: &str, on: Option<String>, time: Duration) -> bool {
        let until = self.now().saturating_add(i64::try_from(time.as_millis()).unwrap_or(i64::MAX));
        let look = LOOKS.fetch_add(1, Ordering::Relaxed);
        held(&self.0.looks).insert(conversation.to_string(), look);
        held(&self.0.waits).insert(conversation.to_string(), until);
        self.0.app.changed();
        let (crews, to) = (self.clone(), conversation.to_string());
        let waits = move || {
            let (begun, step) = (Instant::now(), CUE_DELAY.min(*held(&crews.0.waits_for)));
            loop {
                thread::sleep(step);
                if !crews.still_looks(&to, look) {
                    return;
                }
                let gone = on.as_ref().is_some_and(|on| crews.0.app.prefs().connections.iter().all(|c| c.id != *on));
                if gone {
                    return crews.root_done(&to, Some(core::UNREACHED));
                }
                if crews.budgeted(&to).is_none_or(|crew| crew.limited().is_some()) {
                    return crews.root_done(&to, Some(core::SPENT));
                }
                let due = begun.elapsed() >= time || crews.now() >= until;
                if due && crews.0.app.panel_is(&to) == Panel::Idle {
                    break;
                }
            }
            held(&crews.0.waits).remove(&to);
            if crews.looks(&to, Then::Waited(on)) {
                crews.root_done(&to, Some(UNSENT));
            }
        };
        let unbegun = thread::Builder::new().name("neue-crew-waits".into()).spawn(waits).is_err();
        if unbegun {
            held(&self.0.waits).remove(conversation);
        }
        unbegun
    }

    /// Its provider answers: a wait for it from here on is the first again.
    pub(crate) fn answers(&self, conversation: &str) {
        held(&self.0.waits_in_row).remove(conversation);
    }

    /// Another number of waits in a row that ends a run: a test's.
    pub fn waits_most(&self, most: u32) {
        self.0.waits_most.store(most, Ordering::Relaxed);
    }

    /// Until when `conversation`'s root waits for its provider; none where it does not.
    #[must_use]
    pub fn waits(&self, conversation: &str) -> Option<i64> {
        held(&self.0.waits).get(conversation).copied()
    }

    /// Another time for it: a test's.
    pub fn waits_for(&self, time: Duration) {
        *held(&self.0.waits_for) = time;
    }

    /// Other waits for the agents ([`super::agent::TRIES`]): a test's.
    pub fn tries_after(&self, waits: &[i64]) {
        *held(&self.0.tries) = waits.to_vec();
    }

    /// Whether `look` is still the one to come: nobody stopped the crew, and no answer began.
    fn still_looks(&self, conversation: &str, look: u64) -> bool {
        held(&self.0.looks).get(conversation) == Some(&look)
    }

    /// `then` done for a root that is idle in the panel, or not `there` any more.
    fn looked(&self, conversation: &str, look: u64, there: bool, then: Then) {
        let app = &self.0.app;
        if self.budgeted(conversation).is_none() {
            return;
        }
        // Where one could not be sent since an answer had just begun, that answer's end decides.
        let sent = |words: &str| app.cue(conversation, words, &self.began_on(conversation));
        if !matches!(then, Then::Over(..)) && self.changed_hands(conversation) {
            let why = Some(MOVED.to_string());
            return self.root_done(conversation, Some(&self.ends(conversation, why, MOVED.to_string())));
        }
        match then {
            Then::Over(why, reason) => self.root_done(conversation, Some(&self.ends(conversation, why, reason))),
            // Another conversation was opened in that moment: it waits on.
            Then::Waited(on) if !there => {
                if self.waits_for_it(conversation, on, Duration::ZERO) {
                    self.root_done(conversation, Some(UNSENT));
                }
            }
            Then::Cue(..) | Then::Judged(_) if !there => {
                let why = "the supervisor's cue found the crew stopped or another conversation open";
                self.root_done(conversation, Some(why));
            }
            Then::Cue(words, memo) => {
                // Remembered before it is sent, for its answer may be over at once; one that was not sent counts for nothing.
                let was = held(&self.0.memos).insert(conversation.to_string(), memo);
                if sent(&words) {
                    let line = format!("the supervisor cued its root to carry on (cue {})", memo.cues);
                    return app.event(&format!("crew {conversation}: {line}"));
                }
                match was {
                    Some(was) => held(&self.0.memos).insert(conversation.to_string(), was),
                    None => held(&self.0.memos).remove(conversation),
                };
                if self.still_looks(conversation, look) {
                    self.root_done(conversation, Some(UNSENT));
                }
            }
            Then::Judged(work) => {
                let Judging { run, piece, turns, or, parts } = *work;
                let judged = app.judges(&run, &piece, turns);
                if let Some((run, _)) = &judged {
                    self.keeps(conversation, run);
                }
                let then = match (judged, or) {
                    (Some((run, Turn::Cue(words))), _) => {
                        app.event(&format!("crew {conversation}: it works on the goal {}", run.goal));
                        let was = held(&self.0.memos).get(conversation).copied().unwrap_or_default();
                        Then::Cue(core::lead(&words), Memo { cues: was.cues.saturating_add(1), ..was })
                    }
                    (Some((_, Turn::Over(_))), Next::Cue { words, memo }) if parts => Then::Cue(words, memo),
                    (Some((_, Turn::Over(why))), _) => Then::Over(None, why),
                    (_, Next::Cue { words, memo }) => Then::Cue(words, memo),
                    (_, Next::End { why, reason }) => Then::Over(why, reason),
                };
                // Its goals are over: what it wrote of the guide is read back first, as at the end of a run without any.
                let then = if let Then::Over(None, reason) = then {
                    let memo = held(&self.0.memos).get(conversation).copied().unwrap_or_default();
                    match self.reads_back(conversation, Next::End { why: None, reason: core::DONE.to_string() }, memo) {
                        Next::Cue { words, memo } => Then::Cue(words, memo),
                        Next::End { .. } => Then::Over(None, reason),
                    }
                } else {
                    then
                };
                // The person may have stopped it, or written there, while it was judged.
                if self.still_looks(conversation, look) {
                    self.looked(conversation, look, there, then);
                }
            }
            Then::Waited(_) => {
                if sent(&core::waited()) {
                    app.event(&format!("crew {conversation}: the supervisor cued its root after the wait"));
                } else if self.still_looks(conversation, look) {
                    self.root_done(conversation, Some(UNSENT));
                }
            }
            Then::Resume if !there => self.root_waits(conversation),
            Then::Resume => {
                let words = "The app closed while you were answering, and your swarm was taken up again: carry on where you were.";
                let owed = self.root_cut_off(conversation) == Some(true);
                if owed && !sent(&core::lead(words)) && self.still_looks(conversation, look) {
                    self.root_waits(conversation);
                }
            }
        }
    }

    /// Whether the conversation ends in a turn of Claude's whose answer has not begun.
    fn claude_waits(&self, conversation: &str) -> bool {
        let session = self.0.app.session(conversation);
        session.is_some_and(|s| s.turns.last().is_some_and(|t| t.role == Role::User && t.by == operator_words::BY))
    }

    /// Claude is told that a root the app closed under waits for its conversation.
    fn root_waits(&self, conversation: &str) {
        let words = format!(
            "swarm {conversation}'s root was cut off when the app closed: open its conversation in the panel to carry it on"
        );
        self.0.app.tell(kind::NOTICE, &words, &[format!("crew:{conversation}")]);
    }

    /// Whether the app closed on `conversation`'s root before the end of its answer was looked at, and nothing was heard of it since: where the
    /// answer is whole, nobody has asked yet what comes after it.
    pub(super) fn owes_a_look(&self, conversation: &str) -> bool {
        let of_root = |e: &&CrewEntry| e.kind == crew_log::ROOT_BUSY || e.kind == crew_log::ROOT_IDLE;
        let closed_on =
            |crew: &Crew| crew.entries().iter().rfind(of_root).is_some_and(|e| e.text == crew_clock::CLOSED);
        !self.is_scheduled(conversation) && self.budgeted(conversation).as_ref().is_some_and(closed_on)
    }

    /// Whether something of its profile's parts or its plan is open still.
    pub(super) fn has_open(&self, conversation: &str) -> bool {
        let parts = self.profile_of(conversation).map(|profile| profile.sanitised().parts).unwrap_or_default();
        !core::open(&parts, &self.0.app.plan(conversation)).is_empty()
    }

    /// Whether a schedule began it: its brief is answered by nobody there, and its agent's report is all that comes.
    pub(super) fn is_scheduled(&self, conversation: &str) -> bool {
        self.0.app.session(conversation).is_some_and(|s| s.turns.first().is_some_and(|t| t.by == schedules::BY))
    }

    /// Whether a conversation stands in the middle of an answer: its last turn is words or results nobody answered yet, or calls
    /// nobody ran. None for one that is not kept.
    pub(super) fn root_cut_off(&self, conversation: &str) -> Option<bool> {
        let session = self.0.app.session(conversation)?;
        let last = session.turns.last()?;
        if last.by == schedules::BY {
            return Some(false);
        }
        Some(last.role != Role::Assistant || !last.tool_uses().is_empty())
    }

    /// `resumeRoot(conversation)`: a crew taken up again after the app closed under it: its root's own answer was cut off too.
    /// Cued to carry on when its profile goes on by itself and its conversation is the panel's and idle; else Claude is told,
    /// and it waits for the conversation to be opened.
    pub(super) fn resume_root(&self, conversation: &str) {
        if !self.profile_of(conversation).is_some_and(|profile| profile.sanitised().resume) {
            return;
        }
        // One that waits for its provider is cued by its wait, whose own look may be under way already (B1412).
        let cued = self.waits(conversation).is_some() || held(&self.0.looks).contains_key(conversation);
        let cut_off = self.root_cut_off(conversation);
        let night = cut_off == Some(false) && (self.goes_on_by_itself(conversation) || self.owes_a_look(conversation));
        if cued || !(cut_off == Some(true) || night) {
            return;
        }
        // Cut off with its budget spent, there is nothing it may still do.
        if cut_off == Some(true) && self.budgeted(conversation).is_some_and(|crew| crew.limited().is_some()) {
            return self.root_done(conversation, Some(core::SPENT));
        }
        match self.0.app.panel_is(conversation) {
            Panel::Idle => {}
            // Another conversation is in the panel, or none: it goes on beside that, as the person's Start said it would.
            Panel::Elsewhere if self.0.app.takes_up(conversation) => {}
            // An answer or a summary under way there is somebody at work: no look waits through it.
            _ => return self.root_waits(conversation),
        }
        if night {
            // Its answer had landed: what comes after it is asked now, as it would have been then.
            if let Some(session) = self.0.app.session(conversation) {
                self.root_answered(&session, Answered::default());
            }
            return;
        }
        if self.looks(conversation, Then::Resume) {
            self.root_waits(conversation);
        }
    }
}

/// `startCrew(brief, profile, by)`: what the root of a crew the person starts is told: what it is, what it may change, and that
/// its writes are reviewed. `deck` names a deck by its id; `by` is who started it when it was not the person's own hand.
#[must_use]
pub fn opening(brief: &str, profile: &RunProfile, by: Option<&str>, deck: &dyn Fn(&str) -> Option<String>) -> String {
    // Who asked: the person's own Start, or Claude at their desk acting for them.
    let asker = by.map_or("the person started".to_string(), |by| format!("Claude started for the person ({by})"));
    let sane = profile.sanitised();
    let plan = if sane.parts.is_empty() {
        String::new()
    } else {
        let parts: Vec<String> = sane.parts.iter().enumerate().map(|(n, p)| format!("{}. {p}", n + 1)).collect();
        format!(
            " Its parts: {} Keep your plan with todo_write and mark each part [x], in its own words, once it is done: the run goes on while one is open.",
            parts.join(" ")
        )
    };
    // Said so that the root plans for it: the host and the engine hold it.
    let inside = if sane.inside_only {
        " It reads nothing from outside the app: no web, rulings, community lists, course pages or provider search; work from the app and the person's words."
    } else {
        ""
    };
    format!(
        "{}\n\n(A swarm run {asker}, under '{}' with a budget of {}. It may change {}; your writes and your agents' are kept for the person's review (Keep or Undo), and one made after reading outside the app waits for a Keep.{inside} Split the work among agents with agent_spawn where parts can go at once, join their reports, and answer.{plan})",
        kotlin::trim(brief),
        profile.name,
        profile.budget.words(),
        profile.may_change(deck),
    )
}
