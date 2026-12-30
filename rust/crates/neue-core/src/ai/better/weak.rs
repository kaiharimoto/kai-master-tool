//! What is weak in how Ai works, the largest loss first, counted by code from what the app records already: no model is asked, nothing
//! is proposed and nothing is changed. Each line names the files it was read from.
//!
//! **One unit.** A loss is counted in pieces of work: a run, a write, a draft, a question, a game. What is ranked by is not how many
//! were lost but how many surely were ([`Weak::loss`]): the low end of the 95 % range of the share lost, times how many there were. So two of
//! two never stand above forty of three hundred, and nothing is weighed by anybody's opinion of what matters more. A game is counted
//! beyond an even match, since half of all games are lost by somebody; and what a proven thing cost, in the things the same tokens would
//! have proven the week before. Beside each loss stands what held ([`Weak::of`]), so that fewer mistakes by doing less shows.
//!
//! **No word anybody typed.** A line names a tool, a kind of work, a gate, or a deck by its id ([`About`]), and has no place for more. An
//! opponent who is no deck of the library's is not named at all: that name was typed.
//!
//! **What cannot be read is said** ([`Found::unread`]) and what is not recorded yet too ([`Found::absent`]): neither is ever taken for
//! nothing lost. Improvements 126, 127 and 132 hand theirs in as [`Tally`].
//!
//! No file is touched and no clock is read here. Tested by `tests/weak.rs`.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::ai::chat::MODE_AGENT;
use crate::ai::crew::crew_fold::{TaskState, TaskView};
use crate::ai::crew::crew_review::{CrewWrite, KEPT, UNDONE};
use crate::ai::evidence::ledger::{Proven, Status};
use crate::ai::feedback::{self, Tap};
use crate::ai::proposals::proposals::{APPLIED, DECLINED, Proposal};
use crate::ai::swarm::keep::keep_journal::{self, JournalEntry, JournalOutcome};
use crate::ai::trace::run_trace::{FAILED, OUT_OF_STEPS, RunTrace, STOPPED};
use crate::prep::matchup_ledger;
use crate::prep::prep_model::{LOSS, SOURCE_AI, WIN};
use crate::stored::generated::TestGame;
use crate::world::world_stats::{Z95, wilson_of};

const DAY_MS: i64 = 24 * 3_600_000;
/// How far back it looks: as long as Ai's runs are kept.
pub const DAYS: i64 = 14;
/// The tools that write what Ai knows, whose failing is a claim refused. Any other tool that fails is a look that found nothing.
pub const WRITES: [&str; 6] =
    ["memory", "playbook_write", "reader_guide", "set_siding_plan", "deck_propose", "session_report"];

/// What was lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A rule was broken that had been broken before.
    RuleAgain,
    /// A write or a claim was turned back, or found wrong once it was said.
    ClaimRefused,
    /// The person said no.
    AnsweredNo,
    /// A write was kept, and taken out again.
    Undone,
    /// Work ended with nothing to show for it.
    NoGoal,
    /// A thing proven cost more than it did.
    Dear,
    /// Games lost, beyond an even match.
    GameLost,
    /// A run failed or ran out of steps.
    RunFailed,
}

impl Kind {
    /// Each, in the report's order, which two losses of one size stand in.
    pub const ALL: [Self; 8] = [
        Self::RuleAgain,
        Self::ClaimRefused,
        Self::AnsweredNo,
        Self::Undone,
        Self::NoGoal,
        Self::Dear,
        Self::GameLost,
        Self::RunFailed,
    ];
}

/// What a line is about: the app's own names and ids, and no other word.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum About {
    /// All of its kind.
    All,
    /// A tool, by its name.
    Tool(String),
    /// A kind of conversation (`AiSession.mode`).
    Work(String),
    /// An agent's role.
    Role(String),
    /// A rule or a gate, by its own name.
    Rule(String),
    /// What a crew's write was to: the kind of its resource.
    Resource(String),
    /// Heavy Swarm's drafts.
    Drafts,
    /// Ai's own answers, as they were checked.
    Answers,
    /// What Ai or a crew made, as the person marked it.
    Marked,
    /// A deck of the library's, by its id; against another, when that is one too.
    Deck(String, Option<String>),
    /// Ai's own seat against the person.
    AiSeat,
}

/// How many of a thing were lost, of how many, and where that is recorded: what another part of the app counts for itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// What it is about.
    pub about: About,
    /// How many were lost.
    pub lost: usize,
    /// Of how many.
    pub of: usize,
    /// The files that say so, under the data folder.
    pub files: Vec<String>,
}

