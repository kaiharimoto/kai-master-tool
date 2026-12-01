package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Phase O, O.1: the crew's supervisor, its log and its limits — all code, held here without a model. */
class CrewTest {
    private fun TestScope.engine(bounds: CrewBounds = CrewBounds(), atOnce: Int = 4, written: MutableList<CrewEntry>? = null) =
        CrewEngine("c1", backgroundScope, bounds, now = { testScheduler.currentTime }, persist = { written?.add(it) }, atOnce = { atOnce })

    private val scout = Roles.SCOUT

    @Test
    fun scoutsRunAtOnceAndTheirReportsJoin() = runTest {
        val e = engine()
        val ids = (1..3).map { n ->
            e.spawn(CrewEntry.ROOT, null, scout, "Read list $n", null, "api") { w ->
                delay(1_000L * n)
                CrewEngine.Outcome("Found $n in ${w.task}")
            }.task!!
        }
        assertEquals(listOf("t1", "t2", "t3"), ids)
        val ended = e.wait(ids, all = true, timeoutMs = 60_000)
        assertEquals(listOf(TaskState.DONE, TaskState.DONE, TaskState.DONE), ended.map { it.state })
        assertEquals(listOf("Found 1 in t1", "Found 2 in t2", "Found 3 in t3"), ended.map { it.report })
        assertEquals(3_000L, testScheduler.currentTime, "at once: the longest, not the sum")
    }

    @Test
    fun aLaneRunsNoMoreAtOnceThanItsLimit() = runTest {
        val e = engine(atOnce = 1)
        var running = 0
        var most = 0
        val ids = (1..3).map { n ->
            e.spawn(CrewEntry.ROOT, null, scout, "job $n", null, "plan") {
                running++
                most = maxOf(most, running)
                delay(1_000)
                running--
                CrewEngine.Outcome("ok")
            }.task!!
        }
        e.wait(ids, all = true, timeoutMs = 60_000)
        assertEquals(1, most, "a plan's command-line app one at a time")
        assertEquals(3_000L, testScheduler.currentTime)
    }

    @Test
    fun waitForAnyReturnsAtTheFirstEnd() = runTest {
        val e = engine()
        val fast = e.spawn(CrewEntry.ROOT, null, scout, "fast", null, "api") { delay(10); CrewEngine.Outcome("fast") }.task!!
        val slow = e.spawn(CrewEntry.ROOT, null, scout, "slow", null, "api") { delay(10_000); CrewEngine.Outcome("slow") }.task!!
        val got = e.wait(listOf(fast, slow), all = false, timeoutMs = 60_000)
        assertEquals(TaskState.DONE, got.first { it.id == fast }.state)
        assertEquals(TaskState.RUNNING, got.first { it.id == slow }.state)
    }

    @Test
    fun theLimitsAreTheEnginesNotTheAgents() = runTest {
        val e = engine(CrewBounds(tasks = 2, lifetime = 3))
        val a = e.spawn(CrewEntry.ROOT, null, scout, "a", null, "api") { awaitCancellation() }.task!!
        e.spawn(CrewEntry.ROOT, null, scout, "b", null, "api") { awaitCancellation() }
        val third = e.spawn(CrewEntry.ROOT, null, scout, "c", null, "api") { CrewEngine.Outcome("c") }
        assertNull(third.task)
        assertTrue(third.refused!!.contains("at once"), third.refused)
        // Ended agents free their place (O.1's review: a conversation's 25th delegate was refused for ever)…
        e.cancel(listOf(a))
        e.wait(listOf(a), all = true, timeoutMs = 10_000)
        val c = assertNotNull(e.spawn(CrewEntry.ROOT, null, scout, "c", null, "api") { CrewEngine.Outcome("c") }.task)
        e.wait(listOf(c), all = true, timeoutMs = 10_000)
        // …within a lifetime far above any real run.
        val past = e.spawn(CrewEntry.ROOT, null, scout, "d", null, "api") { CrewEngine.Outcome("d") }
        assertTrue(past.refused!!.contains("its most"), past.refused)
        e.cancelAll()
        // A scout starts no agents of its own, whatever it asks for.
        val e2 = engine()
        val t = e2.spawn(CrewEntry.ROOT, null, scout, "a", null, "api") { awaitCancellation() }.task!!
        val child = e2.spawn(t, scout, scout, "b", null, "api") { CrewEngine.Outcome("b") }
        assertTrue(child.refused!!.contains("may not start"), child.refused)
        // An unknown role and an empty brief are refused, with words.
        assertNotNull(e2.spawn(CrewEntry.ROOT, null, null, "x", null, "api") { CrewEngine.Outcome("") }.refused)
        assertNotNull(e2.spawn(CrewEntry.ROOT, null, scout, "  ", null, "api") { CrewEngine.Outcome("") }.refused)
        e2.cancelAll()
    }

