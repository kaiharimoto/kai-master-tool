package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Queued
import com.kaiharimoto.mastertool.core.ai.QueuedWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.take
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.long
import kotlinx.serialization.json.put

/*
 * R6.1a, `ai-loop`: `AgentLoop` driven by a made-up backend and a made-up host, on the test dispatcher's clock, so a
 * retry's wait is time read, not spent. Each case is a script: the rounds the backend answers (its events in order,
 * one round a call), the answers the host gives each call (or what it throws), what the person queues and when, the
 * loop's settings, and where the person's Stop cancels the run (`take`, which cancels the flow at the k-th event).
 * The answer is every event in order with the clock beside it, every request the backend was asked (the history it
 * was sent, the session it was told to resume, whether it was handed the queue), every call the host ran, and how
 * often the queue was read. The backend's `now` counts up from 100.
 */
internal object ParityAiLoop {
    fun lanes(): List<ParityLane> = listOf(loop())

    private val sessionJson = ParityAiSession.sessionJson

    private fun turnText(t: ChatTurn): String = ParityAiSession.turnText(t)

    private fun turnsText(ts: List<ChatTurn>): String = ParityAiSession.turnsText(ts)

    private fun partText(p: Part): String = sessionJson.encodeToString(Part.serializer(), p)

    private fun usageText(u: Usage): String = sessionJson.encodeToString(Usage.serializer(), u)

    /** A tool's throw, named for its class as the loop says it. */
    private class MadeUpFailure(message: String?) : Exception(message)

    private fun eventJson(e: AgentEvent): JsonObject = buildJsonObject {
        when (e) {
            is AgentEvent.Text -> { put("k", "Text"); put("text", e.delta) }
            is AgentEvent.Reasoning -> { put("k", "Reasoning"); put("text", e.delta) }
            is AgentEvent.Status -> { put("k", "Status"); put("text", e.text) }
            is AgentEvent.Notice -> { put("k", "Notice"); put("text", e.text) }
            is AgentEvent.Session -> { put("k", "Session"); put("id", e.id) }
            is AgentEvent.Appended -> { put("k", "Appended"); put("turn", turnText(e.turn)) }
            AgentEvent.Retrying -> put("k", "Retrying")
            is AgentEvent.Taken -> { put("k", "Taken"); put("left", e.left) }
            is AgentEvent.ToolRunning -> { put("k", "ToolRunning"); put("call", partText(e.call)) }
            is AgentEvent.ToolDone -> { put("k", "ToolDone"); put("result", partText(e.result)); put("pictures", e.result.pictures.size) }
            is AgentEvent.ToolSeen -> { put("k", "ToolSeen"); put("name", e.name); put("summary", e.summary) }
            is AgentEvent.Round -> { put("k", "Round"); put("usage", usageText(e.usage)); put("measured", e.measured); put("served", e.served) }
            is AgentEvent.Done -> { put("k", "Done"); put("stop", e.stop.name); put("usage", usageText(e.usage)); put("outOfSteps", e.outOfSteps); put("served", e.served) }
            is AgentEvent.Failed -> { put("k", "Failed"); put("message", e.message); put("auth", e.auth); put("retryable", e.retryable) }
        }
    }

    private fun str(o: JsonObject, k: String): String = o.getValue(k).jsonPrimitive.content

    private fun opt(o: JsonObject, k: String): String? = (o[k] as? JsonPrimitive)?.takeUnless { it is JsonNull }?.content

