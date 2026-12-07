package com.kaiharimoto.mastertool.core.operator

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * One thing the app has to say to Claude at the desk (`docs/operator/REDTEAM.md` §5a, S4a): a crew's end, a task's end short
 * of done, a question waiting in the tray, a crash found at launch, an update's outcome. Written by the app's own code from
 * typed signals, never by a model ([from] is "app"); S5 adds Ai's own messages, in the same envelope, stamped by code.
 */
@Serializable
data class InboxMessage(
    val id: Long,
    val at: Long,
    /** One of [OperatorInbox.KINDS]. */
    val kind: String,
    val words: String,
    /** What it is about, as code knows it: "crew:<conversation>", "task:<conversation>/<task>", "crash:<id>"… */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val about: List<String> = emptyList(),
    @EncodeDefault(EncodeDefault.Mode.NEVER) val from: String = "app",
)

/**
 * The operator's inbox (S4a): messages in order, each with a rising id; a client reads after its cursor ([after]) or waits
 * for the next one ([wait]) — the long poll that lets Claude wait without polling (IMPROVEMENTS #11). Kept in memory, the
 * newest [KEEP]; the host appends each to `<data>/operator/inbox.jsonl` ([line]) and reads it back at launch ([restore]),
 * so ids keep rising across restarts and a cursor stays good.
 *
 * Bounded: the same kind about the same things said again within [SAME_MS] is one message, and at most [PER_HOUR] messages
 * an hour are kept — past that, one line says how many were dropped. Safe from any coroutine.
 */
class OperatorInbox(private val now: () -> Long, private val append: (String) -> Unit = {}) {
    private val lock = Mutex()
    private val kept = ArrayDeque<InboxMessage>()
    private val newest = MutableStateFlow(0L)
    private var hour = 0L
    private var inHour = 0
    private var dropped = 0

    /** The messages a file held, oldest first: ids continue after the last. */
    suspend fun restore(lines: Sequence<String>) = lock.withLock {
        lines.mapNotNull { l -> runCatching { json.decodeFromString(InboxMessage.serializer(), l) }.getOrNull() }.forEach { m ->
            kept.addLast(m)
            if (kept.size > KEEP) kept.removeFirst()
            if (m.id > newest.value) newest.value = m.id
        }
    }

    /** Says [words] of [kind] about [about]; the message kept, or null when it repeats one just said or the hour is full. */
    suspend fun post(kind: String, words: String, about: List<String> = emptyList(), from: String = "app"): InboxMessage? {
        require(kind in KINDS) { "No inbox kind $kind" }
        val t = now()
        val m = lock.withLock {
            val same = kept.lastOrNull { it.kind == kind && it.about == about && it.from == from }
            if (same != null && t - same.at < SAME_MS && same.words == words) return null
            if (t - hour >= HOUR_MS) {
                if (dropped > 0) keep(InboxMessage(newest.value + 1, t, NOTICE, "$dropped messages were not kept last hour: more than $PER_HOUR an hour."))
                hour = t
                inHour = 0
                dropped = 0
            }
            if (inHour >= PER_HOUR) {
                dropped++
                return null
            }
            inHour++
            keep(InboxMessage(newest.value + 1, t, kind, words.take(WORDS), about.take(8).map { it.take(160) }, from))
        }
        runCatching { append(line(m)) }
        return m
    }

    private fun keep(m: InboxMessage): InboxMessage {
        kept.addLast(m)
        if (kept.size > KEEP) kept.removeFirst()
        newest.value = m.id
        return m
    }

    /** The newest id: a cursor that is up to date. */
    val last: Long get() = newest.value

    /** Up to [limit] messages after [cursor], oldest first. */
    suspend fun after(cursor: Long, limit: Int = 50): List<InboxMessage> = lock.withLock { kept.filter { it.id > cursor }.take(limit) }

    /** Whether messages after [cursor] were let go before they were read (the cursor is older than what is kept). */
    suspend fun missed(cursor: Long): Boolean = lock.withLock { kept.isNotEmpty() && cursor < kept.first().id - 1 }

    /** The messages after [cursor], waiting up to [timeoutMs] for one when there are none; empty when none came. */
    suspend fun wait(cursor: Long, timeoutMs: Long, limit: Int = 50): List<InboxMessage> {
        after(cursor, limit).takeIf { it.isNotEmpty() }?.let { return it }
        withTimeoutOrNull(timeoutMs) { newest.first { it > cursor } }
        return after(cursor, limit)
    }

    companion object {
        const val CREW_ENDED = "crew_ended"
        const val TASK_ENDED = "task_ended"
        const val QUESTION = "question"
        const val CRASH = "crash"
        const val UPDATE = "update"
        const val NOTICE = "notice"
        val KINDS = setOf(CREW_ENDED, TASK_ENDED, QUESTION, CRASH, UPDATE, NOTICE)

        const val KEEP = 500
        const val FILE = "inbox.jsonl"
        const val FILE_LIMIT = 1_000_000L
        const val WORDS = 600
        const val SAME_MS = 60_000L
        const val HOUR_MS = 3_600_000L
        const val PER_HOUR = 120

        /** The longest wait through the tunnel: under Cloudflare's 100 s proxy timeout, with room (REDTEAM R3). */
        const val WAIT_TUNNEL_MS = 50_000L

        /** The longest wait on this computer. */
        const val WAIT_HERE_MS = 240_000L

        val json = Json { ignoreUnknownKeys = true }

        /** [m] as a line of the inbox's file. */
        fun line(m: InboxMessage): String = json.encodeToString(InboxMessage.serializer(), m)

        /** [m] as Claude reads it: one line. */
        fun words(m: InboxMessage): String = "#${m.id} ${m.kind}" + (if (m.about.isNotEmpty()) " [${m.about.joinToString()}]" else "") + ": ${m.words}"
    }
}

/** A reader of the inbox (S4a): where it read to, and when it last read — the app's side of "who is listening" (A7). */
@Serializable
data class OperatorReader(val cursor: Long = 0, val at: Long = 0) {
    companion object {
        const val FILE = "readers.json"
        const val DEFAULT = "claude"
        const val WAITS = 3
        private val json = Json { ignoreUnknownKeys = true }
        private val map = MapSerializer(String.serializer(), OperatorReader.serializer())

        fun read(text: String?): Map<String, OperatorReader> = text?.let { runCatching { json.decodeFromString(map, it) }.getOrNull() }.orEmpty()
        fun write(readers: Map<String, OperatorReader>): String = json.encodeToString(map, readers)
    }
}
