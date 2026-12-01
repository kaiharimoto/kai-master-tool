package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.neue.ai.AiUsageTools
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.async
import com.kaiharimoto.neue.ai.crew.Crews
import com.kaiharimoto.neue.ai.Confirm
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.util.Collections
import java.util.UUID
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
        ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), name, buildJsonObject { args.forEach { (k, v) -> if (v is Int) put(k, v) else put(k, v.toString()) } }))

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
        val shown = h.ai.crews.shown["s-budget"]!!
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
}
