package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.Withheld
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiEndpoint
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiStream
import com.kaiharimoto.mastertool.core.ai.wire.ProviderTrouble
import com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire
import com.kaiharimoto.mastertool.core.ai.wire.ThinkSplitter
import com.kaiharimoto.mastertool.core.ai.wire.NoList
import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import com.kaiharimoto.mastertool.core.ai.wire.WireDialect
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
 * R6.1a, `ai-wire`: the app's conversation on an OpenAI-compatible wire, apart from HTTP. A request's body for every kind
 * of turn and part, each dialect's own fields sent back to it alone; a stream read line by line into events and a
 * finished turn, with every edge where its reading holds, lets go or throws; the `<think>` splitter; and the
 * dialects, Claude models, model lists, error words and unreachable services in words.
 *
 * Every endpoint, model and message is made up, except the model ids `AnthropicModels` lists itself (its default and the
 * models with server-side fallbacks), which are Kotlin's own fixed list, and the hosts `WireDialect` knows.
 */
internal object ParityAiWire {
    fun lanes(): List<ParityLane> = listOf(wire())

    private val sessionJson = ParityAiSession.sessionJson

    private fun turnsText(ts: List<ChatTurn>): String = ParityAiSession.turnsText(ts)

    private fun opt(s: String?): JsonElement = s?.let(::JsonPrimitive) ?: JsonNull

    private fun obj(text: String): JsonObject = Json.parseToJsonElement(text).jsonObject

    /** A backend event, as the lane writes it. */
    fun eventJson(e: BackendEvent): JsonObject = buildJsonObject {
        when (e) {
            is BackendEvent.TextDelta -> { put("k", "TextDelta"); put("text", e.text) }
            is BackendEvent.ReasoningDelta -> { put("k", "ReasoningDelta"); put("text", e.text) }
            is BackendEvent.ToolSeen -> { put("k", "ToolSeen"); put("name", e.name); put("summary", e.summary) }
            is BackendEvent.Status -> { put("k", "Status"); put("text", e.text) }
            is BackendEvent.Session -> { put("k", "Session"); put("id", e.id) }
            is BackendEvent.Finished -> {
                put("k", "Finished")
                put("stop", e.stop.name)
                put("turn", e.turn?.let { JsonPrimitive(ParityAiSession.turnText(it)) } ?: JsonNull)
                put("usage", e.usage?.let { JsonPrimitive(sessionJson.encodeToString(Usage.serializer(), it)) } ?: JsonNull)
                put("text", e.text)
                put("served", e.served)
            }
            is BackendEvent.Spent, is BackendEvent.Lost -> {
                put("k", e::class.simpleName)
                put("usage", e.paid?.let { JsonPrimitive(sessionJson.encodeToString(Usage.serializer(), it)) } ?: JsonNull)
                if (e is BackendEvent.Lost) put("whole", e.whole)
            }
            is BackendEvent.AsksToWait, is BackendEvent.Taken -> error("no provider's stream says it")
            is BackendEvent.Delivered -> { put("k", "Delivered"); put("turn", ParityAiSession.turnText(e.turn)) }
            is BackendEvent.Failed -> { put("k", "Failed"); put("message", e.message); put("auth", e.auth); put("retryable", e.retryable) }
        }
    }

    // ---- faults, named for what Unreachable reads in a class's name ------------------------------------------------

    private class MadeUpIOException(m: String?, c: Throwable?) : Exception(m, c)
    private class MadeUpsocketFault(m: String?, c: Throwable?) : Exception(m, c)
    private class MadeUpTimeoutFault(m: String?, c: Throwable?) : Exception(m, c)
    private class MadeUpConnectFault(m: String?, c: Throwable?) : Exception(m, c)
    private class MadeUpEofFault(m: String?, c: Throwable?) : Exception(m, c)
    private class MadeUpSslFault(m: String?, c: Throwable?) : Exception(m, c)
    private class MadeUpFault(m: String?, c: Throwable?) : Exception(m, c)

    /** A chain of faults, the outermost first: each `[kind, message]`, a kind of null for a class with no name. */
    private fun fault(chain: List<Pair<String?, String?>>): Throwable {
        var cause: Throwable? = null
        for ((kind, message) in chain.reversed()) {
            val c = cause
            cause = when (kind) {
                "MadeUpIOException" -> MadeUpIOException(message, c)
                "MadeUpsocketFault" -> MadeUpsocketFault(message, c)
                "MadeUpTimeoutFault" -> MadeUpTimeoutFault(message, c)
                "MadeUpConnectFault" -> MadeUpConnectFault(message, c)
                "MadeUpEofFault" -> MadeUpEofFault(message, c)
                "MadeUpSslFault" -> MadeUpSslFault(message, c)
                "MadeUpFault" -> MadeUpFault(message, c)
                "IllegalStateException" -> IllegalStateException(message, c)
                null -> object : Exception(message, c) {}
                else -> error("no kind $kind")
            }
        }
        return cause!!
    }

    private fun chainJson(chain: List<Pair<String?, String?>>): JsonArray =
        JsonArray(chain.map { (k, m) -> buildJsonObject { put("kind", opt(k)); put("message", opt(m)) } })

    // ---- requests ----------------------------------------------------------------------------------------------------

