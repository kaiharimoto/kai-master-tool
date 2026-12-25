package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Two made-up devices on one store, the older played by a local that refuses what its build has no place for or cannot read
 * (B198, B199). What it did not place is never agreed, so its absence there is never published as a deletion.
 */
class SyncRefusalTest {
    private var now = 1_000L
    private val clock = { now++ }

    private class CountingStore(private val under: MemoryStore = MemoryStore()) : SyncStore by under {
        val files get() = under.files
        val reads = mutableListOf<String>()
        var writes = 0
        override suspend fun read(name: String): ByteArray? { reads += name; return under.read(name) }
        override suspend fun write(name: String, bytes: ByteArray) { writes++; under.write(name, bytes) }
        fun blobReads() = reads.count { it.startsWith("blobs/") }
        fun manifests() = files.filterKeys { it.startsWith("devices/") }.values.map { Sync.json.decodeFromString(Manifest.serializer(), it.decodeToString()) }
    }

    /** [knows] and [reads] are what its build can do; [asked] is whether the engine is told before it tries. */
    private inner class Device(val id: String, val store: SyncStore, var knows: (String) -> Boolean = { true }, var reads: (String) -> Boolean = { true }, val asked: Boolean = true) {
        val memory = MemoryLocal(clock)
        var state = SyncState(id)
        private fun can(path: String, bytes: ByteArray?) = knows(path) && (bytes == null || reads(bytes.decodeToString()))
        private val local = object : SyncLocal by memory {
            override fun takes(path: String, bytes: ByteArray?) = !asked || can(path, bytes)
            override suspend fun apply(path: String, bytes: ByteArray?) = can(path, bytes) && memory.apply(path, bytes)
        }
        suspend fun sync(): SyncReport {
            val (s, r) = SyncEngine(store, local, id, "$id's device", clock).run(state)
            state = s
            return r
        }
        fun updated() { knows = { true }; reads = { true } }
    }

    private val noSeeds: (String) -> Boolean = { !it.startsWith("seeds/") }
    private val noNew: (String) -> Boolean = { "new:" !in it }

    /** [words] as what is kept at [path]: Prep is a document, which is merged. */
    private fun said(path: String, words: String) = if (path.startsWith("prefs/")) "{\"v\":\"$words\"}" else words

    @Test
    fun aFolderTheOlderDeviceDoesNotKnowIsNeverDeletedAndArrivesOnceItIsUpdated() = runTest {
        for (olderFirst in listOf(true, false)) for (asked in listOf(true, false)) {
            val store = CountingStore()
            val older = Device("older", store, knows = noSeeds, asked = asked)
            val newer = Device("newer", store)
            older.memory.put("decks/a.json", "fox")
            newer.memory.put("seeds/one.json", "new:1")
            newer.memory.put("seeds/two.json", "new:2")
            newer.sync()
            store.reads.clear()
            repeat(3) {
                (if (olderFirst) listOf(older, newer) else listOf(newer, older)).forEach { it.sync() }
                assertEquals("new:1", newer.memory.text("seeds/one.json"))
                assertEquals("new:2", newer.memory.text("seeds/two.json"))
                assertNull(older.memory.text("seeds/one.json"))
                assertTrue(older.state.items.keys.none { it.startsWith("seeds/") }, "never agreed")
                assertTrue(store.manifests().none { m -> m.items.values.any { it.deleted } }, "nothing deleted")
            }
            // Refused by its path it is never downloaded; the newer device's one read is the older's deck.
            if (asked) assertEquals(1, store.blobReads())
            val writes = store.writes
            older.sync()
            newer.sync()
            assertEquals(writes, store.writes, "a settled pair writes nothing")

            newer.memory.put("seeds/one.json", "new:1b")
            newer.sync()
            older.updated()
            older.sync()
            assertEquals("new:1b", older.memory.text("seeds/one.json"))
            assertEquals("new:2", older.memory.text("seeds/two.json"))
            newer.sync()
            assertEquals("new:1b", newer.memory.text("seeds/one.json"))
        }
    }

