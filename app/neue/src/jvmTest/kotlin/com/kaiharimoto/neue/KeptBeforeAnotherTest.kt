package com.kaiharimoto.neue

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ydk.JvmZlib
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.builder.KeepUnsaved
import com.kaiharimoto.neue.pages.DecksPage
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.versions.VersionsDialog
import java.util.UUID
import kotlin.coroutines.CoroutineContext
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** What stands on the builder is saved before another deck takes its place (B162): nothing here waits for Auto save's own turn. */
@OptIn(ExperimentalTestApi::class)
class KeptBeforeAnotherTest {
    /** The builder's one thread, as the window's is in the app. */
    private val window = Dispatchers.Default.limitedParallelism(1)
    private val scope = CoroutineScope(SupervisorJob() + window)

    @AfterTest
    fun finish() = scope.cancel()

    /** The decks' ids: a run's own, since every test of the process shares one data folder and the versions in it. */
    private val a = "a-" + UUID.randomUUID()
    private val b = "b-" + UUID.randomUUID()

    private fun cards(vararg ids: Int) = Deck(main = ids.map(::CardId))

    /** Two saved decks, [a] on the builder with a change not saved. */
    private fun changed(auto: Boolean, library: CoroutineDispatcher = Dispatchers.IO, opened: (JdbcSqliteDriver) -> Unit = {}): NeueHolders {
        val h = TestHolders.make(scope, picked = ImportedFile("Third.ydk", CODE), opened = opened, library = library)
        h.neue.update(persist = false) { it.copy(autoSave = auto) }
        runBlocking {
            h.deps.deckRepository.save(a, "First", cards(LANTERN, MARSH), null)
            h.deps.deckRepository.save(b, "Second", cards(REED), null)
        }
        runBlocking { h.builder.opened(a) }
        poolSaid(h)
        h.builder.setCards(cards(LANTERN))
        return h
    }

    /** The pool has said it could not be reached, as it always does here: said later, it takes the place of the words a test waits for. */
    private fun poolSaid(h: NeueHolders) = until { h.builder.toast != null }

    /** Looked at on the builder's own thread: from another a deck is seen half opened, or half begun, and an edit made then is lost. */
    private fun until(what: () -> Boolean) = runBlocking { withTimeout(10_000) { while (!withContext(window) { what() }) delay(10) } }

    private fun stored(h: NeueHolders, id: String): StoredDeck? = runBlocking { h.deps.deckRepository.byId(id) }

    private fun main(h: NeueHolders, id: String) = stored(h, id)?.entry?.deck?.main?.size

    @Test
    fun aDeckOpenedKeepsWhatAutoSaveStillOwes() {
        val h = changed(auto = true)
        h.builder.load(b)
        until { h.builder.deckId == b }
        assertEquals(1, main(h, a))
        assertEquals(1, main(h, b))
    }

    @Test
    fun aNewDeckAndAnImportKeepItUnderItsOwnNameAndId() {
        val fresh = changed(auto = true)
        fresh.builder.newDeck()
        until { fresh.builder.deckId == null }
        assertEquals(1, main(fresh, a))
        assertEquals("First", stored(fresh, a)!!.entry.name)
        val import = changed(auto = true)
        import.builder.adoptDeck(cards(REED, REED), "Imported")
        until { import.builder.deckId == null }
        assertEquals(1, main(import, a))
        assertEquals("First", stored(import, a)!!.entry.name)
        assertEquals("Imported", import.builder.deckName)
        assertNull(import.builder.deckId)
    }

    /** B983: two decks were named, with no card in them yet, and were gone when the next was begun. */
    @Test
    fun aDeckSomebodyNamedIsKeptBeforeItHasACard() {
        val h = changed(auto = true)
        fun names() = runBlocking { h.deps.deckRepository.all() }.map { it.entry.name }.toSet()
        h.builder.newDeck()
        until { h.builder.deckId == null }
        h.builder.rename("Herons")
        h.builder.newDeck()
        // The new deck there too, and not only this one in the library: what is typed before that is still this one's.
        until { "Herons" in names() && h.builder.deckId == null }
        // One nobody named, or only looked at the name of, leaves nothing behind.
        h.builder.rename(" ")
        h.builder.newDeck()
        h.builder.load(b)
        until { h.builder.deckId == b }
        assertEquals(setOf("First", "Second", "Herons"), names())
        // With Auto save off it is asked about, as a deck with cards is.
        h.neue.update(persist = false) { it.copy(autoSave = false) }
        h.builder.newDeck()
        h.builder.rename("Kilns")
        h.builder.load(b)
        assertEquals("Kilns", h.builder.asking?.name)
    }

