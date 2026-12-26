package com.kaiharimoto.neue.platform

import com.kaiharimoto.neue.CLOSING_MS
import java.io.File
import java.util.concurrent.TimeUnit
import kotlin.system.exitProcess
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** B1181: on a data folder whose drive was dead the window never closed. */
class LastResortTest {
    /** The app's end played in a process of its own: how it ended, and after how long. */
    private fun ended(how: String): Pair<Int, Long> {
        val java = File(System.getProperty("java.home"), "bin/java").path
        val home = kotlin.io.path.createTempDirectory("resort").toFile()
        val p = ProcessBuilder(java, "-Djava.awt.headless=true", "-Duser.home=$home", "-cp", System.getProperty("java.class.path"), Ends::class.java.name, how)
            .redirectErrorStream(true).redirectOutput(File(home, "out.txt")).also { it.environment()["XDG_DATA_HOME"] = home.path }.start()
        val begun = System.nanoTime()
        try {
            assertTrue(p.waitFor(60, TimeUnit.SECONDS), "$how: it ends")
        } finally {
            p.destroyForcibly()
        }
        return p.exitValue() to (System.nanoTime() - begun) / 1_000_000
    }

    /** The window's thread stuck, and then a hook too, as the log's is on such a drive; neither ends by itself. */
    @Test
    fun theProcessEndsWhateverIsStuck() {
        for (how in listOf("main", "hook")) {
            val (code, took) = ended(how)
            assertEquals(0, code, how)
            assertTrue(took >= CLOSING_MS + 2_900, "$how: not inside the close's own limit, but after $took ms")
        }
    }

    /** A close that comes to its end goes as it always did, and long before. */
    @Test
    fun aCloseThatEndsIsNotCutShort() {
        val (code, took) = ended("closes")
        assertEquals(7, code)
        assertTrue(took < CLOSING_MS + 2_900, "$took ms")
    }

    object Ends {
        @JvmStatic
        fun main(args: Array<String>) {
            LastResort.begin()
            LastResort.begin()
            when (args.single()) {
                "main" -> Thread.sleep(600_000)
                "hook" -> {
                    Runtime.getRuntime().addShutdownHook(Thread { Thread.sleep(600_000) })
                    exitProcess(7)
                }
                else -> exitProcess(7)
            }
        }
    }
}
