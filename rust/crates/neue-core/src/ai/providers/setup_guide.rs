//! `core/ai/providers/SetupGuide.kt`: what the first setup says beside its steps, what to have ready and what goes
//! wrong at each step, with the fix.
//!
//! Parity lane: `ai-providers`.

use super::providers::{self, ConnectKind, Provider, Wire};
use super::setup_steps::SetupStep;

/// `SetupGuide.Trouble`: one thing that goes wrong, and what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    /// What goes wrong.
    pub problem: String,
    /// What to do.
    pub fix: String,
}

fn t(problem: &str, fix: &str) -> Trouble {
    Trouble { problem: problem.to_string(), fix: fix.to_string() }
}

/// `SetupGuide.choosing`: the three ways, a line each.
pub const CHOOSING: &[&str] = &[
    "Already pay for Claude Pro or Max, or ChatGPT Plus or Pro? Use that plan \u{2014} nothing more to pay. It needs the desktop app.",
    "Otherwise an API key: you pay the provider for what you use, a few cents a conversation with the strongest models.",
    "Or run a model on your own computer, free and private, if it is powerful enough \u{2014} smaller models build decks less well.",
];

fn owned(xs: &[&str]) -> Vec<String> {
    xs.iter().map(ToString::to_string).collect()
}

/// `SetupGuide.needs(kind, provider, onDevice)`: what to have ready.
#[must_use]
pub fn needs(kind: Option<ConnectKind>, provider: Option<&Provider>, on_device: bool) -> Vec<String> {
    if let Some(p) = provider.filter(|p| on_device && p.kind == ConnectKind::Local) {
        return vec![
            format!(
                "A computer on the same Wi-Fi running {}, with a model that can call tools.",
                if p.id == "custom" { "the server" } else { p.label }
            ),
            if p.id == "ollama" {
                "Ollama set to listen on the network: OLLAMA_HOST=0.0.0.0 on that computer, then restart Ollama."
                    .to_string()
            } else if p.id == "lmstudio" {
                "LM Studio's server set to Serve on Local Network (Developer tab).".to_string()
            } else {
                "The server listening on the network, not only on localhost.".to_string()
            },
            "That computer's address on the Wi-Fi, like 192.168.1.20.".to_string(),
        ];
    }
    if on_device && kind == Some(ConnectKind::Local) && provider.is_none() {
        return owned(&["A computer on the same Wi-Fi running a model server; this phone or tablet talks to it."]);
    }
    if let Some(p) = provider {
        return owned(match p.id {
            "claude-code" => &[
                "A Claude Pro or Max plan.",
                "Nothing installed beforehand: the app gives you one line to paste into a terminal, and opens the terminal.",
                "About five minutes.",
            ],
            "codex" => &[
                "A ChatGPT Plus, Pro or Team plan.",
                "Node.js (nodejs.org), or Homebrew on a Mac, to install Codex.",
                "A terminal, which the app opens for you.",
                "About five minutes.",
            ],
            "anthropic" => &[
                "An Anthropic account (console.anthropic.com).",
                "Credit on it: five dollars goes a long way.",
                "About two minutes.",
            ],
            "openai" => &[
                "An OpenAI platform account (platform.openai.com) \u{2014} not the same as ChatGPT.",
                "Credit on it.",
                "About two minutes.",
            ],
            "gemini" => &["A Google account.", "Nothing else: Google AI Studio has a free tier.", "About two minutes."],
            "openrouter" => &[
                "An OpenRouter account.",
                "Credit on it; one key reaches many providers' models.",
                "About two minutes.",
            ],
            "compatible" => &[
                "The provider's API address, up to /v1 (its docs call it the base URL), or one of the providers listed.",
                "A key from it, and credit if it needs some.",
                "A model on it that can call tools.",
                "About two minutes.",
            ],
            "ollama" => &[
                "Ollama installed (ollama.com).",
                "A model that can call tools, pulled: for example qwen3.",
                "A computer with 16 GB of memory or more for a useful model.",
            ],
            "lmstudio" => &[
                "LM Studio installed (lmstudio.ai).",
                "A model loaded that can call tools.",
                "Its local server started, in the Developer tab.",
            ],
            _ => &[
                "The server's address, up to /v1.",
                "Its key, if it asks for one.",
                "A model on it that can call tools.",
            ],
        });
    }
    owned(match kind {
        Some(ConnectKind::Plan) => {
            &["A Claude or ChatGPT subscription.", "This computer: the plans work through their command-line apps."]
        }
        Some(ConnectKind::Key) => &["An account with the provider, and credit (Gemini has a free tier)."],
        Some(ConnectKind::Local) => &["A model server running on this computer or your network."],
        None => &[
            "An account with Anthropic, OpenAI, Google or OpenRouter \u{2014} or a Claude or ChatGPT plan \u{2014} or a model on your own computer.",
            "A few minutes.",
        ],
    })
}

