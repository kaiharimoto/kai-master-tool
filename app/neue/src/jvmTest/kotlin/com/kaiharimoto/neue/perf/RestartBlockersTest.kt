package com.kaiharimoto.neue.perf

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.startEval
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse

/** What the memory guard, `desk_restart` and `desk_update` wait for before they end the app ([restartBlockers]). */
class RestartBlockersTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    /** A model that never answers. */
    private val silent = object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow { awaitCancellation() }
    }

    @Test
    fun workLeftToItselfIsWaitedForAndNothingIsOpenedToAsk() = runBlocking {
        withContext(Dispatchers.Main) {
            val h = TestHolders.make(scope)
            assertEquals(emptyList(), h.restartBlockers())
            val opened = listOf(h.worldStarted, h.effectsStarted, h.shootoutStarted, h.reviewsStarted, h.seriesStarted, h.ladderStarted)
            assertFalse(opened.any { it } || h.labStarted || h.playbookSeriesStarted || h.brainPairsStarted, "asking opens nothing")

            val conn = AiConnection("c-silent", "anthropic", model = "scripted")
            h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to silent
            h.ai.startEval(EvalSets.handOdds(), conn)
            assertEquals(listOf("Ai's test scores"), h.restartBlockers())

            h.world.create("One", null, WorldEvent.YOU)
            val run = launch { h.world.run(null, "while (true) {}", null, seconds = 60, by = WorldEvent.YOU) }
            withTimeout(10_000) { while (h.world.running == null) delay(5) }
            assertEquals(listOf("Ai's test scores", "a script of Ai World"), h.restartBlockers())

            h.world.stop()
            h.ai.evalJob?.cancel()
            withTimeout(20_000) { run.join() }
            withTimeout(10_000) { while (h.ai.evalJob != null) delay(5) }
            assertEquals(emptyList(), h.restartBlockers())
        }
    }
}
