//! A seat of Ai against Ai whose model goes round by itself, a plan's command-line app: it asks for its tools at a server of the
//! seat's own, on that server's thread, and the match's thread answers, which alone holds the table. So a seat's program is told
//! its own seat alone, whatever it asks, and what a cue may take is held here as it is for a model the match goes round with.
//!
//! A call is answered only while its own seat's cue is under way: nothing a program does late, or between two cues, moves a card.

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use neue_core::ai::agent_loop::{BackendEvent, Thrown, ToolRunner};
use neue_core::ai::chat::{ToolResult, ToolUse};

/// Said to a call that comes when nobody waits for its seat.
pub const NOT_NOW: &str =
    "Not run: the table is not waiting for you. Stop here; you are told when it is your move again.";
/// Said to a call past what a cue may take.
pub const TOO_MANY: &str = "Not run: that is as many calls as one cue may take. Say in a line what you did and stop; you are told when it is your move again.";

/// What comes to the match's thread while a seat's program works.
enum Heard {
    Event(BackendEvent),
    Call(ToolUse, Sender<ToolResult>),
    Over,
}

/// The way from a seat's server to the match's thread: open while the seat's cue is under way, and shut in between.
#[derive(Clone, Default)]
pub struct SeatCalls(Arc<Mutex<Option<Sender<Heard>>>>);

/// What a cue may take.
pub(super) struct Bounds<'a> {
    /// Calls.
    pub most: usize,
    /// Whether its time is up, or the person stopped the match.
    pub over: &'a dyn Fn() -> bool,
    /// Ends the program.
    pub ends: &'a dyn Fn(),
}

/// Shut again however the cue ends.
struct Open<'a>(&'a SeatCalls);

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.set(None);
    }
}

fn refused(call: &ToolUse, why: &str) -> ToolResult {
    ToolResult { is_error: true, ..ToolResult::new(&call.id, &call.name, why) }
}

impl SeatCalls {
    fn set(&self, to: Option<Sender<Heard>>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = to;
    }

    /// `call` run at the seat's table, waited for on the thread that asks.
    #[must_use]
    pub fn ask(&self, call: &ToolUse) -> ToolResult {
        let to = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let (back, answer) = channel();
        let asked = to.is_some_and(|to| to.send(Heard::Call(call.clone(), back)).is_ok());
        // Nobody answers what was still waiting as the cue ended.
        let answer = if asked { answer.recv().ok() } else { None };
        answer.unwrap_or_else(|| refused(call, NOT_NOW))
    }