    @Test
    fun aDeletionInAFolderTheOlderDeviceDoesNotKnowIsNotAgreed() = runTest {
        val store = CountingStore()
        val older = Device("older", store, knows = noSeeds)
        val newer = Device("newer", store)
        newer.memory.put("seeds/one.json", "new:1")
        newer.sync()
        older.sync()
        newer.memory.items.remove("seeds/one.json")
        newer.sync()
        repeat(3) {
            older.sync()
            assertFalse("seeds/one.json" in older.state.items)
        }
        older.updated()
        older.sync()
        newer.memory.put("seeds/one.json", "new:again")
        newer.sync()
        older.sync()
        assertEquals("new:again", older.memory.text("seeds/one.json"))
    }

    /** The build before this one agreed it; the first sync of this one is what would have deleted it. */
    @Test
    fun whatAnEarlierBuildAgreedWithoutPlacingIsNotDeleted() = runTest {
        val store = CountingStore()
        val older = Device("older", store, knows = noSeeds)
        val newer = Device("newer", store)
        newer.memory.put("seeds/one.json", "new:1")
        newer.sync()
        older.state = SyncState("older", newer.state.items)
        older.sync()
        newer.sync()
        assertEquals("new:1", newer.memory.text("seeds/one.json"))
        older.updated()
        older.sync()
        assertEquals("new:1", older.memory.text("seeds/one.json"))
    }

    @Test
    fun aNewItemThatDoesNotReadIsLeftInTheStoreAndNeverDeleted() = runTest {
        for (path in listOf("decks/a.json", "webs/a.json", "prefs/prep.json")) for (olderFirst in listOf(true, false)) for (asked in listOf(true, false)) {
            val store = CountingStore()
            val older = Device("older", store, reads = noNew, asked = asked)
            val newer = Device("newer", store)
            newer.memory.put(path, said(path, "new:1"))
            newer.sync()
            store.reads.clear()
            repeat(3) {
                (if (olderFirst) listOf(older, newer) else listOf(newer, older)).forEach { it.sync() }
                assertEquals(said(path, "new:1"), newer.memory.text(path), path)
                assertNull(older.memory.text(path))
                assertFalse(path in older.state.items)
            }
            // What it costs: that one item downloaded once a sync, and nothing written.
            assertEquals(3, store.blobReads(), path)
            older.updated()
            older.sync()
            assertEquals(said(path, "new:1"), older.memory.text(path))
        }
    }

    @Test
    fun aNewerVersionThatDoesNotReadReplacesNeitherSide() = runTest {
        for (path in listOf("decks/a.json", "webs/a.json", "prefs/prep.json")) for (olderFirst in listOf(true, false)) {
            val store = CountingStore()
            val older = Device("older", store, reads = noNew)
            val newer = Device("newer", store)
            older.memory.put(path, said(path, "old"))
            older.sync()
            newer.sync()
            newer.memory.put(path, said(path, "new:1"))
            newer.sync()
            val agreed = older.state.items.getValue(path)
            repeat(3) { round ->
                // Its own edit, made later, waits too: it would go out over what it cannot read.
                if (round == 1) older.memory.put(path, said(path, "old, edited"))
                (if (olderFirst) listOf(older, newer) else listOf(newer, older)).forEach { it.sync() }
                assertEquals(said(path, "new:1"), newer.memory.text(path), path)
                assertEquals(said(path, if (round == 0) "old" else "old, edited"), older.memory.text(path), path)
                assertEquals(agreed, older.state.items[path], "the agreement it had")
            }
            assertTrue(older.memory.copies.isEmpty() && newer.memory.copies.isEmpty(), "no copy a sync")
            older.updated()
            older.sync()
            newer.sync()
            assertEquals(newer.memory.text(path), older.memory.text(path))
            if (path.startsWith("decks/")) {
                val held = older.memory.items.values.map { it.first.decodeToString() }.toSet()
                assertEquals(setOf("old, edited", "new:1"), held, "a deck keeps both")
            }
        }
    }
}
