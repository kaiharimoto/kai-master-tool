package com.kaiharimoto.mastertool.core.operator

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * One call at the operator's door (`K.md` §2 law 6), a line of `<data>/operator/log.jsonl`: when, which door, from where,
 * which tool, a short input, ok or failed, how long. Never the token; a file's content would be counted, never kept.
 */
@Serializable
data class OperatorCall(
    val at: Long,
    /** `here` or `tunnel`. */
    val door: String,
    val address: String,
    /** The MCP method, or the tool for `tools/call`. */
    val tool: String,
    val input: String = "",
    val ok: Boolean = true,
    val ms: Long = 0,
    /** The client's name and version from `initialize`, when it said one. */
    val client: String = "",
    /** Why it failed, when it did. */
    val why: String = "",
    /** The refusal's code ([OperatorCodes]), when it said one. */
    val code: String = "",
    /**
     * An operate call's: the inbox messages read since the operate call before it (REDTEAM E5, [OperatorBecause]), written by
     * code — "what Claude did after Ai's message" is a query on these.
     */
    val because: List<Long> = emptyList(),
    /** A read's: the crews, campaigns and studies it read ([OperatorLock.readTargets]), so a Keep can be held to a read after. */
    val reads: List<String> = emptyList(),
    /**
     * An operate call's reach ([OperatorLock.reachOf], its word), stamped by code from its tool and arguments: `because` is
     * written only on one that acts (the second review, L10). Empty on a read, and on every line written before.
     */
    val reach: String = "",
)

object OperatorLog {
    const val FOLDER = "operator"
    const val FILE = "log.jsonl"
    /** Past this, the log is rolled to `log.1.jsonl`. */
    const val LIMIT = 2L * 1024 * 1024
    private const val INPUT = 200

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false; explicitNulls = false }

    fun line(call: OperatorCall): String = json.encodeToString(OperatorCall.serializer(), call)

    fun read(text: String): List<OperatorCall> = text.lineSequence()
        .filter { it.isNotBlank() }
        .mapNotNull { runCatching { json.decodeFromString(OperatorCall.serializer(), it) }.getOrNull() }
        .toList()

    /** A tool's input, short: each value cut, a long text counted ("content: 1,204 characters"), never kept whole. */
    fun short(input: JsonObject): String = input.entries.joinToString(", ") { (k, v) ->
        val text = (v as? JsonPrimitive)?.content ?: v.toString()
        if (text.length > 80) "$k: ${text.length} characters" else "$k: $text"
    }.take(INPUT)

    /**
     * What the log keeps of [tool]'s input: a note whole (it is Claude's advice to kai, `K.md` §3), the action, tool and
     * settings an operate call named, else [short]. A key's value never: the operator's results are scrubbed, and its inputs
     * name what to do, never a secret.
     */
    fun inputFor(tool: String, input: JsonObject): String = when (tool) {
        OperatorTools.NOTE -> "text: " + ((input["text"] as? JsonPrimitive)?.content.orEmpty()).take(NOTE)
        // What Claude said to Ai (S6): kept as a note is, so kai reads the turns between them.
        OperatorTools.AI_SAY -> "words: " + ((input["words"] as? JsonPrimitive)?.content.orEmpty()).take(NOTE)
        OperatorTools.SET_PREFS -> "patch: " + input["patch"].toString().take(NOTE)
        OperatorTools.AI_TOOL -> "tool: " + ((input["tool"] as? JsonPrimitive)?.content.orEmpty()) + ", input: " + input["input"].toString().take(INPUT)
        else -> short(input)
    }

    private const val NOTE = 600

    /** The newest [n] calls, newest first. */
    fun newest(text: String, n: Int): List<OperatorCall> = read(text).takeLast(n).reversed()
}

/**
 * `<data>/operator/alive.json`, written each time the operator's server starts: which version started it and when. K.2's
 * updater reads it after an install as the health check — a version that never writes it is rolled back.
 */
@Serializable
data class OperatorAlive(
    val version: String,
    /** When this launch began, written before anything else can fail (REDTEAM R10): what the updater's check reads. */
    val at: Long,
    val port: Int = 0,
    /** When the operator's server opened at this launch, 0 until it has (REDTEAM R10): desk_status says both. */
    val serverAt: Long = 0,
) {
    companion object {
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

        fun encode(a: OperatorAlive): String = json.encodeToString(serializer(), a)

        fun decode(text: String): OperatorAlive? = runCatching { json.decodeFromString(serializer(), text) }.getOrNull()
    }
}

/**
 * Knocks refused at the operator's door, counted (the review): one line an address a minute in `operator/refused.jsonl`,
 * apart from the calls' log, so a stranger's knocking never rolls what Claude did out of it or floods Settings.
 */
@Serializable
data class OperatorRefusal(
    /** The minute, in milliseconds at its start. */
    val minute: Long,
    val door: String,
    val address: String,
    val count: Int,
    /** The last reason given that minute. */
    val why: String = "",
)

/** Refusals gathered a minute at a time. Pure, not thread-safe: its caller holds a lock. Bounded at [MAX] rows a minute. */
class RefusalTally {
    private val rows = LinkedHashMap<String, OperatorRefusal>()

    /** One refusal at [now]; the rows of minutes before it, to be written. */
    fun add(now: Long, door: String, address: String, why: String): List<OperatorRefusal> {
        val done = due(now)
        val minute = now - now % 60_000
        val key = "$minute $door $address"
        val old = rows[key]
        if (old != null) rows[key] = old.copy(count = old.count + 1, why = why)
        else if (rows.size < MAX) rows[key] = OperatorRefusal(minute, door, address, 1, why)
        return done
    }

    /** The rows of minutes before [now]'s, taken out. */
    fun due(now: Long): List<OperatorRefusal> {
        val minute = now - now % 60_000
        val out = rows.values.filter { it.minute < minute }
        out.forEach { rows.remove("${it.minute} ${it.door} ${it.address}") }
        return out
    }

    /** Every row, taken out (the server stopping). */
    fun all(): List<OperatorRefusal> = rows.values.toList().also { rows.clear() }

    companion object {
        const val MAX = 4096
        private val json = Json { ignoreUnknownKeys = true }
        fun line(r: OperatorRefusal): String = json.encodeToString(OperatorRefusal.serializer(), r)
        fun read(text: String): List<OperatorRefusal> = text.lineSequence().filter { it.isNotBlank() }
            .mapNotNull { runCatching { json.decodeFromString(OperatorRefusal.serializer(), it) }.getOrNull() }.toList()
    }
}
