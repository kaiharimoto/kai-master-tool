//! Made-up models at the Lounge's tables and in its log, whose every request is kept to be read (`LoungeAiTest`'s players, a
//! model lower).

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, StopReason, ToolUse, Usage};
use neue_core::ai::held::{HeldBackend, Standing};
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::duel::log::SeatSetup;
use neue_core::json::{Element, Object};
use neue_core::stored::generated::AiConnection;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{Connect, Connections, Ender, Learned, Model, Traces, search};
use neue_pages::shell::App;

/// `app`'s Ai on a connection of one made-up model's, and what it does.
pub fn connected(app: &mut App) -> Arc<Script> {
    let script = Arc::new(Script { costs: AtomicI64::new(100), ..Script::default() });
    let made = Made(script.clone());
    app.with(|c: &mut Connections, _| c.0 = Some(std::rc::Rc::new(made)));
    app.with(|_: &mut Duels, _| ());
    app.update_settings(|s| {
        s.ai.enabled = true;
        let c = AiConnection { id: "c".into(), provider: "custom".into(), label: "Lamp".into(), ..search() };
        s.ai.connections = vec![AiConnection { model: "made-up".into(), ..c }];
        s.ai.active = Some("c".into());
    });
    script
}

/// What the made-up models do, and what they were sent.
#[derive(Default)]
pub struct Script {
    /// Each request, by the model it was sent to: everything in it.
    pub sent: Mutex<Vec<(usize, String)>>,
    pub models: AtomicU64,
    pub let_go: AtomicU64,
    /// Its line on each turn of its own.
    pub plays: Mutex<Vec<&'static str>>,
    /// An answer waits for as long as this is so.
    pub holds: AtomicBool,
    /// A conversation looks at the table before it answers.
    pub looks: AtomicBool,
    /// No answer comes, at a table either.
    pub stuck: AtomicBool,
    /// A word is on its way as it is let go of, and the rest comes after.
    pub speaks: AtomicBool,
    /// The provider never says what an answer spent.
    pub silent: AtomicBool,
    /// It fails, and says back all it was sent; who goes first it still chooses.
    pub repeats: AtomicBool,
    /// What a request reads.
    pub costs: AtomicI64,
}

impl Script {
    pub fn all(&self) -> Vec<(usize, String)> {
        self.sent.lock().unwrap().clone()
    }

    pub fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

    /// Everything one model was sent, in all its requests.
    pub fn read_by(&self, model: usize) -> String {
        self.all().into_iter().filter(|(m, _)| *m == model).map(|(_, words)| words).collect::<Vec<_>>().join("\n")
    }

    /// The models whose instructions have some words in them.
    pub fn told(&self, words: &str) -> Vec<usize> {
        let mut found: Vec<usize> =
            self.all().iter().filter(|(_, said)| said.contains(words)).map(|(m, _)| *m).collect();
        found.dedup();
        found.sort_unstable();
        found.dedup();
        found
    }
}

pub struct Made(pub Arc<Script>);

impl Connect for Made {
    fn model(&self, app: &App, connection: &AiConnection, _: &[ToolSpec]) -> Result<Box<dyn Model>, String> {
        let id = usize::try_from(self.0.models.fetch_add(1, Ordering::SeqCst)).unwrap();
        Ok(Box::new(Opens(id, self.0.clone(), connection.clone(), app.ai_now.clone())))
    }

    fn keeps(&self) -> Arc<dyn Fn(&AiSession) + Send + Sync> {
        Arc::new(|_| panic!("a room's conversation is never kept among the person's"))
    }

    fn traces(&self, _: &str, _: &str, _: &AiConnection) -> Option<Box<dyn Traces>> {
        None
    }

    fn learned(&self, _: &App, dealt: &SeatSetup) -> Learned {
        let deck = dealt.deck_id.as_deref().unwrap_or_default();
        Learned {
            guide: format!("What is known of {deck}: the lamp goes first."),
            playbook: None,
            studied: Some(Box::new(|tool, _| Some(format!("Read by {tool}.")))),
        }
    }
}

/// Held to the person's settings, as every model of the app's is.
struct Opens(usize, Arc<Script>, AiConnection, Standing);

