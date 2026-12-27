//! `core/ai/providers/Providers.kt`: every way to reach a model, with everything the setup wizard needs ([`ALL`]), the
//! model it picks first ([`recommended`]), and the checks on an address and a key ([`plain_http_allowed`],
//! [`is_this_device`], [`address_problem`], [`key_problem`]).
//!
//! `DesktopOs` (`core/update/NeueReleaseTrack.kt`) is borrowed as [`Os`]: the CLIs need a desktop.
//!
//! Parity lane: `ai-providers`.

use crate::kotlin;

/// `Wire`: how a provider is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// `CLAUDE_CLI`.
    ClaudeCli,
    /// `CODEX_CLI`.
    CodexCli,
    /// `ANTHROPIC`.
    Anthropic,
    /// `OPENAI_COMPAT`.
    OpenaiCompat,
}

impl Wire {
    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCli => "CLAUDE_CLI",
            Self::CodexCli => "CODEX_CLI",
            Self::Anthropic => "ANTHROPIC",
            Self::OpenaiCompat => "OPENAI_COMPAT",
        }
    }
}

/// `ConnectKind`: the wizard's first question, answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectKind {
    /// `PLAN`.
    Plan,
    /// `KEY`.
    Key,
    /// `LOCAL`.
    Local,
}

impl ConnectKind {
    /// Every kind, in Kotlin's order.
    pub const ENTRIES: [Self; 3] = [Self::Plan, Self::Key, Self::Local];

    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Plan => "PLAN",
            Self::Key => "KEY",
            Self::Local => "LOCAL",
        }
    }

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Plan => "I pay for Claude or ChatGPT",
            Self::Key => "I have an API key",
            Self::Local => "Run it on my own machine",
        }
    }

    /// `line`.
    #[must_use]
    pub fn line(self) -> &'static str {
        match self {
            Self::Plan => "Use your subscription through its command-line app on this computer.",
            Self::Key => "Anthropic, OpenAI, Google Gemini or OpenRouter, billed by use.",
            Self::Local => "Ollama, LM Studio, or any OpenAI-compatible server.",
        }
    }
}

/// `DesktopOs`, borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// `WINDOWS`.
    Windows,
    /// `MAC`.
    Mac,
    /// `LINUX`.
    Linux,
    /// `ANDROID`.
    Android,
}

/// `Provider`: one way to reach a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Provider {
    /// `id`.
    pub id: &'static str,
    /// `label`.
    pub label: &'static str,
    /// `kind`.
    pub kind: ConnectKind,
    /// `wire`.
    pub wire: Wire,
    /// `blurb`.
    pub blurb: &'static str,
    /// `baseUrl`.
    pub base_url: Option<&'static str>,
    /// `keyPage`.
    pub key_page: Option<&'static str>,
    /// `envVars`.
    pub env_vars: &'static [&'static str],
    /// `keyPrefix`.
    pub key_prefix: Option<&'static str>,
    /// `needsKey`.
    pub needs_key: bool,
    /// `prefer`: model ids to prefer, in order.
    pub prefer: &'static [&'static str],
    /// `presetModels`.
    pub preset_models: &'static [&'static str],
    /// `efforts`.
    pub efforts: &'static [&'static str],
    /// `defaultEffort`.
    pub default_effort: &'static str,
    /// `desktopOnly`.
    pub desktop_only: bool,
    /// `program`.
    pub program: Option<&'static str>,
    /// `caution`.
    pub caution: Option<&'static str>,
    /// `headers`.
    pub headers: &'static [(&'static str, &'static str)],
    /// `sendsEffort`.
    pub sends_effort: bool,
    /// `docs`.
    pub docs: Option<&'static str>,
}

const BASE: Provider = Provider {
    id: "",
    label: "",
    kind: ConnectKind::Key,
    wire: Wire::OpenaiCompat,
    blurb: "",
    base_url: None,
    key_page: None,
    env_vars: &[],
    key_prefix: None,
    needs_key: false,
    prefer: &[],
    preset_models: &[],
    efforts: &[],
    default_effort: "",
    desktop_only: false,
    program: None,
    caution: None,
    headers: &[],
    sends_effort: false,
    docs: None,
};

