package com.kaiharimoto.neue.platform

import java.io.File
import java.nio.channels.FileChannel
import java.nio.channels.FileLock
import java.nio.file.StandardOpenOption

/**
 * One app on one data folder (`docs/operator/REDTEAM.md` R9): `<data>/neue.lock`, held for the process's life. Keep Neue
 * running's keeper, a restart's script and a person's double-click could otherwise start a second app on the same files,
 * whose operator then fails to bind and whose saves race the first's. The system lets the lock go when the process ends,
 * however it ends, so a crash never leaves the folder shut.
 *
 * **A start waits for the app before it** ([WAIT_MS]): the build an update installs is started the moment the installer
 * returns, while the app it replaced may still be closing — and Windows releases a dead process's locks "depending on
 * available system resources", not at once. A start that found the lock held and left at once would leave kai with no app
 * after pressing Update (the review of R9, 2026-12). A second start beside a running app leaves after the wait, unseen.
 */
object InstanceLock {
    const val FILE = "neue.lock"

    /** How long a start waits for the app before it to let the folder go. */
    const val WAIT_MS = 20_000L

    private const val STEP_MS = 200L

    @Volatile private var held: FileLock? = null

    /**
     * Takes the lock for [data], waiting up to [waitMs] while another process holds it: false only when it still does. A lock
     * that cannot be taken for any other reason (a folder the system will not lock) lets the app start, as it always did.
     */
    fun take(data: File, waitMs: Long = WAIT_MS): Boolean = runCatching {
        data.mkdirs()
        val channel = FileChannel.open(File(data, FILE).toPath(), StandardOpenOption.CREATE, StandardOpenOption.WRITE)
        val lock = waitFor(channel, System.nanoTime() + waitMs * 1_000_000)
        if (lock == null) channel.close() else held = lock
        lock != null
    }.getOrDefault(true)

    private fun waitFor(channel: FileChannel, until: Long): FileLock? {
        while (true) {
            channel.tryLock()?.let { return it }
            if (System.nanoTime() >= until) return null
            Thread.sleep(STEP_MS)
        }
    }
}