    /** B870: a web page saved as a deck, or an empty file, was an empty deck in the place of the one that stood there. */
    @Test
    fun aFileWithNoDeckInItTakesNobodysPlaceAndSaysWhy() {
        val page = ImportedFile("page.ydk", "<!DOCTYPE html>\n<html>Not found</html>\n")
        val h = TestHolders.make(scope, picked = page)
        poolSaid(h)
        h.neue.update(persist = false) { it.copy(autoSave = false) }
        h.builder.adoptDeck(cards(LANTERN, MARSH), "Never saved")
        until { h.builder.deckName == "Never saved" }
        h.builder.importFromFile()
        until { h.builder.toast?.message?.startsWith("\u201cpage.ydk\u201d") == true }
        assertEquals("\u201cpage.ydk\u201d holds no cards: 2 lines in it could not be read. Your deck is as it was.", h.builder.toast?.message)
        assertEquals("Never saved", h.builder.deckName)
        assertEquals(2, h.builder.deck.main.size)
        assertNull(h.builder.asking)
    }

    /** Every way another deck comes, but a deck of a web, which saves whatever it leaves without a question. */
    private val ways: Map<String, (NeueHolders) -> Unit> = mapOf(
        "a new deck" to { h -> h.builder.newDeck() },
        "a deck opened" to { h -> h.builder.load(b) },
        "a file" to { h -> h.builder.importFromFile() },
        "a code" to { h -> h.builder.importFrom("Scanned deck", JvmZlib) { CODE } },
    )

    private fun size(h: NeueHolders) = h.builder.deck.main.size

    /** B624: with Auto save off a changed deck went with New deck, and the undo with the next one opened. */
    @Test
    fun aSavedDeckIsSavedBeforeAnyOtherWithAutoSaveOffAndOn() {
        for (auto in listOf(true, false)) for ((way, takes) in ways) {
            val h = changed(auto)
            takes(h)
            until { h.builder.deckId != a }
            assertEquals(1, main(h, a), "$way, Auto save $auto")
            assertNull(h.builder.asking, way)
            h.builder.load(b)
            until { h.builder.deckId == b || h.builder.asking != null }
            assertEquals(1, main(h, a), "$way and another, Auto save $auto")
        }
    }

    /** A deck never saved, with Auto save off, is the person's to keep or let go, whatever is to take its place. */
    @Test
    fun aDeckNeverSavedIsAskedAboutBeforeAnyOther() {
        for ((way, takes) in ways) for (answer in listOf(null, false, true)) {
            val h = changed(auto = false)
            h.builder.newDeck()
            until { h.builder.deckId == null }
            h.builder.rename("Never saved")
            h.builder.setCards(cards(LANTERN, MARSH, REED, REED))
            takes(h)
            until { h.builder.asking != null }
            assertEquals("Never saved" to 4, h.builder.asking!!.name to size(h), way)
            if (answer == null) h.builder.stay() else h.builder.answer(answer)
            if (answer != null) until { size(h) != 4 }
            assertNull(h.builder.asking, way)
            assertEquals(answer == null, size(h) == 4 && h.builder.deckName == "Never saved", way)
            val kept = runBlocking { h.deps.deckRepository.all() }.filter { it.entry.name == "Never saved" }
            assertEquals(if (answer == true) listOf(4) else emptyList(), kept.map { it.entry.deck.main.size }, "$way, $answer")
        }
    }

    /** The library's thread, held up at will: what is asked of it meanwhile waits. */
    private class Library : CoroutineDispatcher() {
        private val waiting = mutableListOf<Runnable>()
        private var held = false

        override fun dispatch(context: CoroutineContext, block: Runnable) = synchronized(waiting) {
            if (held) waiting += block else Dispatchers.IO.dispatch(context, block)
        }

        fun asked() = synchronized(waiting) { waiting.isNotEmpty() }

        fun hold() = synchronized(waiting) { held = true }

        fun release() = synchronized(waiting) {
            held = false
            waiting.forEach { Dispatchers.IO.dispatch(kotlin.coroutines.EmptyCoroutineContext, it) }
            waiting.clear()
        }
    }

