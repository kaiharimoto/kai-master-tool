package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map

/**
 * What is taken out of a failure's words before they are kept or shown: every key the app holds, and all of a web address
 * but its host. A provider may repeat the key it was sent, and a failed request names its address, which may hold one.
 */
object Withheld {
    const val KEY = "[a key, withheld]"

    /** A value shorter than this is a word more often than a key, and is left. */
    const val SHORTEST = 8

    private val ADDRESS = Regex("""https?://[^\s"'<>)\]]+""", RegexOption.IGNORE_CASE)

    /** [text] less each of [secrets], and with each web address its host alone. */
    fun from(text: String, secrets: Collection<String>): String =
        ADDRESS.replace(keys(text, secrets)) { host(it.value).ifBlank { "an address" } }

    /** [text] less each of [secrets], the longest first so that none leaves its end behind. */
    fun keys(text: String, secrets: Collection<String>): String =
        secrets.map { it.trim() }.filter { it.length >= SHORTEST }.distinct().sortedByDescending { it.length }
            .fold(text) { t, key -> t.replace(key, KEY) }

    /** The host of [url] alone: no name or password before it, no port, path, query or fragment after. Blank when it has none. */
    fun host(url: String): String {
        val authority = url.substringAfter("://").split('/', '\\', '?', '#').first().substringAfterLast('@')
        return if (authority.startsWith('[')) authority.substringBefore(']') + "]" else authority.substringBefore(':')
    }
}

/** [inner], every failure and status it reports, and what it throws, said as [Withheld] leaves it. [secrets] are read then. */
class WithheldBackend(val inner: ModelBackend, private val secrets: () -> Collection<String>) : ModelBackend {
    override val runsOwnLoop: Boolean get() = inner.runsOwnLoop
    override val takesQueueMidRun: Boolean get() = inner.takesQueueMidRun

    override fun turn(request: TurnRequest): Flow<BackendEvent> = inner.turn(request)
        .map { e ->
            when (e) {
                is BackendEvent.Failed -> e.copy(message = Withheld.from(e.message, secrets()))
                is BackendEvent.Status -> e.copy(text = Withheld.from(e.text, secrets()))
                else -> e
            }
        }
        .catch { t ->
            if (t is CancellationException) throw t
            val said = t.message ?: throw t
            val left = Withheld.from(said, secrets())
            throw if (left == said) t else IllegalStateException(left)
        }
}
