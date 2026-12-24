package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** A line played out a step at a time is made on the duel it was checked on, and on no other opened between two steps (B434). */
class LineOnItsOwnDuelTest {
    private fun Duels.deal(id: String, seed: Long) = start(DuelHeader(id, seed, listOf(SeatSetup("Sam", List(40) { 1 }), SeatSetup("Ai", List(40) { 2 }))))

    /** Four draws begun, and [meanwhile] done once the first is made. */
    private suspend fun CoroutineScope.line(d: Duels, meanwhile: suspend () -> Unit): Duels.PlayReport {
        val hand = d.game!!.state.seats[0].hand.size
        val line = async { d.playOut(listOf("draw", "draw", "draw", "draw"), 0, 200, guard = true) }
        withTimeout(10_000) { while (d.game!!.state.seats[0].hand.size == hand) delay(5) }
        meanwhile()
        return line.await()
    }

    @Test
    fun aNewDuelGetsNothingOfALineBegunOnAnother() = runBlocking {
        withContext(Dispatchers.Main) {
            val d = Duels(Files.createTempDirectory("duel").toFile())
            d.deal("n1", 3)
            var dealt = 0
            val report = line(d) {
                d.deal("n2", 4)
                dealt = d.game!!.state.seats[0].hand.size
            }
            assertEquals("n2", d.game!!.header.id)
            assertEquals(dealt, d.game!!.state.seats[0].hand.size, report.text)
            assertEquals(1, report.done)
            assertTrue("another table was opened" in report.text, report.text)
            // With nothing opened, it is played to its end.
            assertEquals(4, line(d) {}.done)
        }
    }

    @Test
    fun aReplayOpenedMeanwhileGetsNothingOfIt() = runBlocking {
        withContext(Dispatchers.Main) {
            val d = Duels(Files.createTempDirectory("duel").toFile())
            d.deal("n1", 3)
            val before = d.game!!
            val report = line(d) { d.openGame("A hand", before) }
            assertEquals(1, report.done, report.text)
        }
    }
}
