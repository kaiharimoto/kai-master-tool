package com.kaiharimoto.neue.lounge

import java.io.File
import java.util.concurrent.TimeUnit
import kotlin.io.path.createTempDirectory
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class LeftTunnelTest {
    private val java = ProcessHandle.current().info().command().get()
    private fun waits(): Process = ProcessBuilder(java, "-cp", System.getProperty("java.class.path"), Waits::class.java.name).start()

    @Test
    fun onlyTheVeryProcessWrittenDownIsEnded() {
        val file = File(createTempDirectory("left").toFile(), "operator/tunnel.txt")
        val left = LeftTunnel(file)
        assertFalse(left.end(), "nothing was written")
        val (mine, theirs) = waits() to waits()
        try {
            left.write(mine.toHandle())
            // The same number and program, begun at another moment: the number was given to somebody else since.
            val was = file.readText()
            file.writeText(was.replace(Regex("\n.+Z\n"), "\n2026-01-01T00:00:00Z\n"))
            assertFalse(left.end())
            assertTrue(mine.isAlive)
            file.writeText(was)
            assertTrue(left.end())
            assertTrue(mine.waitFor(20, TimeUnit.SECONDS))
            assertTrue(theirs.isAlive)
            assertFalse(left.end(), "it is gone")
        } finally {
            mine.destroyForcibly()
            theirs.destroyForcibly()
        }
    }

    object Waits {
        @JvmStatic
        fun main(args: Array<String>) = Thread.sleep(120_000)
    }
}