    /** A library that keeps one errand of its own, the next one asked of it, back until it is let go. */
    private class SlowOnce : CoroutineDispatcher() {
        private val late = mutableListOf<Runnable>()
        private var next = false

        override fun dispatch(context: CoroutineContext, block: Runnable) = synchronized(late) {
            if (next) {
                next = false
                late += block
            } else {
                Dispatchers.IO.dispatch(context, block)
            }
        }

        fun keepNext() = synchronized(late) { next = true }

        fun kept() = synchronized(late) { late.isNotEmpty() }

        fun letGo() = synchronized(late) {
            assertEquals(1, late.size, "one errand was kept back")
            Dispatchers.IO.dispatch(kotlin.coroutines.EmptyCoroutineContext, late.removeAt(0))
        }
    }

    /** B1099: the first errand of [first] ends after all of [last]'s; [there] once the last one stands here, and still when the first has ended too. */
    private fun lastAskedStands(auto: Boolean, first: (NeueHolders) -> Unit, last: (NeueHolders) -> Unit, there: (NeueHolders) -> Boolean): NeueHolders {
        val library = SlowOnce()
        val h = changed(auto, library)
        runBlocking {
            withContext(window) {
                library.keepNext()
                first(h)
                last(h)
            }
        }
        until { there(h) }
        library.letGo()
        runBlocking { delay(300) }
        assertTrue(runBlocking { withContext(window) { there(h) } }, "on the builder: ${h.builder.deckName}")
        assertEquals(1, main(h, a), "what stood there is kept")
        assertEquals(1, main(h, b))
        return h
    }

    @Test
    fun theDeckAskedForLastStandsHoweverLateTheOnesBeforeItAre() {
        for (auto in listOf(true, false)) {
            val second = { h: NeueHolders -> h.builder.deckId == b && size(h) == 1 }
            lastAskedStands(auto, { it.builder.newDeck() }, { it.builder.load(b) }, second)
            lastAskedStands(auto, { it.builder.adoptDeck(cards(REED, REED), "Imported") }, { it.openDeck(b) }, second)
            // The other way about: the deck that is slow to be read is not put over the new one.
            lastAskedStands(auto, { it.builder.load(b) }, { it.builder.newDeck() }) { h -> h.builder.deckId == null && size(h) == 0 }
        }
    }

    /** The deck is saved and the other one is still being read when a third is asked for. */
    @Test
    fun aDeckStillBeingReadIsNotPutOverTheOneAskedForAfterIt() {
        val library = Library()
        val h = changed(auto = true, library)
        val read = whileRead(h, library, b) { h.builder.newDeck() }
        until { h.builder.deckId == null }
        runBlocking { delay(300) }
        assertEquals(null to 0, h.builder.deckId to size(h))
        assertFalse(read.isCompleted, "nobody is told that it is there")
    }

    private fun onWindow(does: () -> Unit) = runBlocking { withContext(window) { does() } }

    /** The errand kept back is let go, and what comes of it has come. */
    private fun SlowOnce.ends() {
        letGo()
        runBlocking { delay(300) }
    }

    /** The question's answer saves the deck late, and the deck opened since stays. */
    @Test
    fun anAnswerThatEndsLatePutsNothingOverTheDeckOpenedSince() {
        val library = SlowOnce()
        val h = asked(library)
        onWindow {
            library.keepNext()
            h.builder.answer(save = true)
        }
        until { library.kept() }
        h.openDeck(b)
        until { h.builder.deckId == b }
        library.ends()
        assertEquals(b to 1, h.builder.deckId to size(h))
        assertEquals(4, runBlocking { h.deps.deckRepository.all() }.single { it.entry.name == "Never saved" }.entry.deck.main.size)
    }

    /** The deck was read, what was edited meanwhile is being saved, and a third is asked for: the third stands. */
    @Test
    fun aDeckReadBeforeAThirdWasAskedForIsNotPutOverIt() {
        val library = SlowOnce()
        val h = changed(auto = false, library)
        runBlocking { assertTrue(h.builder.keepStanding()) }
        onWindow {
            library.keepNext()
            h.builder.load(b)
        }
        until { library.kept() }
        onWindow {
            h.builder.setCards(cards(LANTERN, MARSH, REED, REED))
            library.keepNext()
        }
        library.letGo()
        until { library.kept() }
        h.builder.newDeck()
        until { h.builder.deckId == null }
        library.ends()
        assertEquals(null to 0, h.builder.deckId to size(h))
        assertEquals(4, main(h, a))
    }

