package com.kaiharimoto.neue

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.neue.art.ArtLibrary
import com.kaiharimoto.neue.kit.Ambient
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import java.nio.file.Files
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The HD art sweep at rest (docs/PERFORMANCE.md §2.2g): a first install downloads about 2 GB of originals, and its ticker
 * told the cards about them every 400 ms, a whole-window frame each time, with nobody there (about 320 frames a minute on
 * the Windows soaks, until the sweep finished). Originals arriving at rest change no state the window reads; the first
 * tick after someone is back tells all of them at once.
 */
class ArtTickerRestTest {
    @Test
    fun artArrivingAtRestIsToldWhenSomeoneIsBack() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val art = ArtLibrary(Files.createTempDirectory("art").toFile(), scope)
        val writes = AtomicInteger()
        val watch = Snapshot.registerGlobalWriteObserver { writes.incrementAndGet() }
        try {
            Ambient.input()
            art.start()
            val until = System.currentTimeMillis() + 5_000
            while (!art.ticking && System.currentTimeMillis() < until) Thread.sleep(10)
            Thread.sleep(600)
            // nobody there: three originals arrive, and the window is told nothing
            Ambient.restNow()
            val before = art.version
            writes.set(0)
            repeat(3) { art.arrived(1_000 + it, 2048) }
            Thread.sleep(1_500)
            assertEquals(before, art.version, "the cards were told of art arriving at rest")
            assertEquals(0, writes.get(), "state the window reads was written at rest")
            // someone back: one tick tells all three
            Ambient.input()
            val told = System.currentTimeMillis() + 3_000
            // as the app's global snapshot manager does: a write is seen by snapshotFlow once applied
            while (art.version == before && System.currentTimeMillis() < told) { Snapshot.sendApplyNotifications(); Thread.sleep(20) }
            assertTrue(art.version > before, "the arrivals were never told once someone was back")
        } finally {
            watch.dispose()
            Ambient.input()
            scope.cancel()
        }
    }
}
