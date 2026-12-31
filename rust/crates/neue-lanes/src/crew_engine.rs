//! R6.5a's `crew-engine`, in the shape `ParityCrewEngine.kt` wrote Kotlin's answers: a crew's supervisor hosted by a clock
//! of the lane's own. What Kotlin's coroutines do between them is done here by [`Host`]: it does each effect the engine
//! hands it, and plays the root's script and each task's until they wait.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::chat::Usage;
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::{Claim, ClaimBoard};
use neue_core::ai::crew::crew_budget::CrewBudget;
use neue_core::ai::crew::crew_engine::{
    Board, Call, CrewEngine, Effect, End, Gate, Made, Outcome, Seams, Spawn, Waiting, Work,
};
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskView};
use neue_core::ai::crew::crew_log::{self, CrewEntry, ROOT};
use neue_core::ai::crew::crew_rules::CrewBounds;
use neue_core::ai::crew::run_profile::{self, RunBudget};
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::guide::words;

type Said = Arc<Mutex<Vec<Value>>>;

/// A role that starts others, as no shipped role does.
pub fn lead() -> AgentRole {
    AgentRole {
        name: "lead".to_string(),
        spawns: ["scout", "worker", "lead"].map(str::to_string).to_vec(),
        steps: 9,
        most_steps: 20,
        ..agent_role::scout()
    }
}

fn role(name: &str) -> Option<AgentRole> {
    match name {
        "lead" => Some(lead()),
        "scout" => Some(agent_role::scout()),
        "worker" => Some(agent_role::worker()),
        "keeper" => Some(agent_role::keeper()),
        _ => None,
    }
}

pub fn double(x: Option<f64>) -> Value {
    x.map_or(Value::Null, double_bits)
}

pub fn usage(u: &Usage) -> Value {
    json!([u.input, u.output, u.cache_read, u.cache_write, double(u.cost_usd)])
}

pub fn view(t: &TaskView) -> Value {
    json!([
        t.id,
        t.parent,
        t.role,
        t.brief,
        t.state.word(),
        t.progress,
        t.report,
        t.why,
        t.lane,
        t.model,
        t.served,
        t.part,
        t.steps,
        usage(&t.spent),
        t.spawned_at,
        t.ended_at,
        t.resumable,
        t.waiting_on,
        t.claims,
        t.waiting_for,
    ])
}

pub fn snapshot(s: &CrewSnapshot) -> Value {
    json!({
        "tasks": s.tasks.iter().map(view).collect::<Vec<_>>(),
        "spent": usage(&s.spent),
        "seq": s.last_seq,
        "profile": s.profile.as_ref().map(|p| run_profile::encode(p).expect("a profile")),
        "limit": s.limit,
        "asking": s.asking,
        "overrun": usage(&s.overrun),
        "begun": s.begun_at,
        "unpriced": s.unpriced,
        "paused": s.paused_ms,
        "over": s.over,
        "why": s.over_why,
    })
}

fn lines(entries: &[CrewEntry]) -> Value {
    json!(entries.iter().map(|e| crew_log::line(e).expect("a line")).collect::<Vec<_>>())
}

/// "write playbook:a" or "read playbook:a", whether or not it is a thing a claim can hold.
pub fn claim(word: &str) -> Claim {
    let resource = word.strip_prefix("write ").unwrap_or(word);
    Claim::new(resource.strip_prefix("read ").unwrap_or(resource), word.starts_with("write "))
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok()))
}

fn ms(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("no time: {v}"))
}

