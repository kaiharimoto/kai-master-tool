package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire

/**
 * Work whose test is kept on this computer must never run where the model can read this computer's files (1.1.47, the
 * exam; Phase S, Shootout's judging; W.3, Sleep's sweep and Deep's answers): Codex's read-only sandbox still reads any file
 * through its shell, so a held-out replay, a person's blind answer or a sleep's frozen probes would be in reach. One
 * refusal, in one set of words, for every such feature: a new one that keeps its test on disk calls it too.
 */
object BlindWork {
    fun refusal(provider: String?, what: String): String? =
        if (Providers.byId(provider)?.wire == Wire.CODEX_CLI) {
            "$what does not run on Codex: Codex can read this computer's files, where the held-out answers are kept, so it would " +
                "not be blind. Run it on Claude Code or an API connection."
        } else {
            null
        }

    /**
     * Blind work's connection is pinned when it begins (the X.5 review): why a step may not run on the connection set now
     * ([nowId], [nowModel], [nowProvider]) when the work began on [pinnedId]/[pinnedModel], or null. A change of connection
     * mid-work stops it — the rest is never run on another model, or on Codex, under the first one's name.
     */
    fun pinRefusal(pinnedId: String, pinnedModel: String, nowId: String?, nowModel: String?, nowProvider: String?, what: String): String? =
        refusal(nowProvider, what) ?: if (nowId != pinnedId || nowModel != pinnedModel) {
            "$what began on another connection, and stops here rather than go on with a different model under its name: start it again."
        } else {
            null
        }
}
