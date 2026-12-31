package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A device that opens with one of its stores gone or older (B183's kin): nothing is deleted on the others, and nothing they wrote
 * since is undone. What the person deletes is deleted, a whole folder of it too.
 */
class GoneStoresTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val root = Files.createTempDirectory("gone").toFile()
    private var now = 10_000_000_000_000L

    @AfterTest fun back() {
        clear()
        root.deleteRecursively()
    }

    /** Every folder that travels, with what another test left in it. */
    private fun clear() = STORES.values.forEach { File(Platform.dataDir, it.substringBefore('/')).deleteRecursively() }

    private class Place : SyncStore {
        override val label = "Test"
        val data = mutableMapOf<String, ByteArray>()
        /** Done once, before the next write: what happens to the folder in the midst of a sync. */
        var meanwhile: (() -> Unit)? = null
        /** Done once, as this device's list is written. */
        var listed: (() -> Unit)? = null
        override suspend fun list(folder: String) = data.keys.filter { it.startsWith("$folder/") }.map { it.substringAfter('/') }
        override suspend fun read(name: String) = data[name]?.copyOf()
        override suspend fun write(name: String, bytes: ByteArray) {
            meanwhile?.also { meanwhile = null }?.invoke()
            if (name.startsWith("devices/here")) listed?.also { listed = null }?.invoke()
            data[name] = bytes.copyOf()
        }
        override suspend fun delete(name: String) { data -= name }
    }

    private inner class There(val place: Place) : SyncLocal {
        val items = mutableMapOf<String, Pair<ByteArray, Long>>()
        var state = SyncState("there")
        fun put(path: String, text: String) { items[path] = text.encodeToByteArray() to now++ }
        fun text(path: String) = items[path]?.first?.decodeToString()
        override suspend fun snapshot() = items.mapValues { LocalItem.of(it.value.first, it.value.second) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items -= path else items[path] = bytes to now++
            return true
        }
        suspend fun sync() { state = SyncEngine(place, this, "there", "there", { now++ }).run(state).first }
    }

    private class Library : SyncMemory.Library {
        var mark: String? = null
        /** It cannot be marked, or the app is ended before it is. */
        var ends = false
        override suspend fun mark() = mark
        override suspend fun mark(next: String) {
            check(!ends) { "ended here" }
            mark = next
            then?.also { then = null }?.invoke()
        }
        /** Done once, as it has its next mark. */
        var then: (() -> Unit)? = null
    }

    private inner class Two(val h: NeueHolders, val library: SyncMemory.Library = Library()) {
        val place = Place()
        val there = There(place)
        val dir = File(root, "sync-${now++}").also { it.mkdirs() }
        private val seen = SeenTimes(File(dir, "seen.json")) { now++ }

        /** As [SyncCenter] runs one, opened anew each time. */
        suspend fun here(on: NeueHolders = h, library: SyncMemory.Library = this.library, memory: Boolean = false) {
            val whole = memory
            val stores = SyncStores(Platform.dataDir, dir)
            val memory = SyncMemory(dir, library, stores) { emptyList() }
            val files = NeueSyncLocal(on, seen, stores, memory.takeIf { whole })
            files.ready()
            val state = memory.read("folder:made-up") { "here" }
            val next = SyncEngine(place, files, state.device, "here", { now++ }).run(state).first
            if (memory.onDisk?.copy(lastSync = 0) != next.copy(lastSync = 0) || !memory.settled("folder:made-up")) memory.write(next, "folder:made-up") else memory.ended()
        }

        suspend fun settle(on: NeueHolders = h, library: SyncMemory.Library = this.library) = repeat(3) { here(on, library); there.sync() }
    }

    /** Both agree on every one of [STORES]. */
    private suspend fun agreed(h: NeueHolders): Two {
        clear()
        STORES.keys.forEach { write(it, made(it)) }
        return Two(h).also { pair ->
            pair.settle()
            STORES.keys.forEach { assertEquals(made(it), pair.there.text(it), it) }
        }
    }

    private fun file(path: String) = File(Platform.dataDir, if (path.startsWith("art/")) "custom-$path" else path)
    private fun write(path: String, text: String) = file(path).run { parentFile.mkdirs(); writeText(text) }
    private fun read(path: String) = file(path).takeIf { it.isFile }?.readText()
    private fun folder(path: String) = File(Platform.dataDir, STORES.getValue(path))
    private fun forgetTheMarks(pair: Two) {
        assertTrue(File(pair.dir, "folders.json").delete())
        STORES.values.forEach { File(File(Platform.dataDir, it), Sync.STORE_MARK).delete() }
    }

    private suspend fun opened(): NeueHolders {
        val h = TestHolders.make(scope)
        h.prep.load()
        withTimeout(10_000) { while (!h.webs.loaded || !h.prep.loaded) delay(10) }
        return h
    }

    @Test
    fun aStoreThatIsGoneHereIsNotDeletedThere() = runBlocking {
        val h = opened()
        val deleted = STORES.keys.flatMap { path ->
            listOf(false, true).filter { madeAgain ->
                val pair = agreed(h)
                assertTrue(folder(path).deleteRecursively())
                // The app makes its folders as it opens.
                if (madeAgain) folder(path).mkdirs()
                pair.settle()
                pair.there.text(path) == null || read(path) == null
            }.map { path to it }
        }
        assertEquals(emptyList(), deleted)
    }

    /** B1100. They counted as none, and a store that was gone at that same start, made anew and empty by the app, passed for one emptied by hand. */
    @Test
    fun marksThatDoNotReadDeleteNothingThere() = runBlocking {
        val h = opened()
        val damaged = listOf("", "{\"ai\":\"", "\u0000\u0000\u0000", "[]")
        val deleted = STORES.keys.flatMapIndexed { i, path ->
            listOf(false, true).filter { madeAgain ->
                val pair = agreed(h)
                File(pair.dir, "folders.json").writeText(damaged[i % damaged.size])
                assertTrue(folder(path).deleteRecursively())
                if (madeAgain) folder(path).mkdirs()
                pair.settle()
                val lost = STORES.keys.filter { read(it) == null || pair.there.text(it) == null }
                // They are written down again, and what is deleted by hand from then on is deleted.
                assertTrue(file(path).delete())
                pair.settle()
                assertEquals(null to null, read(path) to pair.there.text(path), path)
                lost.isNotEmpty()
            }.map { path to it }
        }
        assertEquals(emptyList(), deleted)
    }

    /** The marks alone damaged, and every folder as it was: an edit since stays, and what was deleted on either device is deleted. */
    @Test
    fun damagedMarksAloneChangeNothing() = runBlocking {
        val h = opened()
        val pair = agreed(h)
        File(pair.dir, "folders.json").writeText("\u0000\u0000\u0000")
        editsStay(pair, "damaged")
        for (path in STORES.keys) {
            for (there in listOf(false, true)) {
                val two = agreed(h)
                File(two.dir, "folders.json").writeText("\u0000\u0000\u0000")
                if (there) two.there.items.remove(path).also { two.there.sync() } else assertTrue(file(path).delete())
                two.settle()
                assertEquals(null to null, read(path) to two.there.text(path), "$path, there: $there")
            }
        }
    }

    /** Held for a moment, the sync does not begin, and what the person emptied meanwhile is told on once they read again. */
    @Test
    fun marksThatAreHeldStopTheSyncAndAnEmptiedFolderIsStillToldOn() = runBlocking {
        val pair = agreed(opened())
        val marks = File(pair.dir, "folders.json")
        val was = marks.readText()
        // What cannot be read is a folder here: a test holds no file as another program does.
        assertTrue(marks.delete() && marks.mkdir())
        folder(PLAYBOOK).listFiles()!!.filter { it.name != Sync.STORE_MARK }.forEach { assertTrue(it.deleteRecursively()) }
        assertEquals(SyncStores.HELD, assertFailsWith<SyncException> { pair.here() }.message)
        pair.there.sync()
        assertEquals(made(PLAYBOOK), pair.there.text(PLAYBOOK))
        assertTrue(marks.delete())
        marks.writeText(was)
        pair.settle()
        assertEquals(null to null, read(PLAYBOOK) to pair.there.text(PLAYBOOK))
        assertEquals(emptyList(), (STORES.keys - PLAYBOOK).filter { pair.there.text(it) == null })
    }

    /** Whatever a sync goes by is held for a moment: it ends there, and an edit made here before it is told on once that reads again (B1417). */
    @Test
    fun whatASyncGoesByHeldStopsItAndAnEditHereIsStillToldOn() = runBlocking {
        val h = opened()
        val path = "duel/replays/r1.json"
        val edited = made(path, "edited")
        val lost = listOf("state.json", "place.txt", "library.txt", Sync.STORE_MARK).mapNotNull { name ->
            val pair = agreed(h)
            val file = File(if (name == Sync.STORE_MARK) folder(path) else pair.dir, name)
            val was = file.readText()
            write(path, edited)
            assertTrue(file.delete() && file.mkdir(), name)
            val said = runCatching { pair.here() }.exceptionOrNull()?.message
            assertTrue(file.deleteRecursively(), name)
            file.writeText(was)
            pair.settle()
            val kept = read(path) == edited && pair.there.text(path) == edited
            "$name: $said, the edit ${if (kept) "kept" else "lost"}".takeIf { said != SyncStores.HELD || !kept }
        }
        assertEquals(emptyList(), lost)
    }

    /**
     * Held as a sync ends, what came and what went in it is known all the same: what is edited or deleted here after it is told on, and
     * nothing that came is met as another's (B1417). Held as this device's list goes out, and in the midst of what is written down, once
     * the library has its next mark.
     */
    @Test
    fun whatASyncGoesByHeldAsItEndsLosesNothingAfterIt() = runBlocking {
        val h = opened()
        val mine = "duel/replays/r1.json"
        val came = "ai/decks/a.md"
        val went = "duel/combos/a.json"
        val sync = listOf("state.json", "place.txt", "library.txt", "taken.jsonl", "lists.txt", "folders.json")
        val lost = listOf(false, true).flatMap { marked ->
            (sync + STORES.values.distinct().map { "$it/${Sync.STORE_MARK}" }).mapNotNull { name ->
                val pair = agreed(h)
                val file = if (name in sync) File(pair.dir, name) else File(Platform.dataDir, name)
                var was: String? = null
                val hold = {
                    if (file.isFile) {
                        was = file.readText()
                        assertTrue(file.delete() && file.mkdir(), name)
                    }
                }
                write(mine, made(mine, "one"))
                pair.there.put(came, "- one there")
                pair.there.items.remove(went)
                pair.there.sync()
                if (marked) (pair.library as Library).then = hold else pair.place.listed = hold
                runCatching { pair.here(memory = true) }
                if (file.isDirectory) assertTrue(file.deleteRecursively(), name)
                was?.let { file.writeText(it) }
                // After it: an edit of each, one more deletion, and one put back.
                write(mine, made(mine, "two"))
                write(came, "- two here")
                assertTrue(file(PLAYBOOK).delete())
                write(went, made(went, "back"))
                repeat(3) { pair.here(memory = true); pair.there.sync() }
                val ends = listOf(mine to made(mine, "two"), came to "- two here", PLAYBOOK to null, went to made(went, "back"))
                    .filter { (path, want) -> path != came && (read(path) != want || pair.there.text(path) != want) || path == came && listOf(read(path), pair.there.text(path)).any { "two here" !in it.orEmpty() } }
                "$marked $name: ${ends.map { it.first }}".takeIf { ends.isNotEmpty() }
            }
        }
        assertEquals(emptyList(), lost)
    }

    @Test
    fun anOlderCopyOfAStoreUndoesNothingThere() = runBlocking {
        val h = opened()
        val undone = STORES.keys.filter { path ->
            val pair = agreed(h)
            val older = File(root, "older-${now++}")
            folder(path).copyRecursively(older)
            pair.there.put(path, made(path, SINCE))
            pair.settle()
            assertEquals(made(path, SINCE), read(path), path)
            folder(path).deleteRecursively()
            older.copyRecursively(folder(path))
            pair.settle()
            // Two memory files that met afresh are merged: both their lines are there.
            listOf(pair.there.text(path), read(path)).any { SINCE !in it.orEmpty() }
        }
        assertEquals(emptyList(), undone)
    }

    /** One file, and every file of a store. */
    @Test
    fun whatIsDeletedByHandIsDeletedThere() = runBlocking {
        val h = opened()
        for (path in STORES.keys) {
            val pair = agreed(h)
            assertTrue(file(path).delete())
            pair.settle()
            assertEquals(null to null, read(path) to pair.there.text(path), path)
        }
    }

    /** That sync agreed nothing for the folder that stands there by its end; so it is in the first sync that marks, too. */
    @Test
    fun aStoreThatGoesInTheMiddleOfASyncIsMetAfreshByTheNext() = runBlocking {
        val h = opened()
        for (marked in listOf(true, false)) {
            val pair = agreed(h)
            if (!marked) forgetTheMarks(pair)
            write("ai/decks/b.md", "- made here")
            pair.place.meanwhile = { folder(PLAYBOOK).run { deleteRecursively(); mkdirs() } }
            runCatching { pair.here() }
            assertNull(pair.place.meanwhile)
            pair.settle()
            assertEquals(made(PLAYBOOK) to made(PLAYBOOK), read(PLAYBOOK) to pair.there.text(PLAYBOOK), "marked $marked")
        }
    }

    /** An update brings nothing back that was deleted; and the next sync marks, though nothing is new. */
    @Test
    fun whatWasAgreedBeforeThereWereMarksHolds() = runBlocking {
        val h = opened()
        for (path in STORES.keys) {
            val pair = agreed(h)
            forgetTheMarks(pair)
            file(path).delete()
            pair.settle()
            assertNull(pair.there.text(path), path)
        }
        val pair = agreed(h)
        forgetTheMarks(pair)
        pair.here()
        folder(PLAYBOOK).deleteRecursively()
        pair.settle()
        assertEquals(made(PLAYBOOK), pair.there.text(PLAYBOOK))
    }

    @Test
    fun forgetEverythingIsForgottenThere() = runBlocking {
        val h = opened()
        val pair = agreed(h)
        h.ai.files.forgetEverything()
        pair.settle()
        for (path in listOf(PLAYBOOK, "ai/decks/a.md", "ai/evidence/a.json", "ai/guides/a.md")) {
            assertEquals(null to null, read(path) to pair.there.text(path), path)
        }
        SyncStores.empty(File(root, "none"))
        val unmarked = File(root, "unmarked").also { File(it, "in").mkdirs() }
        SyncStores.empty(unmarked)
        assertFalse(unmarked.exists())
    }

    @Test
    fun aMarkNeverTravels() = runBlocking {
        val pair = agreed(opened())
        val mark = assertNotNull(read("ai/playbooks/${Sync.STORE_MARK}"))
        val sent = pair.place.data.entries.joinToString { it.key + it.value.decodeToString() }
        for (word in listOf(mark, Sync.STORE_MARK, "folders.json")) assertFalse(word in sent, word)
    }

    /** Ended between the folder's mark and the writing down of it. */
    @Test
    fun aMarkThatWasNotWrittenDownIsNoFolders() = runBlocking {
        val pair = agreed(opened())
        write("ai/playbooks/${Sync.STORE_MARK}", "another")
        file(PLAYBOOK).delete()
        pair.settle()
        assertEquals(made(PLAYBOOK), pair.there.text(PLAYBOOK), "brought back, and not deleted")
        file(PLAYBOOK).delete()
        pair.settle()
        assertNull(pair.there.text(PLAYBOOK), "and from then on a deletion is one")
    }

    /** Every file edited here, and both synced: each edit is on both. */
    private suspend fun editsStay(pair: Two, whenever: String) {
        STORES.keys.forEach { write(it, made(it, HERE)) }
        pair.settle()
        val gone = STORES.keys.filter { path -> listOf(read(path), pair.there.text(path)).any { HERE !in it.orEmpty() } }
        assertEquals(emptyList(), gone, whenever)
    }

    /** Known by both marks: ended anywhere in between, no edit since is given up for what the place has. The next sync leaves it one. */
    @Test
    fun endedWhileTheFoldersAreMarkedAnEditStays() = runBlocking {
        val h = opened()
        for (marked in listOf(false, true)) {
            val pair = agreed(h)
            val marks = File(pair.dir, "folders.json")
            val was = Json.decodeFromString<Map<String, String>>(marks.readText())
            if (marked) was.keys.forEach { File(File(Platform.dataDir, it), Sync.STORE_MARK).writeText("next") }
            marks.writeText(Json.encodeToString(was.mapValues { "${it.value} next" }))
            editsStay(pair, "marked $marked")
            val now = Json.decodeFromString<Map<String, String>>(marks.readText())
            assertTrue(now.values.none { ' ' in it }, "$now")
            // Another test's file may lie in a folder of its own beside these: nothing was edited there, so its mark stays.
            val edited = STORES.keys.mapNotNull(SyncStores::storeOf)
            assertTrue(edited.none { now[it] == "next" }, "$now")
        }
    }

    /** As on a full disk. One that has a mark keeps it; one that has none is as one from before the marks. */
    @Test
    fun aFolderThatCannotBeMarkedKeepsWhatIsEditedInIt() = runBlocking {
        val h = opened()
        for (before in listOf(true, false)) {
            val pair = agreed(h)
            if (!before) forgetTheMarks(pair)
            // Where a mark is written before it is put in place: nothing can be.
            val inTheWay = STORES.values.map { File(File(Platform.dataDir, it), ".${Sync.STORE_MARK}.tmp") }.onEach { assertTrue(it.mkdir()) }
            STORES.keys.forEach { pair.there.put(it, made(it, SINCE)) }
            pair.settle()
            inTheWay.forEach { assertTrue(it.delete()) }
            editsStay(pair, "marked before: $before")
            folder(PLAYBOOK).deleteRecursively()
            pair.settle()
            assertNotNull(pair.there.text(PLAYBOOK), "and it is known when it is gone")
        }
    }

    @Test
    fun endedBeforeTheLibraryIsMarkedAnEditStaysAndALostLibraryDeletesNothing() = runBlocking {
        val h = opened()
        for (lost in listOf(false, true)) {
            val pair = agreed(h)
            val library = pair.library as Library
            write("ai/decks/b.md", "- made here")
            library.ends = true
            assertFailsWith<IllegalStateException> { pair.here() }
            assertEquals(2, File(pair.dir, "library.txt").readLines().size)
            library.ends = false
            if (lost) {
                library.mark = null
                file(PLAYBOOK).delete()
                pair.settle()
                assertEquals(made(PLAYBOOK), pair.there.text(PLAYBOOK), "met afresh")
            } else {
                editsStay(pair, "the library")
                assertEquals(1, File(pair.dir, "library.txt").readLines().size)
            }
        }
    }

    /** One that takes no write has not kept the web that came: opened as it was, it takes it again and sends no older one over it. */
    @Test
    fun aLibraryThatCouldNotBeMarkedGoesByWhatWasAgreedBefore() = runBlocking {
        val first = opened()
        val pair = Two(first)
        val library = pair.library as Library
        first.webs.adopt(DeckWeb("w", "First", updatedAtEpochMs = 5))
        pair.settle()
        pair.there.put("webs/w.json", assertNotNull(pair.there.text("webs/w.json")).replace("First", "Second").replace(":5", ":9"))
        pair.there.sync()
        library.ends = true
        assertFailsWith<IllegalStateException> { pair.here() }
        assertEquals("Second", first.webs.library.byId("w")?.name)
        library.ends = false
        val again = opened()
        again.webs.adopt(DeckWeb("w", "First", updatedAtEpochMs = 5))
        pair.settle(again)
        assertEquals("Second", again.webs.library.byId("w")?.name)
        assertTrue("Second" in assertNotNull(pair.there.text("webs/w.json")))
    }

    /** Ended with the library marked and no folder yet, which its two marks tell: a copy put back later is known for an older one. */
    @Test
    fun aQuietSyncMarksTheFoldersAnEndedOneDidNot() = runBlocking {
        val pair = agreed(opened())
        val library = File(pair.dir, "library.txt")
        library.writeText("before\n" + library.readText())
        fun marks() = STORES.values.associateWith { File(File(Platform.dataDir, it), Sync.STORE_MARK).readText() }
        val was = marks()
        pair.here()
        assertEquals(1, library.readLines().size)
        val now = marks()
        assertEquals(emptyList(), was.keys.filter { was[it] == now[it] })
        editsStay(pair, "marked again")
    }

    /** The first sync after the update, ended as it writes the state (a full disk): what the app before agreed holds still. */
    @Test
    fun theFirstSyncWithMarksEndedInTheMiddleLosesNoEdit() = runBlocking {
        val pair = agreed(opened())
        forgetTheMarks(pair)
        (pair.library as Library).mark = null
        assertTrue(File(pair.dir, "library.txt").delete())
        write("ai/decks/b.md", "- made here")
        val inTheWay = File(pair.dir, ".state.json.tmp")
        assertTrue(inTheWay.mkdir())
        assertTrue(runCatching { pair.here() }.isFailure)
        assertTrue(inTheWay.delete())
        editsStay(pair, "the first with marks")
        assertEquals(1, File(pair.dir, "library.txt").readLines().size)
    }

    /** The day the marks come: Forget everything never took Ai's own folder away. */
    @Test
    fun theWholeOfAisFolderGoneBeforeThereWereMarksDeletesNothing() = runBlocking {
        val pair = agreed(opened())
        forgetTheMarks(pair)
        assertTrue(folder("ai/MEMORY.md").deleteRecursively())
        pair.settle()
        for (path in STORES.keys.filter { it.startsWith("ai/") }) assertEquals(made(path) to made(path), read(path) to pair.there.text(path), path)
    }

    /** The webs and Prep lie in the library, whose mark goes with it. */
    @Test
    fun websAndPrepThatWentWithTheLibraryAreNotDeletedThere() = runBlocking {
        for (older in listOf(false, true)) {
            val first = opened()
            val pair = Two(first)
            val marks = pair.library as Library
            first.webs.adopt(DeckWeb("w", "First", updatedAtEpochMs = 5))
            first.prep.commit(PrepDoc(active = "one"))
            pair.settle()
            val was = marks.mark
            first.webs.adopt(DeckWeb("w", "Second", updatedAtEpochMs = 9))
            first.prep.commit(PrepDoc(active = "two"))
            pair.settle()
            val again = opened()
            if (older) {
                again.webs.adopt(DeckWeb("w", "First", updatedAtEpochMs = 5))
                again.prep.commit(PrepDoc(active = "one"))
            }
            pair.settle(again, Library().apply { mark = if (older) was else null })
            assertEquals("Second", again.webs.library.byId("w")?.name, "older $older")
            assertTrue("Second" in assertNotNull(pair.there.text("webs/w.json")))
            assertTrue("two" in assertNotNull(pair.there.text(NeueSyncLocal.PREP)), "older $older")
        }
    }

    private companion object {
        const val SINCE = "since there"
        const val HERE = "since here"
        const val PLAYBOOK = "ai/playbooks/a.json"

        /** What stands at [path], saying [word]: a document that reads, where one that does not would wait. */
        fun made(path: String, word: String = "up"): String = when {
            path == PLAYBOOK -> """{"deckId":"a","entries":[{"id":"p-1","kind":"PRINCIPLE","title":"$word"}]}"""
            path.startsWith("ai/evidence/") -> """[{"entry":"$word"}]"""
            else -> """{"made":"$word"}"""
        }

        /** One file of each kind that lies in a folder of the data folder, by the folder its whole store lies in. */
        val STORES = mapOf(
            "ai/MEMORY.md" to "ai", "ai/decks/a.md" to "ai/decks", PLAYBOOK to "ai/playbooks", "ai/evidence/a.json" to "ai/evidence",
            "ai/guides/a.md" to "ai/guides", "ai/sessions/talk.json" to "ai/sessions", "art/1.png" to "custom-art", "present/p1.json" to "present",
            "duel/replays/r1.json" to "duel/replays", "duel/combos/a.json" to "duel/combos", "world/w1/world.json" to "world",
            "shootout/a/hands.jsonl" to "shootout", "deckversions/a/1.json" to "deckversions", "effects/asked.json" to "effects",
        )
    }
}
