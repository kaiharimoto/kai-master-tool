package com.kaiharimoto.mastertool.core.files

import java.io.File
import java.io.IOException
import java.nio.file.FileSystemException
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/**
 * The one way a file of the app's takes another's place (B1012, B1082): in one step, or not at all with the old one as it was.
 *
 * On Windows `File.renameTo` never goes over a file that is there, and Java's plain `Files.move` deletes it first. A file deleted to
 * make room is gone if the app ends there, or if another program (a virus scanner, a backup, the search index) still holds it. So
 * nothing here is ever deleted to make room, and `WholeFilesLawTest` holds the rest of the app to it.
 */
object WholeFiles {
    /** What puts a written file in its place: a test's own where it must be refused. */
    @Volatile
    var place: (File, File) -> Unit = { from, to -> inItsPlace(from, to) }

    /** Between two tries of [insist]: a test's own where it must not wait. */
    @Volatile
    var pause: () -> Unit = { Thread.sleep(1_000) }

    private val turns = Array(64) { Any() }

    /** The turn of [file]'s writers: two at once share the name of the half-written one. */
    internal fun turn(file: File): Any = turns[Math.floorMod(file.path.hashCode(), turns.size)]
}

/** A file was written and could not take its place: the old one is as it was. */
class NotReplaced(message: String, cause: Throwable) : IOException(message, cause)

/**
 * [from] put where [to] is in one step, or refused with [to] as it was. Another program that holds the file on Windows refuses the
 * step: it is tried again for a moment, as a virus scanner lets go of it. The step is the atomic one alone, since Java's other move
 * deletes what is there first. What it throws says which file and why, in words, and no folder of the person's.
 */
fun inItsPlace(from: File, to: File, wait: () -> Unit = { Thread.sleep(40) }) {
    repeat(3) {
        try {
            Files.move(from.toPath(), to.toPath(), StandardCopyOption.ATOMIC_MOVE)
            return
        } catch (e: IOException) {
            wait()
        }
    }
    try {
        Files.move(from.toPath(), to.toPath(), StandardCopyOption.ATOMIC_MOVE)
    } catch (e: IOException) {
        val why = (e as? FileSystemException)?.reason ?: "another program may have it open"
        throw NotReplaced("${to.name} could not be replaced: $why", e)
    }
}

/**
 * [bytes] in this file whole: written beside it, on the disk, then put in its place. Where that cannot be (a full disk, a file that is
 * held) it throws, [NotReplaced] for the second, and what the file held is still there. Its folder is made when it is not there.
 */
fun File.writeWhole(bytes: ByteArray) {
    parentFile?.mkdirs()
    val half = File(parentFile, ".$name.tmp")
    synchronized(WholeFiles.turn(this)) {
        try {
            // On the disk before it takes the other's place, so that a power cut leaves one of the two.
            half.outputStream().use {
                it.write(bytes)
                it.fd.sync()
            }
            try {
                WholeFiles.place(half, this)
            } catch (e: IOException) {
                throw e as? NotReplaced ?: NotReplaced("$name could not be replaced", e)
            }
        } finally {
            if (half.isFile) half.delete()
        }
    }
}

/**
 * [write], tried again for half a minute where another program holds the file: for work that took hours or money, which must not end
 * at one refusal. Any other fault, a full disk among them, is thrown at once. Never on the window's thread.
 */
fun insist(tries: Int = 30, write: () -> Unit) {
    repeat(tries - 1) {
        try {
            return write()
        } catch (e: NotReplaced) {
            WholeFiles.pause()
        }
    }
    write()
}

/** [text] in this file whole, as the bytes are. */
fun File.writeWhole(text: String) = writeWhole(text.encodeToByteArray())