    /** B1143: asked back to the deck that still stands, the one being read does not come, from the web's step or from Decks. */
    @Test
    fun askedBackToTheOpenDeckTheOneOnItsWayDoesNotCome() {
        val library = Library()
        val h = changed(auto = true, library)
        val read = whileRead(h, library, b) { h.openDeck(a) }
        runBlocking { delay(300) }
        assertEquals(a to 1, h.builder.deckId to size(h))
        assertFalse(read.isCompleted)
    }

    /** What the app puts here of its own accord takes no place that somebody asked for, before it or after it. */
    @Test
    fun theAppsOwnLoadGivesWayToADeckSomebodyAskedFor() {
        for (own in listOf<(NeueHolders) -> Unit>({ it.builder.offer(a) }, { it.builder.gone("nowhere") }, { it.builder.gone(null) })) {
            val library = SlowOnce()
            val h = changed(auto = false, library)
            runBlocking { assertTrue(h.builder.keepStanding()) }
            onWindow {
                library.keepNext()
                h.openDeck(b)
                own(h)
            }
            until { library.kept() }
            runBlocking { delay(100) }
            library.ends()
            assertEquals(b to 1, h.builder.deckId to size(h))
        }
        // Asked for while the app's own is being read, and an edit made meanwhile.
        for (since in listOf<(NeueHolders) -> Unit>({ it.builder.newDeck() }, { it.builder.setCards(cards(REED, REED)) })) {
            val library = SlowOnce()
            val h = changed(auto = false, library)
            runBlocking { assertTrue(h.builder.keepStanding()) }
            onWindow {
                library.keepNext()
                h.builder.offer(b)
                since(h)
            }
            until { library.kept() }
            library.ends()
            assertTrue(h.builder.deckId != b)
        }
    }

    /** Nobody asked for another: what the app offers comes, and a deck gone gives its place. */
    @Test
    fun theAppsOwnLoadComesWhenNobodyAsked() {
        val h = changed(auto = false)
        onWindow { h.builder.offer(b) }
        runBlocking { delay(300) }
        assertEquals(a to true, h.builder.deckId to h.builder.dirty, "not over what is not saved")
        runBlocking { assertTrue(h.builder.keepStanding()) }
        onWindow { h.builder.offer(b) }
        until { h.builder.deckId == b }
        onWindow { h.builder.gone(a) }
        until { h.builder.deckId == a }
        onWindow { h.builder.gone(null) }
        until { h.builder.deckId == null }
    }

    /** B1143: with Auto save off a save that ended late went on to write the deck that had come since. */
    @Test
    fun aLateSaveWritesNoDeckButTheOneItWasAskedFor() {
        val library = SlowOnce()
        val h = changed(auto = false, library)
        onWindow {
            library.keepNext()
            h.builder.newDeck()
            h.builder.adoptDeck(cards(REED, REED), "Imported")
        }
        until { h.builder.deckName == "Imported" }
        library.ends()
        assertEquals(setOf("First", "Second"), runBlocking { h.deps.deckRepository.all() }.map { it.entry.name }.toSet())
        assertEquals(Triple(null, 2, true), Triple(h.builder.deckId, size(h), h.builder.dirty))

        val other = SlowOnce()
        val edited = changed(auto = false, other)
        onWindow {
            other.keepNext()
            edited.builder.newDeck()
            edited.builder.load(b)
        }
        until { edited.builder.deckId == b && size(edited) == 1 }
        edited.builder.setCards(cards(REED, REED, REED))
        other.ends()
        assertEquals(1, main(edited, b), "the edit is the person's to save")
        assertEquals(Triple(b, 3, true), Triple(edited.builder.deckId, size(edited), edited.builder.dirty))
    }

    /** [a] saved as it stands, and [id] asked of a library that is busy; what [meanwhile] does is done before it answers. What is given ends once [id] stands here whole. */
    private fun whileRead(h: NeueHolders, library: Library, id: String, meanwhile: () -> Unit): Deferred<Unit> {
        val there = CompletableDeferred<Unit>()
        runBlocking { assertTrue(h.builder.keepStanding()) }
        library.hold()
        h.builder.load(id) { there.complete(Unit) }
        until { library.asked() }
        meanwhile()
        library.release()
        return there
    }