/// Claims of one answer that were checked, by number alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Checked {
    /// When.
    pub at: i64,
    /// How many were wrong.
    pub wrong: usize,
    /// How many were settled, right or wrong.
    pub of: usize,
}

/// A record, and the file under the data folder that it was read from.
pub type From<T> = (String, T);

/// What is recorded.
#[derive(Debug, Clone, Default)]
pub struct Records {
    /// Ai's runs.
    pub runs: Vec<From<RunTrace>>,
    /// The agents' tasks.
    pub tasks: Vec<From<TaskView>>,
    /// What crews wrote.
    pub writes: Vec<From<CrewWrite>>,
    /// Heavy Swarm's journals, each whole.
    pub journals: Vec<From<Vec<JournalEntry>>>,
    /// The changes to a deck that Ai proposed.
    pub proposals: Vec<From<Proposal>>,
    /// Answers' claims, checked.
    pub checked: Vec<From<Checked>>,
    /// The person's marks.
    pub taps: Vec<From<Tap>>,
    /// What stands proven.
    pub proven: Vec<From<Proven>>,
    /// The games.
    pub games: Vec<From<TestGame>>,
    /// The library's decks, by id: only these are named.
    pub decks: HashSet<String>,
    /// The mistakes that have a rule (132); none where they are not recorded.
    pub rules: Option<Vec<Tally>>,
    /// The questions and their answers (126); none where they are not recorded.
    pub questions: Option<Vec<Tally>>,
    /// The work and the goals it moved (127); none where they are not recorded.
    pub goals: Option<Vec<Tally>>,
    /// The files that are there and could not be read.
    pub unread: Vec<String>,
}

/// One line.
#[derive(Debug, Clone, PartialEq)]
pub struct Weak {
    /// What was lost.
    pub kind: Kind,
    /// What it is about.
    pub about: About,
    /// How many were lost.
    pub lost: usize,
    /// Of how many.
    pub of: usize,
    /// How many pieces of work surely were: what it is ranked by.
    pub loss: f64,
    /// For [`Kind::Dear`], the tokens a proven thing took this week and the week before.
    pub cost: Option<(i64, i64)>,
    /// The files that say so, each once.
    pub files: Vec<String>,
}

/// What was found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    /// The lines, the largest loss first.
    pub lines: Vec<Weak>,
    /// What is not recorded yet, so that nothing is said of it.
    pub absent: Vec<Absent>,
    /// What is there and could not be read: what it holds is not counted.
    pub unread: Vec<String>,
}

/// What the app does not record yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Absent {
    /// A rule for every mistake (132). Heavy Swarm's gates are read meanwhile.
    Rules,
    /// The question tray (126). The person's No to a tool and to a proposal is read meanwhile.
    Questions,
    /// The goals (127). The agents' tasks that came to nothing are read meanwhile.
    Goals,
}

/// The losses as they are added up: by kind and what they are about.
#[derive(Default)]
struct Sums(BTreeMap<(Kind, About), (usize, usize, BTreeSet<String>)>);

impl Sums {
    /// One more piece of work, lost or not, told by `file`.
    fn one(&mut self, kind: Kind, about: About, lost: bool, file: &str) {
        self.many(kind, about, usize::from(lost), 1, file);
    }

    fn many(&mut self, kind: Kind, about: About, lost: usize, of: usize, file: &str) {
        let sum = self.0.entry((kind, about)).or_default();
        sum.0 += lost;
        sum.1 += of;
        // Those that hold a loss: the others are only what it is measured against.
        if lost > 0 {
            sum.2.insert(file.to_string());
        }
    }

    fn given(&mut self, kind: Kind, tallies: Option<&Vec<Tally>>) {
        for t in tallies.into_iter().flatten() {
            let sum = self.0.entry((kind, t.about.clone())).or_default();
            sum.0 += t.lost;
            sum.1 += t.of.max(t.lost);
            sum.2.extend(t.files.iter().cloned());
        }
    }
}

