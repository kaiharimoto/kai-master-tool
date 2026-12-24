//! A browser's page, which has no engine: whatever is asked to run says so.

use crate::asked::{Ears, Host, Limits, Ran, Script};

const WORDS: &str = "No script runs in a browser.";

/// Runs nothing, and says why.
#[must_use]
pub fn run(_: Limits, _: Script<'_>, _: &Host, _: &Ears) -> Ran {
    let (out, err) = (String::new(), WORDS.to_string());
    Ran { ok: false, out, err, ms: 0, cut: false, value: None, data: None, shown: Vec::new() }
}

/// `app`, where none runs.
pub mod app {
    use neue_core::world::apps::app_runner::{AppCall, AppCode, Failed};
    use neue_core::world::apps::ui_node::UiEvent;
    use neue_core::world::apps::ui_tree::UiTree;

    use crate::asked::Host;

    /// The name an app's code runs under.
    pub const CODE_NAME: &str = "main.js";

    /// An app's calls, each of which fails.
    #[derive(Debug, Default)]
    pub struct JsApp;

    fn none<T>(call: &str) -> AppCall<T> {
        let error = super::WORDS.to_string();
        AppCall::Failed(Failed { call: call.to_string(), error, line: None, ms: 0, stopped: false })
    }

    impl JsApp {
        /// The first state.
        pub fn init(&self, _: &AppCode, _: &Host) -> AppCall<String> {
            none("init()")
        }

        /// Its screen.
        pub fn view(&self, _: &AppCode, _: &str, _: &Host) -> AppCall<UiTree> {
            none("view(state)")
        }

        /// The next state.
        pub fn on(&self, _: &AppCode, _: &str, _: &UiEvent, _: &Host) -> AppCall<String> {
            none("on(state, event)")
        }

        /// A state an earlier version kept.
        pub fn migrate(&self, _: &AppCode, _: &str, _: i32, _: &Host) -> AppCall<String> {
            none("migrate(state)")
        }

        /// A new app tried.
        pub fn check(&self, _: &AppCode, _: &Host) -> AppCall<UiTree> {
            none("init()")
        }

        /// Nothing is under way.
        pub fn stop(&self, _: &str) {}
    }
}
