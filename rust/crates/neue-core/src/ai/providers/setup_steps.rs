//! `core/ai/providers/SetupSteps.kt`: the setup wizard's steps, which depend on how a provider is reached.
//!
//! Parity lane: `ai-providers`.

use super::providers::{ConnectKind, Provider, Wire};

/// `SetupStep`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupStep {
    /// `NAME`.
    Name,
    /// `CONNECT`.
    Connect,
    /// `PROVIDER`.
    Provider,
    /// `INSTALL`.
    Install,
    /// `SIGN_IN`.
    SignIn,
    /// `KEY`.
    Key,
    /// `SERVER`.
    Server,
    /// `MODEL`.
    Model,
    /// `PERMISSIONS`.
    Permissions,
    /// `DONE`.
    Done,
}

impl SetupStep {
    /// Every step, in Kotlin's order.
    pub const ENTRIES: [Self; 10] = [
        Self::Name,
        Self::Connect,
        Self::Provider,
        Self::Install,
        Self::SignIn,
        Self::Key,
        Self::Server,
        Self::Model,
        Self::Permissions,
        Self::Done,
    ];

    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "NAME",
            Self::Connect => "CONNECT",
            Self::Provider => "PROVIDER",
            Self::Install => "INSTALL",
            Self::SignIn => "SIGN_IN",
            Self::Key => "KEY",
            Self::Server => "SERVER",
            Self::Model => "MODEL",
            Self::Permissions => "PERMISSIONS",
            Self::Done => "DONE",
        }
    }

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Name => "Name your assistant",
            Self::Connect => "How do you want to connect?",
            Self::Provider => "Choose a provider",
            Self::Install => "Install",
            Self::SignIn => "Sign in",
            Self::Key => "Your API key",
            Self::Server => "Find the server",
            Self::Model => "Choose a model",
            Self::Permissions => "What may it do on its own?",
            Self::Done => "Ready",
        }
    }

    /// `short`.
    #[must_use]
    pub fn short(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Connect => "Connect",
            Self::Provider => "Provider",
            Self::Install => "Install",
            Self::SignIn => "Sign in",
            Self::Key => "Key",
            Self::Server => "Server",
            Self::Model => "Model",
            Self::Permissions => "Permissions",
            Self::Done => "Ready",
        }
    }
}

/// `SetupSteps.of(provider)`: the steps a provider has, every path ending with a model, permissions and done.
#[must_use]
pub fn of(provider: Option<&Provider>) -> Vec<SetupStep> {
    let mut out = vec![SetupStep::Name, SetupStep::Connect, SetupStep::Provider];
    match provider.map(|p| p.wire) {
        Some(Wire::ClaudeCli | Wire::CodexCli) => {
            out.push(SetupStep::Install);
            out.push(SetupStep::SignIn);
        }
        Some(Wire::Anthropic) => out.push(SetupStep::Key),
        Some(Wire::OpenaiCompat) => out.push(if provider.is_some_and(|p| p.kind == ConnectKind::Local) {
            SetupStep::Server
        } else {
            SetupStep::Key
        }),
        None => {}
    }
    if provider.is_some() {
        out.extend([SetupStep::Model, SetupStep::Permissions, SetupStep::Done]);
    }
    out
}

/// `indexOf(step)`: -1 when the path has no such step.
fn index(steps: &[SetupStep], step: SetupStep) -> i64 {
    steps.iter().position(|s| *s == step).map_or(-1, |i| i64::try_from(i).unwrap_or(-1))
}

fn at(steps: &[SetupStep], i: i64) -> Option<SetupStep> {
    usize::try_from(i).ok().and_then(|i| steps.get(i)).copied()
}

/// `SetupSteps.next(step, provider)`.
#[must_use]
pub fn next(step: SetupStep, provider: Option<&Provider>) -> Option<SetupStep> {
    let steps = of(provider);
    at(&steps, index(&steps, step) + 1)
}

/// `SetupSteps.back(step, provider)`.
#[must_use]
pub fn back(step: SetupStep, provider: Option<&Provider>) -> Option<SetupStep> {
    let steps = of(provider);
    at(&steps, index(&steps, step) - 1)
}

/// `SetupSteps.position(step, provider)`: "Step 3 of 7", the count known once a provider is chosen.
#[must_use]
pub fn position(step: SetupStep, provider: Option<&Provider>) -> (i64, i64) {
    let steps = of(provider);
    let total = if provider.is_none() { 7 } else { i64::try_from(steps.len()).unwrap_or(0) };
    (index(&steps, step) + 1, total)
}