/// What is weak, of what was recorded in the [`DAYS`] before `now`.
#[must_use]
pub fn found(r: &Records, now: i64) -> Found {
    let since = now.saturating_sub(DAYS * DAY_MS);
    let within = |at: i64| (since..=now).contains(&at);
    let mut sums = Sums::default();
    runs(&mut sums, r, within);
    crews(&mut sums, r, within);
    swarm(&mut sums, r, within);
    said(&mut sums, r, within);
    games(&mut sums, r, within);
    sums.given(Kind::RuleAgain, r.rules.as_ref());
    sums.given(Kind::AnsweredNo, r.questions.as_ref());
    sums.given(Kind::NoGoal, r.goals.as_ref());
    let line = |((kind, about), (lost, of, files))| {
        let loss = lost_surely(kind, lost, of)?;
        Some(Weak { kind, about, lost, of, loss, cost: None, files: Vec::from_iter(files) })
    };
    let mut lines: Vec<Weak> = sums.0.into_iter().filter_map(line).chain(dear(r, now)).collect();
    lines.sort_by(|a, b| b.loss.total_cmp(&a.loss).then_with(|| (a.kind, &a.about).cmp(&(b.kind, &b.about))));
    let absent = [
        (r.rules.is_none(), Absent::Rules),
        (r.questions.is_none(), Absent::Questions),
        (r.goals.is_none(), Absent::Goals),
    ];
    let unread: BTreeSet<String> = r.unread.iter().cloned().collect();
    Found {
        lines,
        absent: absent.into_iter().filter(|(none, _)| *none).map(|(_, a)| a).collect(),
        unread: Vec::from_iter(unread),
    }
}

/// How many of `of` were surely lost; none where that is nothing to speak of.
fn lost_surely(kind: Kind, lost: usize, of: usize) -> Option<f64> {
    // A rule broken once has stopped the mistake: that is what it is for.
    if lost == 0 || (kind == Kind::RuleAgain && lost < 2) {
        return None;
    }
    let low = wilson_of(lost, of, Z95).0;
    let share = if kind == Kind::GameLost { low - 0.5 } else { low };
    let many = f64::from(u32::try_from(of).unwrap_or(u32::MAX));
    (share > 0.0).then_some(share * many)
}

/// Ai's runs: those that failed, the writes that were turned back, and the tools the person refused.
fn runs(sums: &mut Sums, r: &Records, within: impl Fn(i64) -> bool) {
    for (file, run) in r.runs.iter().filter(|(_, run)| within(run.started)) {
        // The person's Stop is no fault, and an agent's run is its task's, counted there.
        if run.end != STOPPED && run.mode != MODE_AGENT {
            let failed = run.end == FAILED || run.end == OUT_OF_STEPS;
            sums.one(Kind::RunFailed, About::Work(run.mode.clone()), failed, file);
        }
        for call in &run.tools {
            let tool = || About::Tool(call.name.clone());
            sums.one(Kind::AnsweredNo, tool(), call.refused, file);
            // One the run ended under was never answered.
            let answered = !call.refused && (!call.failed || call.chars > 0);
            if answered && WRITES.contains(&call.name.as_str()) {
                sums.one(Kind::ClaimRefused, tool(), call.failed, file);
            }
        }
    }
}

/// The agents' tasks that came to nothing, and what crews wrote that was undone.
fn crews(sums: &mut Sums, r: &Records, within: impl Fn(i64) -> bool) {
    for (file, task) in
        r.tasks.iter().filter(|(_, task)| task.state.ended() && within(task.ended_at.unwrap_or(task.spawned_at)))
    {
        // One cancelled was stopped by whoever wanted it stopped.
        if task.state != TaskState::Cancelled {
            sums.one(Kind::NoGoal, About::Role(task.role.clone()), task.state != TaskState::Done, file);
        }
    }
    for (file, write) in r.writes.iter().filter(|(_, write)| within(write.at)) {
        if write.state == KEPT || write.state == UNDONE {
            let kind = write.resource.split_once(':').map_or(write.resource.as_str(), |(kind, _)| kind);
            sums.one(Kind::Undone, About::Resource(kind.to_string()), write.state == UNDONE, file);
        }
    }
}

/// Heavy Swarm's drafts: what each gate turned back, what the advisor did, and what the person took out again.
fn swarm(sums: &mut Sums, r: &Records, within: impl Fn(i64) -> bool) {
    for (file, journal) in &r.journals {
        let judged: Vec<&JournalEntry> = keep_journal::decisions(journal).filter(|e| within(e.at)).collect();
        let by_code = || judged.iter().filter(|e| e.by.person.is_empty() && e.outcome != JournalOutcome::Held);
        let gate = |e: &JournalEntry| (e.outcome == JournalOutcome::Refused).then(|| e.by.gate.clone());
        let gates: BTreeSet<String> = by_code().filter_map(|e| gate(e)).filter(|gate| !gate.is_empty()).collect();
        for g in gates {
            let hit = by_code().filter(|e| gate(e).as_ref() == Some(&g)).count();
            sums.many(Kind::RuleAgain, About::Rule(g), hit, by_code().count(), file);
        }
        for e in by_code() {
            sums.one(Kind::ClaimRefused, About::Drafts, e.outcome != JournalOutcome::Kept, file);
        }
        for e in keep_journal::standing(journal).into_iter().filter(|e| within(e.at)) {
            let undone = e.outcome == JournalOutcome::Undone && !e.by.person.is_empty();
            if undone || e.outcome == JournalOutcome::Kept {
                sums.one(Kind::Undone, About::Drafts, undone, file);
            }
        }
    }
}

