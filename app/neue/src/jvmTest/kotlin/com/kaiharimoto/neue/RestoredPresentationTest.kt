package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.present.Element
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.present.record.Take
import com.kaiharimoto.mastertool.core.present.record.TakeCodec
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.record.Recording
import com.kaiharimoto.neue.present.record.record
import com.kaiharimoto.neue.present.record.stopRecording
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.util.UUID
import javax.imageio.ImageIO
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

    /** The show and its take are as they were begun, and the talk behind them is the one that came back, its picture with it. */
    @Test
    fun oneBeingShownAndRecordedIsPutBackAndItsTakeGoesOn() = runBlocking {
        val camera = System.getProperty("neue.camera")
        System.setProperty("neue.camera", "synthetic")
        try {
            val h = TestHolders.make(scope)
            val takes = h.present.takes
            val pixel = ByteArrayOutputStream().also { ImageIO.write(BufferedImage(16, 16, BufferedImage.TYPE_INT_RGB), "png", it) }.toByteArray()
            val name = h.present.putMedia(pixel, "png")
            val picture = File(h.present.mediaDir, name)
            val shown = Slide(id = "s", elements = listOf(Element("e", Element.IMAGE, 0f, 0f, 100f, 100f, media = name)))
            val was = Presentation(id = id, name = "As it was", slides = listOf(shown, Slide(id = "t")))
            onPage {
                h.present.create(was)
                assertTrue(h.present.flushNow())
            }
            val whole = PresentCodec.decode(file.readText())
            val had = h.backups.list().map { it.file.name }.toSet()
            h.backups.backUpNow()
            until { h.backups.working == null && h.backups.list().any { it.file.name !in had } }
            val backup = h.backups.list().first { it.file.name !in had }
            onPage {
                h.present.rename("Changed since")
                assertTrue(h.present.flushNow())
                assertTrue(picture.delete())
                h.neue.update { it.copy(record = it.record.copy(countdown = 0)) }
                h.present.present(0)
                takes.record(h)
            }
            until { onPage { takes.recording?.phase == Recording.Phase.RECORDING && (takes.recording?.shownMs ?: 0) > 500 } }
            h.neue.note = null
            h.backups.restore(backup)
            until { h.neue.note?.message.orEmpty().startsWith("Restored") }
            assertEquals(whole, PresentCodec.decode(file.readText()))
            assertTrue(picture.readBytes().contentEquals(pixel), "its picture is back")
            onPage {
                assertEquals("As it was", h.present.open?.name)
                assertEquals("Changed since", h.present.playing?.show?.presentation?.name, "the show goes on")
                assertEquals(Recording.Phase.RECORDING, takes.recording?.phase)
            }
            until { onPage { (takes.recording?.shownMs ?: 0) > 1_400 } }
            onPage { takes.stopRecording(h, thenShow = false) }
            val own = takes.folder(id)
            until { own.listFiles().orEmpty().any { TakeCodec.decode(File(it, Take.FILE).takeIf(File::isFile)?.readText())?.finished == true } }
            val take = own.listFiles().orEmpty().single()
            assertEquals("Changed since", PresentCodec.decode(File(take, Take.PRESENTATION).readText())?.name, "what was shown")
            onPage {
                h.present.stop()
                h.present.flushNow()
            }
            assertEquals("As it was", onDisk(), "the show's end writes nothing over it")
            onPage {
                h.present.undo()
                h.present.flushNow()
            }
            assertEquals("Changed since", onDisk())
        } finally {
            if (camera == null) System.clearProperty("neue.camera") else System.setProperty("neue.camera", camera)
            File(folder, id).deleteRecursively()
        }
    }
}
