package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.Version
import kotlinx.coroutines.runBlocking
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What came in a sync that ended early is agreed all the same (B551), for the place and the library it came from alone. */
class SyncTakenTest {
    private val dir = Files.createTempDirectory("sync").toFile()
    private val came = Version("a".repeat(64), 20, "tablet")
    private var aside = listOf<String>()
    private var mark: String? = null
    private val library = object : SyncMemory.Library {
        override suspend fun mark() = mark
        override suspend fun mark(next: String) { mark = next }
    }
    private fun memory() = SyncMemory(dir, library) { aside }

    @Test
    fun whatCameBeforeASyncWasCutOffIsAgreedByTheNext() = runBlocking {
        val first = memory()
        // Nothing was ever agreed with this place: it is met afresh, whatever came.
        first.read("here") { "desk" }
        first.took("ai/MEMORY.md", came)
        assertTrue(memory().read("here") { "desk" }.items.isEmpty())
        first.write(SyncState("desk", mapOf("ai/MEMORY.md" to Version("b".repeat(64), 10, "desk"))), "here")
        val cut = memory()
        cut.read("here") { "desk" }
        cut.took("ai/MEMORY.md", came)
        cut.took("decks/a.json", came)
        // Cut off in the middle of a line.
        File(dir, "taken.jsonl").appendText("\n{\"device\":\"desk\",\"items\":{\"decks/b")
        assertEquals(mapOf("ai/MEMORY.md" to came, "decks/a.json" to came), memory().read("here") { "desk" }.items)
        // Another place, or another library, agreed none of it.
        assertTrue(memory().read("there") { "desk" }.items.isEmpty())
        aside = listOf("kai_master_tool.db.damaged-1")
        assertTrue(memory().read("here") { "desk" }.items.isEmpty())
        aside = emptyList()
        val own = mark
        mark = "another"
        assertTrue(memory().read("here") { "desk" }.items.isEmpty())
        mark = own
        // Ended once more, with the library marked and the state not written: twice, as on a full disk.
        val inTheWay = File(dir, ".state.json.tmp")
        assertTrue(inTheWay.mkdir())
        repeat(2) {
            val ended = memory()
            val state = ended.read("here") { "desk" }
            assertTrue(runCatching { ended.write(state, "here") }.isFailure)
            assertEquals(mapOf("ai/MEMORY.md" to came, "decks/a.json" to came), memory().read("here") { "desk" }.items)
        }
        assertTrue(inTheWay.delete())
        // A sync that ends writes it all down, and the lines go.
        val lines = File(dir, "taken.jsonl").readText()
        val next = memory()
        next.write(next.read("here") { "desk" }, "here")
        assertFalse(File(dir, "taken.jsonl").exists())
        assertEquals(came, memory().read("here") { "desk" }.items["decks/a.json"])
        // Lines left of an agreement since replaced are no word on this one.
        File(dir, "taken.jsonl").writeText(lines.replace("aaaa", "cccc"))
        assertEquals(came, memory().read("here") { "desk" }.items["decks/a.json"])
    }
}
