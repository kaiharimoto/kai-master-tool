package com.kaiharimoto.mastertool.core.files

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** B9: a deck opened from another app was opened again when Android made the app again, over the deck on the builder. */
class HandedOverTest {
    @Test
    fun whatIsHandedOverIsTakenOnce() {
        assertTrue(HandedOver.waits(taken = null, fromRecents = false), "opened with it")
        assertFalse(HandedOver.waits(taken = true, fromRecents = false), "made again after it was taken")
        assertFalse(HandedOver.waits(taken = null, fromRecents = true), "closed, and opened again from the recent apps")
        // Put away before the builder was there to take it: it is not lost.
        assertTrue(HandedOver.waits(taken = false, fromRecents = false))
        assertTrue(HandedOver.waits(taken = false, fromRecents = true))
    }
}
