package com.kaiharimoto.mastertool.core.files

import kotlin.test.Test
import kotlin.test.assertEquals

/** B9: a deck opened from another app was opened again when Android made the app again, over the deck on the builder. */
class HandedOverTest {
    private val first = HandedOver(deck = "content://made-up/first")
    private val nothing = HandedOver()

    @Test
    fun whatIsHandedOverIsTakenOnce() {
        assertEquals(first, HandedOver.waiting(first, kept = null, fromRecents = false), "opened with it")
        assertEquals(nothing, HandedOver.waiting(first, kept = nothing, fromRecents = false), "made again after it was taken")
        assertEquals(nothing, HandedOver.waiting(first, kept = null, fromRecents = true), "closed, and opened again from the recent apps")
        // Put away before the builder was there to take it: it is not lost.
        assertEquals(first, HandedOver.waiting(first, kept = first, fromRecents = false))
        assertEquals(first, HandedOver.waiting(first, kept = first, fromRecents = true))
    }

    /** Android hands the first intent back, whatever came after it: the newer one is what waited. */
    @Test
    fun aSecondDeckThatWaitedIsTakenAndNotTheFirst() {
        val second = HandedOver(deck = "content://made-up/second")
        assertEquals(second, HandedOver.waiting(first, kept = second, fromRecents = false))
        val asked = HandedOver(companion = true)
        assertEquals(second, HandedOver.waiting(asked, kept = second, fromRecents = false), "nor is the companion opened again")
    }
}
