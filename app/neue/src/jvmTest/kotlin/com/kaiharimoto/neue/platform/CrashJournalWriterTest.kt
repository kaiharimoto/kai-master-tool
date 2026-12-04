package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashFingerprint
import com.kaiharimoto.mastertool.core.crash.CrashJournal
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The crash journal written (`K.md` §3½): a caught crash, an unclean end once, native reports without their environment, 200 kept. */
class CrashJournalWriterTest {
    private val data = Files.createTempDirectory("crashes").toFile()

    @AfterTest
    fun clean() {
        data.deleteRecursively()
        CrashScene.page = { "" }
        CrashScene.running = { emptyList() }
    }

    private fun entries() = CrashJournalWriter.entries(data)

    @Test
    fun aCaughtCrashIsKeptWithWhatRanAndTheLog() {
        CrashScene.page = { "Builder" }
        CrashScene.running = { listOf("crew c1: t2 (writer) working") }
        val error = IllegalStateException("boom")
        CrashJournalWriter.caught(data, error, "1.2.16", "Neue Master Tool 1.2.16 · Linux", "2026-12-04 01:00:00", (1..300).map { "line $it" })
        val e = entries().single()
        assertEquals(CrashEntry.CAUGHT, e.kind)
        assertEquals("Builder", e.page)
        assertEquals(listOf("crew c1: t2 (writer) working"), e.running)
        assertEquals(200, e.log.size)
        assertEquals("line 300", e.log.last())
        assertEquals(CrashFingerprint.ofTrace(error.stackTraceToString()).id, e.id)
        assertTrue(e.fingerprint.startsWith("java.lang.IllegalStateException @ com.kaiharimoto."), e.fingerprint)
    }

    @Test
    fun aSceneThatHangsOrThrowsNeverCostsTheEntry() {
        CrashScene.page = { Thread.sleep(5_000); "never" }
        CrashScene.running = { error("broken") }
        val t0 = System.currentTimeMillis()
        CrashJournalWriter.caught(data, RuntimeException("x"), "1.2.16", "sys", "", emptyList())
        assertTrue(System.currentTimeMillis() - t0 < 3_000, "the handler waited on the scene")
        val e = entries().single()
        assertEquals("", e.page)
        assertEquals(emptyList(), e.running)
    }

    @Test
    fun anUncleanEndIsWrittenOnceAtLaunch() {
        val last = CrashJournal.lastRun("2026-12-04 01:00:00  started · Neue Master Tool 1.2.15 · Windows 11\n2026-12-04 01:01:00  memory heap 9 MB · study: chapter 4\n")
        CrashJournalWriter.atLaunch(data, last, "1.2.16", "sys", emptyList())
        CrashJournalWriter.atLaunch(data, last, "1.2.16", "sys", emptyList())
        val e = entries().single()
        assertEquals(CrashEntry.UNCLEAN, e.kind)
        assertEquals("1.2.15", e.version, "the version the log named, not this launch's")
        assertEquals("2026-12-04 01:00:00", e.session)
        assertTrue(e.log.any { "chapter 4" in it })
        // A run that closed owes nothing.
        val other = Files.createTempDirectory("crashes2").toFile()
        CrashJournalWriter.atLaunch(other, CrashJournal.lastRun("2026-12-04 01:00:00  started · x\n2026-12-04 02:00:00  closed · y\n"), "1.2.16", "sys", emptyList())
        assertTrue(CrashJournalWriter.entries(other).isEmpty())
        other.deleteRecursively()
    }

    @Test
    fun aNativeReportIsAdoptedWithoutItsEnvironment() {
        val place = Files.createTempDirectory("cwd").toFile()
        File(place, "hs_err_pid4242.log").writeText(
            "#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x1\n# Problematic frame:\n# C  [skiko.dll+0x1a]  draw+0x4\n\n" +
                "java_command: com.kaiharimoto.neue.MainKt\n\nEnvironment Variables:\nANTHROPIC_API_KEY=sk-ant-PLANTED\nPATH=C:\\x\n\nSystem:\nOS: Windows\n",
        )
        File(place, "hs_err_pid7.log").writeText("# Problematic frame:\n# C  [other.dll]\njava_command: org.other.App\n")
        CrashJournalWriter.atLaunch(data, null, "1.2.16", "sys", listOf(place))
        val e = entries().single()
        assertEquals(CrashEntry.NATIVE, e.kind)
        assertEquals("hs_err_pid4242.log", e.report)
        val kept = File(data, "crashes/hs_err_pid4242.log").readText()
        assertFalse("sk-ant-PLANTED" in kept || "sk-ant-PLANTED" in e.trace)
        assertTrue("OS: Windows" in kept, kept)
        assertFalse(File(place, "hs_err_pid4242.log").exists(), "moved, not copied")
        assertTrue(File(place, "hs_err_pid7.log").exists(), "another program's report is left alone")
        place.deleteRecursively()
    }

    @Test
    fun theNewest200AreKept() {
        val dir = File(data, CrashJournal.FOLDER).apply { mkdirs() }
        (1..205).forEach { File(dir, "20261201-${it.toString().padStart(6, '0')}.json").writeText(CrashJournal.encode(CrashEntry("caught", it.toLong(), "1.2.16"))) }
        CrashJournalWriter.write(data, CrashEntry("caught", 999, "1.2.16"))
        assertEquals(200, dir.list()!!.count { CrashJournal.isEntry(it) })
        assertFalse(File(dir, "20261201-000001.json").exists(), "the oldest go first")
    }
}
