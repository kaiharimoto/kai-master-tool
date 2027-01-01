//! The four ways to connect Ai, by who a person is rather than by what a service is called, the steps each has, and the words for
//! what a key's check came back with and what a way costs.

use neue_core::ai::chat::Usage;
use neue_core::ai::cli::account::{Account, Pays};
use neue_core::ai::providers::prices::{self, AS_OF};
use neue_core::ai::providers::providers::{self, COMPATIBLE, ConnectKind, Provider};
use neue_core::ai::providers::setup_steps::SetupStep;
use neue_core::kotlin;

/// Who the person says they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// They have a Google account: the way that is free.
    Google,
    /// They pay for Claude or `ChatGPT` already.
    Plan,
    /// They will pay for what they use.
    Paid,
    /// They run a model of their own.
    Own,
}

/// The one provider whose key is free.
const FREE: &str = "gemini";

/// About what a first question reads, nearly all of it what the app can do; the ones after it are read from the cache.
const FIRST: Usage =
    Usage { input: 47_000, output: 300, cache_read: 0, cache_write: 0, cost_usd: None, advisor_read: 0 };

impl Way {
    /// Every way, the free one first.
    pub const ALL: [Self; 4] = [Self::Google, Self::Plan, Self::Paid, Self::Own];

    /// What the person says of themselves.
    pub fn title(self) -> &'static str {
        match self {
            Self::Google => "I have a Google account",
            Self::Plan => "I pay for Claude or ChatGPT",
            Self::Paid => "I will pay for what I use",
            Self::Own => "I already run a model of my own",
        }
    }

    /// What it costs, in money and in time.
    pub fn line(self) -> &'static str {
        match self {
            Self::Google => {
                "Free, up to a limit each day. About two minutes. On the free plan Google may read what you send it."
            }
            Self::Plan => "Nothing more to pay. It needs one more program on this computer: about five minutes.",
            Self::Paid => "An account with Anthropic, OpenAI or another, and about five dollars to begin with.",
            Self::Own => "Free and private. For someone who has Ollama or LM Studio on a computer.",
        }
    }

    pub fn kind(self) -> ConnectKind {
        match self {
            Self::Google | Self::Paid => ConnectKind::Key,
            Self::Plan => ConnectKind::Plan,
            Self::Own => ConnectKind::Local,
        }
    }

    /// Whom it may be reached through; one alone is not asked about.
    pub fn providers(self) -> Vec<&'static Provider> {
        let all = providers::of(self.kind()).into_iter();
        match self {
            Self::Google => all.filter(|p| p.id == FREE).collect(),
            Self::Paid => all.filter(|p| p.id != FREE).collect(),
            Self::Plan | Self::Own => all.collect(),
        }
    }

    /// The way that leads to `p`.
    pub fn of(p: &Provider) -> Self {
        match p.kind {
            ConnectKind::Plan => Self::Plan,
            ConnectKind::Local => Self::Own,
            ConnectKind::Key if p.id == FREE => Self::Google,
            ConnectKind::Key => Self::Paid,
        }
    }
}

/// The steps of the way chosen: how, whom, that one's own, and ready. A model is asked about only where the app cannot choose
/// one, or where the person would rather (`picks`).
pub(super) fn steps(way: Option<Way>, p: Option<&Provider>, picks: bool) -> Vec<SetupStep> {
    let mut all = vec![SetupStep::Connect];
    if way.is_some_and(|way| way != Way::Google) {
        all.push(SetupStep::Provider);
    }
    let Some(p) = p else { return all };
    match p.kind {
        ConnectKind::Plan => all.extend([SetupStep::Install, SetupStep::SignIn]),
        ConnectKind::Key => all.push(SetupStep::Key),
        ConnectKind::Local => all.push(SetupStep::Server),
    }
    if picks || p.kind == ConnectKind::Local || p.id == COMPATIBLE.id {
        all.push(SetupStep::Model);
    }
    all.push(SetupStep::Done);
    all
}

/// The company behind a provider, as a person knows it.
pub(super) fn company(p: &Provider) -> &'static str {
    if p.id == FREE { "Google" } else { p.label }
}

/// The model chosen for the person: on Google's free plan its quick ones, since its strongest are not on it, and anywhere
/// else the one the app recommends.
pub(super) fn chosen(p: &Provider, models: &[String]) -> Option<String> {
    let quick = |m: &&String| {
        let m = kotlin::lowercase(m);
        m.contains("flash") && !["preview", "exp", "lite"].iter().any(|late| m.contains(late))
    };
    let free = (p.id == FREE).then(|| models.iter().filter(quick).max().cloned()).flatten();
    free.or_else(|| providers::recommended(p, models))
}

