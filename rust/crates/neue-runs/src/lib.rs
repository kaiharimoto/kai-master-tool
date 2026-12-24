//! Ai at work behind the window: the panel's run ([`talk`]), its crews ([`crews`]), Sleep and Heavy Swarm, Test scores, and the
//! models two seats play a duel with ([`seats`]). The desk's window and Android's take the same, so what is a window's own is
//! handed in: what the machine has of programs (a computer's is [`machine`]'s), and the log ([`logs_to`]).

use std::sync::OnceLock;

mod brains;
mod crew_tools;
pub mod crews;
pub mod machine;
mod model;
mod scores;
pub mod seats;
pub mod talk;

static LOG: OnceLock<fn(&str)> = OnceLock::new();

/// What happens here is written with `log` from now on, the app's own; until then nothing is.
pub fn logs_to(log: fn(&str)) {
    let _ = LOG.set(log);
}

/// One thing that happened, in the app's log.
fn event(words: &str) {
    if let Some(log) = LOG.get() {
        log(words);
    }
}
