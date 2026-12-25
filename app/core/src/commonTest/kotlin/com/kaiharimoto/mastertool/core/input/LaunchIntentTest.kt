package com.kaiharimoto.mastertool.core.input

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class LaunchIntentTest {
    /** The deck another app opened is opened once, however often the system makes the app again (B9). */
    @Test
    fun whatOpenedTheAppIsAnsweredOnce() {
        val another = 0x10000000 or 1
        assertTrue(LaunchIntent.asks(answered = false, flags = another))
        assertFalse(LaunchIntent.asks(answered = true, flags = another), "made again by the system")
        assertFalse(LaunchIntent.asks(answered = false, flags = another or LaunchIntent.FROM_HISTORY), "come back to")
    }
}
