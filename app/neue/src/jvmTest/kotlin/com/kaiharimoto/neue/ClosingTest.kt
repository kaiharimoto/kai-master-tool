package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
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
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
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

    /** B478: what Ai said last is on its way to the disk as the app closes, on the very thread that would write it. */
    @Test
    fun aConversationSavedAsTheAppClosesIsKept() = onTheWindow { h ->
        val turns = listOf(ChatTurn.user("How many lanterns?"), ChatTurn.assistant("There are three."))
        // On the thread Ai's saves are made on, as the window closes: held by the close, it writes none of them.
        withContext(Dispatchers.Main) {
            h.ai.commit(AiSession("s-closing", turns = turns.take(1)))
            h.ai.commit(AiSession("s-closing", turns = turns))
            h.closing()
        }
        assertEquals("There are three.", assertNotNull(h.ai.files.loadSession("s-closing")).turns.last().text)
    }

    /** A Stop, and the app closed at once: the swarm's log says that its run is over, though it waits for the conversation first. */
    @Test
    fun aSwarmStoppedAsTheAppClosesStaysStopped() = onTheWindow { h ->
        h.ai.crews.begin("s-stopped", RunProfile.preset(RunProfile.FREE_HAND))
        h.ai.commit(AiSession("s-stopped", turns = listOf(ChatTurn.user("Count them"), ChatTurn.assistant("Two so far"))))
        // A slow disk: the log's one thread is at it still as the app closes.
        val saved = h.ai.saved
        h.ai.saved = { delay(400); saved() }
        h.ai.crews.rootDone("s-stopped", "stopped")
        val begun = System.nanoTime()
        withTimeout(5_000) { while (!h.ai.crews.of("s-stopped").ended) delay(5) }
        h.closing()
        assertTrue(System.nanoTime() - begun < 4_000_000_000, "it waited for a thread it holds itself")
        val logs = File(File(h.ai.files.root, CrewLog.FOLDER), "s-stopped").listFiles().orEmpty().filter { it.name.startsWith("log-") }
        assertTrue(logs.any { f -> CrewLog.read(f.readText()).any { it.state == CrewEntry.OVER } }, "it would be taken up again")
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
                assertTrue(took in 250..5_000, "$took ms")
                assertTrue(h.builder.dirty, "what was not written is not said to be saved")
                held.countDown()
            }
        } finally {
            held.countDown()
            thread.shutdown()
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
