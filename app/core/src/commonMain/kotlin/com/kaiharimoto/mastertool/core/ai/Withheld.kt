package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What is taken out of a failure's words before they are kept or shown: every key the app holds, and all of a web address
 * but its host. A provider may repeat the key it was sent, and a failed request names its address, which may hold one.
 *
 * The rule, the same in both apps: every key the store holds is looked for, not only the one of this request, and the tokens
 * inside one stored as JSON; in the text as it stands and as it reads once its escapes are undone (`\u0041`, `\/`, `%2F`, one
 * inside another too); and of a long key every piece of [PIECE] characters, so one cut short by a limit is hidden as well.
 */
object Withheld {
    const val KEY = "[a key, withheld]"

    /** A value shorter than this is a word more often than a key, and is left. */
    const val SHORTEST = 8

    /** Of a key of [LONG] characters or more, any piece this long is hidden; a shorter one only whole. */
    const val PIECE = 8
    const val LONG = 20

    /** How many times over a text's escapes are undone. */
    private const val DEEPEST = 4

    private val ADDRESS = Regex("""https?:(?:\\?/){2}[^\s"'<>)\]]+""", RegexOption.IGNORE_CASE)

    /** [text] less each of [secrets], and with each web address its host alone. */
    fun from(text: String, secrets: Collection<String>): String =
        ADDRESS.replace(keys(text, secrets)) { host(it.value.replace("\\/", "/")).ifBlank { "an address" } }

    /** [text] less each of [secrets], however it is written there. */
    fun keys(text: String, secrets: Collection<String>): String {
        val (long, short) = held(secrets).partition { it.length >= LONG && !it.startsWith("{") }
        if (long.isEmpty() && short.isEmpty()) return text
        val pieces = long.flatMapTo(HashSet()) { it.windowed(PIECE) }
        val hide = BooleanArray(text.length)
        var read: Read? = Read(text, IntArray(text.length) { it }, IntArray(text.length) { it + 1 })
        repeat(DEEPEST) {
            val r = read ?: return@repeat
            fun mark(at: Int, length: Int) = hide.fill(true, r.from[at], r.till[at + length - 1])
            if (pieces.isNotEmpty()) for (at in 0..r.text.length - PIECE) if (r.text.substring(at, at + PIECE) in pieces) mark(at, PIECE)
            for (key in short) {
                var at = r.text.indexOf(key)
                while (at >= 0) {
                    mark(at, key.length)
                    at = r.text.indexOf(key, at + 1)
                }
            }
            read = undone(r)
        }
        return buildString {
            for (i in text.indices) if (!hide[i]) append(text[i]) else if (i == 0 || !hide[i - 1]) append(KEY)
        }
    }

    /** Every value to look for, a document only whole: each as it is, and of one that is JSON the texts in it that are long and of one word, but an address of mail. */
    private fun held(secrets: Collection<String>): List<String> = secrets.map { it.trim() }.flatMap { s ->
        val inside = if (s.startsWith("{")) runCatching { texts(Json.parseToJsonElement(s)) }.getOrDefault(emptyList()) else emptyList()
        listOf(s) + inside.filter { t -> t.length >= LONG && '@' !in t && t.none { it.isWhitespace() } }
    }.filter { it.length >= SHORTEST }.distinct()

    private fun texts(e: JsonElement): List<String> = when (e) {
        is JsonObject -> e.values.flatMap(::texts)
        is JsonArray -> e.flatMap(::texts)
        is JsonPrimitive -> if (e.isString) listOf(e.content) else emptyList()
    }

    /** A text as it reads, and where each of its characters stands in the one it was read from. */
    private class Read(val text: String, val from: IntArray, val till: IntArray)

    /** [r] with one layer of escapes undone, or null where there is none. */
    private fun undone(r: Read): Read? {
        val t = r.text
        if ('\\' !in t && '%' !in t) return null
        val out = StringBuilder(t.length)
        val from = IntArray(t.length)
        val till = IntArray(t.length)
        fun hex(at: Int, digits: Int): Int? = t.takeIf { at + digits <= it.length }?.substring(at, at + digits)
            ?.takeIf { d -> d.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' } }?.toInt(16)
        var i = 0
        while (i < t.length) {
            val next = t.getOrNull(i + 1)
            val (c, length) = when {
                t[i] == '\\' && next == 'u' -> hex(i + 2, 4)?.let { it.toChar() to 6 }
                t[i] == '\\' && (next == '/' || next == '\\' || next == '"') -> next to 2
                t[i] == '%' -> hex(i + 1, 2)?.takeIf { it < 0x80 }?.let { it.toChar() to 3 }
                else -> null
            } ?: (t[i] to 1)
            from[out.length] = r.from[i]
            till[out.length] = r.till[i + length - 1]
            out.append(c)
            i += length
        }
        return if (out.length == t.length) null else Read(out.toString(), from, till)
    }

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
