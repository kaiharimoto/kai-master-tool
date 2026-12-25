package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.ai.wire.AnthropicModels
import com.kaiharimoto.neue.ai.MadeUpAnthropic
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/*
 * R6.7b's lanes of Anthropic's wire. `anthropic-request`: what the official library would send for a conversation, whole.
 * `anthropic-stream`: a recorded answer, of our own making, read through that library and `AnthropicBackend` into what the
 * app is told and what is sent back next. The backend is Neue's own source and the library the app's own; what stands in
 * for the network reads and writes memory (`MadeUpAnthropic`).
 *
 * Every word, tool, address and answer is made up. The models' names are `AnthropicModels`' own (its default and those with
 * fallbacks) and the advisor's table's, else made up.
 */
internal object ParityAnthropic {
    fun lanes(): List<ParityLane> = listOf(
        ParityLane("anthropic-request", "com.kaiharimoto.neue.ai.AnthropicBackend: params, advisorParams, messages, blocks", requests()),
        ParityLane("anthropic-stream", "com.kaiharimoto.neue.ai.AnthropicBackend: turn, advisorTurn, failed, models", streams()),
    )

    /** [e] once for each word in it but a kind's, that word [odd] instead. */
    private fun swapped(e: JsonElement, odd: JsonElement): List<JsonElement> = when (e) {
        is JsonObject -> e.entries.filter { it.key != "type" }.flatMap { (k, v) -> swapped(v, odd).map { JsonObject(e + (k to it)) } }
        is JsonArray -> e.indices.flatMap { i -> swapped(e[i], odd).map { JsonArray(e.take(i) + it + e.drop(i + 1)) } }
        is JsonPrimitive -> if (e.isString) listOf(odd) else emptyList()
    }

    private fun parsed(t: String) = Json.parseToJsonElement(t)

