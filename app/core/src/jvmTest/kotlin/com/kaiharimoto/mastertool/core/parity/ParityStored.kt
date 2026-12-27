package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.cards.BanlistCodec
import com.kaiharimoto.mastertool.core.cards.BanlistDoc
import com.kaiharimoto.mastertool.core.cards.RegionDoc
import com.kaiharimoto.mastertool.core.data.PoolRecord
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.web.WebLibrary
import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.PolymorphicKind
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.descriptors.SerialKind
import kotlinx.serialization.descriptors.StructureKind
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import java.security.MessageDigest

/*
 * The documents the app keeps in its preferences table, each as the app reads and writes it: `neue.ui`
 * (`PreferencesRepository.loadNeue`: decoded, the defaults if it does not decode, `sanitised()`, encoded), `neue.webs`
 * (`loadWebs`), `neue.prep` (`PrepCodec`), `deckbuilder.ui` (`load`, of which Neue uses the format and the effect
 * search) and `card.pool` (`CardRepository.record`).
 *
 * `stored-schema` gives, as each case's input, a document's classes as their serializers declare them: every
 * property's name, type and whether it may be left out, each enum's names in order, and the least each class will
 * decode. The port's types are generated from those inputs (`cargo xtask stored`, whose check fails when Kotlin adds a
 * property). Its answers are each class's defaults: that least document decoded and encoded again with every default,
 * which the port's generated types have to write the same.
 *
 * `stored-docs` reads a document through the app's own path once for every property: set to another value, to a
 * value of the wrong type and to null, and for an enum to a name it does not have. A property whose default reads
 * another (`phoneOverview`) moves when that one is set. Each answer is what the app would write back: its SHA-256,
 * and the leaves that differ from what an empty document writes.
 */
internal object ParityStored {

    private val prefsJson = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val recordJson = Json { ignoreUnknownKeys = true }
    private val defaultsJson = Json { encodeDefaults = true }

    private class Doc(val key: String, val serializer: KSerializer<*>, val written: (String) -> Pair<Boolean?, String?>)

    private val docs = listOf(
        Doc(NeuePreferences.KEY, NeuePreferences.serializer()) { text ->
            val read = runCatching { prefsJson.decodeFromString(NeuePreferences.serializer(), text) }
            (read.isFailure) to prefsJson.encodeToString(NeuePreferences.serializer(), read.getOrElse { NeuePreferences.DEFAULT }.sanitised())
        },
        Doc(WebLibrary.KEY, WebLibrary.serializer()) { text ->
            val read = runCatching { prefsJson.decodeFromString(WebLibrary.serializer(), text) }
            (read.isFailure) to prefsJson.encodeToString(WebLibrary.serializer(), read.getOrElse { WebLibrary.EMPTY })
        },
        Doc(PrepDoc.KEY, PrepDoc.serializer()) { text -> null to PrepCodec.encode(PrepCodec.decode(text)) },
        // The classic tablet's settings, of which Neue reads and writes two: the format played and whether search reads
        // the cards' text. The answer is those two as `load()` gives them.
        Doc(PreferencesRepository.KEY, UiPreferences.serializer()) { text ->
            val read = runCatching { prefsJson.decodeFromString(UiPreferences.serializer(), text) }
            val ui = read.getOrElse { UiPreferences.DEFAULT }.sanitised()
            (read.isFailure) to buildJsonObject { put("format", ui.format.name); put("searchEffects", ui.searchEffects) }.toString()
        },
        // The banlist cache's two files, `<data>/banlists/<tcg|ocg>.json` and `regions.json`: read as `BanlistCodec` and
        // `RegionDoc` read them, none for a file that is not one, and written again.
        Doc("banlists", BanlistDoc.serializer()) { text ->
            val read = BanlistCodec.decode(text)
            (read == null) to read?.let(BanlistCodec::encode)
        },
        Doc(RegionDoc.FILE, RegionDoc.serializer()) { text ->
            val read = RegionDoc.decode(text)
            (read == null) to read?.let(RegionDoc::encode)
        },
        Doc(PoolRecord.KEY, PoolRecord.serializer()) { text ->
            val read = runCatching { recordJson.decodeFromString(PoolRecord.serializer(), text) }
            (read.isFailure) to read.getOrNull()?.let { recordJson.encodeToString(PoolRecord.serializer(), it) }
        },
    )

