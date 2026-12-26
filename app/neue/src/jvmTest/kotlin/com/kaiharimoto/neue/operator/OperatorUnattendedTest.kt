package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import java.io.IOException
import kotlin.test.BeforeTest
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.operator.Unattended
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.CrashJournalWriter
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/**
 * Unattended (Phase K, K.2b) on this machine: the launch's bookkeeping, and desk_update's words when GitHub cannot be asked.
 * The installs, the 120-second check and the scheduled task themselves run only on kai's Windows PC and Mac.
 */
class OperatorUnattendedTest {
    /** Each test from a fresh operator folder: another test's unread hold or kept setting is not this one's (the lock reads them). */
    @BeforeTest
    fun clean() {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aFirstStartAfterAnUpdateIsWrittenOnce() {
        val data = Files.createTempDirectory("unattended").toFile()
        val log = OperatorUnattended.updateLog(data).apply { parentFile.mkdirs(); writeText("x installing 1.2.18 over 1.2.17\nx alive 1.2.18\n") }
        OperatorUnattended.atLaunch(data, "1.2.18")
        OperatorUnattended.atLaunch(data, "1.2.18")
        assertEquals(1, log.readLines().count { it.startsWith("started 1.2.18 at ") }, log.readText())
        assertEquals(Unattended.STARTED, Unattended.last(log.readText())!!.word)
        // No log, nothing written: a build no update installed has nothing to say.
        val fresh = Files.createTempDirectory("unattended").toFile()
        OperatorUnattended.atLaunch(fresh, "1.2.18")
        assertTrue(!OperatorUnattended.updateLog(fresh).exists())
    }

    @Test
    fun threeCrashesWithNothingKeptAreSaidNotRolledBack() {
        val data = Files.createTempDirectory("unattended").toFile()
        val log = OperatorUnattended.updateLog(data).apply { parentFile.mkdirs(); writeText("x installing 1.2.18 over 1.2.17\nstarted 1.2.18 at ${System.currentTimeMillis() - 1000}\n") }
        repeat(3) { i -> CrashJournalWriter.write(data, CrashEntry("caught", System.currentTimeMillis() - i, "1.2.18", trace = "boom $i", fingerprint = "k$i", id = "i$i", headline = "boom")) }
        // On this machine nothing can be installed, and no installer is kept: it says so and leaves the build as it is.
        OperatorUnattended.atLaunch(data, "1.2.18")
        assertTrue(Unattended.ROLLED_BACK !in log.readText())
    }

    @Test
    fun desk_updateSaysWhyWhenGitHubCannotBeAsked() = runBlocking {
        val h = TestHolders.make(scope)
        val r = OperatorOperate(h).run(OperatorTools.UPDATE, Json.parseToJsonElement("{}").jsonObject, "here")
        assertTrue(r.error && "Could not ask GitHub" in r.text, r.text)
        assertTrue(OperatorOperate(h).run(OperatorTools.UPDATE, Json.parseToJsonElement("""{"confirm":true}""").jsonObject, "here").error)
        assertTrue(OperatorUnattended(h).busy().isEmpty(), "nothing runs in a fresh app")
    }

    /** A restart asked for while an update's script waits for this process would start the old build in the middle of the install. */
    @Test
    fun oneScriptAtATimeWaitsForThisProcess() {
        val one = OneHandOver()
        val begun = mutableListOf<String>()
        assertFailsWith<IOException> { one.begin { throw IOException("no shell") } }
        one.begin { begun += "update" }
        val refused = assertFailsWith<IllegalStateException> { one.begin { begun += "restart" } }
        assertEquals("An update or a restart is already under way.", refused.message)
        assertEquals(listOf("update"), begun)
    }
}
