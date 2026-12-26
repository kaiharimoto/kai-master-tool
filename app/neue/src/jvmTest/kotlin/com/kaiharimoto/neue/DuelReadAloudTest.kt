package com.kaiharimoto.neue

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import java.util.Collections
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** B617: *Say the moves aloud* reads the other player's moves as they land, each once, and never over somebody. */
class DuelReadAloudTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val said: MutableList<String> = Collections.synchronizedList(mutableListOf())

    @AfterTest fun over() = scope.cancel()

    private suspend fun NeueHolders.does(who: String, action: DuelAction) = withContext(Dispatchers.Main) {
        duel.game = duel.game!!.act(listOf(action), 1, by = Provenance(who, aiSeat = 1)).game
        Snapshot.sendApplyNotifications()
    }

    private fun lp(n: Int) = DuelAction.Lp(1, delta = -n)

    @Test
    fun whatAiDoesIsSaidOnceAndNotOverWhatIsRead(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        h.neue.update(persist = false) { it.copy(duel = it.duel.copy(speak = true, aiSeat = 1)) }
        h.duelVoice.speaks = { true }
        h.ai.says = { words, _ -> said += words }
        withContext(Dispatchers.Main) { h.duel.start(DuelHeader("aloud", 3, List(2) { SeatSetup("Seat $it", List(40) { 900_000_001 }) })) }
        h.does(Provenance.AI, DuelAction.Phase(DuelPhase.STANDBY))
        val reads = scope.launch(Dispatchers.Main) { h.duelVoice.readTheirMoves() }
        delay(300)
        h.does(Provenance.PERSON, lp(100))
        h.does(Provenance.AI, lp(200))
        withTimeout(20_000) { while (said.isEmpty()) delay(20) }
        assertTrue(said.single().let { "200" in it && "100" !in it && "Standby" !in it }, "$said")

        // Ai reads an answer aloud: the moves wait, and only the last few of them are said.
        withContext(Dispatchers.Main) { h.ai.aloud = true; Snapshot.sendApplyNotifications() }
        for (n in 301..305) h.does(Provenance.AI, lp(n))
        delay(1_500)
        assertEquals(1, said.size, "not over it: $said")
        withContext(Dispatchers.Main) { h.ai.aloud = false; Snapshot.sendApplyNotifications() }
        withTimeout(20_000) { while (said.size < 2) delay(20) }
        assertTrue(said[1].startsWith("2 moves before. ") && "305" in said[1] && "302" !in said[1], "$said")
        delay(1_000)
        assertEquals(2, said.size, "once: $said")

        // Taken back and made again it is not news; and a die is said once it lies.
        for (step in listOf<(DuelGame) -> DuelGame>({ it.undo()!! }, { it.redo()!! })) {
            withContext(Dispatchers.Main) { h.duel.game = step(h.duel.game!!); Snapshot.sendApplyNotifications() }
            delay(1_200)
        }
        assertEquals(2, said.size, "said before: $said")
        withContext(Dispatchers.Main) { h.duel.chanceRolling = setOf(1 to false) }
        h.does(Provenance.AI, DuelAction.Dice(1, 4))
        delay(1_500)
        assertEquals(2, said.size, "in the air: $said")
        withContext(Dispatchers.Main) { h.duel.chanceRolling = emptySet(); Snapshot.sendApplyNotifications() }
        withTimeout(20_000) { while (said.size < 3) delay(20) }
        assertTrue("rolls a die: " in said[2], "$said")
        reads.cancel()
    }
}