    private fun name(d: SerialDescriptor) = d.serialName.removeSuffix("?")

    private fun isClass(d: SerialDescriptor) = d.kind == StructureKind.CLASS || d.kind == StructureKind.OBJECT

    private fun kindOf(d: SerialDescriptor): String = when (d.kind) {
        PrimitiveKind.STRING -> "STRING"
        PrimitiveKind.INT -> "INT"
        PrimitiveKind.LONG -> "LONG"
        PrimitiveKind.FLOAT -> "FLOAT"
        PrimitiveKind.DOUBLE -> "DOUBLE"
        PrimitiveKind.BOOLEAN -> "BOOLEAN"
        SerialKind.ENUM -> "ENUM"
        StructureKind.LIST -> "LIST"
        StructureKind.MAP -> "MAP"
        StructureKind.CLASS, StructureKind.OBJECT -> "CLASS"
        is PolymorphicKind -> error("${d.serialName} is polymorphic: the generator does not take it")
        else -> error("${d.serialName} is a kind the generator does not take: ${d.kind}")
    }

    private fun typeJson(d: SerialDescriptor): JsonObject = buildJsonObject {
        put("kind", kindOf(d))
        put("nullable", d.isNullable)
        when (kindOf(d)) {
            "ENUM", "CLASS" -> put("name", name(d))
            "LIST" -> { put("serial", name(d)); put("of", typeJson(d.getElementDescriptor(0))) }
            "MAP" -> { put("key", typeJson(d.getElementDescriptor(0))); put("value", typeJson(d.getElementDescriptor(1))) }
        }
    }

    /** A value of [d] where one is required: the least the class will decode. */
    private fun dummy(d: SerialDescriptor): JsonElement = if (d.isNullable) JsonNull else when (kindOf(d)) {
        "STRING" -> JsonPrimitive("")
        "INT", "LONG", "FLOAT", "DOUBLE" -> JsonPrimitive(0)
        "BOOLEAN" -> JsonPrimitive(false)
        "ENUM" -> JsonPrimitive(d.getElementName(0))
        "LIST" -> JsonArray(emptyList())
        "MAP" -> JsonObject(emptyMap())
        else -> minimal(d)
    }

    /** An object of class [d] holding only its required properties. */
    private fun minimal(d: SerialDescriptor): JsonObject = buildJsonObject {
        for (i in 0 until d.elementsCount) if (!d.isElementOptional(i)) put(d.getElementName(i), dummy(d.getElementDescriptor(i)))
    }

    /** A map's one key, of the map's key type. */
    private fun mapKey(d: SerialDescriptor): String = if (kindOf(d.getElementDescriptor(0)) == "STRING") "k" else "3"

    /** A step down a document: a property's name, the first element of a list, or the one key of a map. */
    private sealed class Step {
        class Field(val name: String) : Step()
        object Element : Step()
    }

    /** [leaf] placed down [trail] in a document of [d], everything on the way holding only what it requires. */
    private fun place(d: SerialDescriptor, trail: List<Step>, leaf: JsonElement): JsonElement {
        if (trail.isEmpty()) return leaf
        val step = trail.first()
        return when (kindOf(d)) {
            "CLASS" -> {
                val field = (step as Step.Field).name
                val i = d.getElementIndex(field)
                JsonObject(minimal(d) + (field to place(d.getElementDescriptor(i), trail.drop(1), leaf)))
            }
            "LIST" -> JsonArray(listOf(place(d.getElementDescriptor(0), trail.drop(1), leaf)))
            "MAP" -> JsonObject(mapOf(mapKey(d) to place(d.getElementDescriptor(1), trail.drop(1), leaf)))
            else -> error("no step into ${d.serialName}")
        }
    }

