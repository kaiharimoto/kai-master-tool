package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.duel.match.AgentPlayer
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow

/**
 * A model in the Lounge, whose every request counts against the day ([LoungeSpending]) however it ends: by what the provider
 * says it spent, else by its size, which is what was sent and what came back as the app measures a conversation.
 */
internal class LoungeMeter(private val model: ModelBackend, private val spending: LoungeSpending) : ModelBackend by model {
    /** The provider refused the key or the login of the last request. */
    var refused = false
        private set

    override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
        val sent = Compaction.estimate(request.system, request.history, request.tools).toLong()
        var back = 0L
        // Of an answer that came whole: its own size, and what the provider says.
        var whole = 0L
        var told: Long? = null
        var failed = false
        var lost = false
        refused = false
        spending.begun(sent)
        try {
            model.turn(request).collect { e ->
                when (e) {
                    is BackendEvent.TextDelta -> back += e.text.length
                    is BackendEvent.ReasoningDelta -> back += e.text.length
                    // Begun on and paid for, though not a word of it came.
                    is BackendEvent.Lost -> { lost = true; if (e.whole) told = e.usage?.let { it.read + it.output }?.takeIf { it > 0 } }
                    is BackendEvent.Failed -> { failed = true; refused = e.auth }
                    is BackendEvent.Finished -> {
                        whole = e.turn?.let { Compaction.estimate("", listOf(it)).toLong() } ?: (e.text.length.toLong() / Compaction.CHARS_PER_TOKEN)
                        told = e.usage?.let { it.read + it.output }?.takeIf { it > 0 }
                    }
                    else -> Unit
                }
                emit(e)
            }
        } finally {
            // One turned away before a word of an answer came has spent nothing.
            val away = failed && !lost && back == 0L && whole == 0L
            val size = maxOf(1L, sent + maxOf(whole, back / Compaction.CHARS_PER_TOKEN))
            spending.over(sent, told ?: if (away) 0L else size)
        }
    }

    /** [player]'s cue, on this model: a refused key said so, in a word the room may read. */
    suspend fun cue(player: AgentPlayer, text: String, tools: ToolRunner): CueResult {
        val result = player.cue(text, tools)
        return if (result.failed != null && refused) result.copy(failed = REFUSED) else result
    }

    companion object {
        /** Why a session gave no answer, as a room is told it: these alone, never the provider's words, which are in the traces. */
        const val SILENT = "the model stopped without an answer"
        const val REFUSED = "the provider refused the connection"
        const val FAILED = "the provider could not answer"

        const val OFF = "Ai was turned off"
        const val REMOVED = "the connection it ran on was removed"

        fun whyNot(failed: String): String = if (failed.startsWith(HeldBackend.AI_OFF)) OFF else if (failed.startsWith(HeldBackend.REMOVED)) REMOVED else listOf(SILENT, REFUSED).firstOrNull { it.equals(failed.trimEnd('.'), ignoreCase = true) } ?: FAILED
    }
}
