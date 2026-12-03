package com.kaiharimoto.mastertool.core.ai.seminar

import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelFixtures
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The Duel page as a seminar hears it: a deal, the hand, each move in the log's words, a note, a takeback — once each. */
class SeminarDuelWatchTest {
    private val catalog = DuelFixtures.catalog

    @Test
    fun aDuelIsToldOnceAndATakebackIsSaid() {
        val w = SeminarDuelWatch { 0 }
        var g = DuelGame.start(DuelFixtures.header())
        val first = w.read(g, catalog)
        assertEquals(SeminarEvent.DUEL_NEW, first[0].kind)
        assertTrue(first.none { "seed" in it.refs }, "the seed is the duel's secret")
        assertEquals(SeminarEvent.REPLAY, first[1].kind)
        assertEquals("t", first[1].refs[SeminarEvent.REPLAY_ID])
        assertTrue(first.none { it.kind == SeminarEvent.DUEL_MOVE }, "the deal is not a move: $first")
        assertTrue(w.read(g, catalog).isEmpty(), "nothing new is nothing said")

        val card = g.state.seats[0].hand[0]
        g = g.act(DuelAction.Move(card, Place.Zone(0, ZoneKind.MONSTER, 2)), 0).game
        g = g.act(DuelAction.Note("this is the extender", seat = 0), 0).game
        val said = w.read(g, catalog)
        assertEquals(listOf(SeminarEvent.DUEL_MOVE, SeminarEvent.DUEL_NOTE), said.map { it.kind }, "$said")
        assertTrue(said[0].words.isNotBlank())
        assertTrue(said[1].words.endsWith("'s note: this is the extender"), "a note says whose it is: ${said[1].words}")
        // The table's own note (a seat of none) never reads as the person's.
        val t = SeminarDuelWatch { 0 }
        var g2 = DuelGame.start(DuelFixtures.header())
        t.read(g2, catalog)
        g2 = g2.act(DuelAction.Note("house ruling: it resolves"), null).game
        assertEquals("The table's note: house ruling: it resolves", t.read(g2, catalog).single().words)

        g = g.undo().undo()
        val back = w.read(g, catalog)
        assertEquals(listOf("Took back 2 moves"), back.map { it.words })
        g = g.act(DuelAction.Lp(0, delta = -1000), 0).game
        assertEquals(1, w.read(g, catalog).size)
    }

    @Test
    fun aDuelAlreadyOpenIsAdoptedWithoutRetellingIt() {
        var g = DuelGame.start(DuelFixtures.header())
        g = g.act(DuelAction.Lp(0, delta = -500), 0).game
        val w = SeminarDuelWatch { 0 }
        val said = w.adopt(g, catalog)
        assertTrue(said.first().words.startsWith("At the table"))
        assertTrue(said.none { it.kind == SeminarEvent.DUEL_MOVE })
        assertTrue(w.read(g, catalog).isEmpty())
        // A different deal is a new duel.
        val next = DuelGame.start(DuelFixtures.header(seed = 7).copy(id = "u"))
        assertEquals("u", w.read(next, catalog).first { it.kind == SeminarEvent.REPLAY }.refs[SeminarEvent.REPLAY_ID])
    }

    @Test
    fun theOpponentsHandIsNeverNamed() {
        val w = SeminarDuelWatch { 0 }
        var g = DuelGame.start(DuelFixtures.header())
        w.read(g, catalog)
        val theirs = g.state.seats[1].hand[0]
        g = g.act(DuelAction.Move(theirs, Place.Zone(1, ZoneKind.SPELL, 0), pos = CardPosition.FACE_DOWN_DEF), 1).game
        val said = w.read(g, catalog).joinToString { it.words }
        assertTrue("Filler" !in said, said)
    }
}
