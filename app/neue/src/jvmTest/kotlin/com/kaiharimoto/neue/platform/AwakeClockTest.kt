package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarRecorder
import com.kaiharimoto.mastertool.core.present.record.TakeClock
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** B1305: what is recorded keeps its own time through a sleep and a clock that is set. */
class AwakeClockTest {
    private var wall = 1_800_000_000_000L
    private val awake = AwakeClock { wall }

    private fun works(seconds: Int) = repeat(seconds) { wall += 1_000; awake.read() }

    @Test
    fun aSeminarGoesOnWhereItWasAfterTheLidWasShutAndTheClockSet() {
        val r = SeminarRecorder("s", "d", "Lantern", "p", awake::read)
        r.start()
        works(60)
        r.mark("before")
        wall += 8 * 3_600_000L
        awake.read()
        works(10)
        r.mark("after the night")
        wall -= 3_600_000L
        awake.read()
        works(10)
        r.mark("after the clock was set back")
        wall += 2 * 3_600_000L
        awake.read()
        works(10)
        r.pause()
        works(600)
        r.resume()
        works(5)
        r.mark("after the pause")
        val kept = r.finish()
        assertEquals(listOf(60_000L, 70_000L, 80_000L, 95_000L), kept.events.filter { it.kind == "mark" }.map { it.at })
        assertEquals(600_000L, kept.pauses.single().forMs)
        assertEquals(1_800_000_000_000L, kept.startedAt)
        assertEquals(95_000L, kept.durationMs)
    }

    @Test
    fun aTakesClockLeavesOutTheNight() {
        val clock = TakeClock(awake::read)
        clock.start()
        works(20)
        wall += 3_600_000L
        works(1)
        assertTrue(clock.elapsed in 20_000L..21_000L, "${clock.elapsed}")
    }

    /** Both that record go by it. */
    @Test
    fun takesAndSeminarsGoByIt() {
        val root = generateSequence(File("").absoluteFile) { it.parentFile }.first { File(it, "neue/src/sharedMain").isDirectory }
        fun text(at: String) = File(root, "neue/src/sharedMain/kotlin/com/kaiharimoto/neue/$at").readText()
        assertTrue("TakeClock(awake::read)" in text("present/record/Recording.kt"))
        assertTrue("print, awake::read)" in text("seminar/Seminars.kt"))
    }
}
