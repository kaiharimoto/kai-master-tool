package com.kaiharimoto.neue.perf

import com.kaiharimoto.neue.world.desk.taskbarClock
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * World's taskbar clock (`Taskbar.kt`), on a hand-turned clock: real content kept at rest, at most one write a minute, each on
 * the minute, which is what tools/budgets.json allows the World pages at rest (`restFramesPerMinute: 1`). 70381bbf's run
 * 48007263378 read that one frame on world-waiting when a minute turned inside its rest window.
 */
class TaskbarClockTest {
    private class Stop : RuntimeException()

    /** The clock's writes from [start] for [ms] of hand-turned time, each sleep lasting exactly as long as it asked. */
    private fun writes(start: Long, ms: Long, perSecond: Boolean): List<Long> {
        var t = start
        val out = ArrayList<Long>()
        runBlocking {
            try {
                taskbarClock(perSecond, now = { t }, sleep = { d -> if (t + d > start + ms) throw Stop(); t += d }) { out += it }
            } catch (_: Stop) {
            }
        }
        return out
    }

    @Test
    fun aWriteAMinuteOnTheMinute() {
        // half a minute past 1796713830000's minute: the first write at the minute's turn (…860000), then one each minute
        val w = writes(1_796_713_830_000L, 10 * 60_000L, perSecond = false)
        assertEquals(10, w.size, "$w")
        assertEquals(1_796_713_860_000L, w.first())
        assertTrue(w.all { it % 60_000L == 0L }, "every write on a minute: $w")
        assertTrue(w.zipWithNext().all { (a, b) -> b - a == 60_000L }, "a minute apart: $w")
    }

    @Test
    fun aRestWindowSeesAtMostOneWrite() {
        // whatever second the studio's three-second window opens at, at most one minute turns inside it
        val w = writes(1_796_713_800_000L, 5 * 60_000L, perSecond = false)
        for (open in 0 until 300_000L step 1_000L) {
            val from = 1_796_713_800_000L + open
            assertTrue(w.count { it in from until from + 3_000L } <= 1, "window at $from")
        }
    }

    @Test
    fun aTurnsTimeStepsEachSecond() {
        val w = writes(1_796_713_800_250L, 60_000L, perSecond = true)
        assertEquals(60, w.size)
        assertTrue(w.all { it % 1_000L == 0L }, "every write on a second: $w")
    }
}
