package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.files.writeWhole
import com.kaiharimoto.neue.platform.UnreadDocuments
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/** The duel's files on the desk and Android: under [dir], `<data>/duel/`, as they always were. */
class FileDuelStore(val dir: File) : DuelStore {
    private fun file(path: String) = File(dir, path)

    override suspend fun read(path: String): String? = withContext(Dispatchers.IO) { readNow(path) }

    override suspend fun exists(path: String): Boolean = withContext(Dispatchers.IO) { file(path).exists() }

    override fun readNow(path: String): String? = runCatching { file(path).takeIf { it.exists() }?.readText() }.getOrNull()

    override suspend fun write(path: String, text: String) = withContext(Dispatchers.IO) { file(path).writeWhole(text) }

    override suspend fun delete(path: String) = withContext(Dispatchers.IO) { file(path).delete(); Unit }

    override suspend fun setAside(path: String, reads: (String) -> Boolean): Boolean =
        withContext(Dispatchers.IO) { UnreadDocuments.setAside(file(path), reads) }

    override suspend fun list(folder: String, suffix: String): List<StoredFile> = withContext(Dispatchers.IO) {
        file(folder).listFiles { f -> f.name.endsWith(suffix) }.orEmpty().mapNotNull { f ->
            runCatching { StoredFile(f.name, f.readText(), f.lastModified()) }.getOrNull()
        }
    }
}

/**
 * The duel written now and waited for: the app is closing. Off the main thread and never long: the writers lock on
 * the IO pool, so nothing waits on this thread (1.0.85). Whether it was: a save before it may still have the file.
 */
fun Duels.flushNow(): Boolean {
    val g = takeUnsaved()
    return kotlinx.coroutines.runBlocking(Dispatchers.IO) {
        kotlinx.coroutines.withTimeoutOrNull(2000) {
            // One of them that fails holds the others back no longer.
            val kept = runCatching { saveSending() }.isSuccess
            (g == null || saveNow(g)) && kept
        }
    } ?: false
}

/** The desk's and Android's table: its files under [dir] (`<data>/duel/`), played over the local network's sockets. */
fun Duels(dir: File): Duels = Duels(FileDuelStore(dir)).also {
    it.network = DuelNet(it)
    it.match = DuelMatches(it)
}
