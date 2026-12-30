package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.Trigger
import com.kaiharimoto.mastertool.core.duel.ai.Watch
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.yield
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** B1160: a table put back by Undo or Redo waits for the person: Ai's seat is not cued on it until they have moved. */
@OptIn(ExperimentalTestApi::class)
class AfterUndoTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun <T> onMain(block: () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    /** The page by a clock of the test's own: something of it always moves, so it is never idle. */
    private fun ComposeUiTest.shows(h: NeueHolders, phone: Boolean = false) {
        if (phone) h.neue.form = FormFactor.PHONE
        mainClock.autoAdvance = false
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f), LocalPhone provides phone) {
                NuTheme(NuLook.LIGHT) { Box(if (phone) Modifier.requiredSize(411.dp, 860.dp) else Modifier.requiredSize(1600.dp, 900.dp)) { DuelPage(h) } }
            }
        }
        rest()
    }

    private fun ComposeUiTest.until(what: String, done: () -> Boolean) {
        val begun = System.nanoTime()
        while (!done()) {
            check(System.nanoTime() - begun < 60_000_000_000) { "$what never came" }
            mainClock.advanceTimeBy(50)
            Thread.sleep(10)
        }
    }

    private fun NeueHolders.deal(player: String, connections: List<AiConnection> = emptyList()) = onMain {
        neue.update {
            it.copy(
                ai = it.ai.copy(enabled = true, factCheck = false, connections = connections, active = connections.firstOrNull()?.id),
                duel = it.duel.copy(aiPlays = true, aiSeat = 1, aiPlayer = player, aiPace = 0, aiStrength = "fast", openingRoll = false),
            )
        }
        duel.openingRoll = false
        duel.start(DuelHeader("u1", 3, listOf(SeatSetup("Sam", List(40) { 1 }), SeatSetup("Far", List(40) { 2 }))))
    }

    private val NeueHolders.turn get() = duel.game!!.state.turn
    private fun ComposeUiTest.says(words: String) = onAllNodesWithText(words, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    /** Long enough for whatever would have been cued to have made its first move. */
    private fun ComposeUiTest.rest() = repeat(20) { mainClock.advanceTimeBy(50); Thread.sleep(25) }

    private fun NeueHolders.endTurn() = onMain { assertTrue(duel.act(listOf(DuelAction.EndTurn), 0), "${duel.problem}") }

    @Test
    fun undoGoesBackPastTheSearchsTurn() = runDesktopComposeUiTest(1600, 900) {
        val h = TestHolders.make(scope)
        h.deal(DuelPrefs.SEARCH)
        shows(h)
        h.endTurn()
        until("its turn's end") { h.turn == 3 && !h.searchSeat.thinking }
        // Back to the person's own turn 1, a step at a time: nothing is played again under their hand.
        var steps = 0
        while (h.turn > 1) {
            val was = h.duel.game!!.cursor
            onMain { h.duel.undo() }
            rest()
            assertTrue(h.duel.game!!.cursor < was, "step ${++steps}: ${h.duel.game!!.cursor} after $was")
            if (h.turn == 2) assertTrue(says("Search waits for you"))
        }
        assertFalse(says("Search waits for you"), "nothing waits on it in their own turn")
        // The turn ended again is played again.
        h.endTurn()
        until("its turn's end") { h.turn == 3 && !h.searchSeat.thinking }

        // Stopped part way: the button asks it to go on, and so does any move of the person's.
        while (h.turn > 2) onMain { h.duel.undo() }
        rest()
        assertEquals(2, h.turn)
        onMain { giveCue(h, aiCueNow(h, h.duel.game!!)) }
        until("it goes on") { h.turn == 3 && !h.searchSeat.thinking }
        while (h.turn > 2) onMain { h.duel.undo() }
        rest()
        assertEquals(2, h.turn)
        onMain { h.duel.say("A moment") }
        rest()
        assertEquals(2, h.turn, "a word is no move")
        onMain { h.duel.act(listOf(DuelAction.Lp(0, -100)), 0) }
        until("it goes on") { h.turn == 3 && !h.searchSeat.thinking }

        // Redo waits as Undo does.
        while (h.turn > 1) onMain { h.duel.undo() }
        while (h.turn < 2) onMain { h.duel.redo() }
        rest()
        assertEquals(2, h.turn)
        assertTrue(says("Search waits for you"))
    }

    /**
     * A move of the search's still to come when Undo is pressed is not made on the table put back. The whole of its turn may be
     * over between two looks from here, so Undo is pressed on the main thread, right behind the search's beginning: it thinks
     * on another, and each of its moves waits for the main thread behind this.
     */
    @Test
    fun aSearchUnderWayEndsWithUndo() = runDesktopComposeUiTest(1600, 900) {
        val h = TestHolders.make(scope)
        h.deal(DuelPrefs.SEARCH)
        shows(h)
        runBlocking {
            withContext(Dispatchers.Main) {
                assertTrue(h.duel.act(listOf(DuelAction.EndTurn), 0), "${h.duel.problem}")
                h.searchSeat.poke()
                yield()
                assertEquals(true to 2, h.searchSeat.thinking to h.turn, "it is at its turn")
                h.duel.undo()
                assertFalse(h.searchSeat.thinking)
                while (h.turn > 1) h.duel.undo()
            }
        }
        val was = h.duel.game!!.cursor
        repeat(3) { rest() }
        assertEquals(1 to was, h.turn to h.duel.game!!.cursor)
    }

    private val asks = AtomicInteger()

    /** Ai connected: once [thought], it draws a card for its seat and says so. */
    private fun seated(thought: CompletableDeferred<Unit>): NeueHolders = seated { thought }

    /** The same, each time it is asked by a thought of its own. */
    private fun seated(thought: (Int) -> CompletableDeferred<Unit>): NeueHolders {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-undo", "anthropic", model = "scripted")
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                val first = request.history.last().toolResults.isEmpty()
                if (first) asks.incrementAndGet()
                thought(asks.get()).await()
                if (first) {
                    val draw = Part.ToolUse("d1", "duel_act", JsonObject(mapOf("ops" to JsonArray(listOf(JsonPrimitive("draw"))))))
                    emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(draw)), Usage(input = 10, output = 1)))
                } else {
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("I drew."), Usage(input = 10, output = 1)))
                }
            }
        }
        h.deal(DuelPrefs().aiPlayer, listOf(conn))
        return h
    }

    private fun ComposeUiTest.answered(h: NeueHolders, times: Int) = until("Ai's answer") { asks.get() == times && !h.ai.running }

    /** Each cue of Ai's costs the person money: Undo and Redo give none, and the person's next move gives one. */
    @Test
    fun aisSeatIsCuedOnlyOnceThePersonHasMoved() = runDesktopComposeUiTest(1600, 900) {
        val h = seated(CompletableDeferred(Unit))
        shows(h)
        h.endTurn()
        answered(h, 1)
        val drawn = h.duel.game!!.cursor
        onMain { h.duel.undo() }
        rest()
        assertEquals(1, asks.get())
        assertTrue(says("${h.ai.name} waits for you"))
        // All of it put back by Redo, and the person moving on from there: Ai was asked for this turn already.
        onMain { h.duel.redo(); h.duel.act(listOf(DuelAction.Lp(0, -100)), 0) }
        rest()
        assertEquals(drawn + 1 to 1, h.duel.game!!.cursor to asks.get())
        // Its draw taken back and something else done: its turn is owed again.
        onMain { h.duel.undo(); h.duel.undo() }
        rest()
        assertEquals(1, asks.get())
        onMain { h.duel.act(listOf(DuelAction.Lp(0, -200)), 0) }
        answered(h, 2)
        // Back past its turn: the turn ended again is asked for again.
        while (h.turn > 1) onMain { h.duel.undo() }
        rest()
        assertEquals(2, asks.get())
        assertFalse(says("${h.ai.name} waits for you"))
        h.endTurn()
        answered(h, 3)
        rest()
        assertEquals(3, asks.get())
    }

    @Test
    fun anAnswerUnderWayEndsWithUndo() = runDesktopComposeUiTest(1600, 900) {
        val thought = CompletableDeferred<Unit>()
        val h = seated(thought)
        shows(h)
        h.endTurn()
        until("Ai's thinking") { asks.get() == 1 && h.ai.running }
        onMain { h.duel.undo() }
        val was = h.duel.game!!.cursor
        assertFalse(h.ai.running)
        thought.complete(Unit)
        rest()
        assertEquals(was to 1, h.duel.game!!.cursor to asks.get(), "nothing of it lands on the table put back")
        // Its button asks for the move, once.
        onMain { while (h.turn < 2) h.duel.redo() }
        rest()
        assertEquals(1, asks.get())
        onMain { giveCue(h, aiCueNow(h, h.duel.game!!)) }
        answered(h, 2)
        rest()
        assertEquals(2, asks.get())
    }

    /** A phase change held while Ai decides whether to answer it, and taken back: nobody leaves the phase, so Ai is asked no more. */
    @Test
    fun aChangeHeldForAiAndTakenBackEndsItsAnswer() = runDesktopComposeUiTest(1600, 900) {
        val h = seated(CompletableDeferred())
        shows(h)
        onMain { h.duel.watch(Watch(0, listOf(Trigger.PHASE_LEAVE.key))) }
        h.endTurn()
        until("Ai's thinking") { asks.get() == 1 && h.ai.running }
        assertTrue(h.duel.held != null && h.turn == 1)
        onMain { h.duel.undo() }
        rest()
        assertFalse(h.ai.running)
        assertFalse(h.duel.waitingOnAi)
        assertEquals(1 to 1, h.turn to asks.get())
    }

    /**
     * B1202: on a phone the log is shut, and with it the words that Ai's seat waits: after Undo the table stood still, and nothing
     * said why. They are said once as it comes to wait, and not where the log is open to be read, nor beside a desk's.
     */
    private fun ComposeUiTest.waitingSaid(phone: Boolean, log: Boolean) {
        val h = TestHolders.make(scope)
        h.deal(DuelPrefs.SEARCH)
        shows(h, phone)
        h.endTurn()
        until("its turn's end") { h.turn == 3 && !h.searchSeat.thinking }
        if (log) onMain { h.duel.toggleLog() }
        rest()
        val told = if (phone && !log) "Search waits for you: move, or press Go on in the Log." else null
        while (h.turn > 2) onMain { h.neue.note = null; h.duel.undo() }
        rest()
        assertEquals(2 to told, h.turn to h.neue.note?.message)
        // A step further into its turn, and nothing new to say.
        onMain { h.neue.note = null; h.duel.undo() }
        rest()
        assertEquals(2 to null, h.turn to h.neue.note?.message)
        // In the person's own turn nothing waits; put into the app's again, it comes to wait again.
        while (h.turn > 1) onMain { h.duel.undo() }
        rest()
        assertEquals(null, h.neue.note?.message)
        while (h.turn < 2) onMain { h.duel.redo() }
        rest()
        assertEquals(told, h.neue.note?.message)
    }

    @Test
    fun aPhoneIsToldOnceThatTheSearchWaits() = runDesktopComposeUiTest(1600, 900) { waitingSaid(phone = true, log = false) }

    @Test
    fun aPhoneWithItsLogOpenReadsItThere() = runDesktopComposeUiTest(1600, 900) { waitingSaid(phone = true, log = true) }

    @Test
    fun aDeskReadsItBesideTheTable() = runDesktopComposeUiTest(1600, 900) { waitingSaid(phone = false, log = false) }

    @Test
    fun aPhoneIsToldThatAiWaits() = runDesktopComposeUiTest(1600, 900) {
        val h = seated(CompletableDeferred(Unit))
        shows(h, phone = true)
        h.endTurn()
        answered(h, 1)
        onMain { h.neue.note = null; h.duel.undo() }
        rest()
        assertEquals("${h.ai.name} waits for you: move, or press Your move in the Log.", h.neue.note?.message)
    }

    /**
     * What the person asked in words is answered whatever they take back, and paid for once; nothing Ai would move in it lands on
     * a table that is not the one it was asked at, and a turn it has played is not asked for again.
     */
    @Test
    fun aQuestionIsAnsweredThroughUndoAndMovesNothing() = runDesktopComposeUiTest(1600, 900) {
        val thought = listOf(CompletableDeferred(Unit), CompletableDeferred(), CompletableDeferred(Unit))
        val h = seated { thought[it - 1] }
        shows(h)
        h.endTurn()
        answered(h, 1)
        onMain { h.duel.act(listOf(DuelAction.Lp(0, -100)), 0); cueAi(h, Cue.SAY, "Draw a card, please") }
        until("Ai's thinking") { asks.get() == 2 && h.ai.running }
        onMain { h.duel.undo() }
        assertTrue(h.ai.running, "their question is still answered")
        onMain { h.duel.act(listOf(DuelAction.Lp(0, -200)), 0) }
        val was = h.duel.game!!.cursor
        thought[1].complete(Unit)
        answered(h, 2)
        rest()
        assertEquals(was to 2, h.duel.game!!.cursor to asks.get(), "it moves nothing, and its turn was played before")
        assertTrue(h.ai.session!!.turns.any { t -> t.toolResults.any { "Moves were taken back since you were asked" in it.content } })
        // Asked anew, it may move.
        onMain { giveCue(h, aiCueNow(h, h.duel.game!!)) }
        answered(h, 3)
        assertTrue(h.duel.game!!.played.drop(was).any { it.action is DuelAction.Draw })
    }
}
