package com.kaiharimoto.mastertool.core.files

import com.kaiharimoto.mastertool.core.world.apps.AppManifest
import com.kaiharimoto.mastertool.core.world.apps.AppStore
import java.io.File
import java.io.IOException
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.StandardOpenOption
import kotlinx.coroutines.runBlocking
import kotlin.concurrent.thread
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A file that takes another's place does so in one step, or the old one is still there (B1082). */
class WholeFilesTest {
    private val dir: File = Files.createTempDirectory("whole").toFile()
    private val file = File(dir, "deep/kept.json")
    private val was = WholeFiles.place

    @AfterTest
    fun clean() {
        WholeFiles.place = was
        dir.deleteRecursively()
    }

    private fun there() = file.parentFile.list()?.toList()

    @Test
    fun aFileIsWrittenWholeOverTheOldOne() {
        file.writeWhole("a longer one to begin with")
        file.writeWhole("é")
        assertEquals("é" to listOf("kept.json"), file.readText() to there())
    }

    @Test
    fun aFileThatCannotBeReplacedIsAsItWasAndItIsSaid() {
        file.writeWhole("old")
        WholeFiles.place = { _, _ -> throw IOException("held") }
        assertFailsWith<NotReplaced> { file.writeWhole("new") }
        assertEquals("old" to listOf("kept.json"), file.readText() to there())
    }

    @Test
    fun itIsTriedAgainAndSaysWhyWithNoFolderOfThePersons() {
        // What no system puts a file over.
        File(file, "in it").mkdirs()
        val from = File(dir, "new").apply { writeText("new") }
        var waits = 0
        val why = assertFailsWith<IOException> { inItsPlace(from, file) { waits++ } }.message.orEmpty()
        assertTrue(why.startsWith("kept.json could not be replaced: ") && dir.name !in why, why)
        assertEquals(3 to "new", waits to from.readText())
        inItsPlace(from, file) { file.deleteRecursively() }
        assertEquals("new" to false, file.readText() to from.exists())
    }

    @Test
    fun twoWritersAtOnceLeaveOneOfTheTwo() {
        val texts = List(4) { n -> "$n".repeat(200_000) }
        texts.map { thread { repeat(10) { _ -> file.writeWhole(it) } } }.forEach { it.join() }
        assertTrue(file.readText() in texts)
        assertEquals(listOf("kept.json"), there())
    }

    /** Windows alone refuses to replace a file that is open. The old way deleted it, and it was gone as soon as it was let go. */
    @Test
    fun aFileHeldOnWindowsIsWholeAndIsReplacedOnceItIsLetGo() {
        if ("windows" !in System.getProperty("os.name").lowercase()) return
        file.writeWhole("old")
        // As the search index holds one (it shares even deleting), and as Java's own stream does.
        for (hold in listOf({ FileChannel.open(file.toPath(), StandardOpenOption.READ) }, { file.inputStream() })) {
            hold().use { assertFailsWith<NotReplaced> { file.writeWhole("new") } }
            assertEquals("old" to listOf("kept.json"), file.readText() to there())
        }
        val held = file.inputStream()
        val from = File(dir, "new").apply { writeText("new") }
        inItsPlace(from, file) { held.close() }
        assertEquals("new", file.readText())
    }

    @Test
    fun anAppsStateIsAsItWasWhereItCannotBeReplaced() {
        val store = AppStore(dir)
        store.make(AppManifest("t"), "function init(){return {};}", 1).getOrThrow()
        val (state, prev) = File(dir, "apps/t/state.json") to File(dir, "apps/t/state.prev.json")
        store.writeState("t", """{"n":1}""")
        store.startFresh("t")
        store.writeState("t", """{"n":2}""")
        WholeFiles.place = { _, _ -> throw IOException("held") }
        assertTrue(runCatching { store.writeState("t", """{"n":3}""") }.isFailure)
        assertTrue(runCatching { store.startFresh("t") }.isFailure, "the one kept before is not given up for one that cannot be kept")
        assertEquals("""{"n":1}""" to """{"n":2}""", prev.readText() to state.readText())
        WholeFiles.place = was
        store.startFresh("t")
        assertEquals("""{"n":2}""", prev.readText())
        assertFalse(state.exists())
    }

    @Test
    fun whatTookHoursIsTriedAgainWhereItIsHeldAndNotWhereTheDiskIsFull() {
        val pause = WholeFiles.pause
        var waits = 0
        WholeFiles.pause = { waits++ }
        try {
            WholeFiles.place = { from, to -> if (waits < 5) throw IOException("held") else was(from, to) }
            insist { file.writeWhole("new") }
            assertEquals(5 to "new", waits to file.readText())
            WholeFiles.place = { _, _ -> throw IOException("held") }
            assertFailsWith<NotReplaced> { insist(tries = 3) { file.writeWhole("newer") } }
            assertEquals(7, waits)
            assertFailsWith<IOException> { insist { throw IOException("no space left") } }
            assertEquals(7, waits)
        } finally {
            WholeFiles.pause = pause
        }
    }
}

/** Many files written whole, some of them waited for together. */
class WholeBatchTest {
    private val dir: File = Files.createTempDirectory("batch").toFile()
    private val wasPlace = WholeFiles.place
    private val wasFlush = WholeFiles.flush
    private val wasSettle = WholeFiles.settle

