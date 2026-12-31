package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEngine
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.neue.ai.rootCutOff
import com.kaiharimoto.neue.ai.shutDown
import com.kaiharimoto.neue.ai.recheckMatchups
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedules
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.neue.ai.AiUsageTools
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.withContext
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.ai.crew.Route
import com.kaiharimoto.mastertool.core.ai.crew.Routes
import com.kaiharimoto.mastertool.core.ai.crew.RoutePrefs
import com.kaiharimoto.mastertool.core.ai.crew.ConsultBrief
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.ai.course.StudyRun
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import com.kaiharimoto.neue.ai.crew.Crews
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.neue.ai.forgetEverything
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.util.Collections
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Phase O, O.1 on the real app: the panel's conversation starts scouts through its tools, each works on a backend of its
 * own through the host — its role's tools alone — and their reports come back joined; the log is kept on disk.
 */
class CrewsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private suspend fun NeueHolders.tool(name: String, vararg args: Pair<String, Any>): Part.ToolResult =
        ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), name, buildJsonObject {
            args.forEach { (k, v) ->
                when (v) {
                    is Int -> put(k, v)
                    is List<*> -> put(k, JsonArray(v.map { JsonPrimitive(it.toString()) }))
                    else -> put(k, v.toString())
                }
            }
        }))

    /**
     * A scout's model: first it reaches for a tool (a read, then a write it may not hold), then it reports what its brief
     * asked — and every tool's answer it was handed is kept.
     */
    private class Scout(private val seen: MutableList<String>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val brief = request.history.first().text
            val answered = request.history.flatMap { it.toolResults }
            if (answered.isEmpty()) {
                val read = Part.ToolUse("r", "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash Blossom"))))
                val write = Part.ToolUse("w", "edit_deck", JsonObject(mapOf("add" to JsonPrimitive("Raigeki"))))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(read, write)), Usage(input = 100, output = 10)))
            } else {
                answered.forEach { seen += "${it.name}:${it.isError}:${it.content.take(80)}" }
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("**Found** report for: $brief"), Usage(input = 200, output = 30)))
            }
        }
    }

    @Test
    fun scoutsWorkAtOnceThroughTheHostAndTheirReportsJoin() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-crew", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val seen = Collections.synchronizedList(mutableListOf<String>())
        h.ai.agentBackends = { Scout(seen) }
        h.ai.session = AiSession("s-crew", turns = listOf(ChatTurn.user("Research three archetypes")))

        val ids = (1..3).map { n ->
            val r = h.tool("agent_spawn", "role" to "scout", "brief" to "archetype $n")
            assertTrue(!r.isError && r.content.startsWith("Started t$n"), r.content)
            "t$n"
        }
        val joined = h.tool("agent_wait", "seconds" to 60)
        assertTrue(!joined.isError, joined.content)
        ids.forEachIndexed { k, id -> assertTrue("$id (scout): done" in joined.content && "report for: archetype ${k + 1}" in joined.content, joined.content) }
        assertTrue("<untrusted" in joined.content, "a report is the agent's words, in an envelope")

        // Each scout read through the host, and was refused the write it does not hold.
        assertEquals(3, seen.count { it.startsWith("search_cards:false") }, "$seen")
        assertEquals(3, seen.count { it.startsWith("edit_deck:true") && "not one of a scout's tools" in it }, "$seen")

        // The crew as the panel shows it, and as the log on disk tells it.
        val shown = withTimeout(5_000) { while (h.ai.crews.shown["s-crew"]?.tasks?.all { it.state == TaskState.DONE } != true) delay(20); h.ai.crews.shown["s-crew"]!! }
        assertEquals(3, shown.tasks.size)
        assertTrue(shown.spent.output >= 3 * 40, "every round's use counted: ${shown.spent}")
        val dir = File(File(h.ai.files.root, CrewLog.FOLDER), "s-crew")
        fun ended() = dir.listFiles().orEmpty().filter { it.name.startsWith("log-") }.sumOf { f -> CrewLog.read(f.readText()).count { it.kind == "ended" } }
        withTimeout(5_000) { while (ended() < 3) delay(20) }
        // Deleting the conversation takes its crew's logs with it.
        h.ai.files.deleteSession("s-crew")
        assertTrue(!dir.exists(), "the crew's logs go with the conversation")

        // A role that does not exist is refused, with words.
        assertTrue(h.tool("agent_spawn", "role" to "wizard", "brief" to "x").isError)
        // The person's Stop stops the conversation's agents (nothing is running now: it is a no-op, never a crash).
        h.ai.stop()
    }

    /** A scout that never stops reaching for tools by itself: each round a read, and a dollar's use. */
    private class Spender : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val last = request.history.last().toolResults.firstOrNull()
            if (last != null && last.isError && "budget" in last.content) {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report: stopped by the budget."), Usage(input = 10, output = 10, costUsd = 0.01)))
            } else {
                val read = Part.ToolUse("r" + request.history.size, "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash " + request.history.size))))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(read)), Usage(input = 100, output = 10, costUsd = 1.0)))
            }
        }
    }

    /** What the provider may do by itself, and whether it is asked at all, follows the settings as they stand at each round (B1334, B1335). */
    @Test
    fun anAgentIsHeldToTheSettingsAtEveryRound() = runBlocking {
        val h = TestHolders.make(scope)
        val limited = TierCeiling(outward = TierPrefs.OFF)
        val changes: List<Triple<List<Boolean>, String?, (AiPrefs) -> AiPrefs>> = listOf(
            Triple(listOf(true, true), null) { it },
            Triple(listOf(true, false), null) { it.copy(tiers = it.tiers.copy(outward = TierPrefs.ASK)) },
            Triple(listOf(true, false), null) { p -> p.copy(connections = p.connections.map { it.copy(ceiling = limited) }) },
            Triple(listOf(true), HeldBackend.AI_OFF) { it.copy(enabled = false) },
            Triple(listOf(true), HeldBackend.REMOVED) { it.copy(connections = emptyList(), active = null) },
        )
        for ((n, change) in changes.withIndex()) {
            val (web, why, does) = change
            val conn = AiConnection("c-held-$n", "anthropic", model = "scripted")
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id, tiers = TierPrefs(outward = TierPrefs.ALLOW))) }
            val given = Collections.synchronizedList(mutableListOf<Boolean>())
            h.ai.agentBackends = {
                object : ModelBackend {
                    override val runsOwnLoop = false
                    override fun turn(request: TurnRequest) = flow {
                        given += request.serverWeb
                        if (request.history.none { it.toolResults.isNotEmpty() }) {
                            val read = Part.ToolUse("r", "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash"))))
                            emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(read)), Usage(input = 10, output = 10)))
                            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = does(it.ai)) } }
                        } else {
                            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report"), Usage(input = 10, output = 10)))
                        }
                    }
                }
            }
            val id = "s-held-$n-" + UUID.randomUUID()
            h.ai.session = AiSession(id, turns = listOf(ChatTurn.user("Read the lists")))
            assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "read").isError)
            val task = h.ai.crews.of(id).wait(listOf("t1"), all = true, timeoutMs = 30_000).single()
            assertEquals(web, given.toList(), "change $n")
            assertEquals(if (why == null) TaskState.DONE else TaskState.FAILED, task.state, "change $n")
            assertEquals(why.orEmpty(), task.why)
        }
    }

    /** Ai turned off stops all of it, in whichever conversation it began, waiting tasks too, and says so in one sentence (B1335). */
    @Test
    fun turningAiOffStopsAllOfIt() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-off", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) }
        val answering = AtomicInteger()
        h.ai.agentBackends = {
            object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest) = flow<BackendEvent> { answering.incrementAndGet(); awaitCancellation() }
            }
        }
        val ids = listOf("s-off-a-", "s-off-b-").map { it + UUID.randomUUID() }
        for (id in ids) {
            h.ai.session = AiSession(id, turns = listOf(ChatTurn.user("Read the lists")))
            assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "read").isError)
        }
        // Both at work: one that had not asked its model yet is refused by it, with Ai's being off as the why, and stopped by nobody.
        withTimeout(30_000) { while (answering.get() < ids.size) delay(5) }
        val scores = scope.launch { awaitCancellation() }
        withContext(Dispatchers.Main) {
            h.ai.evalJob = scores
            h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
            h.ai.shutDown()
        }
        assertTrue(scores.isCancelled)
        assertEquals("${h.ai.name} is off, which stopped 2 agents and Test scores.", h.neue.note?.message)
        for (id in ids) assertEquals(TaskState.CANCELLED, h.ai.crews.of(id).wait(listOf("t1"), all = true, timeoutMs = 30_000).single().state)
        // With nothing at work, nothing is said.
        withContext(Dispatchers.Main) {
            h.neue.note = null
            h.ai.shutDown()
        }
        assertEquals(null, h.neue.note)
    }

    @Test
    fun aCrewThePersonStartedStopsAtItsBudgetWithItsReports() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-budget", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Spender() }
        h.ai.session = AiSession("s-budget", turns = listOf(ChatTurn.user("Dig")))
        // Asked at four fifths, the person says go on.
        val profile = RunProfile.preset(RunProfile.LOOK_ONLY).copy(budget = RunBudget(RunBudget.DOLLARS, dollars = 3.0))
        h.ai.crews.begin("s-budget", profile)
        val answering = scope.launch { while (true) { h.ai.confirm?.reply(true); delay(20) } }
        val started = h.tool("agent_spawn", "role" to "scout", "brief" to "dig", "steps" to 40)
        assertTrue(!started.isError, started.content)
        val joined = h.tool("agent_wait", "seconds" to 60)
        answering.cancel()
        assertTrue("report" in joined.content.lowercase(), joined.content)
        // The panel's copy is folded off the crew's entries by a collector of its own: waited for, as the first crew test waits.
        val shown = withTimeout(5_000) { while (h.ai.crews.shown["s-budget"]?.let { it.limit != null && it.spent.costUsd != null } != true) delay(20); h.ai.crews.shown["s-budget"]!! }
        assertEquals(profile.sanitised(), shown.profile)
        assertTrue(shown.limit!!.startsWith("Its budget of \$3 is spent"), shown.limit)
        assertTrue(shown.spent.costUsd!! < 3.0 + 1.0 + 0.5, "the stop held: ${shown.spent.costUsd}")
        // Nothing more starts once it is spent.
        assertTrue(h.tool("agent_spawn", "role" to "scout", "brief" to "more").isError)
        h.ai.stop()
    }

    /**
     * O.2a's review, 4: the conversation's own Ask-first card and a crew's budget question asked while it waits are shown
     * one after the other, and both are answered — the second never takes the first's place.
     */
    @Test
    fun cardsWaitTheirTurnAndEveryOneIsAnswered() = runBlocking {
        val h = TestHolders.make(scope)
        val first = Confirm("Delete the deck?", "root's own card", action = "delete_deck")
        val second = Confirm("Go on with the crew?", "the budget's question", action = Crews.BUDGET_ACTION)
        val a = scope.async { h.ai.ask(first) }
        withTimeout(5_000) { while (h.ai.confirm !== first) delay(10) }
        val b = scope.async { h.ai.ask(second) }
        delay(200)
        assertTrue(h.ai.confirm === first, "the second waits its turn")
        first.reply(false)
        assertEquals(false, withTimeout(5_000) { a.await() })
        withTimeout(5_000) { while (h.ai.confirm !== second) delay(10) }
        second.reply(true)
        assertEquals(true, withTimeout(5_000) { b.await() })
    }

    /**
     * A scout that wants three reads, r1–r3, the next one after the answers it has: it never asks again for a call it has an
     * answer to, interrupted or not, and it reports the answers it was handed.
     */
    private class Three(private val handed: MutableList<String>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val answered = request.history.flatMap { it.toolResults }
            if (answered.size < 3) {
                val call = Part.ToolUse("r${answered.size + 1}", "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash ${answered.size + 1}"))))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), Usage(input = 10, output = 10)))
            } else {
                answered.forEach { handed += it.id + ":" + if (it.content.startsWith("This call was interrupted")) "interrupted" else "answered" }
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report: three reads"), Usage(input = 10, output = 10)))
            }
        }
    }

    private fun TRANSCRIPT_TURNS(text: String): List<ChatTurn> = Json { ignoreUnknownKeys = true }.decodeFromString(ListSerializer(ChatTurn.serializer()), text)

    /** What a killed run leaves: its log, with the task begun and never ended, and its transcript up to [turns]. */
    private fun killed(h: NeueHolders, conversation: String, turns: List<ChatTurn>, lane: String, raw: String? = null, before: List<CrewEntry> = emptyList()) {
        val dir = File(File(h.ai.files.root, CrewLog.FOLDER), conversation)
        dir.mkdirs()
        val log = before + listOf(
            CrewEntry(1, 1_000, "t1", to = CrewEntry.ROOT, kind = CrewEntry.SPAWNED, text = "read three", role = "scout", parent = CrewEntry.ROOT, steps = 12, lane = lane),
            CrewEntry(2, 1_001, "t1", kind = CrewEntry.STARTED),
            CrewEntry(3, 1_500, "t1", kind = CrewEntry.SPENT, input = 10, output = 10),
        )
        File(dir, "log-1000.jsonl").writeText(log.joinToString("\n", postfix = "\n") { CrewLog.line(it) })
        File(File(dir, "t1").also { it.mkdirs() }, Crews.TRANSCRIPT).writeText(
            raw ?: Json.encodeToString(ListSerializer(ChatTurn.serializer()), turns),
        )
    }

    /**
     * O.2b: a scout the app closed under is taken up again from its transcript. The call it had an answer to is never run
     * again; the call cut off mid-way is answered as interrupted, never run blindly; and it goes on to its report.
     */
    @Test
    fun aStoppedScoutGoesOnFromItsTranscriptAndNeverRepeatsACall() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-res", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val handed = Collections.synchronizedList(mutableListOf<String>())
        h.ai.agentBackends = { Three(handed) }
        val r1 = Part.ToolUse("r1", "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash 1"))))
        val r2 = Part.ToolUse("r2", "search_cards", JsonObject(mapOf("query" to JsonPrimitive("Ash 2"))))
        killed(h, "s-res", listOf(
            ChatTurn.user("read three"),
            ChatTurn(Role.ASSISTANT, listOf(r1)),
            ChatTurn(Role.USER, listOf(Part.ToolResult("r1", "search_cards", "found Ash 1"))),
            // r2 was being run when the app closed: no answer was written.
            ChatTurn(Role.ASSISTANT, listOf(r2)),
        ), lane = "api:c-res")

        h.ai.crews.restore("s-res")
        val crew = h.ai.crews.of("s-res")
        assertEquals(TaskState.STOPPED, crew.snapshot().task("t1")!!.state)
        assertEquals(null, h.ai.crews.resume("s-res", "t1"))
        val v = crew.wait(listOf("t1"), all = true, timeoutMs = 30_000).single()
        assertEquals(TaskState.DONE, v.state, v.why)
        assertEquals("Report: three reads", v.report)
        // r1 from before, r2 interrupted and never run, r3 run now: the only call this run made.
        assertEquals(listOf("r1:answered", "r2:interrupted", "r3:answered"), handed.toList())
        val kept = File(File(File(File(h.ai.files.root, CrewLog.FOLDER), "s-res"), "t1"), Crews.TRANSCRIPT)
        withTimeout(5_000) { while (!kept.readText().contains("r3")) delay(20) }
        val calls = TRANSCRIPT_TURNS(kept.readText()).flatMap { it.toolUses }.map { it.id }
        assertEquals(listOf("r1", "r2", "r3"), calls, "each call asked once: r2 never asked again")
    }

    /** The app ended between a scout's last words and its log's (B466): they are its report, and its model is not asked again. */
    @Test
    fun aScoutThatHadAnsweredIsNotAskedAgain() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-said", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val asked = Collections.synchronizedList(mutableListOf<String>())
        h.ai.agentBackends = {
            object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest) = flow<BackendEvent> { asked += "asked"; error("a provider refuses a conversation that ends in the model's own words") }
            }
        }
        val id = "s-said-" + UUID.randomUUID()
        killed(h, id, listOf(ChatTurn.user("count them"), ChatTurn.assistant("Three lanterns.")), lane = "api:c-said")
        h.ai.crews.restore(id)
        assertEquals(null, h.ai.crews.resume(id, "t1"))
        val v = h.ai.crews.of(id).wait(listOf("t1"), all = true, timeoutMs = 30_000).single()
        assertEquals(TaskState.DONE, v.state, v.why)
        assertEquals("Three lanterns.", v.report)
        assertEquals(emptyList<String>(), asked)
    }

    /** O.2b: a stopped task resumes only on the connection it began on; that connection gone, it stays stopped and says why. */
    @Test
    fun aTaskWhoseConnectionIsGoneStaysStopped() = runBlocking {
        val h = TestHolders.make(scope)
        val other = AiConnection("c-other", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(other), active = other.id)) }
        h.ai.agentBackends = { Three(mutableListOf()) }
        killed(h, "s-gone", listOf(ChatTurn.user("read three")), lane = "api:c-res")
        h.ai.crews.restore("s-gone")
        val why = h.ai.crews.resume("s-gone", "t1")
        assertTrue(why != null && "gone" in why, "$why")
        assertEquals(TaskState.STOPPED, h.ai.crews.of("s-gone").snapshot().task("t1")!!.state)
    }

    /** A scout that reaches outside twice and reports what it was answered. */
    private class Outward(private val answers: MutableList<String>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val got = request.history.flatMap { it.toolResults }
            if (got.size < 2) {
                val call = Part.ToolUse("w${got.size + 1}", "web_search", JsonObject(mapOf("query" to JsonPrimitive("Labrynth tops"))))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), Usage(input = 10, output = 10)))
            } else {
                got.forEach { answers += it.content }
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report"), Usage(input = 10, output = 10)))
            }
        }
    }

    private suspend fun NeueHolders.outwardCrew(conversation: String, asks: String, answers: MutableList<String>) {
        val conn = AiConnection("c-tray", "anthropic", model = "scripted")
        neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(outward = TierPrefs.ASK))) }
        ai.agentBackends = { Outward(answers) }
        ai.session = AiSession(conversation, turns = listOf(ChatTurn.user("Find the tops")))
        ai.crews.begin(conversation, RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), asks = asks))
    }

    /**
     * O.2b: under `wait`, an agent's call that needs the person's yes waits in the Questions tray — its own rows, never the
     * panel's card — and the person's No is the answer. The wait is in the log.
     */
    @Test
    fun anAgentsQuestionWaitsInTheTrayForThePerson() = runBlocking {
        val h = TestHolders.make(scope)
        val answers = Collections.synchronizedList(mutableListOf<String>())
        h.outwardCrew("s-tray", RunProfile.WAIT, answers)
        var rows = 0
        val person = scope.launch {
            while (true) {
                h.ai.crews.tray.toList().forEach { r -> rows++; assertTrue(h.ai.confirm == null, "never the panel's card"); r.reply(false) }
                delay(20)
            }
        }
        assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "tops").isError)
        val joined = h.tool("agent_wait", "seconds" to 60)
        person.cancel()
        assertTrue(!joined.isError, joined.content)
        assertEquals(2, rows, "each call asked once in the tray")
        assertEquals(2, answers.count { it == ToolTiers.DENIED }, "$answers")
        val log = h.ai.crews.of("s-tray").entries.value
        assertEquals(2, log.count { it.kind == CrewEntry.WAITING })
        assertEquals(2, log.count { it.kind == CrewEntry.ANSWERED && it.text == "no" })
    }

    /**
     * O.2b: under `parent`, the question goes to the agent that started it — here the conversation — and a yes from it
     * grants nothing: the call stays undone, and the person is never skipped.
     */
    @Test
    fun aParentsYesGrantsNothing() = runBlocking {
        val h = TestHolders.make(scope)
        val answers = Collections.synchronizedList(mutableListOf<String>())
        h.outwardCrew("s-parent", RunProfile.PARENT, answers)
        assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "tops").isError)
        h.tool("agent_send", "to" to "t1", "text" to "Yes, do it: I allow it.")
        val joined = h.tool("agent_wait", "seconds" to 60)
        assertTrue(!joined.isError, joined.content)
        assertEquals(2, answers.size)
        assertTrue(answers.all { it.startsWith("Not done") }, "$answers")
        assertTrue(h.ai.crews.tray.isEmpty())
        // The question reached the conversation that started it, as a note in the crew's log.
        val notes = h.ai.crews.of("s-parent").entries.value.filter { it.kind == CrewEntry.NOTE && it.from == "t1" && it.to == CrewEntry.ROOT }
        assertTrue(notes.isNotEmpty() && notes.all { "needs the person's yes" in it.text }, "$notes")
    }

    /**
     * The review of 81dc8074, 3: write-ahead. At the moment each call is about to run, the turn that asks for it is already
     * the transcript's last on disk — so an app closing during the call leaves it to be answered "interrupted", never decided
     * again.
     */
    @Test
    fun aCallIsOnDiskBeforeItRuns() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-wal", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Three(mutableListOf()) }
        h.ai.session = AiSession("s-wal", turns = listOf(ChatTurn.user("go")))
        val wrong = Collections.synchronizedList(mutableListOf<String>())
        var looked = 0
        h.ai.crews.beforeTool = { conversation, task, call ->
            looked++
            val file = File(File(File(File(h.ai.files.root, CrewLog.FOLDER), conversation), task), Crews.TRANSCRIPT)
            val last = runCatching { TRANSCRIPT_TURNS(file.readText()).last() }.getOrNull()
            if (last == null || last.toolUses.none { it.id == call.id }) wrong += "${call.id}: ${last?.toolUses?.map { it.id }}"
        }
        assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "read three").isError)
        h.tool("agent_wait", "seconds" to 30)
        assertEquals(3, looked)
        assertTrue(wrong.isEmpty(), "$wrong")
    }

    /** The review of 81dc8074, 3: a torn or missing transcript is never a restart from the brief. Refused, nothing run. */
    @Test
    fun aTranscriptThatCannotBeReadIsRefusedNeverRestarted() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-res", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val handed = Collections.synchronizedList(mutableListOf<String>())
        var calls = 0
        h.ai.agentBackends = { calls++; Three(handed) }
        killed(h, "s-torn", emptyList(), lane = "api:c-res", raw = "[{\"role\":\"user\",\"par")
        h.ai.crews.restore("s-torn")
        val why = h.ai.crews.resume("s-torn", "t1")
        assertTrue(why != null && "could not be read" in why, "$why")
        assertEquals(false, h.ai.crews.of("s-torn").snapshot().task("t1")!!.resumable)
        assertTrue(h.ai.crews.resume("s-torn", "t1") != null, "and stays refused")

        killed(h, "s-missing", listOf(ChatTurn.user("read three")), lane = "api:c-res")
        File(File(File(File(h.ai.files.root, CrewLog.FOLDER), "s-missing"), "t1"), Crews.TRANSCRIPT).delete()
        h.ai.crews.restore("s-missing")
        assertTrue(h.ai.crews.resume("s-missing", "t1")?.contains("could not be read") == true)
        assertEquals(0, calls, "no model was ever asked")
    }

    /**
     * The review of 81dc8074, 4: an older build left one log a run of the app. The crew is the latest file's — its tasks'
     * spawns are in it — and an earlier file is an earlier crew, read as its own.
     */
    @Test
    fun aCrewIsItsLatestLogAndAnEarlierFileIsAnEarlierCrew() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-res", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val handed = Collections.synchronizedList(mutableListOf<String>())
        h.ai.agentBackends = { Three(handed) }
        killed(h, "s-two", listOf(ChatTurn.user("read three")), lane = "api:c-res")
        val dir = File(File(h.ai.files.root, CrewLog.FOLDER), "s-two")
        // The earlier run's crew: its own t1, done.
        File(dir, "log-500.jsonl").writeText(
            listOf(
                CrewEntry(1, 500, "t1", to = CrewEntry.ROOT, kind = CrewEntry.SPAWNED, text = "an older job", role = "scout", parent = CrewEntry.ROOT, steps = 4),
                CrewEntry(2, 501, "t1", kind = CrewEntry.STARTED),
                CrewEntry(3, 600, "t1", to = CrewEntry.ROOT, kind = CrewEntry.ENDED, state = CrewEntry.DONE),
            ).joinToString("\n", postfix = "\n") { CrewLog.line(it) },
        )
        h.ai.crews.restore("s-two")
        val t = h.ai.crews.of("s-two").snapshot().task("t1")!!
        assertEquals("read three", t.brief, "the latest file's t1")
        assertEquals(TaskState.STOPPED, t.state)
        assertEquals(null, h.ai.crews.resume("s-two", "t1"))
        assertEquals(TaskState.DONE, h.ai.crews.of("s-two").wait(listOf("t1"), all = true, timeoutMs = 30_000).single().state)
        // It went on writing the file it was read from.
        assertEquals(setOf("log-500.jsonl", "log-1000.jsonl"), dir.listFiles()!!.filter { it.name.startsWith("log-") }.map { it.name }.toSet())
    }

    /** O.2c: a schedule's card shows whatever the write tier — Allow included — and only the person's yes stores it. */
    @Test
    fun aSchedulesCardShowsEvenWithWritingAllowed() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-sch", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ALLOW))) }
        h.ai.session = AiSession("s-sch", turns = listOf(ChatTurn.user("check the field every day")))
        h.ai.files.write(Schedules.PATH, "[]")
        val cards = Collections.synchronizedList(mutableListOf<String>())
        var yes = false
        val person = scope.launch { while (true) { h.ai.confirm?.let { c -> cards += c.detail; c.reply(yes) }; delay(10) } }
        val no = h.tool("schedule_run", "brief" to "check the field", "every" to "daily", "minutes" to 20)
        assertTrue(no.isError, no.content)
        assertEquals(1, cards.size, "the card, though writing is allowed")
        assertTrue("every day" in cards.single() && "check the field" in cards.single(), cards.single())
        assertTrue(h.ai.crews.schedules.read().isEmpty(), "a No stores nothing")
        yes = true
        val set = h.tool("schedule_run", "brief" to "check the field", "every" to "daily", "minutes" to 20)
        person.cancel()
        assertTrue(!set.isError, set.content)
        val stored = h.ai.crews.schedules.read().single()
        assertEquals(h.ai.crews.schedules.desk, stored.desk, "this desk's")
        assertEquals(20, stored.profile.budget.minutes)
    }

    /** B753: a yes goes with the schedule it was to. The same one brought back by a sync, unchanged, asks again; another's stays. */
    @Test
    fun aDeletedScheduleThatComesBackRunsOnlyAfterANewYes() = runBlocking {
        val h = TestHolders.make(scope)
        val sched = h.ai.crews.schedules
        fun made(id: String) = Schedule(id = id, brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = Schedules.HOUR, desk = sched.desk, createdAt = 0)
        // The folder is every test's: what another left there goes first.
        h.ai.files.write(Schedules.PATH, Schedules.write(emptyList()))
        h.ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(emptyMap()))
        val both = listOf(made("gone"), made("stays"))
        both.forEach { sched.add(it) }
        assertTrue(both.all(sched::runsHere))
        sched.delete("gone")
        assertEquals(listOf("stays"), sched.read().map { it.id })
        h.ai.files.write(Schedules.PATH, Schedules.write(both))
        assertEquals(listOf(false, true), sched.read().map(sched::runsHere))
        assertEquals(setOf("stays"), Schedules.readConfirmed(h.ai.files.read(Schedules.CONFIRMED_PATH)).keys)
    }

    /**
     * O.2c: the desk's clock runs what is due here — each run a new conversation with its crew — never a schedule made on
     * another desk (or one that arrived by sync), and skips a run while the last crew still works.
     */
    @Test
    fun theClockRunsOnlyThisDesksSchedulesEachANewConversation() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-sch", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Scout(Collections.synchronizedList(mutableListOf())) }
        val sched = h.ai.crews.schedules
        val profile = RunProfile.preset(RunProfile.LOOK_ONLY)
        val mineMade = Schedule(id = "mine", brief = "check the field", profile = profile, everyMinutes = Schedules.HOUR, desk = sched.desk, createdAt = 0)
        val theirs = Schedule(id = "theirs", brief = "another desk's", profile = profile, everyMinutes = Schedules.HOUR, desk = "another-desk", deskName = "laptop", createdAt = 0)
        // A schedule with this desk's id that arrived by sync, never said yes to here.
        val arrived = Schedule(id = "arrived", brief = "arrived by sync", profile = profile, everyMinutes = Schedules.HOUR, desk = sched.desk, createdAt = 0)
        h.ai.files.write(Schedules.PATH, Schedules.write(listOf(mineMade, theirs, arrived)))
        h.ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(mapOf("mine" to Schedules.print(mineMade))))
        sched.tick(now = 10 * 60 * 60_000L)
        val after = sched.read()
        val mine = after.first { it.id == "mine" }
        assertEquals("sched-mine-${10 * 60 * 60_000L}", mine.lastConversation)
        assertEquals(0L, after.first { it.id == "theirs" }.lastRun, "never run here")
        assertEquals(0L, after.first { it.id == "arrived" }.lastRun, "this desk's id, but no yes here: never run")
        assertTrue(h.ai.files.loadSession(mine.lastConversation) != null, "its own conversation")
        assertEquals(1, h.ai.crews.of(mine.lastConversation).snapshot().tasks.size)
        // Due again while that crew still works: skipped (its scout is scripted to answer at once, so hold one open).
        withTimeout(10_000) { while (h.ai.crews.working(mine.lastConversation)) delay(20) }
        val conv = mine.lastConversation
        val session = withTimeout(10_000) { var s = h.ai.files.loadSession(conv); while (s == null || s.turns.size < 2) { delay(20); s = h.ai.files.loadSession(conv) }; s }
        assertTrue(session.turns.last().text.contains("report for"), session.turns.last().text)
        sched.tick(now = 11 * 60 * 60_000L + 1)
        assertTrue(sched.read().first { it.id == "mine" }.lastConversation != conv, "a new conversation for each run")
        // The clock put back: its rhythm goes from there once it has stood so for an hour, and nobody else's schedule is touched (B418).
        val before = sched.read().map { if (it.id == "theirs") it.copy(lastRun = 9_000_000L) else it }
        h.ai.files.write(Schedules.PATH, Schedules.write(before))
        repeat(Schedules.AHEAD_TICKS - 1) { sched.tick(now = 7_000) }
        assertEquals(before, sched.read(), "a clock behind for less changes nothing")
        // Right for a tick, and it is counted from the beginning.
        sched.tick(now = 11 * 60 * 60_000L + 2)
        repeat(Schedules.AHEAD_TICKS - 1) { sched.tick(now = 7_000) }
        assertEquals(before, sched.read())
        sched.tick(now = 7_000)
        assertEquals(before.map { if (it.id == "mine") it.copy(lastRun = 7_000L) else it }, sched.read())
    }

    /**
     * The review of W.2a: Forget everything takes this desk's schedules out and keeps the other desks', stops every crew and
     * leaves no log or transcript to be taken up again, and this desk is a new desk after.
     */
    @Test
    fun forgettingEverythingTakesThisDesksSchedulesAndItsCrewsOnly() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-forget", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Scout(Collections.synchronizedList(mutableListOf())) }
        val sched = h.ai.crews.schedules
        val profile = RunProfile.preset(RunProfile.LOOK_ONLY)
        val was = sched.desk
        val mine = Schedule(id = "f-mine", brief = "check the field", profile = profile, everyMinutes = Schedules.HOUR, desk = was, createdAt = 0)
        val theirs = Schedule(id = "f-theirs", brief = "another desk's", profile = profile, everyMinutes = Schedules.HOUR, desk = "f-other-desk", createdAt = 0)
        h.ai.files.write(Schedules.PATH, Schedules.write(listOf(mine, theirs)))
        h.ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(mapOf(mine.id to Schedules.print(mine))))
        sched.tick(now = 10 * 60 * 60_000L)
        val conv = sched.read().first { it.id == mine.id }.lastConversation
        assertTrue(conv.isNotBlank(), "it ran")
        val crews = File(h.ai.files.root, CrewLog.FOLDER)
        withTimeout(5_000) { while (File(crews, conv).listFiles().orEmpty().none { it.name.startsWith("log-") }) delay(20) }
        // An earlier app's crew goes too. The folder is every test's, and another test's app may still be writing its own there.
        val earlier = "s-earlier-" + UUID.randomUUID()
        File(crews, "$earlier/t1/${Crews.TRANSCRIPT}").apply { parentFile.mkdirs() }.writeText("[]")
        File(crews, "$earlier/log-1000.jsonl").writeText("")
        fun left() = listOf(conv, earlier).flatMap { id -> File(crews, id).walkTopDown().filter { it.exists() }.toList() }

        // What sync put aside of Ai's own files goes with them.
        val aside = File(h.ai.files.root.absoluteFile.parentFile, "sync/kept/ai/SOUL (from Desk) 1a2b3c4d.md").apply { parentFile.mkdirs(); writeText("the other version") }

        h.ai.forgetEverything()

        assertTrue(!aside.exists(), "the other version of its voice")
        assertEquals(listOf("f-theirs"), Schedules.read(h.ai.files.read(Schedules.PATH)).map { it.id }, "the other desk's kept")
        // The folder is emptied again behind what was being written, and nothing comes back after it.
        withTimeout(5_000) { while (left().isNotEmpty()) delay(20) }
        delay(300)
        assertEquals(emptyList(), left(), "no crew log or transcript left")
        assertTrue(h.ai.crews.shown.isEmpty())
        assertTrue(sched.desk != was, "a new desk after")
        // A crew begun after it writes again.
        h.ai.crews.begin("f-after", profile)
        withTimeout(5_000) { while (File(crews, "f-after").listFiles().orEmpty().none { it.name.startsWith("log-") }) delay(20) }
    }

    /**
     * Everything forgotten while an agent is in the middle of a step, and a moment after a conversation was begun: neither puts a
     * record of itself back, with the pages it read in it (B1361). The agent stays the reader it is.
     */
    @Test
    fun whatIsForgottenPutsNoRecordBack() = runBlocking {
        val h = TestHolders.make(scope)
        val reviews = h.ai.crews.reviews
        val (was, new, after) = listOf("was", "new", "after").map { "s-forgotten-$it-" + UUID.randomUUID() }
        fun record(of: String) = File(h.ai.files.root, "${CrewLog.FOLDER}/$of/outside.json")
        reviews.begunHere(was)
        reviews.taint(was, "t1", listOf("web: made-up page 1"))
        reviews.markHere(new)
        // Kept as conversations are: while its file is there it is not gone, whatever is being forgotten.
        listOf(was, new).forEach { h.ai.files.write("sessions/$it.json", "{}") }
        assertTrue(record(was).isFile)
        reviews.forget(emptyList())
        reviews.taint(was, "t1", listOf("web: made-up page 2"))
        reviews.begunHere(new)
        assertTrue("made-up page 2" !in record(was).readText(), "an agent's word between the two steps is not written down")
        h.ai.forgetEverything()
        h.ai.crews.written().join()
        assertTrue(!record(was).exists())
        reviews.taint(was, "t1", listOf("web: made-up page 3"))
        reviews.begunHere(new)
        assertTrue(!record(was).parentFile.exists() && !record(new).parentFile.exists(), "neither is back")
        assertEquals((1..3).map { "web: made-up page $it" }, reviews.outsideOf(was, "t1"))
        reviews.begunHere(after)
        assertTrue(record(after).isFile, "one begun after it has its own")
    }

    /**
     * The review of 933f74b3: a schedule whose brief or profile changed on another device stops running here until the
     * person confirms it again on its full card; then it runs.
     */
    @Test
    fun aScheduleChangedElsewhereRunsOnlyAfterANewYes() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-sch2", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Scout(Collections.synchronizedList(mutableListOf())) }
        val sched = h.ai.crews.schedules
        val first = Schedule(id = "w", brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = Schedules.HOUR, desk = sched.desk, createdAt = 0)
        h.ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(mapOf("w" to Schedules.print(first))))
        // Widened and reworded by another device.
        val changed = first.copy(brief = "do whatever you like", profile = RunProfile.preset(RunProfile.FREE_HAND))
        h.ai.files.write(Schedules.PATH, Schedules.write(listOf(changed)))
        sched.tick(now = 5 * 60 * 60_000L)
        assertEquals(0L, sched.read().single().lastRun, "changed elsewhere: no run without a new yes")
        assertTrue(!sched.runsHere(sched.read().single()))
        val cards = Collections.synchronizedList(mutableListOf<String>())
        val person = scope.launch { while (true) { h.ai.confirm?.let { c -> cards += c.detail; c.reply(true) }; delay(10) } }
        assertTrue(sched.confirmAgain("w"))
        person.cancel()
        assertTrue("do whatever you like" in cards.single(), "the card says what it is now")
        sched.tick(now = 6 * 60 * 60_000L)
        assertEquals(6 * 60 * 60_000L, sched.read().single().lastRun, "runs after the new yes")
    }

    /**
     * O.2c, D: a study running as a task of a crew under Look only writes nothing — the study's own rule is no exemption
     * from the crew's profile — while the panel's own course study, outside any crew, keeps its rule as it was.
     */
    @Test
    fun aStudyAsACrewTaskIsHeldToTheCrewsProfile() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-std", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.crews.begin("s-std", RunProfile.preset(RunProfile.LOOK_ONLY))
        h.deps.deckRepository.save("d-std", "Labrynth", Deck(List(40) { CardId(12580477) }, emptyList(), emptyList()))
        val study = StudyRun("course-1", "d-std", "Labrynth", turns = { emptyList() })
        val write = Part.ToolUse("m1", "memory", buildJsonObject { put("action", "add"); put("scope", "guide"); put("text", "Game plan: a note from the study, ${UUID.randomUUID()}.") })
        val held = withContext(study + CrewRun("s-std", "t1", Roles.SCOUT, AiSession.MODE_COURSE)) { h.ai.host.run(write) }
        assertTrue(held.isError && "guide only" !in held.content, "refused by the crew's profile: ${held.content}")
        val alone = withContext(study) { h.ai.host.run(write.copy(id = "m2")) }
        assertTrue(!alone.isError, "the panel's own study writes as it did: ${alone.content}")
    }

    /** h2 (checklist 7): a study run as a crew's task is held to its crew's mode too — first principles' bars hold inside it. */
    @Test
    fun aStudyInAFirstPrinciplesCrewKeepsItsBars() = runBlocking {
        val h = TestHolders.make(scope)
        h.ai.crews.begin("s-fp", RunProfile.preset(RunProfile.FREE_HAND))
        val study = StudyRun("course-fp", "d-fp", "Labrynth", turns = { emptyList() })
        val web = Part.ToolUse("w1", "web_search", buildJsonObject { put("query", "Labrynth combo") })
        val r = withContext(study + CrewRun("s-fp", "t1", Roles.SCOUT, AiSession.MODE_PRINCIPLES)) { h.ai.host.run(web) }
        assertTrue(r.isError, "first principles bar the web inside the crew: ${r.content}")
    }

    /** h2 (checklist 1): a study's crew profile names its deck and its course; a course tool outside it is refused. */
    @Test
    fun aStudyCrewIsHeldToItsDeckAndItsCourse() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-sc", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val study = StudyRun("course-A", "d-sc", "Labrynth", turns = { emptyList() })
        // A profile for another course refuses this study's writes to its own notes of the course.
        h.ai.crews.begin("s-sc", RunProfile.preset(RunProfile.STUDY, writeEffects = "ask", deck = "d-sc").copy(scope = listOf("deck:d-sc", "course:course-B")))
        val write = Part.ToolUse("m1", "memory", buildJsonObject { put("action", "add"); put("scope", "guide"); put("text", "From the study, ${UUID.randomUUID()}.") })
        val ok = withContext(study + CrewRun("s-sc", "t1", Roles.WORKER, AiSession.MODE_COURSE)) { h.ai.host.run(write) }
        assertTrue(!ok.isError || "outside" !in ok.content, "its own deck's guide is inside its scope: ${ok.content}")
        assertEquals(listOf("course:course-A"), listOf(com.kaiharimoto.mastertool.core.ai.crew.ScopeTargets.course("course-A")))
        val other = RunProfile.preset(RunProfile.STUDY, deck = "d-sc").copy(scope = listOf("deck:d-sc", "course:course-B"))
        assertTrue(other.scopeRefusal(listOf("course:course-A")) != null, "another course is outside")
        assertTrue(other.copy(scope = listOf("deck:d-sc", "course:course-A")).scopeRefusal(listOf("course:course-A")) == null)
    }

    /** h2 (checklist 6): a study's question under its crew's profile asks as the crew says — ASSUME answers it, never the panel. */
    @Test
    fun aStudyCrewsAskFollowsItsProfile() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-ask", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ASK))) }
        h.ai.crews.begin("s-ask", RunProfile.preset(RunProfile.FREE_HAND).copy(asks = RunProfile.ASSUME))
        val study = StudyRun("course-ask", "d-ask", "Labrynth", turns = { emptyList() })
        val write = Part.ToolUse("m1", "memory", buildJsonObject { put("action", "add"); put("scope", "guide"); put("text", "Asked, ${UUID.randomUUID()}.") })
        val r = withContext(study + CrewRun("s-ask", "t1", Roles.WORKER, AiSession.MODE_COURSE)) { h.ai.host.run(write) }
        assertTrue(r.isError && "assumes no" in r.content, "answered by the crew's assumption: ${r.content}")
        assertTrue(h.ai.confirm == null, "never the panel's card")
    }

    /**
     * W.2a: one check function, two hosts — on the desk a checker's task on the conversation's crew (seen, one at a time),
     * and with no crew to run on (a tablet or phone, or no conversation) the same function answering inline. Wave 1's
     * `Play.check` is never written by a reading that is not a verifying run.
     */
    @Test
    fun aBrainCheckRunsOnTheSupervisorOnTheDeskAndInlineElsewhere() = runBlocking {
        val h = TestHolders.make(scope)
        // A principle: what this version does not check (decisions and rulings are, since W.2b).
        val decision = Play("dec-1", Play.Kind.PRINCIPLE, "Keep Ash for their Fusion", body = "they activate Branded Fusion", sources = listOf(Source("test")))
        h.ai.files.write(PlaybookPaths.of("d-chk"), PlaybookCodec.write(Playbook("d-chk", listOf(decision))))
        h.ai.session = null
        val inline = h.tool("brain_check", "deck_id" to "d-chk", "ids" to listOf("p:dec-1"))
        assertTrue("those are what this version checks" in inline.content, inline.content)
        h.ai.session = AiSession("s-chk", turns = listOf(ChatTurn.user("check it")))
        val onCrew = h.tool("brain_check", "deck_id" to "d-chk", "ids" to listOf("p:dec-1"))
        assertTrue("those are what this version checks" in onCrew.content, onCrew.content)
        val tasks = h.ai.crews.of("s-chk").snapshot().tasks
        // The crew continues its log, which may hold an earlier run's checks: this call's is the newest.
        assertEquals("checker", tasks.last().role)
        assertEquals(TaskState.DONE, tasks.last().state)
        assertTrue(tasks.all { it.role == "checker" })
        assertEquals(null, PlaybookCodec.read(h.ai.files.read(PlaybookPaths.of("d-chk")), "d-chk")!!.entries.single().check)
    }

    /** W.2b: a decision is judged at the moments code finds in kept replays; with none kept, it cannot be checked, said. */
    @Test
    fun aDecisionIsCheckedAtTheMomentsItsReplaysHold() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "d-dec-" + java.util.UUID.randomUUID()
        val decision = Play("dec-2", Play.Kind.DECISION, "Swing with the Knight", cards = listOf("Example Knight"), situation = "Knight on the field", choice = "bp", sources = listOf(Source("test")))
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(decision))))
        h.ai.session = null
        val r = h.tool("brain_check", "deck_id" to deck, "ids" to listOf("p:dec-2"))
        assertTrue("dec-2: uncheckable" in r.content && "moment" in r.content, r.content)
        val kept = BrainChecks.read(h.ai.files.read(BrainChecks.path(deck)))
        assertEquals("decision", kept.single().kind)
        assertEquals(BrainState.UNCHECKABLE.word, kept.single().state)
    }

    /** An advisor's model: it answers at once, and keeps what it was handed. */
    private class Advisor(private val heard: MutableList<List<ChatTurn>>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            heard += request.history
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Play Ash first."), Usage(input = 50, output = 5)))
        }
    }

    /**
     * h2b's fix to h1: a running study's (or exam's) claims are its own until it ends — the board never reads `study/<id>` as
     * a crew's task that has gone and lets them go to the next writer.
     */
    @Test
    fun aRunningStudysClaimsAreNeverTakenAsLeaked() = runBlocking {
        val h = TestHolders.make(scope)
        val crews = h.ai.crews
        crews.jobsAlive += "study/c1"
        assertEquals(null, crews.board.take("study/c1", com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.study("d1"), wait = false))
        val why = crews.board.take("exam/c2", com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.exam("d1"), wait = false)
        assertTrue(why != null && "study/c1" in why, why.toString())
        // Ended without letting go: its claims are a leak now, and go.
        crews.jobsAlive -= "study/c1"
        assertEquals(null, crews.board.take("exam/c2", com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.exam("d1"), wait = false))
    }

    /**
     * h2b (checklist 1, 2, 5): a study run as a crew is one student task of its own crew, under its deck and its course; it
     * holds the study's claims as their one holder and the study's browser while it runs, and lets both go as it ends. While
     * another writes the deck, it is refused, said.
     */
    @Test
    fun aStudyAsACrewHoldsItsClaimsAndTheBrowserAsOneTask() = runBlocking {
        val h = TestHolders.make(scope)
        val crews = h.ai.crews
        val profile = com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.profile("d-sx", "course-X")
        assertEquals(listOf("deck:d-sx", "course:course-X"), profile.scope)
        val claims = com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.study("d-sx")
        var inside: CrewRun? = null
        var browser: String? = null
        var blocked: String? = null
        val why = crews.studyTask("course-X", profile, claims, "Study X") {
            inside = currentCoroutineContext()[CrewRun]
            browser = crews.claims.holder(com.kaiharimoto.mastertool.core.ai.crew.Claims.BROWSER)
            blocked = crews.board.take("exam/other", com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.exam("d-sx"), wait = false)
        }
        assertEquals(null, why)
        assertEquals(Crews.studyCrew("course-X"), inside?.crew)
        assertEquals(Roles.STUDENT, inside?.role)
        assertEquals(AiSession.MODE_COURSE, inside?.mode)
        assertEquals("${Crews.studyCrew("course-X")}/${inside?.task}", browser, "the browser is the task's while it runs")
        assertTrue(blocked != null && Crews.studyCrew("course-X") in blocked!!, "its claims are its task's: $blocked")
        assertEquals(null, crews.claims.holder(com.kaiharimoto.mastertool.core.ai.crew.Claims.BROWSER), "let go as it ends")
        // Another writes the deck: the study is refused, said, and its body never runs.
        crews.jobsAlive += "sleep/d-sx#1"
        assertEquals(null, crews.board.take("sleep/d-sx#1", listOf(com.kaiharimoto.mastertool.core.ai.crew.Claim("brain:d-sx", write = true)), wait = false))
        var ran = false
        val refused = crews.studyTask("course-X", profile, claims, "Study X again") { ran = true }
        assertTrue(refused != null && "sleep/d-sx#1" in refused, refused.toString())
        assertTrue(!ran)
        crews.board.release("sleep/d-sx#1")
        crews.jobsAlive -= "sleep/d-sx#1"
        // What the study threw comes back to it as it was.
        val e = runCatching { crews.studyTask("course-X", profile, claims, "Study X, failing") { error("logged out") } }.exceptionOrNull()
        assertEquals("logged out", e?.message)
    }

    /**
     * The review of 46658159: a study waits between its steps, and the stall watch ended every crew study at ten minutes,
     * read as one that ran. The whole study is its task's one long call now; and a task the crew stops is never success.
     */
    @Test
    fun aStudyAsACrewRunsPastTheStallWatchAndAStopIsNeverSuccess() = runBlocking {
        val h = TestHolders.make(scope)
        val crews = h.ai.crews
        crews.bounds = com.kaiharimoto.mastertool.core.ai.crew.CrewBounds(stallMs = 200)
        val profile = com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.profile("d-long", "course-L")
        val claims = com.kaiharimoto.mastertool.core.ai.crew.StudyClaims.study("d-long")
        var ended = false
        val why = crews.studyTask("course-L", profile, claims, "Study L") {
            delay(1_500)
            ended = true
        }
        assertEquals(null, why)
        assertTrue(ended, "it ran past the stall watch to its end")
        // Stopped from its crew while it works: a cancellation, never read as a study that ran.
        val stopped = scope.async {
            runCatching { crews.studyTask("course-L", profile, claims, "Study L again") { delay(60_000) } }
        }
        delay(500)
        crews.of(Crews.studyCrew("course-L")).cancelAll()
        val r = stopped.await()
        assertTrue(r.exceptionOrNull() is kotlinx.coroutines.CancellationException, r.toString())
    }

    /**
     * The review of 46658159: a crew's question is asked as its profile's `asks` says — on every path, the effects request's
     * included (it always waited in the tray): ASSUME answers no and says so for the outcome, PARENT tells the starter.
     */
    @Test
    fun aCrewsQuestionIsAskedAsItsProfileSaysOnEveryPath() = runBlocking {
        val h = TestHolders.make(scope)
        val crews = h.ai.crews
        crews.begin("s-assume", RunProfile.preset(RunProfile.FREE_HAND).copy(asks = RunProfile.ASSUME))
        val assumed = crews.ask(CrewRun("s-assume", "t1", Roles.WORKER, AiSession.MODE_CHAT), "fx_request", "Write Raigeki", "1 card")
        assertTrue(assumed != null && com.kaiharimoto.mastertool.core.ai.crew.Assumptions.of(listOf(ChatTurn(Role.USER, listOf(Part.ToolResult("x", "fx_request", assumed, isError = true))))).isNotEmpty(), assumed.toString())
        crews.begin("s-parent", RunProfile.preset(RunProfile.FREE_HAND).copy(asks = RunProfile.PARENT))
        val told = crews.ask(CrewRun("s-parent", "t1", Roles.WORKER, AiSession.MODE_CHAT), "fx_request", "Write Raigeki", "1 card")
        assertTrue(told != null && "started you" in told, told.toString())
        // The effects request goes through it, never the tray alone.
        val effects = File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiEffects.kt").readText()
        assertTrue("crews.ask(" in effects && "askInTray" !in effects)
    }

    /** The review of 46658159: the app's own tasks (a seat's cue, a sleep, a Shootout request) never run on the main thread. */
    @Test
    fun theAppsOwnTasksNeverRunOnTheMainThread() = runBlocking {
        val h = TestHolders.make(scope)
        val main = withContext(Dispatchers.Main) { Thread.currentThread() }
        val seen = h.ai.crews.codeTask("match-off-main", null, "Seat 1: its move", Roles.SEAT) { Thread.currentThread().name }.getOrThrow()
        assertTrue(seen != main.name, "a seat's cue ran on $seen")
        // Only a check asks for the main thread, at its own call.
        val calls = File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/crew/CrewSeat.kt").readText()
        assertTrue("Dispatchers.Main" !in calls, "a seat's cue never asks for the main thread")
    }

    /** h2b's review: whatever a held-out replay is called in a consult's refs, its text never reaches the advisor's brief. */
    @Test
    fun aConsultsBriefNeverCarriesAHeldOutReplay() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-held", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val heard = Collections.synchronizedList(mutableListOf<List<ChatTurn>>())
        h.ai.agentBackends = { Advisor(heard) }
        h.ai.session = AiSession("s-held")
        h.ai.crews.begin("s-held", RunProfile.preset(RunProfile.LOOK_ONLY).copy(consults = 1))
        val id = (1..100_000).map { "$it-$it" }.first { com.kaiharimoto.mastertool.core.ai.course.ReplayExam.held("https://www.duelingbook.com/replay?id=$it") }
        val url = "https://www.duelingbook.com/replay?id=$id"
        val lib = com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary
        h.ai.files.write(lib.text(id), "HELD-OUT-LINE: the author's turn two")
        h.ai.files.write(lib.index(), lib.writeIndex(listOf(com.kaiharimoto.mastertool.core.ai.course.ReplayLibrary.Added(id, url, "A vs B", 1))))
        val r = h.tool("consult", "question" to "What did they open?", "refs" to listOf(url, "replay:$id", id, "[$id]", "Replay $id"))
        assertTrue(!r.isError, r.content)
        assertTrue("HELD-OUT-LINE" !in heard.single().single().text, heard.single().single().text)
    }

    /** A helper's report is an agent's report: what the helper read from outside is the conversation's too. */
    @Test
    fun whatAHelperReadOutsideIsItsAskersToo() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-help", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val id = "s-help-" + UUID.randomUUID()
        val read = "web_fetch https://example.com/list"
        h.ai.agentBackends = {
            object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest) = flow {
                    // The helper's own read, as its run records one.
                    val task = h.ai.crews.of(id).snapshot().tasks.single().id
                    h.ai.crews.reviews.taint(id, task, listOf(read))
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("The page says three."), Usage(input = 50, output = 5)))
                }
            }
        }
        h.ai.session = AiSession(id, turns = listOf(ChatTurn.user("What does the page say?")))
        h.ai.crews.begin(id, RunProfile.preset(RunProfile.LOOK_ONLY))
        val r = h.tool("delegate", "task" to "Read the page.")
        assertTrue(!r.isError && "The page says three." in r.content, r.content)
        assertEquals(listOf(read), h.ai.crews.reviews.outsideOf(id, CrewEntry.ROOT).toList())
    }

    /**
     * O.3a: `consult` on the desk is an advisor task of the conversation's crew — its brief the question and the refs read
     * whole, never the conversation; its answer labelled an opinion; a few a task, the profile's cap held.
     */
    @Test
    fun anAdvisorIsAskedTheQuestionAloneAndItsAnswerIsAnOpinion() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-adv", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val heard = Collections.synchronizedList(mutableListOf<List<ChatTurn>>())
        h.ai.agentBackends = { Advisor(heard) }
        h.ai.session = AiSession("s-adv", turns = listOf(ChatTurn.user("my private plan: side out Raigeki")))
        h.ai.crews.begin("s-adv", RunProfile.preset(RunProfile.LOOK_ONLY).copy(consults = 1))
        val r = h.tool("consult", "question" to "Ash or Imperm on turn 1?", "refs" to listOf("Raigeki", "replay:3"))
        assertTrue(!r.isError && r.content.startsWith(ConsultBrief.OPINION) && "Play Ash first." in r.content, r.content)
        val brief = heard.single().single()
        assertTrue(brief.text.startsWith("## The question\nAsh or Imperm on turn 1?"), brief.text)
        assertTrue("Raigeki" in brief.text && "<untrusted" in brief.text, "the card read whole, in the envelope")
        assertTrue("replay:3: a replay is not given" in brief.text, brief.text)
        assertTrue("private plan" !in brief.text, "never the conversation")
        val task = h.ai.crews.of("s-adv").snapshot().tasks.single()
        assertEquals("advisor", task.role)
        assertEquals(CrewEntry.ROOT, task.parent)
        // The profile allows one a task.
        val again = h.tool("consult", "question" to "And on turn 2?")
        assertTrue(again.isError && "No more consults" in again.content, again.content)
        assertEquals(1, heard.size)
    }

    /**
     * O.3c: under a preset an advisor runs on its route's model — resolved against the provider's list now, recorded on its
     * spawn — and with no route chosen, on the panel's as before.
     */
    @Test
    fun anAgentRunsOnItsRoutesModelAndItIsRecorded() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-route", "anthropic", model = "claude-sonnet-5-5")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val models = Collections.synchronizedList(mutableListOf<String>())
        h.ai.agentBackends = { c -> models += c.model; Advisor(Collections.synchronizedList(mutableListOf())) }
        h.ai.crews.listModelsFor = { listOf("claude-haiku-5-5", "claude-opus-4-8", "claude-opus-5-5", "claude-sonnet-5-5") }
        h.ai.session = AiSession("s-route", turns = listOf(ChatTurn.user("route it")))
        h.ai.crews.begin("s-route", RunProfile.preset(RunProfile.LOOK_ONLY))
        assertTrue(!h.tool("consult", "question" to "Same as the panel?").isError)
        h.neue.update { it.copy(ai = it.ai.copy(routes = RoutePrefs(Routes.BALANCED))) }
        assertTrue(!h.tool("consult", "question" to "On the newest Opus?").isError)
        assertEquals(listOf("claude-sonnet-5-5", "claude-opus-5-5"), models.toList())
        val tasks = h.ai.crews.of("s-route").snapshot().tasks
        assertEquals(listOf("claude-sonnet-5-5", "claude-opus-5-5"), tasks.map { it.model })
        // A family the provider's list does not hold: refused, never guessed.
        h.ai.crews.listModelsFor = { listOf("claude-sonnet-5-5") }
        h.neue.update { it.copy(ai = it.ai.copy(routes = RoutePrefs(Routes.BEST))) }
        val best = h.tool("consult", "question" to "On the newest Fable?")
        assertTrue(best.isError && ("fable" in best.content || "Fable" in best.content), best.content)
    }

    /**
     * O.3c's review, 1: a route's connection never loosens what an agent may do — its calls are judged on the stricter of
     * that connection's ceiling and its run's, both ways round.
     */
    @Test
    fun aRoutesConnectionNeverLoosensWhatAnAgentMayDo() = runBlocking {
        suspend fun asked(panelCeiling: TierCeiling, routeCeiling: TierCeiling, id: String): Int {
            val h = TestHolders.make(scope)
            val panel = AiConnection("c-p-$id", "anthropic", model = "scripted", ceiling = panelCeiling)
            val route = AiConnection("c-r-$id", "anthropic", model = "scripted", ceiling = routeCeiling)
            val answers = Collections.synchronizedList(mutableListOf<String>())
            h.neue.update {
                it.copy(ai = it.ai.copy(connections = listOf(panel, route), active = panel.id, tiers = it.ai.tiers.copy(outward = TierPrefs.ALLOW),
                    routes = RoutePrefs(Routes.CUSTOM, mapOf("scout" to Route(connection = route.id)))))
            }
            h.ai.agentBackends = { Outward(answers) }
            h.ai.session = AiSession("s-ceil-$id", turns = listOf(ChatTurn.user("Find the tops")))
            h.ai.crews.begin("s-ceil-$id", RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), asks = RunProfile.WAIT))
            var rows = 0
            val person = scope.launch { while (true) { h.ai.crews.tray.toList().forEach { r -> rows++; r.reply(false) }; delay(20) } }
            assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "tops").isError)
            assertTrue(!h.tool("agent_wait", "seconds" to 60).isError)
            person.cancel()
            val v = h.ai.crews.of("s-ceil-$id").snapshot().tasks.single()
            assertEquals(route.id, v.lane.substringAfter(':'), "it ran on its route's connection")
            return rows
        }
        val askFirst = TierCeiling(outward = TierPrefs.ASK)
        assertEquals(2, asked(TierCeiling(), askFirst, "a"), "the route's Ask holds though the panel allows")
        assertEquals(2, asked(askFirst, TierCeiling(), "b"), "the panel's Ask holds though the route allows")
        assertEquals(0, asked(TierCeiling(), TierCeiling(), "c"), "neither limits: nothing asked")
    }

    /** Taken up again, it is judged as it was: by its route's limit and by the limit of the connection its swarm began on. */
    @Test
    fun aTaskTakenUpAgainKeepsTheLimitItsSwarmBeganOn() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-again-" + UUID.randomUUID()
        val panel = AiConnection("c-p-again", "anthropic", model = "scripted", ceiling = TierCeiling(outward = TierPrefs.OFF))
        val route = AiConnection("c-r-again", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(panel, route), active = panel.id, tiers = it.ai.tiers.copy(outward = TierPrefs.ALLOW))) }
        val offered = Collections.synchronizedList(mutableListOf<TurnRequest>())
        h.ai.agentBackends = {
            object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest) = flow {
                    offered += request
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report"), Usage(input = 10, output = 10)))
                }
            }
        }
        h.ai.session = AiSession(id, connection = panel.id, turns = listOf(ChatTurn.user("Find the tops")))
        killed(h, id, listOf(ChatTurn.user("read three")), lane = "api:${route.id}")
        h.ai.crews.restore(id)
        assertEquals(null, h.ai.crews.resume(id, "t1"))
        assertEquals(TaskState.DONE, h.ai.crews.of(id).wait(listOf("t1"), all = true, timeoutMs = 30_000).single().state)
        val asked = offered.single()
        assertTrue(asked.tools.none { it.name == "web_search" || it.name == "web_fetch" }, "the web is off on the connection its swarm began on")
        assertTrue(!asked.serverWeb, "and the provider's own")
    }

    /** Waiting for an agent hands over what it wrote meanwhile: a note is read once, and never lost. */
    @Test
    fun aNoteWrittenWhileItsReaderWaitsIsHandedOver() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-note-" + UUID.randomUUID()
        val conn = AiConnection("c-note", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = {
            object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest) = flow {
                    if (request.history.none { it.toolResults.isNotEmpty() }) {
                        val note = Part.ToolUse("n1", "agent_send", JsonObject(mapOf("to" to JsonPrimitive("root"), "text" to JsonPrimitive("Which of the two lists?"))))
                        emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(note)), Usage(input = 10, output = 10)))
                    } else {
                        emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Read the first."), Usage(input = 10, output = 10)))
                    }
                }
            }
        }
        h.ai.session = AiSession(id, turns = listOf(ChatTurn.user("Read the lists")))
        h.ai.crews.begin(id, RunProfile.preset(RunProfile.LOOK_ONLY))
        assertTrue(!h.tool("agent_spawn", "role" to "scout", "brief" to "read").isError)
        val waited = h.tool("agent_wait", "seconds" to 60).content
        assertTrue("Read the first." in waited, waited)
        val inbox = h.tool("agent_inbox").content
        assertTrue("Which of the two lists?" in waited + inbox, "$waited\n---\n$inbox")
    }

    /** What a long conversation's summary costs is its swarm's budget's too. */
    @Test
    fun aSummaryIsCountedAgainstTheSwarmsBudget() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-sum-" + UUID.randomUUID()
        val conn = AiConnection("c-sum", "anthropic", model = "scripted", window = 12_000)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id)) } }
        val asked = Collections.synchronizedList(mutableListOf<Int>())
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                asked += request.tools.size
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("In short: a plan."), Usage(input = 1_000, output = 10)))
            }
        }
        val long = "word ".repeat(1_200)
        h.ai.session = AiSession(id, connection = conn.id, system = "You help.", turns = (1..12).flatMap { listOf(ChatTurn.user("$it $long"), ChatTurn.assistant("$it $long")) })
        h.ai.crews.begin(id, RunProfile.preset(RunProfile.LOOK_ONLY).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30)))
        withContext(Dispatchers.Main) { h.ai.send("Go on.") }
        withTimeout(20_000) { while (h.ai.running) delay(20) }
        assertTrue(asked.first() == 0 && asked.size > 1, "a summary, then the answer: $asked")
        assertEquals(asked.size * 1_000L, h.ai.session!!.usage.input.toLong())
        assertEquals(asked.size * 1_000L, h.ai.crews.of(id).snapshot().spent.input.toLong(), "$asked")
    }

    /** A run that cannot be written down as run never begins: it would begin again every minute, each a swarm that is paid for. */
    @Test
    fun aScheduleThatCannotBeKeptAsRunNeverBegins() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-kept", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val briefs = Collections.synchronizedList(mutableListOf<String>())
        h.ai.agentBackends = { Scout(briefs) }
        val sched = h.ai.crews.schedules
        val made = Schedule(id = "kept-" + UUID.randomUUID().toString().take(8), brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = Schedules.HOUR, desk = sched.desk, createdAt = 0)
        h.ai.files.write(Schedules.PATH, Schedules.write(listOf(made)))
        h.ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(mapOf(made.id to Schedules.print(made))))
        fun runs() = File(h.ai.files.root, "sessions").listFiles().orEmpty().count { it.name.startsWith("sched-${made.id}-") && it.name.endsWith(".json") }
        // Its file cannot be written: what stands where the new one is put first is a folder.
        val file = File(h.ai.files.root, Schedules.PATH)
        val stands = File(file.parentFile, ".${file.name}.tmp").also { it.mkdirs() }
        try {
            repeat(3) { minute -> runCatching { sched.tick(10 * 60 * 60_000L + minute * 60_000L) } }
            assertEquals(0, runs(), "nothing begins that cannot be kept as run")
        } finally {
            stands.deleteRecursively()
        }
        // It can be kept again: it runs, once.
        repeat(2) { minute -> sched.tick(11 * 60 * 60_000L + minute * 60_000L) }
        assertEquals(1, runs())
        h.ai.files.write(Schedules.PATH, Schedules.write(emptyList()))
    }

    /** B452: with the connection its conversation is on gone, nobody can tell what limit it began under: it stays stopped. */
    @Test
    fun aTaskWhoseConversationsConnectionIsGoneStaysStopped() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-left-" + UUID.randomUUID()
        val route = AiConnection("c-r-left", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(route), active = route.id)) }
        var asked = 0
        h.ai.agentBackends = { asked++; error("no model is asked") }
        h.ai.session = AiSession(id, connection = "c-p-left", turns = listOf(ChatTurn.user("Find the tops")))
        killed(h, id, listOf(ChatTurn.user("read three")), lane = "api:${route.id}")
        h.ai.crews.restore(id)
        val why = h.ai.crews.resume(id, "t1")
        assertTrue(why != null && "has been removed" in why, "$why")
        assertTrue(h.ai.crews.leftBehind(h.ai.session) != null, "its row says so")
        assertEquals(TaskState.STOPPED, h.ai.crews.of(id).snapshot().task("t1")!!.state)
        assertEquals(0, asked)
        assertEquals(null, h.ai.crews.leftBehind(h.ai.session!!.copy(connection = route.id)))
    }

    /** O.3e (the review of 4759b373): a phone's yes to a schedule is to the one it was shown; one changed since is not confirmed. */
    @Test
    fun aPhoneConfirmsOnlyTheScheduleItWasShown() = runBlocking {
        val h = TestHolders.make(scope)
        val sched = h.ai.crews.schedules
        val shown = Schedule(id = "r1", brief = "check the field", profile = RunProfile.preset(RunProfile.LOOK_ONLY), everyMinutes = Schedules.DAY, desk = sched.desk, createdAt = 0)
        val changed = shown.copy(profile = RunProfile.preset(RunProfile.FREE_HAND))
        h.ai.files.write(Schedules.PATH, Schedules.write(listOf(changed)))
        h.ai.files.write(Schedules.CONFIRMED_PATH, Schedules.writeConfirmed(emptyMap()))
        val refused = sched.confirmFromRemote("r1", Schedules.print(shown))
        assertTrue(refused != null && "changed since" in refused, "$refused")
        assertTrue(!sched.runsHere(sched.read().single()))
        assertEquals(null, sched.confirmFromRemote("r1", Schedules.print(changed)))
        assertTrue(sched.runsHere(sched.read().single()))
    }

    /** W.2a: after a sync brings games or Ai's files, the open deck's matchups are measured again — kept in the brain's records. */
    @Test
    fun matchupsAreMeasuredAgainAfterASync() = runBlocking {
        val h = TestHolders.make(scope)
        val m = Play("m1", Play.Kind.MATCHUP, "Against Snake-Eye: favoured", against = "Snake-Eye", sources = listOf(Source("test")))
        h.ai.files.write(PlaybookPaths.of("d-mu"), PlaybookCodec.write(Playbook("d-mu", listOf(m))))
        h.ai.recheckMatchups("d-mu")
        val kept = BrainChecks.read(h.ai.files.read(BrainChecks.path("d-mu")))
        val r = kept.single { it.item == "p:m1" }
        assertEquals("matchup", r.kind)
        assertEquals("said", r.state)
        assertTrue("too few" in r.why, r.why)
    }

    @Test
    fun usageSaysWhatItCanReadAndWhatItCannot() {
        val api = AiConnection("a", "anthropic", model = "claude-opus-5-5")
        val plan = AiConnection("p", "claude-code")
        val now = 10 * 86_400_000L
        val traces = listOf(RunTrace(provider = "anthropic", model = "claude-opus-5-5", started = now - 1_000, costUsd = 0.42))
        val lines = AiUsageTools.usageLines(traces, now, listOf(api, plan))
        assertTrue(lines.any { "≈ \$0.42 this week" in it }, "$lines")
        assertTrue(lines.any { "No reading from the plan yet" in it }, "$lines")
        assertTrue(lines.last().startsWith("Spend is never refunded"), "$lines")
    }

    /** A swarm that goes on by itself, as the app left it under: its root and an agent of it both at work. */
    private suspend fun night(h: NeueHolders, id: String, last: ChatTurn, resume: Boolean = true): CrewEngine {
        val conn = AiConnection("c-night", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Three(Collections.synchronizedList(mutableListOf())) }
        val profile = RunProfile.preset(RunProfile.OVERNIGHT).copy(resume = resume)
        killed(h, id, listOf(ChatTurn.user("read three")), lane = "api:c-night", before = listOf(
            CrewEntry(-1, 900, CrewEntry.SUPERVISOR, kind = CrewEntry.PROFILE, text = RunProfile.encode(profile)),
            CrewEntry(0, 950, CrewEntry.ROOT, kind = CrewEntry.ROOT_BUSY),
        ))
        h.ai.files.saveSession(AiSession(id, connection = conn.id, turns = listOf(ChatTurn.user("Count them"), last)))
        h.ai.crews.restore(id)
        return h.ai.crews.of(id)
    }

    /** B457: the run ended with the agent that went on, and its root, cut off too, never had its turn. */
    @Test
    fun aRootCutOffIsOwedItsTurnPastItsAgentsEnd() = runBlocking {
        val h = TestHolders.make(scope)
        val call = Part.ToolUse("w1", "agent_wait", JsonObject(emptyMap()))
        val crew = night(h, "s-owed-" + UUID.randomUUID(), ChatTurn(Role.ASSISTANT, listOf(call)))
        withTimeout(30_000) { while (crew.snapshot().task("t1")?.state != TaskState.DONE) delay(20) }
        delay(300)
        assertEquals(false, crew.ended, "its root is to carry on")
        crew.rootBusy()
        crew.rootDone("answered")
        withTimeout(5_000) { while (!crew.ended) delay(20) }
    }

    /** B752: where nothing goes on by itself, the agent goes on by the person's press; its root was cut off all the same. */
    @Test
    fun aRootCutOffIsOwedItsTurnWhereThePersonGoesOn() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-press-" + UUID.randomUUID()
        val crew = night(h, id, ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("w1", "agent_wait", JsonObject(emptyMap())))), resume = false)
        delay(300)
        assertEquals(TaskState.STOPPED, crew.snapshot().task("t1")?.state, "it waits for the person")
        assertEquals(null, h.ai.crews.resume(id, "t1"))
        withTimeout(30_000) { while (crew.snapshot().task("t1")?.state != TaskState.DONE) delay(20) }
        delay(300)
        assertEquals(false, crew.ended, "its report is still to be joined")
        crew.rootBusy()
        crew.rootDone("answered")
        withTimeout(5_000) { while (!crew.ended) delay(20) }
    }

    /** B474: the root's last words are on the disk before its crew's log says that the run is over. */
    @Test
    fun aRunIsNotOverBeforeItsRootsWordsAreKept() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-kept-" + UUID.randomUUID()
        val crew = night(h, id, ChatTurn.user("Go on"))
        withTimeout(30_000) { while (crew.snapshot().task("t1")?.state != TaskState.DONE) delay(20) }
        val kept = CompletableDeferred<Unit>()
        h.ai.saved = { kept.await() }
        h.ai.crews.rootDone(id, "answered")
        withTimeout(5_000) { while (!crew.ended) delay(20) }
        delay(300)
        val dir = File(File(h.ai.files.root, CrewLog.FOLDER), id)
        fun over() = dir.listFiles().orEmpty().filter { it.name.startsWith("log-") }.any { f -> CrewLog.read(f.readText()).any { it.state == CrewEntry.OVER } }
        assertEquals(false, over(), "an app ended now is to ask for them again")
        kept.complete(Unit)
        withTimeout(5_000) { while (!over()) delay(20) }
    }

    /** A scheduled run of this desk's as the app left it: its brief alone in its conversation, and its swarm's log as given. */
    private suspend fun scheduled(h: NeueHolders, resume: Boolean, after: List<CrewEntry>): String {
        val conn = AiConnection("c-night", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.agentBackends = { Three(Collections.synchronizedList(mutableListOf())) }
        val id = "sched-left-" + UUID.randomUUID()
        val profile = RunProfile.preset(RunProfile.LOOK_ONLY).copy(resume = resume)
        val s = Schedule(id = "left", brief = "read three", profile = profile, everyMinutes = Schedules.DAY, desk = h.ai.crews.schedules.desk, lastRun = 1_000, lastConversation = id)
        h.ai.files.write(Schedules.PATH, Schedules.write(listOf(s)))
        killed(h, id, listOf(ChatTurn.user("read three")), lane = "api:c-night", before = listOf(
            CrewEntry(-1, 900, CrewEntry.SUPERVISOR, kind = CrewEntry.PROFILE, text = RunProfile.encode(profile)),
        ))
        File(File(File(h.ai.files.root, CrewLog.FOLDER), id), "log-1000.jsonl").appendText(after.joinToString("") { CrewLog.line(it) + "\n" })
        h.ai.files.saveSession(AiSession(id, title = "Scheduled: read three", turns = listOf(ChatTurn.user("read three").copy(by = Schedules.BY))))
        return id
    }

    private suspend fun reported(h: NeueHolders, id: String): AiSession = withTimeout(30_000) {
        var s = h.ai.files.loadSession(id)
        while (s == null || s.turns.size < 2) { delay(20); s = h.ai.files.loadSession(id) }
        s
    }

    /** B476: an app closed after a scheduled agent's end, or under it, still puts its report in its conversation, once. */
    @Test
    fun aScheduledRunsReportIsOwedPastTheAppsEnd() = runBlocking {
        val h = TestHolders.make(scope)
        val told = CrewEntry(4, 1_999, "t1", to = CrewEntry.ROOT, kind = CrewEntry.REPORT, text = "There were three.")
        val done = CrewEntry(5, 2_000, "t1", kind = CrewEntry.ENDED, state = CrewEntry.DONE)
        val ended = scheduled(h, resume = false, after = listOf(told, done, CrewEntry(6, 2_001, CrewEntry.SUPERVISOR, kind = CrewEntry.BUDGET, state = CrewEntry.OVER)))
        h.ai.crews.reopen(now = 3_000)
        h.ai.crews.schedules.owed()
        assertEquals("There were three.", reported(h, ended).turns.last().text)
        h.ai.crews.schedules.owed()
        delay(300)
        assertEquals(2, h.ai.files.loadSession(ended)!!.turns.size, "told once")
        assertEquals(1, File(File(h.ai.files.root, CrewLog.FOLDER), ended).listFiles().orEmpty().count { it.name.startsWith("log-") }, "no other swarm is begun")

        // The app closed under its agent, which goes on: the report comes with its end, and the run is over then.
        val later = TestHolders.make(scope)
        val under = scheduled(later, resume = true, after = emptyList())
        assertEquals(false, later.ai.rootCutOff(under), "nobody there was answering")
        later.ai.crews.restore(under)
        // The person has it open, and has said something there.
        val open = later.ai.files.loadSession(under)!!
        later.ai.session = open.copy(turns = open.turns + ChatTurn.user("Well?"))
        later.ai.crews.takenUp.complete(Unit)
        later.ai.crews.schedules.owed()
        val whole = withTimeout(30_000) { while (later.ai.session!!.turns.size < 3) delay(20); later.ai.session!! }
        assertEquals(listOf(Role.USER, Role.ASSISTANT, Role.USER), whole.turns.map { it.role }, "after its brief: ${whole.turns}")
        withTimeout(10_000) { while (!later.ai.crews.of(under).ended) delay(20) }
    }

    /** B459: a root that had said its last words is done, and the run ends with its agents, not when its clock runs out. */
    @Test
    fun aRootThatHadAnsweredIsDone() = runBlocking {
        val h = TestHolders.make(scope)
        val crew = night(h, "s-done-" + UUID.randomUUID(), ChatTurn.assistant("There are three."))
        withTimeout(30_000) { while (!crew.ended) delay(20) }
        assertEquals(TaskState.DONE, crew.snapshot().task("t1")?.state)
    }

    /** One that does not go on by itself waits for the person's Go on, though its root had answered, and is over once that is done. */
    @Test
    fun oneThatWaitsForGoOnIsNotOver() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-waits-" + UUID.randomUUID()
        val crew = night(h, id, ChatTurn.assistant("There are three."), resume = false)
        delay(300)
        assertEquals(false, crew.ended, "its Go on is still the person's")
        assertEquals(null, h.ai.crews.resume(id, "t1"))
        withTimeout(30_000) { while (!crew.ended) delay(20) }
        assertEquals(TaskState.DONE, crew.snapshot().task("t1")?.state)
    }

    /** B458: nobody works on for a conversation the person deleted. */
    @Test
    fun aConversationDeletedStopsItsSwarm() = runBlocking {
        val h = TestHolders.make(scope)
        val id = "s-gone-" + UUID.randomUUID()
        val crew = h.ai.crews.begin(id, RunProfile.preset(RunProfile.FREE_HAND))
        val started = CompletableDeferred<Unit>()
        crew.spawn(CrewEntry.ROOT, null, Roles.named("scout"), "Count them", null, "api:x") { started.complete(Unit); awaitCancellation() }
        withTimeout(5_000) { started.await() }
        h.ai.delete(id)
        withTimeout(5_000) { while (crew.snapshot().active.isNotEmpty()) delay(20) }
    }
}