/// `Providers.EFFORTS`.
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// `Providers.claudeCode`.
pub const CLAUDE_CODE: Provider = Provider {
    id: "claude-code",
    label: "Claude Code",
    kind: ConnectKind::Plan,
    wire: Wire::ClaudeCli,
    blurb: "Your Claude Pro or Max plan, through Claude Code installed on this computer.",
    preset_models: &[
        "",
        "default",
        "best",
        "fable",
        "opus",
        "sonnet",
        "haiku",
        "opus[1m]",
        "sonnet[1m]",
        "opusplan",
        "claude-fable-5-2",
        "claude-opus-5-5",
        "claude-sonnet-5-5",
        "claude-haiku-5-5",
    ],
    efforts: EFFORTS,
    default_effort: "medium",
    desktop_only: true,
    program: Some("claude"),
    caution: Some(
        "This uses your own Claude Code login on this computer; the app never sees your password or token. Anthropic's terms restrict third-party products from offering claude.ai login, so treat this as personal use at your own discretion. An Anthropic API key is the fully supported way.",
    ),
    docs: Some("https://code.claude.com/docs/en/setup"),
    ..BASE
};

/// `Providers.codex`.
pub const CODEX: Provider = Provider {
    id: "codex",
    label: "Codex",
    kind: ConnectKind::Plan,
    wire: Wire::CodexCli,
    blurb: "Your ChatGPT Plus or Pro plan, through OpenAI's Codex CLI installed on this computer.",
    preset_models: &[""],
    efforts: &["low", "medium", "high"],
    default_effort: "medium",
    desktop_only: true,
    program: Some("codex"),
    docs: Some("https://developers.openai.com/codex/cli"),
    ..BASE
};

/// `Providers.anthropic`.
pub const ANTHROPIC: Provider = Provider {
    id: "anthropic",
    label: "Anthropic",
    kind: ConnectKind::Key,
    wire: Wire::Anthropic,
    blurb: "Claude through Anthropic's API, with a key from the Claude Console.",
    base_url: Some("https://api.anthropic.com"),
    key_page: Some("https://console.anthropic.com/settings/keys"),
    env_vars: &["ANTHROPIC_API_KEY"],
    key_prefix: Some("sk-ant-"),
    needs_key: true,
    prefer: &[
        "claude-opus-5-5",
        "claude-sonnet-5-5",
        "claude-fable-5-2",
        "claude-fable-5-1",
        "claude-haiku-5-5",
        "claude-haiku-4-5",
    ],
    efforts: EFFORTS,
    default_effort: "medium",
    docs: Some("https://docs.claude.com/en/api/getting-started"),
    ..BASE
};

/// `Providers.openai`.
pub const OPENAI: Provider = Provider {
    id: "openai",
    label: "OpenAI",
    kind: ConnectKind::Key,
    wire: Wire::OpenaiCompat,
    blurb: "GPT models through OpenAI's API, with a key from the OpenAI platform.",
    base_url: Some("https://api.openai.com/v1"),
    key_page: Some("https://platform.openai.com/api-keys"),
    env_vars: &["OPENAI_API_KEY"],
    key_prefix: Some("sk-"),
    needs_key: true,
    prefer: &["gpt-5", "gpt-4.1", "gpt-4o", "o4", "o3"],
    efforts: &["low", "medium", "high"],
    sends_effort: true,
    docs: Some("https://platform.openai.com/docs/quickstart"),
    ..BASE
};

/// `Providers.gemini`.
pub const GEMINI: Provider = Provider {
    id: "gemini",
    label: "Google Gemini",
    kind: ConnectKind::Key,
    wire: Wire::OpenaiCompat,
    blurb: "Gemini through Google AI Studio's API key (its OpenAI-compatible endpoint).",
    base_url: Some("https://generativelanguage.googleapis.com/v1beta/openai"),
    key_page: Some("https://aistudio.google.com/apikey"),
    env_vars: &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
    key_prefix: Some("AI"),
    needs_key: true,
    prefer: &["gemini-3", "gemini-2.5-pro", "gemini-2.5-flash"],
    docs: Some("https://ai.google.dev/gemini-api/docs/openai"),
    ..BASE
};

