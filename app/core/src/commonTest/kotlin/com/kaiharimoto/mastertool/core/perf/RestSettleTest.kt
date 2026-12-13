package com.kaiharimoto.mastertool.core.perf

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The studio's rest measure on a hand clock (docs/PERFORMANCE.md §2.2f): a scene whose repaint costs [repaintMs] of wall
 * time, its own clock a sixtieth of a second a frame as the studio's is. What ends by itself reads 0 at rest whatever the
 * repaint costs; what never ends still reads more than 0.
 */
class RestSettleTest {
    /** A scene: [framesLeft] frames still to draw before it settles (-1: never), each repaint [repaintMs] of wall time. */
    private class Scene(var framesLeft: Int, val repaintMs: Long) {
        var wall = 0L
        var drawn = 0
        fun asks() = framesLeft != 0
        fun frame() {
            wall += repaintMs * 1_000_000
            drawn++
            if (framesLeft > 0) framesLeft--
        }
        fun idle() { wall += 2_000_000 }
    }

    private suspend fun measure(s: Scene): Pair<RestSettle.Settled, Int> {
        val settled = RestSettle.settle({ s.wall }, s::asks, s::frame, { s.idle() })
        val window = RestSettle.count({ s.wall }, s::asks, s::frame, { s.idle() }, 3_000_000_000L)
        return settled to window
    }

    @Test
    fun aTweenThatEndsReadsNothingAtRestAtAnyRepaint() = runTest {
        // a 2 s tween is 120 of the studio's frames: 36 s of wall time at a 300 ms repaint, 2 minutes at a second
        for (repaint in listOf(16L, 100L, 300L, 1_000L)) {
            val (settled, window) = measure(Scene(framesLeft = 120, repaintMs = repaint))
            assertEquals(120, settled.frames, "the tween's frames are all drawn at $repaint ms a repaint")
            assertFalse(settled.bounded)
            assertEquals(0, window, "nothing asks at rest at $repaint ms a repaint")
        }
    }

    @Test
    fun theFiveSecondCapReadTheTweensTailAsRest() = runTest {
        // the settle as it was: a second of quiet, at most five seconds of wall time
        val s = Scene(framesLeft = 120, repaintMs = 300)
        val until = s.wall + 5_000_000_000L
        var quietSince = s.wall
        while (s.wall < until && s.wall - quietSince < RestSettle.QUIET_NANOS) {
            if (s.asks()) { s.frame(); quietSince = s.wall } else s.idle()
        }
        val window = RestSettle.count({ s.wall }, s::asks, s::frame, { s.idle() }, 3_000_000_000L)
        assertTrue(window > 0, "the old settle let the tween's last frames into the window: $window")
    }

    @Test
    fun fastRendersAllowTheFaceToFinishItsWallClockTransition() = runTest {
        val s = Scene(framesLeft = -1, repaintMs = 1L)
        val moving = { s.wall < 3_000_000_000L }
        val settled = RestSettle.settle({ s.wall }, moving, s::frame, { s.idle() })
        assertFalse(settled.bounded)
        assertTrue(settled.frames in 1 until RestSettle.MAX_FRAMES)
        assertEquals(0, RestSettle.count({ s.wall }, moving, s::frame, { s.idle() }, 3_000_000_000L))
    }

    @Test
    fun whatNeverEndsStillFails() = runTest {
        for (repaint in listOf(1L, 16L, 300L)) {
            val (settled, window) = measure(Scene(framesLeft = -1, repaintMs = repaint))
            assertTrue(settled.bounded, "the settle stops at its bound")
            assertEquals(RestSettle.MAX_FRAMES, settled.frames)
            assertTrue(window > 0, "and the window counts what still asks, at $repaint ms a repaint")
        }
    }

    @Test
    fun aDelayThatFiresAfterAQuietMomentIsWaitedFor() = runTest {
        // asleep for 600 ms of wall time, then three frames (a face falling asleep at rest): within the second of quiet
        var wall = 0L
        var drawn = 0
        val asks = { wall >= 600_000_000L && drawn < 3 }
        val settled = RestSettle.settle({ wall }, asks, { wall += 300_000_000L; drawn++ }, { wall += 2_000_000L })
        assertEquals(3, settled.frames)
        assertEquals(0, RestSettle.count({ wall }, asks, { drawn++ }, { wall += 2_000_000L }, 3_000_000_000L))
    }
}