    /// `works` done on a thread of its own, everything it says told to `emit` and every call of its seat's answered by `tools`,
    /// both here. It is stopped where it is told to go no further.
    pub(super) fn answered(
        &self,
        tools: &mut dyn ToolRunner,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
        bounds: &Bounds<'_>,
        works: impl FnOnce(&mut dyn FnMut(BackendEvent) -> ControlFlow<()>) -> ControlFlow<()> + Send,
    ) -> ControlFlow<()> {
        let (to, heard) = channel();
        let stopped = &AtomicBool::new(false);
        self.set(Some(to.clone()));
        let _open = Open(self);
        thread::scope(|scope| {
            let working = move || {
                // Told as it ends, however it does.
                struct Ends(Sender<Heard>);
                impl Drop for Ends {
                    fn drop(&mut self) {
                        let _ = self.0.send(Heard::Over);
                    }
                }
                let to = Ends(to);
                works(&mut |event| {
                    if stopped.load(Ordering::Relaxed) || to.0.send(Heard::Event(event)).is_err() {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                })
            };
            let program = match thread::Builder::new().name("a seat's program".into()).spawn_scoped(scope, working) {
                Ok(program) => program,
                Err(why) => {
                    let message = format!("No thread could be started: {why}");
                    return emit(BackendEvent::Failed { message, auth: false, retryable: false });
                }
            };
            let mut made = 0;
            for said in &heard {
                match said {
                    Heard::Event(event) => {
                        if !stopped.load(Ordering::Relaxed) && emit(event).is_break() {
                            stopped.store(true, Ordering::Relaxed);
                            (bounds.ends)();
                        }
                    }
                    Heard::Call(call, back) => {
                        let answer = if stopped.load(Ordering::Relaxed) || (bounds.over)() {
                            refused(&call, NOT_NOW)
                        } else if made >= bounds.most {
                            refused(&call, TOO_MANY)
                        } else {
                            made += 1;
                            tools.run(&call).unwrap_or_else(|Thrown { message, kind }| {
                                refused(&call, &format!("Failed: {}", message.unwrap_or(kind)))
                            })
                        };
                        // Whoever asked may be gone.
                        let _ = back.send(answer);
                    }
                    Heard::Over => break,
                }
            }
            let over = program.join().unwrap_or(ControlFlow::Break(()));
            if stopped.load(Ordering::Relaxed) { ControlFlow::Break(()) } else { over }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use neue_core::json::Object;

    use super::*;

    fn call(id: &str) -> ToolUse {
        ToolUse {
            id: id.into(),
            name: "duel_act".into(),
            input: Object::default(),
            extra: None,
            extra_from: String::new(),
        }
    }

    /// A table that says which calls it ran.
    #[derive(Default)]
    struct Table(Vec<String>);

    impl ToolRunner for Table {
        fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
            self.0.push(call.id.clone());
            if call.id == "throws" {
                return Err(Thrown { message: Some("the table broke".into()), kind: "Exception".into() });
            }
            Ok(ToolResult::new(&call.id, &call.name, "Made."))
        }
    }

    fn word(of: &str) -> BackendEvent {
        BackendEvent::TextDelta(of.into())
    }

    const ON: ControlFlow<()> = ControlFlow::Continue(());

    /// Its calls are answered here while its cue is under way, and what it says is heard in its order; before and after, none is.
    #[test]
    fn a_call_is_answered_only_while_its_seat_is_cued() {
        let (calls, mut table, mut heard) = (SeatCalls::default(), Table::default(), Vec::new());
        assert_eq!(calls.ask(&call("early")).content, NOT_NOW);
        let bounds = Bounds { most: 8, over: &|| false, ends: &|| {} };
        let asks = calls.clone();
        let over = calls.answered(
            &mut table,
            &mut |event| {
                heard.push(event);
                ON
            },
            &bounds,
            move |emit| {
                assert_eq!(asks.ask(&call("a")).content, "Made.");
                let _ = emit(word("one"));
                let threw = asks.ask(&call("throws"));
                assert!(threw.is_error && threw.content.contains("the table broke"), "{threw:?}");
                emit(word("two"))
            },
        );
        assert_eq!((over, heard), (ON, vec![word("one"), word("two")]));
        let late = calls.ask(&call("late"));
        assert!(late.is_error && late.content == NOT_NOW);
        assert_eq!(table.0, ["a", "throws"]);
    }

    /// So many calls a cue and no more; none past its time.
    #[test]
    fn a_cue_takes_so_many_calls_and_none_past_its_time() {
        let (calls, mut table, late) = (SeatCalls::default(), Table::default(), Cell::new(false));
        let bounds = Bounds { most: 2, over: &|| late.get(), ends: &|| {} };
        for (at, expected) in [(false, ["Made.", "Made.", TOO_MANY]), (true, [NOT_NOW; 3])] {
            late.set(at);
            let asks = calls.clone();
            let _ = calls.answered(&mut table, &mut |_| ON, &bounds, move |_| {
                let said = ["a", "b", "c"].map(|id| asks.ask(&call(id)).content);
                assert_eq!(said, expected.map(String::from));
                ON
            });
        }
        assert_eq!(table.0.len(), 2);
    }

    /// Told to go no further, it is ended, nothing it still asks is run, and the cue is cut; one that breaks down is over, too.
    #[test]
    fn a_program_that_is_stopped_or_breaks_down_ends_its_cue() {
        let (calls, mut table, ended) = (SeatCalls::default(), Table::default(), Cell::new(0));
        let bounds = Bounds { most: 8, over: &|| false, ends: &|| ended.set(ended.get() + 1) };
        let asks = calls.clone();
        let over = calls.answered(&mut table, &mut |_| ControlFlow::Break(()), &bounds, move |emit| {
            let _ = emit(word("one"));
            assert_eq!(asks.ask(&call("a")).content, NOT_NOW);
            assert!(emit(word("two")).is_break());
            ON
        });
        assert_eq!((over, ended.get()), (ControlFlow::Break(()), 1));
        let over = calls.answered(&mut table, &mut |_| ON, &bounds, |_| panic!("a test's own"));
        assert!(over.is_break() && table.0.is_empty());
    }
}
