package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What a cloud's folder leaves beside a device's list, empty or cut short for good (B809). */
class SyncCopiesTest {
    private var now = 1_000L
    private val store = MemoryStore()

    private inner class Device(val id: String) {
        val local = MemoryLocal { now++ }
        var state = SyncState(id)
        var tried = ""
        var said = listOf<String>()

        suspend fun sync(): SyncReport {
            val lists = SyncCopies(store, now, tried) { tried = it }
            try {
                val (s, r) = SyncEngine(lists, local, id, "$id's device", { now++ }).run(state)
                state = s
                return r
            } finally {
                said = lists.firstPassed
            }
        }
    }

    private val desk = Device("d7pvlys5lxtkm")
    private val phone = Device("rs-00000000000b")
    private val copy = "devices/d7pvlys5lxtkm (conflicted copy).json"

    private suspend fun settle() = repeat(2) { desk.sync(); phone.sync() }

    @Test
    fun aBrokenCopyStopsThreeSyncsAndNoMore() = runTest {
        desk.local.put("decks/a.json", "Moss")
        settle()
        val held = store.files.getValue("devices/d7pvlys5lxtkm.json")
        for (broken in listOf(ByteArray(0), held.copyOf(held.size / 2))) {
            store.files[copy] = broken
            desk.local.put("decks/b.json", "Reed ${broken.size}")
            repeat(3) {
                assertTrue("Could not read devices/" in assertFailsWith<SyncException> { desk.sync() }.message.orEmpty())
                assertEquals(emptyList(), desk.said)
            }
            assertEquals(1, desk.sync().sent)
            assertEquals(listOf(copy.removePrefix("devices/")), desk.said)
            desk.sync()
            assertEquals(emptyList(), desk.said, "it is said once")
            // An hour is enough too, for a device that seldom syncs.
            assertFailsWith<SyncException> { phone.sync() }
            now += SyncCopies.WAITS_MS
            phone.sync()
            assertEquals("Reed ${broken.size}", phone.local.text("decks/b.json"))
            assertContentEquals(broken, store.files[copy], "never deleted")
        }
        // Whole at last, it is read as any copy is.
        store.files[copy] = held
        settle()
        assertEquals("", desk.tried)
    }

    @Test
    fun aDevicesOwnBrokenListIsWrittenAnewAndThenItsCopyIsPassedBy() = runTest {
        desk.local.put("decks/a.json", "Moss")
        settle()
        store.files[copy] = "{".encodeToByteArray()
        store.files["devices/d7pvlys5lxtkm.json"] = ByteArray(0)
        repeat(4) {
            now += SyncCopies.WAITS_MS
            assertFailsWith<SyncException>("nothing vouches for what the list held") { phone.sync() }
        }
        desk.local.items.remove("decks/a.json")
        // Its own is whole again from here (B1161), though the copy still stops this sync.
        assertFailsWith<SyncException> { desk.sync() }
        now += SyncCopies.WAITS_MS
        repeat(4) { runCatching { desk.sync() }; runCatching { phone.sync() } }
        settle()
        assertNull(phone.local.text("decks/a.json"), "what was deleted meanwhile stays deleted")
        assertContentEquals("{".encodeToByteArray(), store.files[copy], "never deleted")
    }

    @Test
    fun aListThatIsNobodysCopyStopsEverySync() = runTest {
        settle()
        store.files["devices/notes d00000000000c.json"] = "{".encodeToByteArray()
        repeat(6) {
            now += SyncCopies.WAITS_MS
            assertFailsWith<SyncException> { desk.sync() }
        }
    }
}
