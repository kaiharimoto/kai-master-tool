package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.test.runTest
import kotlin.coroutines.CoroutineContext
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A conversation's saves land in order, the newest last (1.0.92). */
class LatestWritesTest {
    /** What it is handed first waits for [held]; all else runs at once. */
    private class HeldOnce(private val held: CompletableDeferred<Unit>) : CoroutineDispatcher() {
        private var first = true

        override fun dispatch(context: CoroutineContext, block: Runnable) {
            if (first) held.invokeOnCompletion { block.run() } else block.run()
            first = false
        }
    }

    @Test
    fun onlyTheNewestWaitingSaveIsWritten() = runTest {
        val written = mutableListOf<Pair<String, Int?>>()
        val saves = LatestWrites<String, Int?>(this, EmptyCoroutineContext) { k, v -> written += k to v }
        saves.put("a", 1)
        saves.put("a", 2)
        saves.put("b", 1)
        saves.put("a", 3)
        assertTrue(saves.has("a"))
        assertEquals(3, saves.pending("a"))
        saves.settle()
        assertEquals(listOf<Pair<String, Int?>>("b" to 1, "a" to 3), written)
        assertFalse(saves.has("a"))
    }

    @Test
    fun aSaveMadeWhileOneIsWritingLandsAfterIt() = runTest {
        val written = mutableListOf<Int?>()
        var seen: Int? = null
        lateinit var saves: LatestWrites<String, Int?>
        saves = LatestWrites(this, EmptyCoroutineContext) { _, v ->
            // While 1 is on its way, 2 then 3 are saved: 3 must be the last on disk, 2 never written.
            if (v == 1) {
                seen = saves.pending("a")
                saves.put("a", 2)
                saves.put("a", 3)
            }
            written += v
        }
        saves.put("a", 1)
        saves.settle()
        assertEquals(listOf<Int?>(1, 3), written)
        assertEquals(1, seen, "the save on its way is the pending one")
    }

    @Test
    fun howEachSaveWentIsToldAndTheNextIsStillWritten() = runTest {
        val told = mutableListOf<Pair<String, String?>>()
        val written = mutableListOf<Int?>()
        val saves = LatestWrites<String, Int?>(this, EmptyCoroutineContext, wrote = { k, _, why -> told += k to why?.message }) { _, v ->
            if (v == 1) error("full")
            written += v
        }
        saves.put("a", 1)
        saves.put("b", 2)
        saves.settle()
        assertEquals(listOf("a" to "full", "b" to null), told)
        assertEquals(listOf<Int?>(2), written)
    }

    @Test
    fun aDeletionIsAValueAndADropForgets() = runTest {
        val written = mutableListOf<Pair<String, Int?>>()
        val saves = LatestWrites<String, Int?>(this, EmptyCoroutineContext) { k, v -> written += k to v }
        saves.put("a", 1)
        saves.put("a", null)
        assertTrue(saves.has("a"))
        assertNull(saves.pending("a"))
        saves.put("b", 5)
        saves.drop("b")
        saves.settle()
        assertEquals(listOf<Pair<String, Int?>>("a" to null), written)
    }

    /** B478: the app that closes holds the thread the worker is on, and the newest of each is written all the same, once. */
    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun whatWaitsIsWrittenWithoutItsOwnThread() = runTest {
        val written = mutableListOf<Pair<String, Int?>>()
        val held = CompletableDeferred<Unit>()
        val saves = LatestWrites<String, Int?>(this, EmptyCoroutineContext) { k, v -> written += k to v }
        val off = CoroutineScope(coroutineContext)
        saves.put("a", 1)
        saves.put("a", 2)
        saves.put("b", 1)
        saves.flush(off).join()
        assertEquals(listOf<Pair<String, Int?>>("a" to 2, "b" to 1), written)
        saves.settle()
        assertEquals(2, written.size, "the worker finds nothing left")
        // One the worker had in its hand is written by the flush, and not once more, older, after it.
        val slow = LatestWrites<String, Int?>(this, HeldOnce(held)) { k, v -> written += k to v }
        written.clear()
        slow.put("a", 3)
        testScheduler.runCurrent()
        slow.put("a", 4)
        slow.put("b", 5)
        val done = slow.flush(off)
        testScheduler.runCurrent()
        assertEquals(listOf<Pair<String, Int?>>("a" to 4, "b" to 5), written)
        held.complete(Unit)
        done.join()
        slow.settle()
        assertEquals(listOf<Pair<String, Int?>>("a" to 4, "b" to 5), written, "never an older one after it")
        slow.put("a", 6)
        slow.settle()
        assertEquals("a" to 6 as Int?, written.last(), "and one put after is written")
    }

    /** What the closing's own write could not keep is told where it failed, and the worker's older one, passed by, is not called kept. */
    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun aSaveThatFailsAsTheAppClosesIsToldThereAndOnePassedByIsNot() = runTest {
        val told = mutableListOf<Pair<String, String?>>()
        val lost = mutableListOf<String?>()
        val held = CompletableDeferred<Unit>()
        val saves = LatestWrites<String, Int?>(this, HeldOnce(held), { k, _, why -> told += k to why?.message }, { lost += it.message }) { _, v ->
            if (v == 2) error("full")
        }
        saves.put("a", 1)
        testScheduler.runCurrent()
        saves.put("a", 2)
        saves.put("b", 3)
        saves.flush(CoroutineScope(coroutineContext)).join()
        assertEquals(listOf<String?>("full"), lost)
        held.complete(Unit)
        saves.settle()
        assertEquals(emptyList(), told, "the older one was neither written nor refused")
        saves.put("a", 4)
        saves.settle()
        assertEquals(listOf<Pair<String, String?>>("a" to null), told)
    }

    @Test
    fun aFailedWriteDoesNotStopTheRest() = runTest {
        val written = mutableListOf<String>()
        val saves = LatestWrites<String, Int>(this, EmptyCoroutineContext) { k, _ ->
            if (k == "bad") error("disk full")
            written += k
        }
        saves.put("bad", 1)
        saves.put("good", 2)
        saves.settle()
        assertEquals(listOf("good"), written)
    }
}