/// Why a key's check did not open the service, in words to act on. What the service itself said stands under them.
pub(super) fn refused(who: &str, status: Option<u16>, again: bool) -> String {
    match status {
        Some(400 | 401 | 403) => {
            format!("{who} did not accept that key. Copy the whole of it again, or make a new one.")
        }
        Some(402) => {
            format!(
                "The key works, and there is no credit on the account yet. Add some on {who}'s page, then check again."
            )
        }
        Some(429) => "The key works, and its limit is used up for now. Try again in a minute, or tomorrow.".to_string(),
        Some(_) => format!("{who} answered, and could not say which models the key opens. Try again in a minute."),
        // The same words a second time look like a press that did nothing.
        None if again => {
            format!(
                "Tried again just now: {who} still could not be reached, so the key is not checked yet. The key stays here \
                 until the app is closed."
            )
        }
        None => {
            format!(
                "{who} could not be reached, so the key is not checked yet. Check the internet connection, then check again. The \
                 key stays here until the app is closed."
            )
        }
    }
}

/// Whom a plan's program is signed in as, as far as it says.
pub(super) fn signed_in(account: &Account) -> String {
    match (&account.who, &account.plan) {
        (Some(who), Some(plan)) => format!("Signed in as {who}, {plan}."),
        (Some(who), None) => format!("Signed in as {who}."),
        (None, Some(plan)) => format!("Signed in with {plan}."),
        (None, None) => "Signed in.".to_string(),
    }
}

/// What is said of a plan's `program` that goes by a key.
pub(super) fn by_a_key(program: &str) -> String {
    format!("{program} is signed in with a key, not with your plan: each question is paid for.")
}

/// What a way costs, said before the first question is asked; `pays` what a plan's program says of it.
pub(super) fn costs(p: &Provider, who: &str, base: Option<&str>, model: &str, pays: Option<Pays>) -> String {
    let who = within(who);
    match Way::of(p) {
        Way::Google => {
            "Nothing, while your Google account has no billing turned on. When the day's limit is reached it stops \
                        until the next day."
                .to_string()
        }
        Way::Plan => match pays {
            Some(Pays::Key) => format!(
                "Each question is paid for: {} goes by a key, not by your plan. What one costs is on the page the key is from.",
                p.label
            ),
            Some(Pays::Unknown) => format!(
                "{} does not say whether it goes by your plan or by a key. By a plan it costs nothing more; by a key each \
                 question is paid for.",
                p.label
            ),
            Some(Pays::Plan) | None => {
                "Nothing more than your plan. When the plan's limit is reached it stops until the plan allows more."
                    .to_string()
            }
        },
        Way::Own => "Nothing.".to_string(),
        Way::Paid => match prices::of_connection(p.id, base, model) {
            Some(price) => format!(
                "You pay {who} for what you use. A first question is about {} at its prices of {AS_OF}, and the ones after \
                 it less.",
                prices::dollars(prices::cost(price, &FIRST))
            ),
            None => format!("You pay {who} for what you use. Its own page has the prices."),
        },
    }
}

/// `who` inside a sentence: where the app has no name for it, it is no name.
pub(super) fn within(who: &str) -> &str {
    if who == super::NO_NAME { "the provider" } else { who }
}

/// What a conversation has cost so far, in money where there is a price for it.
pub(in crate::ai) fn so_far(p: &Provider, who: &str, model: &str, base: Option<&str>, used: &Usage) -> String {
    let price = prices::of_connection(p.id, base, model);
    let money = used.cost_usd.or_else(|| price.map(|price| prices::cost(price, used))).map(|usd| {
        if usd > 0.0 && usd < 0.01 { "less than a cent".to_string() } else { format!("about {}", prices::dollars(usd)) }
    });
    let at = if used.cost_usd.is_some() { String::new() } else { format!(", at {}'s prices of {AS_OF}", within(who)) };
    match (Way::of(p), money) {
        (Way::Plan, _) => "Nothing more than your plan.".to_string(),
        (Way::Own, _) => "Nothing: the model is your own.".to_string(),
        (Way::Google, money) => {
            let billed = money.map(|money| format!(" With billing on it would be {money}{at}.")).unwrap_or_default();
            format!("Nothing on Google's free plan. A new key is on it until you turn billing on at Google.{billed}")
        }
        (Way::Paid, Some(money)) => {
            let mut said = format!("{money}{at}.");
            said[..1].make_ascii_uppercase();
            said
        }
        (Way::Paid, None) => format!("Neue has no price for this model. {who}'s own page says what it has cost."),
    }
}

#[cfg(test)]
mod tests {
    use super::{COMPATIBLE, costs, so_far};
    use neue_core::ai::chat::Usage;

    /// A service the app has no name for is no name inside a sentence.
    #[test]
    fn a_service_with_no_name_is_small_inside_a_sentence() {
        let none = super::super::who(&COMPATIBLE, " ");
        let said = costs(&COMPATIBLE, &none, None, "a-model", None);
        assert!(said.starts_with("You pay the provider for what you use."), "{said}");
        assert!(so_far(&COMPATIBLE, &none, "a-model", None, &Usage::default()).contains(". The provider's own page"));
        assert!(costs(&COMPATIBLE, "Paper Lamp", None, "a-model", None).starts_with("You pay Paper Lamp "));
    }
}
