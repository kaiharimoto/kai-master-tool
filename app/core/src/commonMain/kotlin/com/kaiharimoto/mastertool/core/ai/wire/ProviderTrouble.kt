package com.kaiharimoto.mastertool.core.ai.wire

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.web.OneLine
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

    /** The same with none of it said, though it had thought or begun a call. */
    const val BROKE_WITHIN = "The connection broke off in the middle of the answer, and none of it could be kept. Send it again if you still want it."

    /** What stands after a lost answer's failure where the provider told nothing of its cost, or only what was counted so far. */
    const val UNCOUNTED = "What it cost is not known."
    const val COUNTED_IN_PART = "Only part of what it cost is known."

    /** An answer that is whole and holds nothing at all. */
    const val NOTHING = "The model answered with nothing. Ask again, or say it another way."

    /** What a refusal with no words of its own says. */
    const val REFUSED = "I can't help with that one."

    /** What stands after a provider's own words for a conversation it cannot read whole. */
    const val TOO_LONG = "This conversation is longer than the model can read. Open Context and press “Start fresh with a summary” to go on with a short version of it."

    /** The longest wait a provider may ask for, in seconds, that is waited rather than said. */
    const val PATIENCE = 60L

    /** A provider's own [words] as they are shown: one line, and never pages of them. */
    fun flat(words: String): String = OneLine.flat(words, MOST)

    private fun top(body: String): JsonObject? {
        val json = runCatching { OpenAiWire.json.parseToJsonElement(body) }.getOrNull()
        return ((json as? JsonArray)?.firstOrNull() ?: json) as? JsonObject
    }

    /** What an error's [body] says: its message where it is JSON, a page's title where it is a page of the web, else its beginning. */
    fun said(body: String): String? = words(body)?.let(::flat)?.ifEmpty { null }

    private fun words(body: String): String? {
        val top = top(body)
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

    /** Whether nothing is left to pay with: 402, or a code that says so at whatever status, for some say it with "too many requests". */
    fun noCredit(status: Int, error: JsonElement?): Boolean = status == 402 ||
        (error as? JsonObject)?.let { it["code"].word() == NO_CREDIT || it["type"].word() == NO_CREDIT } == true

    /** The same of a refusal's whole [body]. */
    fun noCreditIn(status: Int, body: String): Boolean = noCredit(status, top(body)?.get("error"))

    /** Whether asking again a little later may go well. */
    fun passes(status: Int): Boolean = status == 429 || status in 500..599

    /** [before], which names the status, the provider's words [said], and what to do about it; [noCredit] as the function of that name. */
    fun worded(before: String, status: Int, said: String?, noCredit: Boolean = status == 402): String {
        val advice = when {
            noCredit -> "There is no credit left with the provider: add some there, or choose another model."
            status == 429 -> "The provider is busy, or this key has reached its limit: wait a little and try again, or look at its plan with the provider."
            status in 500..599 -> "The provider cannot answer just now: try again in a few minutes."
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
        // Some number their own faults past every status: 1113, an account in arrears.
        code.toIntOrNull()?.let { return it.takeIf(::passes) }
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
        return worded(words, status, null) to passes(status)
    }

    private val STATUS = Regex("(?i)\\b(?:API Error|status)[: (]{1,3}([45][0-9]{2})\\b")

    private fun JsonElement?.word(): String? = (this as? JsonPrimitive)?.contentOrNull

    private const val WORDS = 200
    private const val MOST = 600
    private const val NO_CREDIT = "insufficient_quota"
}

/** How far an answer has come while it streams, for the moment it ends before its end. */
class AnswerSoFar {
    /** Words of it were shown. */
    var said = false

    /** It was begun on, if only its thinking or a call. */
    var begun = false

    /** What the provider told of its cost, and whether that is the whole of it. */
    var usage: Usage? = null
    var whole = false

    /** What goes before the failure: what it cost, and, once [begun], that it is not to be asked again by itself. */
    fun lost(): BackendEvent? = if (begun || said) BackendEvent.Lost(usage, usage != null && whole) else usage?.let(BackendEvent::Spent)

    /** The failure of a connection that ended here (B1173). */
    fun brokeOff() = BackendEvent.Failed(
        when {
            said -> ProviderTrouble.BROKE_AFTER
            begun -> ProviderTrouble.BROKE_WITHIN
            else -> ProviderTrouble.BROKE_BEFORE
        },
        retryable = true,
    )
}
