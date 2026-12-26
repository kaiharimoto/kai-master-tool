package com.kaiharimoto.neue.platform

import com.kaiharimoto.mastertool.core.crash.CrashJournal
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.operator.DeskLaunch
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import java.awt.EventQueue
import java.io.File
import java.nio.file.Files
import java.util.concurrent.TimeUnit
import kotlin.system.exitProcess
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** B1127: the system ended the app by a signal, the log said "closed", and what waited to be kept was gone. */
class LastCloseTest {
    private val data = Files.createTempDirectory("signal").toFile()

    /** The app's end played in a process of its own over [data], [how]; its log, once it has gone. */
    private fun ended(how: String): List<String> {
        val java = File(System.getProperty("java.home"), "bin/java").path
        val out = File(data, "out.txt")
        val builder = ProcessBuilder(
            java, "-Djava.awt.headless=true", "-Duser.home=$data", "-cp", System.getProperty("java.class.path"), Ends::class.java.name, how,
        ).redirectErrorStream(true).redirectOutput(out)
        builder.environment()["XDG_DATA_HOME"] = data.path
        val p = builder.start()
        try {
            val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(90)
            if (how != "crash") {
                while ("ready" !in out.readText()) {
                    assertTrue(p.isAlive && System.nanoTime() < until, out.readText())
                    Thread.sleep(50)
                }
                p.destroy()
            }
            assertTrue(p.waitFor(60, TimeUnit.SECONDS), "it goes")
        } finally {
            p.destroyForcibly()
        }
        val log = data.walkTopDown().single { it.name == "neue.log" }
        return log.readLines()
    }

    private fun copies() = data.walkTopDown().filter { it.name.endsWith(".ydkx") }.toList()

    private val signals = !System.getProperty("os.name").startsWith("Windows")

    @Test
    fun aSignalClosesTheAppAsItsWindowDoes() {
        if (!signals) return
        val log = ended("signal")
        assertEquals(1, copies().size, "$log")
        assertTrue("closed · memory" in log.last(), log.last())
        assertTrue(CrashJournal.lastRun(log.joinToString("\n"))!!.closed)
    }

    @Test
    fun aWindowThatDoesNotAnswerIsNotSaidToHaveClosed() {
        if (!signals) return
        val log = ended("hung")
        assertTrue("cut short · the window did not answer" in log.last(), log.last())
        assertFalse(CrashJournal.lastRun(log.joinToString("\n"))!!.closed)
    }

    /** A crash ends the process from the window's own thread, which answers nobody any more: it is not waited for. */
    @Test
    fun aCrashIsNotWaitedFor() {
        val log = ended("crash")
        assertTrue("closed · memory" in log.last(), log.last())
        assertEquals("0", File(data, "took.txt").readText())
    }

    @Test
    fun theLineSaysWhatBecameOfTheClose() {
        assertEquals("closed", LastClose().words(0, null), "no window yet")
        var asked = 0
        val kept = LastClose()
        assertEquals("closed", kept.words(5_000) { asked++; kept.begun(); kept.done(emptyList()) })
        assertEquals("closed", kept.words(5_000) { asked++ })
        assertEquals(1, asked, "once")
        assertEquals("closed · not kept in time: the settings", LastClose().apply { done(listOf("the settings")) }.words(0, null))
        assertTrue(LastClose().words(20) {}.startsWith("cut short · the window did not answer"))
        val slow = LastClose()
        assertTrue(slow.words(20) { slow.begun() }.startsWith("cut short · the process ended before"))
        assertTrue(LastClose().apply { failed() }.words(0, null).startsWith("cut short · the close failed"))
    }

    object Ends {
        @JvmStatic
        fun main(args: Array<String>) {
            DiagnosticLog.started()
            val h = runBlocking {
                val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Main))
                withContext(Dispatchers.Main) {
                    h.neue.update { it.copy(autoSave = false) }
                    delay(500)
                    h.builder.setCards(Deck(main = listOf(CardId(900_000_001))))
                }
                h
            }
            DeskLaunch.beforeExit = { h.closing() }
            when (args.single()) {
                "hung" -> EventQueue.invokeLater { Thread.sleep(600_000) }
                "crash" -> {
                    // Hooks run side by side: this one tells whether the log's is still at it after two seconds.
                    val log = DiagnosticLog.file
                    Runtime.getRuntime().addShutdownHook(Thread {
                        val until = System.nanoTime() + 2_000_000_000
                        while ("closed · memory" !in log.readText() && System.nanoTime() < until) Thread.sleep(20)
                        File(System.getProperty("user.home"), "took.txt").writeText(if (System.nanoTime() < until) "0" else "waited")
                    })
                    EventQueue.invokeLater { exitProcess(1) }
                }
            }
            println("ready")
            Thread.sleep(600_000)
        }
    }
}
