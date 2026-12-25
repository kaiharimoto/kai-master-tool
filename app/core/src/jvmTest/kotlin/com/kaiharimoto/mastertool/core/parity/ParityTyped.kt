package com.kaiharimoto.mastertool.core.parity

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * kotlinx.serialization's typed reading and writing, on made-up types that hold every kind of property the stored
 * documents hold, under the settings the stored documents use (docs/rust/STORED.md). The Rust port of the stored
 * documents is built on what this lane answers, not on that draft's word.
 */

@Serializable
enum class ParityTone { PAPER, INK, @SerialName("night") NIGHT }

@Serializable
data class ParityInner(val name: String, val size: Int = 3)

@OptIn(ExperimentalSerializationApi::class)
@Serializable
data class ParitySample(
    val required: String,
    val count: Int = 7,
    val big: Long = 0,
    val scale: Float = 1.15f,
    val ratio: Double = 0.5,
    val on: Boolean = false,
    val tone: ParityTone = ParityTone.PAPER,
    val maybe: String? = null,
    val said: String?,
    val inner: ParityInner = ParityInner("x"),
    val list: List<Int> = emptyList(),
    val tags: Set<String> = emptySet(),
    val byName: Map<String, Int> = emptyMap(),
    val byNumber: Map<Int, String> = emptyMap(),
    @EncodeDefault val always: Int = 1,
    @SerialName("renamed") val oldName: String = "old",
    val tones: List<ParityTone> = emptyList(),
    val nested: ParityInner? = null,
    val maybeTone: ParityTone? = null,
    @EncodeDefault(EncodeDefault.Mode.NEVER) val never: Int = 0,
)

@Serializable
sealed class ParityShape {
    @Serializable
    @SerialName("circle")
    data class Circle(val r: Double = 1.0, val label: String = "") : ParityShape()

    @Serializable
    @SerialName("square")
    data class Square(val side: Int, val on: Boolean = false) : ParityShape()
}

/** A default computed from the property before it, as `NeuePreferences.phoneOverview`'s is. */
@Serializable
data class ParityComputed(val size: String = "STANDARD", val overview: Boolean = size == "STANDARD")

@Serializable
data class ParityDrawing(val shapes: List<ParityShape> = emptyList(), val main: ParityShape? = null, val title: String = "")

internal object ParityTyped {

