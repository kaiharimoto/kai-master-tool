package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AiModes
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.SchemaBuilder
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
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

/*
 * R6.1a, `ai-tiers`: what Ai may do, by tier (`ToolTiers`, with `TierCeiling`'s order and `AiPrefs.connection` it reads),
 * the modes a conversation can be in (`AiModes`), and `ToolSpec.kt`'s schema builder and lenient reading of a tool's
 * input (`SchemaBuilder`, `ToolArgs`).
 *
 * The catalogue is not ported here (R6.1b's): every tool `AiTools.all` offers is asked by its name and whether it is
 * destructive, which is all `ToolTiers.of` reads, and the lists `of` reads from it (`AiTools.readOnly`,
 * `CrewTools.names`, `ClaudeTools.names`) are a case of their own, so a catalogue change moves this fixture. Those
 * names are the app's own tools'. Every setting, connection and input is made up.
 */
internal object ParityAiTiers {
    fun lanes(): List<ParityLane> = listOf(tiers())

    private val json = Json { encodeDefaults = false }

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    private fun prefsText(p: AiPrefs): String = json.encodeToString(AiPrefs.serializer(), p)

    private fun connText(c: AiConnection?): JsonElement = c?.let { JsonPrimitive(json.encodeToString(AiConnection.serializer(), it)) } ?: JsonNull

    private fun conn(id: String, ceiling: TierCeiling, label: String = "", provider: String = "made-up") =
        AiConnection(id, provider, label = label, ceiling = ceiling)

    /** The settings asked: the defaults, each tier moved, Deleting off and never asked, and words no build writes. */
    private val prefsGrid: List<Pair<String, AiPrefs>> = listOf(
        "defaults" to AiPrefs(),
        "all ask" to AiPrefs(tiers = TierPrefs(TierPrefs.ASK, TierPrefs.ASK, TierPrefs.ASK)),
        "outward off, changes asked" to AiPrefs(tiers = TierPrefs(write = TierPrefs.ASK, outward = TierPrefs.OFF)),
        "deleting off" to AiPrefs(tiers = TierPrefs(destructive = TierPrefs.OFF), alwaysAllow = true),
        "never ask" to AiPrefs(alwaysAllow = true),
        "unsanitised words" to AiPrefs(tiers = TierPrefs(write = "maybe", outward = "ALLOW", destructive = "never")),
        "everything off" to AiPrefs(tiers = TierPrefs(TierPrefs.OFF, TierPrefs.OFF, TierPrefs.OFF)),
        "changes off" to AiPrefs(tiers = TierPrefs(write = TierPrefs.OFF)),
    )

    /** The connections asked: none, and one under each ceiling Settings offers, and one in words no build writes. */
    private val connGrid: List<Pair<String, AiConnection?>> = listOf(
        "no connection" to null,
        "no limit" to conn("c-none", TierCeiling()),
        "ask first" to conn("c-ask", TierCeiling(TierPrefs.ASK, TierPrefs.ASK, TierPrefs.ASK)),
        "no web" to conn("c-noweb", TierCeiling(outward = TierPrefs.OFF)),
        "read only" to conn("c-read", TierCeiling(TierPrefs.OFF, TierPrefs.OFF, TierPrefs.OFF)),
        "odd words" to conn("c-odd", TierCeiling(write = "x", outward = "ask", destructive = "ALLOW")),
        "deleting off" to conn("c-nodelete", TierCeiling(destructive = TierPrefs.OFF)),
    )

    private fun tierWords(ts: Collection<ToolTier>): JsonArray = strs(ts.map { it.name })

    private fun spec(name: String, destructive: Boolean = false) = ToolSpec(name, "", schema { }, ToolGroup.APP, destructive)

    private fun specJson(s: ToolSpec): JsonObject = buildJsonObject { put("name", s.name); put("destructive", s.destructive) }

    /** A made-up input, as text, read as the app reads a tool's input. */
    private fun input(text: String?): JsonObject? = text?.let { Json.parseToJsonElement(it).jsonObject }

