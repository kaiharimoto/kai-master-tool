package com.kaiharimoto.neue

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.perf.copyAtCrash
import com.kaiharimoto.neue.perf.keepForRestart
import com.kaiharimoto.neue.perf.keptAs
import com.kaiharimoto.neue.perf.leaveWord
import com.kaiharimoto.neue.perf.sayWhatWasLeft
import com.kaiharimoto.neue.perf.restartedNote
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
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
        }
    }

    /** One place for a note: another's takes it, and the offer comes back once that one is gone. It is let go of when it was answered. */
    @Test
    fun anOfferAnotherNoteTookThePlaceOfComesBack() = onTheWindow { h ->
        val data = Files.createTempDirectory("closing").toFile()
        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        val left = File(data, "operator/guard-restart.txt")
        suspend fun until(so: () -> Boolean) = withTimeout(10_000) { while (!so()) { Snapshot.sendApplyNotifications(); delay(5) } }
        fun offered() = h.neue.note?.action == "Open"
        h.neue.note = Note("Neue closed after an error last time")
        val says = CoroutineScope(currentCoroutineContext()).launch { h.sayWhatWasLeft(data) }
        delay(100)
        assertFalse(offered(), "the other is read first")
        h.neue.note = null
        until(::offered)
        h.neue.note = Note("Opened something")
        // As a frame does.
        Snapshot.sendApplyNotifications()
        delay(100)
        assertTrue(left.isFile, "not answered")
        h.neue.note = null
        until(::offered)
        h.neue.note = null
        until { says.isCompleted }
        assertFalse(left.exists(), "said, and let go of")
    }

    /** An activity ended and opened again in one process begins it anew while its note stands: that note is the offer, and there is one. */
    @Test
    fun anOfferBegunAgainWhileItStandsIsMadeOnce() = onTheWindow { h ->
        val data = Files.createTempDirectory("closing").toFile()
        val left = File(data, "operator/guard-restart.txt")
        suspend fun settle() = repeat(20) { Snapshot.sendApplyNotifications(); delay(5) }
        val own = CoroutineScope(currentCoroutineContext())
        // Answered by the press, and also where the copy cannot be read, which is said and stands.
        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        val first = own.launch { h.sayWhatWasLeft(data) }
        settle()
        first.cancel()
        val again = own.launch { h.sayWhatWasLeft(data) }
        settle()
        val note = assertNotNull(h.neue.note)
        h.neue.answer(note)
        settle()
        assertTrue("could not be read" in assertNotNull(h.neue.note).message, h.neue.note!!.message)
        assertTrue(again.isCompleted && !left.exists())
        h.neue.note = null
        settle()
        assertNull(h.neue.note, "offered once")
    }

    /** A crash in the window: Auto save's moment does not come any more, and nobody is asked whether the library has the deck. */
    @Test
    fun aDeckNobodySavedIsCopiedAtACrash() {
        val thread = Executors.newSingleThreadExecutor()
        val held = CountDownLatch(1)
        try {
            for (auto in listOf(true, false)) onTheWindow(library = thread.asCoroutineDispatcher()) { h ->
                h.recoveryRoot = Files.createTempDirectory("closing").toFile()
                h.neue.update { it.copy(autoSave = auto) }
                open(h)
                h.copyAtCrash()
                assertTrue(copies(h).isEmpty(), "nothing is unsaved")
                h.builder.setCards(deck(12580477))
                h.builder.rename("Zoë 日本: ${"é".repeat(300)}")
                if (!auto) thread.execute { held.await() }
                val begun = System.nanoTime()
                h.copyAtCrash()
                h.copyAtCrash()
                assertTrue(System.nanoTime() - begun < 2_000_000_000, "the library is not waited for")
                assertEquals(1, copies(h).size)
                // By the word of it, since a machine that speaks no language writes a file's name in question marks.
                val said = assertNotNull(h.restartedNote(h.recoveryRoot)).message
                assertTrue("as Zoë 日本  éé" in said && said.encodeToByteArray().size < 300, said)
            }
        } finally {
            held.countDown()
            thread.shutdown()
        }
    }

    /** Both ends of a crash go through it, once the crash is written down. */
    @Test
    fun everyCrashCopiesTheDeck() {
        val app = File("../androidApp/src/main/kotlin/com/kaiharimoto/mastertool/MasterToolApplication.kt").readText()
        assertTrue(Regex("holders\\?\\.copyAtCrash\\(\\)\\s+previousHandler\\?\\.uncaughtException").containsMatchIn(app))
        val main = File("src/jvmMain/kotlin/com/kaiharimoto/neue/Main.kt").readText()
        assertEquals(2, Regex("Platform\\.writeCrash\\(error\\)\\s+DeskLaunch\\.atCrash\\?\\.invoke\\(\\)").findAll(main).count())
        assertEquals(2, Regex("Platform\\.writeCrash\\(").findAll(main).count())
        assertTrue("DeskLaunch.atCrash = { h.copyAtCrash() }" in main)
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

    /** Every way the desktop app is left keeps what waits first: the window's close, Quit, a restart and both updates. */
    @Test
    fun everyWayOutGoesThroughIt() {
        fun source(path: String) = File("src/jvmMain/kotlin/com/kaiharimoto/neue/$path").readText()
        val main = source("Main.kt")
        assertEquals(2, Regex("h\\.closing\\(\\)\\s+exit\\(\\)").findAll(main).count(), "the window's close and the Mac's Quit")
        assertTrue(Regex("closeApp = \\{\\s+SecondStart\\.stop\\(\\)\\s+DeskLaunch\\.beforeExit\\?\\.invoke\\(\\)\\s+exitApplication").containsMatchIn(main), "a restart and the operator's update")
        assertTrue("DeskLaunch.beforeExit = { h.closing() }" in main)
        val update = source("platform/Download.jvm.kt")
        assertFalse("exitProcess" in update, "kai's own Update leaves by DeskLaunch.leave")
        assertEquals(2, Regex("DeskLaunch\\.leave\\(\\)").findAll(update).count())
    }
}
