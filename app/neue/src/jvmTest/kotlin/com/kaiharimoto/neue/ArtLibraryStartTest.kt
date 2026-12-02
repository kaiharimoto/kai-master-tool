package com.kaiharimoto.neue

import com.kaiharimoto.neue.art.ArtLibrary
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The art library started by several windows over one set of holders (2026-12, the review of the activity leak): the APK's
 * activities each start it, and the one ending can stop it after the next started. One scan and one ticker however many
 * start it; the sweep runs while any window holds it, and stops only when none does.
 */
class ArtLibraryStartTest {
    @Test
    fun oneTickerAndTheSweepRunsWhileAnyWindowHoldsIt() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val art = ArtLibrary(Files.createTempDirectory("art").toFile(), scope)
            art.start()
            art.catalogue(emptyList())
            assertTrue(art.ticking, "the first start scans and ticks")
            assertTrue(art.sweeping, "the catalogue starts the sweep")
            // The next activity starts before the last one's dispose: still one ticker, and the late stop leaves the sweep.
            art.start()
            assertEquals(2, art.holding)
            art.stop()
            assertEquals(1, art.holding)
            assertTrue(art.sweeping, "a late stop from the window that ended stopped the newer window's sweep")
            assertTrue(art.ticking)
            // The last window goes: the sweep stops; a new window brings it back without a new catalogue.
            art.stop()
            assertFalse(art.sweeping, "no window holds it, and the sweep ran on")
            art.start()
            assertTrue(art.sweeping, "a window started over a catalogued pool, and nothing started the sweep")
            assertEquals(1, art.holding)
        } finally {
            scope.cancel()
        }
    }
}
