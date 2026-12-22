package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ContextBreakdown
import com.kaiharimoto.mastertool.core.ai.ContextWindows
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.schema
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.ai.trace.RunTracer
import com.kaiharimoto.mastertool.core.ai.trace.TraceBook
import com.kaiharimoto.mastertool.core.ai.trace.TraceWords
import com.kaiharimoto.mastertool.core.ai.trace.traced
import com.kaiharimoto.mastertool.core.ai.trace.tracedTurn
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.take
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/*
 * R6.1a, `ai-trace`: a run's trace as its events pass (`traced`, `tracedTurn`: finished, stopped by the person, or thrown
 * out of), the tracer's own steps, a day's file read leniently and strictly, the days kept, a work's session hashed,
 * and runs in words, costed at the list prices `Prices` holds (Kotlin's own table, its model ids the only real ones
 * here). `ai-windows`: a model's window by its name (the families `ContextWindows` reads are Kotlin's own list), a
 * number of tokens in words, and what fills a conversation's window, memory marked as `MemoryBudget` marks it.
 */
internal object ParityAiTrace {
    fun lanes(): List<ParityLane> = listOf(trace(), windows())

    private val sessionJson = ParityAiSession.sessionJson

    private fun opt(s: String?): JsonElement = s?.let(::JsonPrimitive) ?: JsonNull

    private class MadeUpFailure(message: String?) : Exception(message)

    private fun usage(u: Usage): String = sessionJson.encodeToString(Usage.serializer(), u)

    /** An event of a run, as the lane writes it to both sides. */
    private fun agentEvent(e: JsonObject): AgentEvent {
        fun s(k: String) = (e.getValue(k) as JsonPrimitive).content
        fun b(k: String) = s(k) == "true"
        return when (s("k")) {
            "Round" -> AgentEvent.Round(sessionJson.decodeFromString(Usage.serializer(), s("usage")), b("measured"), s("served"))
            "Retrying" -> AgentEvent.Retrying
            "ToolRunning" -> AgentEvent.ToolRunning(Part.ToolUse(s("id"), s("name"), JsonObject(emptyMap())))
            "ToolDone" -> AgentEvent.ToolDone(Part.ToolResult(s("id"), s("name"), s("content"), isError = b("isError")))
            "Done" -> AgentEvent.Done(StopReason.valueOf(s("stop")), sessionJson.decodeFromString(Usage.serializer(), s("usage")), b("outOfSteps"), s("served"))
            "Failed" -> AgentEvent.Failed(s("message"), auth = false)
            "Text" -> AgentEvent.Text(s("text"))
            else -> error("no event ${s("k")}")
        }
    }

    private fun backendEvent(e: JsonObject): BackendEvent {
        fun s(k: String) = (e.getValue(k) as JsonPrimitive).content
        return when (s("k")) {
            "Finished" -> BackendEvent.Finished(StopReason.END, null, (e["usage"] as? JsonPrimitive)?.takeUnless { it is JsonNull }?.let { sessionJson.decodeFromString(Usage.serializer(), it.content) }, served = s("served"))
            "Failed" -> BackendEvent.Failed(s("message"))
            "TextDelta" -> BackendEvent.TextDelta(s("text"))
            else -> error("no event ${s("k")}")
        }
    }

    private fun round(u: Usage, served: String = "") = buildJsonObject { put("k", "Round"); put("usage", usage(u)); put("measured", true); put("served", served) }
    private fun running(id: String, name: String) = buildJsonObject { put("k", "ToolRunning"); put("id", id); put("name", name) }
    private fun done(id: String, name: String, content: String, isError: Boolean = false) = buildJsonObject { put("k", "ToolDone"); put("id", id); put("name", name); put("content", content); put("isError", isError) }
    private fun finished(u: Usage, outOfSteps: Boolean = false, served: String = "") = buildJsonObject { put("k", "Done"); put("stop", "END"); put("usage", usage(u)); put("outOfSteps", outOfSteps); put("served", served) }
    private fun failed(m: String) = buildJsonObject { put("k", "Failed"); put("message", m) }
    private val retrying = buildJsonObject { put("k", "Retrying") }
    private fun text(t: String) = buildJsonObject { put("k", "Text"); put("text", t) }