    @Test
    fun depthIsCountedFromTheRoot() {
        val lead = scout.copy(name = "lead", spawns = setOf("scout", "lead"))
        val entries = listOf(
            CrewEntry(1, 0, "t1", kind = CrewEntry.SPAWNED, role = "lead", parent = CrewEntry.ROOT),
            CrewEntry(2, 0, "t2", kind = CrewEntry.SPAWNED, role = "lead", parent = "t1"),
            CrewEntry(3, 0, "t3", kind = CrewEntry.SPAWNED, role = "lead", parent = "t2"),
        )
        val s = CrewFold.fold(entries)
        assertEquals(3, s.depth("t3"))
        assertNull(CrewRules.refusal(s, "t2", lead, scout, CrewBounds(depth = 3)))
        assertNotNull(CrewRules.refusal(s, "t3", lead, scout, CrewBounds(depth = 3)), "a fourth level is refused")
    }

    @Test
    fun cancellingATaskCancelsWhatItStartedAndTheLogSaysSo() = runTest {
        val lead = scout.copy(name = "lead", spawns = setOf("scout"))
        val e = engine()
        val started = CompletableDeferred<Unit>()
        val t1 = e.spawn(CrewEntry.ROOT, null, lead, "lead", null, "api") { w ->
            e.spawn(w.task, lead, scout, "child", null, "api") { started.complete(Unit); awaitCancellation() }
            awaitCancellation()
        }.task!!
        started.await()
        assertEquals(2, e.cancel(listOf(t1)))
        e.wait(listOf("t1", "t2"), all = true, timeoutMs = 10_000)
        val s = e.snapshot()
        assertEquals(TaskState.CANCELLED, s.task("t1")!!.state)
        assertEquals(TaskState.CANCELLED, s.task("t2")!!.state)
    }

    @Test
    fun aFailureIsAnEndWithWhyNeverACrash() = runTest {
        val e = engine()
        val t = e.spawn(CrewEntry.ROOT, null, scout, "boom", null, "api") { error("the provider fell over") }.task!!
        val v = e.wait(listOf(t), all = true, timeoutMs = 10_000).single()
        assertEquals(TaskState.FAILED, v.state)
        assertEquals("the provider fell over", v.why)
    }

    @Test
    fun aToolStillWorkingIsNeverTakenForAStall() = runTest {
        val e = engine(CrewBounds(stallMs = 60_000))
        val t = e.spawn(CrewEntry.ROOT, null, scout, "a long video", null, "api") { w ->
            w.tool { delay(300_000) } // five quiet minutes inside one tool: working, not stalled
            CrewEngine.Outcome("watched")
        }.task!!
        val v = e.wait(listOf(t), all = true, timeoutMs = 600_000).single()
        assertEquals(TaskState.DONE, v.state, v.why)
    }

    @Test
    fun aStalledTaskIsEndedByTheWatchdog() = runTest {
        val e = engine(CrewBounds(stallMs = 60_000))
        val t = e.spawn(CrewEntry.ROOT, null, scout, "hang", null, "api") { awaitCancellation() }.task!!
        val v = e.wait(listOf(t), all = true, timeoutMs = 600_000).single()
        assertEquals(TaskState.FAILED, v.state)
        assertTrue(v.why.startsWith("Stalled"), v.why)
    }

    @Test
    fun notesReachTheInboxAndTheFooterSaysSo() = runTest {
        val e = engine()
        val read = CompletableDeferred<List<CrewEntry>>()
        val go = CompletableDeferred<Unit>()
        val t = e.spawn(CrewEntry.ROOT, null, scout, "job", null, "api") { w ->
            go.await()
            assertEquals(1, w.unread())
            read.complete(w.inbox())
            assertEquals(0, w.unread(), "read once")
            CrewEngine.Outcome("done")
        }.task!!
        assertNull(e.send(CrewEntry.ROOT, t, "Only the 2026 lists"))
        assertNotNull(e.send(CrewEntry.ROOT, "t9", "nobody"), "there is no t9")
        go.complete(Unit)
        assertEquals("Only the 2026 lists", read.await().single().text)
        e.wait(listOf(t), all = true, timeoutMs = 10_000)
        // The root's inbox holds the scout's report and its end.
        val root = e.inbox(CrewEntry.ROOT)
        assertEquals(listOf(CrewEntry.REPORT, CrewEntry.ENDED), root.map { it.kind })
        assertEquals("", CrewView.footer(0))
        assertTrue(CrewView.footer(2).contains("agent_inbox"))
    }

    @Test
    fun goingRoundInCirclesIsSeen() = runTest {
        val e = engine()
        var circling = false
        val t = e.spawn(CrewEntry.ROOT, null, scout, "job", null, "api") { w ->
            w.called("card_info {x}")
            w.called("card_info {x}")
            circling = w.called("card_info {x}")
            CrewEngine.Outcome("ok")
        }.task!!
        e.wait(listOf(t), all = true, timeoutMs = 10_000)
        assertTrue(circling)
        assertFalse(CrewRules.circling(listOf("a", "b", "a")))
    }

