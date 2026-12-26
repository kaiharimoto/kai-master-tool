package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.nio.file.Files
import java.sql.DriverManager
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What is read before the first window (B156): it never waits for ever, and what was stored is what the app opens on. */
class OpeningTest {
    private val file = Files.createTempDirectory("opening").resolve("made-up.db").toFile()

    private fun opening() = Opening({
        PreferencesRepository(DatabaseFactory.create(NeueDatabaseDriverFactory(file.path)), Dispatchers.IO)
    }) { it.loadNeue() }

    private val stored = NeuePreferences.DEFAULT.copy(scale = 1.25f)

    @Test
    fun aLibraryAnotherProgramHoldsIsWaitedForAFewSecondsAndThenInAWindow() = runBlocking {
        val first = assertNotNull(opening().within(5_000), "nobody holds it")
        first.made.saveNeue(stored)
        // Held as it is made, and held between the making and the reading.
        for (made in listOf(false, true)) {
            val opening = opening()
            if (made) assertNotNull(opening.within(5_000))
            DriverManager.getConnection("jdbc:sqlite:${file.path}").use { other ->
                other.createStatement().use { it.execute("BEGIN EXCLUSIVE") }
                val began = System.nanoTime()
                assertNull(opening.within(500))
                assertTrue(System.nanoTime() - began < 15_000_000_000, "a few seconds, the driver's own wait with them")
                val waits = async(Dispatchers.IO) { opening.patiently() }
                delay(300)
                assertFalse(waits.isCompleted)
                other.createStatement().use { it.execute("COMMIT") }
                assertEquals(1.25f, withTimeout(20_000) { waits.await() }.read?.scale, "what was stored, not the defaults")
            }
        }
    }

    /** Only a damaged file is to be moved: an app opened without a whole one would look like every deck lost. */
    @Test
    fun onlyADamagedLibraryIsToBeMoved() {
        for (backed in listOf(false, true)) {
            val damaged = LibraryWords.wayOn(damaged = true, backed)
            assertTrue("move the file" in damaged && "Do not delete it" in damaged)
            assertEquals(backed, "Settings › Backups" in damaged)
            val whole = LibraryWords.wayOn(damaged = false, backed)
            assertTrue(listOf("move", "empty", "Backups").none { it in whole }, whole)
        }
        assertFalse(Opening.damaged(IllegalStateException("[SQLITE_CANTOPEN] Unable to open the database file")))
        assertTrue(Opening.damaged(IllegalStateException("made up", RuntimeException("[SQLITE_CORRUPT] malformed"))))
    }

    /** Damaged from its first byte, or a folder: thrown as SQLite says it, and the file is as it was, with nothing beside it. */
    @Test
    fun aDamagedLibraryIsThrownAndLeftAsItWas() {
        val spoilt = "made up, and no library ".repeat(400).toByteArray()
        file.writeBytes(spoilt)
        assertTrue(Opening.damaged(assertFailsWith<Exception> { opening().within(5_000) }))
        assertTrue(spoilt.contentEquals(file.readBytes()))
        assertEquals(listOf(file.name), file.parentFile.list()?.toList())
        file.delete()
        file.mkdir()
        assertFailsWith<Exception> { opening().within(5_000) }
        assertTrue(file.isDirectory && file.list()?.isEmpty() == true)
    }

    @Test
    fun aLibraryThatCannotBeMadeIsSaidAtOnceAndSettingsThatCannotBeReadAreNot() {
        assertFailsWith<IllegalStateException> { Opening<Any, Any>({ error("no such folder") }) { it }.within(5_000) }
        // B1087: `main` puts a window up for it, and for a damaged file met only as the settings are read.
        for (word in listOf("[SQLITE_CORRUPT] The database disk image is malformed", "[SQLITE_NOTADB] File opened that is not a database file")) {
            assertFailsWith<IllegalStateException> { Opening<String, String>({ "library" }) { error(word) }.within(5_000) }
        }
        val opened = assertNotNull(Opening<String, String>({ "library" }) { error("not to be read") }.within(5_000))
        assertEquals("library" to null, opened.made to opened.read)
    }
}