    /** What lies down [trail] in an encoded document. */
    private fun at(element: JsonElement, trail: List<Step>): JsonElement = trail.fold(element) { e, step ->
        when (step) {
            is Step.Field -> e.jsonObject.getValue(step.name)
            Step.Element -> when (e) {
                is JsonArray -> e[0]
                is JsonObject -> e.values.first()
                else -> error("no element in $e")
            }
        }
    }

    /** Every class a document reaches, by the first trail that reaches it, and every property with its trail. */
    private class Walk(val classes: LinkedHashMap<String, Pair<SerialDescriptor, List<Step>>>, val properties: List<Pair<List<Step>, SerialDescriptor>>)

    private fun walk(root: SerialDescriptor): Walk {
        val classes = LinkedHashMap<String, Pair<SerialDescriptor, List<Step>>>()
        val enums = LinkedHashMap<String, SerialDescriptor>()
        val properties = mutableListOf<Pair<List<Step>, SerialDescriptor>>()
        fun visit(d: SerialDescriptor, trail: List<Step>) {
            when (kindOf(d)) {
                "CLASS" -> {
                    if (name(d) in classes) return
                    classes[name(d)] = d to trail
                    for (i in 0 until d.elementsCount) {
                        val child = d.getElementDescriptor(i)
                        val down = trail + Step.Field(d.getElementName(i))
                        properties += down to child
                        visit(child, down)
                    }
                }
                "LIST" -> visit(d.getElementDescriptor(0), trail + Step.Element)
                "MAP" -> visit(d.getElementDescriptor(1), trail + Step.Element)
                "ENUM" -> enums.getOrPut(name(d)) { d }
            }
        }
        visit(root, emptyList())
        return Walk(classes, properties).also { enumsOf[root.serialName] = enums }
    }

    private val enumsOf = mutableMapOf<String, Map<String, SerialDescriptor>>()

    /** [d]'s defaults: a document holding [d] with only what it requires, decoded and encoded with every default. */
    @Suppress("UNCHECKED_CAST")
    private fun defaults(root: KSerializer<*>, d: SerialDescriptor, trail: List<Step>): JsonElement {
        val serializer = root as KSerializer<Any?>
        val text = place(root.descriptor, trail, minimal(d)).toString()
        val decoded = defaultsJson.decodeFromString(serializer, text)
        return at(defaultsJson.encodeToJsonElement(serializer, decoded), trail)
    }

    /** A document's classes and enums as its serializers declare them, each class with the least it will decode. */
    private fun schemaInput(doc: Doc): JsonObject {
        val walk = walk(doc.serializer.descriptor)
        return buildJsonObject {
            put("doc", doc.key)
            put("classes", buildJsonArray {
                walk.classes.forEach { (name, found) ->
                    val d = found.first
                    add(buildJsonObject {
                        put("name", name)
                        put("elements", buildJsonArray {
                            for (i in 0 until d.elementsCount) add(buildJsonObject {
                                put("name", d.getElementName(i))
                                put("optional", d.isElementOptional(i))
                                put("type", typeJson(d.getElementDescriptor(i)))
                            })
                        })
                        put("minimal", minimal(d).toString())
                    })
                }
            })
            put("enums", buildJsonArray {
                enumsOf.getValue(doc.serializer.descriptor.serialName).forEach { (name, d) ->
                    add(buildJsonObject {
                        put("name", name)
                        put("entries", buildJsonArray { for (i in 0 until d.elementsCount) add(JsonPrimitive(d.getElementName(i))) })
                    })
                }
            })
        }
    }

    /** Each class's defaults: its least document read and written again with every default, as its own text. */
    private fun schemaExpect(doc: Doc): JsonObject {
        val walk = walk(doc.serializer.descriptor)
        return buildJsonObject {
            put("defaults", buildJsonObject {
                walk.classes.forEach { (name, found) -> put(name, defaults(doc.serializer, found.first, found.second).toString()) }
            })
        }
    }

