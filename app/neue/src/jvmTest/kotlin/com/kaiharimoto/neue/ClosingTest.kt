package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.platform.LastClose
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.perf.keepForRestart
import com.kaiharimoto.neue.perf.restartedNote
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The app closed in the moment before Auto save comes to a changed deck (B702): the deck is kept, by whichever way out. */
class ClosingTest {
    /** The window's one thread: the app is closed on it, and nothing else of the builder's runs meanwhile. */
    private val one = Dispatchers.Default.limitedParallelism(1)

    private fun onTheWindow(library: CoroutineDispatcher = Dispatchers.IO, test: suspend (NeueHolders) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + one)
        try {
            val h = TestHolders.make(scope, library = library)
            withContext(one) { test(h) }
        } finally {
            scope.cancel()
        }
    }

    private fun deck(vararg codes: Int) = Deck(main = codes.map(::CardId), extra = emptyList(), side = emptyList())

    private suspend fun open(h: NeueHolders) {
        h.deps.deckRepository.save("d1", "Lantern Parade", deck(14558127, 27204311))
        h.builder.load("d1")
        withTimeout(10_000) { while (h.builder.deckId != "d1") delay(10) }
    }

    @Test
    fun aDeckChangedAsTheAppClosesIsKeptWhereAutoSaveOwesIt() {
        for (auto in listOf(true, false)) onTheWindow { h ->
            h.recoveryRoot = Files.createTempDirectory("closing").toFile()
            h.neue.update { it.copy(autoSave = auto) }
            open(h)
            h.builder.setCards(deck(12580477))
            h.closing()
            val kept = assertNotNull(h.deps.deckRepository.byId("d1")).entry.deck
            assertEquals(if (auto) deck(12580477) else deck(14558127, 27204311), kept, "Auto save $auto")
            assertEquals(!auto, h.builder.dirty)
            // What was set a moment ago is written too, before the process may end.
            assertEquals(auto, h.deps.preferencesRepository.loadNeue().autoSave)
        }
    }

    private fun copies(h: NeueHolders) = File(h.recoveryRoot, "recovered").listFiles().orEmpty().toList()

    /** B996: with Auto save off the change is in a file beside the library, once, and the next start names it and opens it. */
    @Test
    fun aChangeNobodySavedIsCopiedAsTheAppClosesAndOfferedAtTheNextStart() {
        val data = Files.createTempDirectory("closing").toFile()
        onTheWindow { h ->
            h.recoveryRoot = data
            h.neue.update { it.copy(autoSave = false) }
            open(h)
            h.builder.setCards(deck(12580477))
            h.closing()
            assertEquals(1, copies(h).size)
            h.closing()
            h.keepForRestart(data, "9.9 GB")
            assertEquals(1, copies(h).size)
        }
        val copy = File(data, "recovered").listFiles()!!.single()
        onTheWindow { h ->
            val note = assertNotNull(h.restartedNote(data))
            assertTrue("Your unsaved deck was kept as ${copy.name} in the recovered folder." in note.message, note.message)
            assertEquals("Open", note.action)
            note.onAction()
            withTimeout(10_000) { while (h.builder.deck != deck(12580477)) delay(10) }
            assertEquals("Lantern Parade", h.builder.deckName)
            assertNull(h.builder.deckId, "beside the deck it was made from, never over it")
            assertNull(h.restartedNote(data), "said once")
        }
    }

    /** Only opened, or changed and changed back: the library has it as it stands. */
    @Test
    fun aDeckThatIsAsTheLibraryHasItLeavesNoCopy() = onTheWindow { h ->
        h.recoveryRoot = Files.createTempDirectory("closing").toFile()
        h.neue.update { it.copy(autoSave = false) }
        open(h)
        h.closing()
        h.builder.setCards(deck(12580477))
        h.builder.setCards(deck(14558127, 27204311))
        assertTrue(h.builder.dirty)
        h.closing()
        assertTrue(copies(h).isEmpty())
        assertNull(h.restartedNote(h.recoveryRoot))
        h.builder.rename("Lantern Parade Two")
        h.closing()
        assertEquals(1, copies(h).size, "its name is a change too")
    }

    @Test
    fun aDeckNeverSavedIsKeptAndAnEmptyOneIsNot() = onTheWindow { h ->
        h.neue.update { it.copy(autoSave = true) }
        h.closing()
        assertTrue(h.deps.deckRepository.all().isEmpty())
        h.builder.setCards(deck(12580477))
        h.closing()
        h.closing()
        assertEquals(listOf(deck(12580477)), h.deps.deckRepository.all().map { it.entry.deck })
    }

    /** Another program holds the library: the app closes all the same, a moment later. */
    @Test
    fun aLibraryThatIsHeldNeverKeepsTheWindowOpen() {
        val thread = Executors.newSingleThreadExecutor()
        val held = CountDownLatch(1)
        try {
            onTheWindow(library = thread.asCoroutineDispatcher()) { h ->
                h.neue.update { it.copy(autoSave = true) }
                open(h)
                h.builder.setCards(deck(12580477))
                thread.execute { held.await() }
                val begun = System.nanoTime()
                h.closing(limitMs = 300)
                val took = (System.nanoTime() - begun) / 1_000_000
                // Three quarters of the time are the deck's own, and the rest its copy's.
                assertTrue(took in 200..5_000, "$took ms")
                assertTrue(h.builder.dirty, "what was not written is not said to be saved")
                held.countDown()
            }
        } finally {
            held.countDown()
            thread.shutdown()
        }
    }

    /** Nor does it lose the change, whichever way Auto save stands: the copy is written within the same limit (B996). */
    @Test
    fun aLibraryThatIsHeldLosesNoChange() {
        for (auto in listOf(true, false)) {
            val thread = Executors.newSingleThreadExecutor()
            val held = CountDownLatch(1)
            try {
                onTheWindow(library = thread.asCoroutineDispatcher()) { h ->
                    h.recoveryRoot = Files.createTempDirectory("closing").toFile()
                    h.neue.update { it.copy(autoSave = auto) }
                    open(h)
                    h.builder.setCards(deck(12580477))
                    thread.execute { held.await() }
                    val begun = System.nanoTime()
                    h.closing(limitMs = 1_000)
                    val took = (System.nanoTime() - begun) / 1_000_000
                    assertTrue(took < 5_000, "$took ms")
                    assertEquals(1, copies(h).size, "Auto save $auto")
                    held.countDown()
                }
            } finally {
                held.countDown()
                thread.shutdown()
            }
        }
    }

    /** A duel changed a moment ago whose file cannot be written, or whose write never comes back, as on a drive that is dead (B576). */
    @Test
    fun aDuelThatCannotBeWrittenTakesNothingElseWithIt() {
        val linux = System.getProperty("os.name").startsWith("Linux")
        for (hangs in if (linux) listOf(false, true) else listOf(false)) for (auto in listOf(true, false)) onTheWindow { h ->
            h.recoveryRoot = Files.createTempDirectory("closing").toFile()
            h.neue.update { it.copy(autoSave = auto) }
            open(h)
            val part = File(Platform.dataDir, "duel/${Duels.CURRENT}.tmp").also { it.parentFile.mkdirs(); it.deleteRecursively() }
            // A pipe nobody reads: whoever opens it to write waits for ever.
            if (hangs) assertEquals(0, ProcessBuilder("mkfifo", part.path).start().waitFor()) else assertTrue(part.mkdirs())
            try {
                h.duel.start(DuelHeader("closing", 3, List(2) { SeatSetup("Seat $it", List(40) { 14558127 }) }))
                h.builder.setCards(deck(12580477))
                val begun = System.nanoTime()
                h.closing(limitMs = 1_500)
                val took = (System.nanoTime() - begun) / 1_000_000
                val how = "hangs $hangs, Auto save $auto"
                assertTrue(took < 5_000, "$how: $took ms")
                if (auto) assertEquals(deck(12580477), assertNotNull(h.deps.deckRepository.byId("d1")).entry.deck, how) else assertEquals(1, copies(h).size, how)
                assertEquals(auto, h.deps.preferencesRepository.loadNeue().autoSave, how)
                assertTrue("not kept in time: the duel" in LastClose.app.words(0, null), how)
            } finally {
                if (hangs) {
                    // Whoever waits at the pipe is let go, and puts it in the duel's place: gone from there too, or the next to read
                    // that waits for ever in its turn.
                    val current = File(part.parentFile, Duels.CURRENT)
                    java.io.RandomAccessFile(part, "rw").use { withTimeout(10_000) { while (part.exists()) delay(20) } }
                    withTimeout(10_000) { while (!current.exists()) delay(20) }
                    assertTrue(current.delete())
                }
                part.deleteRecursively()
            }
        }
    }

    /** Every way the desktop app is left keeps what waits first: the window's close, Quit, a restart and both updates. */
    @Test
    fun everyWayOutGoesThroughIt() {
        fun source(path: String) = File("src/jvmMain/kotlin/com/kaiharimoto/neue/$path").readText()
        val main = source("Main.kt")
        assertEquals(2, Regex("h\\.closing\\(\\)\\s+exit\\(\\)").findAll(main).count(), "the window's close and the Mac's Quit")
        // Before anything of the close can hang (B1181).
        assertEquals(2, Regex("LastResort\\.begin\\(\\)\\s+h\\.closing\\(\\)").findAll(main).count())
        assertEquals(2, Regex("LastResort\\.begin\\(\\)\\s+SecondStart\\.stop\\(\\)").findAll(main).count(), "a quit, and a restart")
        assertTrue(Regex("fun leave\\(\\): Nothing \\{\\s+LastResort\\.begin\\(\\)").containsMatchIn(source("operator/DeskLaunch.jvm.kt")))
        assertTrue(Regex("fun ending\\(\\): String \\{\\s+LastResort\\.begin\\(\\)").containsMatchIn(source("platform/DiagnosticSystem.jvm.kt")), "the system's signal")
        assertTrue(Regex("closeApp = \\{\\s+LastResort\\.begin\\(\\)\\s+SecondStart\\.stop\\(\\)\\s+DeskLaunch\\.beforeExit\\?\\.invoke\\(\\)\\s+exitApplication").containsMatchIn(main), "a restart and the operator's update")
        assertTrue("DeskLaunch.beforeExit = { h.closing() }" in main)
        val update = source("platform/Download.jvm.kt")
        assertFalse("exitProcess" in update, "kai's own Update leaves by DeskLaunch.leave")
        assertEquals(2, Regex("DeskLaunch\\.leave\\(\\)").findAll(update).count())
    }
}
