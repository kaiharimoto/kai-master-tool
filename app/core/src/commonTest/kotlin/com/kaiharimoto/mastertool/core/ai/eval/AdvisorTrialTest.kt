package com.kaiharimoto.mastertool.core.ai.eval

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AdvisorTrialTest {
    private fun items(passed: (Int) -> Boolean, n: Int = 30) = List(n) { ItemOutcome("i$it", if (passed(it)) 1 else 0, 1, passed(it)) }

    @Test
    fun aSplitThatLopsidedIsADifferenceAndAnEvenOneIsNot() {
        val r = AdvisorTrial.read(AdvisorTrial.Arm("advised", items({ true }), 3.0, 12), AdvisorTrial.Arm("alone", items({ it < 18 }), 6.0))
        assertEquals(30, r.n)
        assertEquals(12, r.onlyAdvised)
        assertEquals(0, r.onlyAlone)
        assertEquals(AdvisorTrial.Call.ADVISED_BETTER, r.call)
        assertEquals(0.1, r.perPassAdvised!!, 1e-9)
        assertEquals(6.0 / 18, r.perPassAlone!!, 1e-9)
        val even = AdvisorTrial.read(AdvisorTrial.Arm("advised", items({ it % 2 == 0 }), null), AdvisorTrial.Arm("alone", items({ it % 2 == 1 }), 1.0))
        assertEquals(15, even.onlyAdvised)
        assertEquals(15, even.onlyAlone)
        assertEquals(AdvisorTrial.Call.NO_DIFFERENCE, even.call)
        assertNull(even.perPassAdvised, "an arm with a model unpriced has no dollars")
        assertTrue(even.words("Sonnet + advisor", "Opus").any { "not told apart" in it })
    }

    @Test
    fun onlyItemsBothArmsGradedArePaired() {
        val r = AdvisorTrial.read(AdvisorTrial.Arm("advised", items({ true }, 30), 1.0), AdvisorTrial.Arm("alone", items({ false }, 10), 1.0))
        assertEquals(10, r.n)
        assertEquals(20, r.unpaired)
        assertEquals(10, r.onlyAdvised)
    }
}
