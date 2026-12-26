package com.kaiharimoto.mastertool.core.ai.wire

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlin.math.ceil

/** A provider's bad moment, in words a person can act on, whichever wire it came over (B1171 to B1175). */
object ProviderTrouble {
    /** The line closed, or its answer ended, with no word of it said: asked again, nothing is said twice. */
    const val BROKE_BEFORE = "The connection broke off before the answer began. Try again in a moment."

    /** The same with some of it said, which is kept. */
    const val BROKE_AFTER = "The connection broke off before the answer was whole. Say “go on” for the rest."

    /** An answer that is whole and holds nothing at all. */
    const val NOTHING = "The model answered with nothing. Ask again, or say it another way."

    /** What a refusal with no words of its own says. */
    const val REFUSED = "I can't help with that one."

    /** What stands after a provider's own words for a conversation it cannot read whole. */
    const val TOO_LONG = "This conversation is longer than the model can read. Open Context and press “Start fresh with a summary” to go on with a short version of it."

    /** The longest wait a provider may ask for, in seconds, that is waited rather than said. */
    const val PATIENCE = 60L

    /** What an error's [body] says: its message where it is JSON, a page's title where it is a page of the web, else its beginning. */
    fun said(body: String): String? {
        val json = runCatching { OpenAiWire.json.parseToJsonElement(body) }.getOrNull()
        val top = ((json as? JsonArray)?.firstOrNull() ?: json) as? JsonObject
        val told = when (val e = top?.get("error")) {
            is JsonObject -> e["message"].word()
            is JsonPrimitive -> e.contentOrNull
            else -> top?.get("message").word()
        }
        if (told != null) return told
        if (body.trimStart().startsWith("<")) {
            val title = body.substringAfter("<title>", "").substringBefore("</title>", "").trim()
            return title.take(WORDS).ifEmpty { null }
        }
        return body.take(WORDS).takeIf { it.isNotBlank() }
    }

    /** [before], which names the status, the provider's words [said], and what to do about it. */
    fun worded(before: String, status: Int, said: String?): String {
        val advice = when {
            status == 429 -> "The provider is busy, or this key has reached its limit: wait a little and try again, or look at its plan with the provider."
            status >= 500 -> "The provider cannot answer just now: try again in a few minutes."
            else -> null
        }
        val all = before + said?.let { ": $it" }.orEmpty()
        return if (advice == null) all else all.trimEnd('.', ' ') + ". " + advice
    }

    /** Whether a failure is the key's: 401 and 403, and the 400 Google answers a key it does not know. */
    fun ofTheKey(status: Int, said: String?): Boolean =
        status == 401 || status == 403 || status == 400 && said != null && "api key not valid" in said.lowercase()

    /**
     * The status an [error] told in the middle of a stream would have had at the start, where it is one that passes: a busy or
     * broken moment, by its code or its kind. Null for every other.
     */
    fun passing(error: JsonElement): Int? {
        val e = error as? JsonObject ?: return null
        val code = e["code"].word().orEmpty()
        code.toIntOrNull()?.let { return it.takeIf { it == 429 || it >= 500 } }
        val kind = (code + " " + e["type"].word().orEmpty()).lowercase()
        return when {
            "rate_limit" in kind -> 429
            "overloaded" in kind || "server_error" in kind || "unavailable" in kind -> 503
            else -> null
        }
    }

    /** `Retry-After` in whole seconds, or null for none, for a date and for anything else. */
    fun after(header: String?): Long? =
        header?.trim()?.takeIf { h -> h.isNotEmpty() && h.length < 10 && h.all { it.isDigit() || it == '.' } }?.toDoubleOrNull()?.let { ceil(it).toLong() }

    /** What a wait longer than [PATIENCE] adds to the failure. */
    fun asks(seconds: Long): String = "It asks to wait " + when {
        seconds < 120 -> "$seconds seconds."
        seconds < 7_200 -> "about ${(seconds + 30) / 60} minutes."
        else -> "about ${(seconds + 1_800) / 3_600} hours."
    }

    /**
     * What a plan's command-line app says when its provider failed it, in words, and whether that passes (B1177): Claude Code's
     * "API Error: 529 {…}", Codex's "unexpected status 503 …" and "last status: 429 …".
     */
    fun ofAProgram(message: String): Pair<String, Boolean> {
        val found = STATUS.find(message) ?: return message to ("stream disconnected" in message.lowercase())
        val status = found.groupValues[1].toInt()
        val upTo = message.substring(0, found.range.last + 1)
        val after = message.substring(found.range.last + 1).trimStart(':', ' ', ')')
        val words = if (after.startsWith("{") && '}' in after) said(after.substringBeforeLast('}') + "}")?.let { "$upTo: $it" } ?: upTo else message
        return worded(words, status, null) to (status == 429 || status >= 500)
    }

    private val STATUS = Regex("(?i)\\b(?:API Error|status)[: (]{1,3}([45][0-9]{2})\\b")

    private fun JsonElement?.word(): String? = (this as? JsonPrimitive)?.contentOrNull

    private const val WORDS = 200
}
