package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** W.2a: a card entry held to the card — known by name, held by the deck — never raised past shown by its words. */
class CardCheckTest {
    private val pool = setOf("Ash Blossom & Joyous Spring", "Aluber the Jester of Despia", "Nibiru, the Primal Being")
    private val deck = setOf("Ash Blossom & Joyous Spring", "Aluber the Jester of Despia")
    private fun card(vararg names: String) = Play("c1", Play.Kind.CARD, "About a card", cards = names.toList())

    @Test
    fun aCardEntryIsShownStaleOrAskedToBeNamedAgain() {
        fun read(p: Play) = CardCheck.read(p, { it in pool }, { it in deck })
        assertEquals(BrainState.SHOWN, read(card("Aluber the Jester of Despia"))!!.state)
        // A card this version does not hold (cut since): out of date, never contradicted.
        val cut = read(card("Nibiru, the Primal Being"))!!
        assertEquals(BrainState.STALE, cut.state)
        assertEquals("Nibiru, the Primal Being not in this version of the deck", cut.why)
        assertEquals(BrainState.UNCHECKABLE, read(card("Albaz the Brandless"))!!.state)
        assertEquals(BrainState.SAID, read(card())!!.state)
        assertNull(CardCheck.read(card("x").copy(kind = Play.Kind.LINE), { true }, { true }))
    }
}
