package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What a sync with a folder on this computer looks at ahead of its steps. */
class SyncAheadTest {
    /** Pictures of a presentation: no more of them are held at once than a restore holds, and none is asked for twice, large or not. */
    @Test
    fun noMoreIsHeldAheadThanThereIsRoomFor() = runTest {
        val under = MemoryStore()
        val read = ArrayList<String>()
        val ahead = ArrayList<Int>()
        val store = object : SyncStore by under {
            override val near = true
            override suspend fun read(name: String) = under.read(name).also { read += name }
            override suspend fun ahead(files: Map<String, ByteArray>) { ahead += files.values.sumOf { it.size } }
        }
        class Here : SyncLocal {
            val items = LinkedHashMap<String, ByteArray>()
            val coming = ArrayList<Int>()
            override suspend fun snapshot() = items.mapValues { (_, bytes) -> LocalItem.of(bytes, 500) }
            override suspend fun apply(path: String, bytes: ByteArray?): Boolean { items[path] = bytes!!; return true }
            override suspend fun coming(files: Map<String, ByteArray>, versions: Map<String, Version>) {
                assertTrue(files.keys.none { it in items }, "none is in its place yet")
                coming += files.values.sumOf { it.size }
            }
        }
        val mb = 1024 * 1024
        val sizes = listOf(5, 5, 5, 5, 1, 20, 1, 5, 5, 5, 5, 5)
        val desk = Here()
        sizes.forEachIndexed { n, size -> desk.items["present/p/pictures/$n.png"] = ByteArray(size * mb) { n.toByte() } }
        SyncEngine(store, desk, "d1", "Desk", { 1_000 }).run(SyncState("d1"))
        val phone = Here()
        SyncEngine(store, phone, "d2", "Phone", { 1_000 }).run(SyncState("d2"))
        assertEquals(desk.items.keys, phone.items.keys)
        desk.items.forEach { (path, bytes) -> assertContentEquals(bytes, phone.items[path]) }
        assertTrue(ahead.isNotEmpty() && ahead.all { it <= 16 * mb }, "$ahead")
        assertTrue(phone.coming.isNotEmpty() && phone.coming.all { it <= 16 * mb }, "${phone.coming}")
        val blobs = read.filter { it.startsWith("${Sync.BLOBS}/") }
        assertEquals(sizes.size to sizes.size, blobs.toSet().size to blobs.size, "each once")
    }
}
