package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Side
import com.kaiharimoto.mastertool.core.duel.effects.FxRef.Slot
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** W.2b: a decision judged by the misplay finder at moments the app's code finds in kept replays (`W.md` §4.2, §12.22). */
class DecisionCheckTest {
    private val catalog = DuelCatalog { code -> FxRef.cards.firstOrNull { CardId(code) in it.passcodes }?.let { DuelCardInfo.of(it) } }

    /** Seat 0 (deck d1, against d2), Example Knight on the field in Main Phase 1, goes to battle. */
    private fun replay(against: String = "d2"): DuelRecord {
        val (g, _) = FxRef.game(Side(field = listOf(Slot(FxRef.KNIGHT, 0))), Side(deck = listOf(FxRef.PAWN)), turn = 2)
        val moved = g.act(listOf(DuelAction.Phase(DuelPhase.BATTLE)), 0, by = Provenance(Provenance.PERSON)).also { check(it.ok) }.game
        val r = moved.record()
        return r.copy(header = r.header.copy(seats = r.header.seats.mapIndexed { i, s -> s.copy(deckId = if (i == 0) "d1" else against) }))
    }

    private val entry = Play(
        id = "x1", kind = Play.Kind.DECISION, title = "Swing with the Knight", cards = listOf("Example Knight"),
        situation = "Knight on the field in Main Phase 1", choice = "bp", why = "it has lethal",
    )

    private fun judged(drop: Double, complete: Boolean = true) = Judged(at = 0, seat = 0, drop = drop, complete = complete)

    private val three = listOf("r1" to replay(), "r2" to replay(), "r3" to replay())

    @Test
    fun theMomentsAreCodesTheSeatsOwnWhereTheNamedCardsStand() {
        val found = DecisionCheck.moments(entry, "d1", three, catalog, seed = 1)
        assertEquals(3, found.size, "$found")
        assertTrue(found.all { it.seat == 0 })
        // A card that does not stand there finds none; neither does another opponent, or another deck.
        assertEquals(0, DecisionCheck.moments(entry.copy(cards = listOf("Example Colossus")), "d1", three, catalog, 1).size)
        assertEquals(0, DecisionCheck.moments(entry.copy(againstId = "d9"), "d1", three, catalog, 1).size)
        assertEquals(0, DecisionCheck.moments(entry, "d7", three, catalog, 1).size)
        // The typed choice reads as a move from that seat there.
        assertNotNull(DecisionCheck.choiceAt(entry, found.first(), three.first().second, catalog))
    }

    @Test
    fun withinAnInaccuracyEverywhereIsMeasuredAndACompleteMissContradictsAlways() {
        assertEquals(BrainState.MEASURED, DecisionCheck.run(entry, "d1", three, catalog, 1, { _, _ -> judged(1.0) }).state)
        val always = entry.copy(choice = "bp", why = "always swing: it has lethal")
        var n = 0
        assertEquals(BrainState.CONTRADICTED, DecisionCheck.run(always, "d1", three, catalog, 1, { _, _ -> judged(if (n++ == 1) 12.0 else 1.0) }).state)
        // "Usually": two of three within is most of them.
        n = 0
        assertEquals(BrainState.MEASURED, DecisionCheck.run(entry, "d1", three, catalog, 1, { _, _ -> judged(if (n++ == 1) 12.0 else 1.0) }).state)
        // A miss on a search cut short is not judged, never a contradiction: too few judged then.
        val cut = DecisionCheck.run(always, "d1", three, catalog, 1, { _, _ -> judged(12.0, complete = false) })
        assertEquals(BrainState.UNCHECKABLE, cut.state)
        assertEquals(0, cut.judged)
    }

    @Test
    fun tooFewMomentsOrAChoiceThatIsNoMoveCannotBeChecked() {
        val two = DecisionCheck.run(entry, "d1", three.take(2), catalog, 1, { _, _ -> judged(0.0) })
        assertEquals(BrainState.UNCHECKABLE, two.state)
        assertTrue("2 moments" in two.why, two.why)
        val words = DecisionCheck.run(entry.copy(choice = "play around the hand trap"), "d1", three, catalog, 1, { _, _ -> judged(0.0) })
        assertEquals(BrainState.UNCHECKABLE, words.state)
        assertTrue("typed move" in words.why, words.why)
        // Stopped before every moment was looked at, it says nothing of a choice it has not read (B103).
        for (after in 0..2) {
            var asked = 0
            val stopped = DecisionCheck.run(entry.copy(choice = "play around the hand trap"), "d1", three, catalog, 1, { _, _ -> judged(0.0) }, { asked++ >= after })
            assertEquals(BrainState.UNCHECKABLE, stopped.state)
            assertEquals("0 of 3 moments could be judged", stopped.why)
        }
    }

    @Test
    fun atMostEightMomentsChosenTheSameWayEachTime() {
        val many = (1..12).map { "r$it" to replay() }
        val a = DecisionCheck.moments(entry, "d1", many, catalog, seed = 5)
        assertEquals(DecisionCheck.MOST, a.size)
        assertEquals(a, DecisionCheck.moments(entry, "d1", many, catalog, seed = 5))
    }

    /** An edited decision is not the decision that was judged; another kind's print is as it was. */
    @Test
    fun aDecisionsPrintHoldsItsSituationAndChoice() {
        assertNotEquals(LinePrint.of(entry), LinePrint.of(entry.copy(choice = "m2")))
        assertNotEquals(LinePrint.of(entry), LinePrint.of(entry.copy(situation = "Knight in hand")))
        val line = Play(id = "l1", kind = Play.Kind.LINE, title = "x", situation = "a")
        assertEquals(LinePrint.of(line), LinePrint.of(line.copy(situation = "b")))
    }
}
