//! A made-up model, made-up tools and a clock of our own, for the tests of what runs on a model. Nobody is asked anything.
#![allow(dead_code)] // Not every file of tests uses all of it.

use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use neue_ai::traces::Clock;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::queued::Queued;
use neue_core::json::{Element, Object};
use neue_net::live::Stop;

pub type Emit<'a> = &'a mut dyn FnMut(BackendEvent) -> ControlFlow<()>;
pub type Round = Box<dyn FnMut(&TurnRequest, &Stop, Emit) -> ControlFlow<()> + Send>;

/// A model whose rounds are scripted, the last one again when they run out; it keeps what each request held.
pub struct Model {
    pub rounds: VecDeque<Round>,
    pub asked: Arc<Mutex<Vec<TurnRequest>>>,
    pub stop: Stop,
    pub own_loop: bool,
}

impl ModelBackend for Model {
    fn runs_own_loop(&self) -> bool {
        self.own_loop
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: Emit,
    ) -> ControlFlow<()> {
        self.asked.lock().expect("asked").push(request.clone());
        if let Some(inbox) = inbox {
            inbox();
        }
        let mut round = self.rounds.pop_front().expect("a round");
        let end = round(request, &self.stop, emit);
        if self.rounds.is_empty() {
            self.rounds.push_back(round);
        }
        end
    }
}

pub fn says(event: impl Fn() -> BackendEvent + Send + 'static) -> Round {
    Box::new(move |_, _, emit| emit(event()))
}

pub fn finished(stop: StopReason, parts: Vec<Part>) -> BackendEvent {
    let usage = Usage { input: 10, output: 2, ..Usage::default() };
    BackendEvent::Finished {
        stop,
        turn: Some(ChatTurn::new(Role::Assistant, parts, 0)),
        usage: Some(usage),
        text: String::new(),
        served: "made-up-served".to_string(),
    }
}

/// `round`, from a provider that counts nothing: how full its window is is then worked out here.
pub fn uncounted(mut round: Round) -> Round {
    Box::new(move |request, stop, emit| {
        round(request, stop, &mut |event| match event {
            BackendEvent::Finished { stop, turn, text, served, .. } => {
                emit(BackendEvent::Finished { stop, turn, usage: None, text, served })
            }
            other => emit(other),
        })
    })
}

pub fn answer(words: &'static str) -> Round {
    says(move || finished(StopReason::End, vec![Part::of_text(words)]))
}

pub fn call(id: &str) -> Part {
    let mut input = Object::default();
    input.put("expression", Element::string("1+1"));
    let (extra, extra_from) = (None, String::new());
    Part::ToolUse(ToolUse { id: id.to_string(), name: "calculate".to_string(), input, extra, extra_from })
}

pub fn calls(ids: &'static [&'static str]) -> Round {
    says(move || finished(StopReason::ToolUse, ids.iter().map(|id| call(id)).collect()))
}

/// Waits to be stopped, as a provider that never answers does, having told what it was told to first.
pub fn hangs(first: Vec<BackendEvent>) -> (Round, Receiver<()>) {
    let (told, waiting) = channel();
    let round: Round = Box::new(move |_, stop, emit| {
        for event in &first {
            emit(event.clone())?;
        }
        told.send(()).expect("told");
        assert!(stop.wait(Duration::from_mins(1)), "nobody stopped it");
        let _ = told.send(());
        ControlFlow::Break(())
    });
    (round, waiting)
}

/// Waits for the word, then answers as `then` does.
pub fn gated(mut then: Round) -> (Round, Sender<()>) {
    let (open, gate) = channel();
    let gate = Mutex::new(gate);
    let round: Round = Box::new(move |request, stop, emit| {
        gate.lock().expect("a gate").recv().expect("opened");
        then(request, stop, emit)
    });
    (round, open)
}

pub type Runs = Box<dyn FnMut(&ToolUse) -> Result<ToolResult, Thrown> + Send>;

pub struct Tools(pub Runs);

impl ToolRunner for Tools {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        (self.0)(call)
    }
}

pub fn two() -> Tools {
    Tools(Box::new(|call| Ok(ToolResult::new(&call.id, &call.name, "2"))))
}

pub struct Ticking(pub Mutex<i64>);

impl Clock for Ticking {
    fn now(&self) -> i64 {
        let mut now = self.0.lock().expect("a clock");
        *now += 1;
        *now
    }

    fn today(&self) -> String {
        "2099-01-02".to_string()
    }
}
