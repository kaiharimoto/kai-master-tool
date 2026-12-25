package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals

/** A finished duel is one practice game on Prep, and says how the duel ended as it stands: an end taken back takes it out. */
class DuelToPrepTest {
    @Test
    fun oneGameADuelAndItSaysHowItEnded() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        h.prep.load()
        withTimeout(10_000) { while (!h.prep.loaded) delay(20) }
        withContext(Dispatchers.Main) {
            val d = h.duel
            fun seat(name: String) = SeatSetup(name, List(40) { 900000001 }, deckId = name, deckName = name)
            fun results() = h.prep.doc.games.map { it.result }
            d.start(DuelHeader("d1", 3, listOf(seat("a"), seat("b"))))
            fun lp(seat: Int) { d.act(DuelAction.Lp(seat, delta = -8000), 0); logFinishedDuel(h) }
            lp(0)
            assertEquals(listOf("L"), results())
            logFinishedDuel(h)
            assertEquals(1, results().size, "the same end looked at again")
            d.undo()
            logFinishedDuel(h)
            assertEquals(emptyList(), results(), "a slip taken back is no game")
            lp(1)
            assertEquals(listOf("W"), results())
            // The app opened again with the finished duel on the table.
            d.loggedDuel = null
            logFinishedDuel(h)
            assertEquals(listOf("W"), results())
            // Looked at from the other chair, or by an app that knows nothing of it, it is the same deck's same game.
            d.bottom = 1
            logFinishedDuel(h)
            d.loggedDuel = null
            logFinishedDuel(h)
            assertEquals(listOf("a" to "W"), h.prep.doc.games.map { it.deckId to it.result })
            // Another end is still written in its place, for the deck whose game it was.
            d.undo()
            d.act(DuelAction.Lp(0, delta = -8000), 0)
            logFinishedDuel(h)
            assertEquals(listOf("a" to "L"), h.prep.doc.games.map { it.deckId to it.result })
            // One the person took out stays out.
            d.loggedDuel = "g-d1"
            h.prep.removeGame("g-d1")
            logFinishedDuel(h)
            assertEquals(emptyList(), results())
            // One deck in both the person's hands is nobody's win (B705); with Ai across, or another deck, it is a game.
            d.start(DuelHeader("d2", 3, listOf(seat("a"), seat("a"))))
            lp(0)
            assertEquals(emptyList(), results())
            d.start(DuelHeader("d3", 3, listOf(seat("a"), seat("b"))))
            lp(0)
            assertEquals(listOf("L"), results())
        }
    }

    /** B140: a game taken out of Prep is not put back by the app opened again on the duel it was of. */
    @Test
    fun aGameTakenOutStaysOutWhenTheAppOpensAgain() = runBlocking {
        val dir = Files.createTempDirectory("logged").toFile()
        withContext(Dispatchers.Main) {
            Duels(dir).loggedDuel = "g-d1"
            withTimeout(10_000) { while (!File(dir, Duels.LOGGED).exists()) delay(10) }
            val again = Duels(dir)
            assertEquals("g-d1", again.loggedDuel)
            again.loggedDuel = null
            withTimeout(10_000) { while (File(dir, Duels.LOGGED).readText().isNotEmpty()) delay(10) }
            assertEquals(null, Duels(dir).loggedDuel, "an end taken back is no game to leave out")
        }
    }
}
