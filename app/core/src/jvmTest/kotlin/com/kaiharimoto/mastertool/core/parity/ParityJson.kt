package com.kaiharimoto.mastertool.core.parity

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.security.MessageDigest

/**
 * One question and what Kotlin answered. [note] is for the person reading the file (a double as a decimal beside its
 * bits, say): no comparison reads it.
 */
class ParityCase(val name: String, val input: JsonElement, val expect: JsonElement, val note: String? = null)

/** A lane: one Kotlin declaration's answers on synthetic inputs, in the order they are written. */
class ParityLane(val name: String, val kotlin: String, val cases: List<ParityCase>)

/**
 * The fixtures' own writer, so a file's bytes depend on nothing but this class: no library's pretty-printer, no
 * platform's line ending, no editor's idea of an encoding.
 *
 * - Plain ASCII. Every other character is a `\uXXXX` escape of its UTF-16 unit, so a no-break space or half of an
 *   emoji is visible in a diff and survives any checkout.
 * - A case a line, so a changed answer is one changed line in review.
 * - `\n` line ends, written as bytes.
 */
internal object ParityJson {
    private const val HEX = "0123456789abcdef"

    fun hex(bytes: ByteArray): String = buildString(bytes.size * 2) {
        for (b in bytes) { append(HEX[(b.toInt() shr 4) and 0xf]); append(HEX[b.toInt() and 0xf]) }
    }

    fun unhex(text: String): ByteArray {
        require(text.length % 2 == 0) { "an odd number of hex digits" }
        return ByteArray(text.length / 2) { ((HEX.indexOf(text[it * 2]) shl 4) or HEX.indexOf(text[it * 2 + 1])).toByte() }
    }

    /** SHA-256 by the JDK, not by the app's own `Sha256`: the manifest must not lean on code a lane records. */
    fun sha256(bytes: ByteArray): String = hex(MessageDigest.getInstance("SHA-256").digest(bytes))

    /**
     * A double as its bits. The bits are what a port is held to: a decimal would have to be printed by one language
     * and parsed by the other, and the comparison would then be of two libraries. Its decimal goes in the case's note.
     *
     * `toBits`, not `toRawBits`: every NaN is written as the one canonical NaN. Which NaN an operation makes (its sign
     * and payload) is the processor's choice, not the code's, and differs between x86 and ARM.
     */
    fun double(value: Double): JsonObject = buildJsonObject {
        put("bits", java.lang.Long.toHexString(value.toBits()).padStart(16, '0'))
    }

    /** What [block] answered, or the exception it threw, by its simple name. An `Error` is never recorded. */
    inline fun outcome(block: () -> JsonElement): JsonObject = try {
        val value = block()
        buildJsonObject { put("ok", value) }
    } catch (e: Exception) {
        buildJsonObject { put("throws", e::class.simpleName ?: "Exception") }
    }

    fun lane(lane: ParityLane): ByteArray = buildString {
        append("{\"lane\":"); quote(lane.name)
        append(",\"kotlin\":"); quote(lane.kotlin)
        append(",\"cases\":[\n")
        lane.cases.forEachIndexed { i, case ->
            append("{\"name\":"); quote(case.name)
            append(",\"input\":"); element(case.input)
            append(",\"expect\":"); element(case.expect)
            case.note?.let { append(",\"note\":"); quote(it) }
            append(if (i == lane.cases.lastIndex) "}\n" else "},\n")
        }
        append("]}\n")
    }.encodeToByteArray()

    /**
     * The manifest: every lane with its file, its count and its hash, lanes in name order. [commit] is the commit the
     * tree stood at when an answer last moved, for people reading the folder's history; no check reads it.
     */
    fun manifest(generator: String, commit: String, lanes: List<ParityLane>, files: Map<String, ByteArray>): ByteArray =
        manifest(generator, commit, lanes.map { listed(it, files.getValue(file(it))) })

    /** A lane as the manifest names it. */
    class Listed(val name: String, val file: String, val kotlin: String, val cases: Int, val sha256: String)