    @Test
    fun anEditMadeWhileAnotherDeckIsReadIsKept() {
        for (auto in listOf(true, false)) {
            val library = Library()
            val h = changed(auto, library)
            val read = whileRead(h, library, b) { h.builder.setCards(cards(LANTERN, MARSH, REED, REED)) }
            until { read.isCompleted }
            assertEquals(b, h.builder.deckId)
            assertEquals(4 to 1, main(h, a) to size(h), "Auto save $auto")
            assertFalse(h.builder.dirty)

            // A new name alone is an edit too.
            runBlocking { h.builder.opened(a) }
            val again = whileRead(h, library, b) { h.builder.rename("Renamed") }
            until { again.isCompleted }
            assertEquals(b, h.builder.deckId)
            assertEquals("Renamed", stored(h, a)!!.entry.name)
        }
    }

    @Test
    fun anEditMadeWhileAnotherDeckIsReadStaysWhenItCannotBeSaved() {
        lateinit var driver: JdbcSqliteDriver
        val library = Library()
        val h = changed(auto = false, library) { driver = it }
        whileRead(h, library, b) {
            h.builder.setCards(cards(LANTERN, MARSH, REED, REED))
            driver.execute(null, "PRAGMA query_only = ON", 0)
        }
        until { h.builder.toast?.message.orEmpty().startsWith("The deck was not saved: ") }
        assertEquals(Triple(a, 4, true), Triple(h.builder.deckId, size(h), h.builder.canUndo))
    }

    /** Sync and a restored backup read the open deck again: what is edited meanwhile stands, and its undo with it. */
    @Test
    fun theOpenDeckReadAgainIsNotPutOverAnEditMadeMeanwhile() {
        val library = Library()
        val h = changed(auto = false, library)
        whileRead(h, library, a) { h.builder.setCards(cards(LANTERN, MARSH, REED, REED)) }
        runBlocking { delay(300) }
        assertEquals(Triple(4, true, true), Triple(size(h), h.builder.dirty, h.builder.canUndo))
        assertEquals(1, main(h, a), "nor saved unasked")
    }

    /** A deck never saved, with the question about it up: "Discard it" would let it go. */
    private fun asked(library: CoroutineDispatcher = Library()): NeueHolders {
        val h = changed(auto = false, library)
        h.builder.newDeck()
        until { h.builder.deckId == null }
        h.builder.rename("Never saved")
        h.builder.setCards(cards(LANTERN, MARSH, REED, REED))
        h.builder.newDeck()
        until { h.builder.asking != null }
        return h
    }

    @Test
    fun anOldQuestionLetsNoOtherDeckGo() {
        val h = asked()
        // Ai opens another while the question is up.
        h.openDeck(b)
        until { h.builder.deckId == b }
        assertNull(h.builder.asking)
        h.builder.setCards(cards(REED, REED))
        h.builder.answer(save = false)
        runBlocking { delay(300) }
        assertEquals(b to 2, h.builder.deckId to size(h))
    }

    @Test
    fun aDeckSavedSinceItWasAskedAboutIsNotLetGo() {
        val h = asked()
        h.builder.save(quiet = true)
        until { !h.builder.dirty }
        val id = h.builder.deckId!!
        h.builder.setCards(cards(LANTERN))
        h.builder.answer(save = false)
        until { h.builder.deckId == null }
        assertEquals(1, main(h, id))
    }

    /** A save that ends once another deck is there tells of the deck it wrote, and takes nothing owed to the other. */
    @Test
    fun aSaveTellsOfTheDeckItWrote() {
        val library = Library()
        val h = asked(library)
        h.builder.stay()
        val told = mutableListOf<Pair<String, Int>>()
        val covers = mutableListOf<String>()
        h.builder.afterEverySave = { _, name, deck -> told += name to deck.main.size }
        library.hold()
        h.builder.save(quiet = true)
        until { library.asked() }
        h.builder.newDeck(KeepFirst.NEVER)
        h.builder.importFrom("Scanned deck", JvmZlib, { id, _ -> covers += id }) { CODE }
        until { size(h) == 3 }
        library.release()
        until { told.isNotEmpty() }
        assertEquals(listOf("Never saved" to 4), told)
        assertTrue(h.builder.dirty, "the scanned deck is not saved by it")
        runBlocking { assertTrue(h.builder.keepStanding()) }
        assertEquals(listOf(h.builder.deckId), covers.toList<String?>())
    }

