package com.kaiharimoto.mastertool.core.crash

import com.kaiharimoto.mastertool.core.operator.Unattended
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The memory guard's journal entries are never counted as crashes (`docs/PERFORMANCE.md` §1). The guard writes "high",
 * "rising" and "restarted" into the crash journal. Read as crashes, they would hide an unclean end and roll a fresh update
 * back to the build with the leak.
 */
class GuardEntriesTest {
    private val session = "2026-12-08 01:00:00"
    private val start = 1_000_000_000L
    private val minute = 60_000L

    private fun guard(atMin: Long, key: String) = CrashEntry(
        kind = CrashEntry.GUARD, at = start + atMin * minute, version = "1.2.19", session = session,
        fingerprint = key, id = CrashFingerprint.of(key).id,
    )

    private val guardOnly = listOf(guard(11, "memory-guard: high"), guard(11, "memory-guard: rising"), guard(22, "memory-guard: restarted"))

    @Test
    fun anUncleanEndIsStillOwedWhenTheRunWroteOnlyGuardEntries() {
        val last = CrashJournal.LastRun(session, closed = false, lines = emptyList())
        // the whole journal would say the run is covered…
        assertFalse(CrashJournal.owesUnclean(last, guardOnly.map { it.session }.toSet()))
        // …its crashes say it is not
        assertTrue(CrashJournal.owesUnclean(last, CrashJournal.crashes(guardOnly).map { it.session }.toSet()))
    }

    @Test
    fun threeGuardEntriesAfterAnUpdateRollNothingBack() {
        // the whole journal would count three "crashes" inside the update's hour…
        assertTrue(Unattended.crashRollback(start, "1.2.19", guardOnly.map { it.at to it.version }))
        // …its crashes are none
        assertFalse(Unattended.crashRollback(start, "1.2.19", CrashJournal.crashes(guardOnly).map { it.at to it.version }))
    }

    @Test
    fun aCrashIsStillACrash() {
        val crash = CrashEntry(kind = CrashEntry.NATIVE, at = start, version = "1.2.19", session = session)
        val unclean = CrashEntry(kind = CrashEntry.UNCLEAN, at = start, version = "1.2.19", session = session)
        val caught = CrashEntry(kind = CrashEntry.CAUGHT, at = start, version = "1.2.19", session = session)
        assertEquals(listOf(crash, unclean, caught), CrashJournal.crashes(guardOnly + listOf(crash, unclean, caught)))
    }
}
