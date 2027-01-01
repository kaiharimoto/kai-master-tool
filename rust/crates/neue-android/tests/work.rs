//! Ai at work with the app out of sight, as the phone's system is told of it: held alive while it answers, told of the end only
//! where nobody looked, and let go of with the window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use neue_android::work::{System, Work};
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::run::{Answer, Begin, Problem, Run, Told};
use neue_pages::ai::{AiState, hands};
use neue_profile::DataRoot;

static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
static OFF: AtomicBool = AtomicBool::new(false);
static NEWLY: AtomicBool = AtomicBool::new(false);
static ONE: Mutex<()> = Mutex::new(());

fn list() -> MutexGuard<'static, Vec<String>> {
    SAID.lock().unwrap_or_else(PoisonError::into_inner)
}

fn said() -> Vec<String> {
    std::mem::take(&mut *list())
}

const SYSTEM: System = System {
    holds: |words| list().push(words.map_or("let go".into(), |(title, line)| format!("{title}: {line}"))),
    answered: |title, line| list().push(format!("told {title}: {line}")),
    off: || OFF.load(Ordering::SeqCst),
    newly_off: || NEWLY.swap(false, Ordering::SeqCst),
    seen: || list().push("seen".into()),
    over: || list().push("nothing holds".into()),
};

/// A run that says what it is given to say, a thing at a time.
struct Says(Vec<Told>, Option<AiSession>);

impl Run for Says {
    fn begin(&mut self, begin: Begin) -> Result<(), String> {
        self.1 = Some(begin.session);
        Ok(())
    }
    fn next(&mut self) -> Option<Told> {
        (!self.0.is_empty()).then(|| self.0.remove(0)).map(|told| match (told, &self.1) {
            (Told::Session(said), Some(own)) => {
                let mut own = own.clone();
                own.turns.extend(said.turns);
                Told::Session(Box::new(own))
            }
            (told, _) => told,
        })
    }
    fn answer(&mut self, _: u64, _: Answer) {}
    fn stop(&mut self) -> Option<AiSession> {
        None
    }
    fn forget(&mut self) {}
    fn clear_results(&mut self, _: i32) -> bool {
        false
    }
    fn reads_queue(&self) -> bool {
        false
    }
}

fn answer(words: &str) -> Told {
    let mut session = AiSession::new("s");
    session.turns = vec![ChatTurn {
        role: Role::Assistant,
        parts: vec![Part::of_text(words)],
        ..ChatTurn::user("", None, 0, Vec::new())
    }];
    Told::Session(Box::new(session))
}

fn asked(tells: Vec<Told>) -> Host {
    let folder = DataRoot::scratch().expect("a folder");
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(folder.root())), None, Box::new(|_| {}));
    let app = &mut host.app;
    app.update_settings(|s| {
        let one: AiConnection = kotlinx::constant(
            r#"{"id":"c","provider":"custom","label":"Paper Lamp","baseUrl":"http://127.0.0.1:1/v1"}"#,
        );
        (s.ai.enabled, s.ai.active, s.ai.connections) = (true, Some("c".into()), vec![one]);
    });
    app.with(|ai: &mut AiState, _| ai.runs_on(Box::new(Says(tells, None))));
    hands::say(app, "How many lanterns?");
    host
}

#[test]
fn an_answer_is_held_alive_and_told_of_where_nobody_looks() {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    said();
    let over = || Told::Over { problem: None, out_of_steps: false };
    let mut host = asked(vec![
        Told::Event(AgentEvent::Status("Reading the deck".into())),
        answer("**Three** lanterns.\nSo."),
        over(),
    ]);
    let mut work = Work::over(SYSTEM);
    work.follow(&mut host.app);
    work.follow(&mut host.app);
    assert_eq!(said(), ["Ai is working: Answering \u{2014} you can switch apps; it carries on."], "said once");
    work.sight(&mut host.app, false);
    AiState::hear(&mut host.app);
    work.follow(&mut host.app);
    assert_eq!(said(), ["told Ai answered: Three lanterns.", "let go"], "told before it is let go of");
    work.follow(&mut host.app);
    work.sight(&mut host.app, true);
    assert_eq!(said(), ["seen"]);
}

#[test]
fn one_that_fails_says_why_one_in_sight_is_not_told_and_the_window_lets_go() {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    said();
    let failed =
        Told::Over { problem: Some(Problem { message: "No key saved.".into(), auth: true }), out_of_steps: false };
    let mut host = asked(vec![failed]);
    let mut work = Work::over(SYSTEM);
    work.sight(&mut host.app, false);
    AiState::hear(&mut host.app);
    work.follow(&mut host.app);
    assert_eq!(said(), ["told Ai stopped: No key saved."], "it never held");
    let mut host = asked(vec![Told::Over { problem: None, out_of_steps: false }]);
    let mut work = Work::over(SYSTEM);
    work.follow(&mut host.app);
    AiState::hear(&mut host.app);
    work.follow(&mut host.app);
    work.follow(&mut host.app);
    assert_eq!(said().last().map(String::as_str), Some("let go"), "whoever looks has seen it");
    work.sight(&mut host.app, false);
    work.follow(&mut host.app);
    assert!(said().is_empty(), "nor is it told later");
    let mut host = asked(Vec::new());
    work.follow(&mut host.app);
    said();
    work.ends();
    work.ends();
    assert_eq!(said(), ["let go", "nothing holds", "nothing holds"]);
}

/// Android shows no notifications of this app's: coming back to an answer that ended meanwhile, it is said once, and no more until they
/// were on again; never where no answer was missed, nor to one who never had them on (B1711).
#[test]
fn an_answer_android_could_not_tell_of_is_said_once_on_coming_back() {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let note = |host: &Host| host.app.notes.said().map(|note| note.words().to_string());
    let missed = |off: bool, newly: bool, ends: bool| {
        OFF.store(off, Ordering::SeqCst);
        NEWLY.store(newly, Ordering::SeqCst);
        let mut host = asked(if ends { vec![Told::Over { problem: None, out_of_steps: false }] } else { Vec::new() });
        let mut work = Work::over(SYSTEM);
        work.sight(&mut host.app, false);
        AiState::hear(&mut host.app);
        work.follow(&mut host.app);
        work.sight(&mut host.app, true);
        let first = note(&host);
        host.app.notes = neue_pages::shell::Notes::default();
        work.sight(&mut host.app, false);
        work.sight(&mut host.app, true);
        assert_eq!((note(&host), host.app.unnoticed), (None, off), "never twice");
        first
    };
    let said = "Ai finished while you were away. Android could not tell you: Neue's notifications are off.";
    assert_eq!(missed(true, true, true).as_deref(), Some(said));
    for (off, newly, ends) in [(true, false, true), (false, true, true), (true, true, false)] {
        assert_eq!(missed(off, newly, ends), None, "{off} {newly} {ends}");
    }
    OFF.store(false, Ordering::SeqCst);
    NEWLY.store(false, Ordering::SeqCst);
    self::said();
}