    /** The run traced as the loop's flow is: each event at the clock, the trace kept as the flow ends. */
    private fun traceRun(
        tracer: Map<String, String>, events: List<JsonObject>, stopAfter: Int?, throwAfter: Int?, throwMessage: String?, turn: Boolean,
    ): JsonObject {
        val t = RunTracer(tracer.getValue("id"), tracer.getValue("session"), tracer.getValue("mode"), tracer.getValue("provider"), tracer.getValue("model"), 1000)
        var clock = 1000L
        val now = { clock += 10; clock }
        var kept: RunTrace? = null
        var threw = false
        runBlocking {
            try {
                if (turn) {
                    val f = flow { events.forEachIndexed { i, e -> if (throwAfter == i) throw MadeUpFailure(throwMessage); emit(backendEvent(e)) }; if (throwAfter == events.size) throw MadeUpFailure(throwMessage) }
                    val traced = f.tracedTurn(t, now) { kept = it }
                    (if (stopAfter != null) traced.take(stopAfter) else traced).collect { }
                } else {
                    val f = flow { events.forEachIndexed { i, e -> if (throwAfter == i) throw MadeUpFailure(throwMessage); emit(agentEvent(e)) }; if (throwAfter == events.size) throw MadeUpFailure(throwMessage) }
                    val traced = f.traced(t, now) { kept = it }
                    (if (stopAfter != null) traced.take(stopAfter) else traced).collect { }
                }
            } catch (e: MadeUpFailure) {
                threw = true
            }
        }
        val k = kept!!
        return buildJsonObject {
            put("line", TraceBook.line(k))
            put("ms", k.ms)
            put("refusals", k.refusals)
            put("toolErrors", k.toolErrors)
            put("words", TraceWords.run(k))
            put("live", TraceBook.line(t.live()))
            put("threw", threw)
        }
    }

