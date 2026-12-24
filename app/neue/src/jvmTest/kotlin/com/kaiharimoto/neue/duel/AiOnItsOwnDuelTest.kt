package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** Ai's answer is to the duel it was asked on, and to no other begun meanwhile. */
class AiOnItsOwnDuelTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** Nothing of these apps works on under the tests after them. */
    @AfterTest
    fun over() = scope.cancel()

    private fun Duels.deal(id: String, seed: Long) = start(DuelHeader(id, seed, listOf(SeatSetup("Sam", List(40) { 1 }), SeatSetup("Ai", List(40) { 2 }))))

    /** Ai connected, thinking until [thought], then drawing a card and saying so. */
    private suspend fun ready(thought: CompletableDeferred<Unit>): NeueHolders {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-own-duel", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id), duel = it.duel.copy(aiPlays = false, aiSeat = 1, aiPace = 0, autoDraw = false)) }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                thought.await()
                if (request.history.last().toolResults.isEmpty()) {
                    val draw = Part.ToolUse("d1", "duel_act", JsonObject(mapOf("ops" to JsonArray(listOf(JsonPrimitive("draw"))))))
                    emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(draw)), Usage(input = 10, output = 1)))
                } else {
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("I drew."), Usage(input = 10, output = 1)))
                }
            }
        }
        return h
    }

    private suspend fun NeueHolders.idle() = withTimeout(20_000) { while (ai.running) delay(20) }

    /** B447: the person begins another duel while Ai thinks, and its late answer moved Ai's seat there. */
    @Test
    fun aNewDuelGetsNothingOfAnAnswerToTheLast() = runBlocking {
        val thought = CompletableDeferred<Unit>()
        val h = ready(thought)
        withContext(Dispatchers.Main) {
            h.duel.deal("a1", 3)
            askAiToPlay(h)
            assertTrue(h.ai.running)
            h.duel.deal("a2", 4)
        }
        val hand = h.duel.game!!.state.seats[1].hand.size
        thought.complete(Unit)
        h.idle()
        assertEquals("a2", h.duel.game!!.header.id)
        assertEquals(hand, h.duel.game!!.state.seats[1].hand.size, "nothing of it is played on the new duel")
    }

    /** B448: a duel begun again is another duel: its turns have not been asked for. */
    @Test
    fun aNewDuelsTurnsAreNotTakenAsAskedFor() = runBlocking {
        val h = ready(CompletableDeferred(Unit))
        withContext(Dispatchers.Main) { h.duel.deal("b1", 3); askAiToPlay(h) }
        h.idle()
        val turn = h.duel.game!!.state.turn
        assertEquals(turn, h.duel.aiAskedTurn)
        withContext(Dispatchers.Main) { h.duel.deal("b2", 4) }
        assertEquals(turn, h.duel.game!!.state.turn)
        assertTrue(h.duel.aiAskedTurn != turn, "Ai is asked for its first turn of the new duel")
    }

    /** A what-if played on from a replay is another duel too: Ai's side of the log begins again there. */
    @Test
    fun aWhatIfIsAnotherDuel() = runBlocking {
        val thought = CompletableDeferred<Unit>()
        val h = ready(thought)
        withContext(Dispatchers.Main) {
            h.duel.deal("c1", 3)
            val seen = h.duel.game!!
            h.duel.deal("c2", 4)
            askAiToPlay(h)
            h.duel.openGame("A game", seen)
            h.duel.branch()
        }
        val hand = h.duel.game!!.state.seats[1].hand.size
        thought.complete(Unit)
        h.idle()
        assertEquals(hand, h.duel.game!!.state.seats[1].hand.size)
        assertTrue(h.duel.aiSession == null && h.duel.aiRead == null && h.duel.aiAskedTurn == -1)
    }

    /** So is the one a restored backup holds. */
    @Test
    fun aRestoredDuelIsAnotherDuel() = runBlocking {
        val h = ready(CompletableDeferred())
        withContext(Dispatchers.Main) {
            h.duel.deal("r1", 3)
            askAiToPlay(h)
            assertTrue(h.ai.running)
            h.duel.reload()
            assertTrue(!h.ai.running, "its answer was to the one before")
            assertEquals(-1, h.duel.aiAskedTurn)
        }
    }

    /** What Ai answers elsewhere, in the panel, goes on whatever is dealt. */
    @Test
    fun anAnswerInThePanelGoesOn() = runBlocking {
        val thought = CompletableDeferred<Unit>()
        val h = ready(thought)
        withContext(Dispatchers.Main) {
            h.ai.send("Good morning.")
            assertTrue(h.ai.running)
            h.duel.deal("d1", 3)
            assertTrue(h.ai.running, "not the table's")
            h.ai.stop()
        }
    }
}
