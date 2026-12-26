package com.kaiharimoto.mastertool.core.sync

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals

/** A file a power cut left with nothing in it, or noughts alone, takes nothing away from another device (B1265). */
class HollowFileTest {
    private class Here(val name: String) : SyncLocal {
        val items = LinkedHashMap<String, Pair<String, Long>>()
        var state = SyncState(name)
        var settled = 0
        override suspend fun snapshot() = items.mapValues { (_, v) -> LocalItem.of(v.first.encodeToByteArray(), v.second) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items.remove(path) else items[path] = bytes.decodeToString() to 1L
            return true
        }
        override suspend fun settle() { settled++ }
        fun put(path: String, text: String, at: Long) { items[path] = text to at }
    }

    private var now = 1_000L

    private suspend fun SyncStore.sync(vararg devices: Here) = devices.forEach { d ->
        d.state = SyncEngine(this, d, d.name, d.name, { ++now }).run(d.state).first
    }

    /** An older app has sent the noughts already: the good file goes over them, edited here meanwhile or not. */
    private suspend fun sentAsNoughts(path: String, good: String, edited: String) {
        for (left in listOf("", "\u0000".repeat(20))) for (edit in listOf(false, true)) {
            val store = MemoryStore()
            val desk = Here("desk")
            val phone = Here("phone")
            desk.put(path, good, 10)
            store.sync(desk, phone)
            // What an app that knows nothing of this sends.
            val hash = Sha256.hex(left.encodeToByteArray())
            store.write("${Sync.BLOBS}/$hash", left.encodeToByteArray())
            val old = Manifest("tablet", "Tablet", 5_000, mapOf(path to Version(hash, 5_000, "tablet")))
            store.write("${Sync.DEVICES}/tablet.json", Sync.json.encodeToString(Manifest.serializer(), old).encodeToByteArray())
            if (edit) desk.put(path, edited, 20)
            repeat(3) { store.sync(desk, phone) }
            val stands = if (edit) edited else good
            assertEquals(listOf(stands, stands), listOf(desk, phone).map { it.items[path]?.first }, "$path, ${left.length} noughts, edited: $edit")
        }
    }

    @Test
    fun notesSentAsNoughtsComeBack() = runTest { sentAsNoughts("ai/MEMORY.md", "# Notes\n\n- One\n", "# Notes\n\n- One\n- Two\n") }

    @Test
    fun aPlainFileSentAsNoughtsComesBack() = runTest { sentAsNoughts("duel/lines.txt", "s h1\n", "s h1\ns h2\n") }

    /** A person who clears a file by hand leaves a line break in it, and it is cleared on the other device too. */
    @Test
    fun whatAPersonClearedStaysCleared() = runTest {
        for ((path, held) in listOf("ai/SOUL.md" to "calm\n", "ai/MEMORY.md" to "# Notes\n\n- One\n", "ai/USER.md" to "- One\n")) {
            val store = MemoryStore()
            val desk = Here("desk")
            val phone = Here("phone")
            desk.put(path, held, 10)
            store.sync(desk, phone)
            desk.put(path, "\n", 20)
            repeat(2) { store.sync(desk, phone) }
            assertEquals(listOf("\n", "\n"), listOf(desk, phone).map { it.items[path]?.first }, path)
        }
    }

    /** Over the net each thing that came is written down as it comes; in a folder here some together. */
    @Test
    fun whatCameOverTheNetIsWrittenDownOneByOne() = runTest {
        for (close in listOf(false, true)) {
            val under = MemoryStore()
            val store = object : SyncStore by under { override val near = close }
            val desk = Here("desk")
            repeat(40) { desk.put("ai/decks/$it.md", "- $it\n", 10) }
            store.sync(desk)
            val phone = Here("phone")
            store.sync(phone)
            assertEquals(40, phone.items.size)
            assertEquals(if (close) 3 else 41, phone.settled)
        }
    }
}
