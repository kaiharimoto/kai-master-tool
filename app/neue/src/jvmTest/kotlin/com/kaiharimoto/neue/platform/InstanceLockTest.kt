package com.kaiharimoto.neue.platform

import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.nio.file.Files
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The review of R9 (2026-12): an update starts the new build the moment the installer returns, while the old app may still
 * hold `neue.lock`. Another process holds it here — a one-file Java program run by this test's own `java`, which locks the
 * file and keeps it for a while — and the start waits for it rather than leaving.
 */
class InstanceLockTest {
    private val java = File(System.getProperty("java.home"), "bin/java").path

    /** A process that locks [lock] and holds it [ms] milliseconds, said on its first line once it does. */
    private fun holder(lock: File, ms: Long): Process {
        val src = Files.createTempDirectory("holder").toFile().resolve("Holder.java")
        src.writeText(
            """
            import java.nio.channels.FileChannel;
            import java.nio.file.Path;
            import java.nio.file.StandardOpenOption;
            public class Holder {
                public static void main(String[] a) throws Exception {
                    FileChannel c = FileChannel.open(Path.of(a[0]), StandardOpenOption.CREATE, StandardOpenOption.WRITE);
                    c.lock();
                    System.out.println("held");
                    System.out.flush();
                    Thread.sleep(Long.parseLong(a[1]));
                }
            }
            """.trimIndent(),
        )
        // Its error stream is left out: a JVM says "Picked up JAVA_TOOL_OPTIONS" there, before anything of the holder's.
        val p = ProcessBuilder(java, src.path, lock.path, ms.toString()).redirectError(ProcessBuilder.Redirect.DISCARD).start()
        val first = p.inputStream.bufferedReader().readLine()
        check(first == "held") { "the holder did not take the lock: $first" }
        return p
    }

    @Test
    fun aStartWaitsForTheAppBeforeItToLetGo() {
        val data = Files.createTempDirectory("neue-data").toFile()
        val p = holder(File(data, InstanceLock.FILE), 1_500)
        val started = System.nanoTime()
        assertTrue(InstanceLock.take(data, waitMs = 15_000), "the start waits and takes the folder")
        val waited = (System.nanoTime() - started) / 1_000_000
        assertTrue(waited >= 500, "it waited for the holder ($waited ms)")
        assertTrue(p.waitFor(5, TimeUnit.SECONDS))
    }

    @Test
    fun aSecondStartBesideARunningAppLeavesAfterTheWait() {
        val data = Files.createTempDirectory("neue-data").toFile()
        val p = holder(File(data, InstanceLock.FILE), 30_000)
        try {
            val started = System.nanoTime()
            assertFalse(InstanceLock.take(data, waitMs = 600), "the folder is the running app's")
            assertTrue((System.nanoTime() - started) / 1_000_000 < 5_000, "it leaves once the wait is over")
        } finally {
            p.destroyForcibly().waitFor(5, TimeUnit.SECONDS)
        }
    }

    /** B24: a second start showed nothing for twenty seconds, and then nothing at all. */
    @Test
    fun aSecondStartBesideAnAppThatShowsItsWindowLeavesAtOnce() {
        val data = Files.createTempDirectory("neue-data").toFile()
        val p = holder(File(data, InstanceLock.FILE), 60_000)
        val shown = AtomicInteger()
        SecondStart.listen(data, "1.2.3") { shown.incrementAndGet() > 0 }
        try {
            val started = System.nanoTime()
            assertFalse(InstanceLock.take(data) { SecondStart.ask(data, "1.2.3") })
            assertTrue((System.nanoTime() - started) / 1_000_000 < 8_000, "long before the wait is over")
            assertEquals(1, shown.get(), "asked once")
        } finally {
            SecondStart.stop()
            p.destroyForcibly().waitFor(5, TimeUnit.SECONDS)
        }
        assertFalse(File(data, SecondStart.FILE).exists(), "nothing says where to ask once it has stopped")
    }

    /** An update's new build starts while the old one closes: an answer from that one must not send it away. */
    @Test
    fun aStartIsNotSentAwayByAnAppThatIsClosing() {
        val data = Files.createTempDirectory("neue-data").toFile()
        val p = holder(File(data, InstanceLock.FILE), 1_000)
        SecondStart.listen(data, "1.2.3") { true }
        try {
            assertFalse(SecondStart.ask(data, "1.2.4"), "another version is not asked")
            assertTrue(InstanceLock.take(data, waitMs = 15_000) { SecondStart.ask(data, "1.2.3") }, "it answered, and ended: the start goes on")
        } finally {
            SecondStart.stop()
            p.waitFor(5, TimeUnit.SECONDS)
        }
        assertFalse(SecondStart.ask(data, "1.2.3"), "an app that is closing answers nobody")
    }

    @Test
    fun onlyWhoCanReadTheFolderIsAnswered() {
        val data = Files.createTempDirectory("neue-data").toFile()
        val shown = AtomicInteger()
        SecondStart.listen(data, "1.2.3") { shown.incrementAndGet() > 0 }
        try {
            val file = File(data, SecondStart.FILE)
            val said = file.readLines()
            file.writeText("${said[0]}\nmade up\n${said[2]}\n")
            assertFalse(SecondStart.ask(data, "1.2.3"))
            file.writeText("no port")
            assertFalse(SecondStart.ask(data, "1.2.3"))
            // And the next to ask rightly is answered still.
            file.writeText(said.joinToString("\n"))
            assertTrue(SecondStart.ask(data, "1.2.3"))
            assertEquals(1, shown.get())
        } finally {
            SecondStart.stop()
        }
    }

    /** With no file left to open a listener fails at once, every time: it waits between, and ends when it is closed. */
    @Test
    fun aListenerThatFailsIsNotAskedWithoutEnd() {
        val tries = AtomicInteger()
        val server = object : ServerSocket(0, 1, InetAddress.getLoopbackAddress()) {
            override fun accept(): Socket { tries.incrementAndGet(); throw SocketException("Too many open files") }
        }
        val serving = kotlin.concurrent.thread { SecondStart.serve(server) {} }
        Thread.sleep(600)
        server.close()
        serving.join(5_000)
        assertFalse(serving.isAlive, "it ends with its socket")
        assertTrue(tries.get() in 1..5, "tried ${tries.get()} times in 0.6 seconds")
    }
}
