package com.kaiharimoto.mastertool

import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.neue.platform.DamagedDatabase
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.io.RandomAccessFile

/** Android's own handler given a database damaged on purpose (B519): the file is kept, and a new one opens in its place. */
@RunWith(AndroidJUnit4::class)
class DamagedDatabaseAndroidTest {
    private val app = ApplicationProvider.getApplicationContext<MasterToolApplication>()
    private val file: File = app.getDatabasePath("made_up_damaged.db")

    private fun clear() {
        file.parentFile?.listFiles { f -> f.name.startsWith(file.name) }?.forEach { it.delete() }
    }

    // What was set aside here is this test's own, never spoken of on the app's screen.
    @Before fun before() = clear()

    @After fun after() {
        DamagedDatabase.told(file, file)
        clear()
    }

    private fun kept(): List<String> {
        val driver = AndroidDatabaseDriverFactory(app, file.name).create()
        try {
            val database = MasterToolDatabase(driver)
            val had = database.preferenceQueries.selectByKey("made-up").executeAsOneOrNull()
            database.preferenceQueries.upsert("made-up", "a value")
            return listOfNotNull(had)
        } finally {
            driver.close()
        }
    }

    @Test
    fun aDamagedDatabaseIsSetAsideAndNeverDeleted() {
        assertEquals(emptyList<String>(), kept())
        assertEquals("a sound one is opened as it is", listOf("a value"), kept())
        assertNull(DamagedDatabase.untold(file))
        RandomAccessFile(file, "rw").use { it.write(ByteArray(100) { 7 }) }
        val damaged = file.readBytes()

        assertEquals("a new one", emptyList<String>(), kept())
        assertEquals("which keeps what it is given", listOf("a value"), kept())
        val aside = DamagedDatabase.untold(file)
        assertNotNull("the damaged one is there", aside)
        assertArrayEquals(damaged, aside!!.readBytes())
        assertTrue(aside.name.startsWith("${file.name}.damaged-"))
    }
}
