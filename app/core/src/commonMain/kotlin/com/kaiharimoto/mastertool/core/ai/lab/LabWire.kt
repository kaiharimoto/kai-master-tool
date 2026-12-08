package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.wire.WireDialect

/**
 * Gap H10 (`docs/harness/AI-HARNESS.md`): the effort a lab arm names, sent on a DeepSeek connection, inside a lab run only. The
 * shipped wire sends `reasoning_effort` to OpenAI alone (`Providers.sendsEffort`), so every DeepSeek run thinks at the API's
 * default, "high". DeepSeek's own documentation (Thinking Mode, and Chat Completions, read 2026-12-08) takes `none` (thinking
 * off), `low`, `high` and `max`. The shipped default is unchanged until a trial says otherwise (the orchestrator, 2026-12-08).
 */
object LabWire {
    val DEEPSEEK_EFFORTS = listOf("none", "low", "high", "max")

    /**
     * Whether a lab run on [baseUrl] sends [effort]: only the arm's own effort (never the intensity's, so the baseline arm sends
     * what a shipped run sends: nothing), only to DeepSeek, only a value DeepSeek takes.
     */
    fun sendsEffort(baseUrl: String?, effort: String?): Boolean =
        effort != null && effort in DEEPSEEK_EFFORTS && baseUrl != null && WireDialect.of(baseUrl) == WireDialect.DEEPSEEK
}