fn small(v: &Value) -> i32 {
    i32::try_from(ms(v)).expect("an Int")
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

pub fn spend(v: &Value) -> Usage {
    Usage {
        input: ms(&v[0]),
        output: ms(&v[1]),
        cache_read: ms(&v[2]),
        cache_write: ms(&v[3]),
        cost_usd: number(&v[4]),
        ..Usage::default()
    }
}

/// Who plays a script, and what it waits for.
struct Actor {
    steps: VecDeque<Value>,
    waits: Waits,
}

#[derive(Debug, Clone, PartialEq)]
enum Waits {
    Nothing,
    Time,
    /// Time, and nobody can wake it: it does not hear that it is stopped.
    Deaf,
    /// The engine's word on a call, and what is done once it may go on.
    Call(Call, Then),
    /// A tool's own time, and the words it breaks with.
    Tool(Option<String>),
    ForEver,
}

#[derive(Debug, Clone, PartialEq)]
enum Then {
    GoOn,
    /// The tool runs this long, and may break.
    Tool(i64, Option<String>),
    /// The answer is said.
    Say,
}

#[derive(Debug, Clone, PartialEq)]
enum Due {
    Actor(String),
    Answer,
    Stopped(Call),
}

struct Host<'a> {
    script: &'a Value,
    engine: CrewEngine,
    board: Option<Board>,
    said: Said,
    now: Arc<Mutex<i64>>,
    actors: BTreeMap<String, Actor>,
    due: Vec<(i64, u64, Due)>,
    answers: VecDeque<Value>,
    /// Calls of the root's that nobody but the script's own stop waits for.
    loose: Vec<Call>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Host<'_> {
    fn at(&self) -> i64 {
        *held(&self.now)
    }

    fn say(&self, who: &str, what: &Value) {
        held(&self.said).push(json!([self.at(), who, what]));
    }

    fn after(&mut self, ms: i64, what: Due) {
        let place = self.engine.place();
        self.due.push((self.at() + ms, place, what));
    }

    fn start(&mut self, who: &str, a: &Value) {
        let by = a.get("by").map_or_else(|| (who != ROOT).then(lead), |b| role(str_of(b)));
        let asked = role(a.get("role").map_or("scout", str_of));
        let work = a.get("work").map_or("null", str_of);
        let brief = a.get("brief").map_or_else(|| format!("Look at {work}"), |b| str_of(b).to_string());
        let claims = a.get("claims").map(words).unwrap_or_default();
        let claims = claims.iter().map(|c| claim(c)).collect();
        let now = self.at();
        let spawned = self.engine.spawn(
            Spawn {
                parent: a.get("parent").map_or(who, str_of),
                parent_role: by.as_ref(),
                role: asked.as_ref(),
                brief: &brief,
                steps: a.get("steps").map(small),
                lane: a.get("lane").map_or("api", str_of),
                model: a.get("model").map_or("", str_of),
                claims,
                wait_claims: a.get("wait").is_none_or(|w| w == true),
            },
            now,
        );
        if let Some(task) = &spawned.task {
            self.actors.insert(task.clone(), self.actor(work));
        }
        self.say(who, &json!([spawned.task, spawned.refused]));
    }

    fn actor(&self, work: &str) -> Actor {
        let steps = self.script["works"][work].as_array().cloned().unwrap_or_default();
        Actor { steps: steps.into(), waits: Waits::Nothing }
    }

    fn views(&self, who: &str, views: &[TaskView]) {
        self.say(who, &json!(views.iter().map(view).collect::<Vec<_>>()));
    }

    /// The answer of a call to the engine: what the actor waits for now.
    fn gate(&mut self, who: &str, gate: Gate, then: Then) -> Waits {
        match gate {
            Gate::Go => self.goes(who, None, then),
            Gate::Refused(why) => self.goes(who, Some(&why), then),
            Gate::Wait(call) => Waits::Call(call, then),
            Gate::Stopped => Waits::ForEver,
        }
    }

    fn goes(&mut self, who: &str, refused: Option<&str>, then: Then) -> Waits {
        match then {
            Then::GoOn => Waits::Nothing,
            Then::Say => {
                self.say(who, &json!(refused));
                Waits::Nothing
            }
            Then::Tool(..) if refused.is_some() => {
                self.say(who, &json!(refused));
                Waits::Nothing
            }
            Then::Tool(ms, breaks) => {
                self.after(ms, Due::Actor(who.to_string()));
                Waits::Tool(breaks)
            }
        }
    }

    /// Plays an actor until it waits or its script is over.
    fn play(&mut self, who: &str) {
        loop {
            let Some(actor) = self.actors.get_mut(who) else { return };
            if actor.waits != Waits::Nothing {
                return;
            }
            let Some(step) = actor.steps.pop_front() else {
                if who != ROOT {
                    self.end(who, End::Outcome(Outcome::default()));
                }
                return;
            };
            let waits = if who == ROOT { self.root(&step) } else { self.work(who, &step) };
            let Some(actor) = self.actors.get_mut(who) else { return };
            actor.waits = waits;
            // A stopped task ends where it next waits.
            if who != ROOT && !matches!(actor.waits, Waits::Nothing | Waits::Deaf) && !self.engine.goes_on(who) {
                self.end(who, End::Cancelled);
                return;
            }
        }
    }

    fn end(&mut self, task: &str, end: End) {
        self.actors.remove(task);
        self.due.retain(|(_, _, d)| *d != Due::Actor(task.to_string()));
        let now = self.at();
        self.engine.ended(task, end, now);
    }

    fn waited(&mut self, who: &str, step: &Value) -> Waits {
        let now = self.at();
        match self.engine.wait(&words(&step[1]), step[2] == true, ms(&step[3]), Some(who), now) {
            // Kotlin's wait hears that its task was stopped before it looks whether it is over; the engine says what it knows.
            Waiting::Over(views) if self.engine.is_stopped(who) && !views.is_empty() && ms(&step[3]) > 0 => {
                self.end(who, End::Cancelled);
                Waits::Nothing
            }
            Waiting::Over(views) => {
                self.views(who, &views);
                Waits::Nothing
            }
            Waiting::Wait(call) => Waits::Call(call, Then::Say),
        }
    }

    fn work(&mut self, who: &str, step: &Value) -> Waits {
        let now = self.at();
        let maybe = |i: usize| step.get(i).and_then(Value::as_str).map(str::to_string);
        let goes_on = |on: bool| if on { Waits::Nothing } else { Waits::ForEver };
        match str_of(&step[0]) {
            "sleep" => {
                self.after(ms(&step[1]), Due::Actor(who.to_string()));
                Waits::Time
            }
            "deaf" => {
                self.after(ms(&step[1]), Due::Actor(who.to_string()));
                Waits::Deaf
            }
            "hang" => Waits::ForEver,
            "part" => goes_on(self.engine.part(who, str_of(&step[1]), now)),
            "full" => {
                self.engine.transcript_full(who, now);
                Waits::Nothing
            }
            "progress" => goes_on(self.engine.progress(who, str_of(&step[1]), now)),
            "spent" => {
                let gate = self.engine.spent(who, &spend(&step[1]), &maybe(2).unwrap_or_default(), now);
                self.gate(who, gate, Then::GoOn)
            }
            "draft" => goes_on(self.engine.draft(who, str_of(&step[1]))),
            "called" => {
                let circling = self.engine.called(who, str_of(&step[1]), now);
                self.say(who, &json!(circling));
                Waits::Nothing
            }
            "tool" => {
                let gate = self.engine.tool(who, now);
                self.gate(who, gate, Then::Tool(ms(&step[1]), maybe(2)))
            }
            "limited" => {
                self.say(who, &json!(self.engine.limited()));
                Waits::Nothing
            }
            "unread" => {
                self.say(who, &json!(self.engine.unread(who)));
                Waits::Nothing
            }
            "inbox" => {
                let got = self.engine.inbox(who);
                self.say(who, &lines(&got));
                Waits::Nothing
            }
            "asks" => {
                self.engine.waiting(who, str_of(&step[1]), now);
                Waits::Nothing
            }
            "spawn" => {
                self.start(who, &step[1]);
                Waits::Nothing
            }
            "wait" => self.waited(who, step),
            "send" => {
                let why = self.engine.send(who, str_of(&step[1]), str_of(&step[2]), now);
                self.say(who, &json!(why));
                Waits::Nothing
            }
            "fail" => {
                self.end(who, End::Threw(maybe(1).unwrap_or_else(|| "IllegalStateException".to_string())));
                Waits::Nothing
            }
            "return" => {
                let report = str_of(&step[1]).to_string();
                self.end(who, End::Outcome(Outcome { report, failed: maybe(2), served: maybe(3).unwrap_or_default() }));
                Waits::Nothing
            }
            other => panic!("no such step: {other}"),
        }
    }

    fn root(&mut self, step: &Value) -> Waits {
        let now = self.at();
        match str_of(&step[0]) {
            "sleep" => {
                self.after(ms(&step[1]), Due::Actor(ROOT.to_string()));
                Waits::Time
            }
            "wait" => self.waited(ROOT, step),
            stopped @ ("wait-stopped" | "tool-stopped") => {
                let (waits, after) = if stopped == "wait-stopped" {
                    (self.waited(ROOT, step), ms(&step[4]))
                } else {
                    let gate = self.engine.before_root_tool(now);
                    (self.gate(ROOT, gate, Then::Say), ms(&step[1]))
                };
                if let Waits::Call(call, _) = waits {
                    self.loose.push(call);
                    self.after(after, Due::Stopped(call));
                }
                self.after(after, Due::Actor(ROOT.to_string()));
                Waits::Time
            }
            "tool" => {
                let gate = self.engine.before_root_tool(now);
                self.gate(ROOT, gate, Then::Say)
            }
            "spent" => {
                let gate = self.engine.root_spent(&spend(&step[1]), now);
                self.gate(ROOT, gate, Then::GoOn)
            }
            _ => {
                self.root_says(step);
                Waits::Nothing
            }
        }
    }

    /// A step of the root's that waits for nothing.
    fn root_says(&mut self, step: &Value) {
        let now = self.at();
        match str_of(&step[0]) {
            "spawn" => self.start(ROOT, &step[1]),
            "busy" => self.engine.root_busy(now),
            "done" => self.engine.root_done(step.get(1).and_then(Value::as_str), now),
            "taken" => self.engine.taken_up(step[1] == true, now),
            "cancel" => {
                let n = self.engine.cancel(&words(&step[1]));
                self.say(ROOT, &json!(n));
            }
            "cancel-all" => {
                let n = self.engine.cancel_all();
                self.say(ROOT, &json!(n));
            }
            "send" => {
                let why = self.engine.send(str_of(&step[1]), str_of(&step[2]), str_of(&step[3]), now);
                self.say(ROOT, &json!(why));
            }
            "answered" => self.engine.answered(str_of(&step[1]), step[2] == true, now),
            "inbox" => {
                let got = self.engine.inbox(str_of(&step[1]));
                self.say(ROOT, &lines(&got));
            }
            "unread-from" => {
                self.say(ROOT, &json!(self.engine.unread_from(str_of(&step[1]), str_of(&step[2]))));
            }
            "unread" => self.say(ROOT, &json!(self.engine.unread(str_of(&step[1])))),
            "resume" => {
                let task = str_of(&step[1]);
                let why = self.engine.resume(task, role(str_of(&step[2])).as_ref(), now);
                if why.is_none() {
                    self.actors.insert(task.to_string(), self.actor(str_of(&step[3])));
                }
                self.say(ROOT, &json!(why));
            }
            "unresumable" => self.engine.unresumable(str_of(&step[1]), str_of(&step[2]), now),
            "close" => self.engine.close(),
            "used" => self.say(ROOT, &double(self.engine.shown_used(now))),
            "hold" => {
                let claims: Vec<Claim> = words(&step[2]).iter().filter_map(|c| Claim::parse(c)).collect();
                let board = self.board.clone().expect("a board");
                let why = held(&board).look(str_of(&step[1]), &claims, &[]).err();
                self.say(ROOT, &json!(why));
            }
            "let" => held(self.board.as_ref().expect("a board")).release(str_of(&step[1])),
            other => panic!("no such step: {other}"),
        }
    }

    /// Everything the engine has to do now, done.
    fn settle(&mut self) {
        while let Some(effect) = self.engine.pump(self.at()) {
            self.told(effect);
        }
    }

    /// What the last call led to, and what is due by the engine's clock and was set before `place`.
    fn at_once(&mut self, place: u64) {
        while let Some(effect) = self.engine.at_once_before(self.at(), place) {
            self.told(effect);
        }
    }

    fn told(&mut self, effect: Effect) {
        match effect {
            Effect::Begin(work) => {
                let Work { task, role, brief, steps, parent, last_part } = *work;
                self.say(&task, &json!([task, role.name, brief, steps.to_string(), parent, last_part]));
                self.play(&task);
            }
            Effect::Stop(task) => {
                if self.actors.get(&task).is_some_and(|a| a.waits != Waits::Deaf) {
                    self.end(&task, End::Cancelled);
                }
            }
            Effect::Ask(question) => {
                self.say("person", &json!(question));
                match self.answers.front().map(|a| ms(&a[0])) {
                    Some(0) => self.answer(),
                    Some(after) => self.after(after, Due::Answer),
                    None => {}
                }
            }
            Effect::Unasked => {
                if self.due.iter().any(|(_, _, d)| *d == Due::Answer) {
                    self.answers.pop_front();
                }
                self.due.retain(|(_, _, d)| *d != Due::Answer);
            }
            Effect::Go(call, refused) => self.go(call, |host, who, then| host.goes(who, refused.as_deref(), then)),
            Effect::Waited(call, views) => self.go(call, |host, who, _| {
                host.views(who, &views);
                Waits::Nothing
            }),
        }
    }

    fn answer(&mut self) {
        let answer = self.answers.pop_front().expect("an answer");
        let now = self.at();
        self.engine.answer(answer[1] == "yes", now);
    }

    /// Who waited for a call goes on.
    fn go(&mut self, call: Call, then: impl FnOnce(&mut Self, &str, Then) -> Waits) {
        if self.loose.contains(&call) {
            self.loose.retain(|c| *c != call);
            self.due.retain(|(_, _, d)| *d != Due::Stopped(call));
            then(self, ROOT, Then::Say);
            return;
        }
        let waiting = self.actors.iter().find_map(|(who, a)| match &a.waits {
            Waits::Call(c, next) if *c == call => Some((who.clone(), next.clone())),
            _ => None,
        });
        let Some((who, next)) = waiting else { return };
        let waits = then(self, &who, next);
        if let Some(actor) = self.actors.get_mut(&who) {
            actor.waits = waits;
        }
        self.play(&who);
    }

    fn fire(&mut self, due: Due) {
        match due {
            Due::Answer => self.answer(),
            Due::Stopped(call) => {
                self.loose.retain(|c| *c != call);
                let now = self.at();
                self.engine.give_up(call, now);
            }
            Due::Actor(who) => {
                let stopped = self.engine.is_stopped(&who);
                let Some(actor) = self.actors.get_mut(&who).filter(|a| !stopped || a.waits == Waits::Deaf) else {
                    return;
                };
                if let Waits::Tool(breaks) = std::mem::replace(&mut actor.waits, Waits::Nothing) {
                    let now = self.at();
                    self.engine.tool_done(&who, now);
                    self.say(&who, &json!(breaks.as_deref().unwrap_or("used")));
                }
                self.play(&who);
            }
        }
    }

    /// The place of the first thing of the host's own due by `at`, now first in its list.
    fn first_due(&mut self, at: i64) -> Option<u64> {
        self.due.sort_by_key(|(due, place, _)| (*due, *place));
        self.due.first().filter(|(due, _, _)| *due <= at).map(|(_, place, _)| *place)
    }

    /// The computer's clock leaps, by what the script says, once it stands at the first of `leaps`: what is due comes no sooner.
    fn leaps(&mut self, leaps: &mut VecDeque<(i64, i64)>, next: i64) -> Option<i64> {
        let (_, by) = leaps.pop_front_if(|(at, _)| *at <= next)?;
        self.engine.leapt(by);
        for (at, _, _) in &mut self.due {
            *at += by;
        }
        for (at, _) in leaps {
            *at += by;
        }
        Some(by)
    }

    fn run(&mut self, mut until: i64) {
        let leaps = self.script["leaps"].as_array().into_iter().flatten();
        let mut leaps: VecDeque<(i64, i64)> = leaps.map(|l| (ms(&l[0]), ms(&l[1]))).collect();
        self.play(ROOT);
        self.settle();
        loop {
            let mine = self.due.iter().map(|(at, _, _)| *at).min();
            let Some(next) = self.engine.next_due().into_iter().chain(mine).min().filter(|at| *at < until) else {
                if let Some(by) = self.leaps(&mut leaps, until) {
                    until += by;
                    continue;
                }
                break;
            };
            if let Some(by) = self.leaps(&mut leaps, next) {
                until += by;
                continue;
            }
            *held(&self.now) = next;
            while let Some(place) = self.first_due(next) {
                self.at_once(place);
                // What the engine had to do first may have ended whoever this was for.
                if self.first_due(next) == Some(place) {
                    let (_, _, due) = self.due.remove(0);
                    self.fire(due);
                    self.at_once(0);
                }
            }
            self.at_once(u64::MAX);
            self.settle();
        }
        *held(&self.now) = until;
    }
}

