package com.kaiharimoto.mastertool.core.operator

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * Operate calls made safe to send again (`docs/operator/REDTEAM.md` R3, E3): a call with a `request_id` is answered once, and
 * the same id within [KEEP_MS] gets that first answer back with nothing run again — so a retry after Cloudflare gave up on a
 * long call, or after a restart, never installs twice or writes twice. An id still running is answered "under way".
 *
 * Kept in `operator/requests.jsonl` (device-only) by the host: [line] for each answer, [restore] at start. Not thread-safe on
 * its own: the host holds a lock round it.
 */
class OperatorRequests(private val now: () -> Long) {
    @Serializable
    data class Answered(val id: String, val tool: String, val at: Long, val text: String, val error: Boolean)

    private val answered = LinkedHashMap<String, Answered>()
    private val running = HashSet<String>()

    fun restore(lines: Sequence<String>) {
        lines.mapNotNull { runCatching { json.decodeFromString(Answered.serializer(), it) }.getOrNull() }.forEach { answered[it.id] = it }
        prune()
    }

    /** What to answer [id] of [tool] without running it: its first answer, "under way", a mismatch, or null to run it. */
    fun before(id: String, tool: String): Answered? {
        prune()
        answered[id]?.let { a ->
            return if (a.tool == tool) a.copy(text = "(Answered before for request $id, nothing run again.) " + a.text)
            else a.copy(text = "request_id $id was used for ${a.tool}: choose a new id for each request.", error = true)
        }
        if (id in running) return Answered(id, tool, now(), "Request $id is still under way: its answer comes when it ends. Send it again then.", true)
        running += id
        return null
    }

    /** [id]'s answer, kept; the line to append to the file. */
    fun after(id: String, tool: String, text: String, error: Boolean): String {
        running -= id
        val a = Answered(id, tool, now(), text.take(TEXT_MAX), error)
        answered[id] = a
        prune()
        return json.encodeToString(Answered.serializer(), a)
    }

    private fun prune() {
        val cut = now() - KEEP_MS
        answered.entries.removeAll { it.value.at < cut }
        while (answered.size > MAX) answered.remove(answered.keys.first())
    }

    companion object {
        const val FILE = "requests.jsonl"
        const val KEEP_MS = 24 * 3_600_000L
        const val MAX = 500
        const val TEXT_MAX = 4_000
        const val ID_MAX = 128
        private val json = Json { ignoreUnknownKeys = true }
    }
}
