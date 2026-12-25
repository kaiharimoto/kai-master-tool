package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Nobody sees a Deck, and effects reveal, attach, summon, activate and set its top card all the same: its own player's keys act
 * on it, and the other's Deck stays shut to them.
 */
class DuelDeckTopTest {
    private fun table(): Duels {
        val d = Duels(Files.createTempDirectory("duel").toFile())
        d.start(DuelHeader("t1", 3, listOf(SeatSetup("One", List(40) { 1 }), SeatSetup("Two", List(40) { 2 }))))
        d.eyes = DuelFocus.Eyes(setOf(0), 0, 0)
        return d
    }

    private fun top(d: Duels, seat: Int) = d.game!!.state.seats[seat].deck.first()

    @Test
    fun theTopOfOnesOwnDeckIsOnesOwn() = runBlocking {
        withContext(Dispatchers.Main) {
            for (v in listOf(DuelVerb.REVEAL, DuelVerb.SPECIAL, DuelVerb.ACTIVATE, DuelVerb.SET)) {
                val d = table()
                val before = d.game!!.entries.size
                assertTrue(d.verb(top(d, 0), v), "$v: ${d.problem}")
                assertTrue(d.game!!.entries.size > before, "$v")
            }
            val d = table()
            val card = top(d, 0)
            assertFalse(d.shows(card))
            assertFalse(d.verb(card, DuelVerb.ATTACH))
            assertEquals(card, d.attaching, "it asks what to go under")
            // What cannot be done to it is refused in the same words whatever it is.
            for (v in listOf(DuelVerb.FLIP, DuelVerb.POSITION)) {
                d.problem = null
                assertFalse(d.verb(card, v))
                assertEquals(DuelVerbs.UNSEEN, d.problem, "$v")
            }
            assertTrue(d.verb(card, DuelVerb.DEFAULT))
            assertEquals(PileKind.HAND, (d.game!!.state.placeOf(card) as Place.Pile).kind)
        }
    }

    @Test
    fun theOthersDeckIsNot() = runBlocking {
        withContext(Dispatchers.Main) {
            val d = table()
            val card = top(d, 1)
            for (v in listOf(DuelVerb.REVEAL, DuelVerb.ATTACH, DuelVerb.SPECIAL, DuelVerb.ACTIVATE, DuelVerb.SET)) {
                assertFalse(d.verb(card, v))
                assertEquals(DuelVerbs.UNSEEN, d.problem)
            }
            assertTrue(d.verb(card, DuelVerb.DEFAULT))
            assertTrue(d.game!!.entries.last().action is DuelAction.Target)
        }
    }
}