    /** A backend event of the script, as the backend makes it. */
    private fun backendEvent(o: JsonObject): BackendEvent? = when (str(o, "k")) {
        "text" -> BackendEvent.TextDelta(str(o, "text"))
        "reasoning" -> BackendEvent.ReasoningDelta(str(o, "text"))
        "status" -> BackendEvent.Status(str(o, "text"))
        "seen" -> BackendEvent.ToolSeen(str(o, "name"), str(o, "summary"))
        "session" -> BackendEvent.Session(str(o, "id"))
        "finished" -> BackendEvent.Finished(
            StopReason.valueOf(str(o, "stop")),
            opt(o, "turn")?.let { sessionJson.decodeFromString(ChatTurn.serializer(), it) },
            opt(o, "usage")?.let { sessionJson.decodeFromString(Usage.serializer(), it) },
            opt(o, "text") ?: "",
            opt(o, "served") ?: "",
        )
        "asks" -> BackendEvent.AsksToWait(o.getValue("seconds").jsonPrimitive.long)
        "failed" -> BackendEvent.Failed(str(o, "message"), o.getValue("auth").jsonPrimitive.boolean, o.getValue("retryable").jsonPrimitive.boolean)
        "taken" -> BackendEvent.Taken(o["left"]?.jsonPrimitive?.int ?: 0)
        "spent" -> BackendEvent.Spent(sessionJson.decodeFromString(Usage.serializer(), str(o, "usage")))
        "lost" -> BackendEvent.Lost(opt(o, "usage")?.let { sessionJson.decodeFromString(Usage.serializer(), it) }, o.getValue("whole").jsonPrimitive.boolean)
        "delivered" -> BackendEvent.Delivered(sessionJson.decodeFromString(ChatTurn.serializer(), str(o, "turn")))
        else -> null
    }

