package com.kaiharimoto.mastertool.core.ai

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * What a model writes as a number and no document can hold (B1097). JSON's rules let it say `1e400`, which is read and cannot be
 * written again, so a conversation that kept it as it came could not be saved any more. Such a call is refused in words
 * ([refusal]), and the conversation keeps the number as the text it was written as ([asText]).
 */
object KeptNumbers {
    /** How much of such a number is said back. */
    private const val SAID = 40

    private fun unwritable(p: JsonPrimitive): Boolean =
        !p.isString && p !is JsonNull && p.content.toLongOrNull() == null && p.content.toULongOrNull() == null &&
            p.content.toDoubleOrNull()?.let { it.isNaN() || it.isInfinite() } == true

    private fun first(e: JsonElement): String? = when (e) {
        is JsonPrimitive -> e.content.takeIf { unwritable(e) }
        is JsonArray -> e.firstNotNullOfOrNull(::first)
        is JsonObject -> e.values.firstNotNullOfOrNull(::first)
    }

    /** What the model is told of a call that holds such a number; null for any other. */
    fun refusal(input: JsonObject): String? = first(input)?.let {
        "Not run: ${it.take(SAID)} is past the largest number there is, or no number at all. Call it again with one this app can keep."
    }

    private fun worded(e: JsonElement): JsonElement = when (e) {
        is JsonPrimitive -> if (unwritable(e)) JsonPrimitive(e.content) else e
        is JsonArray -> JsonArray(e.map(::worded))
        is JsonObject -> asText(e)
    }

    /** [input] with each such number as the text it was written as. */
    fun asText(input: JsonObject): JsonObject = JsonObject(input.mapValues { worded(it.value) })

    /** [turn] so that it can always be saved, and what each call of it that is refused is told, by the call's id. */
    fun kept(turn: ChatTurn): Pair<ChatTurn, Map<String, String>> {
        val refused = turn.toolUses.mapNotNull { call -> refusal(call.input)?.let { call.id to it } }.toMap()
        val parts = turn.parts.map { p -> if (p is Part.ToolUse) p.copy(input = asText(p.input), extra = p.extra?.let(::asText)) else p }
        return turn.copy(parts = parts, extra = turn.extra?.let(::asText)) to refused
    }
}
