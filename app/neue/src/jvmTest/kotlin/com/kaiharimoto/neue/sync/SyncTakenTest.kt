package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncTaken
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.mastertool.core.sync.Was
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
    fun whatCameBeforeASyncWasCutOffIsAgreedByTheNext() = runBlocking<Unit> {
        val first = memory()
        // Nothing was ever agreed with this place: it is met afresh, whatever came.
        first.read("here") { "desk" }
        first.took(mapOf("ai/MEMORY.md" to came))
        assertTrue(memory().read("here") { "desk" }.items.isEmpty())
        first.write(SyncState("desk", mapOf("ai/MEMORY.md" to Version("b".repeat(64), 10, "desk"))), "here")
        val cut = memory()
        cut.read("here") { "desk" }
        cut.took(mapOf("ai/MEMORY.md" to came))
        cut.took(mapOf("decks/a.json" to came))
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

    /** B907: what is about to go is written down first, and where that cannot be it does not go. */
    @Test
    fun whatIsAboutToGoIsWrittenDownFirst() = runBlocking<Unit> {
        memory().let { it.read("here") { "desk" }; it.write(SyncState("desk", mapOf("decks/a.json" to came)), "here") }
        val gone = Version("", 30, "phone", deleted = true)
        val cut = memory()
        cut.read("here") { "desk" }
        cut.deletes("decks/a.json", gone, null)
        assertEquals(gone, memory().read("here") { "desk" }.items["decks/a.json"])
        // The last word is what is here, though it be the older: met while the list with the newer edit was away.
        val older = gone.copy(at = 25)
        cut.took(mapOf("decks/a.json" to came.copy(at = 40)))
        cut.deletes("decks/a.json", older, null)
        assertEquals(older, memory().read("here") { "desk" }.items["decks/a.json"])
        val taken = File(dir, "taken.jsonl")
        assertTrue(taken.delete() && taken.mkdir())
        assertTrue(runCatching { cut.deletes("decks/a.json", gone, null) }.exceptionOrNull() is SyncException)
    }

    /** B1285: what was about to go is known by its sum and its time, however often it is said, and through the mark that is given it. */
    @Test
    fun whatIsHereStillAsItWasWasNotDeleted() = runBlocking<Unit> {
        memory().let { it.read("here") { "desk" }; it.write(SyncState("desk", mapOf("decks/a.json" to came)), "here") }
        val was = Was("a".repeat(64), 12)
        val inTheWay = File(dir, ".state.json.tmp")
        repeat(3) { round ->
            val cut = memory()
            val state = cut.read("here") { "desk" }
            cut.deletes("decks/a.json", Version("", 30L + round, "phone", deleted = true), was)
            // The library is marked and the state not written: the lines are carried over whole.
            assertTrue(inTheWay.mkdir())
            assertTrue(runCatching { cut.write(state, "here") }.isFailure)
            assertTrue(inTheWay.delete())
            val next = memory()
            val said = next.read("here") { "desk" }.items
            assertTrue(said.getValue("decks/a.json").deleted)
            fun stands(hash: String, at: Long) = SyncTaken.stands(said, next.undone, mapOf("decks/a.json" to LocalItem(hash, at) { ByteArray(0) }))
            assertEquals(came, stands(was.hash, was.at)["decks/a.json"])
            assertEquals(said, stands(was.hash, was.at + 1), "put back since")
            assertEquals(said, stands("b".repeat(64), was.at), "another")
            assertEquals(said, SyncTaken.stands(said, next.undone, emptyMap()), "gone")
        }
        // An app of before reads the line, and passes over what it does not know.
        val line = File(dir, "taken.jsonl").readLines().last { it.isNotBlank() }
        assertTrue("\"was\"" in line && Sync.json.decodeFromString(SyncState.serializer(), line).items.getValue("decks/a.json").deleted)
    }

    /** B1285: as the app opens, what was about to go and is not there did go: put back after that, just as it was, it stays. */
    @Test
    fun whatIsGoneAsTheAppOpensWasDeletedAndWhatIsPutBackAfterStays() = runBlocking<Unit> {
        val paths = listOf("webs/a.json", "webs/b.json")
        memory().let { it.read("here") { "desk" }; it.write(SyncState("desk", paths.associateWith { came }, lastSync = 5), "here") }
        val was = Was("a".repeat(64), 12)
        val cut = memory()
        cut.read("here") { "desk" }
        paths.forEach { cut.deletes(it, Version("", 30, "phone", deleted = true), was) }
        val lines = File(dir, "taken.jsonl").readText()
        repeat(2) { memory().began { it == "webs/b.json" } }
        assertEquals(1, File(dir, "taken.jsonl").readText().removePrefix(lines).lines().count { it.isNotBlank() }, "said once")
        val next = memory()
        val said = next.read("here") { "desk" }.items
        val stands = SyncTaken.stands(said, next.undone, paths.associateWith { LocalItem(was.hash, was.at) { ByteArray(0) } })
        assertEquals(mapOf("webs/a.json" to true, "webs/b.json" to false), stands.mapValues { it.value.deleted })
        // Of another library nothing is said.
        mark = "another"
        memory().began { false }
        assertEquals(1, File(dir, "taken.jsonl").readText().removePrefix(lines).lines().count { it.isNotBlank() })
    }

    /** Every device's first sync after the update: what was agreed before there were marks holds, wherever its writing down is cut. */
    @Test
    fun whatWasAgreedBeforeThereWereMarksHoldsWhileItIsWrittenAnew() = runBlocking<Unit> {
        val agreed = SyncState("desk", mapOf("decks/a.json" to came))
        File(dir, "state.json").writeText(Sync.json.encodeToString(SyncState.serializer(), agreed))
        File(dir, "place.txt").writeText("here")
        var full = true
        val cut = SyncMemory(dir, object : SyncMemory.Library {
            override suspend fun mark() = mark
            override suspend fun mark(next: String) { if (full && mark != null) error("the disk is full") else mark = next }
        }) { aside }
        assertEquals(agreed.items, cut.read("here") { "new" }.items)
        assertTrue(runCatching { cut.write(agreed, "here") }.isFailure)
        assertEquals("here", File(dir, "place.txt").readText())
        assertEquals(agreed.items, memory().read("here") { "new" }.items, "not met afresh")
    }

    /** The library is marked before the state is written: what came is known by the mark it is given too, however often it ends there. */
    @Test
    fun whatCameIsKnownWhereTheLibraryIsMarkedAndTheStateIsNotYetWritten() = runBlocking<Unit> {
        val first = memory()
        first.read("here") { "desk" }
        first.write(SyncState("desk", mapOf("decks/a.json" to came.copy(at = 5), "decks/b.json" to came.copy(at = 90))), "here")
        val inTheWay = File(dir, ".state.json.tmp").also { it.mkdir() }
        repeat(3) { round ->
            val cut = memory()
            val state = cut.read("here") { "desk" }
            // Those of an app that did not say which state they were laid over.
            if (round == 0) File(dir, "taken.jsonl").appendText(listOf("decks/a.json", "decks/b.json").joinToString("") {
                "\n" + Sync.json.encodeToString(SyncState.serializer(), SyncState(mark!!, mapOf(it to came), lastSync = 7)) + "\n"
            })
            val was = mark
            assertTrue(runCatching { cut.write(state, "here") }.isFailure)
            assertFalse(mark == was, "the library is marked")
            // What a line says that is older than the state is no word on it.
            assertEquals(mapOf("decks/a.json" to 20L, "decks/b.json" to 90L), memory().read("here") { "desk" }.items.mapValues { it.value.at })
        }
        inTheWay.delete()
    }

    /** A list put into the store is known until what was agreed is written down, and no longer. */
    @Test
    fun aListIsKnownForThatOfASyncThatEndedUntilOneEnds() = runBlocking<Unit> {
        val memory = memory()
        val state = memory.read("here") { "desk" }
        assertFalse(memory.published(7))
        memory.publishes(7)
        memory.publishes(9)
        assertEquals(listOf(true, false, true), listOf(7L, 8L, 9L).map(memory()::published))
        memory.write(state, "here")
        assertFalse(memory().published(9))
    }

    @Test
    fun aListIsWrittenDownWithItsNameBeforeItIsPutThere() {
        val was = WholeFiles.settle
        val settled = ArrayList<File>()
        WholeFiles.settle = { settled += it }
        try {
            memory().publishes(5)
        } finally {
            WholeFiles.settle = was
        }
        assertTrue(memory().published(5))
        assertEquals(listOf(dir), settled.toList())
    }
}