    private fun trace(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        val madeUp = mapOf("id" to "s1-1", "session" to "s1", "mode" to "chat", "provider" to "made-up", "model" to "model-a")
        // A model of Kotlin's own price table, so the trace is costed: the only real ids in this lane.
        val priced = madeUp + mapOf("provider" to "anthropic", "model" to "claude-opus-5-5")
        val u1 = Usage(1200, 300, 5000, 100)
        val u2 = Usage(800, 50)
        val runs = listOf(
            "a run with tools" to listOf(round(u1, "model-b"), running("c1", "made_up_tool"), done("c1", "made_up_tool", "ok \u00e9"), running("c2", "edit_deck"), done("c2", "edit_deck", ToolTiers.DENIED, true), round(u2), finished(u1 + u2)),
            "a refusal by the tier" to listOf(running("c1", "web_fetch"), done("c1", "web_fetch", ToolTiers.offWords(ToolSpec("web_fetch", "", schema { }, ToolGroup.LOOK)), true), finished(Usage())),
            "a tool that failed" to listOf(running("c1", ""), done("c1", "named_late", "The app failed.", true), finished(Usage())),
            "a result with no start" to listOf(done("c9", "made_up_tool", "late"), finished(Usage())),
            "a call started twice" to listOf(running("c1", "a"), running("c1", "b"), done("c1", "c", "x"), finished(Usage())),
            "retries and a failure" to listOf(retrying, retrying, failed("Made-up " + "overload ".repeat(60))),
            "out of steps" to listOf(round(u1), finished(u1, outOfSteps = true)),
            "a total larger than the rounds" to listOf(round(u2), finished(Usage(5000, 500, costUsd = 0.75))),
            "a total smaller than the rounds" to listOf(round(u1), finished(Usage(10, 1, costUsd = 0.01))),
            "a total with no cost" to listOf(round(u1.copy(costUsd = 0.5)), finished(Usage(99999, 9))),
            "served said at the end" to listOf(round(u1, "model-b"), finished(u1, served = "model-c")),
            "blank served" to listOf(round(u1, "model-b"), finished(u1, served = " ")),
            "words only" to listOf(text("x"), text("y")),
            "a failure, then words" to listOf(failed("Made-up failure."), text("y")),
            "a denial not marked an error" to listOf(running("c1", "t"), done("c1", "t", ToolTiers.DENIED, false), finished(Usage())),
            "served a priced model" to listOf(round(u1, "claude-sonnet-5-5"), finished(u1)),
            "nothing" to emptyList(),
        )
        for ((name, events) in runs) for ((tName, tracer) in listOf("made up" to madeUp, "priced" to priced)) {
            val endings = listOf(Triple(null, null, null as String?), Triple(2, null, null), Triple(null, 1, "Made-up throw."), Triple(null, events.size, null))
            for ((stopAfter, throwAfter, message) in endings) {
                if (stopAfter != null && stopAfter > events.size) continue
                if (throwAfter != null && throwAfter > events.size) continue
                val ending = when { stopAfter != null -> "stopped after $stopAfter"; throwAfter != null -> "thrown after $throwAfter${if (message == null) ", no message" else ""}"; else -> "completed" }
                cases += ParityCase(
                    "traced: $name, $tName, $ending",
                    buildJsonObject {
                        put("op", "traced")
                        put("tracer", JsonObject(tracer.mapValues { JsonPrimitive(it.value) }))
                        put("events", JsonArray(events))
                        put("stopAfter", stopAfter?.let(::JsonPrimitive) ?: JsonNull)
                        put("throwAfter", throwAfter?.let(::JsonPrimitive) ?: JsonNull)
                        put("throwMessage", opt(message))
                    },
                    traceRun(tracer, events, stopAfter, throwAfter, message, turn = false),
                )
            }
        }
        // A backend's turn traced on its own: a summary's.
        val turnRuns = listOf(
            "a summary" to listOf(buildJsonObject { put("k", "TextDelta"); put("text", "x") }, buildJsonObject { put("k", "Finished"); put("usage", usage(u1)); put("served", "model-d") }),
            "a summary with no usage" to listOf(buildJsonObject { put("k", "Finished"); put("usage", JsonNull); put("served", "") }),
            "a summary that failed" to listOf(buildJsonObject { put("k", "Failed"); put("message", "Made-up refusal.") }),
        )
        for ((name, events) in turnRuns) for ((stopAfter, throwAfter) in listOf(null to null, 1 to null, null to 0)) {
            cases += ParityCase(
                "traced turn: $name, ${stopAfter?.let { "stopped" } ?: throwAfter?.let { "thrown" } ?: "completed"}",
                buildJsonObject {
                    put("op", "tracedTurn")
                    put("tracer", JsonObject(priced.mapValues { JsonPrimitive(it.value) }))
                    put("events", JsonArray(events))
                    put("stopAfter", stopAfter?.let(::JsonPrimitive) ?: JsonNull)
                    put("throwAfter", throwAfter?.let(::JsonPrimitive) ?: JsonNull)
                    put("throwMessage", JsonNull)
                },
                traceRun(priced, events, stopAfter, throwAfter, null, turn = true),
            )
        }

        // A day's file, as H.8 wrote it and as later builds do.
        val h8 = """{"version":1,"id":"s1-5","session":"s1","mode":"chat","provider":"made-up","model":"model-a",""" +
            """"started":5,"ended":905,"rounds":[{"input":900,"output":40,"later":1}],"tools":[{"name":"card_info","ms":120,"chars":300},""" +
            """{"name":"edit_deck","failed":true,"refused":true}],"retries":1,"end":"done","usage":{"input":900,"output":40},""" +
            """"costUsd":0.0044,"later":2}"""
        val older = """{"version":1,"id":"s1-5","session":"s1","mode":"chat","provider":"claude-code","model":"made-up","started":5,"ended":905,"end":"done"}"""
        val newer = """{"id":"s2","served":"model-b","costUsd":1e-7,"usage":{"input":1,"advisorRead":2}}"""
        listOf(
            "H.8's line and a line no build reads" to "$h8\nnot a run\n",
            "a line from before the served model" to older,
            "the served model" to "$newer\n",
            "an unfinished last line" to "$h8\n{\"id\":\"s3\",\"rou",
            "an unreadable line in the middle" to "$h8\nnot a run\n$older\n",
            "blank lines" to "\n\n$older\n\n",
            "carriage returns" to "$older\r\n$newer\r\n",
            "a cost past a double" to """{"id":"s4","costUsd":1e999}""" + "\n",
            "an empty day" to "",
            *ParityStir.documents("runs", listOf(h8, older, newer)).chunked(3).mapIndexed { i, t -> "shaken ${i + 1}" to t.joinToString("\n") }.toTypedArray(),
        ).forEach { (name, text) ->
            cases += ParityCase(
                "day: $name",
                buildJsonObject { put("op", "day"); put("text", text) },
                buildJsonObject {
                    put("read", JsonArray(TraceBook.read(text).map { JsonPrimitive(TraceBook.line(it)) }))
                    put("strict", runCatching { JsonArray(TraceBook.readStrict(text).map { JsonPrimitive(TraceBook.line(it)) }) }.getOrElse { buildJsonObject { put("throws", true) } })
                    put("words", TraceWords.total(TraceBook.read(text)))
                    put("slowest", JsonArray(TraceWords.slowest(TraceBook.read(text)).map(::JsonPrimitive)))
                },
            )
        }
        // Several runs together, in words.
        val many = listOf(
            RunTrace(id = "a", rounds = List(3) { RunTrace.Round(1) }, tools = listOf(RunTrace.ToolCall("x", 1500), RunTrace.ToolCall("y", 200, refused = true, failed = true), RunTrace.ToolCall("x", 2500)), retries = 2, end = RunTrace.FAILED, costUsd = 0.004),
            RunTrace(id = "b", tools = listOf(RunTrace.ToolCall("z", 90_000), RunTrace.ToolCall("y", 100, failed = true)), costUsd = 123.456, end = RunTrace.DONE, started = 10, ended = 75_010, usage = Usage(1_234_567, 999)),
            RunTrace(id = "c", tools = listOf(RunTrace.ToolCall("w", 0)), end = RunTrace.STOPPED, retries = 1, started = 50, ended = 10, usage = Usage(999, 1000)),
            RunTrace(id = "d", end = "", usage = Usage(Long.MAX_VALUE / 2, 0, Long.MAX_VALUE / 2), costUsd = 0.0),
        )
        for (n in listOf(0, 1, 2, 5)) {
            cases += ParityCase(
                "together, the slowest $n",
                buildJsonObject { put("op", "together"); put("runs", JsonArray(many.map { JsonPrimitive(TraceBook.line(it)) })); put("n", n) },
                buildJsonObject {
                    put("total", TraceWords.total(many))
                    put("slowest", JsonArray(TraceWords.slowest(many, n).map(::JsonPrimitive)))
                    put("each", JsonArray(many.map { JsonPrimitive(TraceWords.run(it)) }))
                },
            )
        }
        // Seconds and tokens in words.
        for (ms in listOf(-5L, 0, 999, 1000, 1049, 1050, 1234, 9950, 59_949, 59_950, 59_999, 60_000, 61_500, 3_600_000, 86_400_123)) {
            cases += ParityCase("seconds $ms", buildJsonObject { put("op", "seconds"); put("ms", ms) }, buildJsonObject { put("words", TraceWords.seconds(ms)) })
        }
        for (n in listOf(-1L, 0, 999, 1000, 1049, 1050, 9_999, 99_949, 999_949, 999_950, 1_000_000, 1_049_999, 1_050_000, 12_345_678, 999_999_999_999, 1_000_000_000_000_000)) {
            cases += ParityCase("tokens $n", buildJsonObject { put("op", "tokens"); put("n", n) }, buildJsonObject { put("words", TraceWords.tokens(n)); put("window", ContextWindows.words(n)) })
        }
        // A work's session, and the days kept.
        listOf("course" to "metafy-made-up-guide", "course" to "", "study" to "\u00e9\u4e2d\ud83d\ude00", "x" to "a".repeat(100)).forEach { (kind, id) ->
            cases += ParityCase("session $kind '${id.take(12)}'", buildJsonObject { put("op", "session"); put("kind", kind); put("id", id) }, buildJsonObject { put("session", TraceBook.session(kind, id)) })
        }
        val files = listOf("2026-12-01.jsonl", "2026-12-02.jsonl", "2026-12-03.jsonl", "2026-11-30.jsonl", "notes.txt", "2026-13-01.jsonl", "1970-01-01.jsonl", "1970-01-02.jsonl", "x.jsonl", "2026-12-17.jsonl")
        for (today in listOf("2026-12-17", "2026-12-16", "2027-01-01", "1970-01-16", "not a day", "2026-02-30")) {
            cases += ParityCase(
                "stale on $today",
                buildJsonObject { put("op", "stale"); put("files", JsonArray(files.map(::JsonPrimitive))); put("today", today) },
                buildJsonObject { put("stale", JsonArray(TraceBook.stale(files, today).map(::JsonPrimitive))); put("file", TraceBook.file(today)) },
            )
        }
        for (day in listOf("1970-01-01", "0000-01-15", "2000-02-29", "2000-03-01", "1969-12-31", "0000-03-01", "-0001-12-31", "2026-12-17", "2026-00-01", "2026-13-01", "2026-12-32", "2026-1-5", "2026-12", "+2026-12-17", "a-b-c", "9999-12-31")) {
            val got = runCatching { TraceBook.dayNumber(day) }.getOrNull()
            cases += ParityCase("day number $day", buildJsonObject { put("op", "dayNumber"); put("day", day) }, buildJsonObject { put("n", got?.let(::JsonPrimitive) ?: JsonNull) })
        }
        // The list prices: Kotlin's own table.
        val priceIds = listOf(
            "anthropic" to "claude-opus-5-5", "anthropic" to "CLAUDE-OPUS-5-5", "anthropic" to "claude-haiku-4-5-20251001", "anthropic" to "models/claude-sonnet-5[1m]",
            "anthropic" to "claude-sonnet-4-6-latest", "anthropic" to "claude-haiku-5-5", "anthropic" to "claude-made-up", "anthropic" to " ",
            "openai" to "gpt-5", "openai" to "gpt-5-pro", "openai" to "openai/gpt-4o", "gemini" to "gemini-2.5-flash", "gemini" to "gpt-5",
            "made-up" to "claude-opus-5-5", "anthropic" to "claude-opus-5-5-20260101x", "anthropic" to "claude-opus-5-5-19990101",
        )
        val usages = listOf(Usage(1_000_000, 1_000_000, 1_000_000, 1_000_000), Usage(99_999, 10), Usage(100_001, 10), Usage(40_000, 0, 40_000, 20_001))
        for ((provider, model) in priceIds) {
            val p = Prices.of(provider, model)
            cases += ParityCase(
                "price $provider '$model'",
                buildJsonObject { put("op", "price"); put("provider", provider); put("model", model); put("usages", JsonArray(usages.map { JsonPrimitive(usage(it)) })) },
                buildJsonObject { put("costs", p?.let { price -> JsonArray(usages.map { ParityJson.double(Prices.cost(price, it)) }) } ?: JsonNull) },
            )
        }
        for (usd in listOf(0.0, -1.0, 0.004, 0.005, 0.0149, 1.8, 1.005, 99.994, 99.995, 100.0, 1234.5, 1_234_567.5, 9.999999e8)) {
            cases += ParityCase("dollars $usd", buildJsonObject { put("op", "dollars"); put("usd", ParityJson.double(usd)) }, buildJsonObject { put("words", Prices.dollars(usd)) })
        }
        cases += ParityCase(
            "constants",
            buildJsonObject { put("op", "constants") },
            buildJsonObject {
                put("version", RunTrace.VERSION); put("done", RunTrace.DONE); put("stopped", RunTrace.STOPPED); put("failed", RunTrace.FAILED)
                put("outOfSteps", RunTrace.OUT_OF_STEPS); put("failureMax", RunTrace.FAILURE_MAX); put("folder", TraceBook.FOLDER); put("keepDays", TraceBook.KEEP_DAYS)
                put("asOf", Prices.AS_OF)
            },
        )
        return ParityLane("ai-trace", "com.kaiharimoto.mastertool.core.ai.trace.RunTrace, RunTracer, TraceBook, TraceWords, traced; providers.Prices", cases)
    }