    private fun tiers(): ParityLane {
        val cases = mutableListOf<ParityCase>()

        // The catalogue's lists `of` reads, in Kotlin's order, and the tiers' own lists.
        cases += ParityCase(
            "the lists",
            buildJsonObject { put("op", "lists") },
            buildJsonObject {
                put("readOnly", strs(AiTools.readOnly))
                put("crew", strs(CrewTools.names))
                put("claude", strs(ClaudeTools.names))
                put("outward", strs(ToolTiers.OUTWARD))
                put("conversation", strs(ToolTiers.CONVERSATION))
                put("outwardChanges", strs(ToolTiers.OUTWARD_CHANGES))
                put("runsPython", strs(ToolTiers.RUNS_PYTHON))
                put("readingActions", buildJsonObject { ToolTiers.READING_ACTIONS.forEach { (k, v) -> put(k, strs(v)) } })
                put("words", buildJsonObject { ToolTier.entries.forEach { put(it.name, it.words) } })
                put("denied", ToolTiers.DENIED)
                put("policies", strs(TierPrefs.POLICIES))
            },
        )

        // Every tool of the catalogue, by its name and whether it deletes, and two that are in no list; what each is
        // allowed as offered under four settings and connections.
        val judges = listOf(
            prefsGrid[0].second to connGrid[0].second, prefsGrid[1].second to connGrid[4].second,
            prefsGrid[5].second to connGrid[0].second, prefsGrid[2].second to connGrid[3].second,
        )
        val catalogue = AiTools.all + spec("made_up_tool") + spec("made_up_eraser", destructive = true)
        for (s in catalogue) {
            cases += ParityCase(
                "tool ${s.name}${if (s.destructive) " (destructive)" else ""}",
                buildJsonObject {
                    put("op", "tool")
                    put("spec", specJson(s))
                    put("judges", JsonArray(judges.map { (p, c) -> buildJsonObject { put("prefs", prefsText(p)); put("connection", connText(c)) } }))
                },
                buildJsonObject {
                    put("of", ToolTiers.of(s).name)
                    put("tiers", tierWords(ToolTiers.tiersOf(s)))
                    put("readsOnly", ToolTiers.readsOnly(s, null))
                    put("runsPython", ToolTiers.runsPython(s, null))
                    put("deletes", ToolTiers.deletes(s, null))
                    put("policyFor", strs(judges.map { (p, c) -> ToolTiers.policyFor(s, null, p, c) }))
                },
            )
        }

        // Every tier under every setting and connection; what is offered of a made-up list; the provider's own web.
        val offeredList = listOf(
            spec("card_info"), spec("edit_deck"), spec("delete_deck", destructive = true), spec("web_fetch"),
            spec("import_ygopro_deck"), spec("train_start"), spec("ask_user"), spec("world_run"), spec("reader_guide"),
            spec("made_up_tool"),
        )
        for ((pName, p) in prefsGrid) for ((cName, c) in connGrid) {
            cases += ParityCase(
                "grid: $pName, $cName",
                buildJsonObject {
                    put("op", "grid")
                    put("prefs", prefsText(p))
                    put("connection", connText(c))
                    put("specs", JsonArray(offeredList.map(::specJson)))
                },
                buildJsonObject {
                    ToolTier.entries.forEach { t ->
                        put(t.name, buildJsonObject {
                            put("policy", ToolTiers.policy(t, p, c))
                            put("chosen", ToolTiers.chosen(t, p))
                            put("capped", ToolTiers.capped(t, p, c))
                        })
                    }
                    put("offered", strs(ToolTiers.offered(offeredList, p, c).map { it.name }))
                    put("serverWeb", ToolTiers.serverWeb(p, c))
                    put("specPolicies", buildJsonObject { offeredList.forEach { put(it.name, ToolTiers.policy(it, p, c)) } })
                },
            )
        }

        // A call's own input: Python, a World's app deleted, the guide's reading actions, an import kept.
        val calls: List<Pair<ToolSpec, String?>> = listOf(
            spec("world_run") to null,
            spec("world_run") to """{"lang":"py"}""",
            spec("world_run") to """{"lang":" PY "}""",
            spec("world_run") to """{"lang":"js"}""",
            spec("world_run") to """{"path":"lib/x.py"}""",
            spec("world_run") to """{"path":"lib/x.PY"}""",
            spec("world_run") to """{"path":"lib/x.js"}""",
            spec("world_run") to """{"path":"lib/v1.2/x.py"}""",
            spec("world_run") to """{"path":"lib/x.mjs","lang":"py"}""",
            spec("world_run") to """{"path":"  ","lang":"js"}""",
            spec("world_run") to """{"path":"py"}""",
            spec("world_run") to """{"path":"lib/x."}""",
            spec("world_run") to """{"path":"./lib//x.py/"}""",
            spec("world_run") to """{"path":" lib\\x.py\\"}""",
            spec("world_run") to """{"path":"lib/x.js/"}""",
            spec("world_run") to """{"path":"../x.py"}""",
            spec("world_run") to """{"lang":7}""",
            spec("world_app") to """{"action":"delete"}""",
            spec("world_app") to """{"action":" Delete "}""",
            spec("world_app") to """{"action":"open"}""",
            spec("world_app") to null,
            spec("reader_guide") to """{"action":"outline"}""",
            spec("reader_guide") to """{"action":" read_chapter "}""",
            spec("reader_guide") to """{"action":"Outline"}""",
            spec("reader_guide") to """{"action":"write_chapter"}""",
            spec("reader_guide") to """{}""",
            spec("reader_guide") to null,
            spec("reader_guide", destructive = true) to """{"action":"outline"}""",
            spec("train_start") to null,
            spec("train_start") to """{}""",
            spec("import_ygopro_deck") to """{"url":"x"}""",
            spec("delete_deck", destructive = true) to """{"id":"d1"}""",
            spec("web_fetch") to """{"url":"x"}""",
            spec("card_info") to """{"name":"x"}""",
        )
        val callPrefs = prefsGrid.filter { it.first in setOf("defaults", "outward off, changes asked", "all ask", "everything off", "unsanitised words", "changes off") }
        val callConns = connGrid.filter { it.first in setOf("no connection", "no web", "read only") }
        calls.forEachIndexed { i, (s, text) ->
            val inp = input(text)
            cases += ParityCase(
                "call ${i + 1}: ${s.name} ${text ?: "as offered"}${if (s.destructive) " (destructive)" else ""}",
                buildJsonObject {
                    put("op", "call")
                    put("spec", specJson(s))
                    put("input", text?.let(::JsonPrimitive) ?: JsonNull)
                    put("prefs", JsonArray(callPrefs.map { JsonPrimitive(prefsText(it.second)) }))
                    put("connections", JsonArray(callConns.map { connText(it.second) }))
                },
                buildJsonObject {
                    put("readsOnly", ToolTiers.readsOnly(s, inp))
                    put("tiers", tierWords(ToolTiers.tiersOf(s, inp)))
                    put("runsPython", ToolTiers.runsPython(s, inp))
                    put("deletes", ToolTiers.deletes(s, inp))
                    put("offWordsAlone", ToolTiers.offWords(s, input = inp))
                    put("judged", JsonArray(callPrefs.flatMap { (_, p) ->
                        callConns.map { (_, c) ->
                            buildJsonObject {
                                put("policyFor", ToolTiers.policyFor(s, inp, p, c))
                                put("asking", tierWords(ToolTiers.asking(s, inp, p, c)))
                                put("offWords", ToolTiers.offWords(s, p, c, inp))
                            }
                        }
                    }))
                },
            )
        }

        // Switching connections, refusals, and the ceilings' order.
        val ceilings = connGrid.mapNotNull { it.second }
        for (from in listOf(null) + ceilings) for (to in ceilings + conn("c-labelled", TierCeiling(), label = "Made-up label")) {
            cases += ParityCase(
                "switch from ${from?.id ?: "none"} to ${to.id}",
                buildJsonObject { put("op", "switch"); put("from", connText(from)); put("to", connText(to)) },
                buildJsonObject { put("refusal", ToolTiers.switchRefusal(from, to)?.let(::JsonPrimitive) ?: JsonNull) },
            )
        }
        val words = listOf("allow", "ask", "off", "ALLOW", "", "x")
        for (a in words) for (b in words) {
            cases += ParityCase(
                "stricter of '$a' and '$b'",
                buildJsonObject { put("op", "stricter"); put("a", a); put("b", b) },
                buildJsonObject { put("stricter", TierCeiling.stricter(a, b)); put("strict", TierCeiling.strict(a)) },
            )
        }
        listOf(ToolTiers.DENIED, "ok", ToolTiers.offWords(spec("edit_deck")), "Only the person turns it back on: don't try again unless they do. ", "${ToolTiers.DENIED} ").forEachIndexed { i, content ->
            cases += ParityCase(
                "refused ${i + 1}",
                buildJsonObject { put("op", "refused"); put("content", content) },
                buildJsonObject { put("refused", ToolTiers.refused(content)) },
            )
        }
        // The connection a setting names: the active one, the first when the active one is gone, none.
        val c1 = conn("c1", TierCeiling())
        val c2 = conn("c2", TierCeiling(outward = TierPrefs.OFF))
        listOf(
            "active second" to AiPrefs(connections = listOf(c1, c2), active = "c2"),
            "active gone" to AiPrefs(connections = listOf(c1, c2), active = "c9"),
            "none active" to AiPrefs(connections = listOf(c2, c1)),
            "no connections" to AiPrefs(active = "c1"),
        ).forEach { (name, p) ->
            cases += ParityCase(
                "connection: $name",
                buildJsonObject { put("op", "connection"); put("prefs", prefsText(p)) },
                buildJsonObject {
                    put("id", p.connection?.id?.let(::JsonPrimitive) ?: JsonNull)
                    put("outward", ToolTiers.policy(ToolTier.OUTWARD, p))
                    put("serverWeb", ToolTiers.serverWeb(p))
                },
            )
        }

        // The modes, and one no build has.
        for (id in AiModes.ALL.map { it.id } + listOf("made-up-mode", "", "CHAT")) {
            val m = AiModes.of(id)
            cases += ParityCase(
                "mode '$id'",
                buildJsonObject { put("op", "mode"); put("id", id) },
                buildJsonObject {
                    put("id", m.id)
                    put("heading", m.heading?.let(::JsonPrimitive) ?: JsonNull)
                    put("changesDecks", m.changesDecks)
                    put("opensOtherDecks", m.opensOtherDecks)
                    put("textAlone", m.textAlone)
                    put("takesAdvice", m.takesAdvice)
                    put("blind", m.blind)
                    put("tellsClaude", m.tellsClaude)
                    put("tellsClaudeById", AiModes.tellsClaude(id))
                },
            )
        }
        cases += ParityCase(
            "every mode, in order",
            buildJsonObject { put("op", "modes") },
            buildJsonObject {
                put("ids", strs(AiModes.ALL.map { it.id }))
                put("world", strs(AiSession.WORLD_MODES))
                put("deck", strs(AiSession.DECK_MODES))
            },
        )

        // A tool's input read leniently, every accessor at once.
        val argInputs = listOf(
            """{"k":"5"}""", """{"k":5}""", """{"k":5.7}""", """{"k":"5.7"}""", """{"k":"  7 "}""", """{"k":"\u0663"}""",
            """{"k":true}""", """{"k":"true"}""", """{"k":"TRUE"}""", """{"k":"Yes"}""", """{"k":" on "}""", """{"k":"1"}""",
            """{"k":1}""", """{"k":0}""", """{"k":"0"}""", """{"k":"no"}""", """{"k":"Off"}""", """{"k":null}""", """{"k":[]}""",
            """{"k":[1,"2"," 3 ",null,{},4.5,"x","\u0663",true,""]}""", """{"k":{"a":1}}""", """{"k":"a\nb\n\n c "}""",
            """{"k":"   "}""", """{"k":""}""", """{"k":1e10}""", """{"k":2147483648}""", """{"k":"1e2"}""", """{"k":1e2}""",
            """{"k":-0}""", """{"k":"0x10"}""", """{"k":-2147483648}""", """{"k":"+5"}""", """{"k":12.0}""", """{"k":"NaN"}""",
            """{"k":"Infinity"}""", """{"k":1e400}""", """{"k":[{"a":1},2,{"b":[]}]}""", """{"other":1}""", """{"k":"a\r\nb"}""",
            """{"k":"\u00a0x\u00a0"}""", """{"k":" 2e1 "}""", """{"k":"1_000"}""", """{"k":9.99e9}""", """{"k":-3.9}""",
        )
        for (text in argInputs) {
            val o = Json.parseToJsonElement(text).jsonObject
            cases += ParityCase(
                "args $text",
                buildJsonObject { put("op", "args"); put("input", text) },
                buildJsonObject {
                    put("string", ToolArgs.string(o, "k")?.let(::JsonPrimitive) ?: JsonNull)
                    put("int", ToolArgs.int(o, "k")?.let(::JsonPrimitive) ?: JsonNull)
                    put("double", ToolArgs.double(o, "k")?.let { ParityJson.double(it) } ?: JsonNull)
                    put("bool", ToolArgs.bool(o, "k")?.let(::JsonPrimitive) ?: JsonNull)
                    put("strings", strs(ToolArgs.strings(o, "k")))
                    put("ints", buildJsonArray { ToolArgs.ints(o, "k").forEach { add(JsonPrimitive(it)) } })
                    put("objects", strs(ToolArgs.objects(o, "k").map { it.toString() }))
                    put("obj", ToolArgs.obj(o, "k")?.let { JsonPrimitive(it.toString()) } ?: JsonNull)
                    put("element", ToolArgs.element(o, "k")?.let { JsonPrimitive(it.toString()) } ?: JsonNull)
                },
            )
        }

        // Schemas built a call at a time, and what is wrong with an input against one.
        val schemas = listOf(
            "every kind" to """[{"kind":"string","name":"name","desc":"A name","required":true},
                {"kind":"integer","name":"count","desc":"How many","min":1,"max":60},
                {"kind":"integer","name":"bare","desc":"No bounds"},
                {"kind":"boolean","name":"on","desc":"On or off","required":true},
                {"kind":"number","name":"share","desc":"A share"},
                {"kind":"enum","name":"tier","desc":"A tier","values":["a","b"]},
                {"kind":"strings","name":"tags","desc":"Tags"},
                {"kind":"strings","name":"sides","desc":"Sides","values":["main","extra"],"required":true},
                {"kind":"integers","name":"ids","desc":"Ids"},
                {"kind":"objects","name":"rows","desc":"Rows","item":[{"kind":"string","name":"x","desc":"X","required":true}]},
                {"kind":"obj","name":"inner","desc":"Inner","body":[{"kind":"any","name":"v","desc":"Any value"}]},
                {"kind":"any","name":"value","desc":"Whatever"}]""",
            "nothing" to "[]",
            "a name twice" to """[{"kind":"string","name":"a","desc":"First","required":true},{"kind":"integer","name":"a","desc":"Second","required":true},{"kind":"boolean","name":"b","desc":"B"}]""",
            "an empty object" to """[{"kind":"obj","name":"o","desc":"O","body":[]},{"kind":"objects","name":"l","desc":"L","item":[],"required":true}]""",
        )
        val problemInputs = listOf(
            """{}""", """{"name":"n","on":true,"sides":[]}""", """{"name":null,"on":true,"sides":[]}""",
            """{"name":"n","on":true,"sides":[],"extra":1,"more":2}""", """{"a":1,"b":true}""", """{"b":true}""",
            """{"o":{}}""", """{"l":[],"z":0}""",
        )
        for ((name, ops) in schemas) {
            val built = build(Json.parseToJsonElement(ops) as JsonArray)
            val spec = ToolSpec("made_up_$name".replace(' ', '_'), "", built, ToolGroup.APP)
            cases += ParityCase(
                "schema: $name",
                buildJsonObject {
                    put("op", "schema")
                    put("name", spec.name)
                    put("ops", Json.parseToJsonElement(ops))
                    put("inputs", strs(problemInputs))
                },
                buildJsonObject {
                    put("schema", built.toString())
                    put("problems", JsonArray(problemInputs.map { ToolArgs.problem(spec, Json.parseToJsonElement(it).jsonObject)?.let(::JsonPrimitive) ?: JsonNull }))
                },
            )
        }
        val noProps = ToolSpec("made_up_raw", "", buildJsonObject { put("type", "object") }, ToolGroup.APP)
        cases += ParityCase(
            "a schema with no properties",
            buildJsonObject { put("op", "rawProblem"); put("schema", noProps.schema.toString()); put("input", """{"x":1}""") },
            buildJsonObject { put("problem", ToolArgs.problem(noProps, Json.parseToJsonElement("""{"x":1}""").jsonObject)?.let(::JsonPrimitive) ?: JsonNull) },
        )
        return ParityLane("ai-tiers", "com.kaiharimoto.mastertool.core.ai.ToolTiers, AiModes, SchemaBuilder, ToolArgs", cases)
    }

