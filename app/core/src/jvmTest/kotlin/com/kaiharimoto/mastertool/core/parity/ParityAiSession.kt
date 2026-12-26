package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.QueuedWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.Unanswered
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.Version
import kotlinx.serialization.builtins.ListSerializer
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
 * R6.1a, a conversation as it is kept (`ai-session`) and kept inside a model's window (`ai-compaction`).
 *
 * `ai-session` reads a conversation as `AiFiles` in `:neue` reads it and writes it back as `AiFiles` writes it, with the
 * same `Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }` (`AiFiles.kt:44`, held as text by
 * the Rust side's pins): every shape `OldDataTest` holds of a conversation, with its words made up, each kind of part
 * and every field, and every property of a conversation with everything set, moved to another value, to a value of the
 * wrong type, to null and out. It also reads what a conversation's turns say: the person's words, the text, what is
 * sent once a conversation is summarised or cleared, and the title.
 */
internal object ParityAiSession {
    fun lanes(): List<ParityLane> = listOf(session(), compaction())

    /** `AiFiles.json`. */
    val sessionJson = Json { ignoreUnknownKeys = true; encodeDefaults = true; prettyPrint = false }

    private fun strs(xs: Iterable<String>): JsonArray = buildJsonArray { xs.forEach { add(JsonPrimitive(it)) } }

    fun turnText(t: ChatTurn): String = sessionJson.encodeToString(ChatTurn.serializer(), t)

    private fun unanswered(name: String, turns: List<ChatTurn>, mode: String, opened: Long) = ParityCase(
        "unanswered: $name",
        buildJsonObject { put("op", "unanswered"); put("turns", turnsText(turns)); put("mode", mode); put("opened", opened) },
        Unanswered.words(turns, mode, opened)?.let(::JsonPrimitive) ?: JsonNull,
    )

    fun turnsText(ts: List<ChatTurn>): String = sessionJson.encodeToString(ListSerializer(ChatTurn.serializer()), ts)

    private fun obj(text: String): JsonObject = Json.parseToJsonElement(text).jsonObject

    /** A conversation with every property away from its default and every kind of part, all made up. */
    val full = AiSession(
        id = "s-made-up", title = "Made-up title", createdAt = 1, updatedAt = 2, connection = "c1", system = "Made-up instructions.",
        turns = listOf(
            ChatTurn(Role.USER, listOf(Part.Context("Made-up page."), Part.Image("images/s1/a.png", "image/png", 640, 480, data = "bytes"), Part.Text("Made-up words.")), at = 3),
            ChatTurn(
                Role.ASSISTANT,
                listOf(
                    Part.Reasoning("Made-up thought."), Part.Text("Made-up answer."),
                    Part.ToolUse("call-1", "made_up_tool", obj("""{"n":1.50,"big":12345678901234567890,"s":"x","e":1e2,"nested":{"a":[1,null,true]}}"""), obj("""{"sig":"abc"}"""), "gemini"),
                    Part.Opaque("made-up-provider", """[{"type":"thinking","thinking":"x"}]"""),
                ),
                at = 4, wireFrom = "deepseek", reasoning = "Made-up reasoning.", extra = obj("""{"k":1}"""),
            ),
            ChatTurn(Role.USER, listOf(Part.ToolResult("call-1", "made_up_tool", "Made-up result.", isError = true, summary = "Made-up summary.", queued = listOf("Made-up queued words."))), at = 5),
            ChatTurn(Role.ASSISTANT, listOf(Part.Activity("made_up_tool", "Made-up activity.", isError = true)), at = 6),
            ChatTurn(Role.USER, listOf(Part.Text(OperatorWords.led("Made-up brief."))), at = 7, by = OperatorWords.BY),
        ),
        resume = "r1", scopeShown = "decks/d1", mode = AiSession.MODE_TUNE, usage = Usage(10, 20, 30, 40, 0.5, 5), reflected = 1,
        summary = "Made-up summary of earlier turns.", summarized = 1, guideShown = "d1", voiceShown = "chessy", context = 99,
        clearedBefore = 1, carriedFrom = "s0",
        checks = listOf(FactCheck.Check(1, listOf(FactCheck.Claim("Made-up claim.", FactCheck.Verdict.WRONG, "Made-up correction.", "made_up_tool", FactCheck.OPINION, false)), complete = false)),
        deckId = "d1", deckName = "Made-up deck", againstId = "d2", againstName = "Made-up opponent", advisor = "model-a",
    )

    private fun read(text: String): AiSession? = runCatching { sessionJson.decodeFromString(AiSession.serializer(), text) }.getOrNull()

    /** What the app writes back for [text]: its text, or null when it does not read, or `{"writeFails": true}`. */
    private fun written(text: String): JsonElement {
        val s = read(text) ?: return JsonNull
        return runCatching { JsonPrimitive(sessionJson.encodeToString(AiSession.serializer(), s)) }.getOrElse { buildJsonObject { put("writeFails", true) } }
    }

    private fun hashed(text: String): JsonObject = buildJsonObject {
        val s = read(text)
        if (s == null) { put("reads", false); return@buildJsonObject }
        put("reads", true)
        val w = runCatching { sessionJson.encodeToString(AiSession.serializer(), s) }.getOrNull()
        put("sha256", w?.let { ParityJson.sha256(it.encodeToByteArray()) }?.let(::JsonPrimitive) ?: JsonNull)
    }

    /** Each place in [e] a sweep changes: its path as keys and indexes, never inside a tool's free-form input. */
    private sealed class Step {
        data class Key(val name: String) : Step()
        data class Index(val at: Int) : Step()
    }

    private fun paths(e: JsonElement, trail: List<Step>, out: MutableList<List<Step>>) {
        out += trail
        val last = trail.lastOrNull()
        if (last is Step.Key && last.name in setOf("input", "extra")) return
        when (e) {
            is JsonObject -> e.forEach { (k, v) -> paths(v, trail + Step.Key(k), out) }
            is JsonArray -> e.forEachIndexed { i, v -> paths(v, trail + Step.Index(i), out) }
            else -> Unit
        }
    }

    /** [root] with the value at [trail] replaced by [with], or taken out when [with] is null. */
    private fun place(root: JsonElement, trail: List<Step>, with: JsonElement?): JsonElement {
        if (trail.isEmpty()) return with ?: JsonNull
        return when (val step = trail.first()) {
            is Step.Key -> {
                val o = root.jsonObject
                val inner = o.getValue(step.name)
                val out = LinkedHashMap<String, JsonElement>()
                for ((k, v) in o) {
                    if (k != step.name) out[k] = v
                    else if (trail.size > 1) out[k] = place(inner, trail.drop(1), with)
                    else if (with != null) out[k] = with
                }
                JsonObject(out)
            }
            is Step.Index -> {
                val a = root as JsonArray
                JsonArray(a.mapIndexedNotNull { i, v -> if (i != step.at) v else if (trail.size > 1) place(v, trail.drop(1), with) else with })
            }
        }
    }

    private fun label(trail: List<Step>): String = if (trail.isEmpty()) "the whole" else trail.joinToString(".") { if (it is Step.Key) it.name else "${(it as Step.Index).at}" }

    private fun another(e: JsonElement): JsonElement? = when (e) {
        is JsonPrimitive -> when {
            e is JsonNull -> JsonPrimitive("set")
            e.isString -> JsonPrimitive(if (e.content == "other") "another" else "other")
            e.content == "true" -> JsonPrimitive(false)
            e.content == "false" -> JsonPrimitive(true)
            e.content.contains('.') -> JsonPrimitive(0.25)
            else -> JsonPrimitive(7)
        }
        else -> null
    }

    private fun wrong(e: JsonElement): JsonElement = when (e) {
        is JsonNull -> JsonArray(emptyList())
        is JsonPrimitive -> if (e.isString) JsonPrimitive(5) else JsonPrimitive("x")
        is JsonObject -> JsonArray(emptyList())
        is JsonArray -> JsonObject(emptyMap())
    }

    private fun session(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        val texts = ArrayList<String>()
        fun readCase(name: String, text: String) {
            texts += text
            cases += ParityCase("read: $name", buildJsonObject { put("op", "read"); put("text", text) }, buildJsonObject { put("written", written(text)) })
        }

        // The whole, as written, and each shape an older build wrote (OldDataTest's, words made up).
        val fullText = sessionJson.encodeToString(AiSession.serializer(), full)
        readCase("everything set", fullText)
        readCase("1.1.23, before the voice was kept", """{"id":"s1","title":"Made-up","createdAt":1760000000000,"updatedAt":1760000000000,"connection":"c1","system":"Made-up instructions.",
            "turns":[],"scopeShown":"decks/d1","mode":"chat","guideShown":"d1","context":1200}""")
        readCase("wave 1, before the matchup", """{"id":"s1","title":"Made-up","createdAt":1,"updatedAt":1,"connection":"c1","system":"","turns":[],"mode":"principles","deckId":"d1","deckName":"Made-up deck"}""")
        readCase("S1, before a turn's speaker", """{"id":"s1","connection":"c1","system":"s","mode":"chat","turns":[{"role":"USER","parts":[{"type":"text","text":"Made-up is 33.8%."}],"at":0}]}""")
        readCase("O.3b, before the advisor", """{"id":"s1","title":"Made-up","createdAt":1760000000000,"updatedAt":1760000000000,"connection":"c1","system":"Made-up.","turns":[],"mode":"chat"}""")
        readCase("O.3b, an advisor's blocks", """{"id":"s2","connection":"c1","system":"s","mode":"chat","advisor":"model-b","turns":[{"role":"ASSISTANT","parts":[
              {"type":"text","text":"Planned."},
              {"type":"opaque","provider":"made-up-beta","json":"[{\"type\":\"advisor_tool_result\",\"tool_use_id\":\"t1\",\"content\":{\"type\":\"advisor_redacted_result\",\"encrypted_content\":\"ENC\"}}]"}
            ],"at":0}]}""")
        readCase("before the advisor's reading was counted", """{"id":"s1","connection":"c1","system":"s","mode":"chat","turns":[],"usage":{"input":1200,"output":300,"cacheRead":5000,"cacheWrite":0,"costUsd":0.05},"context":6200}""")
        readCase("before the provider mix", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"text","text":"Find made-up."}],"at":1},""" +
            """{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c1","name":"search_cards","input":{"query":"made-up"}}],"at":2}]}""")
        readCase("the provider mix", """{"id":"s1","turns":[{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c1","name":"made_up_tool","input":{},"extra":{"sig":"s"},"extraFrom":"gemini"}],"at":2,"wireFrom":"deepseek","reasoning":"r","extra":{"x":1}}]}""")
        readCase("queued on a result", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"tool_result","id":"a","name":"made_up_tool","content":"ok","isError":false,"summary":"","queued":["And the made-up words"]}],"at":0}]}""")
        readCase("queued, as an older build reads it", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"tool_result","id":"a","name":"made_up_tool","content":"ok","isError":false,"summary":""}],"at":0}]}""")
        readCase("a fact-check before F.2", """{"id":"s1","checks":[{"turn":3,"claims":[{"claim":"Made-up claim.","verdict":"OK","source":"made_up_tool"}]}]}""")
        readCase("a fact-check after F.2", """{"id":"s1","checks":[{"turn":3,"claims":[{"claim":"Made-up claim.","verdict":"UNSURE","kind":"opinion","later":1}],"more":2}]}""")
        readCase("a fact-check after H14", """{"id":"s1","checks":[{"turn":3,"complete":false,"claims":[{"claim":"Made-up 34%.","verdict":"UNSURE","checked":false,"source":"not checked"}]}]}""")
        readCase("a later build's keys", """{"id":"s1","later":{"a":[1]},"turns":[{"role":"USER","parts":[{"type":"text","text":"x","later":2}],"at":0,"later":3}],"usage":{"input":1,"later":4}}""")
        // Parts read by their type.
        readCase("a type after the fields", """{"id":"s1","turns":[{"role":"USER","parts":[{"text":"x","type":"text"}]}]}""")
        readCase("a type a later build has", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"made_up_part","text":"x"}]}]}""")
        readCase("no type", """{"id":"s1","turns":[{"role":"USER","parts":[{"text":"x"}]}]}""")
        readCase("a type twice", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"text","text":"x","type":"context"}]}]}""")
        readCase("a type twice, not first", """{"id":"s1","turns":[{"role":"USER","parts":[{"text":"x","type":"text","type":"context"}]}]}""")
        readCase("a type of another case", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"Text","text":"x"}]}]}""")
        readCase("a type that is no text", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":1,"text":"x"}]}]}""")
        // What is never kept, and what is never written when empty.
        readCase("pictures on a result", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"tool_result","id":"a","name":"t","content":"c","pictures":[{"type":"image","file":"f","mime":"m"}]}]}]}""")
        readCase("a picture's bytes", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"image","file":"f","mime":"m","data":"AAAA"}]}]}""")
        readCase("nothing queued, written", """{"id":"s1","turns":[{"role":"USER","parts":[{"type":"tool_result","id":"a","name":"t","content":"c","queued":[]}],"by":""}]}""")
        readCase("a speaker", """{"id":"s1","turns":[{"role":"USER","parts":[],"by":"agent:x"}]}""")
        // Numbers.
        readCase("a quoted time", """{"id":"s1","createdAt":"5","turns":[{"role":"USER","parts":[],"at":"6"}]}""")
        readCase("a time with a point", """{"id":"s1","createdAt":5.0}""")
        readCase("a time with an exponent", """{"id":"s1","createdAt":2e3,"context":1E2}""")
        readCase("a whole cost", """{"id":"s1","usage":{"costUsd":1}}""")
        readCase("a small cost", """{"id":"s1","usage":{"costUsd":1e-7}}""")
        readCase("a large cost", """{"id":"s1","usage":{"costUsd":12345678.9}}""")
        readCase("a cost past a double", """{"id":"s1","usage":{"costUsd":1e400}}""")
        readCase("a count past an Int", """{"id":"s1","reflected":2147483648}""")
        readCase("tool input's numbers", """{"id":"s1","turns":[{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c","name":"t","input":{"a":1.50,"b":1e2,"c":-0,"d":12345678901234567890,"e":0.1E-3,"f":"1.50","g":true,"h":null}}]}]}""")
        readCase("tool input past a double", """{"id":"s1","turns":[{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c","name":"t","input":{"a":1e400}}]}]}""")
        readCase("tool input with a key twice", """{"id":"s1","turns":[{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c","name":"t","input":{"a":1,"b":2,"a":3}}]}]}""")
        readCase("a role of another case", """{"id":"s1","turns":[{"role":"user","parts":[]}]}""")
        readCase("a verdict no build has", """{"id":"s1","checks":[{"turn":1,"claims":[{"claim":"c","verdict":"MAYBE"}]}]}""")
        readCase("no id", """{"title":"x"}""")
        readCase("not an object", """[]""")
        readCase("unquoted keys", """{id:"s1"}""")
        readCase("not JSON", """{"id":"s1",""")
        ParityStir.documents("sessions", texts).forEachIndexed { i, t -> readCase("shaken ${i + 1}", t) }
        readCase("text in other scripts", """{"id":"s1","title":"\u00e9\u4e2d\ud83d\ude00","turns":[{"role":"USER","parts":[{"type":"text","text":"\u2026\u00a0\u2028"}]}]}""")

        // Every property of the whole moved to another value, to a wrong type, to null and out.
        val root = Json.parseToJsonElement(fullText)
        val trails = mutableListOf<List<Step>>().also { paths(root, emptyList(), it) }.drop(1)
        for (trail in trails) {
            val at = trail.fold(root) { e, s -> if (s is Step.Key) e.jsonObject.getValue(s.name) else (e as JsonArray)[(s as Step.Index).at] }
            fun sweep(how: String, with: JsonElement?) {
                val text = place(root, trail, with).toString()
                cases += ParityCase("${label(trail)} $how", buildJsonObject { put("op", "hash"); put("text", text) }, hashed(text))
            }
            another(at)?.let { sweep("another", it) }
            sweep("wrong", wrong(at))
            if (at !is JsonNull) sweep("null", JsonNull)
            if (trail.last() is Step.Key) sweep("out", null)
        }

        // What a conversation's turns say.
        val sessions = listOf(
            "everything set" to fullText,
            "summarised" to sessionJson.encodeToString(AiSession.serializer(), full.copy(clearedBefore = 0)),
            "carried, none summarised" to sessionJson.encodeToString(AiSession.serializer(), full.copy(summarized = 0, clearedBefore = 0, title = "")),
            "not carried, none summarised" to sessionJson.encodeToString(AiSession.serializer(), full.copy(summarized = 0, carriedFrom = null)),
            "a blank summary" to sessionJson.encodeToString(AiSession.serializer(), full.copy(summary = " \n", clearedBefore = 4)),
            "summarised past the end" to sessionJson.encodeToString(AiSession.serializer(), full.copy(summarized = 9, clearedBefore = 9)),
            "cleared, long results" to sessionJson.encodeToString(AiSession.serializer(), full.copy(
                summary = "", clearedBefore = 3,
                turns = full.turns + ChatTurn(Role.USER, listOf(Part.ToolResult("c2", "t", "y".repeat(450) + "z".repeat(450)), Part.Text("Made-up after.")), at = 8) +
                    ChatTurn(Role.USER, listOf(Part.ToolResult("c3", "t", "w".repeat(201))), at = 9),
            )),
            "cleared past long results" to sessionJson.encodeToString(AiSession.serializer(), full.copy(
                summary = "", clearedBefore = 6,
                turns = full.turns + ChatTurn(Role.USER, listOf(Part.ToolResult("c2", "t", "y".repeat(450) + "z".repeat(450)), Part.Text("Made-up after.")), at = 8) +
                    ChatTurn(Role.USER, listOf(Part.ToolResult("c3", "t", "w".repeat(201))), at = 9),
            )),
            "cleared through the last" to sessionJson.encodeToString(AiSession.serializer(), full.copy(
                summary = "", clearedBefore = 7,
                turns = full.turns + ChatTurn(Role.USER, listOf(Part.ToolResult("c2", "t", "y".repeat(450) + "z".repeat(450)), Part.Text("Made-up after.")), at = 8) +
                    ChatTurn(Role.USER, listOf(Part.ToolResult("c3", "t", "w".repeat(201))), at = 9),
            )),
            "a seat by its mode" to """{"id":"s9","mode" : "ai-vs-ai"}""",
            "a seat by its id" to """{"id":"seat-1","mode":"chat"}""",
            "a seat by a mode with space" to "{\"id\":\"x\",\"mode\"\t:\n\"ai-vs-ai\",\"title\":\"\\\"mode\\\": no\"}",
            "a mode word in a title" to """{"id":"x","title":"\"mode\": \"ai-vs-ai\""}""",
            "the app closed under a call" to """{"id":"x","turns":[{"role":"USER","parts":[{"type":"text","text":"Count."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"a","name":"made_up_tool","input":{}}],"at":2}]}""",
            "the app closed under a call, and was spoken to" to """{"id":"x","turns":[{"role":"USER","parts":[{"type":"text","text":"Count."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"text","text":"So."},{"type":"tool_use","id":"a","name":"made_up_tool","input":{}},{"type":"tool_use","id":"b","name":"made_up_tool","input":{}}],"at":2},{"role":"USER","parts":[{"type":"text","text":"Go on."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c","name":"made_up_tool","input":{}}],"at":2},{"role":"USER","parts":[{"type":"tool_result","id":"c","name":"made_up_tool","content":"ok"}],"at":1},{"role":"ASSISTANT","parts":[{"type":"text","text":"Done."}],"at":2}]}""",
            "half its calls answered" to """{"id":"x","turns":[{"role":"USER","parts":[{"type":"text","text":"Count."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"a","name":"made_up_tool","input":{}},{"type":"tool_use","id":"b","name":"made_up_tool","input":{}}],"at":2},{"role":"USER","parts":[{"type":"tool_result","id":"b","name":"made_up_tool","content":"ok"}],"at":1},{"role":"USER","parts":[{"type":"text","text":"Go on."}],"at":1}]}""",
            "a call's id used again" to """{"id":"x","turns":[{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"a","name":"made_up_tool","input":{}}],"at":2},{"role":"USER","parts":[{"type":"text","text":"Go on."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"a","name":"made_up_tool","input":{}}],"at":2},{"role":"USER","parts":[{"type":"tool_result","id":"a","name":"made_up_tool","content":"ok"}],"at":1}]}""",
            "the app closed under a call, summarised since" to """{"id":"x","summary":"Made-up.","summarized":2,"turns":[{"role":"USER","parts":[{"type":"text","text":"Count."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"text","text":"So."}],"at":2},{"role":"USER","parts":[{"type":"text","text":"Again."}],"at":1},{"role":"ASSISTANT","parts":[{"type":"tool_use","id":"a","name":"made_up_tool","input":{}}],"at":2},{"role":"USER","parts":[{"type":"text","text":"Go on."}],"at":1}]}""",
            "an untitled picture" to """{"id":"x","turns":[{"role":"USER","parts":[{"type":"image","file":"f","mime":"m"},{"type":"text","text":"  "}]}]}""",
            "an untitled long line" to """{"id":"x","turns":[{"role":"USER","parts":[{"type":"tool_result","id":"a","name":"t","content":"c"}]},{"role":"USER","parts":[{"type":"text","text":"   ${"Made-up ".repeat(12)}\nsecond line"}]}]}""",
            "untitled, a carriage return" to """{"id":"x","turns":[{"role":"USER","parts":[{"type":"text","text":"first\r\nsecond"}]}]}""",
            "untitled, nothing said" to """{"id":"x","turns":[{"role":"ASSISTANT","parts":[{"type":"text","text":"hello"}]}]}""",
            "a writing deck mode" to """{"id":"x","mode":"write","deckId":"d1"}""",
            "a deck mode with no deck" to """{"id":"x","mode":"seminar"}""",
            "a chat about a deck" to """{"id":"x","mode":"chat","deckId":"d1"}""",
            "reflected past the end" to """{"id":"x","reflected":40,"turns":[{"role":"USER","parts":[]}]}""",
        )
        for ((name, text) in sessions) {
            val s = read(text)!!
            cases += ParityCase(
                "views: $name",
                buildJsonObject { put("op", "views"); put("text", text) },
                buildJsonObject {
                    put("pinsGuide", s.pinsGuide)
                    put("unreflected", s.unreflected)
                    put("title", s.titled().title)
                    put("readableByAi", AiSession.readableByAi(s))
                    put("isSeatText", AiSession.isSeatText(text))
                    put("sent", turnsText(s.sent))
                    put("turns", JsonArray(s.turns.map { t ->
                        buildJsonObject {
                            put("text", t.text)
                            put("personWords", strs(t.personWords))
                            put("personText", t.personText)
                            put("hasQueued", t.hasQueued)
                            put("isToolResults", t.isToolResults)
                            put("images", t.images.size)
                            put("toolUses", strs(t.toolUses.map { it.id }))
                            put("sent", strs(t.toolResults.map { it.sent }))
                        }
                    }))
                },
            )
        }

        // The person's words in a turn, one by one.
        val turns = listOf(
            "words" to ChatTurn(Role.USER, listOf(Part.Text("Made-up."), Part.Context("page"), Part.Text("  "), Part.Text("More."))),
            "Claude's words" to ChatTurn(Role.USER, listOf(Part.Text(OperatorWords.led("brief")), Part.Text("mine"))),
            "a speaker's" to ChatTurn(Role.USER, listOf(Part.Text("theirs")), by = "agent:a"),
            "queued through stdin" to QueuedWords.turn(listOf(Queued("first"), Queued(" "), Queued("third")), at = 3),
            "the lead alone" to ChatTurn(Role.USER, listOf(Part.Text(QueuedWords.LEAD))),
            "Ai's" to ChatTurn(Role.ASSISTANT, listOf(Part.Text("answer"), Part.Text(QueuedWords.LEAD + "x"))),
            "results with queued words" to ChatTurn(Role.USER, listOf(Part.ToolResult("a", "t", "c", queued = listOf("q1", "")), Part.ToolResult("b", "t", "d"))),
            "results and a picture" to ChatTurn(Role.USER, listOf(Part.ToolResult("a", "t", "c"), Part.Image("f", "m"))),
            "no parts" to ChatTurn(Role.USER, emptyList()),
            "an empty queue on a result" to ChatTurn(Role.USER, listOf(Part.ToolResult("a", "t", "c", queued = emptyList()))),
            "a lead with spaces" to ChatTurn(Role.USER, listOf(Part.Text(" " + OperatorWords.LEAD + "x"), Part.Text(QueuedWords.LEAD.trim() + "y"))),
        )
        for ((name, t) in turns) {
            cases += ParityCase(
                "turn: $name",
                buildJsonObject { put("op", "turn"); put("turn", turnText(t)) },
                buildJsonObject {
                    put("text", t.text)
                    put("personWords", strs(t.personWords))
                    put("personText", t.personText)
                    put("hasQueued", t.hasQueued)
                    put("isToolResults", t.isToolResults)
                    put("queuedOf", JsonArray(t.parts.map { p -> QueuedWords.of(p)?.let(::JsonPrimitive) ?: JsonNull }))
                    put("written", turnText(t))
                },
            )
        }

        // What stands under a question the app ended before it was answered.
        val asks = ChatTurn(Role.USER, listOf(Part.Text("How do I open?")), at = 100)
        val calls = ChatTurn(Role.ASSISTANT, listOf(Part.Text("I look."), Part.ToolUse("a", "t", JsonObject(emptyMap()))), at = 110)
        val got = ChatTurn(Role.USER, listOf(Part.ToolResult("a", "t", "c")), at = 120)
        val says = ChatTurn(Role.ASSISTANT, listOf(Part.Text("Like this.")), at = 130)
        fun stopped(running: Boolean, stopped: Boolean) =
            ChatTurn(Role.USER, listOf(AgentLoop.unanswered(Part.ToolUse("a", "t", JsonObject(emptyMap())), null, running, stopped)), at = 120)
        val ways = listOf(
            "nothing" to emptyList(),
            "a question" to listOf(asks),
            "a picture alone" to listOf(ChatTurn(Role.USER, listOf(Part.Image("f", "m")), at = 100)),
            "a second question" to listOf(asks, calls, got, says, asks.copy(at = 140)),
            "calls nobody ran" to listOf(asks, calls),
            "results nobody read" to listOf(asks, calls, got),
            "results with queued words" to listOf(asks, calls, ChatTurn(Role.USER, listOf(Part.ToolResult("a", "t", "c", queued = listOf("And?"))), at = 120)),
            "a call the answer ended before" to listOf(asks, calls, stopped(running = false, stopped = false)),
            "a call the person stopped" to listOf(asks, calls, stopped(running = false, stopped = true)),
            "a call the person stopped as it ran" to listOf(asks, calls, stopped(running = true, stopped = true)),
            "a call that broke off as it ran" to listOf(asks, calls, stopped(running = true, stopped = false)),
            "results with no time" to listOf(asks, calls, got.copy(at = 0)),
            "an answer" to listOf(asks, calls, got, says),
            "an answer of no words" to listOf(asks, ChatTurn(Role.ASSISTANT, emptyList(), at = 110)),
            "words of another's" to listOf(asks, says, asks.copy(by = "agent:a", at = 140)),
            "steps for another" to listOf(asks.copy(by = "agent:a"), calls, got),
            // Its words are nobody's already; its picture alone would make it the person's question.
            "a picture of another's" to listOf(ChatTurn(Role.USER, listOf(Part.Image("images/s1/b.png", "image/png", 64, 48)), at = 100, by = "schedule")),
            "Claude's, led" to listOf(ChatTurn(Role.USER, listOf(Part.Text(OperatorWords.led("brief"))), at = 100)),
            "context alone after an answer" to listOf(asks, says, ChatTurn(Role.USER, listOf(Part.Context("Correct it.")), at = 140)),
            "an answer first" to listOf(says),
        )
        for ((name, t) in ways) for (opened in listOf(0L, 100L, 101L, 115L, 120L, 125L, 1_000L)) cases += unanswered("$name, opened at $opened", t, AiSession.MODE_CHAT, opened)
        for (mode in listOf("tune", "study", "principles", "profile", "refactor", "write", "present", "restyle", "duel", "world", "shootout", "rubric", "effects", "course", "sleep", "ai-vs-ai", "agent", "swarm", "keeper", "planner", "seminar", "other", "")) {
            cases += unanswered("a question in $mode", listOf(asks), mode, 1_000)
        }

        // Whether another device wrote it last, by what sync agreed.
        val at = "ai/sessions/s.json"
        fun agreed(v: Version?) = SyncState("d-here", if (v == null) emptyMap() else mapOf(at to v, "ai/sessions/other.json" to Version("h", 9_000, "d-there")))
        val versions = listOf(
            "none" to null, "this one's" to Version("h", 5_000, "d-here"), "another's" to Version("h", 5_000, "d-there"),
            "nobody's" to Version("h", 5_000), "another's, deleted" to Version("", 5_000, "d-there", deleted = true),
        )
        for ((name, v) in versions) for (changed in listOf(0L, 5_000L, 7_000L, 7_001L)) {
            val state = agreed(v)
            cases += ParityCase(
                "elsewhere: $name, changed at $changed",
                buildJsonObject { put("op", "elsewhere"); put("agreed", Sync.json.encodeToString(SyncState.serializer(), state)); put("path", at); put("changed", changed) },
                JsonPrimitive(Unanswered.elsewhere(state, at, changed)),
            )
        }

        // Queued words, Claude's words, a turn made, and usage summed.
        val results = listOf(Part.ToolResult("a", "t", "one"), Part.ToolResult("b", "t", "two", queued = listOf("old")))
        listOf(emptyList(), listOf(Queued("first")), listOf(Queued("first"), Queued("second\nline"))).forEachIndexed { i, q ->
            cases += ParityCase(
                "queued ${i + 1}",
                buildJsonObject { put("op", "queued"); put("words", strs(q.map { it.text })) },
                buildJsonObject {
                    put("appended", QueuedWords.appended("content", q.map { it.text }))
                    put("onResults", turnText(ChatTurn(Role.USER, QueuedWords.onResults(results, q))))
                    put("onNoResults", QueuedWords.onResults(emptyList(), q).size)
                    put("turn", turnText(QueuedWords.turn(q, at = 9)))
                    put("line", QueuedWords.line(q))
                },
            )
        }
        listOf("words", OperatorWords.LEAD + "words", "", " " + OperatorWords.LEAD).forEachIndexed { i, w ->
            cases += ParityCase(
                "operator words ${i + 1}",
                buildJsonObject { put("op", "operator"); put("words", w) },
                buildJsonObject { put("led", OperatorWords.led(w)); put("isLed", OperatorWords.isLed(w)) },
            )
        }
        // Turns made as the app makes them: the person's message, with the page and pictures, and Ai's answer.
        val made = listOf(
            Triple("words", "Made-up.", null as String?) to emptyList<Part.Image>(),
            Triple("words and a page", "Made-up.", "page") to emptyList(),
            Triple("a blank page", "Made-up.", " ") to emptyList(),
            Triple("a picture alone", "  ", "page") to listOf(Part.Image("f", "m", 1, 2)),
            Triple("nothing", "", null) to emptyList(),
            Triple("a picture and words", "x", null) to listOf(Part.Image("f", "m"), Part.Image("g", "n")),
        )
        made.forEachIndexed { i, (what, images) ->
            val (name, text, context) = what
            cases += ParityCase(
                "made: $name",
                buildJsonObject {
                    put("op", "made")
                    put("text", text)
                    put("context", context?.let(::JsonPrimitive) ?: JsonNull)
                    put("at", i + 1)
                    put("images", buildJsonArray { images.forEach { add(buildJsonObject { put("file", it.file); put("mime", it.mime); put("width", it.width); put("height", it.height) }) } })
                },
                buildJsonObject {
                    put("written", turnText(ChatTurn.user(text, context, (i + 1).toLong(), images)))
                    put("assistant", turnText(ChatTurn.assistant(text, (i + 1).toLong())))
                },
            )
        }
        val usages = listOf(
            Usage(), Usage(1, 2, 3, 4), Usage(1, 2, 3, 4, 0.5), Usage(costUsd = 0.25, advisorRead = 2), Usage(Long.MAX_VALUE, 0, 1, 0),
        )
        for ((i, a) in usages.withIndex()) for ((j, b) in usages.withIndex()) {
            val sum = a + b
            cases += ParityCase(
                "usage ${i + 1} plus ${j + 1}",
                buildJsonObject {
                    put("op", "usage")
                    put("a", sessionJson.encodeToString(Usage.serializer(), a))
                    put("b", sessionJson.encodeToString(Usage.serializer(), b))
                },
                buildJsonObject {
                    put("sum", sessionJson.encodeToString(Usage.serializer(), sum))
                    put("read", sum.read)
                    put("window", sum.window)
                },
            )
        }
        cases += ParityCase(
            "the constants",
            buildJsonObject { put("op", "constants") },
            buildJsonObject {
                put("modes", JsonArray(listOf(
                    AiSession.MODE_CHAT, AiSession.MODE_TUNE, AiSession.MODE_STUDY, AiSession.MODE_PRINCIPLES, AiSession.MODE_PROFILE,
                    AiSession.MODE_REFACTOR, AiSession.MODE_WRITE, AiSession.MODE_PRESENT, AiSession.MODE_RESTYLE, AiSession.MODE_DUEL,
                    AiSession.MODE_WORLD, AiSession.MODE_SHOOTOUT, AiSession.MODE_RUBRIC, AiSession.MODE_EFFECTS, AiSession.MODE_COURSE,
                    AiSession.MODE_SLEEP, AiSession.MODE_MATCH, AiSession.MODE_AGENT, AiSession.MODE_SWARM, AiSession.MODE_KEEPER,
                    AiSession.MODE_PLANNER, AiSession.MODE_SEMINAR,
                ).map(::JsonPrimitive)))
                put("seatPrefix", AiSession.SEAT_PREFIX)
                put("cleared", AiSession.CLEARED)
                put("imageWeight", Part.Image.WEIGHT)
                put("imageMissing", Part.Image("f", "m").missing)
                put("fact", FactCheck.FACT)
                put("opinion", FactCheck.OPINION)
                put("operatorBy", OperatorWords.BY)
                put("operatorLead", OperatorWords.LEAD)
                put("queuedLead", QueuedWords.LEAD)
            },
        )
        return ParityLane("ai-session", "com.kaiharimoto.mastertool.core.ai.AiSession, ChatTurn, Part, Usage, QueuedWords, OperatorWords, Unanswered (AiFiles' Json)", cases)
    }

    // ---------------------------------------------------------------------------------------------------------------
    // ai-compaction
    // ---------------------------------------------------------------------------------------------------------------

    private fun result(id: String, content: String, queued: List<String> = emptyList()) = Part.ToolResult(id, "made_up_tool", content, queued = queued)

    /** A made-up conversation of every kind of turn, with results long and short. */
    val history: List<ChatTurn> = listOf(
        ChatTurn.user("Made-up first question.", "Made-up page.", 1),
        ChatTurn(Role.ASSISTANT, listOf(Part.Text("Looking."), Part.ToolUse("c1", "made_up_tool", obj("""{"q":"x","n":1.50}"""))), at = 2),
        ChatTurn(Role.USER, listOf(result("c1", "r".repeat(700)), result("c2", "short", listOf("Made-up queued."))), at = 3),
        ChatTurn(Role.ASSISTANT, listOf(Part.Reasoning("thinking"), Part.Text("Answer \u2026 one."), Part.Opaque("p", """[{"t":1}]""")), at = 4, reasoning = "r", extra = obj("""{"x":1}""")),
        ChatTurn(Role.USER, listOf(Part.Text(OperatorWords.led("Made-up brief."))), at = 5, by = OperatorWords.BY),
        ChatTurn(Role.USER, listOf(Part.Text("From an agent.")), at = 6, by = "agent:a1"),
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c3", "made_up_tool", obj("""{"long":"${"v".repeat(300)}"}"""), obj("""{"sig":"s"}"""), "gemini")), at = 7, reasoning = "rr", extra = obj("""{"k":"v"}""")),
        ChatTurn(Role.USER, listOf(result("c3", "q".repeat(1300)), Part.Image("f", "m")), at = 8),
        ChatTurn(Role.USER, listOf(Part.Image("g", "m"), Part.Text("Made-up second question.")), at = 9),
        ChatTurn(Role.ASSISTANT, listOf(Part.Activity("made_up_tool", "done")), at = 10),
        ChatTurn(Role.USER, listOf(result("c4", "", emptyList()).copy(summary = "Made-up summary.")), at = 11),
        ChatTurn(Role.USER, listOf(result("c5", "  ").copy(summary = "")), at = 12),
        ChatTurn(Role.USER, listOf(Part.Text("\u00e9\u4e2d".repeat(400))), at = 13),
        ChatTurn(Role.ASSISTANT, listOf(Part.Text("An answer holding a result."), result("c9", "a".repeat(800))), at = 14),
    )

    private val tools = listOf(
        ToolSpec("made_up_tool", "Made-up tool.", schema { string("q", "A query", required = true); integer("n", "A count", min = 1) }, ToolGroup.APP),
        ToolSpec("made_up_other", "Another \u2026 made up.", schema { }, ToolGroup.LOOK),
    )

    private fun compaction(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        // A tool input's number as the model wrote it ("1.50"), which a turn read from a stream keeps and a saved
        // conversation writes again ("1.5"): the history is read from that text, here and in the port.
        val historyText = turnsText(history).replace("\"n\":1.5}", "\"n\":1.50}")
        require("1.50" in historyText)
        val history = sessionJson.decodeFromString(ListSerializer(ChatTurn.serializer()), historyText)
        cases += ParityCase(
            "sizes",
            buildJsonObject {
                put("op", "sizes")
                put("turns", historyText)
                put("tools", JsonArray(tools.map { t -> buildJsonObject { put("name", t.name); put("description", t.description); put("schema", t.schema.toString()) } }))
            },
            buildJsonObject {
                put("turnSize", buildJsonArray { history.forEach { add(JsonPrimitive(Compaction.turnSize(it))) } })
                put("sizeOf", buildJsonArray { history.forEach { t -> add(buildJsonArray { t.parts.forEach { add(JsonPrimitive(Compaction.sizeOf(it))) } }) } })
                put("toolChars", Compaction.toolChars(tools))
                put("noTools", Compaction.toolChars(emptyList()))
                put("estimate", Compaction.estimate("Made-up system \u2026", history, tools))
                put("estimateBare", Compaction.estimate("", history))
                put("transcript", Compaction.transcript(history))
                put("transcriptShort", Compaction.transcript(history, 900))
            },
        )
        // Keeping 12 or 7 starts what is kept at a turn of long results.
        for (keep in listOf(0, 2, 6, 7, 12, 13, 20)) for (max in listOf(0, 4, 30, 200, 600, 1300)) {
            cases += ParityCase(
                "prune keeping $keep at $max",
                buildJsonObject { put("op", "prune"); put("turns", historyText); put("keep", keep); put("max", max) },
                buildJsonObject {
                    val pruned = Compaction.prune(history, keep, max)
                    put("turns", turnsText(pruned))
                    put("same", pruned == history)
                },
            )
        }
        for (keepTokens in listOf(0, 10, 200, 400, 1000, 100000)) for (from in listOf(0, 3, 8, 12)) {
            cases += ParityCase(
                "cut at $keepTokens tokens from $from",
                buildJsonObject { put("op", "cutAt"); put("turns", historyText); put("keepTokens", keepTokens); put("from", from) },
                buildJsonObject { put("at", Compaction.cutAt(history, keepTokens, from)?.let(::JsonPrimitive) ?: JsonNull) },
            )
        }
        // A piece's size is its lines' lengths and a break each: the first two, three and five turns' exactly, and one short.
        val exactly = listOf(2, 3, 5).map { k -> Compaction.transcript(history.take(k), Int.MAX_VALUE).length + 1 }
        for (max in listOf(0, 50, 400, 1000, 60000) + exactly + exactly.map { it - 1 }) {
            cases += ParityCase(
                "chunks of $max",
                buildJsonObject { put("op", "chunks"); put("turns", historyText); put("max", max) },
                buildJsonObject { put("sizes", buildJsonArray { Compaction.chunks(history, max).forEach { c -> add(JsonPrimitive(c.size)) } }) },
            )
        }
        val texts = listOf("", "short", "a".repeat(10), "\u00e9\u4e2d\u2026".repeat(7), "0123456789".repeat(3))
        for ((i, t) in texts.withIndex()) for (max in listOf(0, 1, 3, 4, 7, 10, 30)) {
            cases += ParityCase(
                "cut ${i + 1} to $max",
                buildJsonObject { put("op", "cut"); put("text", t); put("max", max) },
                buildJsonObject { put("cut", Compaction.cut(t, max)) },
            )
        }
        listOf(
            "Context length exceeded", "context window is full", "This model's maximum context length is 8192 tokens",
            "prompt is too long: 210000 tokens", "Too many tokens", "Input is too long", "context", "length", "Rate limited",
            "CONTEXT TOO LONG", "the maximum context", "", "c\u00d3ntext length", "context_length_exceeded", "context limit exceeded",
        ).forEachIndexed { i, m ->
            cases += ParityCase(
                "overflowed ${i + 1}",
                buildJsonObject { put("op", "overflowed"); put("message", m) },
                buildJsonObject { put("overflowed", Compaction.overflowed(m)) },
            )
        }
        cases += ParityCase(
            "the summary's ask",
            buildJsonObject { put("op", "constants") },
            buildJsonObject {
                put("ask", Compaction.SUMMARY_ASK)
                put("charsPerToken", Compaction.CHARS_PER_TOKEN)
                put("summarizeAt", ParityJson.double(Compaction.SUMMARIZE_AT))
                put("pruned", Compaction.PRUNED)
                put("resultCap", Compaction.RESULT_CAP)
                put("transcriptMax", Compaction.TRANSCRIPT_MAX)
                put("transcriptResult", Compaction.TRANSCRIPT_RESULT)
            },
        )
        return ParityLane("ai-compaction", "com.kaiharimoto.mastertool.core.ai.Compaction", cases)
    }
}
