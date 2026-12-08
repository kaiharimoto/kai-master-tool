package com.kaiharimoto.mastertool.core.present.record

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The walk's judgement of a take's pictures, on a hand clock: counts and times given, the baseline the camera alone's. */
class TakeRateTest {
    @Test
    fun aSlowDeviceIsNotTheApp() {
        // 14 pictures in 5,567 ms (the tablet on 5ede062f) against a camera that made 3 a second alone: the device, not the take
        val take = TakeRate.rate(14, 5_567)
        assertEquals(2.5, (take * 10).toInt() / 10.0)
        assertTrue(TakeRate.judge(take, baseline = 3.0).ok)
    }

    @Test
    fun aTakeThatCrowdsTheCameraOutFails() {
        // the same 2.5 a second where the camera alone made 12: the take's own work crowded it out
        val v = TakeRate.judge(TakeRate.rate(14, 5_567), baseline = 12.0)
        assertFalse(v.ok)
        assertTrue(v.words.contains("2.5") && v.words.contains("12.0"), v.words)
    }

    @Test
    fun aStoppedCameraFailsWhateverTheDevice() {
        // under one a second fails even where the camera alone was as slow
        assertFalse(TakeRate.judge(TakeRate.rate(4, 5_000), baseline = 1.2).ok)
        assertTrue(TakeRate.judge(TakeRate.rate(6, 5_000), baseline = 1.2).ok)
    }

    @Test
    fun theWordsRoundAsTheLogDoes() {
        // the walk's log line writes "%.1f", which rounds: the words say the same number, never one a tenth lower
        assertEquals("3.0", TakeRate.said(2.96, 1))
        assertEquals("2.5", TakeRate.said(2.5148, 1))
        assertEquals("12.0", TakeRate.said(12.0, 1))
        assertEquals("0.05", TakeRate.said(0.049, 2))
        assertTrue(TakeRate.judge(2.96, baseline = 3.0).words.startsWith("the take kept 3.0 pictures"))
        // a take that fails by less than a tenth says by how much, never "kept 1.5 … must keep 1.5"
        val v = TakeRate.judge(1.49, baseline = 3.0)
        assertFalse(v.ok)
        assertTrue(v.words.contains("kept 1.49") && v.words.contains("must keep 1.50"), v.words)
    }

    @Test
    fun theOldGreenRunsStillPass() {
        // the walks that passed the fixed floor: 8 to 15 a second, against a camera that made 15 alone
        for (take in listOf(8.1, 10.3, 15.1)) assertTrue(TakeRate.judge(take, baseline = 15.0).ok, "$take")
    }
}
