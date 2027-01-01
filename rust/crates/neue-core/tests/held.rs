//! `core/ai/HeldBackend.kt`'s tests, and what is Rust's own beside it: a model held to the settings as they stand (B1334,
//! B1335).

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{StopReason, Usage};
use neue_core::ai::held::{self, HeldBackend, Standing};
use neue_core::ai::queued::Queued;
use neue_core::ai::wire::provider_trouble::UNCOUNTED;
use neue_core::kotlinx;
use neue_core::stored::generated::{AiConnection, AiPrefs, TierCeiling};

/// Says its events, and turns `off` after the first `most` of them; each request's own web is kept.
struct Says(bool, Vec<BackendEvent>, usize, Arc<AtomicBool>, RefCell<Vec<bool>>);

impl ModelBackend for Says {
    fn runs_own_loop(&self) -> bool {
        self.0
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.4.borrow_mut().push(request.server_web);
        for (n, event) in self.1.iter().enumerate() {
            if n == self.2 {
                self.3.store(true, SeqCst);
            }
            emit(event.clone())?;
        }
        ControlFlow::Continue(())
    }
}

fn whole() -> BackendEvent {
    let usage = Some(Usage::default());
    BackendEvent::Finished { stop: StopReason::End, turn: None, usage, text: String::new(), served: String::new() }
}

fn seen(name: &str) -> BackendEvent {
    BackendEvent::ToolSeen { name: name.to_string(), summary: String::new() }
}

fn text(words: &str) -> BackendEvent {
    BackendEvent::TextDelta(words.to_string())
}

/// What two turns come to, `off` being one of Ai or of its web: the events told, and the web each was given.
fn told(own_loop: bool, events: &[BackendEvent], most: usize, ai: bool) -> (Vec<BackendEvent>, Vec<bool>) {
    let off = Arc::new(AtomicBool::new(false));
    let (one, two) = (off.clone(), off.clone());
    let mut held = HeldBackend {
        inner: Says(own_loop, events.to_vec(), most, off, RefCell::default()),
        ended: Box::new(move || (ai && one.load(SeqCst)).then(|| held::AI_OFF.to_string())),
        web: Box::new(move || !two.load(SeqCst)),
        web_ends: None,
    };
    let mut request = TurnRequest::new("", Vec::new(), Vec::new());
    request.server_web = true;
    let mut out = Vec::new();
    for _ in 0..2 {
        let end = held.turn(&request, None, &mut |event| {
            out.push(event);
            ControlFlow::Continue(())
        });
        assert!(end.is_continue(), "it says why, as any failure does");
    }
    let web = held.inner.4.borrow().clone();
    (out, web)
}

fn failed(why: &str) -> BackendEvent {
    BackendEvent::Failed { message: why.to_string(), auth: false, retryable: false }
}

#[test]
fn its_web_is_asked_about_at_every_round() {
    let events = [text("a"), whole()];
    assert_eq!(told(false, &events, 9, false).1, [true, true]);
    let (out, web) = told(false, &events, 1, false);
    assert_eq!((out, web), ([events.clone(), events].concat(), vec![true, false]), "the round it came in goes on");
}

#[test]
fn a_plans_app_is_ended_where_it_reaches_for_the_web_and_not_before() {
    // Its own, or one of another server's in its list.
    for web in ["WebSearch", "theirs/web_search"] {
        let events = [text("a"), seen("TodoWrite"), text("b"), seen(web), whole()];
        let lost = BackendEvent::Lost { usage: None, whole: false };
        let (out, web) = told(true, &events, 1, false);
        assert_eq!(out[..6], [&events[..4], &[lost, failed(held::WEB_CLOSED)]].concat());
        // The next is begun without it, and what it says it ran is no reach of its own.
        assert_eq!((web, out.len()), (vec![true, false], 6 + events.len()));
        assert_eq!(told(true, &events, 9, false).0.len(), 2 * events.len());
    }
}

/// One that holds its web is ended by what was tightened alone; what else takes the web does so from its next request.
#[test]
fn its_web_is_taken_from_its_next_request_where_nothing_was_tightened() {
    let off = Arc::new(AtomicBool::new(false));
    let events = [text("a"), seen("WebSearch"), whole()];
    let gone = off.clone();
    let mut held = HeldBackend {
        inner: Says(true, events.to_vec(), 1, off, RefCell::default()),
        ended: Box::new(|| None),
        web: Box::new(move || !gone.load(SeqCst)),
        web_ends: Some(Box::new(|| true)),
    };
    let mut request = TurnRequest::new("", Vec::new(), Vec::new());
    request.server_web = true;
    let mut out = Vec::new();
    for _ in 0..2 {
        let _ = held.turn(&request, None, &mut |event| {
            out.push(event);
            ControlFlow::Continue(())
        });
    }
    assert_eq!((out, held.inner.4.take()), ([events.clone(), events].concat(), vec![true, false]));
}

#[test]
fn it_is_asked_nothing_more_once_it_is_ended() {
    let events = [text("a"), text("b"), whole()];
    let lost = BackendEvent::Lost { usage: None, whole: false };
    let (out, web) = told(false, &events, 1, true);
    assert_eq!(out, [text("a"), text("b"), lost, failed(held::AI_OFF), failed(held::AI_OFF)]);
    assert_eq!(web.len(), 1, "the second was never asked");
    // An answer that came whole is kept, and paid for.
    assert_eq!(told(false, &events, 2, true).0, [text("a"), text("b"), whole(), failed(held::AI_OFF)]);
}

