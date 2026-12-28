package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull

/** A file the place has lost, while the lists name it (B1162): whoever has it still sends it again, and nothing else is. */
class LostFileTest {
    private var now = 1_000L

    /** How often the place was asked which files it has. */
    private var asked = 0
    private val store = MemoryStore()
    private val counts = object : SyncStore by store {
        override suspend fun list(folder: String): List<String> {
            if (folder == Sync.BLOBS) asked++
            return store.list(folder)
        }
    }

    private inner class Device(val id: String) {
        val local = MemoryLocal { now++ }
        var state = SyncState(id)
        val list = "devices/$id.json"
        suspend fun sync(place: SyncStore = counts, known: ManifestCache? = null): SyncReport {
            val (s, r) = SyncEngine(place, local, id, id, { now++ }, known).run(state)
            state = s
            return r
        }
        fun blob(deck: String) = "blobs/" + Sha256.hex(local.text("decks/$deck.json")!!)
    }

    private val desk = Device("d1desk")
    private val phone = Device("d2phone")

    private suspend fun settle() = repeat(2) { desk.sync(); phone.sync() }

    private suspend fun twoDecks() {
        desk.local.put("decks/a.json", "a")
        desk.local.put("decks/b.json", "b")
        settle()
    }

    @Test
    fun aFileThePlaceLostIsSentAgainOnceByOneThatHasIt() = runTest {
        twoDecks()
        val whole = store.files.remove(desk.blob("a"))!!
        assertFailsWith<SyncException> { Device("d3new").sync() }
        val lists = store.files.filterKeys { it.startsWith("devices/") }
        assertEquals(1, phone.sync().sent)
        assertEquals(listOf(0, 0), listOf(desk.sync().sent, phone.sync().sent))
        assertContentEquals(whole, store.files[desk.blob("a")])
        assertEquals(lists, store.files.filterKeys { it.startsWith("devices/") }, "it is no edit")
        val tablet = Device("d3new").also { it.sync() }
        assertEquals("a", tablet.local.text("decks/a.json"))
    }

    @Test
    fun twoDevicesThatEachWaitForTheOthersLostFileDoNotBothStop() = runTest {
        twoDecks()
        val apart = MemoryStore().also { it.files += store.files }
        desk.local.put("decks/a.json", "a later")
        phone.local.put("decks/b.json", "b later")
        desk.sync()
        phone.sync(apart)
        store.files[phone.list] = apart.files.getValue(phone.list)
        store.files.remove(desk.blob("a"))
        assertFailsWith<SyncException>("the phone's is not there yet") { desk.sync() }
        phone.sync()
        settle()
        assertEquals("a later" to "b later", phone.local.text("decks/a.json") to desk.local.text("decks/b.json"))
    }

    @Test
    fun aDeckDeletedElsewhereIsNotSentAgain() = runTest {
        twoDecks()
        val lost = desk.blob("a")
        phone.local.items.remove("decks/a.json")
        phone.sync()
        store.files.remove(lost)
        settle()
        assertNull(store.files[lost])
        assertNull(desk.local.text("decks/a.json"))
    }

    @Test
    fun thePlaceIsAskedAsTheAppStartsOnceAnHourAndWhenThePersonAsks() = runTest {
        twoDecks()
        val known = ManifestCache()
        suspend fun asks(later: Long): Int {
            now += later
            asked = 0
            desk.sync(known = known)
            return asked
        }
        assertEquals(listOf(1, 0, 0), listOf(0L, 180_000L, 180_000L).map { asks(it) })
        assertEquals(listOf(1, 0), listOf(3_600_000L, 180_000L).map { asks(it) })
        known.lookAgain()
        assertEquals(1, asks(0))
        assertEquals(1, asks(-86_400_000), "a clock set back is no hour that never ends")
    }
}
