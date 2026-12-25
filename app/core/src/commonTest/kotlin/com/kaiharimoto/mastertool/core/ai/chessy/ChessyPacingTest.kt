package com.kaiharimoto.mastertool.core.ai.chessy

import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Chessy left alone is calm most of the time (the performance pass, kai: "my hardware was lagging quite badly when
 * chessy was live, especially if left on for long periods"): her frame loop steps every frame only while she is lively,
 * so an idle minute must be mostly calm, and every blink, ear and word must still be lively.
 */
class ChessyPacingTest {
    @Test
    fun leftAloneSheIsMostlyCalmButEveryBlinkIsDrawnWhole() {
        val rig = ChessyRig(seed = 5)
        var lively = 0
        var steps = 0
        var blinkCalm = 0
        repeat(60_000 / 16) {
            val f = rig.step(16f, null, null, talking = false)
            steps++
            if (f.lively) lively++
            if (f.blink && !f.lively) blinkCalm++
        }
        println("CHESSY PACING: lively ${lively * 100 / steps}% idle")
        // about a tenth (the rig red team's glances glide, so they stay calm): a bound that catches a regression
        assertTrue(lively < steps * .15, "idle, lively ${lively * 100 / steps}% of the time")
        assertTrue(blinkCalm == 0, "a blink is always lively")
    }

    /** Her last blink stays due while her mood has none, and she was drawn at every frame for it (B622). */
    @Test
    fun aMoodThatDoesNotBlinkIsNoLivelier() {
        val rig = ChessyRig(seed = 5)
        val steps = 60_000 / 16
        val lively = (0 until steps).count { rig.step(16f, null, null, talking = false, blinks = false).lively }
        assertTrue(lively < steps * .15, "idle, lively ${lively * 100 / steps}% of the time")
        assertTrue(generateSequence { rig.step(16f, null, null, talking = false) }.take(20).any { it.blink }, "and she blinks when it is over")
    }

    @Test
    fun aLookOrWordsAreLively() {
        val rig = ChessyRig(seed = 5)
        repeat(200) { rig.step(16f, null, null, false) }
        // where she answers a hand (her room, the takeover), the pointer jumping across her: she turns to it, lively
        assertTrue(rig.step(16f, .9f, 0f, false, aimLively = true).lively)
        // talking is lively throughout
        repeat(30) { assertTrue(rig.step(16f, null, null, talking = true).lively) }
    }

    /**
     * In the panel and the bar a pointer move alone never makes her lively (the coordinator's ruling, as Ai's face,
     * IMPROVEMENTS #41): she follows it at her own calm steps. A pointer sweeping back and forth across her for ten seconds
     * leaves her as calm as she is left alone; where she answers the hand, the same sweep keeps her lively.
     */
    @Test
    fun aPointerPassingIsNotLivelyWhereSheDoesNotAnswerTheHand() {
        fun livelyShare(aimLively: Boolean): Double {
            val rig = ChessyRig(seed = 7)
            repeat(200) { rig.step(16f, null, null, false) }
            var lively = 0
            val steps = 10_000 / 16
            for (k in 0 until steps) {
                val x = kotlin.math.sin(k * 16f / 1000f * 2.5f)
                if (rig.step(16f, x, .2f, false, aimLively = aimLively).lively) lively++
            }
            return lively.toDouble() / steps
        }
        val panel = livelyShare(false)
        val room = livelyShare(true)
        println("CHESSY POINTER: a sweep keeps her lively ${(panel * 100).toInt()}% of the time in the panel, ${(room * 100).toInt()}% in her room")
        assertTrue(panel < .15, "a pointer passing kept her lively ${(panel * 100).toInt()}% of the time in the panel")
        assertTrue(room > .5, "where she answers the hand, a sweep no longer keeps her lively (${(room * 100).toInt()}%)")
    }

    @Test
    fun aCalmStepIsTheSameMotionDrawnLessOften() {
        val every = ChessyRig(seed = 9)
        val calm = ChessyRig(seed = 9)
        // ten seconds left alone: one stepped each 16 ms, one each 112 ms (a sleeping step and its frame)
        repeat(10_000 / 16) { every.step(16f, null, null, false) }
        repeat(10_000 / 112) { calm.step(112f, null, null, false) }
        val a = every.frame
        val b = calm.frame
        assertTrue(kotlin.math.abs(a.yaw - b.yaw) < .01f, "turn ${a.yaw} against ${b.yaw}")
        assertTrue(kotlin.math.abs(a.roll - b.roll) < .01f, "tilt ${a.roll} against ${b.roll}")
        assertTrue(kotlin.math.abs(a.bob - b.bob) < .2f, "breath ${a.bob} against ${b.bob}")
        for (i in a.swingX.indices) assertTrue(kotlin.math.abs(a.swingX[i] - b.swingX[i]) < .5f, "swing $i ${a.swingX[i]} against ${b.swingX[i]}")
    }
}