/// `Providers.openrouter`.
pub const OPENROUTER: Provider = Provider {
    id: "openrouter",
    label: "OpenRouter",
    kind: ConnectKind::Key,
    wire: Wire::OpenaiCompat,
    blurb: "Hundreds of models behind one key, billed through OpenRouter.",
    base_url: Some("https://openrouter.ai/api/v1"),
    key_page: Some("https://openrouter.ai/keys"),
    env_vars: &["OPENROUTER_API_KEY"],
    key_prefix: Some("sk-or-"),
    needs_key: true,
    prefer: &["anthropic/claude-opus-5", "anthropic/claude-sonnet-5", "openai/gpt-5", "google/gemini"],
    headers: &[("HTTP-Referer", "https://github.com/kaiharimoto/kai-master-tool"), ("X-Title", "Neue Master Tool")],
    docs: Some("https://openrouter.ai/docs/quickstart"),
    ..BASE
};

/// `Providers.compatible`: any service with an OpenAI-compatible API and a key.
pub const COMPATIBLE: Provider = Provider {
    id: "compatible",
    label: "Another provider",
    kind: ConnectKind::Key,
    wire: Wire::OpenaiCompat,
    blurb: "Any service with an OpenAI-compatible API and a key: DeepSeek, Grok (xAI), Groq, Mistral, Together and more.",
    base_url: Some(""),
    needs_key: true,
    ..BASE
};

/// `Providers.ollama`.
pub const OLLAMA: Provider = Provider {
    id: "ollama",
    label: "Ollama",
    kind: ConnectKind::Local,
    wire: Wire::OpenaiCompat,
    blurb: "Models running on your own computer with Ollama. Choose one that can call tools.",
    base_url: Some("http://localhost:11434/v1"),
    docs: Some("https://ollama.com/download"),
    ..BASE
};

/// `Providers.lmstudio`.
pub const LMSTUDIO: Provider = Provider {
    id: "lmstudio",
    label: "LM Studio",
    kind: ConnectKind::Local,
    wire: Wire::OpenaiCompat,
    blurb: "Models running in LM Studio's local server. Choose one that can call tools.",
    base_url: Some("http://localhost:1234/v1"),
    docs: Some("https://lmstudio.ai/docs/app/api"),
    ..BASE
};

/// `Providers.custom`.
pub const CUSTOM: Provider = Provider {
    id: "custom",
    label: "Another server",
    kind: ConnectKind::Local,
    wire: Wire::OpenaiCompat,
    blurb: "Any server that speaks OpenAI's Chat Completions: vLLM, llama.cpp, a gateway at work.",
    base_url: Some(""),
    ..BASE
};

/// `Providers.all`.
pub const ALL: &[Provider] =
    &[CLAUDE_CODE, CODEX, ANTHROPIC, OPENAI, GEMINI, OPENROUTER, COMPATIBLE, OLLAMA, LMSTUDIO, CUSTOM];

/// `Providers.Preset`: a service [`COMPATIBLE`] fills in with a tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    /// Its name.
    pub name: &'static str,
    /// Its API's address.
    pub base_url: &'static str,
    /// Where its keys are made.
    pub key_page: Option<&'static str>,
}

/// `Providers.compatiblePresets`.
pub const COMPATIBLE_PRESETS: &[Preset] = &[
    Preset {
        name: "DeepSeek",
        base_url: "https://api.deepseek.com/v1",
        key_page: Some("https://platform.deepseek.com/api_keys"),
    },
    Preset {
        name: "Groq",
        base_url: "https://api.groq.com/openai/v1",
        key_page: Some("https://console.groq.com/keys"),
    },
    Preset {
        name: "Mistral",
        base_url: "https://api.mistral.ai/v1",
        key_page: Some("https://console.mistral.ai/api-keys"),
    },
    Preset { name: "Grok (xAI)", base_url: "https://api.x.ai/v1", key_page: Some("https://console.x.ai") },
    Preset {
        name: "Together",
        base_url: "https://api.together.xyz/v1",
        key_page: Some("https://api.together.ai/settings/api-keys"),
    },
    Preset { name: "Fireworks", base_url: "https://api.fireworks.ai/inference/v1", key_page: None },
    Preset { name: "Cerebras", base_url: "https://api.cerebras.ai/v1", key_page: Some("https://cloud.cerebras.ai") },
    Preset {
        name: "Moonshot",
        base_url: "https://api.moonshot.ai/v1",
        key_page: Some("https://platform.moonshot.ai/console/api-keys"),
    },
    Preset {
        name: "Xiaomi MiMo",
        base_url: "https://api.xiaomimimo.com/v1",
        key_page: Some("https://platform.xiaomimimo.com/#/console/api-keys"),
    },
];

