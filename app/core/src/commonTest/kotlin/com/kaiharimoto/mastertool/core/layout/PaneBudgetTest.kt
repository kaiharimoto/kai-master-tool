package com.kaiharimoto.mastertool.core.layout

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A phone lying down keeps its own arithmetic (v1.3.5). The desk and the tablet are kai's layout 2, held to its spec's
 * table by `LayoutWidthsTest`.
 */
class PaneBudgetTest {
    private fun phone(window: Float, pool: Boolean = true, rail: Boolean = true) = PaneBudget.phone(window, railOut = rail, poolVisible = pool)

    @Test
    fun aPhoneLyingDownHasNoColumnAndNoFloor() {
        for (w in 640..960 step 40) {
            val p = phone(w.toFloat())
            assertEquals(PaneBudget.TOUCH_RAIL, p.rail)
            assertTrue(p.pool >= PaneBudget.PHONE_POOL_MIN || p.deck <= PaneBudget.PHONE_DECK_MIN + 0.01f, "at $w")
            assertTrue(p.deck >= PaneBudget.PHONE_DECK_MIN, "at $w the deck is ${p.deck}")
            assertEquals(w.toFloat(), p.rail + p.pool + PaneBudget.RULE + p.deck, 0.01f)
        }
        // A 915dp phone: the pool takes 40% of what the strip leaves.
        assertEquals((915f - 56f) * 0.4f, phone(915f).pool, 0.01f)
        // The pool hidden, the deck has it all.
        assertEquals(915f - 56f, phone(915f, pool = false).deck, 0.01f)
    }

    @Test
    fun aPhoneUprightHoldsItsDeckToHalfWhatItsRowLeaves() {
        assertEquals(PaneBudget.TallPanes(380, 390), PaneBudget.tall(412, 916))
        assertEquals(328, PaneBudget.tall(360, 800).deck)
    }
}
