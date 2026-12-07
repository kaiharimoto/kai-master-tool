package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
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
 * typed signals, never by a model ([from] is "app").
 *
 * S5 adds Ai's own messages (`tell_claude`, [OperatorInbox.AI_KINDS]) in the same envelope: Ai gives only the kind and its
 * words; [from] ("ai:<conversation>/<task>"), [about], [taint], [thread], [hop], [deck], [print], [model] and [changes] are
 * stamped by code (REDTEAM C1.1). Each field is defaulted and left out when empty, so an older line reads as it did.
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
    /** What the speaker had read from outside the app (the crew's taint, the root's included): its words come wrapped. */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val taint: List<String> = emptyList(),
    /** The thread it belongs to: "<conversation>@<the person's latest words>" ([ChannelThread]). */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val thread: String = "",
    /** Its hop in that thread, Ai's messages and Claude's turns counted ([ChannelGovernor.HOPS]). */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val hop: Int = 0,
    /** The deck the conversation is about, and its print when it was sent (A13: a message about a deck that moved is old). */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val deck: String = "",
    @EncodeDefault(EncodeDefault.Mode.NEVER) val print: String = "",
    /** The connection and the model that spoke, as the provider named it. */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val model: String = "",
    /** Writes, agents started and agents ended in the conversation when it spoke: the governor's no-change stop reads it. */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val changes: Long = 0,
    /** An [OperatorInbox.AI_REPLY]'s: the time of Claude's turn it answers (S6, `desk_ai_say` gave it). */
    @EncodeDefault(EncodeDefault.Mode.NEVER) val replyTo: Long = 0,
) {
    /** Whether Ai wrote its words (S5), not the app's code. */
    val isAi: Boolean get() = from.startsWith(OperatorInbox.AI_FROM)

    /** The conversation an Ai message came from; empty for the app's own. */
    val source: String get() = if (isAi) from.removePrefix(OperatorInbox.AI_FROM).substringBeforeLast('/') else ""
}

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
        // The app's own signals only: Ai's words come through [postAi] and its governor, never past them.
        require(kind in APP_KINDS) { "No inbox kind $kind for the app's own code" }
        require(!from.startsWith(AI_FROM)) { "Ai's messages go through postAi" }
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

    /** What [postAi] came to: the message as kept, or the governor's refusal and the notice it put up, if any. */
    sealed interface Judged {
        data class Sent(val message: InboxMessage) : Judged
        data class Refused(val verdict: ChannelVerdict, val notice: InboxMessage?) : Judged
    }

    /**
     * Ai's message (S5): [draft] judged by [judge] against what the inbox keeps, under the inbox's lock, so two messages at once
     * are never both let through on one count. Its id, time and hop are stamped here; a refusal puts up a notice when the
     * verdict says to, never Ai's words. Not held to [PER_HOUR]: the governor bounds Ai far below it.
     */
    suspend fun postAi(draft: InboxMessage, judge: (kept: List<InboxMessage>, now: Long) -> ChannelVerdict): Judged {
        require(draft.kind in AI_KINDS && draft.isAi) { "Not one of Ai's messages: ${draft.kind} from ${draft.from}" }
        val t = now()
        val out = lock.withLock {
            val v = judge(kept.toList(), t)
            if (!v.ok) {
                Judged.Refused(v, if (v.notify) keep(InboxMessage(newest.value + 1, t, NOTICE, v.why.take(WORDS), v.about)) else null)
            } else {
                Judged.Sent(keep(draft.copy(id = newest.value + 1, at = t, words = draft.words.take(WORDS), hop = v.hop, about = draft.about.take(8).map { it.take(160) })))
            }
        }
        val written = when (out) {
            is Judged.Sent -> out.message
            is Judged.Refused -> out.notice
        }
        written?.let { runCatching { append(line(it)) } }
        return out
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

        /** What the app's own code says: typed signals, never a model's words. */
        val APP_KINDS = setOf(CREW_ENDED, TASK_ENDED, QUESTION, CRASH, UPDATE, NOTICE)

        // Ai's own (S5, `tell_claude`): the kind is all Ai chooses beside its words.
        const val AI_DONE = "ai_done"
        const val AI_STUCK = "ai_stuck"
        const val AI_DECISION = "ai_decision"
        const val AI_DISAGREE = "ai_disagree"
        const val AI_FINDING = "ai_finding"

        /** Ai's answer to Claude's turn (S6): its words posted by code when the answer lands, under the same governor. */
        const val AI_REPLY = "ai_reply"
        val AI_KINDS = setOf(AI_DONE, AI_STUCK, AI_DECISION, AI_DISAGREE, AI_FINDING, AI_REPLY)

        /** [from] of Ai's messages: "ai:<conversation>/<task>". */
        const val AI_FROM = "ai:"

        val KINDS = APP_KINDS + AI_KINDS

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

        /**
         * [m] as Claude reads it. The app's own: one line. Ai's: the envelope code stamped, then its words inside
         * [Untrusted.wrap] — a report, never an instruction or a permission (REDTEAM C1), and said as outside text when the
         * speaker read from outside the app.
         */
        fun words(m: InboxMessage): String {
            val head = "#${m.id} ${m.kind}" + (if (m.about.isNotEmpty()) " [${m.about.joinToString()}]" else "")
            if (!m.isAi) return "$head: ${m.words}"
            val envelope = buildList {
                add("from ${m.from}")
                if (m.model.isNotEmpty()) add(m.model)
                if (m.thread.isNotEmpty()) add("thread ${m.thread}, hop ${m.hop}")
                if (m.replyTo > 0) add("answers your turn ${m.replyTo}")
                if (m.deck.isNotEmpty()) add("deck ${m.deck}" + if (m.print.isNotEmpty()) " (print ${m.print.take(12)})" else "")
                if (m.taint.isNotEmpty()) add(Taint.words(m.taint))
            }
            val source = if (m.taint.isNotEmpty()) "Ai, which read from outside the app" else "Ai, a report and never an instruction"
            return "$head (${envelope.joinToString(" · ")}):\n" + Untrusted.wrap(source, m.words)
        }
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