/// `Providers.typedAddress(provider)`: whether the person types its address.
#[must_use]
pub fn typed_address(provider: &Provider) -> bool {
    provider.kind == ConnectKind::Local || provider.id == COMPATIBLE.id
}

/// `substringAfter("://")`: all of it when there is none.
fn after_scheme(u: &str) -> &str {
    u.find("://").map_or(u, |at| &u[at + 3..])
}

/// `substringBefore(c)`.
fn before(u: &str, c: char) -> &str {
    u.find(c).map_or(u, |at| &u[..at])
}

/// `Providers.addressProblem(url)`: what is wrong with `url` as an API's address, or none.
#[must_use]
pub fn address_problem(url: &str) -> Option<&'static str> {
    let u = kotlin::trim(url);
    if u.is_empty() {
        return Some("Type the API's address, up to /v1.");
    }
    let starts = |p: &str| u.get(..p.len()).is_some_and(|h| kotlin::equals_ignore_case(h, p));
    if !starts("https://") && !starts("http://") {
        return Some("The address starts with https://.");
    }
    if kotlin::is_blank(before(after_scheme(u), '/')) {
        return Some("The address needs a host, like api.example.com.");
    }
    if !plain_http_allowed(u) {
        return Some("Plain http only on this machine or your own network; anything further needs https.");
    }
    None
}

/// `Providers.byId(id)`.
#[must_use]
pub fn by_id(id: Option<&str>) -> Option<&'static Provider> {
    ALL.iter().find(|p| Some(p.id) == id)
}

/// `Providers.of(kind)`.
#[must_use]
pub fn of(kind: ConnectKind) -> Vec<&'static Provider> {
    ALL.iter().filter(|p| p.kind == kind).collect()
}

/// `Providers.available(provider, os)`: whether it can run there (the CLIs need a desktop).
#[must_use]
pub fn available(provider: &Provider, os: Os) -> bool {
    !provider.desktop_only || os != Os::Android
}

/// `Providers.recommended(provider, listed)`: the first of the provider's preferences that matches (a preview or an
/// experiment last, the newest-looking first), else the first of the same family, else the first model listed.
#[must_use]
pub fn recommended(provider: &Provider, listed: &[String]) -> Option<String> {
    let usable = chat_models(listed);
    for want in provider.prefer {
        let mut hits: Vec<&String> = usable.iter().filter(|m| kotlin::contains_ignore_case(m, want)).collect();
        let late = |m: &str| m.contains("preview") || m.contains("exp");
        hits.sort_by(|a, b| late(a).cmp(&late(b)).then_with(|| kotlin::compare(b, a)));
        if let Some(first) = hits.first() {
            return Some((*first).clone());
        }
    }
    // None of those named: one of the same family before whatever stands first in the list.
    let families: Vec<&str> = provider.prefer.iter().map(|p| p.split('-').next().unwrap_or(p)).collect();
    let own = usable.iter().find(|m| families.iter().any(|family| kotlin::contains_ignore_case(m, family)));
    own.or(usable.first()).cloned()
}

const NOT_CHAT: &[&str] = &[
    "embed",
    "whisper",
    "tts",
    "dall-e",
    "moderation",
    "image",
    "audio",
    "transcribe",
    "realtime",
    "-live",
    "search-preview",
    "davinci",
    "babbage",
    "aqa",
    "veo-",
    "lyria",
    "sora",
    "robotics",
    "computer-use",
];

/// `Providers.chatModels(listed)`: what a model list offers for chat, each once.
#[must_use]
pub fn chat_models(listed: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in listed {
        let m = kotlin::lowercase(id);
        if !NOT_CHAT.iter().any(|n| m.contains(n)) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

/// `Providers.install(provider, os)`: how to install a CLI, as commands to copy.
#[must_use]
pub fn install(provider: &Provider, os: Os) -> Vec<&'static str> {
    match (provider.wire, os) {
        (Wire::ClaudeCli, Os::Windows) => {
            vec!["irm https://claude.ai/install.ps1 | iex", "npm install -g @anthropic-ai/claude-code"]
        }
        (Wire::ClaudeCli, _) => {
            vec!["curl -fsSL https://claude.ai/install.sh | bash", "npm install -g @anthropic-ai/claude-code"]
        }
        (Wire::CodexCli, Os::Mac) => vec!["brew install --cask codex", "npm install -g @openai/codex"],
        (Wire::CodexCli, _) => vec!["npm install -g @openai/codex"],
        _ => Vec::new(),
    }
}

/// `Providers.login(provider)`: how to sign a CLI in.
#[must_use]
pub fn login(provider: &Provider) -> Option<&'static str> {
    match provider.wire {
        Wire::ClaudeCli => Some("claude auth login"),
        Wire::CodexCli => Some("codex login"),
        _ => None,
    }
}

