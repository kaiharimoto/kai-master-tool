package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.sync.Sha256
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncException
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
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideSyncFilesTest {
    private val path = "ai/" + GuideBook.path("demo")

    private class Device(root: File) {
        val files = AiFiles(File(root, "ai"))
        val art = GuideArtworkStore(File(root, "guide-art"))
        val guides = GuideSyncFiles(files, art)
    }

    private class Store : SyncStore {
        override val label = "Test"
        val blobs = mutableMapOf<String, ByteArray>()
        var reads = 0
        var writes = 0
        override suspend fun list(folder: String): List<String> {
            assertEquals(Sync.BLOBS, folder)
            return blobs.keys.map { it.substringAfter('/') }
        }
        override suspend fun read(name: String): ByteArray? {
            reads++
            return blobs[name]
        }
        override suspend fun write(name: String, bytes: ByteArray) {
            writes++
            blobs[name] = bytes
        }
        override suspend fun delete(name: String) { error("Never delete artwork") }
    }

    private fun devices(test: suspend (Device, Device, Store) -> Unit) = runBlocking {
        val root = Files.createTempDirectory("guide-sync").toFile()
        try {
            test(Device(File(root, "one")), Device(File(root, "two")), Store())
        } finally {
            root.deleteRecursively()
        }
    }

    private fun book(id: String, enabled: Boolean = true) = GuideBook.write(
        GuideBook("Example", home = GuideHome(enabled = enabled, artwork = "custom", assetId = id)),
    ).encodeToByteArray()

    @Test fun referencedArtTravelsOnceEvenIfTheBookWasAlreadyAgreed() = devices { one, two, store ->
        val id = one.art.install("<p>Art</p>".encodeToByteArray(), "index.html")
        val unused = one.art.install("<p>Other</p>".encodeToByteArray(), "index.html")
        val inactive = "ai/" + GuideBook.path("inactive")
        one.guides.apply(inactive, book(unused, enabled = false), null)
        one.guides.apply(path, book(id), null)
        val item = one.guides.snapshot(path)
        val agreed = mapOf(path to Version(item.hash), inactive to Version(one.guides.snapshot(inactive).hash))
        two.guides.apply(path, item.bytes(), null)
        assertEquals(GuideArtTransfers(failed = 1), two.guides.syncArt(store, agreed))
        assertEquals(GuideArtTransfers(), one.guides.syncArt(store, emptyMap()))
        assertTrue(store.blobs.isEmpty())

        assertEquals(GuideArtTransfers(sent = 1), one.guides.syncArt(store, agreed))
        assertEquals(setOf("blobs/$id"), store.blobs.keys)
        val next = GuideSyncFiles(two.files, two.art)
        next.snapshot(path)
        assertEquals(GuideArtTransfers(received = 1), next.syncArt(store, agreed))
        assertContentEquals(one.art.export(id), two.art.export(id))
        assertFalse(two.art.installed(unused))
        assertEquals(GuideArtTransfers(), next.syncArt(store, agreed))
        assertEquals(1, store.reads)
        assertEquals(1, store.writes)
    }

    @Test fun aBadBlobCanNeverInstallUnderEitherDigestOrReplaceTheGuide() = devices { one, two, store ->
        val id = one.art.install("<p>Original</p>".encodeToByteArray(), "index.html")
        val other = one.art.install("<p>Other</p>".encodeToByteArray(), "index.html")
        val malformed = one.art.export(id).dropLast(16).toByteArray()
        for ((expected, incoming) in listOf(id to one.art.export(other), Sha256.hex(malformed) to malformed)) {
            val before = two.files.read(GuideBook.path("demo"))?.let { Sha256.hex(it.encodeToByteArray()) }
            val content = book(expected)
            two.guides.apply(path, content, before)
            store.blobs["blobs/$expected"] = incoming
            assertEquals(GuideArtTransfers(failed = 1), two.guides.syncArt(store, mapOf(path to Version(Sha256.hex(content)))))
            assertFalse(two.art.installed(expected))
            assertFalse(two.art.installed(other))
            assertContentEquals(content, two.guides.snapshot(path).bytes())
        }
        assertEquals(2, store.reads)
        assertEquals(0, store.writes)
    }

    @Test fun aConcurrentEditOrCreationWinsEvenWithTheSameSizeAndTimestamp() = devices { one, _, _ ->
        for (rel in listOf(GuideBook.path("demo"), BookNotes.path("demo"), BookSuggestions.path("demo"))) {
            val path = "ai/$rel"
            val first = """{"title":"A"}"""
            val edited = """{"title":"B"}"""
            one.files.write(rel, first)
            val file = one.files.file(rel)
            val stamp = file.lastModified()
            val base = one.guides.snapshot(path)
            one.files.write(rel, edited)
            file.setLastModified(stamp)
            assertContentEquals(first.encodeToByteArray(), base.bytes())
            assertFailsWith<SyncException> { one.guides.apply(path, null, base.hash) }
            assertFailsWith<SyncException> { one.guides.apply(path, first.encodeToByteArray(), base.hash) }
            assertFailsWith<SyncException> { one.guides.apply(path, first.encodeToByteArray(), null) }
            assertEquals(edited, one.files.read(rel))
            one.guides.apply(path, null, one.guides.snapshot(path).hash)
            assertFalse(file.exists())
            assertTrue(file.parentFile.list().orEmpty().none { it.endsWith(".tmp") })
        }
    }
}