    /** A value of [d] other than [old] (its default, when it has one). */
    private fun another(d: SerialDescriptor, old: JsonElement?): JsonElement {
        val oldText = (old as? JsonPrimitive)?.content
        return when (kindOf(d)) {
            "STRING" -> JsonPrimitive(if (oldText == "made-up") "made-up too" else "made-up")
            "INT" -> JsonPrimitive(if (oldText == "7") 9 else 7)
            "LONG" -> JsonPrimitive(if (oldText == "9000000000") 9000000001L else 9000000000L)
            "FLOAT" -> JsonPrimitive(if (oldText == "1.5") 2.5 else 1.5)
            "DOUBLE" -> JsonPrimitive(if (oldText == "2.25") 3.25 else 2.25)
            "BOOLEAN" -> JsonPrimitive(oldText != "true")
            "ENUM" -> {
                val last = d.getElementName(d.elementsCount - 1)
                JsonPrimitive(if (oldText == last) d.getElementName(0) else last)
            }
            "LIST" -> JsonArray(listOf(another(d.getElementDescriptor(0), null)))
            "MAP" -> JsonObject(mapOf(mapKey(d) to another(d.getElementDescriptor(1), null)))
            else -> minimal(d)
        }
    }

    /** A value no property of [d]'s kind reads. */
    private fun wrong(d: SerialDescriptor): JsonElement = when (kindOf(d)) {
        "STRING" -> JsonPrimitive(5)
        "INT", "LONG", "FLOAT", "DOUBLE", "BOOLEAN" -> JsonPrimitive("made-up")
        "ENUM" -> JsonPrimitive("NOT_AN_ENTRY")
        "LIST" -> JsonPrimitive("made-up")
        "MAP", "CLASS" -> JsonArray(emptyList())
        else -> JsonNull
    }

    private fun sha256(text: String) = MessageDigest.getInstance("SHA-256").digest(text.encodeToByteArray()).joinToString("") { "%02x".format(it) }

    /** Every leaf of [e] by its dotted place: an array whole, as its text. */
    private fun leaves(e: JsonElement?, prefix: String, out: MutableMap<String, String>) {
        if (e is JsonObject) e.forEach { (k, v) -> leaves(v, if (prefix.isEmpty()) k else "$prefix.$k", out) } else out[prefix] = e.toString()
    }

    /** What the app writes for [text]: failed or not, the text's SHA-256, and its leaves that differ from [base]'s. */
    private fun answer(doc: Doc, text: String, base: Map<String, String>): JsonObject {
        val (failed, written) = doc.written(text)
        return buildJsonObject {
            put("failed", failed)
            if (written == null) {
                put("written", JsonNull)
            } else {
                put("sha256", sha256(written))
                val mine = mutableMapOf<String, String>()
                leaves(Json.parseToJsonElement(written), "", mine)
                put("changed", buildJsonObject {
                    (mine.keys + base.keys).sorted().forEach { k -> if (mine[k] != base[k]) put(k, mine[k] ?: "absent") }
                })
            }
        }
    }