/// `Providers.isThisDevice(url)`: whether `url` names the device the app runs on.
#[must_use]
pub fn is_this_device(url: &str) -> bool {
    let lower = kotlin::lowercase(kotlin::trim(url));
    let Some(host) = host(after_scheme(&lower)) else { return false };
    host == "localhost" || host == "::1" || ipv4(host).is_some_and(|parts| parts[0] == 127)
}

/// `host(rest)`: the host an address beginning with `rest`, its scheme taken off, is on: up to the first `/`, `?` or `#`, its
/// port left off. None for one with a name before its host, a backslash or a space, which clients read differently.
fn host(rest: &str) -> Option<&str> {
    let authority = before(before(before(rest, '/'), '?'), '#');
    if authority.encode_utf16().any(|u| {
        b"@\\%".iter().any(|c| u == u16::from(*c)) || kotlin::is_whitespace(u) || u < 0x20 || (0x7F..0xA0).contains(&u)
    }) {
        return None;
    }
    if let Some(inside) = authority.strip_prefix('[') {
        let (inside, after) = inside.split_once(']')?;
        let port = after.is_empty() || after.strip_prefix(':').is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()));
        return (port && inside.contains(':')).then_some(inside);
    }
    Some(before(authority, ':'))
}

/// `ipv4(host)`: the four numbers of an address in numbers, written plainly: no other digits, none begun with a 0.
fn ipv4(host: &str) -> Option<[u8; 4]> {
    let mut parts = host.split('.').map(|part| {
        let plain = (1..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
        (plain && (part.len() == 1 || !part.starts_with('0'))).then(|| part.parse::<u8>().ok()).flatten()
    });
    let four = [parts.next()??, parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(four)
}

/// `Providers.startingAddress(provider, onDevice)`.
#[must_use]
pub fn starting_address(provider: &Provider, on_device: bool) -> &'static str {
    if on_device && provider.kind == ConnectKind::Local { "" } else { provider.base_url.unwrap_or("") }
}

/// `Providers.examplePhoneAddress(provider)`: the computer's address as it looks, for the provider's port.
#[must_use]
pub fn example_phone_address(provider: &Provider) -> String {
    let port = provider
        .base_url
        .map(|u| {
            let hostport = before(after_scheme(u), '/');
            hostport.find(':').map_or("", |at| &hostport[at + 1..])
        })
        .filter(|p| !p.is_empty())
        .unwrap_or("8000");
    format!("http://192.168.1.20:{port}/v1")
}

/// `Providers.plainHttpAllowed(url)`: https anywhere; plain http only on this machine or the local network.
#[must_use]
#[allow(clippy::case_sensitive_file_extension_comparisons)] // The host is lowercased first, as Kotlin's is.
pub fn plain_http_allowed(url: &str) -> bool {
    let u = kotlin::lowercase(kotlin::trim(url));
    if u.starts_with("https://") {
        return true;
    }
    let Some(rest) = u.strip_prefix("http://") else { return false };
    let Some(host) = host(rest) else { return false };
    if host == "localhost"
        || host == "::1"
        || host.ends_with(".local")
        || host.ends_with(".lan")
        || host.ends_with(".home.arpa")
    {
        return true;
    }
    let Some([a, b, _, _]) = ipv4(host) else { return false };
    a == 127
        || a == 10
        || (a == 192 && b == 168)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
}

/// `Providers.keyProblem(provider, key)`: a key that looks wrong for the provider, in words, or none.
#[must_use]
pub fn key_problem(provider: &Provider, key: &str) -> Option<String> {
    let k = kotlin::trim(key);
    if k.is_empty() {
        return provider.needs_key.then(|| "Paste the key first.".to_string());
    }
    if k.encode_utf16().any(kotlin::is_whitespace) {
        return Some("A key has no spaces; paste only the key.".to_string());
    }
    let prefix = provider.key_prefix?;
    if !k.starts_with(prefix) {
        return Some(format!("{} keys start with \u{201c}{prefix}\u{201d}. Is this the right key?", provider.label));
    }
    None
}
