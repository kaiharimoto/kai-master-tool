package com.kaiharimoto.mastertool.core.ai.crew

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.withTimeoutOrNull

/** What two hands ask of a crew in the very same moment, each moment held open (B1228: a stopped agent told to go on as its crew's run ends). */
class CrewEndRaceTest {
    private val budget = CrewBudget(RunBudget(RunBudget.CLOCK, minutes = 30), started = 0)

    @Test
    fun anAgentGoneOnWithAsTheRunEndsKeepsItOpen() = runBlocking {
        val life = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val before = CrewEngine("c1", life, now = { 1 }, budget = budget)
        val begun = CompletableDeferred<Unit>()
        val task = before.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "look", null, "api") { begun.complete(Unit); awaitCancellation() }.task!!
        withTimeout(5_000) { begun.await() }
        val left = before.entries.value
        life.cancel()

        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            // The clock is read between the look that lets it go on and the line that says so: that moment is held open here, until
            // the root's end has ended the run, or has had long enough and waits for the engine.
            var hold: (() -> Unit)? = null
            val crew = CrewEngine("c1", scope, now = { hold?.also { hold = null }?.invoke(); 2 }, budget = budget, history = left)
            val ended = CompletableDeferred<Unit>()
            hold = {
                scope.launch {
                    crew.rootDone()
                    ended.complete(Unit)
                }
                runBlocking { withTimeoutOrNull(500) { ended.await() } }
            }
            val go = CompletableDeferred<Unit>()
            assertNull(crew.resume(task, Roles.SCOUT) { go.await(); CrewEngine.Outcome("seen") })
            withTimeout(5_000) { ended.await() }
            assertFalse(crew.ended, "its agent works")
            go.complete(Unit)
            withTimeout(5_000) { crew.until(5_000) { s -> s.takeIf { it.over } } }
            assertTrue(crew.ended, "and it ends with it")
        } finally {
            scope.cancel()
        }
    }

    /** A Stop as an agent is being begun, or told to go on: it is stopped, and never works on (each is paid for). */
    @Test
    fun aStopAsAnAgentBeginsStopsIt() = runBlocking {
        for (again in listOf(false, true)) {
            val life = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            var left = emptyList<CrewEntry>()
            if (again) {
                val before = CrewEngine("c1", life, now = { 1 })
                val begun = CompletableDeferred<Unit>()
                before.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "look", null, "api") { begun.complete(Unit); awaitCancellation() }
                withTimeout(5_000) { begun.await() }
                left = before.entries.value
                life.cancel()
            }
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            try {
                var hold: ((CrewEntry) -> Unit)? = null
                val crew = CrewEngine("c1", scope, now = { 2 }, persist = { e -> hold?.invoke(e) }, history = left)
                val stopped = CompletableDeferred<Int>()
                hold = { e ->
                    if (e.kind == if (again) CrewEntry.RESUMED else CrewEntry.SPAWNED) {
                        hold = null
                        scope.launch { stopped.complete(crew.cancelAll()) }
                        runBlocking { withTimeoutOrNull(500) { stopped.await() } }
                    }
                }
                val go = CompletableDeferred<Unit>()
                val work: suspend (CrewEngine.Work) -> CrewEngine.Outcome = { go.await(); CrewEngine.Outcome("seen") }
                if (again) assertNull(crew.resume("t1", Roles.SCOUT, work)) else crew.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "look", null, "api", work = work)
                val many = withTimeout(5_000) { stopped.await() }
                go.complete(Unit)
                val ended = crew.wait(listOf("t1"), all = true, timeoutMs = 5_000).single()
                assertEquals(TaskState.CANCELLED, ended.state, "again: $again, $many stopped")
                assertEquals(1, many)
            } finally {
                scope.cancel()
            }
        }
    }

    /** Two agents that start another at the very same moment: each has a name of its own. */
    @Test
    fun twoBegunAtOnceHaveNamesOfTheirOwn() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            var hold: (() -> Unit)? = null
            val crew = CrewEngine("c1", scope, now = { hold?.also { hold = null }?.invoke(); 1 })
            suspend fun begin() = crew.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "look", null, "api") { CrewEngine.Outcome("seen") }.task
            val other = CompletableDeferred<String?>()
            hold = {
                scope.launch { other.complete(begin()) }
                runBlocking { withTimeoutOrNull(500) { other.await() } }
            }
            val one = begin()
            assertEquals(setOf<String?>("t1", "t2"), setOf(one, withTimeout(5_000) { other.await() }))
        } finally {
            scope.cancel()
        }
    }
}