    /** What a scanned code owes the deck once it is saved (its covers) goes to that deck, and to no other. */
    @Test
    fun aScannedDeckHearsOfItsOwnFirstSave() {
        val h = changed(auto = false)
        val heard = mutableListOf<String>()
        h.builder.importFrom("Scanned deck", JvmZlib, { id, _ -> heard += id }) { CODE }
        until { h.builder.deckId == null }
        assertEquals(emptyList(), heard)
        h.builder.newDeck()
        until { h.builder.asking != null }
        h.builder.answer(save = true)
        until { size(h) == 0 }
        assertEquals(listOf(runBlocking { h.deps.deckRepository.all() }.single { it.entry.name == "Scanned deck" }.entry.id), heard)
    }

    /** A library that refuses the save keeps nothing, so nothing takes the deck's place, and the person is told why. */
    @Test
    fun aDeckThatCannotBeSavedStaysOnTheBuilder() {
        for (auto in listOf(true, false)) for ((way, takes) in ways + ("a deck of a web" to { h: NeueHolders -> h.openDeck(b) })) {
            lateinit var driver: JdbcSqliteDriver
            val h = changed(auto) { driver = it }
            driver.execute(null, "PRAGMA query_only = ON", 0)
            takes(h)
            // The builder says one thing at a time, and the pool may have something to say after it: the words are asked for
            // where nothing else is under way.
            assertFalse(runBlocking { h.builder.keepStanding() }, way)
            runBlocking { delay(300) }
            assertEquals(Triple(a, 1, true), Triple(h.builder.deckId, size(h), h.builder.dirty), "$way, Auto save $auto")
            driver.execute(null, "PRAGMA query_only = OFF", 0)
            takes(h)
            until { h.builder.deckId != a }
            assertEquals(1, main(h, a), way)
        }
    }

    @Test
    fun aSaveThatFailsSaysSoAndIsNoFirstSave() {
        lateinit var driver: JdbcSqliteDriver
        val h = changed(auto = true) { driver = it }
        h.builder.newDeck()
        until { h.builder.deckId == null }
        h.builder.setCards(cards(LANTERN))
        driver.execute(null, "PRAGMA query_only = ON", 0)
        val said = runBlocking {
            assertFalse(h.builder.keepStanding())
            h.builder.toast?.message.orEmpty()
        }
        assertTrue(said.startsWith("The deck was not saved: "), said)
        assertNull(h.builder.deckId, "a deck that is nowhere has no id")
    }

    /** Ai's own decks: what stands there is saved first, and where it cannot be Ai is told and nothing is put in its place. */
    @Test
    fun aDeckAiMakesSavesTheOneThereFirst() {
        val tools = mapOf(
            "new_deck" to buildJsonObject { put("name", "By Ai"); putJsonArray("main") { add("Raigeki") } },
            "import_deck" to buildJsonObject { put("name", "By Ai"); put("text", CODE) },
        )
        for ((name, input) in tools) {
            lateinit var driver: JdbcSqliteDriver
            val h = changed(auto = false) { driver = it }
            val use = { runBlocking { h.ai.host.run(Part.ToolUse("t-" + UUID.randomUUID(), name, input)) } }
            driver.execute(null, "PRAGMA query_only = ON", 0)
            assertTrue(use().isError, name)
            assertEquals(a to 1, h.builder.deckId to size(h), name)
            driver.execute(null, "PRAGMA query_only = OFF", 0)
            val said = use()
            assertFalse(said.isError, said.content)
            assertEquals(1, main(h, a), name)
            val made = runBlocking { h.deps.deckRepository.all() }.single { it.entry.name == "By Ai" }.entry
            assertEquals(made.id to made.deck, h.builder.deckId to h.builder.deck, name)
            assertTrue(made.id in said.content, said.content)
        }
    }

