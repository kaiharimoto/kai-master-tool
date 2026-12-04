package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.crash.CrashFingerprint
import com.kaiharimoto.mastertool.core.crash.ReleaseNotesBook
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.platform.CrashJournalWriter
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** desk_crashes (`K.md` §3½): the fingerprints with their status from a fixture release's notes, an entry whole, paged. */
class OperatorCrashesTest {
    private val desk = FakeDesk()
    private val host = OperatorHost(desk)

    private fun ask(vararg args: Pair<String, Any>) = runBlocking {
        host.call(Part.ToolUse("t", OperatorTools.CRASHES, JsonObject(args.associate { (k, v) -> k to (if (v is Number) JsonPrimitive(v) else JsonPrimitive(v.toString())) })))
    }

    private fun crash(version: String, at: Long, method: String, logLines: Int = 10): CrashEntry {
        val trace = "java.lang.IllegalStateException: boom\n\tat com.kaiharimoto.neue.X.$method(X.kt:${at % 97})\n\tat java.lang.Thread.run(Thread.java:1)"
        val p = CrashFingerprint.ofTrace(trace)
        return CrashEntry(CrashEntry.CAUGHT, at, version, trace = trace, fingerprint = p.key, id = p.id, headline = "boom", log = (1..logLines).map { "log line $it " + "x".repeat(100) })
    }

    @Test
    fun theListSaysFixedBackAndNew() {
        val fixed = crash("1.2.15", 1_000, "fixed")
        val back = crash("1.2.15", 2_000, "back")
        val fresh = crash("1.2.16", 3_000, "fresh")
        listOf(fixed, crash("1.2.16", 1_500, "fixed").copy(version = "1.2.16"), back, crash("1.2.18", 4_000, "back"), fresh).forEach { CrashJournalWriter.write(desk.data, it) }
        File(desk.data, ReleaseNotesBook.PATH).apply { parentFile.mkdirs() }
            .writeText(ReleaseNotesBook.encode(mapOf("1.2.17" to "- Fixes crash ${fixed.id}\n- Fixes crash ${back.id}")))
        val list = ask().content
        assertTrue("${fixed.id} · fixed in v1.2.17" in list, list)
        assertTrue("${back.id} · back in v1.2.18 (fixed in v1.2.17)" in list, list)
        assertTrue("${fresh.id} · new" in list, list)
        assertTrue("v1.2.15 ×1, v1.2.16 ×1" in list, list)
        assertTrue("3 fingerprints, 5 crashes" in list, list)
    }

    @Test
    fun anEntryComesBackWholeAndPaged() {
        val big = crash("1.2.16", 5_000, "big", logLines = 200)
        CrashJournalWriter.write(desk.data, big)
        val first = ask("fingerprint" to big.id).content
        assertTrue("Fingerprint ${big.id}" in first && "Trace:" in first)
        val next = Regex("""offset=(\d+)""").find(first)!!.groupValues[1].toInt()
        val second = ask("fingerprint" to big.id, "offset" to next).content
        assertTrue("log line 200" in second, second.takeLast(300))
        assertTrue(ask("fingerprint" to "nope").isError)
        assertFalse(FakeDesk.SECRET in first + second)
    }

    @Test
    fun noCrashesSaysSo() {
        assertTrue("No crashes kept" in ask().content)
    }
}