    /** The builder's calls a list of ops asks for, made on the real `SchemaBuilder`. */
    private fun build(ops: JsonArray): JsonObject = schema { apply(this, ops) }

    private fun apply(b: SchemaBuilder, ops: JsonArray) {
        for (op in ops) {
            val o = op.jsonObject
            fun s(k: String) = (o[k] as JsonPrimitive).content
            fun req() = (o["required"] as? JsonPrimitive)?.content == "true"
            fun int(k: String) = (o[k] as? JsonPrimitive)?.content?.toInt()
            fun list(k: String) = (o[k] as? JsonArray)?.map { (it as JsonPrimitive).content }
            when (s("kind")) {
                "string" -> b.string(s("name"), s("desc"), req())
                "integer" -> b.integer(s("name"), s("desc"), req(), int("min"), int("max"))
                "boolean" -> b.boolean(s("name"), s("desc"), req())
                "number" -> b.number(s("name"), s("desc"), req())
                "enum" -> b.enum(s("name"), s("desc"), list("values")!!, req())
                "strings" -> b.strings(s("name"), s("desc"), req(), list("values"))
                "integers" -> b.integers(s("name"), s("desc"), req())
                "objects" -> b.objects(s("name"), s("desc"), req()) { apply(this, o["item"] as JsonArray) }
                "obj" -> b.obj(s("name"), s("desc"), req()) { apply(this, o["body"] as JsonArray) }
                "any" -> b.any(s("name"), s("desc"), req())
                else -> error("no kind ${s("kind")}")
            }
        }
    }
}
