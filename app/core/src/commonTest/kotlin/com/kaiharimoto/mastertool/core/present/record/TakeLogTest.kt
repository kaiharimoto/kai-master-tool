package com.kaiharimoto.mastertool.core.present.record

import com.kaiharimoto.mastertool.core.present.play.Cursor
import kotlin.test.Test
import kotlin.test.assertEquals

class TakeLogTest {
    /** A move takes the pen's lines with it on replay, so lines still shown after one are written again (B35). */
    @Test
    fun aStrokeKeptAcrossAChangeOfSlideIsInTheTake() {
        val ink = listOf(listOf(1f to 2f, 3f to 4f))
        val log = TakeLog()
        log.observe(0, PresenterView(Cursor(0), ink = ink))
        log.observe(100, PresenterView(Cursor(1), ink = ink))
        assertEquals(ink, TakeTimeline.stateAt(log.events, 100).ink)
        log.observe(200, PresenterView(Cursor(2)))
        assertEquals(emptyList(), TakeTimeline.stateAt(log.events, 200).ink)
    }
}
