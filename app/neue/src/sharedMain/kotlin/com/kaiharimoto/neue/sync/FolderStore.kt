package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.files.WholeBatch
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/**
 * A folder some other app already keeps in sync, as a store (1.0.68): iCloud Drive, Dropbox, OneDrive,
 * Google Drive for desktop, Syncthing. The files go in a `NeueMasterTool` folder inside it, each written
 * whole beside itself and then moved into place, so the syncing app never sends half a file.
 */
class FileFolderStore(private val folder: File) : SyncStore {
    private val root = File(folder, "NeueMasterTool")
    override val label: String = folder.path

    override suspend fun list(folder: String): List<String> = withContext(Dispatchers.IO) {
        val all = File(root, folder).listFiles().orEmpty()
        // Left by a sync that was ended; one of today's may be another device's, at it now.
        all.filter { halfOfOurs(it.name) && System.currentTimeMillis() - it.lastModified() > A_DAY_MS }.forEach { it.delete() }
        all.filter { it.isFile && !it.name.startsWith(".") && !it.name.endsWith(".tmp") }.map { it.name }
    }

    override suspend fun read(name: String): ByteArray? = withContext(Dispatchers.IO) {
        File(root, name).takeIf { it.isFile }?.let { f -> runCatching { f.readBytes() }.getOrElse { throw SyncException("A file in the folder could not be read: ${it.message}", it) } }
    }

    override suspend fun write(name: String, bytes: ByteArray) = withContext(Dispatchers.IO) {
        if (!this@FileFolderStore.folder.isDirectory) throw SyncException("The sync folder is not there any more. Choose it again in Settings › Sync.")
        val target = File(root, name)
        try {
            beside.put(target, bytes)
        } catch (e: java.io.IOException) {
            throw SyncException("A file could not be saved in the sync folder: ${e.message}", e)
        }
    }

    override val near = true

    private val beside = WholeBatch()

    override suspend fun ahead(files: Map<String, ByteArray>) {
        // A folder that is gone is said by [write], and never made again by this.
        if (folder.isDirectory) beside.ahead(files.mapKeys { File(root, it.key) })
    }

    override suspend fun settle() = withContext(Dispatchers.IO) { beside.settle() }

    /** What was written ahead and never put in its place, taken away: the sync is over. */
    fun close() = beside.close()

    override suspend fun delete(name: String) {
        withContext(Dispatchers.IO) { File(root, name).delete() }
    }

    private companion object {
        const val A_DAY_MS = 86_400_000L

        /**
         * Whether [name] is a file an app of ours was writing there: under its device's own word, or as those before 1.3.8 called it, by
         * the file's name alone. Another program's in the folder is not (Syncthing's begin with its name).
         */
        fun halfOfOurs(name: String): Boolean = name.startsWith(".") && (name.endsWith(WholeBatch.LEFT) || OLD.matches(name))

        val OLD = Regex("""\.([0-9a-f]{64}|[^.]+\.json)\.tmp""")
    }
}
