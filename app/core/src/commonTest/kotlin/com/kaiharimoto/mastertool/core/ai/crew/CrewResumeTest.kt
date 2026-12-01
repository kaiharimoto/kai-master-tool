package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Phase O, O.2b: a crew taken up again after the app closed under it. The proof the review asked for: a study of three
 * parts, killed at every boundary and in the middle of every part, then resumed from its log, ends exactly as one never
 * stopped — every file it wrote equal, its report equal.
 */
class CrewResumeTest {
    private val parts = listOf("one", "two", "three")

    /** A study whose every part sets its own writes back at its start, as `partBegun` does for a course's. */
    private suspend fun study(w: CrewEngine.Work, files: MutableMap<String, String>): CrewEngine.Outcome {
        val from = if (w.lastPart.isEmpty()) 0 else parts.indexOf(w.lastPart).coerceAtLeast(0)
        for (i in from until parts.size) {
            val p = parts[i]
            w.part(p)
            files.keys.removeAll { it.startsWith("$p/") }
            files["$p/notes.md"] = "notes of $p"
            delay(1_000)
            files["$p/playbook.json"] = "{\"part\":\"$p\",\"entries\":${i + 1}}"
            w.spent(Usage(input = 10, output = 10))
            delay(1_000)
        }
        return CrewEngine.Outcome("report: " + files.keys.sorted().joinToString())
    }

    private fun TestScope.engine(scope: CoroutineScope, history: List<CrewEntry> = emptyList()) =
        CrewEngine("c1", scope, CrewBounds(), now = { testScheduler.currentTime }, history = history)

    @Test
    fun aStoppedStudyEndsAsAWholeOne() = runTest {
        val whole = mutableMapOf<String, String>()
        val e0 = engine(backgroundScope)
        val id0 = e0.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "study", null, "api") { study(it, whole) }.task!!
        val unstopped = e0.wait(listOf(id0), all = true, timeoutMs = 60_000).single()
        assertEquals(TaskState.DONE, unstopped.state)

        // Killed in the middle of every part and just after every boundary.
        for (killAt in listOf(500L, 1_500L, 2_000L, 2_500L, 3_500L, 4_000L, 4_500L, 5_500L)) {
            val files = mutableMapOf<String, String>()
            val life = Job()
            val e1 = engine(CoroutineScope(backgroundScope.coroutineContext + life))
            val t = e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "study", null, "api") { study(it, files) }.task!!
            delay(killAt)
            // The app closes: what the log holds is what was written by then; nothing more reaches it.
            val left = e1.entries.value
            life.cancel()

