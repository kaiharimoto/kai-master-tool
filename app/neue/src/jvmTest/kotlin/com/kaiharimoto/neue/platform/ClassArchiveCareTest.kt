package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.perf.ClassArchive
import kotlinx.serialization.json.Json
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The class archive's care on a folder like the installer's (docs/PERFORMANCE.md §2.5b), the JVM's flags given as JDK 21
 * showed them for each case. The real JVM's side is proven on Windows by `class-archive.yml`.
 */
class ClassArchiveCareTest {
    private fun folder(): Pair<File, File> {
        val root = Files.createTempDirectory("class-archive").toFile()
        val app = File(root, "app").apply { mkdirs() }
        val data = File(root, "data").apply { mkdirs() }
        File(app, "neue-jvm-0a1b.jar").writeText("jar")
        File(app, "NeueMasterTool.cfg").writeText("cfg")
        return app to data
    }

    private fun args(app: File) = listOf("-Dneue.version=1.2.22", "-XX:SharedArchiveFile=${File(app, "neue-1.2.22.jsa").path}", "-XX:+AutoCreateSharedArchive")

    private fun flags(autoCreate: Boolean, writes: String = ""): (String) -> String? = { name ->
        when (name) {
            "AutoCreateSharedArchive" -> autoCreate.toString()
            "ArchiveClassesAtExit" -> writes
            else -> null
        }
    }

    @Test
    fun nothingWhereNoArchiveIsConfigured() {
        val (app, data) = folder()
        File(app, "neue-1.2.21.jsa").writeText("old")
        assertNull(ClassArchiveCare.care(data, listOf("-Dneue.version=1.2.22"), flags(true), "mixed mode, sharing", null, 1))
        assertTrue(File(app, "neue-1.2.21.jsa").exists(), "touched nothing")
    }

    @Test
    fun loadedKeepsItsArchiveAndDeletesTheOlderOnes() {
        val (app, data) = folder()
        File(app, "neue-1.2.22.jsa").writeBytes(ByteArray(3 * 1024 * 1024))
        File(app, "neue-1.2.21.jsa").writeText("old")
        File(app, "neue-1.2.20.jsa.aside-77").writeText("set aside")
        val line = ClassArchiveCare.care(data, args(app), flags(autoCreate = false), "mixed mode, sharing", null, 1)
        assertEquals("class archive: loaded (neue-1.2.22.jsa 3 MB) · deleted neue-1.2.20.jsa.aside-77, deleted neue-1.2.21.jsa", line)
        assertEquals(setOf("neue-1.2.22.jsa", "neue-jvm-0a1b.jar", "NeueMasterTool.cfg"), app.list()!!.toSet())
    }

    @Test
    fun anArchiveTheJvmCouldNotUseIsDeleted() {
        val (app, data) = folder()
        File(app, "neue-1.2.22.jsa").writeText("garbage")
        val line = ClassArchiveCare.care(data, args(app), flags(autoCreate = false), "mixed mode", null, 1)!!
        assertTrue(line.startsWith("class archive: not loaded, deleted"), line)
        assertFalse(File(app, "neue-1.2.22.jsa").exists())
    }

    @Test
    fun anAbsentArchiveIsWrittenAsTheRunEnds() {
        val (app, data) = folder()
        val path = File(app, "neue-1.2.22.jsa").path
        assertEquals("class archive: absent, written as this run ends (neue-1.2.22.jsa)", ClassArchiveCare.care(data, args(app), flags(true, path), "mixed mode, sharing", null, 1))
        assertEquals(setOf("neue-jvm-0a1b.jar", "NeueMasterTool.cfg"), app.list()!!.toSet(), "the probe is gone")
        // a folder found unwritable once is not written to again for that archive
        val keep = ClassArchiveCare.triedFile(data)
        keep.parentFile.mkdirs()
        keep.writeText(Json.encodeToString(ClassArchive.Tried.serializer(), ClassArchive.Tried(listOf("neue-1.2.22.jsa"))))
        val line = ClassArchiveCare.care(data, args(app), flags(true, path), "mixed mode, sharing", null, 1)!!
        assertTrue(line.contains("cannot be written"), line)
    }

    @Test
    fun theWayOffAndBackAgain() {
        val (app, data) = folder()
        val archive = File(app, "neue-1.2.22.jsa")
        archive.writeText("an archive")
        // off by the property: the archive goes and a folder stands at its path
        val off = ClassArchiveCare.care(data, args(app), flags(autoCreate = false), "mixed mode, sharing", "off", 1)!!
        assertTrue(off.contains("off (-Dneue.classArchive=off): none is used from the next start") && off.contains("put the way off in place"), off)
        assertTrue(archive.isDirectory)
        // the next start, the switch now a file in the data folder: the JVM ran without sharing, and the folder stays
        File(data, ClassArchive.OFF_FILE).writeText("")
        assertEquals("class archive: off (<data>/class-archive-off), none used", ClassArchiveCare.care(data, args(app), flags(autoCreate = false), "mixed mode", null, 1))
        assertTrue(archive.isDirectory)
        // the switch taken away: the folder goes, and the next run writes the archive
        File(data, ClassArchive.OFF_FILE).delete()
        val on = ClassArchiveCare.care(data, args(app), flags(autoCreate = false), "mixed mode", null, 1)!!
        assertEquals("class archive: back on: written as the next run ends · took the way off away", on)
        assertFalse(archive.exists())
    }
}
