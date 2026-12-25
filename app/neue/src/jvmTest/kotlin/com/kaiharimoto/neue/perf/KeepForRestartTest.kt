package com.kaiharimoto.neue.perf

import com.kaiharimoto.mastertool.core.async.Background
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.CrashJournalWriter
import com.kaiharimoto.neue.platform.DiagnosticLog
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What the memory guard keeps and writes down before it starts the app again, whichever of its restarts it is. */
class KeepForRestartTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    @Test
    fun aDeckWithUnsavedChangesIsKeptAndNothingThatIsSentSaysItsName() = runBlocking {
        val data = Files.createTempDirectory("guard").toFile()
        withContext(Dispatchers.Main) {
            val h = TestHolders.make(scope)
            h.keepForRestart(data, "9.9 GB")
            assertFalse(File(data, "recovered").exists(), "nothing unsaved, nothing kept")

            h.builder.rename("Lantern Secret")
            h.builder.setCards(Deck(main = List(3) { CardId(900_000_001) }))
            assertTrue(h.builder.dirty)
            h.keepForRestart(data, "9.9 GB")
        }
        // B646: the restart of an idle app keeps it too.
        val kept = File(data, "recovered").listFiles().orEmpty().single()
        assertTrue(kept.name.startsWith("Lantern Secret ") && "900000001" in kept.readText(), kept.name)
        assertTrue(kept.name in File(data, "operator/guard-restart.txt").readText(), "the person is told where")
        // B625: the journal and the log go into a file somebody may send.
        val journal = CrashJournalWriter.entries(data)
        assertEquals(2, journal.size)
        val said = journal.map { it.headline }
        assertTrue(said.any { "unsaved deck kept in the recovered folder" in it }, "$said")
        assertFalse(journal.any { "Lantern" in it.toString() } || DiagnosticLog.lastLines(200).any { "Lantern" in it })
    }

    /** B983: a deck somebody named is theirs before it has a card. */
    @Test
    fun aDeckNamedAndStillEmptyIsKeptToo() = runBlocking {
        val data = Files.createTempDirectory("guard").toFile()
        withContext(Dispatchers.Main) {
            val h = TestHolders.make(scope)
            h.builder.rename("Lantern Plan")
            h.keepForRestart(data, "9.9 GB")
        }
        assertTrue(File(data, "recovered").listFiles().orEmpty().single().name.startsWith("Lantern Plan "))
    }

    /** B626: work that failed is written down by the kind of its error, whose words can quote what somebody typed. */
    @Test
    fun workThatFailedIsWrittenDownWithNoneOfItsWords() {
        DiagnosticLog.watchBackground()
        try {
            Background.failure("made-up work", IllegalStateException("cannot read 'a hidden plan'"))
        } finally {
            Background.report = { _, _ -> }
        }
        val line = DiagnosticLog.lastLines(50).last { "made-up work" in it }
        assertTrue("IllegalStateException" in line && "hidden plan" !in line, line)
        assertTrue("hidden plan" in Background.failed.value!!.what, "the person's own screen says it whole")
    }
}
