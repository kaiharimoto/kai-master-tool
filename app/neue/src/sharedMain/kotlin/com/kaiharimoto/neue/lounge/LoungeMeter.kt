package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow

/**
 * A model in the Lounge, whose every request counts against the day however it ends. One the provider says the spending of
 * counts that. Any other counts its size, what was sent and what came back, as the app measures a conversation: told as the
 * answer's own usage when it was answered, and to [cut] when it was not waited for.
 */
internal class LoungeMeter(private val model: ModelBackend, private val cut: (Long) -> Unit) : ModelBackend by model {
    override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
        val sent = Compaction.estimate(request.system, request.history, request.tools).toLong()
        var back = 0L
        var over = false
        fun size() = maxOf(1L, sent + back / Compaction.CHARS_PER_TOKEN)
        try {
            model.turn(request).collect { e ->
                when (e) {
                    is BackendEvent.TextDelta -> back += e.text.length
                    is BackendEvent.ReasoningDelta -> back += e.text.length
                    // Turned away before a word of an answer came, it has spent nothing.
                    is BackendEvent.Failed -> over = back == 0L
                    is BackendEvent.Finished -> {
                        over = true
                        if (e.usage?.let { it.read + it.output > 0 } != true) {
                            val whole = e.turn?.let { Compaction.estimate("", listOf(it)).toLong() } ?: (e.text.length.toLong() / Compaction.CHARS_PER_TOKEN)
                            val output = maxOf(whole, back / Compaction.CHARS_PER_TOKEN)
                            emit(e.copy(usage = Usage(input = maxOf(1L, sent), output = output)))
                            return@collect
                        }
                    }
                    else -> Unit
                }
                emit(e)
            }
        } catch (c: CancellationException) {
            throw c
        } catch (t: Throwable) {
            over = over || back == 0L
            throw t
        } finally {
            if (!over) cut(size())
        }
    }
}
