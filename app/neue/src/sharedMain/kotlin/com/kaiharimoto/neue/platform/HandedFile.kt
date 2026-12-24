package com.kaiharimoto.neue.platform

import java.io.ByteArrayOutputStream
import java.io.InputStream

/**
 * A file another app hands a phone or tablet, or that its picker or clipboard answers with: read whole up to what its kind may
 * hold, and refused in words past it (B544). Another app says of a file's size what it likes, so what comes is counted.
 */
object HandedFile {
    /** The largest deck's file: a phone holds it as it is read and again as words, which are twice as large. */
    const val DECK = 16L * 1024 * 1024

    /** The largest picture's. */
    const val PICTURE = 64L * 1024 * 1024

    /** For a backup, which holds every picture and note there is: only what the device can hold. */
    const val ANY = Long.MAX_VALUE

    /** All [from] holds; null where that is more than [most] bytes, or than this device can hold. */
    fun read(from: InputStream, most: Long): ByteArray? = try {
        val out = ByteArrayOutputStream()
        val buffer = ByteArray(65_536)
        var whole = true
        while (whole) {
            val n = from.read(buffer)
            if (n <= 0) break
            if (out.size() + n.toLong() > most) whole = false else out.write(buffer, 0, n)
        }
        if (whole) out.toByteArray() else null
    } catch (e: OutOfMemoryError) {
        null
    }

    /** What is said of one that holds more than [most]. */
    fun refused(most: Long): String {
        val what = if (most == PICTURE) "picture" else "file"
        return if (most == ANY) "That $what is too large for this device to open." else "That $what is too large to open: ${most / (1024 * 1024)} MB at most."
    }
}
