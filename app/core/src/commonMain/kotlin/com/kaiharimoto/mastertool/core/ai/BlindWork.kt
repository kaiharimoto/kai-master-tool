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
}
