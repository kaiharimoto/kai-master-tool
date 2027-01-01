//! What Ai's setup reaches of this computer and the network ([`neue_pages::ai::setup::Ways`], `AiDesk`): where the plans' apps
//! are and whether they are signed in, a terminal to sign them in with, and what a provider or a server offers.

use std::time::Duration;

use neue_ai::programs::find::{self, Places};
use neue_ai::programs::{self, Launch, terminal};
use neue_ai::{gemini, offers};
use neue_core::ai::providers::providers::{Os, Provider};
use neue_core::ai::video::gemini_video;
use neue_core::ai::wire::unreachable::NoList;
use neue_net::live::Stop;
use neue_pages::ai::setup::{Ran, Ways};

/// This computer.
pub struct Here;

impl Ways for Here {
    fn runs_apps(&self) -> bool {
        true
    }

    fn os(&self) -> Os {
        match () {
            () if cfg!(windows) => Os::Windows,
            () if cfg!(target_os = "macos") => Os::Mac,
            () => Os::Linux,
        }
    }

    fn env(&self, name: &str) -> Option<String> {
        find::env(name)
    }

    fn which(&self, program: &str, hint: Option<&str>) -> Option<String> {
        Places::here(&Stop::new()).find(program, hint).map(|at| at.to_string_lossy().into_owned())
    }

    fn run(&self, args: &[&str], seconds: u64) -> Ran {
        let launch = Launch { args: args.iter().map(ToString::to_string).collect(), ..Launch::default() };
        let ran = programs::run(&launch, Duration::from_secs(seconds), &Stop::new());
        Ran { exit: ran.exit, out: ran.out, err: ran.err }
    }

    fn open_terminal(&self, command: &str) -> bool {
        terminal::open(command)
    }

    fn models(&self, provider: &'static Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, NoList> {
        offers::models(provider, key, base)
    }

    fn calls_tools(&self, provider: &'static Provider, key: &str, base: &str, model: &str) -> Result<bool, NoList> {
        offers::calls_tools(provider, key, base, model)
    }

    fn watches(&self, key: &str) -> Result<String, String> {
        gemini::check(gemini_video::BASE, key, &Stop::new())
    }
}

#[cfg(test)]
mod tests {
    use super::{Here, Ways};
    use neue_core::kotlin;

    #[test]
    fn a_program_is_run_to_its_end_and_one_that_is_not_there_is_said() {
        let here = Here;
        assert!(here.runs_apps() && here.which("no-such-program-of-anybodys", None).is_none());
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        let at = here.which(shell, None).expect("a shell");
        let ran = here.run(&[&at, if cfg!(windows) { "/c" } else { "-c" }, "echo lantern"], 20);
        assert_eq!((ran.exit, kotlin::trim(&ran.out)), (0, "lantern"));
        assert_ne!(here.run(&["/no/such/place"], 5).exit, 0);
        assert!(here.env("NO_SUCH_NAME_OF_ANYBODYS").is_none());
    }
}
