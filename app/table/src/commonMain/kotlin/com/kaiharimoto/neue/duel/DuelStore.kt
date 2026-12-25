package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.files.isFileOfNothing
import kotlinx.coroutines.delay

/**
 * Where the duel keeps its files (`<data>/duel/`): the duel in play, replays, records, combos, house rulings, the
 * command line's history. On the desk and Android, the disk ([FileDuelStore], the same paths as always); in the
 * Lounge's browser table, kai's computer holds the duel, so the page keeps only what it must, in memory.
 *
 * Paths are relative to the duel's folder, `/`-separated. Reads off the frame thread; a write is whole or not at all.
 */
interface DuelStore {
    suspend fun read(path: String): String?

    /** Whether [path] is there: one that is, and that [read] says nothing of, could not be read just now, and is not empty. */
    suspend fun exists(path: String): Boolean

    /** [path] read where the caller stands: a small file read while a prompt is built (a deck's combos). */
    fun readNow(path: String): String?

    /** [text] written whole at [path]: to a temporary file, then put in place. */
    suspend fun write(path: String, text: String)

    suspend fun delete(path: String)

    /** The files directly in [folder] whose names end with [suffix]. */
    suspend fun list(folder: String, suffix: String): List<StoredFile>

    /** [path], which does not read, moved whole to where such files are kept; false where it is still there, or [reads] by now. */
    suspend fun setAside(path: String, reads: (String) -> Boolean): Boolean = false
}

/**
 * [change] made to what [path] holds now and written in its place, through [decode] and [encode]; what was written, or null when
 * the file is there and cannot be read, or not by this version, and is left as it is (B430). Under the table's own lock.
 */
suspend fun <T : Any> DuelStore.change(path: String, decode: (String) -> T?, none: T, encode: (T) -> String, change: (T) -> T): T? {
    val text = read(path)
    if (text == null && exists(path)) return null
    val held = if (text == null || isFileOfNothing(text)) none else decode(text) ?: return null
    return change(held).also { write(path, encode(it)) }
}

/** What a file of the duel's holds: [OnDisk.Is] what it was read as, [OnDisk.None] where there is none, or one of nothing, else why it does not read. */
sealed interface OnDisk<out T> {
    data class Is<T>(val it: T) : OnDisk<T>
    data object None : OnDisk<Nothing>

    /** There, and nothing to this version: damaged, or a newer one's. */
    data object Unread : OnDisk<Nothing>

    /** There, and another program has it: asked again a little later, it may read. */
    data object Busy : OnDisk<Nothing>
}

/** What [path] holds as [decode] makes it, asked for a few times where another program holds it for a moment. */
suspend fun <T : Any> DuelStore.held(path: String, decode: (String) -> T?): OnDisk<T> {
    // not ambient: three tries of a file another program holds, and it is over; it draws nothing
    repeat(HELD_TRIES) { again ->
        val text = read(path)
        if (text != null && isFileOfNothing(text)) return OnDisk.None
        if (text != null) return decode(text)?.let { OnDisk.Is(it) } ?: OnDisk.Unread
        if (!exists(path)) return OnDisk.None
        if (again < HELD_TRIES - 1) delay(HELD_MS)
    }
    return OnDisk.Busy
}

private const val HELD_TRIES = 3
private const val HELD_MS = 40L

/** A file in a [DuelStore]: its [name] in its folder, its text, and when it was last written (ms). */
class StoredFile(val name: String, val text: String, val modified: Long)

/** A store that keeps everything in memory: the browser's, and the tests'. */
class MemoryDuelStore : DuelStore {
    private val files = LinkedHashMap<String, Pair<String, Long>>()
    private var clock = 0L

    override suspend fun read(path: String): String? = files[path]?.first
    override suspend fun exists(path: String): Boolean = path in files
    override fun readNow(path: String): String? = files[path]?.first
    override suspend fun write(path: String, text: String) { files[path] = text to ++clock }
    override suspend fun delete(path: String) { files.remove(path) }
    override suspend fun list(folder: String, suffix: String): List<StoredFile> {
        val prefix = if (folder.isEmpty()) "" else "$folder/"
        return files.entries
            .filter { (p, _) -> p.startsWith(prefix) && '/' !in p.removePrefix(prefix) && p.endsWith(suffix) }
            .map { (p, v) -> StoredFile(p.removePrefix(prefix), v.first, v.second) }
    }
}
