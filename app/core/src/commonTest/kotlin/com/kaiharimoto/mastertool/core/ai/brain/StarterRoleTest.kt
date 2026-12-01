package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.duel.mapper.StarterRun
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** W.2a: a card's role measured by the starter table — what it reaches alone and with partners, never past what was mapped. */
class StarterRoleTest {
    private val names = mapOf(1 to "Aluber", 2 to "Fallen", 3 to "Brick", 4 to "Partner")
    private fun n(c: Int) = names.getValue(c)
    private fun row(vararg cards: Int, ends: Int = 0, together: Int = 0, complete: Boolean = true) =
        StarterTable.Row(cards.toList().sorted(), (1..ends).map { "b$it" }, complete, odds = 0.4, together = (1..together).map { "t$it" })

    private val table = StarterRun(
        rows = listOf(
            row(1, ends = 5), row(2, ends = 2), row(3), row(4),
            row(1, 2, ends = 6), row(3, 4, together = 2), row(1, 3, ends = 5), row(2, 4, ends = 2),
        ),
    )

    private fun play(words: String) = Play("c", Play.Kind.CARD, words, cards = listOf("x"))

    @Test
    fun theRoleIsReadFromItsWords() {
        assertEquals(StarterRole.Role.BEST_STARTER, StarterRole.claimed(play("Aluber is our best starter")))
        assertEquals(StarterRole.Role.STARTER, StarterRole.claimed(play("A one-card starter")))
        assertEquals(StarterRole.Role.EXTENDER, StarterRole.claimed(play("An extender for the combo")))
        assertEquals(StarterRole.Role.BRICK, StarterRole.claimed(play("Not a starter: a brick on its own")))
        assertNull(StarterRole.claimed(play("Search it with Branded Fusion")))
    }

    @Test
    fun eachRoleIsMeasuredOrContradictedByTheTable() {
        fun m(c: Int, r: StarterRole.Role) = StarterRole.measure(c, r, table, ::n)!!
        assertEquals(BrainState.MEASURED, m(1, StarterRole.Role.BEST_STARTER).state)
        val second = m(2, StarterRole.Role.BEST_STARTER)
        assertEquals(BrainState.CONTRADICTED, second.state)
        assertTrue("Aluber reaches 5" in second.why, second.why)
        assertEquals(BrainState.MEASURED, m(2, StarterRole.Role.STARTER).state)
        assertEquals(BrainState.CONTRADICTED, m(3, StarterRole.Role.STARTER).state)
        val ext = m(3, StarterRole.Role.EXTENDER)
        assertEquals(BrainState.MEASURED, ext.state)
        assertTrue("Partner (2 new)" in ext.why, ext.why)
        assertEquals(BrainState.CONTRADICTED, m(1, StarterRole.Role.EXTENDER).state, "no pair with it reaches a board neither does alone")
        assertEquals(BrainState.CONTRADICTED, m(1, StarterRole.Role.BRICK).state)
        assertEquals(BrainState.CONTRADICTED, m(3, StarterRole.Role.BRICK).state, "dead alone, but a partner makes it play")
    }

    @Test
    fun whatWasNotMappedIsNeverHeldAgainstIt() {
        val cut = table.copy(rows = table.rows.map { if (it.cards == listOf(3)) it.copy(complete = false) else it })
        assertEquals(BrainState.UNCHECKABLE, StarterRole.measure(3, StarterRole.Role.STARTER, cut, ::n)!!.state)
        assertEquals(BrainState.UNCHECKABLE, StarterRole.measure(1, StarterRole.Role.BEST_STARTER, cut, ::n)!!.state, "a ranking needs every card")
        // A card with no row: not one the table maps (no trusted effect), or one a stopped table never reached.
        assertEquals(BrainState.UNCHECKABLE, StarterRole.measure(9, StarterRole.Role.STARTER, table, { "Other" })!!.state)
        assertNull(StarterRole.measure(9, StarterRole.Role.STARTER, table.copy(stopped = true), { "Other" }))
        assertEquals(BrainState.UNCHECKABLE, StarterRole.measure(3, StarterRole.Role.EXTENDER, table.copy(pairs = false, rows = table.rows.filter { it.cards.size == 1 }), ::n)!!.state)
    }

    /** The review of ccf6bd65: the table knows only what is written — with a card unwritten, nothing it misses is refuted. */
    @Test
    fun withACardUnwrittenNoReadingIsAContradiction() {
        val one = listOf("Snake-Eye Ash")
        for (role in StarterRole.Role.entries) for (c in 1..4) {
            val whole = StarterRole.measure(c, role, table, ::n)!!
            val partly = StarterRole.measure(c, role, table, ::n, unwritten = one)!!
            if (whole.state == BrainState.CONTRADICTED) {
                assertEquals(BrainState.UNCHECKABLE, partly.state, "$role of ${n(c)}")
                assertTrue(partly.why.startsWith("on the written effects") && "1 of the deck's cards is not written yet (Snake-Eye Ash)" in partly.why, partly.why)
            } else {
                assertEquals(whole, partly, "only a contradiction changes: $role of ${n(c)}")
            }
        }
        assertEquals(BrainState.CONTRADICTED, StarterRole.measure(3, StarterRole.Role.STARTER, table, ::n)!!.state, "a deck written whole: as before")
    }
}
