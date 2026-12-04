package com.kaiharimoto.mastertool.core.crash

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The crash journal's arithmetic (`K.md` §3½): one bug one fingerprint across versions, the unclean end, the cap, the status. */
class CrashJournalTest {
    private fun trace(line: Int, anon: Int = 1, version: String = "1.2.16") = """
java.lang.IllegalStateException: The deck has no main section ($version)
	at com.kaiharimoto.neue.builder.DeckPane.layout(DeckPane.kt:$line)
	at com.kaiharimoto.neue.builder.DeckPane${'$'}draw${'$'}$anon.invoke(DeckPane.kt:${line + 40})
	at androidx.compose.ui.node.LayoutNode.measure(LayoutNode.kt:999)
	at com.kaiharimoto.mastertool.core.layout.DeckFitter.fit(DeckFitter.kt:${line * 2})
	at com.kaiharimoto.mastertool.core.layout.DeckFitter.again(DeckFitter.kt:7)
Caused by: java.lang.ArithmeticException: / by zero
	at com.kaiharimoto.mastertool.core.layout.Grid.cell(Grid.kt:${line + 3})
	... 4 more
""".trimIndent()

    @Test
    fun theSameBugOnTwoVersionsIsOneFingerprint() {
        val a = CrashFingerprint.ofTrace(trace(120, anon = 1, version = "1.2.16"))
        val b = CrashFingerprint.ofTrace(trace(131, anon = 3, version = "1.2.17"))
        assertEquals(a, b)
        assertEquals(
            "java.lang.IllegalStateException @ com.kaiharimoto.neue.builder.DeckPane.layout(DeckPane.kt) > " +
                "com.kaiharimoto.neue.builder.DeckPane\$draw\$n.invoke(DeckPane.kt) > com.kaiharimoto.mastertool.core.layout.DeckFitter.fit(DeckFitter.kt)" +
                " ← java.lang.ArithmeticException",
            a.key,
        )
        assertEquals(10, a.id.length)
        // Another place is another bug.
        assertNotEquals(a, CrashFingerprint.ofTrace(trace(120).replace("DeckPane.layout", "DeckPane.measure")))
    }

    @Test
    fun aCrashThrownInALibraryTakesTheRootCausesFrames() {
        val t = """
java.lang.RuntimeException: wrapped
	at java.base/java.util.concurrent.FutureTask.report(FutureTask.java:122)
Caused by: java.io.IOException: disk full
	at java.base/java.io.FileOutputStream.write(FileOutputStream.java:1)
	at com.kaiharimoto.neue.art.ArtLibrary.save(ArtLibrary.kt:88)
""".trimIndent()
        assertEquals("java.lang.RuntimeException @ com.kaiharimoto.neue.art.ArtLibrary.save(ArtLibrary.kt) ← java.io.IOException", CrashFingerprint.ofTrace(t).key)
    }

    @Test
    fun aNativeReportIsFingerprintedByItsProblematicFrame() {
        val r = "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ff, pid=4242, tid=17\n" +
            "#\n# Problematic frame:\n# C  [skiko-windows-x64.dll+0x1a2b3c]  sk_draw+0x44\n"
        val other = r.replace("0x1a2b3c", "0x999").replace("+0x44", "+0x48")
        assertEquals(CrashFingerprint.ofNative(r), CrashFingerprint.ofNative(other))
        assertEquals("native EXCEPTION_ACCESS_VIOLATION @ C [skiko-windows-x64.dll] sk_draw", CrashFingerprint.ofNative(r).key)
    }

    @Test
    fun aRunWithoutClosedOwesAnUncleanEntryOnce() {
        val log = """
2026-12-03 22:00:00  started · Neue Master Tool 1.2.16 · Windows 11
2026-12-03 22:00:01  memory heap 300 of 4096 MB
2026-12-03 22:30:00  closed · memory heap 310 of 4096 MB
2026-12-04 01:00:00  started · Neue Master Tool 1.2.16 · Windows 11
2026-12-04 01:01:00  memory heap 900 of 4096 MB · study: notes on chapter 4
""".trimIndent()
        val last = CrashJournal.lastRun(log)!!
        assertEquals("2026-12-04 01:00:00", last.session)
        assertFalse(last.closed)
        assertEquals(2, last.lines.size)
        assertTrue(CrashJournal.owesUnclean(last, emptySet()))
        assertFalse(CrashJournal.owesUnclean(last, setOf("2026-12-04 01:00:00")), "an entry already covers it")
        val closed = CrashJournal.lastRun(log + "\n2026-12-04 02:00:00  closed · memory heap 1 of 2 MB")!!
        assertTrue(closed.closed)
        assertFalse(CrashJournal.owesUnclean(closed, emptySet()))
        assertNull(CrashJournal.lastRun(""))
        assertFalse(CrashJournal.owesUnclean(null, emptySet()))
    }

    @Test
    fun theJournalKeepsTheNewest200() {
        val names = (1..205).map { "202612${(1 + it / 100).toString().padStart(2, '0')}-${it.toString().padStart(6, '0')}.json" } + (1..25).map { "hs_err_pid$it.log" } + "notes.txt"
        val gone = CrashJournal.overflow(names)
        assertEquals(5 + 5, gone.size)
        assertTrue(gone.filter { it.endsWith(".json") }.all { it < names.filter(CrashJournal::isEntry).sortedDescending()[199] })
        assertFalse("notes.txt" in gone)
        assertEquals("20261204-010203-2.json", CrashJournal.name("20261204-010203") { it == "20261204-010203.json" })
    }

    @Test
    fun theStatusIsReadFromReleaseNotes() {
        val p = CrashFingerprint.ofTrace(trace(120))
        val notes = mapOf(
            "1.2.17" to "- Fixed the deck pane.\n- Fixes crash ${p.id}.",
            "1.2.18" to "- Nothing about crashes.",
        )
        assertEquals("new", CrashStatus.of(p.id, p.key, listOf("1.2.16"), emptyMap()))
        assertEquals("fixed in v1.2.17", CrashStatus.of(p.id, p.key, listOf("1.2.15", "1.2.16"), notes))
        assertEquals("back in v1.2.18 (fixed in v1.2.17)", CrashStatus.of(p.id, p.key, listOf("1.2.16", "1.2.18"), notes))
        assertEquals("fixed in v1.2.17", CrashStatus.of(p.id, p.key, listOf("1.2.16"), mapOf("1.2.17" to "Fixes crash `${p.id}`")))
        assertEquals("new", CrashStatus.of("other12345", "x", listOf("1.2.16"), notes))
    }

    @Test
    fun releaseNotesAreKeptAndMerged() {
        val a = ReleaseNotesBook.decode(ReleaseNotesBook.encode(mapOf("1.2.16" to "old")))
        assertEquals(mapOf("1.2.16" to "old", "1.2.17" to "new"), ReleaseNotesBook.merge(a, mapOf("1.2.17" to "new")))
        assertEquals(emptyMap(), ReleaseNotesBook.decode("not json"))
    }
}
