package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.neue.platform.DamagedDatabase
import kotlinx.coroutines.runBlocking
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** A device whose library was set aside as damaged (B519) joins its sync again as a new one would, and deletes nothing. */
class SyncAfterDamageTest {
    private class Store : SyncStore {
        override val label = "Test"
        val data = mutableMapOf<String, ByteArray>()
        override suspend fun list(folder: String) = data.keys.filter { it.startsWith("$folder/") }.map { it.substringAfter('/') }
        override suspend fun read(name: String) = data[name]?.copyOf()
        override suspend fun write(name: String, bytes: ByteArray) { data[name] = bytes.copyOf() }
        override suspend fun delete(name: String) { data.remove(name) }
    }

    /** A device: its decks stand for its database, and what it agreed is kept by the app's own [SyncMemory] in files. */
    private class Device(folder: File, private val id: String) : SyncLocal {
        val database = File(folder, "library.db").apply { parentFile.mkdirs(); writeText("decks") }
        val sync = File(folder, "sync")
        val decks = mutableMapOf<String, String>()

        /** The mark in its library, lost and put back with the decks. */
        var mark: String? = null
        private val library = object : SyncMemory.Library {
            override suspend fun mark() = mark
            override suspend fun mark(next: String) { mark = next }
        }
        var clock = 1_000L

        /** What befalls the device once a sync has read its decks. */
        var midway: () -> Unit = {}
        private fun aside() = database.parentFile.list().orEmpty().filter { ".damaged-" in it }.sorted()

        /** One sync, the app opened anew for it. */
        suspend fun sync(store: Store) {
            val memory = SyncMemory(sync, library, aside = ::aside)
            val (next, _) = SyncEngine(store, this, id, id, { ++clock }).run(memory.read(PLACE) { id })
            if (memory.onDisk?.copy(lastSync = 0) != next.copy(lastSync = 0) || !memory.settled(PLACE)) memory.write(next, PLACE)
        }

        /** The database found damaged: set aside by the app's own hand, and an empty one in its place. */
        fun damaged(stamp: String) {
            assertNotNull(DamagedDatabase.setAside(database, stamp))
            database.writeText("empty")
            lost()
        }

        /** Its library gone, by whatever hand, and nothing left beside it to say so. */
        fun lost() {
            decks.clear()
            mark = null
        }