/// `SetupGuide.trouble(step, provider, onDevice)`: what goes wrong at a step, and the fix.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn trouble(step: SetupStep, provider: Option<&Provider>, on_device: bool) -> Vec<Trouble> {
    let id = provider.map(|p| p.id);
    match step {
        SetupStep::Name | SetupStep::Connect | SetupStep::Provider | SetupStep::Permissions | SetupStep::Done => {
            Vec::new()
        }
        SetupStep::Install => vec![
            t(
                "\u{201c}npm\u{201d} is not recognised",
                "Install Node.js from nodejs.org first, then run the line again in a new terminal.",
            ),
            t(
                "Installed, but not found here",
                "Close and reopen this app so it sees the new PATH, or paste the program's full path below.",
            ),
            t(
                "Permission denied",
                if id == Some("codex") {
                    "Use the Homebrew line, or put sudo in front of the npm line."
                } else {
                    "Use the installer line rather than npm; it needs no administrator."
                },
            ),
        ],
        SetupStep::SignIn => vec![
            t("The browser did not open", "Copy the link the terminal prints into your browser."),
            t(
                "Signed in, but it still says not",
                "Close the terminal once it says you are logged in, then Check again.",
            ),
            t(
                "Signed in with the wrong account",
                if provider.map(|p| p.wire) == Some(Wire::CodexCli) {
                    "Run codex logout, then Sign in again."
                } else {
                    "Run claude, type /logout, then Sign in again."
                },
            ),
        ],
        SetupStep::Key => {
            let mut out = vec![t(
                "401 or \u{201c}invalid key\u{201d}",
                "Copy the whole key again \u{2014} it is shown once; if it is lost, make a new one.",
            )];
            if id != Some("gemini") {
                out.push(t(
                    "402, 429 or \u{201c}credit balance too low\u{201d}",
                    "Add credit to the account; a new key works only once there is some.",
                ));
            }
            let host = provider
                .and_then(|p| p.base_url)
                .map(|u| {
                    let after = u.find("://").map_or(u, |at| &u[at + 3..]);
                    after.find('/').map_or(after, |at| &after[..at])
                })
                .filter(|h| !crate::kotlin::is_blank(h))
                .unwrap_or("the provider's address");
            out.push(t(
                "Could not connect",
                &format!("Check the internet connection, and that no firewall or VPN blocks {host}."),
            ));
            if id == Some("compatible") {
                out.push(t(
                    "404, or \u{201c}not found\u{201d}",
                    "Check the address against the provider's docs: it usually ends in /v1, and never in /chat/completions.",
                ));
                out.push(t(
                    "It works, but the model only chats",
                    "Choose a model the provider says supports tools (function calling), then Try tool use.",
                ));
            }
            if let Some(p) = provider
                && let Some(prefix) = p.key_prefix
            {
                out.push(t(
                    "It says the key looks wrong",
                    &format!(
                        "A key for {} starts with {prefix} \u{2014} a key from another provider will not work here.",
                        p.label
                    ),
                ));
            }
            out
        }
        SetupStep::Server if on_device => vec![
            t(
                "localhost does nothing here",
                &format!(
                    "On a phone or tablet, localhost is the device itself. Type the computer's address instead, like {}.",
                    provider
                        .map_or_else(|| "http://192.168.1.20:11434/v1".to_string(), providers::example_phone_address)
                ),
            ),
            t(
                "Connection refused or timed out",
                if id == Some("ollama") {
                    "Ollama listens only on its own computer until told otherwise: set OLLAMA_HOST=0.0.0.0 there and restart it. Check the computer's firewall allows the port."
                } else if id == Some("lmstudio") {
                    "Turn on Serve on Local Network in LM Studio's Developer tab, and check the firewall."
                } else {
                    "Have the server listen on 0.0.0.0, not 127.0.0.1, and check the computer's firewall."
                },
            ),
            t(
                "Finding the computer's address",
                "Windows: ipconfig, the IPv4 Address. Mac: System Settings, Wi-Fi, Details. Linux: ip addr. Both must be on the same Wi-Fi.",
            ),
            t(
                "Found, but no models",
                if id == Some("ollama") {
                    "Pull one on the computer: ollama pull qwen3."
                } else {
                    "Load a model into the server first."
                },
            ),
        ],
        SetupStep::Server => vec![
            t(
                "Connection refused",
                if id == Some("lmstudio") {
                    "Start the server in LM Studio's Developer tab."
                } else if id == Some("ollama") {
                    "Open Ollama, or run ollama serve in a terminal."
                } else {
                    "Start the server, and check the address and port."
                },
            ),
            t(
                "Found, but no models",
                if id == Some("ollama") {
                    "Pull one: ollama pull qwen3."
                } else {
                    "Load a model into the server first."
                },
            ),
            t(
                "Another computer on the network",
                "Use its address (http://192.168.\u{2026}), and have the server listen beyond localhost.",
            ),
        ],
        SetupStep::Model => {
            let mut out =
                vec![t("Not sure which", "Take the one marked Recommended; you can change it later in Settings.")];
            if provider.map(|p| p.kind) == Some(ConnectKind::Local) {
                out.push(t(
                    "It did not call the tool",
                    "The model can chat but not act in the app. Try a larger model or one made for tools (qwen3, llama3.1, mistral-small).",
                ));
                out.push(t(
                    "Answers stop short or forget the start",
                    "The app's instructions and tools are long: give the model a context length of 32k or more (Ollama: num_ctx; LM Studio: Context Length).",
                ));
            } else {
                out.push(t(
                    "A model is missing from the list",
                    "Your account may not have it yet; type its id in the box instead.",
                ));
            }
            out
        }
    }
}
