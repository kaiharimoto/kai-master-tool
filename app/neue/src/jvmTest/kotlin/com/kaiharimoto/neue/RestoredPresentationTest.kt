package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * An edit the disk refused as a restore began was written over the presentation it put back, at the next write of any (B1337). It is
 * the step Undo goes back to where it is open, and a copy where it is not.
 */
class RestoredPresentationTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val place = WholeFiles.place
    private val pause = WholeFiles.pause.also { WholeFiles.pause = {} }
    private val id = "p-" + UUID.randomUUID().toString().take(8)
    private val folder = File(Platform.dataDir, "present")
    private val file = File(folder, "$id.json")
    private fun files() = listOf(folder, File(Platform.dataDir, "backups")).flatMap { it.listFiles().orEmpty().filter(File::isFile) }.toSet()
    private val before = files()

    @AfterTest
    fun clean() {
        WholeFiles.place = place
        WholeFiles.pause = pause
        scope.cancel()
        (files() - before).forEach { it.delete() }
    }

    private suspend fun until(so: suspend () -> Boolean) = withTimeout(30_000) { while (!so()) delay(5) }

    private suspend fun <T> onPage(does: suspend () -> T): T = withContext(Dispatchers.Main) { does() }

    private fun onDisk() = PresentCodec.decode(file.readText())?.name

    private fun restored(open: Boolean) = runBlocking {
        check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath)
        val h = TestHolders.make(scope)
        onPage {
            h.present.create(Presentation(id = id, name = "As it was", slides = listOf(Slide(id = "s"))))
            assertTrue(h.present.flushNow())
        }
        val had = h.backups.list().map { it.file.name }.toSet()
        h.backups.backUpNow()
        until { h.backups.working == null && h.backups.list().any { it.file.name !in had } }
        val backup = h.backups.list().first { it.file.name !in had }
        // Refused until the backup of how things are is made.
        var refuses = true
        WholeFiles.place = { from, to ->
            if (to.extension == "nmtbackup") refuses = false
            if (refuses && to.name == file.name) throw IOException("in use")
            place(from, to)
        }
        onPage {
            h.present.rename("Changed since")
            h.present.flushNow()
            assertTrue(h.present.saving, "refused")
            if (!open) h.present.close()
        }
        h.neue.note = null
        h.backups.restore(backup)
        until { h.neue.note?.message.orEmpty().startsWith("Restored") }
        val said = h.neue.note?.message.orEmpty()
        onPage { h.present.flushNow() }
        until { !h.present.saving }
        assertEquals("As it was", onDisk())
        if (open) {
            assertTrue(said.endsWith("“Changed since” had not been saved: Undo in Present brings it back"), said)
            onPage {
                assertEquals("As it was", h.present.open?.name)
                h.present.undo()
                h.present.flushNow()
            }
            assertEquals("Changed since", onDisk())
        } else {
            assertTrue(said.endsWith("is kept as “Changed since (copy)”"), said)
            val names = folder.listFiles().orEmpty().filter { it.extension == "json" }.map { PresentCodec.decode(it.readText())?.name }
            assertTrue("Changed since (copy)" in names, "$names")
        }
    }

    @Test
    fun oneThatIsOpenIsAsItCameBackAndUndoBringsTheChange() = restored(open = true)

    @Test
    fun ofOneThatIsNotOpenTheChangeIsKeptAsACopy() = restored(open = false)

    /** The copy kept of the first wrote the second over what came back. */
    @Test
    fun ofTwoThatWaitNeitherIsWrittenOverWhatCameBack() = runBlocking {
        val was = listOf("$id-a", "$id-b").map { Presentation(id = it, name = "As it was", slides = listOf(Slide(id = "s"))) }
        for (back in listOf(was, was.reversed())) {
            val h = TestHolders.make(scope)
            var refuses = false
            WholeFiles.place = { from, to ->
                if (refuses && to.nameWithoutExtension in was.map { it.id }) throw IOException("in use")
                place(from, to)
            }
            val said = onPage {
                was.forEach { h.present.create(it); assertTrue(h.present.flushNow()) }
                refuses = true
                was.forEach { h.present.openIt(it); h.present.rename("Changed since"); h.present.flushNow() }
                assertTrue(h.present.saving, "refused")
                h.present.close()
                refuses = false
                // As the restore has put them back.
                was.forEach { File(folder, "${it.id}.json").writeText(PresentCodec.encode(it)) }
                h.present.putBack(back).also { h.present.flushNow() }
            }
            until { !h.present.saving }
            assertEquals(2, said.split("is kept as").size - 1, said)
            was.forEach { assertEquals("As it was", PresentCodec.decode(File(folder, "${it.id}.json").readText())?.name) }
        }
    }

    /** A write that waited for its turn at the file as the restore ended landed on what came back, and the note said it was a copy. */
    @Test
    fun aWriteAlreadyOnItsWayIsNotPutOverWhatCameBack() = runBlocking {
        val h = TestHolders.make(scope)
        val of = h.present.javaClass
        val turn = of.getDeclaredField("pendingSeq").apply { isAccessible = true }
        val writes = of.getDeclaredMethod("writeFile", Presentation::class.java, Long::class.java).apply { isAccessible = true }
        onPage {
            h.present.create(Presentation(id = id, name = "As it was", slides = listOf(Slide(id = "s"))))
            assertTrue(h.present.flushNow())
            val kept = file.readText()
            h.present.rename("Changed since")
            val (late, its) = h.present.open to turn.getLong(h.present)
            file.writeText(kept)
            h.present.putBack(listOf(PresentCodec.decode(kept)!!))
            writes.invoke(h.present, late, its)
            assertEquals("As it was", onDisk())
            // What is changed after is written as ever.
            h.present.rename("Changed after")
            assertTrue(h.present.flushNow())
        }
        assertEquals("Changed after", onDisk())
    }
}
