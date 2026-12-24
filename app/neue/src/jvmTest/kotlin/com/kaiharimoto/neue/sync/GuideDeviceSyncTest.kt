package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.Version
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.GuideArtworkStore
import kotlinx.coroutines.runBlocking
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A pre-art agreement becomes complete without editing the book or adding a manifest path. */
class GuideDeviceSyncTest {
    private class Store : SyncStore {
        override val label = "Test"
        val data = mutableMapOf<String, ByteArray>()
        val reads = mutableListOf<String>()
        override suspend fun list(folder: String) = data.keys.filter { it.startsWith("$folder/") }.map { it.substringAfter('/') }
        override suspend fun read(name: String): ByteArray? {
            reads += name
            return data[name]?.copyOf()
        }
        override suspend fun write(name: String, bytes: ByteArray) { data[name] = bytes.copyOf() }
        override suspend fun delete(name: String) { error("No deletes expected") }
    }

    private class Device(root: File, val id: String) : SyncLocal {
        val files = AiFiles(File(root, "$id/ai"))
        val art = GuideArtworkStore(File(root, "$id/guide-art"))
        var state = SyncState(id)
        private lateinit var guides: GuideSyncFiles
        private var includeArt = false
        private var transfers = GuideArtTransfers()

        suspend fun sync(store: Store, withArt: Boolean = true): GuideArtTransfers {
            includeArt = withArt
            transfers = GuideArtTransfers()
            guides = GuideSyncFiles(files, art)
            state = SyncEngine(store, this, id, id, { 1_000L }).run(state).first
            return transfers
        }

        override suspend fun snapshot(): Map<String, LocalItem> = buildMap {
            for (rel in listOf(GuideBook.path("deck"), BookNotes.path("deck"))) {
                if (files.file(rel).isFile) put("ai/$rel", guides.snapshot("ai/$rel"))
            }
        }

        override suspend fun apply(path: String, bytes: ByteArray?): Boolean { error("Expected the checked guide writer for $path") }

        override suspend fun applyGuide(path: String, bytes: ByteArray?, expectedHash: String?): Boolean {
            guides.apply(path, bytes, expectedHash)
            return true
        }

        override suspend fun syncGuideArt(store: SyncStore, agreed: Map<String, Version>, knownBlobs: Set<String>?) {
            if (includeArt) transfers = guides.syncArt(store, agreed, knownBlobs)
        }
    }

    @Test fun anExistingAgreementPicksUpThePackAndTheSecondDeviceSendsEditsBack() = runBlocking {
        val root = Files.createTempDirectory("guide-devices").toFile()
        try {
            val store = Store()
            val a = Device(root, "desktop")
            val b = Device(root, "laptop")
            val id = a.art.install("<p>A private cover</p>".encodeToByteArray(), "index.html")
            val bookPath = GuideBook.path("deck")
            val notesPath = BookNotes.path("deck")
            val section = GuideBook.Section("first", "First decision", listOf(Block.Text("Wait.", id = "opening")))
            val book = GuideBook(
                title = "Example",
                home = GuideHome(enabled = true, artwork = "custom", assetId = id),
                chapters = listOf(GuideBook.Chapter("start", "Start", sections = listOf(section))),
            )
            a.files.write(bookPath, GuideBook.write(book))
            a.sync(store, withArt = false)
            b.sync(store, withArt = false)
            assertEquals(a.state.items, b.state.items)
            assertEquals(setOf("ai/$bookPath"), a.state.items.keys)
            assertFalse("blobs/$id" in store.data)
            assertFalse(b.art.installed(id))

            val original = a.state.items
            assertEquals(GuideArtTransfers(sent = 1), a.sync(store))
            assertEquals(GuideArtTransfers(received = 1), b.sync(store))
            assertEquals(original, b.state.items)
            assertContentEquals(a.art.export(id), b.art.export(id))

            val read = requireNotNull(GuideBook.read(b.files.read(bookPath)))
            val edited = read.copy(bigIdea = "Wait for the last action.")
            b.files.write(bookPath, GuideBook.write(edited))
            val notes = BookNotes().note("opening", "Check the hand.", at = 55)
            b.files.write(notesPath, BookNotes.write(notes))
            assertEquals(GuideArtTransfers(), b.sync(store))
            assertEquals(GuideArtTransfers(), a.sync(store))
            assertEquals(edited, GuideBook.read(a.files.read(bookPath)))
            assertEquals(notes, BookNotes.read(a.files.read(notesPath)))
            assertEquals(setOf("ai/$bookPath", "ai/$notesPath"), a.state.items.keys)
            assertEquals(1, store.reads.count { it == "blobs/$id" })
            assertTrue(a.art.installed(id))
        } finally {
            root.deleteRecursively()
        }
    }
}
