package com.kaiharimoto.neue.platform

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.io.File

/**
 * A database the system found damaged, set aside instead of deleted (2026-12, B519). Android's own answer to one is to
 * delete the file and open an empty one, which took every deck, web, setting and Prep without a word. Here the file is
 * renamed beside itself, with the journals SQLite keeps by it, so somebody can still get at what is in it; a new one is
 * opened in its place; and the next screen says so ([aside], [untold]).
 *
 * Only SQLite's own word that the file is damaged leads here. A database that is busy or locked is another error, which
 * never does.
 */
object DamagedDatabase {
    /** What stands between the database's name and when it was set aside. */
    private const val MARK = ".damaged-"

    /** Beside a file set aside, once the person was told of it. */
    private const val TOLD = ".told"

    /** The journals SQLite keeps beside a database: writes the file alone does not have. */
    private val JOURNALS = listOf("-journal", "-wal", "-shm")

    private val latest = MutableStateFlow<File?>(null)

    /** The app's own database, once it is opened; none where the platform sets nothing aside (the desk's). */
    @Volatile
    private var own: File? = null

    /** [database] is the app's own: what is set aside beside it is this device's ([names]). */
    fun of(database: File) {
        own = database
    }

    /** Every library of the app's own that was ever set aside and is still there, by its file's name: sync asks (`SyncMemory`). */
    fun names(): List<String> = own?.let { files(it) }.orEmpty().map { it.name }.sorted()

    private fun files(database: File): List<File> = database.parentFile?.listFiles { f ->
        f.name.startsWith(database.name + MARK) && !f.name.endsWith(TOLD) && JOURNALS.none { f.name.endsWith(it) }
    }.orEmpty().toList()

    /** The file set aside since the app was opened; null while there is none. */
    val aside: StateFlow<File?> = latest

    /**
     * Sets [database] and its journals aside under a name with [stamp] in it, one no file has yet; the file it is now, or null
     * when it could not be, and then it stays where it was. Nothing is ever deleted or written over. The journals go first, so
     * that one is never left to be read into the new database.
     */
    fun setAside(database: File, stamp: String): File? {
        if (!database.isFile) return null
        val names = generateSequence(1) { it + 1 }.map { n -> "${database.name}$MARK$stamp" + if (n == 1) "" else "-$n" }
        val to = names.map { File(database.parentFile, it) }
            .first { f -> !f.exists() && JOURNALS.none { File(f.path + it).exists() } }
        val moved = mutableListOf<Pair<File, File>>()
        val all = (JOURNALS + "").map { File(database.path + it) to File(to.path + it) }.filter { (from, _) -> from.exists() }
        for ((from, target) in all) {
            if (from.renameTo(target)) {
                moved += from to target
            } else {
                moved.asReversed().forEach { (was, now) -> now.renameTo(was) }
                return null
            }
        }
        latest.value = to
        return to
    }

    /** The newest file set aside for [database] that nobody was told of; null when there is none. */
    fun untold(database: File): File? = files(database).filter { !File(it.path + TOLD).exists() }.maxByOrNull { it.name }

    /** The person read what happened to [file], and to any set aside before it: none is spoken of again. */
    fun told(database: File, file: File) {
        runCatching { File(file.path + TOLD).createNewFile() }
        while (true) {
            val older = untold(database) ?: break
            if (runCatching { File(older.path + TOLD).createNewFile() }.getOrDefault(false).not()) break
        }
        latest.value = null
    }

    /** What is said of [file], a title and then its lines. */
    fun words(file: File): Pair<String, String> =
        "Your library could not be read" to
            "The file that holds your decks, webs, settings and Prep is damaged, so the app has started an empty one. The " +
            "damaged file was kept, and nothing in it was deleted:\n\n${file.path}\n\n" +
            "To get your work back, open Settings, then Backups, and restore the newest one that has decks in it."
}
