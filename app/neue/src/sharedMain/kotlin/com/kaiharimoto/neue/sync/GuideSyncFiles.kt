package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.files.WholeFiles
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.BookLocks
import com.kaiharimoto.neue.ai.GuideArtworkStore
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import kotlinx.coroutines.CancellationException

/** Transfers of distinct packs. Already installed artwork contributes no transfer. */
data class GuideArtTransfers(val sent: Int = 0, val received: Int = 0, val failed: Int = 0)

/** One sync pass. Keep network calls outside both the editor's lock and the file writer's monitor. */
internal class GuideSyncFiles(private val files: AiFiles, private val art: GuideArtworkStore) {
    private data class Reference(val bookHash: String, val assetId: String)
    private val references = mutableMapOf<String, Reference>()

    private fun <T> locked(path: String, block: (Path) -> T): T {
        val deck = requireNotNull(InboundPath.guideDeck(path))
        val file = files.file(path.removePrefix("ai/")).toPath()
        return BookLocks.with(deck) {
            synchronized(files) {
                require(!Files.isSymbolicLink(files.root.toPath()) && !Files.isSymbolicLink(file.parent) &&
                    file.toFile().canonicalFile.parentFile == files.root.canonicalFile.resolve("guides")) {
                    "The guide folder must be local."
                }
                block(file)
            }
        }
    }

    private fun read(file: Path): ByteArray? {
        if (Files.notExists(file, NOFOLLOW_LINKS)) return null
        require(Files.isRegularFile(file, NOFOLLOW_LINKS)) { "The guide must be a local file." }
        return Files.newInputStream(file, NOFOLLOW_LINKS).use { it.readBytes() }
    }

    /** Bind the reference to the very bytes in the plan, including the result of a merge. */
    private fun note(path: String, bytes: ByteArray?, hash: String?) {
        if (!path.endsWith(".book.json")) return
        references.remove(path)
        if (bytes == null || hash == null) return
        val home = GuideBook.read(bytes.decodeToString())?.home ?: return
        if (home.enabled && home.artwork == "custom" && home.assetId.isNotEmpty() && home.problem() == null) {
            references[path] = Reference(hash, home.assetId)
        }
    }

    /** Neither mtime nor size identifies an edit. A later upload must use these exact bytes. */
    fun snapshot(path: String): LocalItem {
        val (bytes, at) = locked(path) { file ->
            val bytes = read(file) ?: throw SyncException("A guide moved during sync. Try syncing again.")
            bytes to Files.getLastModifiedTime(file, NOFOLLOW_LINKS).toMillis()
        }
        val item = LocalItem.of(bytes, at)
        note(path, bytes, item.hash)
        return item
    }

    fun apply(path: String, bytes: ByteArray?, expectedHash: String?) {
        locked(path) { file ->
            fun checkCurrent() {
                if (read(file)?.let { Sha256.hex(it) } != expectedHash) {
                    throw SyncException("A guide changed while syncing. Your edits are safe. Sync again to include them.")
                }
            }
            if (bytes == null) {
                checkCurrent()
                Files.deleteIfExists(file)
            } else {
                Files.createDirectories(file.parent)
                val temp = Files.createTempFile(file.parent, ".guide-", ".tmp")
                try {
                    // On the disk before it takes the other's place: a power cut else leaves an empty guide under its name (B1265).
                    temp.toFile().outputStream().use {
                        it.write(bytes)
                        WholeFiles.flush(it, file.toFile())
                    }
                    checkCurrent()
                    Files.move(temp, file, ATOMIC_MOVE, REPLACE_EXISTING)
                    WholeFiles.settle(file.parent.toFile())
                } finally {
                    Files.deleteIfExists(temp)
                }
            }
        }
        note(path, bytes, bytes?.let { Sha256.hex(it) })
    }

    /**
     * The book already names its immutable blob. A separate manifest item would cause older readers
     * to announce a deletion for a path they cannot store. A later pass can fill in a missing pack
     * even when no book changed. Unavailable or invalid artwork must not interrupt text sync.
     */
    suspend fun syncArt(store: SyncStore, agreed: Map<String, Version>, knownBlobs: Set<String>? = null): GuideArtTransfers {
        val ids = references.mapNotNull { (path, ref) -> ref.assetId.takeIf { agreed[path]?.content == ref.bookHash } }.toSet()
        if (ids.isEmpty()) return GuideArtTransfers()
        val remote = knownBlobs ?: optional { store.list(Sync.BLOBS).toHashSet() } ?: return GuideArtTransfers(failed = ids.size)
        var sent = 0
        var received = 0
        var failed = 0
        for (id in ids) {
            val blob = Sync.BLOBS + "/" + id
            if (id !in remote) {
                if (optional { store.write(blob, art.exportSynced(id)) } != null) sent++ else failed++
            } else if (!art.installed(id)) {
                val installed = optional { store.read(blob)?.let { art.installSynced(id, it) } }
                if (installed != null) received++ else failed++
            }
        }
        return GuideArtTransfers(sent, received, failed)
    }

    private suspend fun <T> optional(block: suspend () -> T): T? = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (_: Exception) {
        null // A partial store transfer or unreadable local archive is retried at the next sync.
    }
}
