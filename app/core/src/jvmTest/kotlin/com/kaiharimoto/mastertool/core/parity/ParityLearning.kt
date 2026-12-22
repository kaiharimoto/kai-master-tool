package com.kaiharimoto.mastertool.core.parity

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * R6.4a, what Ai learns of a deck: the lanes' shared way of asking. Each lane's cases are an operation, its inputs and
 * Kotlin's answer; a value is written once, by [said], so a lane says only what it asks. Every card, deck, name and word
 * in these lanes is made up, but the texts Kotlin ships, which are held by their digest.
 */

/** Forty or more of one character on end, written as the character and how many, so a text at a cap is a short line. */
internal fun folded(text: String): String = buildString {
    var i = 0
    while (i < text.length) {
        var j = i
        while (j < text.length && text[j] == text[i]) j++
        if (j - i >= 40) append("\u27e6${text[i]}*${j - i}\u27e7") else append(text, i, j)
        i = j
    }
}

/**
 * A value as the fixtures write it: a text folded ([folded]), a double as its bits, a map in its order, a pair as a list
 * of two.
 */
internal fun said(value: Any?): JsonElement = when (value) {
    null -> JsonNull
    is JsonNull -> value
    is JsonPrimitive -> if (value.isString) JsonPrimitive(folded(value.content)) else value
    is JsonArray -> JsonArray(value.map(::said))
    is JsonObject -> JsonObject(value.mapValues { (_, v) -> said(v) })
    is String -> JsonPrimitive(folded(value))
    is Boolean -> JsonPrimitive(value)
    is Double -> ParityJson.double(value)
    is Near -> JsonObject(mapOf("near" to JsonPrimitive(java.lang.Long.toHexString(value.value.toBits()).padStart(16, '0'))))
    is Number -> JsonPrimitive(value)
    is Enum<*> -> JsonPrimitive(value.name)
    is Pair<*, *> -> JsonArray(listOf(said(value.first), said(value.second)))
    is Map<*, *> -> JsonObject(LinkedHashMap<String, JsonElement>().also { out -> value.forEach { (k, v) -> out[k.toString()] = said(v) } })
    is Iterable<*> -> JsonArray(value.map(::said))
    else -> error("no shape for ${value::class.simpleName}")
}

/** A double that `exp`, `ln` or a power had a part in: held within the runner's tolerance, not to its last bit. */
internal class Near(val value: Double)

/** A text Kotlin ships, held by its digest: its SHA-256 as UTF-8 and its length in UTF-16 units. */
internal fun digested(text: String): JsonElement =
    said(mapOf("sha256" to ParityJson.sha256(text.encodeToByteArray()), "units" to text.length))

/** A lane's cases as they are asked, numbered in their order so no two share a name. */
internal class Asking {
    val cases = ArrayList<ParityCase>()

    /** Asks [op] of [input], and keeps Kotlin's [answer]. */
    fun ask(name: String, op: String, vararg input: Pair<String, Any?>, answer: () -> Any?) {
        val asked = LinkedHashMap<String, Any?>()
        asked["op"] = op
        input.forEach { (k, v) -> asked[k] = v }
        cases += ParityCase("${cases.size + 1} $name", said(asked), said(answer()))
    }
}

internal object ParityLearning {
    fun lanes(): List<ParityLane> = listOf(ParityAiPlaybook.lane(), ParityAiProposals.lane(), ParityAiBrain.lane(), ParityAiLineRead.lane(), ParityAiLineCheck.lane(), ParityAiSleep.lane(), ParityAiInsight.lane(), ParityAiCode.lane(), ParityAiPredict.lane(), ParitySyncMerges.lane(), ParityAiSkills.lane(), ParityAiRules.lane())
}
