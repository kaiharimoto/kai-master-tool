package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.files.inItsPlace
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The app closed on the window's thread while an older write of the same document is on its way to the disk: the write goes to its
 * end by itself, and what was changed since is written behind it. Neither waits for the thread that the close holds.
 */
class ClosingBehindAWriteTest {
    private fun on(window: CoroutineDispatcher, settings: CoroutineDispatcher = Dispatchers.IO, test: suspend (NeueHolders) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + window)
        try {
            val h = TestHolders.make(scope, settings = settings)
            withContext(window) { test(h) }
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun anEventChangedBehindASlowWriteIsKept() {
        val disk = Executors.newSingleThreadExecutor()
        val slow = CountDownLatch(1)
        try {
            on(Dispatchers.Main, settings = disk.asCoroutineDispatcher()) { h ->
                h.prep.read()
                delay(100)
                disk.execute { slow.await() }
                h.prep.putEvent(PrepEvent("e1", "Lantern Cup", "2027-02-06"))
                // On its way, and waiting for the disk.
                delay(100)
                h.prep.putEvent(PrepEvent("e1", "Lantern Open", "2027-02-06"))
                thread { Thread.sleep(200); slow.countDown() }
                val begun = System.nanoTime()
                h.closing(limitMs = 3_000)
                val took = (System.nanoTime() - begun) / 1_000_000
                assertEquals("Lantern Open", h.deps.preferencesRepository.loadPrep().events.single().name)
                assertTrue(took < 2_000, "it waited for the thread it holds itself: $took ms")
            }
        } finally {
            slow.countDown()
            disk.shutdown()
        }
    }

    @Test
    fun aDuelMovedOnBehindASlowWriteIsKept() = on(Dispatchers.Main) { h ->
        val current = File(Platform.dataDir, "duel/${Duels.CURRENT}")
        h.duel.start(DuelHeader("behind", 3, List(2) { SeatSetup("Seat $it", List(40) { 14558127 }) }))
        var held = false
        WholeFiles.place = { from, to ->
            if (to.name == Duels.CURRENT && !held) { held = true; Thread.sleep(500) }
            inItsPlace(from, to)
        }
        try {
            // The first write waits 300 ms, and then for the disk.
            delay(450)
            assertTrue(held, "the first write is on its way")
            h.duel.act(listOf(DuelAction.Chat(0, "the last word")))
            val begun = System.nanoTime()
            h.closing(limitMs = 4_000)
            val took = (System.nanoTime() - begun) / 1_000_000
            assertTrue("the last word" in current.readText(), "after $took ms")
            assertTrue(took < 1_800, "it waited for the thread it holds itself: $took ms")
        } finally {
            WholeFiles.place = { from, to -> inItsPlace(from, to) }
        }
    }
}
