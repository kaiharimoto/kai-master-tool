package com.kaiharimoto.mastertool.core.ai.providers

import com.kaiharimoto.mastertool.core.update.DesktopOs

/** How a provider is reached: which backend the app builds for it. */
enum class Wire {
    /** The user's own `claude` CLI (Claude Code), on their Claude plan. Desktop only. */
    CLAUDE_CLI,

    /** The user's own `codex` CLI, on their ChatGPT plan. Desktop only. */
    CODEX_CLI,

    /** Anthropic's API with a key, through the official SDK. */
    ANTHROPIC,

    /** Any OpenAI-compatible Chat Completions endpoint. */
    OPENAI_COMPAT,
}

/** The wizard's first question, "how do you want to connect?", answered. */
enum class ConnectKind(val title: String, val line: String) {
    PLAN("I pay for Claude or ChatGPT", "Use your subscription through its command-line app on this computer."),
    KEY("I have an API key", "Anthropic, OpenAI, Google Gemini or OpenRouter, billed by use."),
    LOCAL("Run it on my own machine", "Ollama, LM Studio, or any OpenAI-compatible server."),
}

/** One way to reach a model, with everything the wizard needs to walk the person through it. */
data class Provider(
    val id: String,
    val label: String,
    val kind: ConnectKind,
    val wire: Wire,
    val blurb: String,
    /** Where the base URL is, for an API ([Wire.ANTHROPIC], [Wire.OPENAI_COMPAT]). */
    val baseUrl: String? = null,
    /** Where a key is made. */
    val keyPage: String? = null,
    /** The environment variable a key is often already in, offered on the desktop. */
    val envVars: List<String> = emptyList(),
    /** What the key looks like, to catch a paste of the wrong thing ("sk-ant-"). */
    val keyPrefix: String? = null,
    val needsKey: Boolean = false,
    /** Model ids to prefer, in order, from what the provider lists (substring match). */
    val prefer: List<String> = emptyList(),
    /** Models to offer when the provider cannot list them (the CLIs' aliases). */
    val presetModels: List<String> = emptyList(),
    /** Effort levels the model takes; empty when it has none. */
    val efforts: List<String> = emptyList(),
    val defaultEffort: String = "",
    val desktopOnly: Boolean = false,
    /** The program's name on the PATH, for a CLI. */
    val program: String? = null,
    /** A line the wizard must say plainly before the person commits. */
    val caution: String? = null,
    /** Extra headers every request carries. */
    val headers: Map<String, String> = emptyMap(),
    val sendsEffort: Boolean = false,
    /** Docs for the provider, for "Read more". */
    val docs: String? = null,
)

object Providers {
    val EFFORTS = listOf("low", "medium", "high", "xhigh", "max")

    val claudeCode = Provider(
        id = "claude-code",
        label = "Claude Code",
        kind = ConnectKind.PLAN,
        wire = Wire.CLAUDE_CLI,
        blurb = "Your Claude Pro or Max plan, through Claude Code installed on this computer.",
        // Claude Code's aliases and full ids (code.claude.com/docs/en/model-config, 2026-12): an alias follows the newest of
        // its kind, a full id pins one. `ModelNames` says each by name.
        presetModels = listOf(
            "", "default", "best", "fable", "opus", "sonnet", "haiku", "opus[1m]", "sonnet[1m]", "opusplan",
            "claude-fable-5-2", "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5",
        ),
        efforts = EFFORTS,
        defaultEffort = "medium",
        desktopOnly = true,
        program = "claude",
        caution = "This uses your own Claude Code login on this computer; the app never sees your password or token. " +
            "Anthropic's terms restrict third-party products from offering claude.ai login, so treat this as personal use " +
            "at your own discretion. An Anthropic API key is the fully supported way.",
        docs = "https://code.claude.com/docs/en/setup",
    )

    val codex = Provider(
        id = "codex",
        label = "Codex",
        kind = ConnectKind.PLAN,
        wire = Wire.CODEX_CLI,
        blurb = "Your ChatGPT Plus or Pro plan, through OpenAI's Codex CLI installed on this computer.",
        presetModels = listOf(""),
        efforts = listOf("low", "medium", "high"),
        defaultEffort = "medium",
        desktopOnly = true,
        program = "codex",
        docs = "https://developers.openai.com/codex/cli",
    )

