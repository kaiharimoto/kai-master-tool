package com.kaiharimoto.mastertool.core.operator

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** REDTEAM R3: a request sent again is answered from the first time, never run twice. */
class OperatorRequestsTest {
    @Test
    fun aRetryGetsTheFirstAnswerAndRunsNothing() {
        var now = 0L
        val r = OperatorRequests { now }
        assertNull(r.before("u1", "desk_update"), "the first time runs")
        assertTrue(r.before("u1", "desk_update")!!.error, "still under way")
        val line = r.after("u1", "desk_update", "Installing 1.2.12", false)
        val again = r.before("u1", "desk_update")!!
        assertTrue("Installing 1.2.12" in again.text && !again.error)
        assertTrue(r.before("u1", "desk_restart")!!.error, "one id, one tool")
        // Kept across a restart, for a day.
        val back = OperatorRequests { now }.also { it.restore(sequenceOf(line)) }
        assertTrue("Installing" in back.before("u1", "desk_update")!!.text)
        now += OperatorRequests.KEEP_MS + 1
        assertNull(back.before("u1", "desk_update"))
        assertEquals(0, 0)
    }
}
