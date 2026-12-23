package com.kaiharimoto.neue.present

import java.io.File
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.security.MessageDigest

/** Opaque names only. A profile cannot name a resource outside the presentation directory. */
internal object PresentFiles {
    private val identifier = Regex("[A-Za-z0-9_-]{1,128}")
    private val media = Regex("[a-f0-9]{16}[.][a-z0-9]{1,8}")
    private val hex = "0123456789abcdef"

    fun validId(id: String) = identifier.matches(id)
    fun validMedia(name: String) = media.matches(name)

    fun mediaName(bytes: ByteArray, extension: String): String {
        val ext = extension.lowercase().ifBlank { "png" }.let { if (it == "jpeg") "jpg" else it }
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        return buildString {
            for (i in 0..7) {
                val b = digest[i].toInt()
                append(hex[(b ushr 4) and 15])
                append(hex[b and 15])
            }
            append('.').append(ext)
        }.also { require(validMedia(it)) { "Invalid picture extension." } }
    }

    /** A same-length damaged picture also needs to be downloaded or pinned again. */
    fun intact(directory: File, key: String): Boolean {
        if (!validMedia(key)) return false
        val file = File(directory, key)
        if (!file.isFile || file.length() !in 1..16_777_216L) return false
        return runCatching { mediaName(file.readBytes(), file.extension) == key }.getOrDefault(false)
    }

    /** Sync skips the temporary file. Leave the last good version alone on any failed write. */
    fun replace(target: File, bytes: ByteArray) {
        val parent = requireNotNull(target.parentFile)
        parent.mkdirs()
        val tmp = File.createTempFile("pending-", ".tmp", parent)
        try {
            tmp.outputStream().use { it.write(bytes) }
            try {
                Files.move(tmp.toPath(), target.toPath(), REPLACE_EXISTING, ATOMIC_MOVE)
            } catch (_: AtomicMoveNotSupportedException) {
                Files.move(tmp.toPath(), target.toPath(), REPLACE_EXISTING)
            }
        } finally {
            tmp.delete()
        }
    }
}