    val anthropic = Provider(
        id = "anthropic",
        label = "Anthropic",
        kind = ConnectKind.KEY,
        wire = Wire.ANTHROPIC,
        blurb = "Claude through Anthropic's API, with a key from the Claude Console.",
        baseUrl = "https://api.anthropic.com",
        keyPage = "https://console.anthropic.com/settings/keys",
        envVars = listOf("ANTHROPIC_API_KEY"),
        keyPrefix = "sk-ant-",
        needsKey = true,
        prefer = listOf("claude-opus-5-5", "claude-sonnet-5-5", "claude-fable-5-2", "claude-fable-5-1", "claude-haiku-5-5", "claude-haiku-4-5"),
        efforts = EFFORTS,
        defaultEffort = "medium",
        docs = "https://docs.claude.com/en/api/getting-started",
    )

    val openai = Provider(
        id = "openai",
        label = "OpenAI",
        kind = ConnectKind.KEY,
        wire = Wire.OPENAI_COMPAT,
        blurb = "GPT models through OpenAI's API, with a key from the OpenAI platform.",
        baseUrl = "https://api.openai.com/v1",
        keyPage = "https://platform.openai.com/api-keys",
        envVars = listOf("OPENAI_API_KEY"),
        keyPrefix = "sk-",
        needsKey = true,
        prefer = listOf("gpt-5", "gpt-4.1", "gpt-4o", "o4", "o3"),
        efforts = listOf("low", "medium", "high"),
        sendsEffort = true,
        docs = "https://platform.openai.com/docs/quickstart",
    )

    val gemini = Provider(
        id = "gemini",
        label = "Google Gemini",
        kind = ConnectKind.KEY,
        wire = Wire.OPENAI_COMPAT,
        blurb = "Gemini through Google AI Studio's API key (its OpenAI-compatible endpoint).",
        baseUrl = "https://generativelanguage.googleapis.com/v1beta/openai",
        keyPage = "https://aistudio.google.com/apikey",
        envVars = listOf("GEMINI_API_KEY", "GOOGLE_API_KEY"),
        keyPrefix = "AI",
        needsKey = true,
        prefer = listOf("gemini-3", "gemini-2.5-pro", "gemini-2.5-flash"),
        docs = "https://ai.google.dev/gemini-api/docs/openai",
    )

    val openrouter = Provider(
        id = "openrouter",
        label = "OpenRouter",
        kind = ConnectKind.KEY,
        wire = Wire.OPENAI_COMPAT,
        blurb = "Hundreds of models behind one key, billed through OpenRouter.",
        baseUrl = "https://openrouter.ai/api/v1",
        keyPage = "https://openrouter.ai/keys",
        envVars = listOf("OPENROUTER_API_KEY"),
        keyPrefix = "sk-or-",
        needsKey = true,
        prefer = listOf("anthropic/claude-opus-5", "anthropic/claude-sonnet-5", "openai/gpt-5", "google/gemini"),
        headers = mapOf("HTTP-Referer" to "https://github.com/kaiharimoto/kai-master-tool", "X-Title" to "Neue Master Tool"),
        docs = "https://openrouter.ai/docs/quickstart",
    )

    /**
     * Any service with an OpenAI-compatible API and a key (kai: "allow me to use API keys that
     * are openai compatible with different custom providers"): its address, typed or filled from
     * [compatiblePresets], its key and a name of the person's own. Each is a connection of its
     * own, with its own address and key, so several live side by side.
     */
    val compatible = Provider(
        id = "compatible",
        label = "Another provider",
        kind = ConnectKind.KEY,
        wire = Wire.OPENAI_COMPAT,
        blurb = "Any service with an OpenAI-compatible API and a key: DeepSeek, Grok (xAI), Groq, Mistral, Together and more.",
        baseUrl = "",
        needsKey = true,
    )

    /** A service [compatible] fills in with a tap: its API's address, where its keys are made. */
    data class Preset(val name: String, val baseUrl: String, val keyPage: String? = null)

    /** Checked: each answers `GET <baseUrl>/models` asking for a key. */
    val compatiblePresets = listOf(
        Preset("DeepSeek", "https://api.deepseek.com/v1", "https://platform.deepseek.com/api_keys"),
        Preset("Groq", "https://api.groq.com/openai/v1", "https://console.groq.com/keys"),
        Preset("Mistral", "https://api.mistral.ai/v1", "https://console.mistral.ai/api-keys"),
        // Grok's API (xAI; its docs moved to docs.grok.com, 2026-12).
        Preset("Grok (xAI)", "https://api.x.ai/v1", "https://console.x.ai"),
        Preset("Together", "https://api.together.xyz/v1", "https://api.together.ai/settings/api-keys"),
        Preset("Fireworks", "https://api.fireworks.ai/inference/v1"),
        Preset("Cerebras", "https://api.cerebras.ai/v1", "https://cloud.cerebras.ai"),
        Preset("Moonshot", "https://api.moonshot.ai/v1", "https://platform.moonshot.ai/console/api-keys"),
        // Xiaomi MiMo, pay-as-you-go (its Token Plan keys use their own address, typed in by hand).
        Preset("Xiaomi MiMo", "https://api.xiaomimimo.com/v1", "https://platform.xiaomimimo.com/#/console/api-keys"),
    )