/// A limit is the stricter of what it was and what the person has set since; one of a connection no longer kept stays, and says
/// so elsewhere.
/// The provider has begun and nothing is said yet: ended there it is paid for, and no refusal (LATER 39).
#[test]
fn one_that_has_begun_is_paid_for_before_its_first_word() {
    let events = [BackendEvent::Begun(Usage::default()), text("a"), whole()];
    let lost = BackendEvent::Lost { usage: None, whole: false };
    let failed = |why: &str| BackendEvent::Failed { message: why.into(), auth: false, retryable: false };
    let (out, _) = told(false, &events, 0, true);
    assert_eq!(out, [events[0].clone(), lost, failed(held::AI_OFF), failed(held::AI_OFF)]);
}

#[test]
fn a_limit_only_ever_tightens() {
    let of = |id: &str, outward: &str| -> AiConnection {
        kotlinx::constant(&format!(r#"{{"id":"{id}","provider":"ollama","ceiling":{{"outward":"{outward}"}}}}"#))
    };
    let mut prefs: AiPrefs = kotlinx::constant("{}");
    for (was, now, holds) in [("allow", "off", "off"), ("off", "allow", "off"), ("ask", "allow", "ask")] {
        prefs.connections = vec![of("one", now)];
        assert_eq!(held::held_now(&of("one", was), &prefs).ceiling.outward, holds);
        assert_eq!(held::held_now(&of("two", was), &prefs).ceiling.outward, was);
    }
    let more: TierCeiling = kotlinx::constant(r#"{"write":"ask"}"#);
    let limited = held::limited(of("one", "off"), &more).ceiling;
    assert_eq!((limited.write.as_str(), limited.outward.as_str()), ("ask", "off"));
}

#[test]
fn what_was_stopped_is_said_in_one_sentence() {
    let said = |work: &[&str]| held::stopped("Ai", &work.iter().map(ToString::to_string).collect::<Vec<_>>());
    assert_eq!(said(&[]), None);
    assert_eq!(said(&["its answer"]).as_deref(), Some("Ai is off, which stopped its answer."));
    let three = said(&["its answer", "2 agents", "a match"]);
    assert_eq!(three.as_deref(), Some("Ai is off, which stopped its answer, 2 agents and a match."));
}

/// The settings as they were last told, everywhere they are read.
#[test]
fn what_is_told_once_is_known_everywhere() {
    let here = Standing::default();
    let there = here.clone();
    assert!(there.now().is_none());
    here.told(&kotlinx::constant(r#"{"enabled":false}"#));
    assert!(!there.now().expect("told").enabled);
}

/// A unit's end that is no end of its work begins with the app's own words.
#[test]
fn a_unit_is_cut_off_by_the_persons_own_choice_alone() {
    assert!(held::cut_off(held::AI_OFF) && held::cut_off(held::REMOVED));
    assert!(!held::cut_off("") && !held::cut_off(held::WEB_CLOSED) && !held::cut_off("429: Ai was turned off."));
}

/// A run makes its models one after another: one made after its connection was removed is held as the first was. One that never
/// was the person's, tried before it is kept, is asked as it is.
#[test]
fn a_connection_taken_away_is_asked_no_more_whenever_its_model_is_made() {
    let standing = Standing::default();
    let of = |id: &str| -> AiConnection { kotlinx::constant(&format!(r#"{{"id":"{id}","provider":"ollama"}}"#)) };
    let with = |all: &[&str]| AiPrefs {
        connections: all.iter().map(|id| of(id)).collect(),
        ..kotlinx::constant(r#"{"enabled":true}"#)
    };
    assert_eq!(standing.ended("one"), None, "nothing is told yet");
    standing.told(&with(&["one", "two"]));
    standing.told(&with(&["two"]));
    assert_eq!(
        [standing.ended("one"), standing.ended("two"), standing.ended("new")],
        [Some(held::REMOVED), None, None]
    );
    let says = Says(false, vec![whole()], 9, Arc::default(), RefCell::default());
    let mut model = HeldBackend::held_to(says, &of("one"), &standing);
    let mut out = Vec::new();
    let request = TurnRequest::new("", Vec::new(), Vec::new());
    let end = model.turn(&request, None, &mut |event| {
        out.push(event);
        ControlFlow::Continue(())
    });
    assert!(end.is_continue());
    assert_eq!((out, model.inner.4.borrow().len()), (vec![failed(held::REMOVED)], 0));
    standing.told(&with(&["one"]));
    assert_eq!(standing.ended("one"), None, "kept again");
    let off = AiPrefs { enabled: false, ..with(&["one"]) };
    standing.told(&off);
    assert_eq!([standing.ended("one"), standing.ended("new")], [Some(held::AI_OFF); 2]);
    assert!(held::ends(held::AI_OFF) && held::ends(held::REMOVED) && !held::ends(held::WEB_CLOSED));
    // Cut off in the middle of an answer, what it may have cost is said after it.
    assert!(held::ends(&format!("{} {UNCOUNTED}", held::REMOVED)) && !held::ends("It says: Ai was turned off."));
}
