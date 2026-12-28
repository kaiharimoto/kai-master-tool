package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/**
 * In a folder of this computer decks are put in the library before their turn. A sync that ends at a file the place has lost, before the
 * turn of any deck, has them here all the same: changed again where they came from, no copy of the older is kept beside the newer.
 */
class PlacedAheadTest {
    private val place = Files.createTempDirectory("place").toFile()

    /** The other device: a deck of each of three names, and Ai's notes. */
    private inner class Desk : SyncLocal {
        val items = LinkedHashMap<String, ByteArray>()
        private var state = SyncState("d-desk")
        private var at = 1_000L

        fun has(to: String, notes: String) {
            listOf("a", "b", "c").forEach { items[SyncedDeck.path(it)] = SyncedDeck("$it $to", main = List(to.length) { 1 }).bytes() }
            items["ai/MEMORY.md"] = notes.encodeToByteArray()
            at += 1_000
        }

        override suspend fun snapshot() = items.mapValues { (_, bytes) -> LocalItem.of(bytes, at) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean { if (bytes == null) items.remove(path) else items[path] = bytes; return true }
        suspend fun sync() { state = SyncEngine(FileFolderStore(place), this, "d-desk", "Desk", { at }).run(state).first }
    }

    /** A half-written file left there is nobody's after a day, by the name it has now or had before; another program's is never touched. */
    @Test
    fun whatASyncLeftHalfWrittenIsTakenAwayAfterADay() = runBlocking {
        val blobs = File(place, "NeueMasterTool/blobs").apply { mkdirs() }
        fun left(name: String, days: Int) = File(blobs, name).apply { writeText("half"); setLastModified(System.currentTimeMillis() - days * 86_400_000L - 3_600_000L) }
        val hash = "0123456789abcdef".repeat(4)
        val stay = listOf(left(".$hash.1a2b3c4d.ahead.tmp", 0), left(".d-desk.json.tmp", 0), left(".syncthing.d-desk.json.tmp", 1), left(".notes.tmp", 1))
        listOf(".a.1a2b3c4d.ahead.tmp", ".d-phone.json.tmp", ".$hash.tmp").forEach { left(it, 1) }
        File(blobs, hash).writeText("whole")
        assertEquals(listOf(hash), FileFolderStore(place).list("blobs"))
        assertEquals((stay.map { it.name } + hash).toSet(), blobs.list()!!.toSet())
    }

    @Test
    fun aDeckPutInPlaceBeforeItsTurnIsNotTakenForAnEditMadeHere() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        File(Platform.dataDir, "sync").deleteRecursively()
        val h = TestHolders.make(scope, cards = emptyList())
        try {
            withContext(Dispatchers.Main) { h.prep.load(); h.neue.start() }
            until { h.neue.ready && h.webs.loaded && h.prep.loaded }
            withContext(Dispatchers.Main) { h.sync.update { SyncPrefs(service = SyncPrefs.FOLDER, folder = place.path, deviceName = "Phone", auto = false) } }
            val desk = Desk()
            desk.has("one", "- One.\n")
            desk.sync()
            assertNull(h.syncs())
            desk.sync()
            desk.has("second", "- Two.\n")
            desk.sync()
            val lost = File(place, "NeueMasterTool/${Sync.BLOBS}/${LocalItem.of("- Two.\n".encodeToByteArray(), 0).hash}")
            check(lost.delete()) { "$lost" }
            assertNotNull(h.syncs(), "it stops at the file that is gone")
            assertEquals(listOf("a second", "b second", "c second"), h.decks(), "and has the decks")
            desk.has("third time", "- Three.\n")
            desk.sync()
            assertNull(h.syncs())
            assertEquals(listOf("a third time", "b third time", "c third time"), h.decks())
        } finally {
            scope.cancel()
            place.deleteRecursively()
            File(Platform.dataDir, "sync").deleteRecursively()
        }
    }

    private suspend fun NeueHolders.decks() = deps.deckRepository.all().map { it.entry.name }.filter { it.first() in "abc" }.sorted()

    /** One sync to its end, and what went wrong with it. */
    private suspend fun NeueHolders.syncs(): String? {
        val before = sync.last
        val began = sync.problem
        withContext(Dispatchers.Main) { sync.syncNow() }
        withTimeout(5_000) { while (!sync.running && sync.last === before && sync.problem == began) delay(1) }
        until { !sync.running && (sync.last !== before || sync.problem != null) }
        return sync.problem
    }

    private suspend fun until(done: () -> Boolean) = withTimeout(60_000) { while (!done()) delay(5) }
}
