package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.motion.FrameStats
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put

/* R7.14, the app's own health: `frame-stats`, the frame meter fed one time after another, and what it reads after each. */
internal object ParityHealth {
    fun lanes(): List<ParityLane> = listOf(frames())

    private fun frames(): ParityLane {
        val c = ParityAiCourse.Cases()
        fun bits(x: Float) = JsonPrimitive("%08x".format(x.toRawBits()))
        fun fed(size: Int?, times: List<Long>) {
            val s = if (size == null) FrameStats() else FrameStats(size)
            val read = { s.reading()?.let { ParityOperatorDesk.list(bits(it.fps), bits(it.medianMs), bits(it.p95Ms), bits(it.worstMs), it.frames) } ?: JsonNull }
            // Every reading of a short run; of a long one, each twentieth and the last.
            c.ask("feed", { put("size", size); put("times", ParityOperatorDesk.list(times)) }, ParityOperatorDesk.list(times.mapIndexedNotNull { i, t -> s.feed(t); if (times.size <= 40 || i % 20 == 0 || i == times.lastIndex) read() else null }))
        }
        val frame = 16_666_667L
        fun at(vararg gaps: Long): List<Long> = gaps.runningFold(1_000L) { t, g -> t + g }
        fed(null, emptyList()); fed(null, listOf(0, 5, 9)); fed(null, listOf(-5, 5, 3, 3, 9)); fed(null, at(*LongArray(300) { frame }))
        fed(10, at(*LongArray(30) { frame * (1 + it % 7) })); fed(1, at(3, 9, 6)); fed(20, at(*LongArray(41) { 1_000_000L * (it + 1) }))
        fed(null, at(frame, FrameStats.GAP_NS, frame, FrameStats.GAP_NS + 1, frame, frame * 2)); fed(3, at(1, 2, 3, 4, FrameStats.GAP_NS + 1, 5, 6)); fed(null, at(1, 1, 999_999_999, 7))
        for (i in 0 until 40) {
            val r = SplitMix(7_140L + i)
            val gaps = List(5 + r.below(35)) { listOf(frame, frame, frame, 6_944_444L, 33_333_333L, 50_000_000L + r.below(1_000_000), 0L, -3L, FrameStats.GAP_NS, FrameStats.GAP_NS + 1, 1L + r.below(9)).let { it[r.below(if (i % 2 == 0) 6 else it.size)] } }
            fed(listOf(null, 1, 2, 5, 19, 20, 21)[i % 7], at(*gaps.toLongArray()))
        }
        c.ask("fixed", {}, ParityOperatorDesk.list(FrameStats.GAP_NS))
        return ParityLane("frame-stats", "com.kaiharimoto.mastertool.core.motion.FrameStats", c.all)
    }
}
