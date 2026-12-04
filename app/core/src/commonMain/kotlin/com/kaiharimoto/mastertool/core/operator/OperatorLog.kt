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

    /** The newest [n] calls, newest first. */
    fun newest(text: String, n: Int): List<OperatorCall> = read(text).takeLast(n).reversed()
}

/**
 * `<data>/operator/alive.json`, written each time the operator's server starts: which version started it and when. K.2's
 * updater reads it after an install as the health check — a version that never writes it is rolled back.
 */
@Serializable
data class OperatorAlive(val version: String, val at: Long, val port: Int = 0) {
    companion object {
        private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

        fun encode(a: OperatorAlive): String = json.encodeToString(serializer(), a)

        fun decode(text: String): OperatorAlive? = runCatching { json.decodeFromString(serializer(), text) }.getOrNull()
    }
}
