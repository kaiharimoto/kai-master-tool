//! `core/ai/vision/Vision.kt`: whether a model can see a picture, read off its name, since no provider says so in its list.
//!
//! Parity lane: `ai-pictures`. The names are Kotlin's own table.

use crate::kotlin;

/// `Vision.Sight`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sight {
    /// It can.
    Yes,
    /// It cannot.
    No,
    /// This cannot tell: sent anyway, since the provider's refusal is clear when it comes.
    Maybe,
}

/// `Vision.REFUSED`: what is said when a model refused a picture.
pub const REFUSED: &str = "This model can't see pictures. Pick one that can in quick settings (the model's name at the top of the panel), or send words alone.";

const SEES: &[&str] = &[
    "claude",
    "gemini",
    "gpt-4o",
    "gpt-4.1",
    "gpt-4.5",
    "gpt-5",
    "o3",
    "o4",
    "chatgpt-4o",
    "vision",
    "-vl",
    "vl-",
    "llava",
    "bakllava",
    "pixtral",
    "gemma3",
    "gemma-3",
    "llama-4",
    "llama3.2-vision",
    "llama-3.2-11b-vision",
    "llama-3.2-90b-vision",
    "minicpm-v",
    "moondream",
    "grok-4",
    "grok-2-vision",
    "qwen2.5-vl",
    "qwen-vl",
    "qvq",
    "internvl",
    "glm-4v",
    "kimi-vl",
    "mistral-medium-3",
    "mistral-small-3.1",
    "mistral-small-3.2",
    "phi-4-multimodal",
    "granite-vision",
];

const BLIND: &[&str] = &[
    "gpt-3.5",
    "deepseek-chat",
    "deepseek-reasoner",
    "deepseek-r1",
    "deepseek-v3",
    "o1-mini",
    "o3-mini",
    "codestral",
    "mixtral",
    "qwen2.5-coder",
    "qwq",
    "llama3.1",
    "llama-3.1",
    "llama3:",
    "gpt-oss",
];

/// `Vision.of(provider, model)`.
#[must_use]
pub fn of(provider: &str, model: &str) -> Sight {
    let m = kotlin::lowercase(model);
    if ["anthropic", "claude-code", "gemini"].contains(&provider) {
        return Sight::Yes;
    }
    if BLIND.iter().any(|b| m.contains(b)) {
        return Sight::No;
    }
    if provider == "codex" || SEES.iter().any(|s| m.contains(s)) { Sight::Yes } else { Sight::Maybe }
}

/// `Vision.refused(message)`: whether a provider's error says the model cannot take a picture.
#[must_use]
pub fn refused(message: &str) -> bool {
    let m = kotlin::lowercase(message);
    let has = |words: &[&str]| words.iter().any(|w| m.contains(w));
    has(&["image", "vision", "multimodal", "image_url"])
        && has(&[
            "not support",
            "unsupported",
            "does not support",
            "cannot",
            "invalid",
            "unknown",
            "not enabled",
            "no endpoints",
        ])
}
