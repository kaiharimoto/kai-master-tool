package com.kaiharimoto.mastertool.core.duel.text

import com.kaiharimoto.mastertool.core.input.DuelInputAction
import com.kaiharimoto.mastertool.core.input.DuelTarget
import com.kaiharimoto.mastertool.core.input.DuelTouch
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** B863, B704: a phone was told of clicks and of Shift R, which it has not. */
class HandWordsTest {
    @Test
    fun aFingerIsToldOfWhatAFingerDoes() {
        listOf(HandWords.read(true), HandWords.roll(true, null)).forEach { words ->
            listOf("click", "Point at", "Shift").forEach { assertFalse(it in words, words) }
        }
        assertEquals("Throw with a drag or a tap", HandWords.roll(true, null))
        // A tablet with a keyboard has both.
        assertEquals("Throw with a drag, a tap, or Shift R", HandWords.roll(true, "Shift R"))
        assertEquals("Throw with a drag, a click, or Shift R", HandWords.roll(false, "Shift R"))
    }

    @Test
    fun oneStepIsOne() = assertEquals(listOf("1 step", "2 steps"), listOf(1, 2).map(HandWords::steps))

    @Test
    fun theyAreTheTablesOwnGestures() {
        assertEquals(DuelInputAction.INSPECT, DuelTouch.resolve(DuelTarget.MY_CARD, DuelTouch.TAP))
        assertEquals(DuelInputAction.VERBS, DuelTouch.resolve(DuelTarget.MY_CARD, DuelTouch.HOLD))
        assertEquals(DuelInputAction.DEFAULT_VERB, DuelTouch.resolve(DuelTarget.MY_CARD, DuelTouch.DOUBLE))
        assertEquals(DuelInputAction.THROW, DuelTouch.resolve(DuelTarget.DICE, DuelTouch.TAP))
        assertTrue(DuelTouch.DOUBLE.lowercase() in HandWords.read(true))
    }
}
