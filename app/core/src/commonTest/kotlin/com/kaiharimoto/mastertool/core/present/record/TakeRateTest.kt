package com.kaiharimoto.mastertool.core.present.record

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The walk's judgement of a take's pictures, on a hand clock: the moments kept and the take's length given. */
class TakeRateTest {
    /** [n] pictures spread evenly over [ms]. */
    private fun even(n: Int, ms: Long) = List(n) { it * ms / n }

    @Test
    fun theWalksOfBothRunsPass() {
        // 5e701060 (android-smoke 47996909543) and a3949c0a (48003494610): the same takes, whatever the camera alone read
        assertTrue(TakeRate.judge(even(49, 3_834), 3_834, baseline = 7.8).ok, "pixel_7 on 5e701060")
        assertTrue(TakeRate.judge(even(45, 5_704), 5_704, baseline = 8.5).ok, "the tablet on 5e701060")
        assertTrue(TakeRate.judge(even(51, 3_992), 3_992, baseline = 28.0).ok, "pixel_7 on a3949c0a, failed by the old rule")
        assertTrue(TakeRate.judge(even(43, 6_159), 6_159, baseline = 14.0).ok, "the tablet on a3949c0a, failed by the old rule")
        // 5ede062f's tablet (47994243814), 14 pictures in 5,567 ms, which the fixed floor of 3 failed
        assertTrue(TakeRate.judge(even(14, 5_567), 5_567, baseline = 3.0).ok)
    }

    @Test
    fun theCameraAloneIsSaidNeverJudged() {
        val stamps = even(40, 4_000)
        for (b in listOf(1.0, 10.0, 28.0, 100.0)) {
            val v = TakeRate.judge(stamps, 4_000, baseline = b)
            assertTrue(v.ok, v.words)
            assertTrue(v.words.contains("alone made ${TakeRate.said(b, 1)} a second"), v.words)
        }
    }

    @Test
    fun aStoppedCameraFails() {
        // under one a second, however evenly: 4 pictures in 5 s
        assertFalse(TakeRate.judge(even(4, 5_000), 5_000, baseline = 30.0).ok)
        // one picture, or none
        assertFalse(TakeRate.judge(listOf(0L), 2_000, baseline = 30.0).ok)
        assertFalse(TakeRate.judge(emptyList(), 2_000, baseline = 30.0).ok)
    }

    @Test
    fun aStallFailsEvenAtAHighRate() {
        // 30 a second, then nothing for 1.2 s, then 30 a second again: plenty of pictures, and a camera that stopped
        val stamps = List(30) { it * 33L } + List(30) { 2_200L + it * 33L }
        val v = TakeRate.judge(stamps, 3_200, baseline = 30.0)
        assertFalse(v.ok)
        assertEquals(1_243L, TakeRate.longestGap(stamps))
        assertTrue(v.words.contains("longest wait between two 1243 ms"), v.words)
        // a second exactly is still a running camera
        assertTrue(TakeRate.judge(listOf(0L, 1_000L, 2_000L), 2_000, baseline = 30.0).ok)
    }

    @Test
    fun theWordsRoundAsTheLogDoes() {
        // the walk's log writes "%.1f", which rounds: the words say the same number, never one a tenth lower
        assertEquals("3.0", TakeRate.said(2.96, 1))
        assertEquals("2.5", TakeRate.said(2.5148, 1))
        assertEquals("12.0", TakeRate.said(12.0, 1))
        assertEquals("0.05", TakeRate.said(0.049, 2))
        assertTrue(TakeRate.judge(even(59, 2_000), 2_000, baseline = 3.0).words.contains(" 29.5 a second"))
        // a rate that fails by less than a tenth says by how much, never "1.0 a second (at least 1.0)"
        val v = TakeRate.judge(List(19) { it * 1_000L }, 20_000, baseline = 3.0)
        assertFalse(v.ok)
        assertTrue(v.words.contains("0.95 a second (at least 1.00)"), v.words)
    }
}