    /** Keys in order, so that two texts are one when they are equal JSON. */
    private fun sorted(e: JsonElement): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.entries.sortedBy { it.key }.associate { (k, v) -> k to sorted(v) })
        is JsonArray -> JsonArray(e.map(::sorted))
        else -> e
    }

    // ---- What is sent ------------------------------------------------------------------------------------------------

    private const val THOUGHT = """[{"signature":"SEAL-1","thinking":"Made-up thought.","type":"thinking"},{"text":"Looking.","type":"text"},{"id":"tu_1","input":{"q":"newt","n":1.5,"deep":{"b":[1,null,true]}},"name":"made_up_tool","type":"tool_use"}]"""
    private const val WEB = """[{"id":"st_1","input":{"query":"newt"},"name":"web_search","type":"server_tool_use"},{"content":[{"encrypted_content":"ENC","title":"Newts","type":"web_search_result","url":"https://example.org/newt","page_age":null}],"tool_use_id":"st_1","type":"web_search_tool_result"},{"text":"Found.","type":"text","citations":[{"cited_text":"a newt","encrypted_index":"IX","title":"Newts","type":"web_search_result_location","url":"https://example.org/newt"}]}]"""
    private const val ADVISED = """[{"type":"server_tool_use","id":"st_2","name":"advisor","input":{}},{"type":"advisor_tool_result","tool_use_id":"st_2","content":{"type":"advisor_redacted_result","encrypted_content":"ENC-2"}},{"type":"text","text":"Planned."}]"""

    private fun opaque(provider: String, json: String) = """{"type":"opaque","provider":"$provider","json":${JsonPrimitive(json)}}"""
    private fun turn(role: String, vararg parts: String) = """{"role":"$role","parts":[${parts.joinToString(",")}]}"""
    private fun words(t: String) = """{"type":"text","text":${JsonPrimitive(t)}}"""

    private val talk = "[" + listOf(
        turn("USER", """{"type":"context","text":"Made-up page."}""", words("Made-up question.")),
        turn("ASSISTANT", """{"type":"reasoning","text":"thought"}""", words("Looking."), """{"type":"tool_use","id":"tu_1","name":"made_up_tool","input":{"q":"newt","n":1.50}}""", opaque("anthropic", THOUGHT)),
        turn("USER", """{"type":"tool_result","id":"tu_1","name":"made_up_tool","content":"one"}"""),
        turn("ASSISTANT", words("Done."), opaque("anthropic", WEB)),
        turn("USER", words("Thanks.")),
    ).joinToString(",") + "]"

    private val histories: List<Pair<String, String>> = listOf(
        "a conversation" to talk,
        "nothing said" to "[]",
        "one question" to "[${turn("USER", words("Hello."))}]",
        "turns of one role are one message" to "[${turn("USER", words("One."))},${turn("USER", words("Two."), words("Three."))},${turn("ASSISTANT", words("Four."))},${turn("ASSISTANT", words("Five."))},${turn("USER", words("Six."))}]",
        "blank words and thoughts alone are left out" to "[${turn("USER", words("One."))},${turn("ASSISTANT", """{"type":"reasoning","text":"only"}""")},${turn("ASSISTANT", words(" \n"), """{"type":"activity","name":"t","summary":"s"}""")},${turn("USER", words("\u3000"), words("Two."))}]",
        "a call written from its parts" to "[${turn("ASSISTANT", """{"type":"tool_use","id":"tu_9","name":"made_up_tool","input":{"a":1.50,"b":1e2,"c":-0,"d":12345678901234567890,"e":-0.0,"f":1E-9,"g":"\u00e9\u001f\"\\/","h":[{"i":null}],"j":1e400}}""", opaque("made-up", "[]"))}]",
        "results, errors and words queued in them" to "[${turn("USER", """{"type":"tool_result","id":"tu_1","name":"t","content":"one"}""", """{"type":"tool_result","id":"tu_2","name":"t","content":"two","isError":true,"queued":["Queued.","More."]}""", """{"type":"tool_result","id":"tu_3","name":"t","content":"","queued":[" "]}""")}]",
        "pictures here and gone" to "[${turn("USER", """{"type":"image","file":"a.png","mime":"image/jpeg"}""", words("This."), """{"type":"image","file":"b.png","mime":"image/webp"}""")}]",
        "a turn of its own among others" to "[${turn("ASSISTANT", opaque("made-up", THOUGHT), opaque("anthropic", WEB), opaque("anthropic", THOUGHT), words("Not these."))}]",
        "a person's turn keeps no blocks" to "[${turn("USER", opaque("anthropic", THOUGHT), words("These."))}]",
        "the advisor's blocks" to "[${turn("USER", words("Plan."))},${turn("ASSISTANT", words("Planned."), opaque("anthropic-beta", ADVISED))},${turn("USER", words("Go on."))}]",
        "both wires' blocks" to "[${turn("ASSISTANT", words("x"), opaque("anthropic", THOUGHT), opaque("anthropic-beta", ADVISED))}]",
        "a turn another model took over" to "[${turn("USER", words("Hi."))},${turn("ASSISTANT", words("Half"), opaque("anthropic", """[{"type":"text","text":"Half"},{"type":"fallback","from":{"model":"made-up-1"},"to":{"model":"made-up-2"}},{"type":"text","text":"whole."}]"""))}]",
        "the mark of a takeover on another's blocks" to "[${turn("USER", words("Hi."), opaque("made-up", """[{"type":"fallback"}]"""))}]",
        "a takeover spoken of" to "[${turn("USER", words("Hi."))},${turn("ASSISTANT", opaque("anthropic", """[{"type":"text","text":"fallback"},{"type":"text","text":"\"fallback\""}]"""), opaque("made-up", "{\"type\":\"fallback\"}"), opaque("made-up", "[\"fallback\""))}]",
        "an advisor's call still waiting" to "[${turn("USER", words("Plan."))},${turn("ASSISTANT", opaque("anthropic-beta", """[{"type":"server_tool_use","id":"st_9","name":"advisor","input":{}}]"""))}]",
    ) + listOf("[]", "", " ", "not json", "[", "{}", "7", "null", "[null]", "[null,{\"type\":\"text\",\"text\":\"x\"}]", "{\"a\":{\"type\":\"text\",\"text\":\"x\"}}", "[{\"type\":\"made_up\",\"n\":1.0}]", "[{\"type\":\"text\",\"text\":\"x\",\"more\":1}] more", "[{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"S\\u001b\"}]").mapIndexed { i, j ->
        "kept blocks written oddly $i" to "[${turn("USER", words("One."))},${turn("ASSISTANT", words("Said."), opaque("anthropic", j))},${turn("USER", words("Two."))}]"
    }

    private val own = ToolSpec("made_up_tool", "A made-up tool.", schema { string("q", "Q", required = true); integer("n", "N", min = 0) }, ToolGroup.APP)
    private val search = ToolSpec("web_search", "Search.", schema { string("query", "Q", required = true) }, ToolGroup.APP)
    private val fetch = ToolSpec("web_fetch", "Read.", schema { string("url", "U") }, ToolGroup.APP)
    private val bare = ToolSpec("made_up_bare", "\u2026", schema { }, ToolGroup.APP)

    private class Asked(
        val name: String,
        val history: String,
        val system: String = "Made-up instructions.\nTwo lines.",
        val tools: List<ToolSpec> = emptyList(),
        val model: String = "claude-opus-5-5",
        val effort: String = "",
        val serverWeb: Boolean = false,
        val advisor: String? = null,
        val base: String? = null,
        val pictures: Map<String, String> = mapOf("a.png" to "QUJD"),
    )

    private fun sent(a: Asked): ParityCase {
        val turns = ParityAiSession.sessionJson.decodeFromString(ListSerializer(ChatTurn.serializer()), a.history).map { t ->
            t.copy(parts = t.parts.map { p -> if (p is Part.Image && p.file in a.pictures) p.copy(data = a.pictures.getValue(p.file)) else p })
        }
        val made = MadeUpAnthropic(baseUrl = a.base)
        val threw = runCatching { made.turn(TurnRequest(a.system, turns, a.tools, model = a.model, effort = a.effort, serverWeb = a.serverWeb, advisor = a.advisor), MadeUpAnthropic.Recorded()) }.exceptionOrNull()
        val out = made.sent.singleOrNull()
        return ParityCase(
            a.name,
            buildJsonObject {
                put("history", a.history)
                put("system", a.system)
                put("tools", JsonArray(a.tools.map { t -> buildJsonObject { put("name", t.name); put("description", t.description); put("schema", t.schema.toString()) } }))
                put("model", a.model)
                put("effort", a.effort)
                put("serverWeb", a.serverWeb)
                put("advisor", a.advisor)
                put("base", a.base)
                put("pictures", JsonObject(a.pictures.mapValues { JsonPrimitive(it.value) }))
            },
            if (out == null) buildJsonObject { put("threw", threw!!::class.simpleName) } else buildJsonObject {
                put("method", out.method)
                put("url", out.url)
                put("key", out.headers.getValue("x-api-key").single())
                put("accept", out.headers.getValue("accept").single())
                put("betas", JsonArray(out.headers["anthropic-beta"].orEmpty().map(::JsonPrimitive)))
                put("body", sorted(parsed(out.body)).toString())
            },
        )
    }

    private fun requests(): List<ParityCase> = buildList {
        fun one(a: Asked) = add(sent(a))
        for ((name, h) in histories) {
            one(Asked(name, h, tools = listOf(own)))
            one(Asked("$name, with an advisor", h, tools = listOf(own), advisor = "claude-opus-5-5"))
        }
        // A model nothing takes over from asks for the flag only when the conversation holds a takeover.
        for ((name, h) in histories.filter { "fallback" in it.second }) one(Asked("$name, asked of a model without one", h, tools = listOf(own), model = "claude-wren-4-6"))
        val models = listOf("", " ", AnthropicModels.DEFAULT, "claude-opus-5", "claude-sonnet-5-5", "claude-fable-5-1", "claude-wren-4-5", "claude-wren-4-6", "claude-wren-4-7", "claude-haiku-9-1", "claude-wren-9-20990101", "model-a", " claude-opus-5-5 ", "claude-wren-99999999999")
        for (m in models) for ((i, e) in listOf("", "xhigh", "low").withIndex()) one(Asked("a model $m, effort $i", talk, model = m, effort = e, tools = listOf(search, own, fetch), serverWeb = i > 0, advisor = if (i == 2) "claude-opus-5-5" else null))
        one(Asked("no tools", talk))
        one(Asked("no tools but an advisor", talk, advisor = "claude-opus-5-5"))
        one(Asked("a tool that takes nothing, the web asked through the app", talk, tools = listOf(bare, fetch, search)))
        for ((i, s) in listOf("", " ", "\u00e9 \ud83c\udccf \"quoted\" \\ \u0007\u001f\t").withIndex()) one(Asked("instructions $i", talk, system = s))
        for ((i, b) in listOf("", " ", "https://example.org", "https://example.org/", "https://example.org/anthropic", "http://127.0.0.1:9/a/").withIndex()) for (advised in listOf(false, true)) one(Asked("an address $i, advised $advised", histories[2].second, base = b, advisor = if (advised) "made-up-advisor" else null))
        ParityStir.documents("anthropic's conversations", histories.map { it.second }).forEachIndexed { i, h ->
            if (runCatching { ParityAiSession.sessionJson.decodeFromString(ListSerializer(ChatTurn.serializer()), h) }.isSuccess) one(Asked("a conversation shaken $i", h, tools = listOf(own), advisor = if (i % 3 == 0) "claude-opus-5-5" else null))
        }
        ParityStir.documents("anthropic's kept blocks", listOf(THOUGHT, WEB, ADVISED)).forEachIndexed { i, j ->
            one(Asked("kept blocks shaken $i", "[${turn("ASSISTANT", words("Said."), opaque(if (i % 2 == 0) "anthropic" else "anthropic-beta", j))}]", advisor = if (i % 3 == 0) "claude-opus-5-5" else null))
        }
        // Every word of every kind of block, an object in its place: the library reads some of its words as names of its own.
        for ((i, k) in kinds.withIndex()) {
            val block = runCatching { Json.parseToJsonElement(k) }.getOrNull() as? JsonObject ?: continue
            for ((n, odd) in swapped(block, JsonObject(emptyMap())).withIndex()) for (beta in listOf(false, true))
                one(Asked("an object for word $n of block $i, beta $beta", "[${turn("ASSISTANT", words("Said."), opaque(if (beta) "anthropic-beta" else "anthropic", "[$odd]"))}]", advisor = if (beta) "claude-opus-5-5" else null))
        }
        for ((n, odd) in listOf("{\"a\":1}", "[]", "[1]", "7", "true", "null", "\"\"", "\"odd\"", "{\"value\":\"web_search\"}", "[\"web_search\"]", "7.50").withIndex()) for (beta in listOf(false, true))
            one(Asked("a search named another way $n, beta $beta", "[${turn("ASSISTANT", words("Said."), opaque(if (beta) "anthropic-beta" else "anthropic", "[{\"type\":\"server_tool_use\",\"id\":\"st_1\",\"name\":$odd,\"input\":{}},{\"type\":\"web_search_tool_result\",\"tool_use_id\":\"st_1\",\"content\":{\"type\":\"web_search_tool_result_error\",\"error_code\":$odd}}]"))}]", advisor = if (beta) "claude-opus-5-5" else null))
    }

    // ---- What is answered --------------------------------------------------------------------------------------------

    private fun ev(json: String, name: String = Regex("\"type\":\"([^\"]*)\"").find(json)?.groupValues?.get(1) ?: "message") = "event: $name\ndata: $json\n\n"

    private fun start(usage: String = """{"input_tokens":120,"output_tokens":1,"cache_read_input_tokens":100,"cache_creation_input_tokens":7}""", model: String = "claude-opus-5-5") =
        """{"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"$model","content":[],"stop_reason":null,"stop_sequence":null,"usage":$usage}}"""
    private fun begin(i: Int, block: String) = """{"type":"content_block_start","index":$i,"content_block":$block}"""
    private fun delta(i: Int, d: String) = """{"type":"content_block_delta","index":$i,"delta":$d}"""
    private fun said(i: Int, t: String) = delta(i, """{"type":"text_delta","text":${JsonPrimitive(t)}}""")
    private fun thought(i: Int, t: String) = delta(i, """{"type":"thinking_delta","thinking":${JsonPrimitive(t)}}""")
    private fun sealed(i: Int, t: String) = delta(i, """{"type":"signature_delta","signature":${JsonPrimitive(t)}}""")
    private fun typed(i: Int, t: String) = delta(i, """{"type":"input_json_delta","partial_json":${JsonPrimitive(t)}}""")
    private fun end(i: Int) = """{"type":"content_block_stop","index":$i}"""
    private fun why(reason: String?, usage: String = """{"output_tokens":42}""") = """{"type":"message_delta","delta":{"stop_reason":${reason?.let { "\"$it\"" }},"stop_sequence":null},"usage":$usage}"""
    private const val STOP = """{"type":"message_stop"}"""
    private const val EMPTY = """{"type":"text","text":""}"""
    private const val THINKS = """{"type":"thinking","thinking":"","signature":""}"""

    /** A whole block's events: its start, whatever comes, its end. */
    private fun block(i: Int, start: String, vararg deltas: String) = listOf(begin(i, start)) + deltas + end(i)

    private fun whole(vararg blocks: List<String>, reason: String? = "end_turn", usage: String = """{"output_tokens":42}""") = listOf(start()) + blocks.flatMap { it } + why(reason, usage) + STOP

    private val searched = """{"type":"server_tool_use","id":"st_1","name":"web_search","input":{}}"""
    private val results = """{"type":"web_search_tool_result","tool_use_id":"st_1","caller":{"type":"direct","more":1},"content":[{"type":"web_search_result","title":"Newts","url":"https://example.org/newt","encrypted_content":"ENC","page_age":"May 2","odd":1},{"type":"web_search_result","title":"More","url":"https://example.org/2","encrypted_content":"ENC2","page_age":null}]}"""
    private val cited = """{"type":"citations_delta","citation":{"type":"web_search_result_location","cited_text":"a newt","url":"https://example.org/newt","title":"Newts","encrypted_index":"IX","more":[1]}}"""

    /** One block of every kind the library knows and what may be in it, and a few it does not. */
    private val kinds: List<String> = listOf(
        """{"type":"text","text":"Plain."}""", """{"type":"text","text":"Cited.","citations":[]}""", """{"type":"text","text":"Cited.","citations":null,"more":1}""",
        """{"type":"text","text":"Cited.","citations":[{"type":"char_location","cited_text":"a","document_index":0,"document_title":null,"start_char_index":1,"end_char_index":2,"file_id":"f"},{"type":"page_location","cited_text":"a","document_index":0,"document_title":"T","start_page_number":1,"end_page_number":2,"file_id":null},{"type":"content_block_location","cited_text":"a","document_index":0,"document_title":"T","start_block_index":1,"end_block_index":2},{"type":"search_result_location","cited_text":"a","search_result_index":0,"source":"s","title":null,"start_block_index":0,"end_block_index":1}]}""",
        """{"type":"text","text":"Cited.","citations":[{"type":"made_up_location","cited_text":"a"}]}""", """{"type":"text","text":"Cited.","citations":"none"}""", """{"type":"text"}""", """{"type":"text","text":7}""", """{"type":"text","text":null}""",
        """{"type":"thinking","thinking":"Whole.","signature":"S","more":{"a":1}}""", """{"type":"thinking","thinking":"No seal."}""", """{"type":"redacted_thinking","data":"DARK"}""",
        """{"type":"container_upload","file_id":"file_1","x":1}""", results,
        """{"type":"web_search_tool_result","tool_use_id":"st_1","content":{"type":"web_search_tool_result_error","error_code":"max_uses_exceeded","message":"m"}}""", """{"type":"web_search_tool_result","tool_use_id":"st_1","content":[]}""", """{"type":"web_search_tool_result","tool_use_id":"st_1","content":null}""", """{"type":"web_search_tool_result","tool_use_id":"st_1","content":"words"}""", """{"type":"web_search_tool_result","tool_use_id":"st_1","caller":{"type":"made_up"},"content":[]}""",
        """{"type":"web_fetch_tool_result","tool_use_id":"st_1","caller":{"type":"code_execution_20260120","tool_id":"t"},"content":{"type":"web_fetch_result","url":"https://example.org/","retrieved_at":"2099-01-01","content":{"type":"document","title":"T","context":"c","citations":{"enabled":true,"x":1},"source":{"type":"text","media_type":"text/plain","data":"Words.","y":2}}}}""",
        """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"type":"web_fetch_result","url":"https://example.org/","retrieved_at":null,"content":{"type":"document","title":null,"citations":null,"source":{"type":"base64","media_type":"application/pdf","data":"QUJD"}}}}""",
        """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"type":"web_fetch_tool_result_error","error_code":"unavailable"}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"url":"https://example.org/","content":{"source":{"type":"made_up"}}}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":[]}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"type":"made_up","error_code":"x"}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"error_code":"x"}}""",
        """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"type":"code_execution_result","stdout":"out","stderr":"","return_code":0,"content":[{"type":"code_execution_output","file_id":"f","z":1}]}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"type":"encrypted_code_execution_result","encrypted_stdout":"E","stderr":"","return_code":0,"content":[]}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"type":"code_execution_tool_result_error","error_code":"unavailable"}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":7}""",
        """{"type":"bash_code_execution_tool_result","tool_use_id":"st_1","content":{"type":"bash_code_execution_result","stdout":"out","stderr":"e","return_code":2,"content":[{"type":"bash_code_execution_output","file_id":"f"}]}}""", """{"type":"bash_code_execution_tool_result","tool_use_id":"st_1","content":{"type":"bash_code_execution_tool_result_error","error_code":"unavailable"}}""",
        """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"type":"text_editor_code_execution_view_result","content":"c","file_type":"text","num_lines":1,"start_line":null,"total_lines":3}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"type":"text_editor_code_execution_create_result","is_file_update":false}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"type":"text_editor_code_execution_str_replace_result","lines":["a","b"],"new_lines":1,"new_start":2,"old_lines":3,"old_start":4}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"type":"text_editor_code_execution_tool_result_error","error_code":"unavailable","error_message":null}}""",
        """{"type":"tool_search_tool_result","tool_use_id":"st_1","content":{"type":"tool_search_tool_search_result","tool_references":[{"type":"tool_reference","tool_name":"t","q":1}]}}""", """{"type":"tool_search_tool_result","tool_use_id":"st_1","content":{"type":"tool_search_tool_result_error","error_code":"unavailable","error_message":"m"}}""",
        """{"type":"advisor_tool_result","tool_use_id":"st_1","content":{"type":"advisor_result","text":"Do.","stop_reason":"end_turn"}}""", """{"type":"advisor_tool_result","tool_use_id":"st_1","content":{"type":"advisor_redacted_result","encrypted_content":"ENC"}}""", """{"type":"advisor_tool_result","tool_use_id":"st_1","content":{"type":"advisor_tool_result_error","error_code":"overloaded"}}""",
        """{"type":"fallback","from":{"model":"claude-opus-5-5"},"to":{"model":"claude-opus-5","x":1},"trigger":{"type":"refusal"}}""", """{"type":"fallback","from":{"model":"claude-opus-5-5"}}""",
        """{"type":"made_up_block","a":[1,{"b":null}],"c":1.50,"d":true,"e":"words, more"}""", """{"no":"type"}""", """{"type":7}""", "\"words\"", "[]", "7",
        // Without a kind, or with one thing that is not what it should be: which of its shapes it fits is counted.
        """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"return_code":0,"stdout":"out"}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"return_code":0,"encrypted_stdout":"E","stderr":""}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"stderr":"e"}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"content":[{"file_id":"f"}],"return_code":1.5}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"content":[{"type":"code_execution_output"}],"error_code":"x"}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"content":[1,{"file_id":"f"}],"stdout":"o"}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"content":["x"],"error_code":"x"}}""", """{"type":"code_execution_tool_result","tool_use_id":"st_1","content":{"return_code":2,"error_code":7}}""", """{"type":"bash_code_execution_tool_result","tool_use_id":"st_1","content":{"return_code":3}}""", """{"type":"bash_code_execution_tool_result","tool_use_id":"st_1","content":{"content":[{"file_id":"f"}]}}""", """{"type":"bash_code_execution_tool_result","tool_use_id":"st_1","content":{"content":[{"type":"bash_code_execution_output","file_id":"f"},{"file_id":"g"}],"error_code":"x"}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"is_file_update":true}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"is_file_update":"true","error_code":"x"}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"is_file_update":false,"content":"c","file_type":"text"}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"lines":["a","b"]}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"lines":["a"],"error_code":"x"}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"lines":["a","b"],"error_code":"x"}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"num_lines":1}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"old_start":1,"new_start":2}}""", """{"type":"text_editor_code_execution_tool_result","tool_use_id":"st_1","content":{"total_lines":1.0,"new_lines":1}}""", """{"type":"tool_search_tool_result","tool_use_id":"st_1","content":{"tool_references":[{"tool_name":"t"}]}}""", """{"type":"tool_search_tool_result","tool_use_id":"st_1","content":{"tool_references":[{"type":"tool_reference"}],"error_code":"x"}}""", """{"type":"tool_search_tool_result","tool_use_id":"st_1","content":{"tool_references":[],"error_message":"m"}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"content":{"title":"T","source":{"type":"text"}}}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"content":{"type":"document","title":"T"},"error_code":"x"}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"content":{"citations":{"enabled":true}},"error_code":"x"}}""", """{"type":"web_fetch_tool_result","tool_use_id":"st_1","content":{"content":{"citations":{"enabled":"yes"}},"error_code":"x"}}""", """{"type":"web_search_tool_result","tool_use_id":"st_1","content":[1]}""", """{"type":"web_search_tool_result","tool_use_id":"st_1","content":[{"type":"web_search_result","title":"N"},"x"]}""", """{"type":"thinking","thinking":"a\\b\"/\n\r\t\b\f\u0001","signature":"S\/T"}""",
    )

    private val calls = listOf("""{"q":"newt","n":1.50,"e":1e2}""", "", " ", "{\"q\":\"ne", "[1]", "7", "{\"a\":1} more", "{\"a\":1,\"a\":2}", "{\"a\":01}", "not json", "{\"a\":\"\\ud83c\\udccf\\u00e9\\n\\u001B/\"}", "{\"big\":12345678901234567890,\"far\":1e400,\"zero\":-0,\"low\":-0.0,\"small\":1.0E-7}")

    private val answers: List<Pair<String, String>> = buildList {
        fun one(name: String, events: List<String>) = add(name to events.joinToString("") { ev(it) })
        one("words", whole(block(0, EMPTY, said(0, "Made-"), said(0, "up."), said(0, ""))))
        one("a thought, then words, then more", whole(block(0, THINKS, thought(0, "Hm"), thought(0, ""), thought(0, " so."), sealed(0, "SEAL")), block(1, EMPTY, said(1, "One.")), block(2, EMPTY, said(2, "Two."))))
        one("a call", whole(block(0, EMPTY, said(0, "Looking.")), block(1, """{"type":"tool_use","id":"tu_1","name":"made_up_tool","input":{}}""", typed(1, ""), typed(1, "{\"q\": \"ne"), typed(1, "wt\"}")), reason = "tool_use"))
        // Another model takes over part-way (B632), and an answer that holds what the library does not know.
        val over = kinds.first { "\"fallback\"" in it && "\"to\"" in it }
        val again = over.replace("\"model\":\"claude-opus-5\"", "\"model\":\"made-up-3\"")
        fun tool(i: Int) = block(i, """{"type":"tool_use","id":"tu_$i","name":"made_up_tool","input":{}}""", typed(i, "{}"))
        one("taken over", whole(block(0, THINKS, thought(0, "Hm"), sealed(0, "S")), block(1, EMPTY, said(1, "Half")), tool(2), block(3, over), block(4, THINKS, thought(4, "So"), sealed(4, "S")), block(5, EMPTY, said(5, "whole.")), tool(6), reason = "tool_use"))
        one("taken over twice", whole(block(0, EMPTY, said(0, "One.")), block(1, over), tool(2), block(3, EMPTY, said(3, "Two.")), block(4, again), block(5, EMPTY, said(5, "Three.")), tool(6)))
        one("taken over after a search", whole(block(0, searched, typed(0, "{\"query\":\"newt\"}")), block(1, results), block(2, searched.replace("st_1", "st_7"), typed(2, "{\"query\":\"eft\"}")), block(3, results.replace("st_1", "st_8")), block(4, over), block(5, EMPTY, said(5, "x"))))
        one("taken over by nobody in particular", whole(block(0, over.replace("\"model\":\"claude-opus-5\"", "\"model\":\" \"")), block(1, EMPTY, said(1, "x"))))
        one("taken over, and nothing after", whole(tool(0), block(1, over), reason = "refusal"))
        one("a block of no known name", whole(block(0, """{"type":"made_up_block","n":1}"""), block(1, EMPTY, said(1, "x"))))
        for ((i, c) in calls.withIndex()) one("a call's input $i", whole(block(0, """{"type":"tool_use","id":"tu_1","name":"made_up_tool","input":{},"caller":{"type":"direct"},"toolset_name":null}""", typed(0, c)), reason = "tool_use"))
        one("a call with no input at all", whole(block(0, """{"type":"tool_use","id":"tu_1","name":"made_up_tool","input":{}}""")))
        one("a call that never ended", listOf(start(), begin(0, """{"type":"tool_use","id":"tu_1","name":"made_up_tool","input":{"kept":1.0}}"""), typed(0, "{\"lost\":1}"), why("max_tokens"), STOP))
        one("words that never ended", listOf(start(), begin(0, EMPTY), said(0, "Half"), why("max_tokens"), STOP))
        one("the web searched", whole(block(0, searched, typed(0, "{\"query\":\"newt\"}")), block(1, results), block(2, """{"type":"text","text":"","citations":[]}""", cited.let { delta(2, it) }, said(2, "A newt."), delta(2, cited)), reason = "pause_turn"))
        for ((i, q) in listOf("{\"url\":\"https://example.org/\"}", "{\"query\":null}", "{\"query\":[1],\"url\":\"u\"}", "{\"query\":7}", "{}", "{\"url\":{}}").withIndex()) one("a page asked for $i", whole(block(0, """{"type":"server_tool_use","id":"st_1","name":"web_fetch","input":{}}""", typed(0, q))))
        one("the advisor asked", whole(block(0, """{"type":"server_tool_use","id":"st_2","name":"advisor","input":{}}""", typed(0, "")), block(1, """{"type":"advisor_tool_result","tool_use_id":"st_2","content":{"type":"advisor_redacted_result","encrypted_content":"ENC-2"}}"""), block(2, EMPTY, said(2, "Planned.")),
            usage = """{"output_tokens":9,"iterations":[{"type":"message","input_tokens":1,"output_tokens":2,"cache_read_input_tokens":0,"cache_creation_input_tokens":0},{"type":"advisor_message","model":"claude-opus-5-5","input_tokens":2000,"output_tokens":100,"cache_read_input_tokens":3,"cache_creation_input_tokens":4},{"type":"advisor_message","model":"claude-opus-5","input_tokens":20,"output_tokens":10,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}]}"""))
        for ((i, it) in listOf("null", "[]", "7", "[7]", "[{}]", "[{\"type\":\"made_up\"}]", "[{\"type\":\"advisor_message\"}]", "[{\"type\":\"advisor_message\",\"model\":\"made-up\",\"input_tokens\":1,\"output_tokens\":1,\"cache_read_input_tokens\":0,\"cache_creation_input_tokens\":0}]", "[{\"type\":\"advisor_message\",\"input_tokens\":1,\"output_tokens\":1,\"cache_read_input_tokens\":0,\"cache_creation_input_tokens\":0}]", "[{\"type\":\"advisor_message\",\"model\":\"claude-opus-5\",\"input_tokens\":1,\"output_tokens\":1}]").withIndex()) one("the advisor's count $i", whole(block(0, """{"type":"text","text":"x"}"""), usage = """{"output_tokens":9,"iterations":$it}"""))
        for ((i, k) in kinds.withIndex()) one("a block $i", whole(block(0, k), block(1, EMPTY, said(1, "After."))))
        for ((i, k) in kinds.take(12).withIndex()) one("words for a block $i", whole(block(0, k, said(0, "added"))))
        for ((i, k) in kinds.take(12).withIndex()) one("a thought for a block $i", whole(block(0, k, thought(0, "added"), sealed(0, "S"))))
        for ((i, k) in kinds.withIndex()) (runCatching { parsed(k) }.getOrNull() as? JsonObject)?.let { swapped(it, JsonObject(emptyMap())) }?.forEachIndexed { n, odd -> one("an object for word $n of block $i", whole(block(0, "$odd"), block(1, EMPTY, said(1, "After.")))) }
        for ((i, k) in kinds.take(12).withIndex()) one("a citation for a block $i", whole(block(0, k, delta(0, cited))))
        for ((i, d) in listOf("""{"type":"made_up_delta","x":1}""", """{"type":"text_delta"}""", """{"type":"text_delta","text":null}""", """{"type":"text_delta","text":{"a":1}}""", """{"type":"text_delta","text":true}""", """{"type":"text_delta","text":false}""", """{"type":"text_delta","text":7.5}""", """{"type":"text_delta","text":[1]}""", """{"type":"text_delta","text":"\b\f\r\t\/\\"}""", """{"type":"citations_delta"}""", """{"type":"citations_delta","citation":{"type":"made_up"}}""", """{"type":"citations_delta","citation":7}""", """{"type":"signature_delta","signature":"S"}""", """{"type":"input_json_delta","partial_json":"{}"}""", """{"type":"input_json_delta"}""", "7", "null").withIndex()) one("a change $i", whole(block(0, EMPTY, delta(0, d), said(0, "x"))))
        for ((i, r) in listOf(null, "end_turn", "stop_sequence", "max_tokens", "tool_use", "pause_turn", "refusal", "model_context_window_exceeded", "made_up", "").withIndex()) { one("stopped $i, with words", whole(block(0, EMPTY, said(0, "x")), reason = r)); one("stopped $i, with none", whole(reason = r)); one("stopped $i, with a thought", whole(block(0, THINKS, thought(0, "x")), reason = r)) }
        one("a full window, with a call", whole(block(0, """{"type":"tool_use","id":"tu_1","name":"made_up_tool","input":{}}""", typed(0, "{}")), reason = "model_context_window_exceeded"))
        for ((i, d) in listOf("{\"stop_sequence\":\"x\"}", "{\"stop_details\":null}", "{\"container\":null}", "{}").withIndex()) one("an end before any start $i", listOf("""{"type":"message_delta","delta":$d,"usage":{}}""", STOP))
        one("two reasons, the last kept", listOf(start(), why("tool_use"), why("max_tokens"), STOP))
        one("a reason, then none said", listOf(start(), why("tool_use"), """{"type":"message_delta","delta":{},"usage":{}}""", STOP))
        one("a reason, then taken back", listOf(start(), why("tool_use"), why(null), STOP))
        for ((i, d) in listOf("""{"stop_reason":7}""", """{"stop_sequence":"x","stop_details":null}""", """{"stop_sequence":7}""", """{"stop_details":{"type":"refusal","category":"x"}}""", """{"stop_details":"x"}""", """{"container":{"id":"c"}}""", """{"container":[]}""", "null", "[]").withIndex()) one("an end $i", listOf(start(), """{"type":"message_delta","delta":$d,"usage":{"output_tokens":1}}""", STOP))
        for ((i, u) in listOf("""{"output_tokens":5,"input_tokens":6,"cache_read_input_tokens":7,"cache_creation_input_tokens":8,"server_tool_use":{"web_search_requests":1}}""", """{"output_tokens":null}""", """{"output_tokens":1.5}""", """{"output_tokens":"5"}""", """{"input_tokens":null,"cache_read_input_tokens":null}""", """{"server_tool_use":7}""", "null", "7").withIndex()) one("a count at the end $i", whole(usage = u))
        for ((i, u) in listOf("""{"input_tokens":1,"output_tokens":2}""", """{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":null,"cache_creation_input_tokens":null}""", "{}", """{"input_tokens":"1","output_tokens":2}""", "null", "7", """{"input_tokens":1,"output_tokens":2,"cache_read_input_tokens":"x"}""").withIndex()) one("a count at the start $i", listOf(start(u), """{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{}}""", STOP))
        for ((i, m) in listOf("null", "7", "{}", """{"usage":{"input_tokens":1,"output_tokens":2}}""", """{"model":7,"usage":{"input_tokens":1,"output_tokens":2}}""", """{"model":null,"stop_reason":"refusal","usage":{"input_tokens":1,"output_tokens":2}}""").withIndex()) one("a message $i", listOf("""{"type":"message_start","message":$m}""", STOP))
        one("nothing but an end", listOf(STOP)); one("no start", listOf(begin(0, EMPTY), said(0, "x"), end(0), why("end_turn"), STOP)); one("two starts", listOf(start(), start(), STOP)); one("more after the end", whole() + why("end_turn"))
        one("a block twice", listOf(start(), begin(0, EMPTY), begin(0, EMPTY))); one("a change to no block", listOf(start(), said(3, "x"))); one("an end to no block", listOf(start(), end(3)))
        one("a fallback, and an advisor's end to no start", listOf(begin(0, kinds.first { "\"fallback\"" in it })))
        one("blocks out of order", listOf(start(), begin(2, EMPTY), said(2, "Third."), begin(0, EMPTY), said(0, "First."), said(2, " More."), end(2), end(0), begin(-1, """{"type":"text","text":"Before."}"""), why("end_turn"), STOP))
        for ((i, e) in listOf("""{"type":"content_block_start","content_block":$EMPTY}""", """{"type":"content_block_start","index":"0","content_block":$EMPTY}""", """{"type":"content_block_start","index":0.0,"content_block":$EMPTY}""", """{"type":"content_block_start","index":0}""", """{"type":"content_block_delta","index":0}""", """{"type":"content_block_stop"}""", """{"type":"message_start"}""", """{"type":"message_delta"}""", """{"type":"made_up"}""", "{}", "[]", "7", "null", "\"x\"").withIndex()) add("an event with a part missing $i" to ev(start()) + ev(begin(0, EMPTY)) + ev(e, "message_delta"))
        // The lines themselves.
        val plain = whole(block(0, EMPTY, said(0, "Made-up.")))
        fun with(at: Int, more: String) = plain.take(at).joinToString("") { ev(it) } + more + plain.drop(at).joinToString("") { ev(it) }
        for ((i, more) in listOf(
            ev("""{"type":"ping"}"""), ": a comment\n\n", ev("""{"type":"made_up_event","x":1}"""), "\n\n", "id: 7\nretry: 100\n\n", "id: 7\n\n", "data: {\"type\":\"message_stop\"}\n\n", "event:message_stop\ndata:{\"type\":\"ping\"}\n\n", "event: user.message\ndata: {\"type\":\"user.message\"}\n\n", "event: message_delta\n\n", "event\ndata\n\n", "event: message_delta\ndata: \n\n",
            "event: message_delta\ndata: {\"type\":\n\n", "event: message_delta\ndata: {\"type\"x\n\n", "event: message_delta\ndata: {\"type\":\"ping\n\n", "event: message_delta\ndata: tru\n\n", "event: ping\ndata: {\n\n", "event: message_delta\ndata: {\"a\":1.\n\n", "event: message_delta\ndata: [1,\n\n", "event: message_delta\ndata: {\"timeout\":1}\n\n",
            ev("""{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"""), ev("""{"type":"error","error":{"type":"made_up_error","message":"No."}}"""), *listOf("api_error", "timeout_error", "rate_limit_error", "invalid_request_error", "authentication_error", "billing_error", "permission_error", "not_found_error", "request_too_large").map { ev("""{"type":"error","error":{"type":"$it","message":"No."}}""") }.toTypedArray(), "event: error\ndata: not json\n\n", "event: error\n\n", "event: error\ndata: {\"n\":1.50, \"s\":\"\\u001b\\u00e9\"} more\n\n", "event: error\ndata: null\n\n", "event: error\ndata: timeout\n\n", "event: first\nevent: message_delta\ndata: {\n\n", "event:  message_delta\ndata: {\n\n",
        ).withIndex()) for (at in listOf(0, 3)) add("a line put in $i, at $at" to with(at, more))
        val sample = "{\"a\" : [1.5, \"b\\u00e9\\n\", {\"c\":true}, -2e+3, []],\"d\":null, \"e\":{}}"
        for (n in 1..sample.length) add("an event cut after $n" to with(3, "event: message_delta\ndata: ${sample.take(n)}\n\n"))
        for ((i, j) in listOf("[1,]", "{\"a\":1,}", "[1 2]", "{\"a\" 1}", "{a:1}", "[+1]", "[.5]", "[1.e2]", "[1e]", "[-]", "[00]", "[-0.0]", "['a']", "[\"\\x\"]", "[\"\\u12g4\"]", "[\"a\tb\"]", "[nul]", "[nullx]", "[NaN]", "[1x]", "1x", "1 x", "\ufeff{}", "[\"\\ud83c\\udccf\"]", "[${"1".repeat(1001)}]", "[${"1".repeat(1000)}]", "[${"[],".repeat(1200)}{}]", "[${"{},".repeat(1200)}[]]", "a_b", "\$x", "x\$ y", "[a_b]", "[tru?]", "{ \"a\" : [ 1 , 2 ] , \"b\" : { \"c\" : 1 } } ", "[\n1\t,\r2 ]", "{\"a\"\t:\n1 , \"b\" x", "[".repeat(1001), "[".repeat(1000) + "]".repeat(1000), "[1}", "{\"a\":1]", "/* x */ {}").withIndex()) add("an event that is no JSON $i" to with(3, "event: message_delta\ndata: $j\n\n"))
        add("an event over three lines" to with(3, "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\ndata: \"index\":0,\ndata:\"delta\":{\"type\":\"text_delta\",\"text\":\"Over\"}}\n\n"))
        add("a text over two lines" to with(3, "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Ov\ndata: er\"}}\n\n"))
        add("the data before its name" to with(3, "data: ${said(0, "Before.")}\nevent: content_block_delta\n\n"))
        val text = plain.joinToString("") { ev(it) }
        for (n in listOf(0, 5, 30, 200, 330, text.length - 60, text.length - 25, text.length - 1)) add("cut after $n" to text.take(n))
    }

    private fun answered(name: String, text: String, model: String, advised: Boolean, status: Int = 200, cut: Boolean = false, refused: Boolean = false, base: String? = null): ParityCase {
        val request = TurnRequest("s", listOf(ChatTurn.user("q")), emptyList(), model = model, advisor = if (advised) "claude-opus-5-5" else null)
        val events = MadeUpAnthropic(baseUrl = base).turn(request, MadeUpAnthropic.Recorded(status, text, if (cut) "made-up end" else null, if (refused) "made-up refusal" else null))
        return ParityCase(
            name,
            buildJsonObject { put("op", "turn"); put("model", model); put("advised", advised); put("status", status); put("text", text); put("cut", cut); put("refused", refused); base?.let { put("base", it) } },
            JsonArray(events.map(ParityAiWire::eventJson)),
        )
    }

    private fun listed(name: String, pages: List<Pair<Int, String>>): ParityCase {
        val made = MadeUpAnthropic()
        val got = made.models(pages.map { (s, t) -> MadeUpAnthropic.Recorded(s, t) })
        return ParityCase(
            name,
            buildJsonObject { put("op", "models"); put("pages", JsonArray(pages.map { (s, t) -> JsonArray(listOf(JsonPrimitive(s), JsonPrimitive(t))) })) },
            buildJsonObject { put("asked", JsonArray(made.sent.map { JsonPrimitive("${it.method} ${it.url}") })); put("models", got.getOrNull()?.let { l -> JsonArray(l.map(::JsonPrimitive)) } ?: JsonNull); put("why", got.exceptionOrNull()?.message) },
        )
    }

    /** An answer put together from [r], most of it whole. */
    private fun madeUp(r: SplitMix): String {
        val events = mutableListOf(start(model = listOf("claude-opus-5-5", "made-up")[r.below(2)]))
        repeat(r.below(5)) { i ->
            events += when (r.below(6)) {
                0, 1 -> block(i, EMPTY, *Array(r.below(4)) { said(i, listOf("Made-", "up", ".", "", " \n", "\u00e9\ud83c\udccf")[r.below(6)]) })
                2 -> block(i, THINKS, thought(i, "So"), thought(i, "."), sealed(i, "S$i"))
                3 -> block(i, """{"type":"tool_use","id":"tu_$i","name":"made_up_tool","input":{}}""", *calls[r.below(calls.size)].chunked(1 + r.below(9)).map { typed(i, it) }.toTypedArray())
                4 -> block(i, searched, typed(i, listOf("{\"query\":\"newt\"}", "{\"url\":\"u\"}", "{}")[r.below(3)]))
                else -> block(i, kinds[r.below(kinds.size)])
            }
        }
        events += why(listOf("end_turn", "tool_use", "refusal", "max_tokens", "pause_turn", null)[r.below(6)])
        events += STOP
        when (r.below(8)) {
            0 -> events.removeAt(r.below(events.size))
            1 -> { val a = r.below(events.size); val e = events.removeAt(a); events.add(r.below(events.size + 1), e) }
            2 -> events.add(r.below(events.size), events[r.below(events.size)])
            3, 4, 5 -> { val a = r.below(events.size); val names = Regex("\"type\":\"([^\"]*)\"").find(events[a])!!.groupValues[1]; return events.withIndex().joinToString("") { (i, e) -> if (i == a) ev(ParityStir.document(r, e, 1 + r.below(2)), names) else ev(e) } }
        }
        val text = events.joinToString("") { ev(it) }
        return if (r.below(10) == 0) text.take(r.below(text.length)) else text
    }

    private fun streams(): List<ParityCase> = buildList {
        val r = SplitMix(67_703)
        for ((name, text) in answers) for (advised in listOf(false, true)) add(answered("$name${if (advised) ", advised" else ""}", text, "claude-opus-5-5", advised))
        for ((i, text) in listOf(answers[0].second, answers[1].second.take(700), "").withIndex()) for (advised in listOf(false, true)) add(answered("broken off $i, advised $advised", text, "claude-opus-5-5", advised, cut = true))
        for (advised in listOf(false, true)) add(answered("never got through, advised $advised", "", "made-up", advised, refused = true))
        // Whose address it is that did not answer (B633).
        for (base in listOf("https://claude.example/v1", "http://127.0.0.1:8080", " ")) for (advised in listOf(false, true)) {
            add(answered("never got through at $base, advised $advised", "", "made-up", advised, refused = true, base = base))
            add(answered("broken off at $base, advised $advised", answers[1].second.take(700), "claude-opus-5-5", advised, cut = true, base = base))
        }
        val said = listOf("""{"type":"error","error":{"type":"made_up_error","message":"Made-up."}}""", "", " ", "<html>No.</html>", "{\"a\":1} more", "null", "{\"a\":1.50}\n", "7", """ { "error" : { "message" : "a\b\f\r\t\/\\\"b" , "n" : [ 1 , { "z" : 2 , "a" : [ ] } ] } , "b" : null } """)
        for (s in listOf(400, 401, 403, 404, 408, 413, 422, 429, 499, 500, 503, 529, 302)) for ((i, t) in said.withIndex()) if (i == 0 || s in listOf(401, 500)) add(answered("answered $s, $i", t, "claude-sonnet-5-5", i % 2 == 1, status = s))
        // Refused at its start, it is what its status says, whatever kind it names.
        for (s in listOf(400, 500)) for (k in listOf("authentication_error", "overloaded_error")) add(answered("answered $s, a kind of its own $k", """{"type":"error","error":{"type":"$k","message":"Made-up."}}""", "claude-sonnet-5-5", false, status = s))
        repeat(120) { i -> add(answered("made up $i", madeUp(r), listOf("claude-opus-5-5", "made-up")[i % 2], i % 3 == 0)) }
        ParityStir.drawn("anthropic's answers", ::madeUp).forEachIndexed { i, t -> add(answered("drawn $i", t, "claude-opus-5-5", i % 3 == 0)) }

        fun page(ids: List<String>, more: String, last: String) = """{"data":[${ids.joinToString(",") { "{\"type\":\"model\",\"id\":\"$it\",\"display_name\":\"x\",\"created_at\":\"2099-01-01T00:00:00Z\"}" }}],"has_more":$more,"first_id":"f","last_id":$last}"""
        val one = page(listOf("made-a", "made-b"), "false", "\"made-b\"")
        for ((i, pages) in listOf(
            listOf(200 to one), listOf(200 to page(listOf("made-a"), "true", "\"made a/&+\""), 200 to page(listOf("made-b"), "true", "\"made-b\""), 200 to page(listOf("made-c"), "false", "null")),
            listOf(200 to page(listOf("made-a"), "true", "null")), listOf(200 to page(listOf("made-a"), "true", "\"AZaz09.-*_~ +/\u00e9=%\""), 200 to one), listOf(200 to page(listOf("made-a"), "null", "\"x\""), 200 to page(emptyList(), "true", "\"y\"")), listOf(200 to page(emptyList(), "true", "\"x\"")),
            listOf(200 to "{}"), listOf(200 to ""), listOf(200 to "["), listOf(200 to "[]"), listOf(200 to "{\"data\":[{\"name\":\"x\"}]}"), listOf(200 to "{\"data\":7}"), listOf(200 to "{\"data\":[{\"id\":\"made-a\"}],\"has_more\":\"yes\"}"), listOf(200 to "{\"data\":[{\"id\":\"made-a\"}],\"last_id\":7}"), listOf(200 to "$one more"),
            listOf(401 to said[0]), listOf(500 to ""), listOf(200 to page(listOf("made-a"), "true", "\"x\""), 429 to said[0]),
        ).withIndex()) add(listed("the models $i", pages))
    }
}