    @Test
    fun theQuestionIsAnsweredFromItsDialog() = inWindow {
        val h = changed(auto = false)
        h.builder.newDeck()
        waitUntil(timeoutMillis = 10_000) { h.builder.deckId == null }
        h.builder.rename("Never saved")
        h.builder.setCards(cards(LANTERN))
        h.builder.newDeck()
        setContent { NuTheme(NuLook.LIGHT) { KeepUnsaved(h.builder) } }
        waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("“Never saved” has never been saved. A new deck replaces it on the builder.").fetchSemanticsNodes().isNotEmpty() }
        onAllNodesWithText("Save it").onFirst().performClick()
        waitUntil(timeoutMillis = 10_000) { h.builder.deck.main.isEmpty() }
        assertTrue(runBlocking { h.deps.deckRepository.all() }.any { it.entry.name == "Never saved" })
    }

    @Test
    fun aDeletedDeckIsNotBroughtBack() {
        for (next in listOf(b, null)) {
            val h = changed(auto = true)
            runBlocking { h.deps.deckRepository.delete(a) }
            if (next != null) h.builder.load(next, KeepFirst.NEVER) else h.builder.newDeck(KeepFirst.NEVER)
            until { h.builder.deckId == next }
            runBlocking { delay(300) }
            assertNull(stored(h, a))
        }
    }

    @Test
    fun aVersionPutBackKeepsADeckNeverSavedWhateverAutoSaveSays() {
        for (auto in listOf(true, false)) inWindow {
            val h = changed(auto)
            for ((at, deck) in listOf(cards(REED, REED), cards(REED)).withIndex()) h.versions.record(b, deck, "Second", 1_000L * (at + 1), h.builder.index::byId)
            h.builder.newDeck()
            waitUntil(timeoutMillis = 10_000) { h.builder.deckId == null }
            h.builder.rename("Never saved")
            h.builder.setCards(cards(LANTERN, MARSH, REED))
            setContent { NuTheme(NuLook.LIGHT) { VersionsDialog(h, b, "Second") {} } }
            waitUntil(timeoutMillis = 10_000) { onAllNodes(hasText(BACK)).fetchSemanticsNodes().isNotEmpty() }
            onAllNodesWithText(BACK).onFirst().performClick()
            waitUntil(timeoutMillis = 10_000) { h.builder.deckId == b }
            val kept = runBlocking { h.deps.deckRepository.all() }.single { it.entry.name == "Never saved" }
            assertEquals(3, kept.entry.deck.main.size, "auto save $auto")
        }
    }

    /**
     * A window whose effects come back on its own thread, as the app's do. The harness's own dispatcher lets one that read
     * a file end on the thread that read it, and a value set there while the window is being drawn may never be drawn.
     */
    private fun inWindow(block: suspend ComposeUiTest.() -> Unit) = runComposeUiTest(effectContext = StandardTestDispatcher(), block = block)

    private companion object {
        const val LANTERN = 900000001
        const val MARSH = 900000002
        const val REED = 900000003
        const val CODE = "#main\n900000003\n900000003\n900000003\n#extra\n!side\n"
        const val BACK = "Put it back on the builder"
    }

    /** B1143, from Decks: the row of the open deck pressed while another is being read. */
    @Test
    fun theOpenDeckPressedOnDecksKeepsAnotherFromComing() = inWindow {
        val library = Library()
        val h = changed(auto = false, library)
        assertTrue(runBlocking { h.builder.keepStanding() })
        h.neue.go(Page.DECKS)
        setContent {
            NuTheme(NuLook.LIGHT) { DecksPage(h.deps, h.builder, h.neue, 0, h.ai) }
        }
        waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("First").fetchSemanticsNodes().isNotEmpty() }
        waitForIdle()
        library.hold()
        h.builder.load(b)
        waitUntil(timeoutMillis = 10_000) { library.asked() }
        onAllNodesWithText("First").onFirst().performClick()
        waitUntil(timeoutMillis = 10_000) { h.neue.page == Page.BUILDER }
        library.release()
        runBlocking { delay(300) }
        assertEquals(a, h.builder.deckId)
    }

    /** B185: the deck already on the builder is not read again over its changes; its row only goes back to it. */
    @Test
    fun theOpenDeckPressedOnDecksOnlyGoesBackToIt() = inWindow {
        val h = changed(auto = false)
        h.neue.go(Page.DECKS)
        setContent {
            NuTheme(NuLook.LIGHT) { DecksPage(h.deps, h.builder, h.neue, 0, h.ai) }
        }
        waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("First").fetchSemanticsNodes().isNotEmpty() }
        onAllNodesWithText("First").onFirst().performClick()
        waitUntil(timeoutMillis = 10_000) { h.neue.page == Page.BUILDER }
        onAllNodesWithText("Discard", substring = true).assertCountEquals(0)
        waitForIdle()
        assertEquals(cards(LANTERN), h.builder.deck, "the change still stands")
        assertEquals(cards(LANTERN, MARSH), stored(h, a)?.entry?.deck, "and is not saved unasked")
    }
}