    @AfterTest
    fun clean() {
        WholeFiles.place = wasPlace
        WholeFiles.flush = wasFlush
        WholeFiles.settle = wasSettle
        dir.deleteRecursively()
    }

    private fun some(n: Int, words: String) = (0 until n).associate { File(dir, "f${it % 3}/$it.json") to "$words $it".encodeToByteArray() }

    private fun left() = dir.walkTopDown().filter { it.isFile && it.name.endsWith(".tmp") }.map { it.name }.toList()

    /** Another device writes the same content to the same folder at one moment: what it takes away is its own half-written file, never this one's. */
    @Test
    fun anotherDeviceAtTheSameFileTakesNothingOfThisOnes() {
        val file = File(dir, "blobs/a").apply { parentFile.mkdirs() }
        WholeFiles.place = { from, to ->
            File(file.parentFile, ".a.tmp").delete()
            wasPlace(from, to)
        }
        WholeBatch().use { it.put(file, byteArrayOf(1, 2)) }
        assertEquals(listOf<Byte>(1, 2), file.readBytes().toList())
        assertEquals(emptyList(), left())
    }

    /** A disk that has one place for both would have the one's bytes under the other's name. */
    @Test
    fun ofTwoThatDifferInCapitalsAloneOneIsWrittenAhead() = runBlocking {
        val ahead = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
        WholeFiles.flush = { _, file -> ahead += file.relativeTo(dir).invariantSeparatorsPath }
        WholeBatch().use { batch ->
            batch.ahead(listOf("Notes/a.md", "notes/b.md", "Notes/A.md", "Notes/c.md").associate { File(dir, it) to it.encodeToByteArray() })
            assertEquals(setOf("Notes/a.md", "Notes/c.md"), ahead.toSet())
        }
    }

    @Test
    fun nothingTakesAPlaceThatIsNotOnTheDiskAndFourAreWaitedForAtOnce() = runBlocking {
        val flushed = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
        val now = java.util.concurrent.atomic.AtomicInteger()
        val most = java.util.concurrent.atomic.AtomicInteger()
        WholeFiles.flush = { out, file ->
            most.accumulateAndGet(now.incrementAndGet(), ::maxOf)
            Thread.sleep(20)
            wasFlush(out, file)
            flushed += file.name
            now.decrementAndGet()
        }
        WholeFiles.place = { from, to ->
            assertTrue(to.name in flushed, "${to.name} took its place before it was on the disk")
            wasPlace(from, to)
        }
        val files = some(20, "new")
        WholeBatch().use { batch ->
            batch.ahead(files)
            assertTrue(files.keys.none { it.exists() }, "each has its place only once it is put there")
            files.forEach { (file, bytes) -> batch.put(file, bytes) }
        }
        files.forEach { (file, bytes) -> assertEquals(bytes.decodeToString(), file.readText()) }
        assertEquals(WholeBatch.TOGETHER to 20, most.get() to flushed.size)
        assertEquals(emptyList(), left())
    }

    @Test
    fun whatWentWrongAheadIsWrittenByItselfAndWhatIsNotPutIsTakenAway() = runBlocking {
        val files = some(4, "new")
        val (first, second, third, fourth) = files.keys.toList()
        files.keys.forEach { it.writeWhole("old") }
        WholeBatch().use { batch ->
            var once = true
            WholeFiles.flush = { out, file -> if (file == first && once) { once = false; throw IOException("no room") } else wasFlush(out, file) }
            batch.ahead(files)
            batch.put(first, files.getValue(first))
            // Changed since: what is asked for now is what stands.
            batch.put(second, "newer".encodeToByteArray())
            // Held by another program: it stays as it was, and that is said.
            WholeFiles.place = { _, _ -> throw IOException("held") }
            assertFailsWith<NotReplaced> { batch.put(third, files.getValue(third)) }
        }
        assertEquals(listOf("new 0", "newer", "old", "old"), listOf(first, second, third, fourth).map { it.readText() })
        assertEquals(emptyList(), left())
    }

    /** What says that they are here is written after [WholeBatch.settle]: each folder once, those that were made and what lost a name too (B1266). */
    @Test
    fun theFoldersAreWaitedForOnceAndNotTheOnesThatStood() = runBlocking {
        val settled = ArrayList<String>()
        WholeFiles.settle = { folder ->
            wasSettle(folder)
            settled += folder.relativeTo(dir).invariantSeparatorsPath
        }
        WholeBatch().use { batch ->
            val files = some(20, "new")
            batch.ahead(files)
            files.forEach { (file, bytes) -> batch.put(file, bytes) }
            batch.named(File(dir, "gone/a.md"))
            assertEquals(emptyList(), settled)
            batch.settle()
            assertEquals(listOf("", "f0", "f1", "f2", "gone"), settled.sorted())
            batch.settle()
            assertEquals(5, settled.size)
            batch.put(File(dir, "f0/0.json"), byteArrayOf(1))
            batch.settle()
            assertEquals("f0", settled.last())
            assertEquals(6, settled.size)
        }
    }

    @Test
    fun soManyAreHeldAtOnce() {
        assertEquals(WholeBatch.FILES, WholeBatch.next(List(500) { 10L }) { it }.size)
        assertEquals(listOf(WholeBatch.BYTES + 1), WholeBatch.next(listOf(WholeBatch.BYTES + 1, 1L)) { it }, "one at least")
        assertEquals(2, WholeBatch.next(List(9) { WholeBatch.BYTES / 2 }) { it }.size)
    }
}
