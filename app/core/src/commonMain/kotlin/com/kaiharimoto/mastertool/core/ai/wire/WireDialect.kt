package com.kaiharimoto.mastertool.core.ai.wire

/**
 * Which OpenAI-compatible provider an endpoint is, where it matters on the wire (provider mix, 2026-12, kai: "make sure our
 * provider choices are vast"). Read from the endpoint's host, never from a model's name: a router serves many makers and
 * speaks OpenAI's shape alone.
 *
 * - [DEEPSEEK]: with tools, each assistant turn's `reasoning_content` must be sent back, or the API answers 400.
 * - [GEMINI]: each function call's thought signature must be sent back on the call it came on.
 * - [XAI]: Grok. Its reasoning models refuse `presence_penalty`, `frequency_penalty` and `stop`, which the wire never sends.
 */
object WireDialect {
    const val DEEPSEEK = "deepseek"
    const val GEMINI = "gemini"
    const val XAI = "xai"

    /** The dialect of [baseUrl], or "" for every other endpoint. */
    fun of(baseUrl: String): String {
        val host = baseUrl.trim().substringAfter("://", baseUrl.trim()).substringBefore('/').substringBefore(':').lowercase()
        fun on(domain: String) = host == domain || host.endsWith(".$domain")
        return when {
            on("deepseek.com") -> DEEPSEEK
            on("generativelanguage.googleapis.com") -> GEMINI
            on("x.ai") -> XAI
            else -> ""
        }
    }
}
