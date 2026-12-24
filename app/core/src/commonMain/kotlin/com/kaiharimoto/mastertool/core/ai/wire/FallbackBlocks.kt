package com.kaiharimoto.mastertool.core.ai.wire

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/**
 * An answer another of Anthropic's models took over (`fallbacks`), which its safety check stopped part-way: a `fallback`
 * block stands where the first model ended and the other began. What the first one left unfinished is neither run nor sent
 * back, and the block keeps its place. The rules are Anthropic's
 * (platform.claude.com/docs/en/build-with-claude/refusals-and-fallback/server-side-fallback/responses, "Send the turn back").
 */
object FallbackBlocks {
    const val TYPE = "fallback"

    private const val CALL = "server_tool_use"
    private const val RESULT = "_tool_result"

    /** Where the last model took over; -1 in an answer of one model's own. */
    fun last(content: List<JsonObject>): Int = content.indexOfLast { word(it, "type") == TYPE }

    /** [content], a whole answer's blocks, as the next request sends them back. */
    fun sentBack(content: List<JsonObject>): List<JsonObject> {
        val last = last(content)
        val calls = content.filter { word(it, "type") == CALL }.mapNotNull { word(it, "id") }.toSet()
        val answered = content.filter { result(it) }.mapNotNull { word(it, "tool_use_id") }.toSet()
        return content.filterIndexed { i, block ->
            i > last || when (word(block, "type")) {
                "text", TYPE -> true
                CALL -> word(block, "id") in answered
                else -> result(block) && word(block, "tool_use_id") in calls
            }
        }
    }

    /** The model that ended the answer, when another took over from the one asked. */
    fun servedBy(content: List<JsonObject>): String? =
        content.getOrNull(last(content))?.let { it["to"] as? JsonObject }?.let { word(it, "model") }?.takeIf { it.isNotBlank() }

    /** A `fallback` block as it is sent back: whose words end and whose begin there, and no more. */
    fun plain(block: JsonObject): JsonObject = JsonObject(
        mapOf("type" to JsonPrimitive(TYPE)) + listOf("from", "to").mapNotNull { key ->
            (block[key] as? JsonObject)?.get("model")?.let { key to JsonObject(mapOf("model" to it)) }
        },
    )

    /** Whether [json], a turn's kept blocks, holds one: Anthropic takes it back only under [AnthropicModels.FALLBACK_BETA]. */
    fun holds(json: String): Boolean = "\"$TYPE\"" in json &&
        runCatching { Json.parseToJsonElement(json) as? JsonArray }.getOrNull().orEmpty().filterIsInstance<JsonObject>().any { word(it, "type") == TYPE }

    private fun result(block: JsonObject): Boolean = word(block, "type")?.endsWith(RESULT) == true

    private fun word(o: JsonObject, key: String): String? = (o[key] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull
}