            val e2 = engine(backgroundScope, history = left)
            assertEquals(TaskState.STOPPED, e2.snapshot().task(t)!!.state, "at $killAt")
            assertNull(e2.resume(t, Roles.SCOUT) { study(it, files) }, "at $killAt")
            val v = e2.wait(listOf(t), all = true, timeoutMs = 60_000).single()
            assertEquals(TaskState.DONE, v.state, "at $killAt: ${v.why}")
            assertEquals(whole, files, "the files of a study stopped at $killAt")
            assertEquals(unstopped.report, v.report, "the report of a study stopped at $killAt")
        }
    }

    @Test
    fun onlyAStoppedTaskIsResumedAndOnlyOnce() = runTest {
        val life = Job()
        val e1 = engine(CoroutineScope(backgroundScope.coroutineContext + life))
        val done = e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "quick", null, "api") { CrewEngine.Outcome("ok") }.task!!
        e1.wait(listOf(done), all = true, timeoutMs = 10_000)
        val long = e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "long", null, "api") { delay(60_000); CrewEngine.Outcome("long") }.task!!
        delay(1_000)
        val left = e1.entries.value
        life.cancel()

        val e2 = engine(backgroundScope, history = left)
        assertNotNull(e2.resume(done, Roles.SCOUT) { CrewEngine.Outcome("again") }, "a finished task is not taken up again")
        assertNotNull(e2.resume("t9", Roles.SCOUT) { CrewEngine.Outcome("x") })
        assertNull(e2.resume(long, Roles.SCOUT) { delay(1_000); CrewEngine.Outcome("long, resumed") })
        assertNotNull(e2.resume(long, Roles.SCOUT) { CrewEngine.Outcome("twice") }, "running already")
        assertEquals("long, resumed", e2.wait(listOf(long), all = true, timeoutMs = 10_000).single().report)
        // Opened again, a log is marked once: no second stop for a task already marked.
        val e3 = engine(backgroundScope, history = e2.entries.value)
        assertEquals(e2.entries.value.size, e3.entries.value.size)
    }

    @Test
    fun aTaskWhoseTranscriptPassedItsCapIsNotResumed() = runTest {
        val life = Job()
        val e1 = engine(CoroutineScope(backgroundScope.coroutineContext + life))
        val t = e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "big", null, "api") { w -> w.transcriptFull(); delay(60_000); CrewEngine.Outcome("x") }.task!!
        delay(1_000)
        val left = e1.entries.value
        life.cancel()
        val e2 = engine(backgroundScope, history = left)
        assertTrue(e2.resume(t, Roles.SCOUT) { CrewEngine.Outcome("x") }!!.contains("cap"))
    }

    /** The review of 81dc8074, 1, at the engine: the root answering and a task working when the app closed. */
    @Test
    fun aRootBusyWhenTheAppClosedIsClosedOnReopening() = runTest {
        val life = Job()
        val b = CrewBudget(RunBudget(RunBudget.CLOCK, minutes = 30), started = 0)
        val e1 = CrewEngine("c1", CoroutineScope(backgroundScope.coroutineContext + life), CrewBounds(), now = { testScheduler.currentTime }, budget = b, ask = { true })
        e1.rootBusy()
        e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { w -> repeat(100) { w.tool { delay(60_000) } }; CrewEngine.Outcome("x") }
        delay(10 * 60_000)
        val left = e1.entries.value
        life.cancel()
        delay(8 * 60 * 60_000L)
        val e2 = CrewEngine("c1", backgroundScope, CrewBounds(), now = { testScheduler.currentTime }, budget = b, ask = { true }, history = left)
        assertTrue(e2.entries.value.any { it.kind == CrewEntry.ROOT_IDLE && it.text == CrewClock.CLOSED }, "the root's turn closed")
        delay(30_000)
        val used = e2.shownUsed()!!
        assertTrue(used in 0.30..0.36, "the ten minutes before the close, not the night: $used")
        assertNull(e2.snapshot().limit)
    }

    /** A budget's question the app closed under is closed in the log and asked again if it still stands. */
    @Test
    fun aQuestionTheAppClosedUnderIsAskedAgain() = runTest {
        val life = Job()
        val b = CrewBudget(RunBudget(RunBudget.CLOCK, minutes = 10), started = 0)
        var asked = 0
        val e1 = CrewEngine("c1", CoroutineScope(backgroundScope.coroutineContext + life), CrewBounds(), now = { testScheduler.currentTime }, budget = b, ask = { asked++; delay(Long.MAX_VALUE / 4); true })
        e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { w -> repeat(100) { w.tool { delay(30_000) } }; CrewEngine.Outcome("x") }
        delay(9 * 60_000)
        assertEquals(1, asked)
        val left = e1.entries.value
        life.cancel()
        val e2 = CrewEngine("c1", backgroundScope, CrewBounds(), now = { testScheduler.currentTime }, budget = b, ask = { asked++; false }, history = left)
        assertTrue(e2.entries.value.any { it.kind == CrewEntry.BUDGET && it.state == CrewEntry.CLOSED })
        val t = e2.snapshot().tasks.single().id
        assertNull(e2.resume(t, Roles.SCOUT) { w -> repeat(100) { w.tool { delay(30_000) } }; CrewEngine.Outcome("x") })
        e2.wait(listOf(t), all = true, timeoutMs = 60 * 60_000)
        assertEquals(2, asked, "asked again, and the No stopped it")
        assertTrue(e2.snapshot().limit!!.startsWith("The person stopped it"))
    }

    @Test
    fun aResumedCrewKeepsItsBudgetAndItsClockSkipsTheNight() = runTest {
        val life = Job()
        val b = CrewBudget(RunBudget(RunBudget.CLOCK, minutes = 30), started = 0)
        val e1 = CrewEngine("c1", CoroutineScope(backgroundScope.coroutineContext + life), CrewBounds(), now = { testScheduler.currentTime }, budget = b, ask = { true })
        val t = e1.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { w -> repeat(100) { w.tool { delay(60_000) } }; CrewEngine.Outcome("x") }.task!!
        delay(10 * 60_000)
        val left = e1.entries.value
        life.cancel()
        delay(8 * 60 * 60_000L) // the night, closed
        val e2 = CrewEngine("c1", backgroundScope, CrewBounds(), now = { testScheduler.currentTime }, budget = b, ask = { true }, history = left)
        assertNull(e2.resume(t, Roles.SCOUT) { w -> repeat(100) { w.tool { delay(60_000) } }; CrewEngine.Outcome("x") })
        delay(60_000)
        val used = e2.shownUsed()!!
        assertTrue(used in 0.33..0.40, "eleven or so minutes of thirty, not the night: $used")
        assertNull(e2.snapshot().limit)
    }
}
