package com.kaiharimoto.mastertool.core.data

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.web.WebLibrary
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.nio.file.Files
import java.sql.DriverManager
import java.util.Properties
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** What is asked of a database another connection holds (B156): it waits, and nothing is lost or thrown. */
class BusyDatabaseTest {
    private val file = Files.createTempDirectory("busy").resolve("made-up.db").toFile()
    private val url = "jdbc:sqlite:${file.path}"

    // A driver that gives up at once, as the app's does after its few seconds.
    private val database = MasterToolDatabase(
        JdbcSqliteDriver(url, Properties().apply { put("busy_timeout", "1") }, MasterToolDatabase.Schema),
    )

    /** [ask] while the database is held: not done until it is let go of, and then done. */
    private fun <T> held(ask: suspend () -> T): T = runBlocking {
        DriverManager.getConnection(url).use { other ->
            other.createStatement().use { it.execute("BEGIN EXCLUSIVE") }
            val asked = async(Dispatchers.IO) { ask() }
            delay(400)
            assertFalse(asked.isCompleted, "it waits, and does not throw")
            other.createStatement().use { it.execute("COMMIT") }
            withTimeout(20_000) { asked.await() }
        }
    }

    @Test
    fun aLongWaitIsSpokenOfUntilItIsOver() = runBlocking {
        val prefs = PreferencesRepository(database, Dispatchers.IO)
        assertFalse(databaseWaits.first())
        DriverManager.getConnection(url).use { other ->
            other.createStatement().use { it.execute("BEGIN EXCLUSIVE") }
            val asked = async(Dispatchers.IO) { prefs.saveNeue(NeuePreferences.DEFAULT) }
            delay(400)
            assertFalse(databaseWaits.first(), "a short wait is nobody's business")
            withTimeout(20_000) { databaseWaits.first { it } }
            other.createStatement().use { it.execute("COMMIT") }
            withTimeout(20_000) { asked.await() }
        }
        assertFalse(databaseWaits.first())
    }

    @Test
    fun everyWriteWaitsForABusyDatabaseAndIsKept() = runBlocking {
        val prefs = PreferencesRepository(database, Dispatchers.IO)
        val decks = DeckRepository(database, { 5L }, Dispatchers.IO)
        held { prefs.saveNeue(NeuePreferences.DEFAULT.copy(scale = 1.25f)) }
        assertEquals(1.25f, prefs.loadNeue().scale)
        held { prefs.savePrep(PrepDoc(active = "e1")) }
        assertEquals("e1", prefs.loadPrep().active)
        held { prefs.saveWebs(WebLibrary.EMPTY) }
        held { decks.save("d1", "Lantern Parade", Deck.EMPTY) }
        held { decks.rename("d1", "Marsh Choir") }
        assertEquals("Marsh Choir", decks.byId("d1")?.entry?.name)
        held { decks.delete("d1") }
        assertFalse(decks.hasAny())
    }

    @Test
    fun aReadWaitsToo() {
        val prefs = PreferencesRepository(database, Dispatchers.IO)
        assertEquals(NeuePreferences.DEFAULT.scale, held { prefs.loadNeue() }.scale)
        held { DeckRepository(database, { 5L }, Dispatchers.IO).all() }
    }

    @Test
    fun ofTwoWritesThatWaitedTheLaterIsKept() = runBlocking {
        val prefs = PreferencesRepository(database, Dispatchers.IO)
        DriverManager.getConnection(url).use { other ->
            other.createStatement().use { it.execute("BEGIN EXCLUSIVE") }
            val waiting = (1..5).map { n ->
                async(Dispatchers.IO) { prefs.savePrep(PrepDoc(active = "e$n")) }.also { delay(40) }
            }
            other.createStatement().use { it.execute("COMMIT") }
            withTimeout(20_000) { waiting.forEach { it.await() } }
        }
        assertEquals("e5", prefs.loadPrep().active)
    }

    @Test
    fun anyOtherFailureIsThrownAsItWas() {
        val patience = Patience()
        assertFailsWith<IllegalStateException> { runBlocking { patience.write { error("database disk image is malformed") } } }
        assertFalse(Patience.busy(IllegalStateException("database or disk is full (code 13 SQLITE_FULL)")))
        assertTrue(Patience.busy(RuntimeException("a write", IllegalStateException("database is locked (code 5 SQLITE_BUSY)"))))
    }
}
