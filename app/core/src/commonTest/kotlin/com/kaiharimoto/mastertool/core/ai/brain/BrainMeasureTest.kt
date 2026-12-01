package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.predict.Prediction
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.6a: what is not measured says so, never a number; what is, is split and scored; the report is its own estimate. */
class BrainMeasureTest {
    private fun p(i: Int, chance: Double, happened: Boolean?, checked: Int?) =
        Prediction("p$i", i.toLong(), Prediction.DUEL, "d$i", chance, 0, "x", happened = happened, brainChecked = checked)

    @Test
    fun anEmptyBrainReadsAsNotMeasuredNeverZero() {
        val r = BrainMeasure.read(emptyList(), emptyList(), null)
        assertTrue("not measured" in r.exam)
        assertTrue(r.predictions.single().startsWith("not measured"))
        assertEquals(null, r.report)
        // Predictions said before the brain was recorded are not split into either group.
        assertTrue(BrainMeasure.predictions(listOf(p(1, 0.9, true, null))).single().startsWith("not measured"))
    }

    @Test
    fun predictionsAreSplitByTheBrainBehindThemAndScored() {
        // Sharp, right calls with a checked brain; coin-like ones without.
        val with = (1..25).map { p(it, 0.9, it % 10 != 0, 4) }
        val without = (26..35).map { p(it, 0.5, it % 2 == 0, 0) }
        val lines = BrainMeasure.predictions(with + without)
        assertTrue(lines[0].startsWith("with checked entries in the brain: Brier 0.") && "on 25" in lines[0], lines[0])
        assertTrue("not measured" in lines[1] && "10 settled" in lines[1], lines[1])
    }

    @Test
    fun theReportIsItsOwnEstimate() {
        val r = SessionReport("d", "Deck", 0, "tune", understanding = 70, playing = 60, mirror = 50)
        assertTrue("Ai's own estimate, not a measure" in BrainMeasure.report(r))
    }
}
