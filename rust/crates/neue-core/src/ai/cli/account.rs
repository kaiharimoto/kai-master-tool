//! Whom a plan's program is signed in as, and who pays for what is asked through it (B1834, B1836): Claude Code and Codex go by a
//! key as readily as by a plan, and each question is then paid for. They say which when they are asked, and that is the one place
//! it is read; an answer that says neither is neither, and never taken for a plan.
//!
//! Rust's own; Kotlin reads only whether it is signed in. What a program answered is asked anew each time and never kept.

use crate::json::{self, Element, Object};
use crate::kotlin;

/// Who pays for what is asked through a plan's program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pays {
    /// The person's plan.
    Plan,
    /// A key: each question is paid for.
    Key,
    /// The program does not say.
    #[default]
    Unknown,
}

/// What a program says of its sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    /// Whether it is signed in; none where its answer does not read.
    pub signed_in: Option<bool>,
    /// Who pays.
    pub pays: Pays,
    /// Whom it is signed in as.
    pub who: Option<String>,
    /// The plan, as a person knows it: `Claude Pro`.
    pub plan: Option<String>,
}

fn word(o: &Object, key: &str) -> Option<String> {
    let Some(Element::Primitive { content: said, is_string: true }) = o.get(key) else { return None };
    let said = kotlin::trim(said);
    (!said.is_empty() && !["none", "null"].contains(&&*kotlin::lowercase(said))).then(|| said.to_string())
}

/// What `claude auth status` printed.
#[must_use]
pub fn of_claude(output: &str) -> Account {
    let read = output.find('{').and_then(|from| json::parse_strict(&output[from..]).ok());
    let Some(Element::Object(o)) = read else { return Account::default() };
    let signed_in = super::claude::logged_in(output);
    let method = word(&o, "authMethod").map(|m| kotlin::lowercase(&m).replace(['_', '-', ' '], "")).unwrap_or_default();
    // A key goes before a plan where there are both, for so the program does.
    let key = word(&o, "apiKeySource").is_some() || method.contains("apikey");
    let plan = word(&o, "subscriptionType");
    let pays = match () {
        () if signed_in != Some(true) => Pays::Unknown,
        () if key => Pays::Key,
        () if plan.is_some() || method == "claude.ai" || method == "oauthtoken" => Pays::Plan,
        () => Pays::Unknown,
    };
    let named = |plan: String| {
        let (first, rest) = plan.split_at(plan.chars().next().map_or(0, char::len_utf8));
        format!("Claude {}{rest}", kotlin::uppercase(first))
    };
    Account { signed_in, pays, who: word(&o, "email"), plan: plan.filter(|_| pays == Pays::Plan).map(named) }
}

/// What `codex login status` answered with, and ended by. It names a key by its ends, and nothing of it is kept here.
#[must_use]
pub fn of_codex(exit: i32, output: &str) -> Account {
    let signed_in = super::codex::logged_in(exit, output);
    let low = kotlin::lowercase(output);
    let pays = match () {
        () if !signed_in => Pays::Unknown,
        () if low.contains("api key") => Pays::Key,
        () if low.contains("using chatgpt") => Pays::Plan,
        () => Pays::Unknown,
    };
    let plan = (pays == Pays::Plan).then(|| "your ChatGPT plan".to_string());
    Account { signed_in: Some(signed_in), pays, who: None, plan }
}
