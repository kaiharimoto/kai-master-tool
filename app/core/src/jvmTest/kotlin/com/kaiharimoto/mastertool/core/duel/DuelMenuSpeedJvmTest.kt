package com.kaiharimoto.mastertool.core.duel

import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The menu on a very full table, in the seconds a person waits (the red team on Phase C): held on the JVM, where the time is
 * steady (about 0.5 s here, against a bound of 3). On wasm a cold runner read the same table at 1.6 to over 3 s, so there
 * DuelScaleTest holds the menu to the opening table timed in the same run instead.
 */
class DuelMenuSpeedJvmTest {
    @Test
    fun theMenuOnAFullTableIsReadInAMoment() {
        val t = DuelScaleTest()
        val ms = t.menuMs(t.full())
        println("menu on a full table on the JVM: $ms ms (best of three after three warm calls)")
        assertTrue(ms < DuelScaleTest.MENU_MS, "the menu is read in a moment: $ms ms")
    }
}
