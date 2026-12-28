package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.transformWhile

/**
 * [inner], held to the person's settings as they stand at each step (B1334): a run lasts through a night, and what it began
 * under may have been changed since. [ended]: why it may be asked no more, or null; what it was saying then is cut off there.
 * [web]: whether the provider may still reach the web on its own side, which only ever takes away from what a request was given.
 * [webEnds]: the same, asked of an app that holds its web already and would be ended for it: only what the person tightened.
 */
class HeldBackend(
    val inner: ModelBackend,
    private val ended: () -> String? = { null },
    private val web: () -> Boolean = { true },
    private val webEnds: () -> Boolean = web,
) : ModelBackend {
    override val runsOwnLoop: Boolean get() = inner.runsOwnLoop
    override val takesQueueMidRun: Boolean get() = inner.takesQueueMidRun

    override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
        ended()?.let {
            emit(BackendEvent.Failed(it))
            return@flow
        }
        val given = request.serverWeb && web()
        var began = false
        var why: String? = null
        emitAll(
            inner.turn(request.copy(serverWeb = given)).transformWhile { e ->
                emit(e)
                // An answer that is whole, or a failure, is told as it is.
                if (e is BackendEvent.Finished || e is BackendEvent.Failed || e.paid != null) return@transformWhile true
                began = began || e is BackendEvent.TextDelta || e is BackendEvent.ReasoningDelta || e is BackendEvent.ToolSeen
                // An app with a loop of its own has its web from its launch: it is ended where it reaches for it, and not before.
                val reaches = given && inner.runsOwnLoop && e is BackendEvent.ToolSeen && reachesWeb(e.name)
                why = ended() ?: if (reaches && !webEnds()) WEB_CLOSED else null
                why == null
            },
        )
        why?.let {
            if (began) emit(BackendEvent.Lost(null, whole = false))
            emit(BackendEvent.Failed(it))
        }
    }

    companion object {
        const val AI_OFF = "Ai was turned off."
        const val REMOVED = "The connection it ran on was removed."
        const val WEB_CLOSED = "It reached for the web by itself, which the settings no longer allow, so it was stopped there."

        /** What is said as [name] is turned off with [work] going on: one sentence, or null when nothing was. */
        fun stopped(name: String, work: List<String>): String? = when (work.size) {
            0 -> null
            1 -> "$name is off, which stopped ${work[0]}."
            else -> "$name is off, which stopped ${work.dropLast(1).joinToString(", ")} and ${work.last()}."
        }

        /**
         * Whether [why] a model failed is that it may be asked no more: whoever asks it stops there, and holds it for neither a
         * forfeit nor a wrong answer. [why] begins with the app's own words, never a model's; what an answer cut off in the middle
         * may have cost is said after them ([com.kaiharimoto.mastertool.core.ai.wire.ProviderTrouble.UNCOUNTED]).
         */
        fun ends(why: String?): Boolean = why != null && (why.startsWith(AI_OFF) || why.startsWith(REMOVED))

        private fun reachesWeb(tool: String): Boolean = tool.lowercase().replace("_", "") in setOf("websearch", "webfetch")
    }
}
