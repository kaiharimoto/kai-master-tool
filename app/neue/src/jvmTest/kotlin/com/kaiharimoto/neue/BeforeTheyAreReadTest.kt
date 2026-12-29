package com.kaiharimoto.neue

import kotlin.test.assertNotNull
import kotlinx.coroutines.async
import com.kaiharimoto.neue.pages.sideChoice
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.data.StoredDeck
import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.KeepTrying
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Format
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.UiPreferences
import com.kaiharimoto.mastertool.core.prefs.WindowBounds
import com.kaiharimoto.mastertool.core.prep.DrillStat
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckLayoutState
import com.kaiharimoto.neue.prep.Prep
import com.kaiharimoto.neue.web.Webs
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Runnable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.newSingleThreadContext
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.sql.SQLException
import java.util.Properties
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.coroutines.CoroutineContext
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull

/**
 * What is changed, and what is closed, before the stored settings are read: on a slow disk that takes longer than the window does to come
 * up, and what stands in memory until then is a new app's. None of it is ever written over what the person kept (B573).
 */
@OptIn(kotlinx.coroutines.DelicateCoroutinesApi::class, kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class BeforeTheyAreReadTest {
    /** A disk that answers nobody until it is let go. */
    private class Slow : CoroutineDispatcher() {
        private val waiting = ConcurrentLinkedQueue<Runnable>()
        @Volatile var held = true

        override fun dispatch(context: CoroutineContext, block: Runnable) {
            if (held) waiting += block else Dispatchers.IO.dispatch(context, block)
        }

        fun answers() {
            held = false
            generateSequence(waiting::poll).forEach { Dispatchers.IO.dispatch(kotlin.coroutines.EmptyCoroutineContext, it) }
        }
    }

    private val window = newSingleThreadContext("a made-up window")
    /** The holders read their card pool as they open: a table taken from under that is no throw of the thread's, told to another test. */
    private val taken = CoroutineExceptionHandler { _, e -> if (e !is SQLException) throw e }
    private val scope = CoroutineScope(SupervisorJob() + window + taken)
    private val database: MasterToolDatabase = JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema)
        .let { driver -> DatabaseFactory.create { driver } }
    private val disk = PreferencesRepository(database, Dispatchers.IO)
    private val slow = Slow()
    private val slowly = PreferencesRepository(database, slow)

    private val kept = NeuePreferences.DEFAULT.copy(scale = 1.25f, deckZoom = 0.8f)

    private val every = KeepTrying.readEveryMs

    @AfterTest fun ends() {
        KeepTrying.readEveryMs = every
        scope.cancel()
        window.close()
    }

    private suspend fun until(what: String, holds: suspend () -> Boolean) = withTimeout(20_000) { while (!holds()) delay(10) }.also { check(holds()) { what } }

    @Test
    fun whatIsChangedBeforeTheyAreReadIsChangedInWhatWasKept() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        withContext(window) {
            neue.start()
            neue.update(debounce = true) { it.copy(window = WindowBounds(1f, 2f, 1200f, 800f, false)) }
            neue.update { it.copy(deckZoom = it.deckZoom / 2) }
        }
        // Longer than any of them waits to be written.
        delay(700)
        slow.answers()
        until("read") { neue.ready }
        until("written") { disk.loadNeue().window != null }
        val now = disk.loadNeue()
        assertEquals(1.25f, now.scale, "what nobody touched is as it was kept")
        assertEquals(0.4f, now.deckZoom, "a change is made to what was kept, not to a new app's")
        assertEquals(1200f, now.window?.width)
        assertEquals(now, neue.prefs)
    }

    @Test
    fun closedBeforeTheyAreReadTheyStayAsTheyWere() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        assertNull(withContext(window) { neue.start(); neue.flush() }, "nothing was changed")
        val write = withContext(window) { neue.update { it.copy(railPinned = !it.railPinned) }; neue.flush() }
        slow.answers()
        withTimeout(20_000) { write!!.join() }
        // A tablet's app goes on from there: what the close wrote is not turned over a second time.
        until("read") { neue.ready }
        withTimeout(20_000) { withContext(window) { neue.flush() }?.join() }
        assertEquals(kept.copy(railPinned = !kept.railPinned), disk.loadNeue())
        assertEquals(disk.loadNeue(), neue.prefs)
    }

    @Test
    fun aWindowThatWaitsOnItsLastWriteIsNotWaitedFor() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        // As `NeueHolders.closing` does it: on the window's own thread, which does nothing else meanwhile.
        withContext(window) {
            neue.start()
            neue.update { it.copy(deckZoom = it.deckZoom / 2) }
            val write = neue.flush()!!
            slow.answers()
            runBlocking { withTimeout(5_000) { write.join() } }
        }
        assertEquals(kept.copy(deckZoom = 0.4f), disk.loadNeue())
    }

    @Test
    fun whatIsChangedOnceTheyAreReadIsWrittenOnceAsBefore() = runBlocking {
        disk.saveNeue(kept)
        val neue = NeueState(slowly, scope)
        slow.answers()
        withContext(window) { neue.start() }
        until("read") { neue.ready }
        assertNull(withContext(window) { neue.flush() }, "nothing is owed")
        val write = withContext(window) { neue.update(persist = false) { it.copy(deckZoom = 0.5f) }; neue.flush() }
        withTimeout(20_000) { write!!.join() }
        assertEquals(0.5f, disk.loadNeue().deckZoom, "a pinch let go of as the app closes")
        assertNull(withContext(window) { neue.flush() }, "and it is owed no more")
    }

    @Test
    fun theLayoutIsKeptTheSameWay() = runBlocking {
        disk.save(UiPreferences.DEFAULT.copy(format = Format.OCG, searchEffects = false))
        val layout = DeckLayoutState(slowly, scope)
        var read: UiPreferences? = null
        withContext(window) {
            layout.start { read = it }
            layout.update { it.copy(searchEffects = true) }
        }
        delay(200)
        slow.answers()
        until("read") { read != null }
        until("written") { disk.load().searchEffects }
        assertEquals(Format.OCG, disk.load().format)
        assertEquals(Format.OCG, read?.format)
    }

    @Test
    fun aWebMadeBeforeTheyAreReadIsPutWithThem() = runBlocking {
        slow.held = false
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default + taken), library = slow, fill = { _, preferences ->
            preferences.saveWebs(WebLibrary(listOf(DeckWeb("one", "Made up"))))
        })
        slow.held = true
        val webs = Webs(h.deps, scope)
        withContext(window) { webs.load(); webs.create("Made early") }
        delay(200)
        slow.answers()
        until("read") { webs.loaded }
        until("written") { h.deps.preferencesRepository.loadWebs().webs.size == 2 }
        assertEquals(setOf("Made up", "Made early"), h.deps.preferencesRepository.loadWebs().webs.map { it.name }.toSet())
        assertEquals(2, webs.library.webs.size)
    }

    private fun game(id: String, at: Long) = TestGame(id, at, null, "Example", "Example", TestGame.FIRST, result = TestGame.WIN)

    /** The holders, and the disk under them: [fails] lets every read of a stored document fail, as of a drive that is away a moment. */
    private fun kept(): Pair<NeueHolders, JdbcSqliteDriver> {
        KeepTrying.readEveryMs = 30
        lateinit var driver: JdbcSqliteDriver
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default + taken), opened = { driver = it }, fill = { _, preferences ->
            preferences.savePrep(
                PrepDoc(
                    events = listOf(PrepEvent("e1", "Made up regional", "2027-01-09")), active = "e1",
                    games = listOf(game("g1", 1)), drills = mapOf("one" to DrillStat(seen = 4, correct = 3, lastAt = 1, box = 2)),
                ),
            )
            preferences.saveWebs(WebLibrary(listOf(DeckWeb("one", "Made up"))))
        })
        return h to driver
    }

    private fun JdbcSqliteDriver.fails(yes: Boolean) =
        execute(null, if (yes) "ALTER TABLE preferenceEntity RENAME TO away" else "ALTER TABLE away RENAME TO preferenceEntity", 0)

    /** B502. Prep stood empty after such a read, and the next game logged was written over every one there was. */
    @Test
    fun aFirstReadThatFailsIsMadeAgainAndNothingIsWrittenOverWhatItHolds() = runBlocking {
        val (h, disk) = kept()
        val prep = Prep(h.deps, scope)
        val webs = Webs(h.deps, scope)
        disk.fails(true)
        withContext(window) {
            prep.load()
            webs.load()
            prep.log(game("g2", 2))
            // Answered from no box at all: what the stored one earned stays.
            prep.commit(prep.doc.copy(drills = mapOf("one" to DrillStat(1, 1, 5, 1), "two" to DrillStat(1, 1, 5, 1))))
            prep.putEvent(PrepEvent("e2", "Made early", "2027-01-16"), typing = true)
            webs.create("Made early")
        }
        delay(300)
        assertFalse(prep.loaded || webs.loaded, "an empty one is not taken for what is there")
        disk.fails(false)
        until("read") { prep.loaded && webs.loaded }
        val repository = h.deps.preferencesRepository
        until("written") { repository.loadPrep().games.size == 2 && repository.loadWebs().webs.size == 2 }
        val now = repository.loadPrep()
        assertEquals(setOf("g1", "g2"), now.games.map { it.id }.toSet())
        assertEquals(setOf("e1", "e2"), now.events.map { it.id }.toSet())
        assertEquals("e2", now.active, "what was chosen last")
        assertEquals(mapOf("one" to DrillStat(4, 3, 1, 2), "two" to DrillStat(1, 1, 5, 1)), now.drills)
        assertEquals(now, prep.doc)
    }

    /** A backup put back meanwhile stands in its place, with nothing of it left, as at any other time. */
    @Test
    fun aBackupPutBackBeforeTheyAreReadTakesTheirPlace() = runBlocking {
        val (h, disk) = kept()
        val prep = Prep(h.deps, scope)
        val restored = PrepDoc(games = listOf(game("g9", 9)))
        disk.fails(true)
        withContext(window) {
            prep.load()
            prep.log(game("g2", 2))
            prep.putBack(restored)
            assertNull(prep.flush(), "nothing is written before they are read")
        }
        disk.fails(false)
        until("read") { prep.loaded }
        until("written") { h.deps.preferencesRepository.loadPrep() == restored }
        assertEquals(restored, prep.doc)
    }

    @Test
    fun aReadThatFailsAndNothingChangedLeavesPrepAsItWas() = runBlocking {
        val (h, disk) = kept()
        val was = h.deps.preferencesRepository.loadPrep()
        val prep = Prep(h.deps, scope)
        disk.fails(true)
        withContext(window) { prep.load() }
        delay(100)
        disk.fails(false)
        until("read") { prep.loaded }
        assertEquals(was, prep.doc)
        assertNull(withContext(window) { prep.flush() }, "nothing is owed")
        assertEquals(was, h.deps.preferencesRepository.loadPrep())
    }

    /** B1056. Siding's "Choose for the field" read Prep from the disk again, and what had not reached it was written over. */
    @Test
    fun aSecondReadLosesNothingThatWaitsToBeWrittenAndBringsNothingBack() = runBlocking {
        val again = KeepTrying.everyMs
        KeepTrying.everyMs = 30
        try {
            val (h, disk) = kept()
            val prep = Prep(h.deps, scope)
            withContext(window) { prep.load() }
            until("read") { prep.loaded }
            disk.fails(true)
            withContext(window) {
                prep.log(game("g2", 2))
                prep.load()
                prep.removeGame("g1")
            }
            delay(100)
            disk.fails(false)
            until("written") { prep.flush() == null }
            delay(200)
            withContext(window) { prep.log(game("g3", 3)) }
            until("written again") { prep.flush() == null }
            delay(200)
            assertEquals(listOf("g2", "g3"), prep.doc.games.map { it.id })
            assertEquals(prep.doc, h.deps.preferencesRepository.loadPrep())
        } finally {
            KeepTrying.everyMs = again
        }
    }

    /** B1056, the other half: the evidence was gathered before Prep's first read was over, from no games at all. */
    @Test
    fun aSideDeckIsChosenOnceTheGamesAreRead() = runBlocking {
        val (h, disk) = kept()
        withContext(window) { h.webs.load() }
        until("the webs") { h.webs.loaded }
        val mine = StoredDeck(h.deps.deckRepository.save("mine", "Mine", Deck(main = List(40) { CardId(900_000_001) })).entry)
        withContext(window) { h.webs.adopt(DeckWeb("one", "Made up", entries = listOf(WebEntry("mine", mine = true)))) }
        disk.fails(true)
        val chosen = scope.async(window) { sideChoice(h, mine) }
        delay(300)
        assertFalse(chosen.isCompleted, "nothing is said of games nobody has read")
        disk.fails(false)
        assertNotNull(withTimeout(10_000) { chosen.await() })
        assertEquals(listOf("g1"), h.prep.doc.games.map { it.id })
    }
}
