package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.HeldBackend
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.eval.EvalItem
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.lab.RunRecord
import com.kaiharimoto.mastertool.core.ai.lab.TrialPlan
import com.kaiharimoto.mastertool.core.duel.match.AgentPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchEnd
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.lab.Labs
import com.kaiharimoto.neue.duel.MatchChoice
import com.kaiharimoto.neue.duel.matches
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.nio.file.Files
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What goes on beside the panel as the person turns Ai off, or takes the connection away that it runs on (B1335): a match of Ai
 * against Ai, Test scores and a lab trial. No model is asked again, what was done is kept, and nobody is given a loss or a mark
 * for it. The settings alone are changed here, and nobody presses Stop: what works beside the window works on.
 */
class SwitchedOffTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val asked = AtomicInteger()

    private enum class Switch(val says: String) { OFF(HeldBackend.AI_OFF), REMOVED(HeldBackend.REMOVED) }

    @AfterTest
    fun over() = scope.cancel()

    /** Whether it says its words as they come, as every provider does: then it is cut off in the middle of them. */
    private var speaks = false

    /** Each [does] of a switch, for a model that answers whole and for one that is cut off in its words. */
    private suspend fun eachWay(does: suspend (Switch) -> Unit) {
        for (way in listOf(false, true)) for (switch in Switch.entries) {
            speaks = way
            does(switch)
        }
    }

    /** A model that takes a moment over a word, held to the settings as every one of the app's is. */
    private fun NeueHolders.slow(c: AiConnection): ModelBackend = ai.heldToSettings(c, object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
            asked.incrementAndGet()
            if (speaks) emit(BackendEvent.TextDelta("Do"))
            delay(40)
            if (speaks) emit(BackendEvent.TextDelta("ne."))
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."), Usage(input = 10, output = 1)))
        }
    })

    private suspend fun connected(): Pair<NeueHolders, AiConnection> {
        val h = TestHolders.make(scope)
        val c = AiConnection("c-switch-" + UUID.randomUUID().toString().take(6), "anthropic", model = "scripted")
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(c), active = c.id), lab = it.lab.copy(allowed = true)) } }
        return h to c
    }

    private suspend fun NeueHolders.throws(switch: Switch) = withContext(Dispatchers.Main) {
        neue.update { it.copy(ai = if (switch == Switch.OFF) it.ai.copy(enabled = false) else it.ai.copy(connections = emptyList(), active = null)) }
    }

    /** [switch] thrown once [n] were asked, and how many were by the time those under way were answered. */
    private suspend fun NeueHolders.throwsAfter(n: Int, switch: Switch): Int {
        withTimeout(20_000) { while (asked.get() < n) delay(5) }
        throws(switch)
        delay(150)
        return asked.get()
    }

    @Test
    fun aMatchOfAiAgainstAiEndsAsAiGoes() = runBlocking {
        eachWay { switch ->
            asked.set(0)
            val (h, c) = connected()
            val seats = listOf("Lamp", "Tin").map { MatchSeat(it, null, "$it's deck", List(40) { 900000001 }, connection = "Made", model = "made") }
            val players = seats.map { s ->
                AgentPlayer(h.slow(c), "You play a duel.", emptyList(), "", "", 4, 0, System::currentTimeMillis, AiSession(id = s.name, title = "", createdAt = 0, updatedAt = 0))
            }
            var end: MatchEnd? = null
            withContext(Dispatchers.Main) {
                h.duel.matches.start(MatchChoice(seats, listOf(c, c), 21, MatchRules(turnCap = 200, paceMs = 0)), players, h.duel.catalog, listOf("one", "two"), done = { end = it })
            }
            val byThen = h.throwsAfter(6, switch)
            withTimeout(20_000) { h.duel.matches.join() }
            delay(300)
            assertEquals(byThen, asked.get(), "$switch: nothing more is asked")
            assertTrue(switch.says in end!!.words, end!!.words)
            assertTrue(end!!.stopped)
            assertNull(end!!.result, "it is nobody's loss")
            assertTrue(players.all { it.session.turns.isNotEmpty() }, "what each of them said is kept")
        }
    }

    @Test
    fun testScoresStopAsAiGoesAndMarkNothingThatWasNotAnswered() = runBlocking {
        val set = EvalSet("made-switch", "Made up", "", (1..30).map { EvalItem("q$it", "Question $it?", Grader.Number(3)) })
        eachWay { switch ->
            asked.set(0)
            val (h, c) = connected()
            h.ai.files.delete(EvalLog.path(c.id))
            h.ai.backend = "${c.id}:${c.model}:${c.baseUrl}:${c.program}" to h.slow(c)
            h.ai.startEval(set, c)
            val byThen = h.throwsAfter(3, switch)
            withTimeout(20_000) { while (h.ai.evalJob != null) delay(20) }
            assertEquals(byThen, asked.get(), "$switch: nothing more is asked")
            val run = h.ai.evalRuns(c.id).single()
            assertTrue(run.stoppedEarly, "$switch: ${run.items.size} marked")
            assertTrue(run.items.size in 2..byThen, "$switch: ${run.items.size} of $byThen")
            assertTrue(run.items.all { it.answer == "Done." }, "${run.items.last()}")
            assertTrue(switch.says in h.ai.evalNote.orEmpty(), "${h.ai.evalNote}")
        }
    }

    @Test
    fun aTrialEndsAsAiGoesAndGoesOnWhenItCan() = runBlocking {
        eachWay { switch ->
            asked.set(0)
            val (h, c) = connected()
            val kept = h.neue.prefs.ai
            val deckId = "deck-" + UUID.randomUUID().toString().take(8)
            h.deps.deckRepository.save(deckId, "Lanterns", Deck(List(40) { h.builder.index.cards.first().id }, emptyList(), emptyList()))
            val labs = Labs(h, Files.createTempDirectory("lab").toFile(), make = { on, _ -> h.slow(on) }, close = {})
            labs.saveVariant("""{"id":"same","note":"The baseline again."}""")
            val plan = withContext(Dispatchers.Main) {
                labs.make(TrialPlan("switch", deckId = deckId, connection = c.id, arms = listOf("baseline", "same"), repeats = 2, why = "A/A"))
            }.getOrThrow()
            assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
            val byThen = h.throwsAfter(1, switch)
            withTimeout(60_000) { while (!labs.atRest) delay(20) }
            assertEquals(byThen, asked.get(), "$switch: nothing more is asked")
            assertTrue(labs.runs(plan.id).none { it.first.end == RunRecord.FAILED }, "$switch: ${labs.runs(plan.id).map { it.first.end }}")
            assertFalse(labs.runs(plan.id).count { it.first.counts } == 4, "$switch")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = kept) } }
            assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
            withTimeout(60_000) { while (!labs.atRest) delay(20) }
            assertEquals(4, labs.runs(plan.id).count { it.first.counts }, "$switch: it goes on when it can")
        }
    }

    /** The judge's connection taken away in its first reading of a pair: neither of its two is kept, as a verdict or as none. */
    @Test
    fun aJudgeCutOffHasReadNothing() = runBlocking {
        for (way in listOf(false, true)) {
            speaks = way
            asked.set(0)
            val (h, c) = connected()
            val judge = c.copy(id = c.id + "-reads", model = "reader")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(c, judge))) } }
            val deckId = "deck-" + UUID.randomUUID().toString().take(8)
            h.deps.deckRepository.save(deckId, "Lanterns", Deck(List(40) { h.builder.index.cards.first().id }, emptyList(), emptyList()))
            val read = AtomicInteger()
            // Its connection goes as it is first asked. An answer that comes whole all the same is a reading, so its next is the one refused.
            val reads = h.ai.heldToSettings(judge, object : ModelBackend {
                override val runsOwnLoop = false
                override fun turn(request: TurnRequest): Flow<BackendEvent> = flow {
                    read.incrementAndGet()
                    withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(c))) } }
                    if (speaks) emit(BackendEvent.TextDelta("{"))
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("""{"teaches":"first","reads":"first","why":"It walks a line."}"""), Usage(input = 10, output = 1)))
                }
            })
            val labs = Labs(h, Files.createTempDirectory("lab").toFile(), make = { on, _ -> if (on.id == judge.id) reads else h.slow(on) }, close = {})
            labs.saveVariant("""{"id":"same","note":"The baseline again."}""")
            val plan = withContext(Dispatchers.Main) {
                labs.make(TrialPlan("cut", deckId = deckId, connection = c.id, arms = listOf("baseline", "same"), repeats = 1, why = "A/A", judge = judge.id))
            }.getOrThrow()
            assertNull(withContext(Dispatchers.Main) { labs.start(plan.id) })
            withTimeout(60_000) { while (!labs.atRest) delay(20) }
            assertEquals(1, read.get(), "the other order is not asked")
            assertEquals(2, labs.runs(plan.id).count { it.first.counts }, "what was written is kept")
            assertEquals(emptyList(), labs.judged(plan.id), "and the pair waits for a judge")
        }
    }

    /** A run makes its models one after another: one made after its connection was removed is held as the first was. */
    @Test
    fun aModelMadeAfterItsConnectionWasRemovedIsAskedNothing() = runBlocking {
        val (h, c) = connected()
        suspend fun told(of: AiConnection) = h.slow(of).turn(TurnRequest("", emptyList(), emptyList(), "")).toList()
        assertTrue(told(c).last() is BackendEvent.Finished)
        h.throws(Switch.REMOVED)
        assertEquals(listOf<BackendEvent>(BackendEvent.Failed(HeldBackend.REMOVED)), told(c))
        assertEquals(1, asked.get())
        // One that never was the person's is asked: a connection is tried before it is kept.
        assertTrue(told(c.copy(id = c.id + "-new")).last() is BackendEvent.Finished)
    }
}
