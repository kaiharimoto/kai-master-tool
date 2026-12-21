package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiSettings
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.1b, `ai-settings`: every setting as Ai reads and changes it (`AiSettings`): what each says, what is internal and
 * what guards Ai, the document flattened and described, and a setting set from every kind of value. What `AiToolsTest`
 * holds (every field described or internal) is a case of its own. Every connection is made up; the settings are the
 * app's defaults and values written here.
 *
 * A refusal in Kotlin's own words is held as those words; one that is kotlinx's (a value that does not decode) or
 * Kotlin's "That value does not fit" is held as `value`.
 */
internal object ParityAiSettings {
    fun lanes(): List<ParityLane> = listOf(settings())

    private val json = Json

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    /** A value as the fixtures hold it: a number with a fraction or an exponent as its text, `{"number": "1.25"}`. */
    private fun plain(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.mapValues { plain(it.value) })
        is JsonArray -> JsonArray(e.map { plain(it) })
        is kotlinx.serialization.json.JsonNull -> e
        is JsonPrimitive -> if (e.isString || e.content == "true" || e.content == "false" || e.content.matches(Regex("-?[0-9]+"))) e
            else buildJsonObject { put("number", e.content) }
    }

    private fun flat(p: NeuePreferences): JsonArray = buildJsonArray {
        AiSettings.flatten(p).forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(plain(v)) }) }
    }

    /** The keys whose value moved, each with its new value, in the flattened order; keys gone, with null. */
    private fun moved(before: NeuePreferences, after: NeuePreferences): JsonArray {
        val a = AiSettings.flatten(before)
        val b = AiSettings.flatten(after)
        return buildJsonArray {
            b.forEach { (k, v) -> if (a[k] != v) add(buildJsonArray { add(JsonPrimitive(k)); add(plain(v)) }) }
            a.keys.filter { it !in b }.forEach { add(buildJsonArray { add(JsonPrimitive(it)); add(kotlinx.serialization.json.JsonNull) }) }
        }
    }

    private fun said(message: String?, key: String): Boolean = message == "$key is not a setting Ai changes." ||
        message == "There is no setting $key. get_settings lists them." ||
        message == "$key is a safeguard on Ai itself: only the person changes it, in Settings."

    private fun outcome(base: NeuePreferences, key: String, value: JsonElement): JsonObject {
        val r = AiSettings.set(base, key, value)
        return r.fold(
            onSuccess = { buildJsonObject { put("moved", moved(base, it)) } },
            onFailure = { e -> buildJsonObject { if (said(e.message, key)) put("said", e.message!!) else put("refused", "value") } },
        )
    }

    private val made = NeuePreferences(
        scale = 1.25f, theme = NeueTheme.INK, phoneCardSize = "LARGE", poolColumns = 5, legalAsOf = "2020-01-02",
        ai = AiPrefs(
            name = "Helper", effort = "high",
            connections = listOf(
                AiConnection("c-one", "made-up", model = "model-a"),
                AiConnection("c-two", "other", model = "  "),
                AiConnection("c-three", "third", label = "Third"),
            ),
            active = "c-two",
        ),
    )

    private fun settings(): ParityLane {
        val cases = ArrayList<ParityCase>()
        cases += ParityCase("lists", buildJsonObject { put("op", "lists") }, buildJsonObject {
            put("described", buildJsonArray { AiSettings.described.forEach { (k, w) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(w)) }) } })
            put("internal", strs(AiSettings.INTERNAL))
            put("guards", strs(AiSettings.GUARDS))
            put("format", AiSettings.FORMAT)
            put("searchEffects", AiSettings.SEARCH_EFFECTS)
        })
        cases += ParityCase("flatten the defaults", buildJsonObject { put("op", "flatten"); put("prefs", "defaults") }, flat(NeuePreferences()))
        cases += ParityCase("flatten made-up settings", buildJsonObject { put("op", "flatten"); put("prefs", "made") }, flat(made))
        // AiToolsTest: every field described or deliberately internal.
        val keys = AiSettings.flatten(NeuePreferences()).keys
        cases += ParityCase("every setting described or internal", buildJsonObject { put("op", "loose") }, strs(keys.filter { it !in AiSettings.described && it !in AiSettings.INTERNAL }))
        for ((name, p) in listOf("defaults" to NeuePreferences(), "made" to made)) {
            for ((format, effects) in listOf("TCG" to true, "OCG" to false, "Genesys" to true)) {
                cases += ParityCase("describe $name $format $effects", buildJsonObject { put("op", "describe"); put("prefs", name); put("format", format); put("effects", effects) }, plain(AiSettings.describe(p, format, effects)))
            }
        }
        // Every described key, internal key and guard, and keys no build has, set from every kind of value.
        val values = listOf("true", "\"true\"", "\" false \"", "1.25", "\"1.25\"", "2", "\"7\"", "\"x\"", "null", "\"null\"", "[1]", "{}", "\"\"", "\"LARGE\"")
        val asked = AiSettings.described.keys.toList() + listOf("window", "ai.connections", "restGiveBack", "nonsense", "ai.nonsense", "", "ai.", "AI.NAME")
        for (key in asked) {
            for (v in values) {
                cases += ParityCase("set $key $v", buildJsonObject { put("op", "set"); put("prefs", "defaults"); put("key", key); put("value", v) }, outcome(NeuePreferences(), key, json.parseToJsonElement(v)))
            }
        }
        // AiToolsTest's own, and values at the edges of a key's shape.
        val specials = listOf(
            Triple("made", "phoneCardSize", "\"LARGE\""),
            Triple("made", "phoneCardSize", "\"unknown\""),
            Triple("made", "phoneOverview", "true"),
            Triple("defaults", "scale", "99"),
            Triple("defaults", "scale", "\"1.25\""),
            Triple("defaults", "scale", "\"NaN\""),
            Triple("defaults", "scale", "\"Infinity\""),
            Triple("defaults", "scale", "\"5f\""),
            Triple("defaults", "scale", "\"1e1\""),
            Triple("defaults", "scale", "\"0x1p0\""),
            Triple("defaults", "scale", "1e400"),
            Triple("defaults", "poolColumns", "\"3.7\""),
            Triple("defaults", "poolColumns", "\"99999999999\""),
            Triple("defaults", "poolColumns", "3.7"),
            Triple("defaults", "poolColumns", "\"6.0\""),
            Triple("defaults", "ai.enabled", "\" FALSE\""),
            Triple("defaults", "poolColumns", "\"\\u0663\""),
            Triple("defaults", "genesysCap", "\"-5\""),
            Triple("defaults", "legalAsOf", "\"2024-02-30\""),
            Triple("defaults", "legalAsOf", "20240101"),
            Triple("defaults", "ai.name", "\"   \""),
            Triple("defaults", "ai.name", "12"),
            Triple("defaults", "ai.name", "true"),
            Triple("defaults", "ai.enabled", "\"false\""),
            Triple("defaults", "ai.enabled", "\"False\""),
            Triple("defaults", "ai.enabled", "\"yes\""),
            Triple("defaults", "ai.panelWidth", "9999"),
            Triple("defaults", "ai.effort", "\"ludicrous\""),
            Triple("made", "ai.active", "\"gone\""),
            Triple("made", "ai.active", "\"c-one\""),
            Triple("defaults", "look", "\"material\""),
            Triple("made", "look", "\"material\""),
            Triple("made", "look", "null"),
            Triple("defaults", "look", "\"other\""),
            Triple("defaults", "textScale", "\"1.15\""),
            Triple("defaults", "textScale", "\"null\""),
            Triple("defaults", "theme", "\"INK\""),
            Triple("defaults", "theme", "\"ink\""),
            Triple("defaults", "groupArrangement", "\"FITTED\""),
            Triple("defaults", "covers", "{\"d1\":[1,2,3]}"),
            Triple("defaults", "covers", "\"{}\""),
            Triple("defaults", "orientation", "\"auto\""),
            Triple("defaults", "defaultDeckId", "7"),
            Triple("defaults", "x".repeat(270), "1"),
            Triple("defaults", "ai.alwaysAllow", "true"),
            Triple("defaults", "ai.factCheck", "false"),
        )
        for ((base, key, v) in specials) {
            val p = if (base == "made") made else NeuePreferences()
            cases += ParityCase("set $base ${key.take(40)} $v", buildJsonObject { put("op", "set"); put("prefs", base); put("key", key); put("value", v) }, outcome(p, key, json.parseToJsonElement(v)))
        }
        return ParityLane("ai-settings", "com.kaiharimoto.mastertool.core.ai.AiSettings", cases)
    }
}