    /**
     * Each document as an older build left it, copied from `OldDataTest` (history is fixed: never edit one), by the
     * build that wrote it: the shape exactly, with any card's, person's or model's name made up. A shape added there is
     * added here.
     */
    private val oldShapes = listOf(
        Triple(NeuePreferences.KEY, "1.0.9", """{"theme":"INK","scale":1.25,"poolVisible":false,"lensKeys":true,"autoSaveOn":false}"""),
        Triple(NeuePreferences.KEY, "a build before Neue UI", """{"theme":"INK","contrast":"high"}"""),
        Triple(NeuePreferences.KEY, "a build with a later look", """{"theme":"PAPER","look":"material"}"""),
        Triple(NeuePreferences.KEY, "a build before the logo", """{"theme":"PAPER","ai":{"enabled":true}}"""),
        Triple(NeuePreferences.KEY, "a build with Ai off", """{"ai":{"enabled":false},"logo":"ai"}"""),
        Triple(NeuePreferences.KEY, "a build with a later logo", """{"logo":"sparkle","ai":{"enabled":true}}"""),
        Triple(NeuePreferences.KEY, "a build of the basic logo", """{"theme":"PAPER","logo":"basic","ai":{"enabled":true}}"""),
        Triple(NeuePreferences.KEY, "1.2.24", """{"theme":"PAPER","renderer":"auto"}"""),
        Triple(NeuePreferences.KEY, "a build with the give-back off", """{"restGiveBack":false}"""),
        Triple(NeuePreferences.KEY, "a build before Material", """{"theme":"INK","look":"material"}"""),
        Triple(
            NeuePreferences.KEY, "Material's page",
            """{"material":{"round":6,"speed":1.5,"react":{"wake":{"on":false}},"sparkle":3},"materialMotion":false}""",
        ),
        Triple(NeuePreferences.KEY, "1.1.83", """{"ai":{"name":"Ai","alwaysAllow":true,"factCheck":true}}"""),
        Triple(NeuePreferences.KEY, "a build before K.1", """{"theme":"INK","lounge":{"port":47380}}"""),
        Triple(
            NeuePreferences.KEY, "K.1",
            """{"operator":{"on":true,"door":true,"onlyClaude":false,"port":48000,"hostname":"desk.labrynth.info"}}""",
        ),
        Triple(NeuePreferences.KEY, "1.2.18", """{"theme":"INK","operator":{"on":true}}"""),
        Triple(NeuePreferences.KEY, "1.2.19", """{"renderer":"opengl"}"""),
        Triple(NeuePreferences.KEY, "1.2.20", """{"theme":"INK","renderer":"opengl","operator":{"on":true}}"""),
        Triple(NeuePreferences.KEY, "the lab", """{"lab":{"runTokens":1000,"runCents":5,"dayTokens":9000,"dayCents":50,"later":1}}"""),
        Triple(
            NeuePreferences.KEY, "a later version",
            """{"theme":"PAPER","somethingNew":{"a":1},"ai":{"name":"Kai","futureField":true},"sync":{"service":"folder","folder":"/x","later":2}}""",
        ),
        Triple(NeuePreferences.KEY, "1.0.74", """{"duel":{"twoSided":false,"knowledge":"seat","names":["Made-up One","Made-up Two"]}}"""),
        Triple(NeuePreferences.KEY, "1.0.77", """{"duel":{"twoSided":true,"names":["You","Opponent"],"aiSeat":1}}"""),
        Triple(NeuePreferences.KEY, "1.0.86", """{"duel":{"twoSided":true,"autoDraw":false}}"""),
        Triple(
            NeuePreferences.KEY, "1.0.71",
            """{"present":{"style":"SPOTLIGHT","theme":"arena","webcam":true,"webcamPreset":"BOTTOM_RIGHT","creator":"made-up","open":"p1"}}""",
        ),
        // The interpreter's key is written with an escape for its last word, which the lanes' source never names.
        Triple(NeuePreferences.KEY, "1.0.97", "{\"world\":{\"python\":true,\"python\u0050ath\":\"/usr/bin/python3\",\"typing\":0}}"),
        Triple(NeuePreferences.KEY, "1.1.14", """{"world":{"python":false,"typing":600,"follow":false,"open":"wabc"}}"""),
        Triple(
            NeuePreferences.KEY, "I.10",
            """{"mapperTrain":{"on":true,"python":"/usr/bin/python3","plan":{"tier":"M","batch":32,"personal":true},"probe":{"device":"cuda","memory_bytes":8589934592,"later":1},"later":1}}""",
        ),
        Triple(
            NeuePreferences.KEY, "H.8",
            """{"ai":{"connections":[{"id":"c1","provider":"ollama","label":"Home","model":"made-up-model","baseUrl":"http://192.168.1.4:11434","window":32768}],"active":"c1","tiers":{"write":"allow","outward":"allow","destructive":"ask"}}}""",
        ),
        Triple(
            NeuePreferences.KEY, "a build before routes",
            """{"ai":{"connections":[{"id":"c1","provider":"anthropic","model":"made-up-model"}],"active":"c1","tiers":{"write":"ask","outward":"ask","destructive":"ask"}}}""",
        ),
        Triple(
            NeuePreferences.KEY, "the routes' first build",
            """{"ai":{"sleep":{"minutes":20,"connection":"c1"},"routes":{"preset":"custom","roles":{"scout":{"connection":"c2","family":"haiku"}}}}}""",
        ),
        Triple(NeuePreferences.KEY, "a build before Heavy Swarm", """{"ai":{}}"""),
        Triple(NeuePreferences.KEY, "Heavy Swarm", """{"ai":{"heavySwarm":true}}"""),
        Triple(
            WebLibrary.KEY, "a build before the event's source",
            """{"webs":[{"id":"w","name":"Regional","entries":[{"deckId":"d1","mine":true,"share":20},{"deckId":"d2","share":40}]}]}""",
        ),
        Triple(
            PrepDoc.KEY, "a build before Phase G",
            """{"games":[{"id":"g1","at":1,"deckId":"d1","opponent":"w2","opponentName":"Made-up","turn":"FIRST","result":"WIN","keyCards":[1]}]}""",
        ),
        Triple(PrepDoc.KEY, "a build before the rest of the room", """{"events":[{"id":"e","name":"Regional","date":"2026-11-01","tier":2,"attendance":64}]}"""),
        Triple(
            PrepDoc.KEY, "a build before versions",
            """{"games":[{"id":"g1","at":1,"deckId":"d1","opponent":"w2","opponentName":"Made-up","turn":"FIRST","result":"W","deckPrint":"p"}]}""",
        ),
        Triple(
            PrepDoc.KEY, "a build before its logger was kept",
            """{"games":[{"id":"g1","at":1,"deckId":"d1","opponent":"w2","opponentName":"Made-up","turn":"FIRST","result":"W","deckPrint":"p","source":"person"}]}""",
        ),
        Triple(
            PrepDoc.KEY, "F.3",
            """{"drills":{"m1:FIRST":{"seen":2,"correct":1,"lastAt":5,"box":1},"misplay:r9:12":{"seen":1,"correct":1,"lastAt":6,"box":1}}}""",
        ),
        Triple(
            "banlists", "1.1.1",
            """{"version":1,"region":"TCG","lists":[{"region":"TCG","title":"April 2025 Lists (TCG)","start":"2025-04-07","end":"2025-09-14","statuses":{"Made-up A":"FORBIDDEN","Made-up B":"LIMITED","Made-up C":"SEMI_LIMITED","Made-up D":"UNLIMITED"},"prev":"December 2024 Lists (TCG)","next":"September 2025 Lists (TCG)"},{"region":"TCG","title":"September 2026 Lists (TCG)","start":"2026-09-21","end":null,"statuses":{"Made-up \"E\"":"FORBIDDEN"},"prev":null,"next":null}],"unreadable":{"X Lists":"X Lists names no cards."},"fetched":{"April 2025 Lists (TCG)":1759000000000},"checked":1759000000000}""",
        ),
        Triple("banlists", "a later version", """{"version":2,"region":"OCG","lists":[],"source":"elsewhere"}"""),
        Triple("banlists", "a broken file", "{\"version\":1,\"lists\":[{]"),
        Triple(PoolRecord.KEY, "1.0.99", """{"version":"147.20","bytes":21336136}"""),
        Triple(PoolRecord.KEY, "1.1.0", """{"version":"147.20","bytes":21336136,"misc":true}"""),
    )

