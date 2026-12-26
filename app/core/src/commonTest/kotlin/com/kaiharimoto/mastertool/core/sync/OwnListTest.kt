package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** A device's list cut off as it was written (B1161): the device it is of writes it anew, and every other waits for that and says so. */
class OwnListTest {
    private var now = 1_000L

    private inner class Device(val id: String, val name: String, val store: MemoryStore) {
        val local = MemoryLocal { now++ }
        var state = SyncState(id)
        val list = "devices/$id.json"

        suspend fun sync() {
            state = SyncEngine(store, local, id, name, { now++ }).run(state).first
        }

        fun decks() = local.items.keys.associate { it to local.text(it) }
    }

    private class Pair(val desk: Device, val phone: Device, val store: MemoryStore) {
        suspend fun settle() = repeat(2) { desk.sync(); phone.sync() }
    }

    private suspend fun pair(vararg decks: String): Pair {
        val store = MemoryStore()
        val p = Pair(Device("d1desk", "Desk", store), Device("d2phone", "Rowan's “phone”", store), store)
        for (d in decks) p.desk.local.put("decks/$d.json", d)
        p.settle()
        return p
    }

    /** Each way a list may be left: cut anywhere, and cut so that it still reads as something. */
    private fun cuts(whole: ByteArray): List<ByteArray> {
        val list = Sync.json.decodeFromString(Manifest.serializer(), whole.decodeToString())
        val some = list.copy(items = list.items.entries.take(1).associate { it.toPair() })
        return listOf(0, 1, whole.size / 4, whole.size / 2, whole.size - 1).map { whole.copyOf(it) } +
            listOf("{}", """{"device":"${list.device}"}""", Sync.json.encodeToString(Manifest.serializer(), some)).map { it.encodeToByteArray() }
    }

    @Test
    fun aDeviceWhoseOwnListWasCutOffWritesItAnewAsTheDeviceItWas() = runTest {
        for (n in 0..7) {
            val p = pair("a", "b", "c", "e")
            val untouched = p.desk.state.items["decks/c.json"]
            // Meanwhile one is deleted on each device, one changed, and one made.
            p.phone.local.items.remove("decks/b.json")
            p.phone.sync()
            p.desk.local.put("decks/a.json", "a later")
            p.desk.local.put("decks/d.json", "d")
            p.desk.local.items.remove("decks/e.json")
            p.store.files[p.desk.list] = cuts(p.store.files.getValue(p.desk.list))[n]
            p.desk.sync()
            assertEquals(untouched, p.desk.state.items["decks/c.json"], "cut $n: what nobody touched is no edit")
            p.settle()
            val want = mapOf("decks/a.json" to "a later", "decks/c.json" to "c", "decks/d.json" to "d")
            assertEquals(want, p.desk.decks(), "cut $n")
            assertEquals(want, p.phone.decks(), "cut $n")
            assertEquals(setOf(p.desk.list, p.phone.list), p.store.files.keys.filter { it.startsWith("devices/") }.toSet())
        }
    }

    @Test
    fun whatADeviceAgreedAndItsListLacksIsNotBroughtBack() = runTest {
        val p = pair("a")
        p.desk.local.items.remove("decks/a.json")
        p.desk.sync()
        // The deletion is told by no history, as an app of before wrote it.
        p.desk.state = p.desk.state.copy(items = p.desk.state.items.mapValues { it.value.copy(guide = null) })
        p.store.files[p.desk.list] = """{"device":"d1desk"}""".encodeToByteArray()
        p.settle()
        assertEquals(emptyMap(), p.desk.decks())
        assertEquals(emptyMap(), p.phone.decks())
    }

    @Test
    fun anothersListThatWasCutOffStopsASyncUntilThatDeviceSyncs() = runTest {
        for (n in 0..3) {
            val p = pair("a")
            p.store.files[p.phone.list] = cuts(p.store.files.getValue(p.phone.list))[n]
            p.desk.local.put("decks/b.json", "b")
            repeat(5) {
                val why = assertFailsWith<SyncException> { p.desk.sync() }.message.orEmpty()
                assertTrue(p.phone.list in why, why)
                assertEquals(n > 1, "the list of “Rowan's “phone””" in why, why)
            }
            p.phone.sync()
            p.settle()
            assertEquals(setOf("decks/a.json", "decks/b.json"), p.phone.decks().keys)
        }
    }

    @Test
    fun twoDevicesWhoseListsAreBothCutOffAreNotKeptWaitingForEachOther() = runTest {
        for (first in 0..1) {
            val p = pair("a")
            val both = listOf(p.desk, p.phone).let { if (first == 0) it else it.reversed() }
            for (d in both) p.store.files[d.list] = p.store.files.getValue(d.list).let { it.copyOf(it.size / 2) }
            p.desk.local.put("decks/b.json", "b")
            assertFailsWith<SyncException>("the other's is not whole") { both[0].sync() }
            Sync.json.decodeFromString(Manifest.serializer(), p.store.files.getValue(both[0].list).decodeToString())
            both[1].sync()
            p.settle()
            assertEquals(setOf("decks/a.json", "decks/b.json"), p.phone.decks().keys)
        }
    }

    @Test
    fun aLaterVersionsListOfItsOwnIsNeverWrittenOver() = runTest {
        val p = pair("a")
        for (later in listOf("""{"format":2,"device":"x","items":[]}""", """{"format":2,"device":"x","items":{}}""")) {
            p.store.files[p.desk.list] = later.encodeToByteArray()
            assertFailsWith<SyncException> { p.desk.sync() }
            assertContentEquals(later.encodeToByteArray(), p.store.files[p.desk.list])
        }
    }
}
