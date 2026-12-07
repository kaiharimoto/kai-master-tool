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
 */
object InstanceLock {
    const val FILE = "neue.lock"

    @Volatile private var held: FileLock? = null

    /**
     * Takes the lock for [data]: false only when another process holds it. A lock that cannot be taken for any other reason
     * (a folder the system will not lock) lets the app start, as it always did.
     */
    fun take(data: File): Boolean = runCatching {
        data.mkdirs()
        val channel = FileChannel.open(File(data, FILE).toPath(), StandardOpenOption.CREATE, StandardOpenOption.WRITE)
        val lock = channel.tryLock()
        if (lock == null) {
            channel.close()
            false
        } else {
            held = lock
            true
        }
    }.getOrDefault(true)
}
