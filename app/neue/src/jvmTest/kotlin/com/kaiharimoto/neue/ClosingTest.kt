package com.kaiharimoto.neue

import androidx.compose.runtime.snapshots.Snapshot
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.perf.copyAtCrash
import com.kaiharimoto.neue.perf.keepForRestart
import com.kaiharimoto.neue.perf.keptAs
import com.kaiharimoto.neue.perf.leaveWord
import com.kaiharimoto.neue.perf.restartedNote
import com.kaiharimoto.neue.perf.sayWhatWasLeft
import com.kaiharimoto.neue.platform.DiagnosticLog
import com.kaiharimoto.neue.platform.LastClose
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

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

    /** One that cannot be written then: nobody is left to be told, so the log says it, by its kind, before the app has closed. */
    @Test
    fun aConversationThatCannotBeSavedAsTheAppClosesIsInTheLog() = onTheWindow { h ->
        val input = Json.parseToJsonElement("""{"n":1e400}""") as JsonObject
        withContext(Dispatchers.Main) {
            h.ai.commit(AiSession("s-refused", title = "Lanterns", turns = listOf(ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c", "calculate", input))))))
            DiagnosticLog.event("the test closes")
            h.closing()
            val since = DiagnosticLog.lastLines(200).takeLastWhile { "the test closes" !in it }
            assertEquals(1, since.count { "a conversation could not be saved: " in it && "Exception" in it }, "$since")
            assertTrue(since.none { "Lanterns" in it })
        }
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

    private suspend fun settle() = repeat(20) { Snapshot.sendApplyNotifications(); delay(5) }

    private suspend fun until(so: () -> Boolean) = withTimeout(10_000) { while (!so()) { Snapshot.sendApplyNotifications(); delay(5) } }

    /** Apart from a test's own, which would wait for an offer that stands. */
    private val starts = CoroutineScope(SupervisorJob() + one)

    @AfterTest
    fun over() = starts.cancel()

    /** A start on a phone, or on the desk: what the last run left is said, or is not, and the note that stands. */
    private suspend fun started(h: NeueHolders, data: File, android: Boolean = true): Pair<Job, Note?> {
        val says = starts.launch { h.sayWhatWasLeft(data, android) }
        until { h.neue.note != null || says.isCompleted }
        return says to h.neue.note
    }

    /** B1287: nobody can look in the recovered folder on Android, so an offer that ran out unread is made at the next start again. */
    @Test
    fun onAndroidAnOfferNobodyAnsweredIsMadeAgainAtEveryStart() {
        val data = Files.createTempDirectory("closing").toFile()
        val left = File(data, "operator/guard-restart.txt")
        fun start(android: Boolean, then: suspend (NeueHolders, Note?) -> Unit) = onTheWindow { h ->
            val (says, note) = started(h, data, android)
            then(h, note)
            until { says.isCompleted }
        }
        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        repeat(3) {
            start(android = true) { h, note ->
                assertTrue("Lantern 20261225-101010.ydkx" in assertNotNull(note).message)
                assertNotNull(note.onDismiss)
                h.neue.note = null
            }
            assertTrue(left.isFile, "it ran out, and nobody answered")
        }
        start(android = true) { h, note -> h.neue.dismiss(assertNotNull(note)) }
        assertFalse(left.exists(), "put away by the person")
        start(android = true) { _, note -> assertNull(note) }

        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        start(android = true) { h, note -> h.neue.answer(assertNotNull(note)); h.neue.note = null }
        assertFalse(left.exists(), "opened")

        // Where the folder can be looked in, it is said once as before.
        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        start(android = false) { h, note -> assertNull(assertNotNull(note).onDismiss); h.neue.note = null }
        assertFalse(left.exists())
    }

    /** An old copy is no news where the library holds the same, and opened it lies beside what was saved since. */
    @Test
    fun onAndroidACopyTheLibraryHoldsIsNotOffered() {
        val data = Files.createTempDirectory("closing").toFile()
        val left = File(data, "operator/guard-restart.txt")
        onTheWindow { h ->
            h.recoveryRoot = data
            open(h)
            h.builder.setCards(deck(12580477))
            h.copyAtCrash()
        }
        val copy = File(data, "recovered").listFiles()!!.single().name
        onTheWindow { h ->
            // The library has the deck as it was before, and then with other cards still.
            open(h)
            val (says, before) = started(h, data)
            assertNotNull(before)
            h.neue.note = null
            until { says.isCompleted }
            val since = deck(12580477, 14558127)
            h.deps.deckRepository.save("d1", "Lantern Parade", since)
            h.deps.deckRepository.save("d2", "Another", deck(12580477))
            h.neue.answer(assertNotNull(started(h, data).second, "another deck's cards are not this one"))
            withTimeout(10_000) { while (h.builder.deck != deck(12580477) || h.builder.deckId != null) delay(10) }
            assertEquals(since, assertNotNull(h.deps.deckRepository.byId("d1")).entry.deck, "written over by an old copy")

            leaveWord(data, keptAs(copy))
            h.neue.note = null
            h.deps.deckRepository.save("d1", "Lantern Parade", deck(12580477), extended = JsonObject(mapOf("notes" to JsonPrimitive("Side the lake"))))
            val (also, differs) = started(h, data)
            assertNotNull(differs, "its cards alone are the same")
            h.neue.note = null
            until { also.isCompleted }
            h.deps.deckRepository.save("d1", "Lantern Parade", deck(12580477))
            assertNull(started(h, data).second, "the library holds it")
            assertFalse(left.exists())
        }
    }

    /** Two crashes, and nobody answered in between: the later copy is the one offered, and the first one's note takes nothing from it. */
    @Test
    fun onAndroidTheLaterOfTwoCrashesIsOffered() = onTheWindow { h ->
        val data = Files.createTempDirectory("closing").toFile()
        h.recoveryRoot = data
        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        val first = assertNotNull(started(h, data).second)
        h.builder.rename("Lantern Parade")
        h.builder.setCards(deck(12580477))
        h.copyAtCrash()
        h.neue.dismiss(first)
        settle()
        val note = assertNotNull(started(h, data).second)
        assertTrue("Lantern Parade 20" in note.message, note.message)
    }

    /** What a first start and an update ask stands where the offer does: it goes for them, and comes back after. */
    @Test
    fun onAndroidAnOfferStandsAsideForTheSetupAndTheUpdate() = onTheWindow { h ->
        val data = Files.createTempDirectory("closing").toFile()
        leaveWord(data, keptAs("Lantern 20261225-101010.ydkx"))
        h.neue.startSteps = listOf(StartStep.ART)
        val says = starts.launch { h.sayWhatWasLeft(data, android = true) }
        settle()
        assertNull(h.neue.note, "over the setup's buttons")
        h.neue.startSteps = emptyList()
        until { h.neue.note?.action == "Open" }
        h.updates.dialogOpen = true
        until { h.neue.note == null }
        h.updates.dialogOpen = false
        until { h.neue.note?.action == "Open" }
        h.neue.note = Note("Opened something")
        settle()
        assertEquals("Opened something", h.neue.note?.message, "nor in the way of another's words")
        h.neue.note = null
        until { h.neue.note?.action == "Open" }
        h.neue.dismiss(h.neue.note!!)
        until { says.isCompleted }
        assertNull(h.neue.note)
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

    /** A duel changed a moment ago whose file cannot be written, or whose write never comes back, as on a drive that is dead (B576). */
    @Test
    fun aDuelThatCannotBeWrittenTakesNothingElseWithIt() {
        val linux = System.getProperty("os.name").startsWith("Linux")
        for (hangs in if (linux) listOf(false, true) else listOf(false)) for (auto in listOf(true, false)) onTheWindow { h ->
            h.recoveryRoot = Files.createTempDirectory("closing").toFile()
            h.neue.update { it.copy(autoSave = auto) }
            open(h)
            // Where the duel's half-written file goes (`File.writeWhole`).
            val part = File(Platform.dataDir, "duel/.${Duels.CURRENT}.tmp").also { it.parentFile.mkdirs(); it.delete() }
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
                // Whoever waits at the pipe is let go, and fails: what goes into a pipe is on no disk. It is taken away before it is
                // closed: a write that waited its turn behind that one would come to it with nobody there, and wait for ever. And by
                // itself, since `deleteRecursively` passes a pipe over, being no file and no folder.
                if (hangs) java.io.RandomAccessFile(part, "rw").use { assertTrue(part.delete(), "what stood in the duel's way is gone"); delay(100) }
                part.deleteRecursively()
                // A write that waited behind that one comes after it, and would stand where the next window's pipe goes: this one is last.
                h.duel.game?.let { withTimeout(10_000) { h.duel.saveNow(it) } }
            }
            // A pipe in the duel's own place would keep whoever reads it next for ever.
            val current = File(part.parentFile, Duels.CURRENT)
            assertTrue(!current.exists() || current.isFile, "hangs $hangs, Auto save $auto")
        }
    }

    /** A duel whose file cannot be read, and one whose save had failed before the app closed: both said at the table, tried again as it closes, and named. */
    @Test
    fun aDuelThatWasNotKeptBeforeTheCloseIsNamed() {
        for (held in listOf("duel/${Duels.CURRENT}", "duel/.${Duels.CURRENT}.tmp")) onTheWindow { h ->
            val inTheWay = File(Platform.dataDir, held).also { it.deleteRecursively(); File(it, "x").mkdirs() }
            try {
                h.duel.start(DuelHeader("not-kept", 3, List(2) { SeatSetup("Seat $it", List(40) { 14558127 }) }))
                withTimeout(10_000) { while (h.duel.problem == null) delay(10) }
                assertTrue("This duel is not kept" in h.duel.problem!!, h.duel.problem)
                h.closing()
                assertTrue("not kept in time: the duel" in LastClose.app.words(0, null), held)
            } finally {
                inTheWay.deleteRecursively()
            }
            h.closing()
            assertEquals("closed", LastClose.app.words(0, null), "it was owed still, and is kept now")
            assertTrue("not-kept" in File(Platform.dataDir, "duel/${Duels.CURRENT}").readText())
        }
    }

    /** The slides and the World's editor say themselves where they could not be written, and end well: the last line names them too (B576). */
    @Test
    fun slidesAndAnEditorsTextThatCannotBeWrittenAreNamed() = onTheWindow { h ->
        val world = h.world.create("Sandbox", null)
        h.world.showFile("notes.md")
        val slides = Presentation(h.present.newId(), "Lanterns")
        // A folder with something in it where each one's file goes.
        val held = listOf("present/${slides.id}.json", "world/${world.id}/files/notes.md").onEach { File(Platform.dataDir, "$it/x").mkdirs() }.map { File(Platform.dataDir, it) }
        fun last() = LastClose.app.words(0, null)
        try {
            h.present.create(slides)
            h.world.personEdited("Seven lanterns")
            h.closing()
            assertTrue("not kept in time: the World's editor, the slides" in last(), last())
        } finally {
            held.forEach { it.deleteRecursively() }
        }
        h.closing()
        assertFalse("the slides" in last() || "the World's editor" in last(), last())
        assertEquals("Seven lanterns", held[1].readText())
        assertTrue(held[0].isFile)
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
