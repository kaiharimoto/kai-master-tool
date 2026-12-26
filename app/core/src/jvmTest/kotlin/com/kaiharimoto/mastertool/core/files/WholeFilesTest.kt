package com.kaiharimoto.mastertool.core.files

import com.kaiharimoto.mastertool.core.world.apps.AppManifest
import com.kaiharimoto.mastertool.core.world.apps.AppStore
import java.io.File
import java.io.IOException
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.StandardOpenOption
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