    /** A history as text, each tool input's numbers as a model wrote them. */
    private val callTurns = """[
        {"role":"USER","parts":[{"type":"context","text":"Made-up page."},{"type":"text","text":"Made-up question."}],"at":1},
        {"role":"ASSISTANT","parts":[{"type":"reasoning","text":"thought"},{"type":"text","text":"Looking."},
            {"type":"tool_use","id":"c1","name":"made_up_tool","input":{"q":"x","n":1.50,"e":1e2,"big":12345678901234567890,"neg":-0,"s":"\u00e9"}},
            {"type":"tool_use","id":"c2","name":"made_up_tool","input":{},"extra":{"thought_signature":"sig","index":9,"id":"no"},"extraFrom":"gemini"},
            {"type":"tool_use","id":"c3","name":"made_up_tool","input":{"a":[1,{"b":null}]},"extra":{"x":1},"extraFrom":"deepseek"}],
         "at":2,"wireFrom":"gemini","reasoning":"r","extra":{"thought":"t","role":"no","content":"no","nested":{"a":1}}},
        {"role":"USER","parts":[{"type":"tool_result","id":"c1","name":"made_up_tool","content":"one"},
            {"type":"tool_result","id":"c2","name":"made_up_tool","content":"two","isError":true,"queued":["Made-up queued.","More."]},
            {"type":"tool_result","id":"c3","name":"made_up_tool","content":"three","queued":[]}],"at":3},
        {"role":"ASSISTANT","parts":[{"type":"reasoning","text":"only thought"}],"at":4},
        {"role":"ASSISTANT","parts":[{"type":"text","text":""},{"type":"activity","name":"t","summary":"s"}],"at":5},
        {"role":"ASSISTANT","parts":[{"type":"text","text":"From DeepSeek."},{"type":"opaque","provider":"p","json":"[]"}],"at":6,"wireFrom":"deepseek","reasoning":"its own"},
        {"role":"ASSISTANT","parts":[{"type":"text","text":"Unsaid reasoning."}],"at":7,"wireFrom":"deepseek","extra":{"x":1}},
        {"role":"USER","parts":[{"type":"image","file":"a.png","mime":"image/png"},{"type":"text","text":"With a picture."},{"type":"image","file":"b.png","mime":"image/jpeg"}],"at":8},
        {"role":"USER","parts":[{"type":"image","file":"c.png","mime":"image/png"}],"at":9},
        {"role":"USER","parts":[{"type":"text","text":"Two"},{"type":"text","text":"words"},{"type":"tool_result","id":"c9","name":"t","content":"late"}],"at":10},
        {"role":"USER","parts":[],"at":11},
        {"role":"ASSISTANT","parts":[{"type":"tool_use","id":"c4","name":"made_up_tool","input":{"q":"y"}}],"at":12},
        {"role":"USER","parts":[{"type":"tool_result","id":"c4","name":"made_up_tool","content":"four"}],"at":13}
    ]"""

    private val tool = ToolSpec("made_up_tool", "A made-up tool.", schema { string("q", "Q", required = true); integer("n", "N", min = 0) }, ToolGroup.APP)

    private fun bodyCase(
        cases: MutableList<ParityCase>,
        name: String,
        baseUrl: String,
        history: String = callTurns,
        system: String = "Made-up instructions.",
        tools: List<ToolSpec> = listOf(tool),
        effort: String = "",
        sendsEffort: Boolean = false,
        streamUsage: Boolean = true,
        pictures: Map<String, String> = emptyMap(),
    ) {
        val turns = sessionJson.decodeFromString(ListSerializer(ChatTurn.serializer()), history).map { t ->
            t.copy(parts = t.parts.map { p -> if (p is Part.Image && p.file in pictures) p.copy(data = pictures.getValue(p.file)) else p })
        }
        val request = TurnRequest(system, turns, tools, model = "model-a", effort = effort)
        val endpoint = OpenAiEndpoint(baseUrl, sendsEffort = sendsEffort, streamUsage = streamUsage)
        cases += ParityCase(
            "body: $name",
            buildJsonObject {
                put("op", "body")
                put("baseUrl", baseUrl)
                put("history", history)
                put("system", system)
                put("tools", JsonArray(tools.map { t -> buildJsonObject { put("name", t.name); put("description", t.description); put("schema", t.schema.toString()) } }))
                put("effort", effort)
                put("sendsEffort", sendsEffort)
                put("streamUsage", streamUsage)
                put("pictures", JsonObject(pictures.mapValues { JsonPrimitive(it.value) }))
            },
            buildJsonObject {
                put("dialect", endpoint.dialect)
                put("body", OpenAiWire.body(request, endpoint).toString())
            },
        )
    }

    // ---- streams -----------------------------------------------------------------------------------------------------

    private fun streamCase(cases: MutableList<ParityCase>, name: String, dialect: String, lines: List<String>, at: Long = 77) {
        var ids = 0
        val stream = OpenAiStream(newId = { "made-up-id-" + (++ids) }, dialect = dialect)
        val read = JsonArray(lines.map { l ->
            runCatching { JsonArray(stream.line(l).map(::eventJson)) }.getOrElse { buildJsonObject { put("throws", true) } }
        })
        cases += ParityCase(
            "stream: $name",
            buildJsonObject { put("op", "stream"); put("dialect", dialect); put("lines", JsonArray(lines.map(::JsonPrimitive))); put("at", at) },
            buildJsonObject { put("lines", read); put("finish", eventJson(stream.finish(at))); put("done", stream.done); put("lost", stream.soFar.lost()?.let(::eventJson) ?: JsonNull) },
        )
    }

    private fun d(json: String) = "data: $json".also { if (json.length < 1000) chunks += json }

