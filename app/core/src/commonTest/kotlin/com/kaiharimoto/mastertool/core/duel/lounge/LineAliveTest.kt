package com.kaiharimoto.mastertool.core.duel.lounge

import com.kaiharimoto.mastertool.core.duel.lounge.LineAlive.Does
import kotlin.test.Test
import kotlin.test.assertEquals

/** A line that died without a word is found out by the page, and one that lives, or a host of before, is never let go of for it. */
class LineAliveTest {
    private var now = 1_000L
    private val line = LineAlive().apply { opened(now) }

    private fun looks(times: Int, answered: Boolean = false): List<Does> = List(times) {
        now += LineAlive.LOOK_MS
        line.looks(now).also { if (it == Does.ASK && answered) line.hears(now + 800, beat = true) }
    }

    @Test
    fun aDeadLineIsLetGoOfBeforeTheHostFreesTheSeat() {
        assertEquals(Does.ASK, looks(1, answered = true).single(), "asked at once: does this host answer?")
        assertEquals(List(4) { listOf(Does.NOTHING, Does.NOTHING, Does.ASK) }.flatten(), looks(12, answered = true))
        val gone = now
        val then = generateSequence { looks(1).single() }.takeWhile { it != Does.LET_GO }.toList()
        assertEquals(1, then.count { it == Does.ASK })
        assertEquals(true, now - gone <= 40_000, "${now - gone}")
    }

    @Test
    fun aLineThatIsSpokenOverIsNotAsked() {
        looks(1, answered = true)
        repeat(20) {
            line.hears(now + 1, beat = false)
            assertEquals(Does.NOTHING, looks(1).single())
        }
    }

    @Test
    fun aHostOfBeforeSaysNothingAndIsNotLetGoOf() {
        assertEquals(listOf(Does.ASK), looks(100).filter { it != Does.NOTHING })
    }

    @Test
    fun aPageThatSleptAsksAgainFirst() {
        looks(1, answered = true)
        assertEquals(listOf(Does.NOTHING, Does.NOTHING, Does.ASK), looks(3))
        now += 600_000
        assertEquals(Does.ASK, line.looks(now))
        assertEquals(listOf(Does.NOTHING, Does.NOTHING, Does.LET_GO), looks(3))
    }
}
