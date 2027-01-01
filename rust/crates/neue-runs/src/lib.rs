//! Ai at work behind the window: the panel's run ([`talk`]), its crews ([`crews`]), Sleep and Heavy Swarm, Test scores, and the
//! models two seats play a duel with ([`seats`]). The desk's window and Android's take the same, so what is a window's own is
//! handed in: what this device is ([`Place`]), and the log ([`logs_to`]).

use std::sync::{Arc, OnceLock};

use neue_pages::ai::setup::Ways;
use neue_profile::DataRoot;

pub mod apart;
mod awake;
#[cfg(test)]
mod bad_days_tests;
#[cfg(test)]
mod beside_tests;
mod brains;
#[cfg(test)]
mod checks_tests;
#[cfg(test)]
mod claude_tests;
#[cfg(test)]
mod crew_checks_tests;
mod crew_tools;
pub mod crews;
#[cfg(test)]
mod crews_played_tests;
#[cfg(not(target_os = "android"))]
pub mod desk_crews;
#[cfg(test)]
mod evening_tests;
#[cfg(test)]
mod goals_tests;
mod learning;
pub mod machine;
mod model;
#[cfg(test)]
mod opened_tests;
#[cfg(test)]
mod pairs_tests;
#[cfg(test)]
mod proving_tests;
#[cfg(test)]
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
#[cfg(test)]
mod read_back_tests;
mod scores;
pub mod seats;
#[cfg(test)]
mod swarm_tests;
#[cfg(test)]
mod switched_tests;
#[cfg(test)]
mod table_tests;
pub mod talk;
#[cfg(test)]
mod told_tests;
#[cfg(test)]
mod tools_tests;
#[cfg(test)]
mod whole_tests;

/// Keeps the app alive out of sight under a name, said by a title and a line; or no longer (`Platform.keepAwake`).
pub type HoldsAwake = fn(&'static str, Option<(&str, &str)>);

/// Has the app started with this computer, or no longer; why not, else none (`DeskLaunch.loginStart`).
pub type StartsAtLogin = fn(DataRoot, bool) -> Option<String>;

/// What the device is that Ai works on.
#[derive(Clone)]
pub struct Place {
    /// What it has of programs, and how a connection is looked up. Agents run where a plan's command-line app does: on a desk
    /// (`AiDesk.canRunCli`), and on no phone or tablet.
    pub ways: Arc<dyn Ways>,
    /// A phone's: the system stops an app nobody looks at, unless it says that it works.
    pub awake: Option<HoldsAwake>,
    /// A computer's: the app started as the person logs in, for a campaign that runs on.
    pub login: Option<StartsAtLogin>,
}

impl Place {
    /// This computer.
    #[must_use]
    pub fn desk() -> Self {
        Self { ways: Arc::new(machine::Here), awake: None, login: None }
    }

    /// Whether agents run here.
    #[must_use]
    pub fn runs_agents(&self) -> bool {
        self.ways.runs_apps()
    }
}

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