impl Drop for Opens {
    fn drop(&mut self) {
        self.1.let_go.fetch_add(1, Ordering::SeqCst);
    }
}

impl Model for Opens {
    fn room(&self) -> i32 {
        0
    }

    fn open(&mut self) -> (Box<dyn ModelBackend>, Ender) {
        let ended = Arc::new(AtomicBool::new(false));
        let backend = Backend { id: self.0, script: self.1.clone(), ended: ended.clone() };
        let held = HeldBackend::held_to(backend, &self.2, &self.3);
        (Box::new(held), Arc::new(move || ended.store(true, Ordering::SeqCst)))
    }
}

struct Backend {
    id: usize,
    script: Arc<Script>,
    ended: Arc<AtomicBool>,
}

fn words_of(turn: &ChatTurn) -> String {
    let one = |part: &Part| match part {
        Part::Text(t) => t.text.clone(),
        Part::ToolResult(r) => r.content.clone(),
        _ => String::new(),
    };
    turn.parts.iter().map(one).collect::<Vec<_>>().join("\n")
}

impl ModelBackend for Backend {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let history: Vec<String> = request.history.iter().map(words_of).collect();
        self.script.sent.lock().unwrap().push((self.id, format!("{}\n{}", request.system, history.join("\n"))));
        let answers = |t: &ChatTurn| t.parts.iter().any(|p| matches!(p, Part::ToolResult(_)));
        let at = request.history.iter().rposition(|t| t.role == Role::User && !answers(t)).unwrap();
        let asked = &history[at];
        let ran = request.history[at..].iter().filter(|t| answers(t)).count();
        let head = asked.lines().next().unwrap_or_default();
        let act = |line: &str| {
            let mut input = Object::default();
            input.push("ops", Element::Array(line.split(';').map(Element::string).collect()));
            Some(("duel_act", input))
        };
        let call = match (ran, head) {
            (0, head) if head.contains(" asks: ") => {
                self.script.looks.load(Ordering::SeqCst).then(|| ("duel_state", Object::default()))
            }
            (0, head) if head.contains("\u{b7} choose]") => act("go first"),
            (0, head) if head.contains("\u{b7} resolve]") => act("resolve"),
            (0, head) if head.contains("\u{b7} play]") => {
                let mut plays = self.script.plays.lock().unwrap();
                let line = if plays.is_empty() { "end" } else { plays.remove(0) };
                act(line)
            }
            (0, _) => act("pass"),
            _ => None,
        };
        let usage = Usage { input: self.script.costs.load(Ordering::SeqCst), ..Usage::default() };
        if call.is_none() {
            emit(BackendEvent::TextDelta("Heard: ".into()))?;
        }
        if self.script.repeats.load(Ordering::SeqCst) && !head.contains("\u{b7} choose]") {
            let message = format!("bad request: {}\n{}", request.system, history.join("\n"));
            return emit(BackendEvent::Failed { message, auth: false, retryable: false });
        }
        let holds = || {
            let asks = self.script.holds.load(Ordering::SeqCst) && head.contains(" asks: ");
            asks || self.script.stuck.load(Ordering::SeqCst)
        };
        while holds() {
            if self.ended.load(Ordering::SeqCst) {
                return ControlFlow::Break(());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.script.speaks.load(Ordering::SeqCst) {
            emit(BackendEvent::TextDelta("So. ".into()))?;
        }
        let (stop, part) = match call {
            None => (StopReason::End, Part::of_text(&format!("Heard: {head}"))),
            Some((name, input)) => {
                let (id, name) = (format!("t{}", request.history.len()), name.to_string());
                let call = ToolUse { id, name, input, extra: None, extra_from: String::new() };
                (StopReason::ToolUse, Part::ToolUse(call))
            }
        };
        let turn = Some(ChatTurn::new(Role::Assistant, vec![part], 0));
        emit(BackendEvent::Finished {
            stop,
            turn,
            usage: (!self.script.silent.load(Ordering::SeqCst)).then_some(usage),
            text: String::new(),
            served: String::new(),
        })
    }
}
