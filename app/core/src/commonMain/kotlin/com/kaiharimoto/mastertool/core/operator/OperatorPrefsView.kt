package com.kaiharimoto.mastertool.core.operator

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * The settings as desk_prefs shows them (Phase K's review): a connection's address (`baseUrl`) left out, as desk_status
 * leaves it out — a person may write one with a password in it — and any value anywhere that is an address carrying a login
 * (`scheme://user:pass@host`, `scheme://user@host`) withheld. Pure.
 */
object OperatorPrefsView {
    const val WITHHELD = "[an address with a login, withheld]"
    private val pretty = Json { prettyPrint = true }
    private val login = Regex("^[A-Za-z][A-Za-z0-9+.-]*://[^/?#\\s]*@")
    private val dropped = setOf("baseUrl")

    fun redact(json: String): String = runCatching { pretty.encodeToString(JsonElement.serializer(), redact(Json.parseToJsonElement(json))) }
        .getOrDefault("{}")

    fun redact(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.filterKeys { it !in dropped }.mapValues { (_, v) -> redact(v) })
        is JsonArray -> JsonArray(e.map(::redact))
        is JsonPrimitive -> if (e.isString && login.containsMatchIn(e.content.trim())) JsonPrimitive(WITHHELD) else e
        else -> e
    }
}