/// What the person said of what Ai made, and what a check of Ai's answers found.
fn said(sums: &mut Sums, r: &Records, within: impl Fn(i64) -> bool) {
    for (file, p) in r.proposals.iter().filter(|(_, p)| within(p.decided_at.unwrap_or(p.at))) {
        if p.state == APPLIED || p.state == DECLINED {
            sums.one(Kind::AnsweredNo, About::Tool("deck_propose".to_string()), p.state == DECLINED, file);
        }
    }
    let taps: Vec<Tap> = r.taps.iter().map(|(_, t)| t.clone()).collect();
    for (_, t) in feedback::latest(&taps).iter().filter(|(_, t)| within(t.at) && t.kind != feedback::NOT_NOW) {
        let file = r.taps.iter().find(|(_, of)| of.id == t.id).map_or("", |(file, _)| file);
        sums.one(Kind::AnsweredNo, About::Marked, t.kind == feedback::NOT_GOOD, file);
    }
    for (file, c) in r.checked.iter().filter(|(_, c)| within(c.at)) {
        sums.many(Kind::ClaimRefused, About::Answers, c.wrong, c.of.max(c.wrong), file);
    }
}

/// The games lost: each deck's against people, and Ai's own against the person.
fn games(sums: &mut Sums, r: &Records, within: impl Fn(i64) -> bool) {
    for (file, g) in r.games.iter().filter(|(_, g)| within(g.at) && (g.result == WIN || g.result == LOSS)) {
        if matchup_ledger::people(g) {
            let Some(deck) = g.deck_id.as_ref().filter(|deck| r.decks.contains(*deck)) else { continue };
            let lost = g.result == LOSS;
            sums.one(Kind::GameLost, About::Deck(deck.clone(), None), lost, file);
            if r.decks.contains(&g.opponent) {
                sums.one(Kind::GameLost, About::Deck(deck.clone(), Some(g.opponent.clone())), lost, file);
            }
        } else if g.source.as_deref() == Some(SOURCE_AI) {
            sums.one(Kind::GameLost, About::AiSeat, g.result == WIN, file);
        }
    }
}

/// What a proven thing cost in tokens this week, where it was more than the week before: the loss is what the same tokens would have
/// proven then. None where either week proved too little to tell.
fn dear(r: &Records, now: i64) -> Option<Weak> {
    /// The fewest proven in a week for its cost to say something.
    const ENOUGH: usize = 8;
    let week = |back: i64| {
        let (from, to) = (now.saturating_sub((back + 1) * 7 * DAY_MS), now.saturating_sub(back * 7 * DAY_MS));
        move |at: i64| from < at && at <= to
    };
    let spent = |within: &dyn Fn(i64) -> bool| -> i64 {
        r.runs
            .iter()
            .filter(|(_, run)| within(run.started))
            .fold(0, |sum: i64, (_, run)| sum.saturating_add(run.usage.input).saturating_add(run.usage.output))
    };
    let proven = |within: &dyn Fn(i64) -> bool| {
        // When it was first computed: a check made again proves nothing new.
        let first = |p: &Proven| p.proofs.iter().map(|proof| proof.at).min();
        r.proven.iter().filter(|(_, p)| p.status == Status::Checked && first(p).is_some_and(within)).count()
    };
    let (this, before) = (week(0), week(1));
    let (n, m) = (proven(&this), proven(&before));
    if n < ENOUGH || m < ENOUGH {
        return None;
    }
    let each = |spent: i64, n: usize| i64::try_from(n).map_or(0, |n| spent / n.max(1));
    let (now_each, then_each) = (each(spent(&this), n), each(spent(&before), m));
    if then_each <= 0 || now_each <= then_each {
        return None;
    }
    let would = usize::try_from(spent(&this) / then_each).ok()?;
    let fewer = would.saturating_sub(n);
    let loss = lost_surely(Kind::Dear, fewer, would)?;
    let runs = r.runs.iter().filter(|(_, run)| this(run.started) || before(run.started)).map(|(file, _)| file.clone());
    let files: BTreeSet<String> = runs.chain(r.proven.iter().map(|(file, _)| file.clone())).collect();
    let cost = Some((now_each, then_each));
    Some(Weak { kind: Kind::Dear, about: About::All, lost: fewer, of: would, loss, cost, files: Vec::from_iter(files) })
}
