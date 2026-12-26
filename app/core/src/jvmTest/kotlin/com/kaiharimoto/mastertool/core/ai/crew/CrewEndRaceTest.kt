package com.kaiharimoto.mastertool.core.ai.crew

import kotlin.test.Test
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

/** B1228: a stopped agent told to go on in the very moment its crew's run ends: never at work in a run that is over. */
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
}