    /** Whether [provider] is reached at an address the person gives (a local server, or [compatible]). */
    fun typedAddress(provider: Provider): Boolean = provider.kind == ConnectKind.LOCAL || provider.id == compatible.id

    /**
     * What is wrong with [url] as an API's address, or null when it will do: https, or plain http
     * to this device or a private network, and a real host.
     */
    fun addressProblem(url: String): String? {
        val u = url.trim()
        if (u.isEmpty()) return "Type the API's address, up to /v1."
        if (!u.startsWith("https://", ignoreCase = true) && !u.startsWith("http://", ignoreCase = true)) return "The address starts with https://."
        if (u.substringAfter("://").substringBefore('/').isBlank()) return "The address needs a host, like api.example.com."
        if (!plainHttpAllowed(u)) return "Plain http only on this machine or your own network; anything further needs https."
        return null
    }

    val ollama = Provider(
        id = "ollama",
        label = "Ollama",
        kind = ConnectKind.LOCAL,
        wire = Wire.OPENAI_COMPAT,
        blurb = "Models running on your own computer with Ollama. Choose one that can call tools.",
        baseUrl = "http://localhost:11434/v1",
        docs = "https://ollama.com/download",
    )

    val lmstudio = Provider(
        id = "lmstudio",
        label = "LM Studio",
        kind = ConnectKind.LOCAL,
        wire = Wire.OPENAI_COMPAT,
        blurb = "Models running in LM Studio's local server. Choose one that can call tools.",
        baseUrl = "http://localhost:1234/v1",
        docs = "https://lmstudio.ai/docs/app/api",
    )

    val custom = Provider(
        id = "custom",
        label = "Another server",
        kind = ConnectKind.LOCAL,
        wire = Wire.OPENAI_COMPAT,
        blurb = "Any server that speaks OpenAI's Chat Completions: vLLM, llama.cpp, a gateway at work.",
        baseUrl = "",
    )

    val all = listOf(claudeCode, codex, anthropic, openai, gemini, openrouter, compatible, ollama, lmstudio, custom)

    fun byId(id: String?): Provider? = all.firstOrNull { it.id == id }

    fun of(kind: ConnectKind): List<Provider> = all.filter { it.kind == kind }

    /** Whether [provider] can run on [os] (the CLIs need a desktop). */
    fun available(provider: Provider, os: DesktopOs): Boolean = !provider.desktopOnly || os != DesktopOs.ANDROID

    /**
     * The model the wizard picks first from what the provider listed: the first of
     * [Provider.prefer] that matches (newest-looking first among its matches), else
     * the first model listed.
     */
    fun recommended(provider: Provider, listed: List<String>): String? {
        val usable = chatModels(listed)
        provider.prefer.forEach { want ->
            usable.filter { it.contains(want, ignoreCase = true) }
                .sortedWith(compareBy<String> { it.contains("preview") || it.contains("exp") }.thenByDescending { it })
                .firstOrNull()?.let { return it }
        }
        // None of those named: one of the same family before whatever stands first in the list.
        val families = provider.prefer.map { it.substringBefore('-') }
        return usable.firstOrNull { m -> families.any { m.contains(it, ignoreCase = true) } } ?: usable.firstOrNull()
    }

    /** What a model list offers for chat: embeddings, speech, live voice, images and moderation left out. */
    fun chatModels(listed: List<String>): List<String> = listed.filterNot { id ->
        val m = id.lowercase()
        NOT_CHAT.any { it in m }
    }.distinct()

    private val NOT_CHAT = listOf("embed", "whisper", "tts", "dall-e", "moderation", "image", "audio", "transcribe", "realtime", "-live", "search-preview", "davinci", "babbage", "aqa", "veo-", "lyria", "sora", "robotics", "computer-use")