    /** The settings, by name: the ones the stored documents use, each changed on its own. */
    @OptIn(ExperimentalSerializationApi::class)
    private val configs: List<Pair<String, Json>> = listOf(
        "default" to Json,
        "ignoreUnknownKeys" to Json { ignoreUnknownKeys = true },
        "encodeDefaults" to Json { ignoreUnknownKeys = true; encodeDefaults = true },
        "coerceInputValues" to Json { ignoreUnknownKeys = true; coerceInputValues = true },
        "isLenient" to Json { ignoreUnknownKeys = true; isLenient = true },
        "explicitNullsOff" to Json { ignoreUnknownKeys = true; explicitNulls = false },
        "explicitNullsOffDefaults" to Json { ignoreUnknownKeys = true; explicitNulls = false; encodeDefaults = true },
        "prettyPrint" to Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = true },
        "discriminatorT" to Json { ignoreUnknownKeys = true; classDiscriminator = "t" },
        "lenientCoercing" to Json { ignoreUnknownKeys = true; isLenient = true; coerceInputValues = true; encodeDefaults = true },
    )

    /** How a decoded value is reported: every property written, so two decoders that differ anywhere differ here. */
    private val report = Json { encodeDefaults = true }

    private fun base(extra: String) = """{"required":"r","said":null$extra}"""

    /** Documents of [ParitySample] to read: each property's kinds of value, and each way a document can be wrong. */
    private val samples: List<String> = listOf(
        base(""), """{"required":"r"}""", """{"said":"s"}""", """{"required":"r","said":"s","extra":1}""",
        """{"required":"r","said":null,"extra":{"deep":[1,{"x":null}]}}""",
        base(",\"count\":\"21\""), base(",\"count\":2e1"), base(",\"count\":21.0"), base(",\"count\":1.5e3"),
        base(",\"count\":2147483648"), base(",\"count\":-0"), base(",\"count\":\" 21\""), base(",\"count\":\"0x10\""),
        base(",\"count\":null"), base(",\"count\":true"), base(",\"count\":-2147483648"), base(",\"count\":+5"),
        base(",\"count\":05"), base(",\"count\":2E+1"), base(",\"count\":20e-1"), base(",\"count\":\"\""),
        base(",\"big\":9223372036854775807"), base(",\"big\":9223372036854775808"), base(",\"big\":\"-9223372036854775808\""),
        base(",\"scale\":1"), base(",\"scale\":\"1.5\""), base(",\"scale\":1e39"), base(",\"scale\":NaN"), base(",\"scale\":1.15"),
        base(",\"scale\":3.4028235E38"), base(",\"scale\":1.4E-45"), base(",\"scale\":0.1"), base(",\"scale\":null"),
        base(",\"ratio\":1e999"), base(",\"ratio\":0.30000000000000004"), base(",\"ratio\":-0.0"), base(",\"ratio\":\"Infinity\""),
        base(",\"ratio\":1"), base(",\"ratio\":.5"), base(",\"ratio\":1."),
        base(",\"on\":true"), base(",\"on\":\"true\""), base(",\"on\":True"), base(",\"on\":TRUE"), base(",\"on\":\"FALSE\""),
        base(",\"on\":1"), base(",\"on\":null"), base(",\"on\":yes"),
        base(",\"tone\":\"INK\""), base(",\"tone\":\"ink\""), base(",\"tone\":\"night\""), base(",\"tone\":\"NIGHT\""),
        base(",\"tone\":\"SEPIA\""), base(",\"tone\":null"), base(",\"tone\":INK"), base(",\"tone\":1"),
        base(",\"maybe\":\"m\""), base(",\"maybe\":null"), base(",\"maybe\":7"), base(",\"maybe\":word"), base(",\"maybe\":true"),
        """{"required":7,"said":null}""", """{"required":null,"said":null}""", """{"required":"r","said":5}""",
        base(",\"inner\":{\"name\":\"n\"}"), base(",\"inner\":{\"size\":4}"), base(",\"inner\":null"), base(",\"inner\":[]"),
        base(",\"inner\":{\"name\":\"n\",\"other\":1}"),
        base(",\"list\":[1,2,3]"), base(",\"list\":[]"), base(",\"list\":[1,null]"), base(",\"list\":null"), base(",\"list\":{}"),
        base(",\"list\":[\"1\",2.0]"), base(",\"list\":[1,2,]"),
        base(",\"tags\":[\"a\",\"b\",\"a\"]"), base(",\"tags\":[\"b\",\"a\"]"),
        base(",\"byName\":{\"a\":1,\"b\":2,\"a\":3}"), base(",\"byName\":{}"), base(",\"byName\":{\"a\":null}"),
        base(",\"byNumber\":{\"8\":\"x\",\"-1\":\"y\"}"), base(",\"byNumber\":{\"x\":\"y\"}"), base(",\"byNumber\":{\"08\":\"z\"}"),
        base(",\"byNumber\":{\"2e1\":\"z\"}"),
        base(",\"always\":1"), base(",\"renamed\":\"new\""), base(",\"oldName\":\"new\""),
        base(",\"tones\":[\"INK\",\"night\"]"), base(",\"tones\":[\"INK\",\"SEPIA\"]"), base(",\"tones\":[null]"),
        base(",\"nested\":{\"name\":\"n\",\"size\":9}"), base(",\"nested\":null"), base(",\"nested\":{\"size\":9}"),
        base(",\"maybeTone\":\"INK\""), base(",\"maybeTone\":\"SEPIA\""), base(",\"maybeTone\":null"),
        base(",\"count\":1,\"count\":2"), base(",\"count\":\"x\",\"count\":2"), base(",\"count\":2,\"count\":\"x\""),
        """{required:"r",said:null}""", """ {"required":"r","said":null} """, """{"required":"r","said":null} x""", "", "[]", "null",
        """{"required":"r","said":null,}""", "\ufeff" + base(""), """{"required":"r","said":null}""" + "\n",
        """{"required":"\u00e9\ud83d\ude00\\u0041\\/","said":"\\n\\t"}""",
        base(",\"never\":0"), base(",\"never\":4"),
        // A comma missing between two entries: a class lets it by, a map does not.
        """{"required":"r" "said":null}""", """{"required":"r""said":null}""", base(",\"inner\":{\"name\":\"n\" \"size\":4}"),
        base(",\"byName\":{\"a\":1 \"b\":2}"), base(",\"list\":[1 2]"), base(",\"extra\":{\"a\":1 \"b\":2}"), """{"required":"r" said:null}""",
        """{"required":"r" :null}""", """{"required":"r" ]""", """{"required":"r" """,
        // A key that is the word null: refused wherever a class or a map reads its keys, and text in a tree.
        """{"required":"r",null:1,"said":null}""", base(",\"null\":1"), base(",\"inner\":{\"name\":\"n\",null:4}"), base(",\"byName\":{null:1}"), base(",\"byName\":{\"null\":1}"), base(",nullable:1"),
        // A list or an object that is no JSON: passed over under a key the class does not have, and refused under one it has.
        base(",\"later\":{1 2 [,,:] \"}\" \\}"), base(",\"later\":[1,,]"), base(",\"later\":{\"a\":[1 2],\"b\":{\"c\" 3}}"), base(",\"later\":{\"a\":{\"b\":[}\"]\"]}}"), base(",\"later\":[\"a]"), base(",\"later\":{\"\\x\"}"), base(",\"later\":{a:\"b\" c}"), base(",\"later\":[1 2]"), base(",\"later\":[1 2}"), base(",\"later\":{\"a\":{\"a\":1 2},\"b\" 3}"), base(",\"later\":{\"a\":{1 2} x}"),
        base(",\"inner\":{\"name\":\"n\",\"later\":[1 2]}"), base(",\"inner\":{1 2}"), base(",\"byName\":{\"a\":[1 2]}"),
    )

    private val drawings: List<String> = listOf(
        """{"shapes":[{"type":"circle","r":2.5},{"type":"square","side":3}]}""",
        """{"shapes":[{"r":2.5,"type":"circle"}]}""", """{"shapes":[{"type":"triangle"}]}""", """{"shapes":[{"r":2.5}]}""",
        """{"main":{"type":"square","side":1,"on":"true"}}""", """{"main":{"type":"square","side":1,"on":True}}""",
        """{"main":{"type":"square","side":"2"}}""", """{"main":{"type":"square","side":2.0}}""", """{"main":{"type":"square"}}""",
        """{"main":{"type":"circle","extra":1}}""", """{"main":null}""", """{"main":{"t":"circle","r":1}}""",
        """{"main":{"type":"circle","label":7}}""", """{"main":{"type":"circle","label":seven}}""", """{"main":{"type":"circle","type":"square","side":1}}""",
        """{"shapes":[{"t":"square","side":4}],"title":"t"}""",
        """{"main":{"type":"square" "side":1 "on":true}}""", """{"main":{"side":1 "type":"square"}}""",
        """{"main":{"type":"square","side":1,null:2}}""", """{"main":{"side":1,"type":"square",null:2}}""", """{"main":{null:2,"type":"square","side":1}}""",
        """{"main":{"type":"square","side":1,"later":{1 2}}}""", """{"main":{"side":1,"type":"square","later":{1 2}}}""",
    )

    private fun outcome(read: () -> String): JsonObject = try {
        buildJsonObject { put("value", read()) }
    } catch (e: Exception) {
        if (e is kotlinx.serialization.SerializationException || e is IllegalArgumentException) buildJsonObject { put("fails", true) } else throw e
    }

    private fun written(write: () -> String): JsonElement = try {
        JsonPrimitive(write())
    } catch (e: Exception) {
        if (e is kotlinx.serialization.SerializationException || e is IllegalArgumentException) buildJsonObject { put("fails", true) } else throw e
    }

    /** Values of [ParitySample] to write: defaults, each property away from its default, and floats that do not finish. */
    private val values: List<ParitySample> = listOf(
        ParitySample(required = "r", said = null),
        ParitySample(required = "r", said = "s", count = 1, big = -5, scale = 0.3f, ratio = 1e7, on = true, tone = ParityTone.NIGHT, maybe = "m"),
        ParitySample(required = "r\n\"q\"", said = null, inner = ParityInner("i", 3), list = listOf(1, 2), tags = setOf("b", "a"), byName = mapOf("z" to 1, "a" to 2)),
        ParitySample(required = "r", said = null, byNumber = mapOf(8 to "x", -1 to "y"), always = 2, oldName = "new", tones = listOf(ParityTone.INK, ParityTone.NIGHT)),
        ParitySample(required = "r", said = null, nested = ParityInner("n", 9), maybeTone = ParityTone.INK, inner = ParityInner("x", 4)),
        ParitySample(required = "r", said = null, scale = 1.6777216E7f, ratio = 1e-5),
        ParitySample(required = "r", said = null, scale = Float.NaN),
        ParitySample(required = "r", said = null, ratio = Double.POSITIVE_INFINITY),
        ParitySample(required = "", said = "", list = emptyList(), inner = ParityInner("", 0)),
        ParitySample(required = "r", said = null, never = 4),
    )

    private val shapes: List<ParityDrawing> = listOf(
        ParityDrawing(),
        ParityDrawing(listOf(ParityShape.Circle(2.5, "c"), ParityShape.Square(3, true)), ParityShape.Circle(), "t"),
        ParityDrawing(main = ParityShape.Square(1)),
    )

    private val computedTexts = listOf("{}", """{"size":"SMALL"}""", """{"size":"SMALL","overview":true}""", """{"overview":false}""", """{"overview":true,"size":"SMALL"}""")

    private val computedValues = listOf(ParityComputed(), ParityComputed("SMALL"), ParityComputed("SMALL", true), ParityComputed(overview = false))

    fun lane(): ParityLane = ParityLane(
        "kotlinx-typed",
        "kotlinx.serialization.json.Json { ignoreUnknownKeys, encodeDefaults, explicitNulls, isLenient, coerceInputValues, prettyPrint, " +
            "classDiscriminator }: decodeFromString, encodeToString",
        buildList {
            samples.forEachIndexed { i, text ->
                add(ParityCase(
                    "read sample ${i + 1}", buildJsonObject { put("op", "readSample"); put("text", text) },
                    buildJsonObject {
                        configs.forEach { (name, json) ->
                            put(name, outcome { report.encodeToString(ParitySample.serializer(), json.decodeFromString(ParitySample.serializer(), text)) })
                        }
                    },
                ))
            }
            drawings.forEachIndexed { i, text ->
                add(ParityCase(
                    "read drawing ${i + 1}", buildJsonObject { put("op", "readDrawing"); put("text", text) },
                    buildJsonObject {
                        configs.forEach { (name, json) ->
                            put(name, outcome { report.encodeToString(ParityDrawing.serializer(), json.decodeFromString(ParityDrawing.serializer(), text)) })
                        }
                    },
                ))
            }
            values.forEachIndexed { i, value ->
                add(ParityCase(
                    "write sample ${i + 1}", buildJsonObject { put("op", "writeSample"); put("which", i) },
                    buildJsonObject { configs.forEach { (name, json) -> put(name, written { json.encodeToString(ParitySample.serializer(), value) }) } },
                ))
            }
            computedTexts.forEachIndexed { i, text ->
                add(ParityCase(
                    "read computed ${i + 1}", buildJsonObject { put("op", "readComputed"); put("text", text) },
                    buildJsonObject {
                        configs.forEach { (name, json) ->
                            put(name, outcome { report.encodeToString(ParityComputed.serializer(), json.decodeFromString(ParityComputed.serializer(), text)) })
                        }
                    },
                ))
            }
            // By their names, where a class that lacks nothing is asked for and what stands there is no JSON.
            listOf("""{"a":{}}""", """{"a":{"later":{1 2}}}""", """{"a":{1 2}}""", """{"a":[1 2]}""").forEachIndexed { i, text ->
                add(ParityCase(
                    "read named ${i + 1}", buildJsonObject { put("op", "readNamed"); put("text", text) },
                    buildJsonObject {
                        val named = MapSerializer(String.serializer(), ParityComputed.serializer())
                        configs.forEach { (name, json) -> put(name, outcome { report.encodeToString(named, json.decodeFromString(named, text)) }) }
                    },
                ))
            }
            computedValues.forEachIndexed { i, value ->
                add(ParityCase(
                    "write computed ${i + 1}", buildJsonObject { put("op", "writeComputed"); put("which", i) },
                    buildJsonObject { configs.forEach { (name, json) -> put(name, written { json.encodeToString(ParityComputed.serializer(), value) }) } },
                ))
            }
            shapes.forEachIndexed { i, value ->
                add(ParityCase(
                    "write drawing ${i + 1}", buildJsonObject { put("op", "writeDrawing"); put("which", i) },
                    buildJsonObject { configs.forEach { (name, json) -> put(name, written { json.encodeToString(ParityDrawing.serializer(), value) }) } },
                ))
            }
        },
    )
}
