package com.kaiharimoto.mastertool.core.duel.lounge

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.lab.LabBudget
import com.kaiharimoto.mastertool.core.ai.lab.LabPrefs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** B1306: what is spent in a day stays spent where the clock is set back over midnight, or a journey west brings the day before. */
class AiSpendDayTest {
    @Test
    fun theLoungesDayIsNotGivenTwice() {
        val spent = AiSpend().add("2026-12-27", 2_000_000)
        assertTrue(spent.spent("2026-12-26", 2_000_000), "the clock an hour back")
        assertEquals(2_000_005, spent.add("2026-12-26", 5).tokens)
        assertEquals(0, spent.on("2026-12-28").tokens, "the next day")
        assertEquals(0, spent.on("2026-12-24").tokens, "a clock that was days ahead holds nothing up")
        assertEquals(0, AiSpend("a day", 7).on("2026-12-26").tokens)
        val newYear = AiSpend("2027-01-01", 9)
        assertEquals(9, newYear.on("2026-12-31").tokens)
    }

    @Test
    fun theLabsDayIsNotGivenTwice() {
        val prefs = LabPrefs(allowed = true)
        val day = LabBudget.add(LabBudget.Day("2026-12-27"), "2026-12-27", Usage(prefs.dayTokens, 0), 1.0)
        assertNotNull(LabBudget.startRefusal(prefs, LabBudget.on(day, "2026-12-26")))
        assertEquals(day.tokens, LabBudget.on(day, "2026-12-26").tokens)
        assertEquals(0, LabBudget.on(day, "2026-12-28").tokens)
        assertEquals(0, LabBudget.on(day, "2026-12-20").tokens)
        assertEquals(1.0, LabBudget.on(day, "2026-12-20").allCents)
    }
}