    /** How to install a CLI on [os], as a command to copy. */
    fun install(provider: Provider, os: DesktopOs): List<String> = when (provider.wire) {
        Wire.CLAUDE_CLI -> when (os) {
            DesktopOs.WINDOWS -> listOf("irm https://claude.ai/install.ps1 | iex", "npm install -g @anthropic-ai/claude-code")
            else -> listOf("curl -fsSL https://claude.ai/install.sh | bash", "npm install -g @anthropic-ai/claude-code")
        }
        Wire.CODEX_CLI -> when (os) {
            DesktopOs.MAC -> listOf("brew install --cask codex", "npm install -g @openai/codex")
            else -> listOf("npm install -g @openai/codex")
        }
        else -> emptyList()
    }

    /** How to sign a CLI in, as a command to run in a terminal. */
    fun login(provider: Provider): String? = when (provider.wire) {
        Wire.CLAUDE_CLI -> "claude auth login"
        Wire.CODEX_CLI -> "codex login"
        else -> null
    }

    /**
     * Whether [url] may be reached over plain `http`: only on this machine or the
     * local network. Anything on the internet must be `https`, where a key would
     * otherwise cross it in the clear.
     */
    /**
     * Whether [url] names the device the app runs on (localhost, 127.x, ::1). On a phone or
     * tablet that is the phone itself, not the computer the model server runs on — the
     * mistake kai hit in v1.3.28's setup.
     */
    fun isThisDevice(url: String): Boolean {
        val host = host(url.trim().lowercase().substringAfter("://")) ?: return false
        return host == "localhost" || host == "::1" || ipv4(host)?.first() == 127
    }

    /**
     * The host an address beginning with [rest] (its scheme taken off) is on, as every client reads it: up to the first `/`,
     * `?` or `#`, its port left off. Null for one with a name before its host, a backslash or a space, which clients read
     * differently.
     */
    private fun host(rest: String): String? {
        val authority = rest.substringBefore('/').substringBefore('?').substringBefore('#')
        if (authority.any { it == '@' || it == '\\' || it == '%' || it.isWhitespace() || it.isISOControl() }) return null
        if (authority.startsWith("[")) {
            val after = authority.substringAfter(']', "?")
            val port = after.isEmpty() || (after[0] == ':' && after.drop(1).all { it in '0'..'9' })
            return authority.substringBefore(']').removePrefix("[").takeIf { ':' in it && port }
        }
        return authority.substringBefore(':')
    }

    /** The four numbers of [host] when it is an address in numbers, written plainly: no other digits, none begun with a 0. */
    private fun ipv4(host: String): List<Int>? {
        val parts = host.split('.')
        if (parts.size != 4 || parts.any { p -> p.length !in 1..3 || p.any { it !in '0'..'9' } || (p.length > 1 && p[0] == '0') }) return null
        return parts.map { it.toInt() }.takeIf { all -> all.all { it <= 255 } }
    }

    /**
     * The address a local server's setup starts from: its own on a computer; empty on a phone
     * or tablet ([onDevice]), where the person types the computer's, after [examplePhoneAddress].
     */
    fun startingAddress(provider: Provider, onDevice: Boolean): String =
        if (onDevice && provider.kind == ConnectKind.LOCAL) "" else provider.baseUrl.orEmpty()

    /** How the computer's address looks, for [provider]'s port, on a phone or tablet. */
    fun examplePhoneAddress(provider: Provider): String {
        val port = provider.baseUrl?.substringAfter("://")?.substringBefore('/')?.substringAfter(':', "")?.takeIf { it.isNotEmpty() } ?: "8000"
        return "http://192.168.1.20:$port/v1"
    }

    fun plainHttpAllowed(url: String): Boolean {
        val u = url.trim().lowercase()
        if (u.startsWith("https://")) return true
        if (!u.startsWith("http://")) return false
        val host = host(u.removePrefix("http://")) ?: return false
        if (host == "localhost" || host == "::1" || host.endsWith(".local") || host.endsWith(".lan") || host.endsWith(".home.arpa")) return true
        val (a, b) = ipv4(host) ?: return false
        return a == 127 || a == 10 || (a == 192 && b == 168) || (a == 172 && b in 16..31) || (a == 100 && b in 64..127) || (a == 169 && b == 254)
    }

    /** A key that looks wrong for [provider], in words, or null when it will do. */
    fun keyProblem(provider: Provider, key: String): String? {
        val k = key.trim()
        if (k.isEmpty()) return if (provider.needsKey) "Paste the key first." else null
        if (k.any { it.isWhitespace() }) return "A key has no spaces; paste only the key."
        val prefix = provider.keyPrefix ?: return null
        if (!k.startsWith(prefix)) return "${provider.label} keys start with “$prefix”. Is this the right key?"
        return null
    }
}
