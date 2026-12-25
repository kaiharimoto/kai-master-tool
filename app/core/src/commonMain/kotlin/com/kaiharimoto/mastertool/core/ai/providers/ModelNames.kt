package com.kaiharimoto.mastertool.core.ai.providers

import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels

/**
 * A model's id as a person says it (Ai vs Ai's seats, its records): `claude-opus-5-5` is "Opus 5.5", `gpt-5` is "GPT-5",
 * `gemini-2.5-pro` is "Gemini 2.5 Pro". Display only — the id is what is kept — so the rule can change freely. Dates,
 * a provider's routing prefix and a version tag are dropped; an id it does not know is tidied, never refused.
 *
 * Pickers say models by name too (kai, 2026-12: "It's not clear which models I'm using"): [label] gives Claude's full ids
 * as names ("Fable 5.2") and Claude Code's aliases with what each stands for; [defaultMeans] what "Default" is on each
 * provider; [note] a provider's own line (Fable on a plan).
 */
object ModelNames {
    private val date = Regex("""[-_@](20\d{6}|20\d{2}-\d{2}-\d{2}|\d{4})$""")
    private val version = Regex("""-v\d+(:\d+)?$""")
    private val serial = Regex("""-\d{3}$""")

    fun short(id: String): String {
        var s = id.trim()
        if (s.isEmpty()) return s
        // A cloud's routing prefix ("us.anthropic.", "models/", "openai/").
        s = s.substringAfterLast('/')
        s.indexOf("claude").takeIf { it > 0 }?.let { s = s.substring(it) }
        s = version.replace(s, "")
        s = s.removeSuffix("-latest")
        repeat(2) { s = date.replace(s, "") }
        s = serial.replace(s, "")
        val lower = s.lowercase()
        return when {
            lower.startsWith("claude") -> claude(lower)
            lower.startsWith("gpt-") -> gpt(s)
            // OpenAI's reasoning models are written as they are: o3, o4-mini.
            Regex("""^o\d""").containsMatchIn(lower) -> lower
            else -> words(s)
        }
    }

    /** `claude-opus-5-5` → "Opus 5.5"; `claude-3-5-sonnet` → "Sonnet 3.5"; `claude-2.1` → "Claude 2.1". */
    private fun claude(id: String): String {
        val parts = id.removePrefix("claude").trim('-', '_').split('-', '_').filter { it.isNotEmpty() }
        val family = parts.firstOrNull { p -> p.any(Char::isLetter) }
        val numbers = parts.filter { p -> p.all { it.isDigit() || it == '.' } && p.length <= 3 }
        val name = family?.replaceFirstChar { it.uppercaseChar() } ?: "Claude"
        return if (numbers.isEmpty()) name else "$name ${numbers.joinToString(".")}"
    }

    /** `gpt-5` → "GPT-5"; `gpt-4.1-mini` → "GPT-4.1 mini". */
    private fun gpt(id: String): String {
        val parts = id.substring(4).split('-').filter { it.isNotEmpty() }
        if (parts.isEmpty()) return "GPT"
        return (listOf("GPT-${parts.first()}") + parts.drop(1)).joinToString(" ")
    }

    /** Any other id: its words split on dashes and colons, each capitalised — `gemini-2.5-pro` → "Gemini 2.5 Pro". */
    private fun words(id: String): String =
        id.split('-', '_', ':', ' ').filter { it.isNotEmpty() }.joinToString(" ") { w -> w.replaceFirstChar { it.uppercaseChar() } }

    /** Claude Code's aliases and what each means (code.claude.com/docs/en/model-config). */
    private val ALIASES = mapOf(
        "default" to "default: the recommended model for your account",
        "best" to "best: the most capable model available",
        "fable" to "fable: the newest Fable (5.2 on Claude Code 2.1.321+)",
        "opus" to "opus: the newest Opus",
        "sonnet" to "sonnet: the newest Sonnet",
        "haiku" to "haiku: the newest Haiku",
        "opus[1m]" to "opus[1m]: Opus with a million-token window",
        "sonnet[1m]" to "sonnet[1m]: Sonnet with a million-token window",
        "opusplan" to "opusplan: Opus to plan, Sonnet to carry it out",
    )

    /** The words for [model] in a picker: "Default" for none, an alias with its meaning, a Claude id by name, else the id. */
    fun label(model: String, provider: String = ""): String {
        val m = model.trim()
        if (m.isEmpty()) return "Default"
        if (provider == Providers.claudeCode.id || provider.isEmpty()) ALIASES[m]?.let { return it }
        return if (m.lowercase().contains("claude")) short(m) else m
    }

    /**
     * [model] in a few words, for a line with no room for an alias's meaning: "Default", an alias as it is ("fable"), a
     * Claude id by name ("Fable 5.2"), anything else exactly as written — a tagged id such as `qwen2.5:14b` or
     * `…:free` keeps its tag.
     */
    fun shortLabel(model: String, provider: String = ""): String {
        val m = model.trim()
        if (m.isEmpty()) return "Default"
        if ((provider == Providers.claudeCode.id || provider.isEmpty()) && m in ALIASES) return m
        return if (m.lowercase().contains("claude")) short(m) else m
    }

    /** The model a provider said answered, in words: its name with the id beside it ("Fable 5.2 · claude-fable-5-2"). */
    fun served(served: String): String = short(served).let { n -> if (n.isEmpty() || n == served) served else "$n · $served" }

    /** What "Default" means for [provider] (a `Providers` id). */
    fun defaultMeans(provider: String): String = when (provider) {
        Providers.claudeCode.id -> "Default: whatever Claude Code itself uses for your plan (its own setting, else its default)."
        Providers.codex.id -> "Default: the model set in Codex's own configuration."
        Providers.anthropic.id -> "Default: ${short(AnthropicModels.DEFAULT)} (${AnthropicModels.DEFAULT})."
        else -> "Default: the server's own default model."
    }

    /** A line to say beside [provider]'s models, or null: Fable on a plan may draw on usage credits. */
    fun note(provider: String): String? = when (provider) {
        Providers.claudeCode.id -> "On a Pro or Max plan, Fable may draw on usage credits rather than the plan's own limits."
        else -> null
    }
}