        override suspend fun snapshot(): Map<String, LocalItem> =
            decks.entries.associate { (path, deck) -> path to LocalItem.of(deck.encodeToByteArray(), clock) }.also { midway() }

        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) decks.remove(path) else decks[path] = bytes.decodeToString()
            return true
        }
    }

    private val store = Store()
    private val root = Files.createTempDirectory("sync-damage").toFile()
    private val a = Device(File(root, "a"), "tablet")
    private val b = Device(File(root, "b"), "desk")
    private val everything = mapOf("decks/one.json" to "Lantern Parade", "decks/two.json" to "Marsh Choir", "decks/three.json" to "Reed Boat")

    private fun agreed() = runBlocking {
        a.decks += everything
        a.sync(store)
        b.sync(store)
        a.sync(store)
        assertEquals(everything, b.decks)
    }

    @Test
    fun theOtherDeviceKeepsEveryDeckAndThisOneGetsThemBack() = runBlocking {
        agreed()
        a.damaged("20261223-180000")
        a.sync(store)
        b.sync(store)
        assertEquals(everything, b.decks, "nothing is deleted there")
        assertEquals(everything, a.decks, "and it is all back here")
        // It is a device like any other again: what it deletes by hand is deleted.
        a.decks.remove("decks/one.json")
        a.sync(store)
        b.sync(store)
        assertEquals(everything - "decks/one.json", b.decks)
        // And once more, the first one still lying there.
        a.damaged("20261224-090000")
        a.sync(store)
        b.sync(store)
        assertEquals(everything - "decks/one.json", b.decks)
    }

    @Test
    fun anOlderBackupPutBackFirstDeletesNothingEither() = runBlocking {
        agreed()
        a.damaged("20261223-180000")
        a.decks["decks/one.json"] = "Lantern Parade"
        a.sync(store)
        b.sync(store)
        assertEquals(everything, b.decks)
        assertEquals(everything, a.decks)
    }

    @Test
    fun aSyncCutShortBeforeItsPlaceWasWrittenMeetsItAfresh() = runBlocking {
        agreed()
        a.damaged("20261223-180000")
        // The state written, its place not: what `SyncMemory.write` leaves when the app is ended in it.
        File(a.sync, "place.txt").writeText("")
        a.sync(store)
        b.sync(store)
        assertEquals(everything, b.decks)
        assertTrue(File(a.sync, "aside.txt").readText().contains("20261223-180000"))
    }

    @Test
    fun aLibraryFoundDamagedInTheMiddleOfASyncIsMetAfreshByTheNext() = runBlocking {
        agreed()
        a.midway = { a.midway = {}; a.damaged("20261223-180000") }
        a.sync(store)
        a.sync(store)
        b.sync(store)
        assertEquals(everything, b.decks, "what that sync agreed was the damaged library's")
        assertEquals(everything, a.decks)
    }

    /** B183: the database deleted, or a folder copied without it, is told by nothing but the mark it had. */
    @Test
    fun aLibraryThatIsSimplyGoneDeletesNothingAnywhere() = runBlocking {
        agreed()
        a.lost()
        a.sync(store)
        b.sync(store)
        assertEquals(everything, b.decks, "nothing is deleted there")
        assertEquals(everything, a.decks, "and it is all back here")
        a.decks.remove("decks/one.json")
        a.sync(store)
        b.sync(store)
        assertEquals(everything - "decks/one.json", b.decks, "what is deleted by hand is, from then on")
    }

    @Test
    fun anOlderCopyOfTheLibraryPutInItsPlaceDeletesNothingAnywhere() = runBlocking {
        agreed()
        val (older, mark) = a.decks.toMap() to a.mark
        a.decks["decks/four.json"] = "Tin Orchard"
        a.sync(store)
        b.sync(store)
        a.lost()
        a.decks += older
        a.mark = mark
        a.sync(store)
        b.sync(store)
        assertEquals(everything + ("decks/four.json" to "Tin Orchard"), b.decks)
        assertEquals(b.decks, a.decks)
    }

    @Test
    fun aLibraryGoneInTheMiddleOfASyncIsNotGivenItsMark() = runBlocking {
        agreed()
        goneMidway()
    }

    /** The first sync after the update, which found no mark: one that is not there is no mark to go by. */
    @Test
    fun norIsOneGoneInTheMiddleOfTheFirstSyncThatMarks() = runBlocking {
        agreed()
        File(a.sync, "library.txt").delete()
        a.mark = null
        goneMidway()
    }

    private suspend fun goneMidway() {
        a.decks["decks/four.json"] = "Tin Orchard"
        a.midway = { a.midway = {}; a.lost() }
        a.sync(store)
        a.sync(store)
        b.sync(store)
        assertEquals(everything + ("decks/four.json" to "Tin Orchard"), b.decks)
        assertEquals(b.decks, a.decks)
    }

    /** What an app before the mark agreed holds as it did, so an update brings no deleted deck back; it is marked at once. */
    @Test
    fun whatWasAgreedBeforeThereWasAMarkStillHolds() = runBlocking {
        agreed()
        File(a.sync, "library.txt").delete()
        a.mark = null
        a.decks.remove("decks/one.json")
        a.sync(store)
        b.sync(store)
        assertEquals(everything - "decks/one.json", b.decks)
        File(b.sync, "library.txt").delete()
        b.mark = null
        b.sync(store)
        assertEquals(File(b.sync, "library.txt").readText(), assertNotNull(b.mark), "though nothing was new")
    }

    /** An empty mark is the Rust app's word for a library put back, whose place is to be met afresh (`meet_afresh`). */
    @Test
    fun aLibraryTheRustAppPutBackIsMetAfresh() = runBlocking {
        for (file in listOf(true, false)) {
            a.decks += everything
            a.sync(store)
            b.sync(store)
            if (!file) File(a.sync, "library.txt").delete()
            a.lost()
            a.mark = ""
            a.sync(store)
            b.sync(store)
            assertEquals(everything, b.decks, "with the file: $file")
            assertEquals(everything, a.decks)
        }
    }

    private companion object {
        const val PLACE = "folder:made-up"
    }
}
