package com.kaiharimoto.neue.sync

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import com.kaiharimoto.neue.sync.SyncQueue.Request

class SyncQueueTest {
    @Test
    fun editsDuringUploadAreCoalescedAndManualRequestWins() {
        val q = SyncQueue()
        assertTrue(q.offer(Request.CHECK))
        assertEquals(Request.CHECK, q.next())
        assertFalse(q.offer(Request.CHECK))
        repeat(50) { assertFalse(q.offer(Request.SAVE)) }
        assertEquals(Request.SAVE, q.next())
        assertFalse(q.offer(Request.SAVE))
        assertFalse(q.offer(Request.MANUAL))
        assertFalse(q.offer(Request.SAVE))
        assertEquals(Request.MANUAL, q.next())
        assertNull(q.next())
        assertTrue(q.offer(Request.SAVE))
        assertEquals(Request.SAVE, q.next())
        assertNull(q.next())
    }

    @Test
    fun changedMissingOrExpiredStampsRequireAFullPassAndFailureBacksOff() {
        val checks = SyncChecks()
        val known = mapOf("peer" to "a")
        assertFalse(checks.canProbe(0))
        checks.complete(0, known)
        assertTrue(checks.canProbe(10_000))
        assertTrue(checks.unchanged(known))
        assertFalse(checks.unchanged(null))
        assertFalse(checks.unchanged(emptyMap()))
        assertFalse(checks.unchanged(mapOf("peer" to "b")))
        assertFalse(checks.canProbe(180_000))
        checks.failed(200_000)
        assertFalse(checks.ready(209_999))
        assertTrue(checks.ready(210_000))
        checks.failed(210_000)
        assertFalse(checks.ready(220_000))
        assertTrue(checks.ready(230_000))
        checks.complete(230_000, known)
        assertTrue(checks.ready(230_001))
    }

    /** B1329: a clock set back an hour while the app is open stopped the looks for that hour. */
    @Test
    fun aClockSetBackHoldsNoLookUp() {
        val at = 1_800_000_000_000L
        val failed = SyncChecks()
        failed.failed(at)
        assertFalse(failed.ready(at + 9_999))
        assertTrue(failed.ready(at - 3_600_000))
        val done = SyncChecks()
        done.complete(at, mapOf("peer" to "a"))
        assertTrue(done.canProbe(at - 1_000 + 1_000))
        assertFalse(done.canProbe(at - 3_600_000), "a full pass is due")
    }

    /** B1167: a server that says how long to wait is left alone for so long, three minutes at most, and never for less than it would be. */
    @Test
    fun aServerThatSaysHowLongToWaitIsLeftAloneForSoLong() {
        for ((asked, waits) in listOf(60_000L to 60_000L, 1_000L to 10_000L, 3_600_000L to 180_000L, null to 10_000L)) {
            val checks = SyncChecks()
            checks.failed(0, asked)
            assertFalse(checks.ready(waits - 1), "$asked")
            assertTrue(checks.ready(waits), "$asked")
        }
    }
}