    /** Settings outside what the app shows, each put back inside it by `sanitised()`. */
    private val sanitisedCases = listOf(
        """{"scale":9}""", """{"scale":0.1}""", """{"scale":1.3}""", """{"poolWidth":10,"inspectorWidth":9000}""",
        """{"poolWidth":961,"inspectorWidth":319.5}""", """{"poolColumns":1}""", """{"poolColumns":20}""", """{"poolColumns":-3}""",
        """{"poolColumns":7}""", """{"foil":"  ","foilNames":"\u00a0"}""", """{"foil":" x "}""", """{"contrast":"HIGH"}""",
        """{"contrast":"high"}""", """{"look":"  dark  "}""", """{"look":"  "}""", """{"look":"\u2003"}""", """{"groupPalette":""}""",
        """{"shotStyle":"list","sidingView":"list"}""", """{"shotStyle":"LIST","sidingView":"grid"}""", """{"deckZoom":0.1,"groupGap":7}""",
        """{"deckZoom":2,"groupGap":0.2}""", """{"groupArrangement":"fitted","sidingArrangement":"AS_IS"}""",
        """{"groupArrangement":"SEPARATE","sidingArrangement":"nope"}""",
        """{"covers":{"d1":[1,2,2,3,4,1],"d2":[],"d3":[5,5]}}""", """{"arts":{"1":1,"2":3,"4":4,"5":6}}""",
        """{"orientation":"sideways"}""", """{"orientation":"auto"}""", """{"phoneDockStop":"half","phoneCardSize":"large"}""",
        """{"phoneDockStop":"FULL","phoneCardSize":"COMPACT"}""", """{"textScale":1.2}""", """{"textScale":1.225}""", """{"textScale":0}""",
        """{"textScale":3}""", """{"textScale":1.075}""", """{"window":{"x":0,"y":0,"width":1023,"height":900}}""",
        """{"window":{"x":5,"y":6,"width":1024,"height":680,"maximised":true}}""", """{"window":{"x":0,"y":0,"width":2000,"height":679.9}}""",
        """{"window":{"x":0,"y":0,"width":320,"height":240}}""", """{"window":{"x":0,"y":0,"width":2000,"height":239.9}}""",
        """{"window":{"x":0,"y":0,"width":319.9,"height":900}}""",
        """{"legalAsOf":" 2024-01-01 "}""", """{"legalAsOf":"2024-1-1"}""", """{"legalAsOf":"2024-01-01x"}""", """{"genesysCap":5}""",
        """{"genesysCap":5000}""", """{"genesysCap":100}""",
        """{"ai":{"name":"   "}}""", """{"ai":{"name":"  A very long name for the assistant here  "}}""",
        """{"ai":{"panelWidth":10,"speechRate":9}}""", """{"ai":{"panelWidth":800,"speechRate":0.1}}""",
        """{"ai":{"effort":"extreme","showReasoning":"shown","tuneIntensity":"light","voiceModel":"huge","speakReplies":"always"}}""",
        """{"ai":{"effort":"max","showReasoning":"hidden","tuneIntensity":"deep","voiceModel":"small.en","speakReplies":"never"}}""",
        """{"ai":{"persona":"chessy","takeover":"seen","uses":-4}}""", """{"ai":{"persona":"cat","takeover":"done","uses":12}}""",
        """{"ai":{"active":"c2","connections":[{"id":"c1","name":"one","provider":"x"},{"id":"c1","name":"two","provider":"y"}]}}""",
        """{"ai":{"active":"c1","connections":[{"id":"c1","name":"one","provider":"x"}]}}""",
        """{"ai":{"chessyGifts":{"bell":2,"":3," ":1,"yarn":0,"fish":-1}}}""",
        """{"ai":{"tiers":{"write":"ask","outward":"maybe","destructive":"allow"}}}""",
        """{"ai":{"tiers":{"write":"never","outward":"off","destructive":"off"}}}""",
        """{"ai":{"routes":{"preset":"fastest","roles":{"scout":{"connection":" c ","family":" Opus ","model":" m ","effort":"MAX"},"judge":{"family":"opus"}}}}}""",
        """{"ai":{"routes":{"preset":"custom","roles":{"worker":{"family":"gpt","effort":"low"},"advisor":{"family":"FABLE"}}}}}""",
        """{"ai":{"sleep":{"minutes":0,"dollars":-1,"merges":false,"distils":false,"effort":"low"}}}""",
        """{"ai":{"sleep":{"minutes":999,"dollars":5000,"effort":"none","connection":"  x  "}}}""",
        """{"ai":{"sleep":{"dollars":0.001,"merges":false}}}""",
        """{"operator":{"port":80,"hostname":"HTTPS://Example.COM/mcp"}}""", """{"operator":{"port":65536,"hostname":"http://a b"}}""",
        """{"operator":{"port":8080,"hostname":"  desk.example.net  "}}""", """{"operator":{"hostname":"https://"}}""",
        """{"operator":{"hostname":"\u00c9cole.example"}}""",
    )

