package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * A classifier package's answer kept as **a reading of its own** (W.4e, `W.md` §12.10): hands to class names, labelled Ai's
 * code wherever it shows — on Prep beside the event's odds, never folded into `EventOdds` or `TestStats`, which never read
 * it. `<data>/ai/code/<deck>/readings/<name>.json`, synced with the library; a new run replaces it.
 */
@Serializable
data class CodeReading(
    val name: String,
    val version: Int,
    /** "name@v#hash": the package and file that computed it, as proofs name them. */
    val code: String,
    val summary: String = "",
    val at: Long = 0,
    /** Each hand (as the package wrote it) to its class. */
    val classes: Map<String, String> = emptyMap(),
) {
    /** How many hands in each class, the largest first. */
    val counts: List<Pair<String, Int>> get() = classes.values.groupingBy { it }.eachCount().entries.sortedByDescending { it.value }.map { it.key to it.value }

    /** In words, labelled: "Ai's code (opener@2): 41 hands — 22 engine, 12 brick, 7 hand trap." */
    fun words(): String = "Ai's code (${code.substringBefore('#')}): ${classes.size} hands — " + counts.take(6).joinToString { (k, n) -> "$n $k" } + "."

    companion object {
        private val json = Json { ignoreUnknownKeys = true; prettyPrint = true }

        fun dir(deck: String) = "${CodePaths.dir(deck)}/readings"
        fun path(deck: String, name: String) = "${dir(deck)}/$name.json"

        fun read(text: String?): CodeReading? = text?.let { runCatching { json.decodeFromString(serializer(), it) }.getOrNull() }
        fun write(r: CodeReading): String = json.encodeToString(serializer(), r)

        /** A classifier's answer as a reading, or null when it is not hands to class names. */
        fun of(p: CodePackage, code: String, answer: JsonObject, at: Long): CodeReading? {
            val classes = answer.mapValues { (_, v) -> (v as? JsonPrimitive)?.takeIf { it.isString }?.content ?: return null }
            return CodeReading(p.name, p.version, code, p.summary, at, classes)
        }
    }
}
