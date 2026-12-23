package com.kaiharimoto.neue

import com.kaiharimoto.neue.platform.DamagedDatabase
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A damaged database set aside (B519): the files, which Android's own handler hands over. */
class DamagedDatabaseTest {
    private val folder: File = Files.createTempDirectory("damaged").toFile()
    private val database = File(folder, "made-up.db")

    private fun damage(words: String) {
        database.writeText(words)
        listOf("-wal", "-shm", "-journal").forEach { File(database.path + it).writeText(words + it) }
    }

    @Test
    fun aDamagedDatabaseIsKeptWithItsJournalsAndSaidOnce() {
        damage("first")
        val aside = assertNotNull(DamagedDatabase.setAside(database, "20261223-180000"))
        assertEquals("made-up.db.damaged-20261223-180000", aside.name)
        assertTrue(!database.exists() && listOf("-wal", "-shm", "-journal").none { File(database.path + it).exists() })
        assertEquals(listOf("first", "first-wal", "first-shm", "first-journal"), listOf("", "-wal", "-shm", "-journal").map { File(aside.path + it).readText() })
        assertEquals(aside, DamagedDatabase.aside.value)
        // A launch that ended there is told on the next.
        assertEquals(aside, DamagedDatabase.untold(database))
        assertTrue(aside.path in DamagedDatabase.words(aside).second)
        DamagedDatabase.told(database, aside)
        assertNull(DamagedDatabase.untold(database))
        assertEquals("first", aside.readText(), "and it is still there")
    }

    @Test
    fun anotherInTheSameSecondIsKeptBesideTheFirst() {
        damage("first")
        val first = assertNotNull(DamagedDatabase.setAside(database, "s"))
        damage("second")
        val second = assertNotNull(DamagedDatabase.setAside(database, "s"))
        assertEquals(listOf("first", "second"), listOf(first, second).map { it.readText() })
        DamagedDatabase.told(database, second)
        assertNull(DamagedDatabase.untold(database), "one telling is of both")
    }

    @Test
    fun nothingThereIsNothingSetAside() {
        assertNull(DamagedDatabase.setAside(database, "s"))
        assertNull(DamagedDatabase.untold(database))
    }
}