    @Test
    fun theLogIsWrittenInOrderAndReadsBackAsTheSameCrew() = runTest {
        val written = mutableListOf<CrewEntry>()
        val e = engine(written = written)
        val t = e.spawn(CrewEntry.ROOT, null, scout, "job", 3, "api") { w ->
            w.progress("Reading the lists")
            w.spent(Usage(input = 100, output = 20))
            w.spent(Usage(input = 50, output = 10, costUsd = 0.01))
            CrewEngine.Outcome("report")
        }.task!!
        e.wait(listOf(t), all = true, timeoutMs = 10_000)
        assertEquals((1..written.size).toList(), written.map { it.seq })
        val text = written.joinToString("\n") { CrewLog.line(it) } + "\n{torn"
        val back = CrewFold.fold(CrewLog.read(text), live = false)
        assertEquals(e.snapshot(), back, "the file is the crew")
        val task = back.task(t)!!
        assertEquals(3, task.steps)
        assertEquals("Reading the lists", task.progress)
        assertEquals(150L, task.spent.input)
        assertEquals(150L, back.spent.input)
    }

    @Test
    fun readBackATaskWithNoEndWasStopped() {
        val entries = listOf(
            CrewEntry(1, 0, "t1", kind = CrewEntry.SPAWNED, role = "scout", parent = CrewEntry.ROOT),
            CrewEntry(2, 0, "t1", kind = CrewEntry.STARTED),
            CrewEntry(3, 0, "t1", kind = "a-newer-builds-kind", text = "passed over"),
        )
        assertEquals(TaskState.RUNNING, CrewFold.fold(entries).task("t1")!!.state)
        assertEquals(TaskState.STOPPED, CrewFold.fold(entries, live = false).task("t1")!!.state)
    }

    @Test
    fun aScoutOnlyLooksAndNoHelperCanStartAgents() {
        assertTrue((scout.tools - Roles.TALK).all { it in AiTools.readOnly }, "a scout's tools only read")
        assertTrue("agent_inbox" in scout.tools, "the footer's agent_inbox is one it holds")
        assertTrue(scout.spawns.isEmpty())
        assertTrue(CrewTools.names.none { it in AiTools.readOnly }, "no helper holds the crew's tools")
        CrewTools.all.forEach { assertEquals(ToolTier.READ, ToolTiers.of(it), it.name) }
    }

    // ---- reading tools in one round, at once (O.1) ------------------------------------------

    private class TwoRounds(val calls: List<Part.ToolUse>) : ModelBackend {
        override val runsOwnLoop = false
        var n = 0
        val sent = mutableListOf<TurnRequest>()
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            sent += request
            n++
            if (n == 1) emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, calls)))
            else emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("done")))
        }
    }

    private fun call(id: String, name: String) = Part.ToolUse(id, name, JsonObject(mapOf("x" to JsonPrimitive(1))))

    @Test
    fun readingCallsOfOneRoundRunAtOnceAndWritesKeepTheirPlace() = runTest {
        val calls = listOf(call("a", "card_info"), call("b", "card_info"), call("c", "edit_deck"), call("d", "card_info"), call("e", "card_info"))
        val backend = TwoRounds(calls)
        val order = mutableListOf<String>()
        val loop = AgentLoop(backend, { c ->
            order += "start ${c.id}"
            delay(1_000)
            order += "end ${c.id}"
            Part.ToolResult(c.id, c.name, "ok ${c.id}")
        }, together = { it.name == "card_info" })
        val start = testScheduler.currentTime
        loop.run(TurnRequest("s", listOf(ChatTurn.user("go")), AiTools.all)).toList()
        assertEquals(3_000L, testScheduler.currentTime - start, "a+b together, c alone, d+e together")
        assertTrue(order.indexOf("end c") < order.indexOf("start d"), "the write runs alone, in its place")
        assertTrue(order.indexOf("start b") < order.indexOf("end a"), "the reads beside each other overlap")
        assertEquals(listOf("a", "b", "c", "d", "e"), backend.sent[1].history.last().toolResults.map { it.id }, "results in the order asked")
    }

    @Test
    fun withoutTogetherEveryCallRunsAlone() = runTest {
        val calls = listOf(call("a", "card_info"), call("b", "card_info"))
        val start = testScheduler.currentTime
        AgentLoop(TwoRounds(calls), { c -> delay(1_000); Part.ToolResult(c.id, c.name, "ok") })
            .run(TurnRequest("s", listOf(ChatTurn.user("go")), AiTools.all)).toList()
        assertEquals(2_000L, testScheduler.currentTime - start, "the panel's tools, one after another as always")
    }
}
