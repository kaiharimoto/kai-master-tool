package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.notOpened
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.junit.Assume.assumeTrue
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** B1191: *Open* on a folder did nothing and said nothing where the system opens none. It is said now, with the folder's place. */
class FolderNotOpenedTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    /** The program that opens folders may start and then fail: how it ends says so, and one still at it has something open. */
    @Test
    fun aProgramThatStartsAndFailsOpenedNothing() {
        assumeTrue(File("/bin/sh").exists())
        assertTrue(opened(listOf("/bin/sh", "-c", "exit 0")))
        assertFalse(opened(listOf("/bin/sh", "-c", "exit 3")))
        assertFalse(opened(listOf("neue-no-such-program")))
        assertTrue(opened(listOf("/bin/sh", "-c", "sleep 2; exit 3"), limitMs = 50))
    }

    private fun shown(h: NeueHolders, opens: Boolean, press: () -> Unit) = runBlocking {
        val asked = mutableListOf<File>()
        withContext(Dispatchers.Main) {
            h.neue.note = null
            h.neue.opens = { asked += it; opens }
            press()
            withTimeout(5_000) { while (asked.isEmpty()) delay(5) }
            delay(50)
        }
        asked.single()
    }

    @Test
    fun aFolderNotOpenedIsSaidWithItsPlace() {
        val h = TestHolders.make(scope)
        val dir = Files.createTempDirectory("place").toFile()
        shown(h, opens = true) { h.neue.show(dir) }
        assertNull(h.neue.note, "one that opened says nothing")
        shown(h, opens = false) { h.neue.show(dir) }
        assertEquals("The folder could not be opened. It is at ${dir.absolutePath}", h.neue.note?.message)
        assertEquals("Copy", h.neue.note?.action)
        shown(h, opens = false) { h.neue.show(File(dir, "Take 1.mp4")) }
        assertEquals("Take 1.mp4 could not be opened. It is at ${File(dir, "Take 1.mp4").absolutePath}", h.neue.note?.message)
    }

    /** On Android the place is the app's own, and nobody can go there. */
    @Test
    fun aPhoneSaysItWithoutThePlace() {
        val note = notOpened(Files.createTempDirectory("place").toFile(), android = true)
        assertEquals("No Files app on this device would show the data folder." to null, note.message to note.action)
    }

    @Test
    fun soIsATakes() {
        val h = TestHolders.make(scope)
        val takes = h.present.takes
        val at = shown(h, opens = false) { takes.showFolder(h, Take(id = "t-1", presentationId = "p-1", name = "Take 1")) }
        assertTrue(h.neue.note!!.message.endsWith("It is at ${at.absolutePath}"), "${h.neue.note?.message}")
    }

    /** What a press opens goes by `NeueState.show`, never by the system's own word, which lets every failure go. */
    @Test
    fun noPageOpensAnythingWithoutSayingWhereItIs() {
        val root = File("src/sharedMain").takeIf { it.isDirectory } ?: File("app/neue/src/sharedMain")
        val files = root.walkTopDown().filter { it.extension == "kt" }.toList()
        assertTrue(files.size > 100, "$root")
        assertEquals(emptyList(), files.filter { "Platform.open(" in it.readText() }.map { it.name })
    }
}