/// `crew-engine`: a script played.
pub fn crew_engine(input: &Value) -> Value {
    let start = input.get("start").map_or(0, ms);
    let now = Arc::new(Mutex::new(start));
    let said: Said = Arc::default();
    let d = CrewBounds::default();
    let bound = |key: &str, or: i64| input["bounds"].get(key).map_or(or, ms);
    let count =
        |key: &str, or: usize| input["bounds"].get(key).map_or(or, |v| usize::try_from(ms(v)).expect("a count"));
    let bounds = CrewBounds {
        depth: i32::try_from(bound("depth", i64::from(d.depth))).expect("a depth"),
        tasks: count("tasks", d.tasks),
        lifetime: count("lifetime", d.lifetime),
        stall_ms: bound("stall", d.stall_ms),
        progress_ms: bound("progress", d.progress_ms),
        ..d
    };
    let gone = input.get("gone").map(words).unwrap_or_default();
    let board = input.get("board").map(|_| -> Board {
        let (said, now) = (Arc::clone(&said), Arc::clone(&now));
        let leak = move |by: &str| held(&said).push(json!([*held(&now), "board", by]));
        Arc::new(Mutex::new(ClaimBoard::new(Box::new(move |by| !gone.iter().any(|g| g == by)), Box::new(leak))))
    });
    let lanes = input.get("lanes").cloned().unwrap_or_default();
    let plan: Vec<(i64, Option<f64>)> =
        input["plan"].as_array().iter().flat_map(|p| p.iter()).map(|p| (ms(&p[0]), number(&p[1]))).collect();
    let clock = Arc::clone(&now);
    let made = Made {
        bounds,
        seams: Seams {
            at_once: Box::new(move |lane| lanes.get(lane).map_or(4, small)),
            plan_now: Box::new(move || plan.iter().rfind(|(at, _)| *at <= *held(&clock)).and_then(|(_, p)| *p)),
        },
        budget: input.get("budget").map(|b| CrewBudget {
            budget: RunBudget {
                kind: str_of(&b[0]).to_string(),
                minutes: small(&b[1]),
                plan_percent: small(&b[2]),
                dollars: number(&b[3]).expect("dollars"),
            },
            started: ms(&b[4]),
            plan_at_start: number(&b[5]),
        }),
        profile: input.get("profile").map(|p| run_profile::decode(p.as_str())),
        history: input.get("history").map(|h| crew_log::read(str_of(h))).unwrap_or_default(),
        board: board.clone(),
        ..Made::new("c1")
    };
    let mut host = Host {
        script: input,
        engine: CrewEngine::new(made, start).expect("a crew"),
        board,
        said,
        now,
        actors: BTreeMap::new(),
        due: Vec::new(),
        answers: input["answers"].as_array().cloned().unwrap_or_default().into(),
        loose: Vec::new(),
    };
    let steps = input["root"].as_array().expect("a root").clone().into();
    host.actors.insert(ROOT.to_string(), Actor { steps, waits: Waits::Nothing });
    let until = ms(&input["until"]);
    host.run(until);
    let until = host.at();
    let holders = host.board.as_ref().map(|b| {
        let of = |(h, cs): &(String, Vec<Claim>)| {
            std::iter::once(h.clone()).chain(cs.iter().map(ToString::to_string)).collect::<Vec<_>>()
        };
        held(b).holders().iter().map(of).collect::<Vec<_>>()
    });
    let e = &mut host.engine;
    let written = e.take_written();
    let kept: Vec<String> = written.iter().map(|w| w.seq.to_string()).collect();
    assert!(e.entries().ends_with(&written) && e.take_written().is_empty(), "each entry is handed on once");
    json!({
        "log": lines(e.entries()),
        "said": held(&host.said).clone(),
        "end": snapshot(&e.snapshot()),
        "used": double(e.shown_used(until)),
        "limited": e.limited(),
        "over": e.is_over(),
        "kept": kept.join(" "),
        "held": holders.unwrap_or_default(),
    })
}