    fun listed(lane: ParityLane, bytes: ByteArray) = Listed(lane.name, file(lane), lane.kotlin, lane.cases.size, sha256(bytes))

    fun manifest(generator: String, commit: String, lanes: List<Listed>): ByteArray = buildString {
        append("{\"format\":").append(FORMAT)
        append(",\"generator\":"); quote(generator)
        append(",\"commit\":"); quote(commit)
        append(",\"lanes\":{\n")
        val sorted = lanes.sortedBy { it.name }
        sorted.forEachIndexed { i, lane ->
            quote(lane.name)
            append(":{\"file\":"); quote(lane.file)
            append(",\"kotlin\":"); quote(lane.kotlin)
            append(",\"cases\":").append(lane.cases)
            append(",\"sha256\":"); quote(lane.sha256)
            append(if (i == sorted.lastIndex) "}\n" else "},\n")
        }
        append("}}\n")
    }.encodeToByteArray()

    fun file(lane: ParityLane): String = "${lane.name}.json"

    /** The fixture format. `neue-parity` in the Rust workspace reads this number and no other. */
    const val FORMAT = 1

    private fun StringBuilder.element(e: JsonElement) {
        when (e) {
            is JsonNull -> append("null")
            is JsonPrimitive -> if (e.isString) quote(e.content) else {
                // A number with a point or an exponent would be printed here and parsed there, and the comparison would
                // be of two libraries: a double goes in as its bits (see `double`).
                require(e.content == "true" || e.content == "false" || whole(e.content)) { "${e.content} is not a whole number, true or false" }
                append(e.content)
            }
            is JsonArray -> {
                append('[')
                e.forEachIndexed { i, item -> if (i > 0) append(','); element(item) }
                append(']')
            }
            is JsonObject -> {
                append('{')
                var first = true
                for ((key, value) in e) {
                    if (!first) append(',')
                    first = false
                    quote(key); append(':'); element(value)
                }
                append('}')
            }
        }
    }

    private fun whole(text: String): Boolean {
        val digits = text.removePrefix("-")
        return digits.isNotEmpty() && digits.all { it in '0'..'9' } && (digits == "0" || digits[0] != '0') && text != "-0"
    }

    private fun StringBuilder.quote(text: String) {
        append('"')
        var i = 0
        while (i < text.length) {
            val c = text[i]
            when {
                // Half of a pair with no other half is not text any JSON reader must accept: a lane that needs one
                // records UTF-16 units as numbers instead.
                c.isHighSurrogate() -> {
                    require(i + 1 < text.length && text[i + 1].isLowSurrogate()) { "an unpaired surrogate cannot be a fixture string" }
                    escape(c); escape(text[i + 1]); i++
                }
                c.isLowSurrogate() -> error("an unpaired surrogate cannot be a fixture string")
                c == '"' -> append("\\\"")
                c == '\\' -> append("\\\\")
                c.code < 0x20 || c.code >= 0x7f -> escape(c)
                else -> append(c)
            }
            i++
        }
        append('"')
    }

    private fun StringBuilder.escape(c: Char) {
        append("\\u")
        append(HEX[(c.code shr 12) and 0xf]); append(HEX[(c.code shr 8) and 0xf])
        append(HEX[(c.code shr 4) and 0xf]); append(HEX[c.code and 0xf])
    }
}

/** A small, fixed generator for synthetic inputs: the lanes must not change when a library's `Random` does. */
internal class SplitMix(seed: Long) {
    private var x = seed

    fun next(): Long {
        x += -0x61c8864680b583ebL
        var z = x
        z = (z xor (z ushr 30)) * -0x40a7b892e31b1a47L
        z = (z xor (z ushr 27)) * -0x6b2fb644ecceee15L
        return z xor (z ushr 31)
    }

    /** A whole number from 0 up to, not including, [n]. */
    fun below(n: Int): Int = ((next() ushr 1) % n).toInt()

    /** A whole number from [low] to [high], both included. */
    fun between(low: Int, high: Int): Int = low + below(high - low + 1)

    fun bytes(n: Int): ByteArray = ByteArray(n) { next().toByte() }
}