    /** Every piece of a stream written here, for the shaken ones. */
    private val chunks = LinkedHashSet<String>()

    private fun wire(): ParityLane {
        val cases = mutableListOf<ParityCase>()

        // Bodies, dialect by dialect.
        bodyCase(cases, "a plain endpoint", "https://api.made-up.example/v1")
        bodyCase(cases, "DeepSeek with tools", "https://api.deepseek.com/v1")
        bodyCase(cases, "DeepSeek without tools", "https://api.deepseek.com", tools = emptyList())
        bodyCase(cases, "Gemini", "https://generativelanguage.googleapis.com/v1beta/openai")
        bodyCase(cases, "Grok", "https://api.x.ai/v1", effort = "high", sendsEffort = true)
        bodyCase(cases, "effort sent", "https://api.made-up.example/v1", effort = "low", sendsEffort = true, streamUsage = false)
        bodyCase(cases, "a blank effort", "https://api.made-up.example/v1", effort = "  ", sendsEffort = true)
        bodyCase(cases, "no instructions, no tools", "https://api.made-up.example/v1", system = " \n", tools = emptyList())
        bodyCase(cases, "pictures read", "https://api.made-up.example/v1", pictures = mapOf("a.png" to "AAAA", "c.png" to "BBBB"))
        bodyCase(cases, "two tools", "https://api.made-up.example/v1", tools = listOf(tool, ToolSpec("made_up_other", "Other \u2026 tool.", schema { }, ToolGroup.LOOK)))

        // Streams.
        val plain = listOf(
            ": a comment", "", d("""{"model":"model-a","choices":[{"delta":{"role":"assistant","content":"Made-"}}]}"""),
            d("""{"choices":[{"delta":{"content":"up."},"finish_reason":null}]}"""), "",
            d("""{"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":120,"completion_tokens":7,"prompt_tokens_details":{"cached_tokens":100}}}"""),
            "data: [DONE]",
        )
        streamCase(cases, "words", "", plain)
        streamCase(cases, "cut at the length limit", "", listOf(d("""{"choices":[{"delta":{"content":"Half"},"finish_reason":"length"}]}""")))
        streamCase(cases, "filtered", "", listOf(d("""{"choices":[{"delta":{"content":""},"finish_reason":"content_filter"}]}""")))
        streamCase(
            cases, "calls in pieces", "",
            listOf(
                d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-1","type":"function","function":{"name":"made_","arguments":"{\"q\":"}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"up_tool","arguments":"\"x\",\"n\":1.50}"}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":1,"function":{"name":"second","arguments":{"a":1}}},{"function":{"name":"third","arguments":"not json"}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":5,"id":"  ","function":{"arguments":"{}"}},{"index":"2","function":{"name":"","arguments":null}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":3,"function":{"name":"fourth","arguments":"[1,2]"}},{"index":4,"function":{"name":"fifth","arguments":" "}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":6,"function":{"name":"sixth","arguments":"${"y".repeat(2100)}"}}]}}]}"""),
                d("""{"choices":[{"finish_reason":"tool_calls","delta":{}}]}"""),
            ),
        )
        streamCase(
            cases, "DeepSeek's reasoning kept", WireDialect.DEEPSEEK,
            listOf(
                d("""{"choices":[{"delta":{"reasoning_content":"First "}}]}"""),
                d("""{"choices":[{"delta":{"reasoning_content":"thought.","content":"Answer."}}]}"""),
                d("""{"choices":[{"delta":{"reasoning":"not kept"}}]}"""),
                d("""{"choices":[{"delta":{"reasoning_content":null,"reasoning":"also"}}]}"""),
            ),
        )
        streamCase(cases, "DeepSeek with nothing of its own", WireDialect.DEEPSEEK, listOf(d("""{"choices":[{"delta":{"content":"Plain."}}]}""")))
        streamCase(cases, "reasoning elsewhere, not kept", "", listOf(d("""{"choices":[{"delta":{"reasoning_content":"thought","content":"x"}}]}""")))
        streamCase(
            cases, "Gemini's own keys", WireDialect.GEMINI,
            listOf(
                d("""{"choices":[{"delta":{"role":"assistant","content":"Hi","extra_content":{"google":{"a":1}}}}]}"""),
                d("""{"choices":[{"delta":{"extra_content":{"google":{"b":2}},"more":[1]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"g1","type":"function","extra_content":{"google":{"thought_signature":"s1"}},"function":{"name":"made_up_tool","arguments":"{}"}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"extra_content":{"google":{"more":"s2"}}}]}}]}"""),
            ),
        )
        streamCase(
            cases, "Gemini, a call without keys", WireDialect.GEMINI,
            listOf(d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"made_up_tool","arguments":"{}"}}]}}]}""")),
        )
        streamCase(
            cases, "thinking inline, cut across deltas", "",
            listOf(
                d("""{"choices":[{"delta":{"content":"Before <th"}}]}"""),
                d("""{"choices":[{"delta":{"content":"ink>inside</thi"}}]}"""),
                d("""{"choices":[{"delta":{"content":"nk>after <"}}]}"""),
            ),
        )
        streamCase(cases, "thinking left open", "", listOf(d("""{"choices":[{"delta":{"content":"<think>never closed <"}}]}""")))
        streamCase(cases, "a tag's start left at the end", "", listOf(d("""{"choices":[{"delta":{"content":"words <thi"}}]}""")))
        streamCase(
            cases, "one event over several lines", "",
            listOf("data: {\"choices\":[{\"delta\":", "data: {\"content\":\"joined\"}}]}", "", d("""{"choices":[{"delta":{"content":" again"}}]}""")),
        )
        streamCase(
            cases, "a stray line, then a whole one", "",
            listOf("data: {\"broken\":", d("""{"choices":[{"delta":{"content":"whole"}}]}"""), "data: {\"x\":", "", "data: {\"y\":", "data:", d("""{"model":"model-b"}""")),
        )
        streamCase(cases, "an event that never closes", "", listOf("data: {\"a\":", "data: 1", "data: }"))
        streamCase(cases, "an event let go at a blank line", "", listOf("data: {\"model\":\"model-x\",", "", "data: \"choices\":[]}"))
        // Whole, though nothing was said: who answered and what it used are told all the same.
        streamCase(cases, "an event let go at a blank line, then a last word", "", listOf("data: {\"model\":\"model-x\",", "", "data: \"choices\":[]}", "", "data: [DONE]"))
        streamCase(cases, "a blank model, then a last word", "", listOf(d("""{"usage":{"prompt_tokens":"50"},"model":"model-y"}"""), d("""{"usage":{"completion_tokens":1.5},"model":"  "}"""), "data: [DONE]"))
        streamCase(cases, "not an object", "", listOf("data: [1,2]", "", "data: \"text\"", "", "event: ping", "data:[DONE]", "  data: {\"choices\":[{\"message\":{\"content\":\"via message\"}}]}  "))
        streamCase(cases, "an error", "", listOf(d("""{"choices":[{"delta":{"content":"partial"}}]}"""), d("""{"error":{"message":"Made-up overload.","type":"x"}}""")))
        streamCase(cases, "an error with no message", "", listOf(d("""{"error":{"code":500}}""")))
        streamCase(cases, "an error that is null", "", listOf(d("""{"error":null}""")))
        streamCase(cases, "an error as words", "", listOf(d("""{"error":"Made-up words."}""")))
        streamCase(cases, "an error whose message is null", "", listOf(d("""{"error":{"message":null}}""")))
        streamCase(cases, "an error whose message is a list", "", listOf(d("""{"error":{"message":[1]}}"""), d("""{"choices":[{"delta":{"content":"after"}}]}""")))
        streamCase(cases, "a usage count that is an object", "", listOf(d("""{"usage":{"prompt_tokens":{"x":1}}}"""), d("""{"choices":[{"delta":{"content":"after"}}]}""")))
        streamCase(
            cases, "usage in odd shapes", "",
            listOf(d("""{"usage":{"prompt_tokens":"50","completion_tokens":2e1,"prompt_tokens_details":{"cached_tokens":null}},"model":7}"""), d("""{"usage":{"completion_tokens":1.5},"model":"  "}""")),
        )
        streamCase(
            cases, "a blank id after a real one", "",
            listOf(
                d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-9","function":{"name":"made_up_tool","arguments":"{}"}}]}}]}"""),
                d("""{"choices":[{"delta":{"tool_calls":[{"index":0,"id":" ","function":{"arguments":""}}]}}]}"""),
                d("""{"choices":[{"finish_reason":"tool_calls","delta":{}}]}"""),
            ),
        )
        streamCase(cases, "a call index that is a list", "", listOf(d("""{"choices":[{"delta":{"tool_calls":[{"index":[0],"function":{"name":"x"}}]}}]}""")))
        streamCase(
            cases, "choices in odd shapes", "",
            listOf(
                d("""{"choices":[1,{"delta":null,"message":{"content":"never"}},{"finish_reason":7,"message":{"content":"from a message","reasoning":"r"}}]}"""),
                d("""{"choices":{"delta":{"content":"not a list"}}}"""),
                d("""{"choices":[{"delta":{"content":5,"tool_calls":{"index":0}}}]}"""),
            ),
        )
        streamCase(cases, "nothing at all", "", emptyList())
        // Where an answer ends: with a last word, a reason, both, or cut off before either.
        val words = d("""{"choices":[{"delta":{"content":"Half an ans"}}]}""")
        fun bare(at: Int) = d("""{"choices":[{"delta":{"tool_calls":[{"index":$at,"id":"call-$at","function":{"name":"made_up_tool","arguments":""}}]}}]}""")
        fun over(why: String) = """data: {"choices":[{"finish_reason":"$why","delta":{}}]}"""
        for ((name, end) in listOf(
            "cut off" to emptyList(), "a last word" to listOf("data: [DONE]"), "a reason" to listOf(over("stop")), "an empty reason" to listOf(over(" ")),
            "the length" to listOf(over("length")), "the length and a last word" to listOf(over("length"), "data: [DONE]"), "withheld" to listOf(over("content_filter")),
        )) {
            streamCase(cases, "words, then $name", "", listOf(words) + end)
            streamCase(cases, "calls with nothing in them, then $name", "", listOf(bare(0), bare(1)) + end)
        }
        for (why in listOf("length", "content_filter", "tool_calls")) streamCase(cases, "a call alone, its input cut, then $why", "", listOf(bare(0).replace("\"arguments\":\"\"", "\"arguments\":\"{\\\"a\\\":\""), over(why)))
        for (why in listOf("stop", "content_filter", "length", " ")) streamCase(cases, "no words, then $why", "", listOf(over(why)))
        streamCase(cases, "a thought, then cut off", "", listOf(d("""{"choices":[{"delta":{"reasoning_content":"Hm."}}]}""")))
        // Lost after it was begun on: what it cost is told, whole once it had said why it ended.
        val count = """"usage":{"prompt_tokens":9,"completion_tokens":2}"""
        val busy = d("""{"error":{"code":503,"message":"m"}}""")
        for ((name, lines) in listOf(
            "a thought" to listOf(d("""{"choices":[{"delta":{"reasoning_content":"Hm."}}],$count}""")), "a call" to listOf(bare(0)), "words" to listOf(words), "a tag's start" to listOf(d("""{"choices":[{"delta":{"content":"<thi"}}]}""")),
            "a count alone" to listOf(d("{$count}")), "its end" to listOf(words, over("stop"), d("{$count}")), "its end and no count" to listOf(words, over("stop")),
        )) streamCase(cases, "$name, then busy", "", lines + busy)
        // One index for two calls, one id for two, and a call's id said again with each piece.
        fun piece(index: Int, id: String?, name: String?, args: String) =
            d("""{"choices":[{"delta":{"tool_calls":[{"index":$index${id?.let { ",\"id\":\"$it\"" }.orEmpty()},"function":{${name?.let { "\"name\":\"$it\"," }.orEmpty()}"arguments":${JsonPrimitive(args)}}}]}}]}""")
        streamCase(cases, "one index for two calls", "", listOf(piece(0, "a", "x", "{\"n\":"), piece(0, null, null, "1}"), piece(0, "b", "y", "{\"n\":2"), piece(0, null, null, "}"), over("tool_calls")))
        streamCase(cases, "one index, another id and no name", "", listOf(piece(0, "a", "x", "{\"n\":"), piece(0, "b", null, "1}"), over("tool_calls")))
        streamCase(cases, "one id for two calls", "", listOf(piece(0, "a", "x", "{}"), piece(1, "a", "y", "{}"), piece(2, "a", " ", "{}"), over("tool_calls")))
        streamCase(cases, "an id said with every piece", "", listOf(piece(0, "a", "x", "{\"n\":"), piece(0, "a", null, "1}"), over("tool_calls")))
        for (e in listOf("""{"code":429,"message":"m."}""", """{"code":"503"}""", """{"code":400,"type":"overloaded_error","message":"m"}""", """{"type":"overloaded_error","message":"m"}""",
            """{"code":"rate_limit_exceeded","message":"m"}""", """{"type":"server_error","message":"m"}""", """{"status":"UNAVAILABLE","message":"m"}""", """{"code":null,"type":"unavailable","message":"m"}""",
            """{"code":"1113","message":"Made-up arrears."}""", """{"code":599,"message":"m"}""", """{"code":600,"message":"m"}""", """{"code":"insufficient_quota","message":"Made-up\\nquota."}""", """{"type":"insufficient_quota"}""")) {
            streamCase(cases, "the error $e", "", listOf(d("""{"error":$e}""")))
        }
        streamCase(cases, "a duplicated key", "", listOf(d("""{"choices":[{"delta":{"content":"first"}}],"choices":[{"delta":{"content":"second"}}]}""")))

        for ((i, lines) in ParityStir.documents("chunks", chunks.toList()).chunked(4).withIndex()) {
            streamCase(cases, "shaken ${i + 1}", listOf("", WireDialect.DEEPSEEK, WireDialect.GEMINI)[i % 3], lines.map(::d))
        }

        // The splitter alone.
        listOf(
            listOf("plain"), listOf("<think>a</think>b"), listOf("<", "t", "h", "i", "n", "k", ">", "x", "<", "/think>", "y"),
            listOf("a<think>b</think>c<think>d"), listOf("</think>"), listOf("<thinking>"), listOf("x<", ""), listOf("\u00e9<th", "\u00e9"),
        ).let { it + ParityStir.texts("deltas", it.flatten(), listOf("<think>", "</think>", "<", ">", "<th", "ink>", "/", "think", "a", "<think", "</")).chunked(3) }.forEachIndexed { i, deltas ->
            val t = ThinkSplitter()
            val fed = JsonArray(deltas.map { delta -> t.feed(delta).let { (w, r) -> buildJsonArray { add(JsonPrimitive(w)); add(JsonPrimitive(r)) } } })
            val (w, r) = t.flush()
            cases += ParityCase(
                "think ${i + 1}",
                buildJsonObject { put("op", "think"); put("deltas", JsonArray(deltas.map(::JsonPrimitive))) },
                buildJsonObject { put("fed", fed); put("flush", buildJsonArray { add(JsonPrimitive(w)); add(JsonPrimitive(r)) }) },
            )
        }

        // Merging a provider's keys.
        listOf(
            null to """{"a":1}""", """{"a":1,"b":{"c":1,"d":2}}""" to """{"b":{"d":3,"e":4},"f":5}""",
            """{"a":{"x":1}}""" to """{"a":2}""", """{"a":2}""" to """{"a":{"x":1}}""", """{}""" to """{}""",
        ).let { all -> all + ParityStir.documents("keys merged", all.map { it.second }).filter { it.startsWith("{") }.zipWithNext() }.forEachIndexed { i, (a, b) ->
            cases += ParityCase(
                "merge ${i + 1}",
                buildJsonObject { put("op", "merge"); put("a", opt(a)); put("b", b) },
                buildJsonObject { put("merged", OpenAiWire.merge(a?.let(::obj), obj(b)).toString()) },
            )
        }

        // A model list, an error in words.
        listOf(
            """{"data":[{"id":"models/model-a"},{"name":"model-b"},{"model":"model-c"},{"id":null,"name":"x"},"model-d",7,null,{"other":1}]}""",
            """{"models":[{"id":"model-e"}]}""", """[{"id":"model-f"},"model-g"]""", """{"data":null}""", """{"data":[{"id":{"x":1}}]}""",
            "not json", "", """{"data":[{"id":["x"]},{"id":"model-h"}]}""", """{"data":{"id":"model-i"}}""",
        ).let { it + ParityStir.documents("model lists", it) }.forEachIndexed { i, body ->
            cases += ParityCase("models ${i + 1}", buildJsonObject { put("op", "models"); put("body", body) }, buildJsonObject { put("ids", JsonArray(OpenAiWire.modelIds(body).map(::JsonPrimitive))) })
        }
        listOf(
            401 to """{"error":{"message":"Made-up key refused."}}""", 400 to """{"error":"Made-up words."}""", 500 to """{"message":"Made-up top."}""",
            502 to "<html>${"x".repeat(250)}</html>", 503 to "", 429 to "   ", 404 to """{"error":null,"message":"m"}""", 418 to """{"error":{"message":{"x":1}}}""",
            429 to """{"error":{"code":"insufficient_quota","message":"Made-up quota."}}""", 429 to """{"error":{"type":"insufficient_quota","message":"Made-up quota"}}""", 429 to """{"error":{"message":"insufficient_quota"}}""", 402 to "", 402 to """{"error":{"message":"Made-up balance."}}""", 600 to "", 429 to """{"error":"insufficient_quota"}""",
            500 to """{"error":{"message":"Two\\r\\nlines.\\u202e 12:00  closed ${"z".repeat(700)}"}}""", 500 to """{"error":{"message":" \\n "}}""",
            500 to """{"error":{"code":1}}""", 500 to """{"error":[1],"message":"from the top"}""", 500 to "[1]", 500 to """{"message":["x"]}""",
            400 to """[{"error":{"code":400,"message":"Made-up key refused.","status":"MADE_UP"}}]""", 500 to "[]", 500 to """[[{"error":"Made-up words."}]]""", 500 to """[{"message":"first"},{"message":"second"}]""",
        ).let { all -> all + ParityStir.documents("refusals", all.map { it.second }).mapIndexed { i, t -> all[i % all.size].first to t } }.forEachIndexed { i, (status, body) ->
            cases += ParityCase(
                "error ${i + 1}",
                buildJsonObject { put("op", "error"); put("status", status); put("body", body) },
                buildJsonObject { put("message", OpenAiWire.errorMessage(status, body)); put("again", ProviderTrouble.passes(status) && !ProviderTrouble.noCreditIn(status, body)) },
            )
        }
        for (said in listOf(null, "API key not valid. Please pass a valid API key.", "Made-up")) for (status in listOf(400, 401, 402, 403, 500)) {
            cases += ParityCase(
                "of the key: $status, $said",
                buildJsonObject { put("op", "ofTheKey"); put("status", status); put("said", opt(said)) },
                buildJsonObject { put("is", ProviderTrouble.ofTheKey(status, said)); put("worded", ProviderTrouble.worded("It answered $status", status, said)) },
            )
        }
        for (page in listOf("<html><title> Made-up gateway </title></html>", " \n<!doctype html><title></title>", "<title>never closed", "<p>", "<title>${"y".repeat(300)}</title>")) {
            cases += ParityCase("a page ${page.take(30)}", buildJsonObject { put("op", "error"); put("status", 502); put("body", page) }, buildJsonObject { put("message", OpenAiWire.errorMessage(502, page)); put("again", true) })
        }
        for (words in listOf(
            "", "It broke.", "API Error: 529 {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}", "API Error: 400 {\"error\":{\"message\":\"Made-up.\"}} \u00b7 more", "API Error (503 {})", "api error: 500 {cut",
            "API Error: 429 Rate limited.", "unexpected status 503 Service Unavailable: {\"error\":{\"message\":\"m\"}}, url: x", "exceeded retry limit, last status: 429 Too Many Requests", "unexpected status 401 Unauthorized: Missing bearer",
            "Stream disconnected before completion: made up", "status 5031", "status200 status 404", "API Error: Connection error.", "\u00c9status: 500", "statuses 500", "API Error: 529: {}", "API Error: 529 }{",
        )) {
            cases += ParityCase("a program says ${words.take(24)}", buildJsonObject { put("op", "program"); put("message", words) }, ProviderTrouble.ofAProgram(words).let { (said, passes) -> buildJsonObject { put("said", said); put("passes", passes) } })
        }
        for (header in listOf(null, "", "0", "2", " 7 ", "2.1", "1.", ".5", ".", "1.2.3", "-3", "1e3", "Wed, 21 Oct 2015 07:28:00 GMT", "999999999", "1234567890")) {
            cases += ParityCase("retry after $header", buildJsonObject { put("op", "after"); put("header", opt(header)) }, ProviderTrouble.after(header)?.let(::JsonPrimitive) ?: JsonNull)
        }
        cases += ParityCase(
            "the context block and the standard keys",
            buildJsonObject { put("op", "constants") },
            buildJsonObject {
                put("context", OpenAiWire.contextBlock("Made-up \u2026 page."))
                put("call", JsonArray(OpenAiWire.STANDARD_CALL.map(::JsonPrimitive)))
                put("message", JsonArray(OpenAiWire.STANDARD_MESSAGE.map(::JsonPrimitive)))
                put("broken", OpenAiStream.BROKEN_ARGS)
                put("dialects", JsonArray(listOf(WireDialect.DEEPSEEK, WireDialect.GEMINI, WireDialect.XAI).map(::JsonPrimitive)))
            },
        )

        // Dialects by host.
        listOf(
            "https://api.deepseek.com/v1", "https://DEEPSEEK.COM", "https://eu.api.deepseek.com:443/v1", "https://notdeepseek.com/v1",
            "https://deepseek.com.made-up.example/v1", "  https://generativelanguage.googleapis.com/v1beta/openai  ", "https://api.x.ai/v1",
            "https://x.ai", "https://ax.ai", "api.x.ai/v1", "http://localhost:11434/v1", "", "deepseek.com", "https://deepseek.com.:443/v1",
        ).forEach { url ->
            cases += ParityCase("dialect '$url'", buildJsonObject { put("op", "dialect"); put("url", url) }, buildJsonObject { put("dialect", WireDialect.of(url)) })
        }

        // Claude models, by id: made up but for Kotlin's own (its default and the fallbacks).
        val ids = listOf(
            AnthropicModels.DEFAULT, "claude-fable-5-1", "claude-opus-5", "claude-sonnet-5-5", " claude-opus-5 ", "claude-made-4-6", "claude-made-4-5",
            "claude-made-4-7", "claude-made-4", "claude-made-5", "claude-haiku-4-6", "claude-haiku-9", "claude-made-4-6-20250514", "claude-made-4-20250514",
            "claude-made-4-2025051", "claude-made-45", "claude-made-4-123", "claude-Made-4-6", "claude-made4-6", "made-up-model", "", "claude-made-4-06",
            "claude-made-3-99", "claude-made-99999999999", "claude-made-4-6\u0085", "claude-made-4-6\n", "claude-made-4-6-1", "claude-made-0-0",
            "claude--4", "claude-made-4-6-202505140",
        )
        for (id in ids) {
            fun <T> out(block: () -> T?): JsonElement = runCatching { block() }.fold({ v -> v?.let { JsonPrimitive(it.toString()) } ?: JsonNull }, { buildJsonObject { put("throws", true) } })
            cases += ParityCase(
                "claude '$id'",
                buildJsonObject { put("op", "claude"); put("id", id) },
                buildJsonObject {
                    put("parse", runCatching { AnthropicModels.parse(id) }.fold({ p -> p?.let { buildJsonObject { put("family", it.family); put("major", it.major); put("minor", it.minor) } } ?: JsonNull }, { buildJsonObject { put("throws", true) } }))
                    put("adaptive", out { AnthropicModels.adaptive(id) })
                    put("effortHigh", out { AnthropicModels.effort(id, "high") })
                    put("effortXhigh", out { AnthropicModels.effort(id, "xhigh") })
                    put("effortBlank", out { AnthropicModels.effort(id, " ") })
                    put("fallbacks", AnthropicModels.fallbacks(id))
                    put("maxTokens", out { AnthropicModels.maxTokens(id) })
                },
            )
        }
        cases += ParityCase("claude constants", buildJsonObject { put("op", "claudeConstants") }, buildJsonObject { put("default", AnthropicModels.DEFAULT); put("beta", AnthropicModels.FALLBACK_BETA) })

        // Unreachable services.
        val chains: List<List<Pair<String?, String?>>> = listOf(
            listOf("MadeUpIOException" to "x"), listOf("MadeUpsocketFault" to null), listOf("MadeUpTimeoutFault" to "slow"),
            listOf("MadeUpConnectFault" to "x"), listOf("MadeUpEofFault" to "x"), listOf("MadeUpSslFault" to "x"),
            listOf("MadeUpFault" to "Unable to resolve host \"api.made-up.example\": No address associated with hostname"),
            listOf("MadeUpFault" to "Connection reset by peer"), listOf("MadeUpFault" to "Broken pipe"), listOf("MadeUpFault" to "TIMED OUT"),
            listOf("MadeUpFault" to "Made-up parse error"), listOf("MadeUpFault" to null), listOf(null to "anonymous"), listOf(null to null),
            listOf("IllegalStateException" to "Made-up service answered 503"), listOf("IllegalStateException" to "  "), listOf("IllegalStateException" to null),
            listOf("MadeUpFault" to "outer", "MadeUpFault" to "inner", "MadeUpIOException" to "root"),
            List(6) { "MadeUpFault" to "deep" } + ("MadeUpIOException" to "too deep"),
            List(5) { "MadeUpFault" to "deep" } + ("MadeUpIOException" to "just deep enough"),
            listOf("MadeUpFault" to "no such host is known"), listOf("MadeUpFault" to "nodename nor servname provided, or not known"),
            listOf("MadeUpFault" to "Network is unreachable"), listOf("MadeUpFault" to "\u00c9chec: connection refused"),
        )
        val urls = listOf("https://api.made-up.example/v1/chat", "api.made-up.example", "https://:8080/x", "")
        chains.forEachIndexed { i, chain ->
            val t = fault(chain)
            cases += ParityCase(
                "fault ${i + 1}",
                buildJsonObject { put("op", "fault"); put("chain", chainJson(chain)); put("urls", JsonArray(urls.map(::JsonPrimitive))) },
                buildJsonObject {
                    put("isNetwork", Unreachable.isNetwork(t))
                    put("unreadable", Unreachable.unreadable("made-up.example", t))
                    put("of", JsonArray(urls.map { JsonPrimitive(Unreachable.of(it, t)) }))
                },
            )
        }
        listOf(
            Triple("https://api.made-up.example:8443/v1", "UnknownHostException: x", null), Triple("https://h.example", null, "UnknownHostException"),
            Triple("h.example/x", "  ", null), Triple("https://h.example", null, null), Triple("https://h.example", "Failed to connect to h", "X"),
            Triple("", "something odd", null), Triple("ftp://h.example/", " Temporary failure in name resolution ", null),
            Triple("https://h.example", "Failed to connect: no such host is known", null),
            Triple("https://h.example", "unexpected end of stream on http://h.example/...", null), Triple("https://h.example", "Peer disconnected", "IOException"), Triple("https://h.example", null, "EOFException"),
            Triple("https://h.example", "Connection reset", null), Triple("https://h.example", "connection closed before message completed", null),
            Triple("https://h.example/v1?key=made-up", "odd", null), Triple("https://name:word@homehost:1/v1", "odd", null), Triple("https://h.example?key=made-up", "timeout", null),
            Triple("http://[::1]:11434/v1", "odd", null), Triple("http://a:1@homehost\\x", "odd", null), Triple("https://?key=made-up", "odd", null),
        ).forEachIndexed { i, (url, message, kind) ->
            cases += ParityCase(
                "say ${i + 1}",
                buildJsonObject { put("op", "say"); put("url", url); put("message", opt(message)); put("kind", opt(kind)) },
                buildJsonObject { put("said", Unreachable.say(url, message, kind)); put("host", Unreachable.host(url)) },
            )
        }
        // What trying a key came to: the service refused it, is down, or was never reached.
        listOf(
            NoList(401, "HTTP 401: Made-up key"), NoList(403, "HTTP 403"), NoList(400, "HTTP 400: API key not valid"), NoList(503, "HTTP 503: Overloaded"), NoList(429, "HTTP 429: Slow down"),
            NoList(404, "HTTP 404: page not found"), NoList(504, "HTTP 504: Gateway Timeout"), NoList(null, "api.made-up.example", "UnknownHostException"),
            NoList(null, "timeout", "MadeUpTimeoutFault"), NoList(null, "Failed to connect to h"), NoList(null, "odd", "MadeUpFault"),
        ).forEachIndexed { i, none ->
            cases += ParityCase(
                "key tried ${i + 1}",
                buildJsonObject { put("op", "keyTried"); put("status", none.status?.let(::JsonPrimitive) ?: JsonNull); put("message", none.message); put("kind", opt(none.kind)) },
                JsonPrimitive(Unreachable.keyTried("https://api.made-up.example/v1", none)),
            )
        }
        val secrets = listOf("made-up-1", " made-up-1-longer ", "seven77", "eight888", "", "made-up-1")
        listOf(
            "sent made-up-1-longer and made-up-1, seven77 and eight888", "MADE-UP-1", "https://h.example/v1?key=made-up-1", "at HTTPS://name:word@Homehost:8/x) then http://b.example", "(http://?a) \"https://c.example/d\" 'http://[::1]:5/x'",
            "https:// alone", "", "made-up-1made-up-1",
        ).forEachIndexed { i, text ->
            cases += ParityCase(
                "withheld ${i + 1}",
                buildJsonObject { put("op", "withheld"); put("text", text); put("secrets", JsonArray(secrets.map(::JsonPrimitive))) },
                JsonArray(listOf(Withheld.from(text, secrets), Withheld.keys(text, secrets), Withheld.from(text, emptyList())).map(::JsonPrimitive)),
            )
        }
        // One long enough that a piece of it is hidden, and one kept as JSON; both made up, as their first words say.
        val held = listOf("made-up-long-key/0123456789+abcdef", "{\"refresh\":\"made-up.token/9876543210_zyxwvu\",\"account\":\"someone@homehost-by-the-pond\",\"n\":12345678901234567890123,\"in\":[\"two words that are long enough\",\"short\"]}", "word-7/x", "{ no json")
        val key = held[0]
        fun escaped(t: String) = t.map { "\\u%04x".format(it.code) }.joinToString("")
        listOf(
            "key $key.", key.dropLast(1), "Bearer " + key.take(12) + "\u2026", key.takeLast(9) + " was sent", key.take(7), "x-made-up-key: $key; and again $key", escaped(key), "{\"said\":\"${key.replace("/", "\\/")}\"}",
            escaped(key).replace("\\", "\\\\"), "?k=" + key.replace("/", "%2F").replace("+", "%2b"), "?k=" + key.replace("/", "%252F"), "token made-up.token/9876543210_zyxwvu here", "someone@homehost-by-the-pond and 12345678901234567890123", "two words that are long enough",
            "word-7/x word-7 word-7\\/x", "\\u00", "100% of %zz and %e9 \\n \\", "https:\\/\\/h.example\\/v1?key=other", "https:/\\/name:word@homehost/x", "\ud83e\udd8a${key}\ud83e\udd8a", key.uppercase(), key.chunked(6).joinToString(" "),
        ).forEachIndexed { i, text ->
            cases += ParityCase(
                "withheld, a long key ${i + 1}",
                buildJsonObject { put("op", "withheld"); put("text", text); put("secrets", JsonArray(held.map(::JsonPrimitive))) },
                JsonArray(listOf(Withheld.from(text, held), Withheld.keys(text, held), Withheld.from(text, emptyList())).map(::JsonPrimitive)),
            )
        }
        return ParityLane("ai-wire", "com.kaiharimoto.mastertool.core.ai.wire.OpenAiWire, OpenAiStream, ThinkSplitter, WireDialect, AnthropicModels, Unreachable; ai.Withheld", cases)
    }
}