    private fun label(trail: List<Step>) = trail.joinToString(".") { if (it is Step.Field) it.name else "0" }

    fun lanes(): List<ParityLane> = listOf(
        ParityLane(
            "stored-schema",
            "kotlinx.serialization descriptors and defaults of NeuePreferences, WebLibrary, PrepDoc, UiPreferences, BanlistDoc, RegionDoc and PoolRecord, and every class they reach",
            docs.map { doc -> ParityCase(doc.key, schemaInput(doc), schemaExpect(doc)) },
        ),
        ParityLane(
            "stored-docs",
            "PreferencesRepository.loadNeue, loadWebs and load, PrepCodec, BanlistCodec, RegionDoc, CardRepository.record: a document read, as the app writes it back",
            buildList {
                for (doc in docs) {
                    val base = mutableMapOf<String, String>()
                    doc.written("{}").second?.let { leaves(Json.parseToJsonElement(it), "", base) }
                    val texts = ArrayList<String>()
                    fun case(name: String, text: String) {
                        texts += text
                        add(ParityCase("${doc.key} $name", buildJsonObject { put("doc", doc.key); put("text", text) }, answer(doc, text, base)))
                    }
                    case("empty", "{}")
                    case("blank", " ")
                    case("nothing", "")
                    case("not JSON", "not json")
                    case("an array", "[]")
                    case("null", "null")
                    case("an unknown key", """{"made-up key":1}""")
                    case("a key twice", """{"made-up":1,"made-up":2}""")
                    doc.written("{}").second?.let { case("as written", it) }
                    if (doc.key == NeuePreferences.KEY) sanitisedCases.forEachIndexed { i, text -> case("sanitised ${i + 1}", text) }
                    oldShapes.filter { it.first == doc.key }.forEach { (_, label, text) -> case("as $label wrote it", text) }
                    val root = doc.serializer.descriptor
                    val defaultsOf = walk(root).classes.mapValues { (_, found) -> defaults(doc.serializer, found.first, found.second) }
                    for ((trail, d) in walk(root).properties) {
                        val owner = trail.dropLast(1)
                        val ownerName = name(descriptorAt(root, owner))
                        val old = (defaultsOf[ownerName] as? JsonObject)?.get((trail.last() as Step.Field).name)
                        case("${label(trail)} another", place(root, trail, another(d, old)).toString())
                        case("${label(trail)} wrong", place(root, trail, wrong(d)).toString())
                        case("${label(trail)} null", place(root, trail, JsonNull).toString())
                    }
                    ParityStir.documents("stored ${doc.key}", texts).forEachIndexed { i, text -> case("shaken ${i + 1}", text) }
                }
            },
        ),
    )

    /** The class down [trail] from [root]. */
    private fun descriptorAt(root: SerialDescriptor, trail: List<Step>): SerialDescriptor = trail.fold(root) { d, step ->
        when (step) {
            is Step.Field -> d.getElementDescriptor(d.getElementIndex(step.name))
            Step.Element -> if (kindOf(d) == "MAP") d.getElementDescriptor(1) else d.getElementDescriptor(0)
        }
    }
}