    private fun run(script: JsonObject): JsonObject {
        val requests = mutableListOf<JsonObject>()
        val toolCalls = mutableListOf<String>()
        val events = mutableListOf<JsonObject>()
        var inboxCalls = 0
        val rounds = script.getValue("rounds").jsonArray
        var round = 0
        val ownLoop = script.getValue("runsOwnLoop").jsonPrimitive.boolean
        val midRun = (script["takesQueueMidRun"] as? JsonPrimitive)?.takeUnless { it is JsonNull }?.boolean
        val backend = object : ModelBackend {
            override val runsOwnLoop = ownLoop
            override val takesQueueMidRun: Boolean get() = midRun ?: !ownLoop

            override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                requests += buildJsonObject {
                    put("history", turnsText(request.history))
                    put("resume", request.resume?.let(::JsonPrimitive) ?: JsonNull)
                    put("handed", request.inbox != null)
                }
                val r = rounds.getOrNull(round++)?.jsonArray ?: JsonArray(emptyList())
                for (e in r) {
                    val o = e.jsonObject
                    if (str(o, "k") == "deliver") {
                        val q = request.inbox?.invoke().orEmpty()
                        if (q.isNotEmpty()) emit(BackendEvent.Delivered(QueuedWords.turn(q, at = 50)))
                    } else {
                        emit(backendEvent(o)!!)
                    }
                }
            }
        }
        val answers = script.getValue("answers").jsonObject
        val host = ToolRunner { call ->
            toolCalls += call.id
            val a = answers[call.id]?.jsonObject
            when {
                a == null -> Part.ToolResult(call.id, call.name, "ok:${call.name}")
                "throws" in a -> throw MadeUpFailure(opt(a, "throws"))
                else -> Part.ToolResult(
                    call.id, call.name, str(a, "content"), isError = a["isError"]?.jsonPrimitive?.boolean ?: false,
                    summary = opt(a, "summary") ?: "",
                    pictures = (a["pictures"] as? JsonArray)?.map { Part.Image(it.jsonPrimitive.content, "image/png") }.orEmpty(),
                )
            }
        }
        val queue = (script["inbox"] as? JsonArray)?.map { l -> l.jsonArray.map { Queued(it.jsonPrimitive.content) } }
        val inbox: (() -> List<Queued>)? = queue?.let { q -> { q.getOrNull(inboxCalls++).orEmpty() } }
        var clock = 100L
        val together = script.getValue("together").jsonArray.map { it.jsonPrimitive.content }.toSet()
        val loop = AgentLoop(
            backend, host,
            maxSteps = script.getValue("maxSteps").jsonPrimitive.int,
            now = { clock++ },
            retryDelays = script.getValue("retryDelays").jsonArray.map { it.jsonPrimitive.long },
            budget = script.getValue("budget").jsonPrimitive.int,
            together = { it.name in together },
            inbox = inbox,
            resultCap = script.getValue("resultCap").jsonPrimitive.int,
            pruneKeep = script.getValue("pruneKeep").jsonPrimitive.int,
            pruneTo = script.getValue("pruneTo").jsonPrimitive.int,
            shorten = if ((script["shorten"] as? JsonPrimitive)?.content == "dropFirst") ({ h: List<ChatTurn> -> h.drop(1) }) else null,
        )
        val r = script.getValue("request").jsonObject
        val request = TurnRequest(
            system = str(r, "system"),
            history = sessionJson.decodeFromString(ListSerializer(ChatTurn.serializer()), str(r, "history")),
            tools = r.getValue("tools").jsonArray.map { t ->
                val o = t.jsonObject
                ToolSpec(str(o, "name"), str(o, "description"), Json.parseToJsonElement(str(o, "schema")).jsonObject, ToolGroup.APP)
            },
            resume = opt(r, "resume"),
        )
        val stopAfter = (script["stopAfter"] as? JsonPrimitive)?.takeUnless { it is JsonNull }?.int
        runTest {
            val flowOf = loop.run(request).let { f -> if (stopAfter != null) f.take(stopAfter) else f }
            flowOf.collect { e ->
                events += buildJsonObject { put("at", testScheduler.currentTime); put("event", eventJson(e)) }
            }
        }
        return buildJsonObject {
            put("events", JsonArray(events))
            put("requests", JsonArray(requests))
            put("toolCalls", JsonArray(toolCalls.map(::JsonPrimitive)))
            put("inboxCalls", inboxCalls)
        }
    }

    // ---- the scripts' pieces -------------------------------------------------------------------------------------

    private fun use(id: String, name: String = "made_up_tool", input: String = "{}") =
        Part.ToolUse(id, name, Json.parseToJsonElement(input).jsonObject)

    private fun calls(vararg uses: Part.ToolUse, text: String = "") =
        ChatTurn(Role.ASSISTANT, (if (text.isEmpty()) emptyList() else listOf(Part.Text(text))) + uses.toList(), at = 7)

    private fun finished(stop: String, turn: ChatTurn? = null, usage: Usage? = null, text: String = "", served: String = "") = buildJsonObject {
        put("k", "finished")
        put("stop", stop)
        // A number no serializer writes, as a model may have said it (B1097).
        put("turn", turn?.let { JsonPrimitive(turnText(it).replace("\"@endless@\"", "1e400")) } ?: JsonNull)
        put("usage", usage?.let { JsonPrimitive(usageText(it)) } ?: JsonNull)
        put("text", text)
        put("served", served)
    }

    private fun words(k: String, text: String) = buildJsonObject { put("k", k); put("text", text) }
    private fun failed(message: String, retryable: Boolean = false, auth: Boolean = false) =
        buildJsonObject { put("k", "failed"); put("message", message); put("auth", auth); put("retryable", retryable) }
    private fun session(id: String) = buildJsonObject { put("k", "session"); put("id", id) }
    private val deliver = buildJsonObject { put("k", "deliver") }
    private val taken = buildJsonObject { put("k", "taken") }
    private fun spent(usage: Usage) = buildJsonObject {
        put("k", "spent")
        put("usage", sessionJson.encodeToString(Usage.serializer(), usage))
    }
    private fun lost(usage: Usage?, whole: Boolean) = buildJsonObject {
        put("k", "lost")
        put("usage", usage?.let { JsonPrimitive(sessionJson.encodeToString(Usage.serializer(), it)) } ?: JsonNull)
        put("whole", whole)
    }
    private fun end(text: String = "Made-up answer.", usage: Usage? = null, served: String = "") =
        finished("END", ChatTurn.assistant(text, 9), usage, served = served)

    private fun round(vararg events: JsonObject): JsonArray = JsonArray(events.toList())

    private val firstMessage = listOf(ChatTurn.user("Made-up question.", "Made-up page.", 1))

    private val longHistory = firstMessage + listOf(
        calls(use("h1")),
        ChatTurn(Role.USER, listOf(Part.ToolResult("h1", "made_up_tool", "x".repeat(2000))), at = 2),
        calls(use("h2")),
        ChatTurn(Role.USER, listOf(Part.ToolResult("h2", "made_up_tool", "y".repeat(900))), at = 3),
        ChatTurn.assistant("Made-up middle.", 4),
        ChatTurn.user("Made-up follow-up.", null, 5),
    )

    private val tool = ToolSpec("made_up_tool", "Made up.", com.kaiharimoto.mastertool.core.ai.schema { string("q", "Q") }, ToolGroup.APP)

    private fun script(
        rounds: List<JsonArray>,
        answers: JsonObject = JsonObject(emptyMap()),
        runsOwnLoop: Boolean = false,
        takesQueueMidRun: Boolean? = null,
        maxSteps: Int = AgentLoop.MAX_STEPS,
        budget: Int = 0,
        retryDelays: List<Long> = listOf(1_000, 4_000),
        together: List<String> = emptyList(),
        inbox: List<List<String>>? = null,
        resultCap: Int = 16_000,
        pruneKeep: Int = AgentLoop.PRUNE_KEEP,
        pruneTo: Int = 600,
        history: List<ChatTurn> = firstMessage,
        resume: String? = null,
        stopAfter: Int? = null,
        shorten: String? = null,
    ): JsonObject = buildJsonObject {
        put("op", "run")
        put("rounds", JsonArray(rounds))
        put("answers", answers)
        put("runsOwnLoop", runsOwnLoop)
        put("takesQueueMidRun", takesQueueMidRun?.let(::JsonPrimitive) ?: JsonNull)
        put("maxSteps", maxSteps)
        put("budget", budget)
        put("retryDelays", buildJsonArray { retryDelays.forEach { add(JsonPrimitive(it)) } })
        put("together", buildJsonArray { together.forEach { add(JsonPrimitive(it)) } })
        put("inbox", inbox?.let { JsonArray(it.map { l -> JsonArray(l.map(::JsonPrimitive)) }) } ?: JsonNull)
        put("resultCap", resultCap)
        put("pruneKeep", pruneKeep)
        put("pruneTo", pruneTo)
        put("shorten", shorten?.let(::JsonPrimitive) ?: JsonNull)
        put("stopAfter", stopAfter?.let(::JsonPrimitive) ?: JsonNull)
        put("request", buildJsonObject {
            put("system", "Made-up instructions.")
            put("history", turnsText(history))
            put("tools", JsonArray(listOf(tool).map { t -> buildJsonObject { put("name", t.name); put("description", t.description); put("schema", t.schema.toString()) } }))
            put("resume", resume?.let(::JsonPrimitive) ?: JsonNull)
        })
    }

    private fun answer(content: String, isError: Boolean = false, summary: String = "", pictures: List<String> = emptyList()): JsonObject = buildJsonObject {
        put("content", content)
        put("isError", isError)
        put("summary", summary)
        put("pictures", JsonArray(pictures.map(::JsonPrimitive)))
    }

    private fun throws(message: String?): JsonObject = buildJsonObject { put("throws", message?.let(::JsonPrimitive) ?: JsonNull) }

    private fun answers(vararg pairs: Pair<String, JsonObject>): JsonObject = JsonObject(pairs.toMap())

    private fun loop(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        fun case(name: String, s: JsonObject) {
            cases += ParityCase(name, s, run(s))
        }
        val u1 = Usage(100, 20, 5, 1, null, 0)
        val u2 = Usage(150, 30, 7, 0, 0.25, 3)
        val toolRound = round(words("text", "Looking."), finished("TOOL_USE", calls(use("c1"), use("c2", input = """{"q":"x","n":1.50}""")), u1, served = "model-a"))

        // Answers.
        case("a plain answer", script(listOf(round(words("text", "Made-"), words("text", "up."), words("reasoning", "thinking"), words("status", "busy"), end(usage = u1, served = "model-a")))))
        case("an answer kept by the provider, its words alone", script(listOf(round(finished("END", text = "Made-up words.", usage = u1)))))
        case("an answer with no turn and blank words", script(listOf(round(finished("END", text = "  ")))))
        case("no answer at all", script(listOf(round(words("text", "x")))))
        case("no round scripted", script(emptyList()))
        case("a refusal", script(listOf(round(finished("REFUSAL", ChatTurn.assistant("No.", 3))))))
        case("a tool seen and a session", script(listOf(round(buildJsonObject { put("k", "seen"); put("name", "web_search"); put("summary", "made-up search") }, session("cli-1"), end()))))
        // Tools.
        case("a round of tools, then an answer", script(listOf(toolRound, round(end(usage = u2, served = ""))), answers("c1" to answer("one", summary = "Made-up one."), "c2" to answer("two", isError = true))))
        case("tools asked with an end", script(listOf(round(finished("END", calls(use("c1")))))))
        case("tool use with no calls", script(listOf(round(finished("TOOL_USE", ChatTurn.assistant("No calls.", 3))))))
        case("cut off asking for tools", script(listOf(round(finished("MAX_TOKENS", calls(use("c1"), text = "Half"))))))
        case("cut off answering", script(listOf(round(finished("MAX_TOKENS", ChatTurn.assistant("Half an ans", 3))))))
        case("cut off with no turn", script(listOf(round(finished("MAX_TOKENS")))))
        case("paused, then on", script(listOf(round(finished("PAUSED", ChatTurn.assistant("Searching...", 3), u1)), round(end(usage = u2)))))
        case("paused, its own loop", script(listOf(round(finished("PAUSED", ChatTurn.assistant("Searching...", 3)))), runsOwnLoop = true))
        case("its own loop with calls", script(listOf(round(finished("TOOL_USE", calls(use("c1")), u1, served = "model-b"))), runsOwnLoop = true))
        case("a result past the cap", script(listOf(round(finished("TOOL_USE", calls(use("c1")))), round(end())), answers("c1" to answer("z".repeat(50) + "\u00e9".repeat(30))), resultCap = 40))
        case("a tool that throws", script(listOf(round(finished("TOOL_USE", calls(use("c1"), use("c2")))), round(end())), answers("c1" to throws("Made-up failure."), "c2" to throws(null))))
        case("pictures with the results", script(listOf(round(finished("TOOL_USE", calls(use("c1"), use("c2"), use("c3")))), round(end())), answers("c1" to answer("one", pictures = listOf("a.png", "b.png")), "c3" to answer("three", pictures = listOf("c.png")))))
        case(
            "calls run together in runs of four",
            script(
                listOf(round(finished("TOOL_USE", calls(use("a", "t"), use("b", "t"), use("c", "x"), use("d", "t"), use("e", "t"), use("f", "t"), use("g", "t"), use("h", "t"), use("i", "t")))), round(end())),
                together = listOf("t"),
            ),
        )
        val endless = """{"n":[1,"@endless@"],"q":"x"}"""
        case("a number that cannot be kept", script(listOf(round(finished("TOOL_USE", calls(use("a"), use("b", input = endless), use("c")))), round(end()))))
        case("and among calls run together", script(listOf(round(finished("TOOL_USE", calls(use("a", "t"), use("b", "t", endless), use("c", "t"), use("d", "t")))), round(end())), together = listOf("t")))
        case("the steps run out", script(List(3) { toolRound }, maxSteps = 2))
        case("no steps at all", script(listOf(round(end())), maxSteps = 0))
        // Failures and retries.
        case("a failure", script(listOf(round(failed("Made-up failure.", auth = true)))))
        case("busy twice, then an answer", script(listOf(round(failed("busy", retryable = true)), round(failed("busy", retryable = true)), round(end()))))
        case("busy three times", script(listOf(round(failed("busy", retryable = true)), round(failed("busy", retryable = true)), round(failed("busy again", retryable = true)))))
        // One that says for how long: waited for a minute at the most, and past that said.
        fun asks(seconds: Long) = buildJsonObject { put("k", "asks"); put("seconds", seconds) }
        for (seconds in listOf(0L, 1L, 2L, 60L, 61L, 119L, 120L, 3_600L, 7_199L, 7_200L, 90_000L)) {
            case("asked to wait $seconds seconds", script(listOf(round(asks(seconds), failed("busy.", retryable = true)), round(failed("busy", retryable = true)), round(end()))))
        }
        case("asked to wait long after words", script(listOf(round(words("text", "Half"), asks(300), failed("busy", retryable = true)), round(end()))))
        case("asked to wait long, not worth another try", script(listOf(round(asks(300), failed("no", auth = true)), round(end()))))
        case("asked to wait long, its own loop", script(listOf(round(asks(300), failed("busy", retryable = true)), round(end())), runsOwnLoop = true))
        // An answer that holds nothing: said, but after a round of tools, where the work was the answer.
        val nothing = finished("END", ChatTurn(Role.ASSISTANT, listOf(Part.Reasoning("Hm."), Part.Text(" ")), 9), u1)
        case("nothing at all", script(listOf(round(nothing))))
        case("nothing at all, its own loop", script(listOf(round(nothing)), runsOwnLoop = true))
        case("nothing at all after tools", script(listOf(toolRound, round(nothing))))
        case("busy after words", script(listOf(round(words("text", "Half"), failed("busy", retryable = true)), round(end()))))
        case("busy, no waits allowed", script(listOf(round(failed("busy", retryable = true)), round(end())), retryDelays = emptyList()))
        case("out of the turns it was given, its own loop", script(listOf(round(words("text", "a"), finished("MAX_TOKENS", usage = u1, text = "So far.", served = "model-b"))), runsOwnLoop = true, maxSteps = 7))
        case("out of the turns it was given, no words", script(listOf(round(finished("MAX_TOKENS", usage = u1))), runsOwnLoop = true))
        case("spent, then tried again", script(listOf(round(spent(u1), failed("busy", retryable = true)), round(end(usage = u1)))))
        // Begun on, and paid for: never asked again by itself, and what is not known of its cost is said.
        for ((what, of) in listOf("whole" to lost(u1, true), "in part" to lost(u1, false), "not at all" to lost(null, false))) {
            case("lost, its cost known $what", script(listOf(round(words("reasoning", "Hm."), of, failed("busy.", retryable = true)), round(end(usage = u1)))))
        }
        case("lost as it was too long", script(listOf(round(lost(u1, false), failed("prompt is too long")), round(end())), history = longHistory))
        case("spent, then failed, its own loop", script(listOf(round(taken, words("text", "a"), spent(u1), failed("busy", retryable = true)), round(end())), runsOwnLoop = true))
        val but = buildJsonObject { put("k", "taken"); put("left", 1) }
        case("taken but for the last, its own loop", script(listOf(round(taken, but, words("text", "a"))), runsOwnLoop = true))
        case("busy, its own loop", script(listOf(round(failed("busy", retryable = true)), round(end())), runsOwnLoop = true))
        case("too long, shortened once", script(listOf(round(failed("Prompt is too long: 9 tokens")), round(failed("prompt is too long", retryable = true)), round(end())), history = longHistory))
        case("too long, nothing to shorten", script(listOf(round(failed("context length exceeded", retryable = true)), round(end()))))
        case("too long after words", script(listOf(round(words("reasoning", "x"), words("text", "a"), failed("prompt is too long")), round(end())), history = longHistory))
        case("too long, its own loop", script(listOf(round(failed("prompt is too long")), round(end())), history = longHistory, runsOwnLoop = true))
        case("a failure after the session moved", script(listOf(round(session("s9"), failed("busy", retryable = true)), round(end())), resume = "s1"))
        // The window.
        case("over the budget", script(listOf(toolRound, round(end())), history = longHistory, budget = 400))
        case("over the budget, keeping two", script(listOf(toolRound, round(end())), history = longHistory, budget = 400, pruneKeep = 2, pruneTo = 50))
        case("under the budget", script(listOf(round(end())), history = longHistory, budget = 100_000))
        case("over the budget, its own loop", script(listOf(round(end())), history = longHistory, budget = 10, runsOwnLoop = true))
        case("over the budget, nothing to cut", script(listOf(round(end())), budget = 1))
        case("the lab's shortening", script(listOf(toolRound, round(end())), history = longHistory, shorten = "dropFirst"))
        case(
            "over the budget twice",
            script(listOf(toolRound, round(end())), answers("c1" to answer("w".repeat(3000)), "c2" to answer("v".repeat(3000))), history = longHistory, budget = 400, pruneKeep = 0, pruneTo = 100),
        )
        // A history whose estimate lies between the share of the window that prunes and the window itself, with a result
        // the pruning shortens.
        val estimate = Compaction.estimate("Made-up instructions.", longHistory, listOf(tool))
        case(
            "between the prune share and the window",
            script(listOf(round(end())), history = longHistory, budget = (estimate / 0.9).toInt(), pruneKeep = 0, pruneTo = 50),
        )
        // The queue.
        case("queued while the tools ran", script(listOf(toolRound, round(end())), inbox = listOf(listOf("Made-up queued.", "And more."))))
        case("queued on the second round", script(listOf(toolRound, toolRound, round(end())), inbox = listOf(emptyList(), listOf("Later words."))))
        case("queued, the answer with no tools", script(listOf(round(end())), inbox = listOf(listOf("Unread."))))
        case("a command-line app reading the queue", script(listOf(round(words("text", "a"), deliver, deliver, finished("END", text = "done"))), runsOwnLoop = true, takesQueueMidRun = true, inbox = listOf(listOf("Mid-run words."), emptyList())))
        case("a command-line app that cannot", script(listOf(round(deliver, finished("END", text = "done"))), runsOwnLoop = true, inbox = listOf(listOf("Kept."))))
        case("an API handed nothing", script(listOf(round(deliver, end())), inbox = listOf(listOf("Taken by the loop."))))
        case("delivered to an API", script(listOf(round(buildJsonObject { put("k", "delivered"); put("turn", turnText(QueuedWords.turn(listOf(Queued("odd")), 3))) }, end()))))
        case(
            "delivered, then a round of tools",
            script(listOf(round(buildJsonObject { put("k", "delivered"); put("turn", turnText(QueuedWords.turn(listOf(Queued("odd")), 3))) }, finished("TOOL_USE", calls(use("c1")))), round(end()))),
        )
        case("an answer and a failure in one round", script(listOf(round(end(), failed("Made-up late failure.")))))
        // The session moves.
        case("a session over two rounds", script(listOf(round(session("s2"), finished("TOOL_USE", calls(use("c1")))), round(session("s3"), end())), resume = "s1"))
        // The person's Stop, at each kind of place.
        for (k in listOf(1, 2, 3, 4, 5, 6, 7, 8, 9)) {
            case("stopped after $k events", script(listOf(toolRound, round(words("text", "Then."), end(usage = u2))), stopAfter = k))
        }
        case("stopped at a retry", script(listOf(round(failed("busy", retryable = true)), round(end())), stopAfter = 1))
        case("stopped at a notice", script(listOf(toolRound, round(end())), history = longHistory, budget = 400, stopAfter = 1))
        case("stopped mid-delivery", script(listOf(round(deliver, words("text", "after"), finished("END", text = "done"))), runsOwnLoop = true, takesQueueMidRun = true, inbox = listOf(listOf("Mid.")), stopAfter = 1))

        // What a call that never got its result is told.
        val call = use("u1", "made_up_tool")
        val ran = Part.ToolResult("u1", "made_up_tool", "ran")
        for (r in listOf(null, ran)) for (running in listOf(false, true)) for (stopped in listOf(false, true)) {
            cases += ParityCase(
                "unanswered: ${if (r == null) "none" else "ran"}, running $running, stopped $stopped",
                buildJsonObject { put("op", "unanswered"); put("call", partText(call)); put("ran", r?.let { JsonPrimitive(partText(it)) } ?: JsonNull); put("running", running); put("stopped", stopped) },
                buildJsonObject { put("result", partText(AgentLoop.unanswered(call, r, running, stopped))) },
            )
        }
        cases += ParityCase(
            "the loop's constants",
            buildJsonObject { put("op", "constants") },
            buildJsonObject {
                put("maxSteps", AgentLoop.MAX_STEPS)
                put("pruneAt", ParityJson.double(AgentLoop.PRUNE_AT))
                put("pruneKeep", AgentLoop.PRUNE_KEEP)
                put("together", AgentLoop.TOGETHER)
                put("cutAnswer", AgentLoop.CUT_ANSWER)
                put("cutCalls", AgentLoop.CUT_CALLS)
            },
        )
        return ParityLane("ai-loop", "com.kaiharimoto.mastertool.core.ai.AgentLoop", cases)
    }
}
