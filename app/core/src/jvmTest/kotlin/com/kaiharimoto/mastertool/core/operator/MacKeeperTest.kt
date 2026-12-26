package com.kaiharimoto.mastertool.core.operator

import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Keep Neue running's check on a Mac, run by a shell here with the Mac's own programs played by functions: when the app is started
 * again, and when a quit keeps it closed (B1116: a shutdown ends the app as ⌘Q does, and was taken for the person's word for good).
 */
class MacKeeperTest {
    private val dir = Files.createTempDirectory("keeper").toFile()
    private val quit = File(dir, "it's a quit")

    /** Whether the check opens the app, the quit file written [quitAt] and the Mac started at [boot], in seconds. */
    private fun opens(boot: Long, quitAt: Long, words: String? = "1798230000000", runs: Boolean = false): Boolean {
        quit.delete()
        words?.let { quit.writeText(it + "\n"); quit.setLastModified(quitAt * 1000) }
        val check = Unattended.macAgent("/Applications/N.app", quit.path).substringAfter("<string>-c</string><string>").substringBefore("</string>")
            .replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
        val mac = """
            sysctl() { [ "$*" = "-n kern.boottime" ] && echo "{ sec = $boot, usec = 123456 } Fri Dec 25 20:00:00 2026"; }
            stat() { [ "$1 $2" = "-f %m" ] && echo $quitAt; }
            pgrep() { return ${if (runs) 0 else 1}; }
            open() { echo opened; }
        """.trimIndent()
        val p = ProcessBuilder("/bin/sh", "-c", "$mac\n$check").redirectErrorStream(true).start()
        val said = p.inputStream.bufferedReader().readText().trim()
        p.waitFor()
        assertEquals(if (said.isEmpty()) "" else "opened", said)
        return said.isNotEmpty()
    }

    @Test
    fun aQuitKeepsItClosedUnlessItWasTheShutdowns() {
        val now = System.currentTimeMillis() / 1000
        assertEquals(true, opens(now - 9_000, 0, words = null), "no quit")
        assertEquals(false, opens(now - 9_000, 0, words = null, runs = true), "it runs")
        assertEquals(false, opens(now - 9_000, now - 60), "the person quit, long after the Mac started")
        assertEquals(false, opens(now - 60, now - 9_000), "the person quit, and the Mac was shut down hours later")
        assertEquals(true, opens(now - 60, now - 90), "the shutdown quit it")
        assertEquals(true, opens(now - 60, now - 60 - 299))
        assertEquals(false, opens(now - 60, now - 60 - 300))
        assertEquals(false, opens(now - 60, now - 59), "quit once the Mac had started")
    }

    @Test
    fun aScriptsHoldIsPassedByOnceItIsStaleOrTheMacWasShutDownOverIt() {
        val now = System.currentTimeMillis() / 1000
        assertEquals(false, opens(now - 9_000, now - 60, Unattended.HOLD))
        assertEquals(true, opens(now - 9_000, now - 60 * 32, Unattended.HOLD))
        assertEquals(true, opens(now - 30, now - 90, Unattended.HOLD), "the script went with the shutdown")
    }
}