    private fun windows(): ParityLane {
        val cases = mutableListOf<ParityCase>()
        // Families are ContextWindows' own list; every model here is made up beside them.
        val models = listOf(
            "made-up[1m]", "MADE-UP-1M", "a-1m-context-model", "made-up", "claude-made-up", "gemini-made-up", "gpt-4.1-made-up", "gpt-5-made-up",
            "o3-made-up", "o4-made-up", "gpt-4o-made-up", "chatgpt-4o-made-up", "made-up-deepseek-x", "made-up-grok-4-x", "made-up-llama-4-x",
            "made-up-kimi", "made-up-moonshot", "made-up-mistral", "made-up-codestral", "made-up-qwen", "", "GPT-5-MADE-UP", "made-up-1m-x",
        )
        for (provider in listOf("anthropic", "claude-code", "gemini", "codex", "ollama", "made-up")) for (local in listOf(false, true)) {
            cases += ParityCase(
                "windows $provider${if (local) ", local" else ""}",
                buildJsonObject { put("op", "windows"); put("provider", provider); put("local", local); put("models", JsonArray(models.map(::JsonPrimitive))) },
                buildJsonObject { put("windows", JsonArray(models.map { JsonPrimitive(ContextWindows.of(provider, it, local)) })) },
            )
        }
        // A window's size in words, as the panel's head says it.
        val sizes = listOf(-1L, 0, 999, 1000, 1049, 1050, 1234, 9_999, 10_000, 99_949, 999_499, 999_500, 999_999, 1_000_000, 1_049_999, 1_050_000, 1_234_567, 12_000_000, 999_999_999_999)
        cases += ParityCase(
            "window sizes in words",
            buildJsonObject { put("op", "words"); put("sizes", JsonArray(sizes.map(::JsonPrimitive))) },
            buildJsonObject { put("words", JsonArray(sizes.map { JsonPrimitive(ContextWindows.words(it)) })) },
        )
        // What fills the window.
        val system = "Made-up voice.\n## The rules of the game\nRules.\n## Memory\nNotes \u2026\n## Skills\nSkills.\n## This conversation\nMore."
        val memo = MemoryBudget.tagged("decks/d1.md", "  Made-up memory.\n ")
        val turns = listOf(
            ChatTurn(Role.USER, listOf(Part.Context("Page. $memo tail"), Part.Text("Question."), Part.Image("f", "m")), at = 1),
            ChatTurn(Role.ASSISTANT, listOf(Part.Reasoning("thought"), Part.Text("Answer."), Part.ToolUse("c1", "t", Json.parseToJsonElement("""{"q":"x"}""").jsonObject), Part.Opaque("p", "[]")), at = 2),
            ChatTurn(Role.USER, listOf(Part.ToolResult("c1", "t", "result " + "r".repeat(300)), Part.Activity("t", "s")), at = 3),
            ChatTurn(Role.USER, listOf(Part.Context("<memory file=\"x\">unclosed")), at = 4),
        )
        val tools = listOf(ToolSpec("t", "A made-up tool.", schema { string("q", "Q") }, ToolGroup.APP))
        val sessions = listOf(
            "every section" to AiSession("s1", system = system, turns = turns),
            "summarised" to AiSession("s2", system = system, turns = turns, summary = "Made-up summary.", summarized = 1, context = 4321),
            "no sections" to AiSession("s3", system = "Only a voice.", turns = turns.take(1)),
            "sections out of order" to AiSession("s4", system = "## Skills\nS.\n## Memory\nM.\n## The rules of the game\nR.", turns = emptyList()),
            "a section at the end" to AiSession("s5", system = "Voice ## Memory then nothing", turns = emptyList()),
            "empty" to AiSession("s6"),
        )
        for ((name, s) in sessions) for (measured in listOf(0L, -1, 1000, 77)) {
            cases += ParityCase(
                "breakdown: $name, measured $measured",
                buildJsonObject {
                    put("op", "breakdown")
                    put("session", sessionJson.encodeToString(AiSession.serializer(), s))
                    put("tools", JsonArray(tools.map { t -> buildJsonObject { put("name", t.name); put("description", t.description); put("schema", t.schema.toString()) } }))
                    put("measured", measured)
                },
                buildJsonObject {
                    put("slices", JsonArray(ContextBreakdown.of(s, tools, measured).map { buildJsonObject { put("label", it.label); put("tokens", it.tokens) } }))
                    put("total", ContextBreakdown.total(s, tools))
                    put("totalNoTools", ContextBreakdown.total(s, emptyList()))
                },
            )
        }
        listOf(
            "" to "", "x" to "a\nb", "d" to "  ", "\u00e9" to "\u4e2d\ud83d\ude00",
        ).forEachIndexed { i, (file, body) ->
            val tagged = MemoryBudget.tagged(file, body)
            cases += ParityCase(
                "tagged ${i + 1}",
                buildJsonObject { put("op", "tagged"); put("file", file); put("body", body) },
                buildJsonObject { put("tagged", tagged); put("chars", MemoryBudget.taggedChars("before $tagged after $tagged")) },
            )
        }
        listOf("", "no memory", "<memory file=\"a\">x</memory>", "<memory file=\"a\">open", "</memory><memory file=\"b\">\u00e9</memory>z<memory file=\"", "<memory file=\"a\"></memory></memory>").forEachIndexed { i, text ->
            cases += ParityCase("tagged chars ${i + 1}", buildJsonObject { put("op", "taggedChars"); put("text", text) }, buildJsonObject { put("chars", MemoryBudget.taggedChars(text)) })
        }
        return ParityLane("ai-windows", "com.kaiharimoto.mastertool.core.ai.ContextWindows, ContextBreakdown; memory.MemoryBudget.tagged, taggedChars", cases)
    }
}
