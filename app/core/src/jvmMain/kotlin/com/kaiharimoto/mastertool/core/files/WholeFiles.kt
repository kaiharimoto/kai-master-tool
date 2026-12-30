package com.kaiharimoto.mastertool.core.files

import java.io.Closeable
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.channels.FileChannel
import java.nio.file.FileSystemException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.nio.file.StandardOpenOption
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit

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

    /** What waits until a written file is on the disk: a test's own, which counts them. */
    @Volatile
    var flush: (FileOutputStream, File) -> Unit = { out, _ -> out.fd.sync() }

    /**
     * What waits until the names given in a folder are on the disk: a test's own, which counts them. Windows lets nobody wait for a
     * folder, and is as it was.
     */
    @Volatile
    var settle: (File) -> Unit = { folder -> runCatching { FileChannel.open(folder.toPath(), StandardOpenOption.READ).use { it.force(true) } } }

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
fun File.writeWhole(bytes: ByteArray) = writeWhole(bytes, File(parentFile, ".$name.tmp"))

/** The same with [half] the file it is written to first. */
private fun File.writeWhole(bytes: ByteArray, half: File) {
    parentFile?.mkdirs()
    synchronized(WholeFiles.turn(this)) {
        try {
            // On the disk before it takes the other's place, so that a power cut leaves one of the two.
            half.outputStream().use {
                it.write(bytes)
                WholeFiles.flush(it, this)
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
 * Many files written whole, one after another, which a slow disk has no time for: each is on the disk before it takes the
 * other's place, and waiting for that a file at a time a restore of a thousand took minutes. [ahead] writes the next ones beside their
 * places, [TOGETHER] of them waited for at once, and [put] puts each in its place in its turn. What goes wrong ahead is [put]'s to meet:
 * it writes that file by itself, as [writeWhole] does. One caller at a time; [close] takes away what was not put.
 */
class WholeBatch : Closeable {
    private val ready = ConcurrentHashMap<File, ByteArray>()

    /** A word no other device has: two at the same content in one folder, on a share, write each their own. */
    private val own = java.util.UUID.randomUUID().toString().take(8)

    /** The folders that gave or lost a name since they were last waited for. */
    private val folders = LinkedHashSet<File>()

    private fun beside(file: File) = File(file.parentFile, ".${file.name}.$own$LEFT")

    /**
     * One that differs from another of [files] in capitals alone, by its name or a folder's, is passed over: a disk may have one place
     * for both.
     */
    suspend fun ahead(files: Map<File, ByteArray>) {
        close()
        val spelt = HashMap<String, String>()
        fun alone(file: File) = generateSequence(file) { it.parentFile }.all { spelt.getOrPut(it.path.lowercase()) { it.path } == it.path }
        val turns = Semaphore(TOGETHER)
        coroutineScope {
            files.filterKeys(::alone).forEach { (file, bytes) ->
                launch(Dispatchers.IO) {
                    turns.withPermit {
                        try {
                            file.parentFile?.let(::make)
                            beside(file).outputStream().use {
                                it.write(bytes)
                                WholeFiles.flush(it, file)
                            }
                            ready[file] = bytes
                        } catch (e: IOException) {
                            beside(file).delete()
                        }
                    }
                }
            }
        }
    }

    /** [folder] made, with those above it that are not there: each new one is a name in the one above. */
    fun make(folder: File): Boolean {
        val new = generateSequence(folder) { it.parentFile }.takeWhile { !it.exists() }.toList()
        synchronized(folders) { new.mapNotNullTo(folders) { it.parentFile } }
        return folder.mkdirs() || folder.isDirectory
    }

    /** [file] was given its name, or lost it, by somebody else. */
    fun named(file: File) {
        file.parentFile?.let { synchronized(folders) { folders += it } }
    }

    /** What was [put] so far is waited for by its names, a folder once: until then nothing may say that it is here (B1266). */
    fun settle() {
        val all = synchronized(folders) { folders.toList().also { folders.clear() } }
        all.forEach { WholeFiles.settle(it) }
    }

    /**
     * [bytes] in [file], as [writeWhole] says, and never by a name another device writes to: two that put the same in one folder at one
     * moment took each other's half-written file, and one of them said that it could not be saved.
     */
    fun put(file: File, bytes: ByteArray) {
        file.parentFile?.let(::make)
        named(file)
        val half = beside(file)
        val stands = ready.remove(file)?.contentEquals(bytes) == true
        try {
            if (stands) return synchronized(WholeFiles.turn(file)) { WholeFiles.place(half, file) }
        } catch (e: IOException) {
            // Said below, or not at all.
        } finally {
            half.delete()
        }
        file.writeWhole(bytes, half)
    }

    override fun close() {
        ready.keys.forEach { beside(it).delete() }
        ready.clear()
    }

    companion object {
        /** How the name of a file ends that lies beside its place. */
        const val LEFT = ".ahead.tmp"

        /** So many files are waited for at once: a phone's memory card does no more with more. */
        const val TOGETHER = 4

        /** So many are written ahead, and no more bytes than [BYTES], which are held in memory and lie on the disk twice. */
        const val FILES = 64
        const val BYTES = 16L * 1024 * 1024

        /** The first of [all] to be written ahead together: how many, by how long each is; one at least. */
        fun <T> next(all: List<T>, length: (T) -> Long): List<T> {
            var bytes = 0L
            return all.take(FILES).takeWhile { bytes += length(it); bytes <= BYTES }.ifEmpty { all.take(1) }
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
