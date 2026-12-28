package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.mastertool.core.present.PresentCodec
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.world.Board
import com.kaiharimoto.mastertool.core.world.World
import com.kaiharimoto.mastertool.core.world.WorldCodec
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * What is open on a page here and was changed on another device: the next edit here is made on what came, and what is written here and not
 * saved yet is not written over. Nothing either device did is lost.
 */
class OpenElsewhereTest {
    private val place = Files.createTempDirectory("place").toFile()
    private val id = "e" + UUID.randomUUID().toString().take(8)

    private inner class Phone : SyncLocal {
        val items = LinkedHashMap<String, ByteArray>()
        private var state = SyncState("d-phone")
        private var at = 0L

        fun puts(path: String, text: String) {
            items[path] = text.encodeToByteArray()
            at = System.currentTimeMillis()
        }

        override suspend fun snapshot() = items.mapValues { (_, bytes) -> LocalItem.of(bytes, at) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean { if (bytes == null) items.remove(path) else items[path] = bytes; return true }
        suspend fun sync() { state = SyncEngine(FileFolderStore(place), this, "d-phone", "Phone", System::currentTimeMillis).run(state).first }
        fun holds(path: String) = items[path]?.decodeToString().orEmpty()
    }

    private fun here(path: String) = File(Platform.dataDir, path)

    @Test
    fun aNoteMadeInAnOpenReplayIsPutBesideTheOtherDevicesNote() = held("duel/replays/$id.json") { h, phone, path ->
        val game = DuelGame.start(DuelHeader(id = id, seed = 5))
        val here = here(path).apply { parentFile.mkdirs() }
        here.writeText(DuelCodec.encode(game.record("Made up", saved = 1)))
        onMain { h.duel.openReplay(id) }
        until { h.duel.replay?.id == id }
        assertNull(h.syncs())
        phone.sync()
        val there = checkNotNull(DuelCodec.decode(phone.holds(path)))
        phone.puts(path, DuelCodec.encode(Replays.annotate(there, 0, "Said on the phone", 0)))
        phone.sync()
        assertNull(h.syncs())
        onMain { h.duel.replayer.note("Said at the desk") }
        until { "Said at the desk" in here.readText() }
        assertTrue("Said on the phone" in here.readText(), here.readText())
    }

    @Test
    fun aBoardPinnedInAnOpenWorldIsPutBesideTheOtherDevicesBoard() = held("world/$id/world.json") { h, phone, path ->
        val file = here(path).apply { parentFile.mkdirs() }
        file.writeText(WorldCodec.encode(World(id, "Made up", updated = 1)))
        onMain { h.world.load() }
        until { h.world.list.any { it.id == id } }
        onMain { h.world.openWorld(id) }
        assertNull(h.syncs())
        phone.sync()
        val there = checkNotNull(WorldCodec.decode(phone.holds(path)))
        phone.puts(path, WorldCodec.encode(there.put(Board("phone", "Pinned on the phone")).copy(updated = System.currentTimeMillis())))
        phone.sync()
        assertNull(h.syncs())
        onMain { h.world.putBoard("desk", "markdown", "Pinned at the desk", "words", null).getOrThrow() }
        assertEquals(listOf("Pinned on the phone", "Pinned at the desk"), WorldCodec.decode(file.readText())!!.boards.map { it.title })
    }

    @Test
    fun theFileInTheWorldsEditorIsTheOneThatCame() = inEditor { h, phone, path ->
        phone.puts(path, "// from the phone\n")
        phone.sync()
        assertNull(h.syncs())
        assertEquals("// from the phone\n", onMain { h.world.editorText })
    }

    @Test
    fun wordsInTheWorldsEditorThatAreNotSavedAreNotWrittenOverWhatCameUnsaid() = inEditor { h, phone, path ->
        onMain { h.world.personEdited("// from the desk\n") }
        phone.puts(path, "// from the phone\n")
        phone.sync()
        assertNull(h.syncs())
        assertEquals("// at first\n", here(path).readText(), "it waits")
        assertTrue(onMain { h.world.keepEditor() })
        assertNull(h.syncs())
        assertEquals("// from the desk\n", here(path).readText())
        val kept = here("sync/kept").walk().filter { it.isFile }.map { it.readText() }.toList()
        assertTrue("// from the phone\n" in kept, "$kept")
    }

    private fun inEditor(test: suspend (NeueHolders, Phone, String) -> Unit) = held("world/$id/files/a.js") { h, phone, path ->
        here("world/$id/files").mkdirs()
        here("world/$id/world.json").writeText(WorldCodec.encode(World(id, "Made up", updated = 1, open = "a.js")))
        here(path).writeText("// at first\n")
        onMain { h.world.load() }
        until { h.world.list.any { it.id == id } }
        onMain { h.world.openWorld(id) }
        assertEquals("// at first\n", onMain { h.world.editorText })
        assertNull(h.syncs())
        phone.sync()
        test(h, phone, path)
    }

    /** The slide deck's file is written, and the rest of the sync goes on while the person edits. */
    @Test
    fun anEditMadeInAPresentationBeforeTheSyncEndsIsMadeOnWhatCame() = held("present/$id.json") { h, phone, path ->
        val first = Presentation(id, name = "Made up", slides = listOf(Slide("s1")), updatedAt = 1)
        val file = here(path).apply { parentFile.mkdirs() }
        file.writeText(PresentCodec.encode(first))
        onMain { h.present.reload() }
        until { h.present.library.any { it.id == id } }
        onMain { h.present.openIt(h.present.library.first { it.id == id }) }
        val came = first.copy(slides = first.slides + Slide("s2"), updatedAt = 2)
        val local = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        assertTrue(local.apply(path, PresentCodec.encode(came).encodeToByteArray()))
        onMain { h.present.rename("Named at the desk") }
        assertTrue(onMain { h.present.flushNow() })
        val now = checkNotNull(PresentCodec.decode(file.readText()))
        assertEquals("Named at the desk" to listOf("s1", "s2"), now.name to now.slides.map { it.id })
        // One not written yet is not written over: what came waits.
        onMain { h.present.rename("Again") }
        assertTrue(!local.apply(path, PresentCodec.encode(came.copy(name = "On the phone", updatedAt = 3)).encodeToByteArray()))
        assertTrue(onMain { h.present.flushNow() })
        assertEquals("Again", PresentCodec.decode(file.readText())?.name)
    }

    private fun held(path: String, test: suspend (NeueHolders, Phone, String) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val sync = here("sync").apply { deleteRecursively() }
        val h = TestHolders.make(scope, cards = emptyList())
        try {
            onMain { h.prep.load(); h.neue.start() }
            until { h.neue.ready && h.webs.loaded && h.prep.loaded }
            onMain { h.sync.update { SyncPrefs(service = SyncPrefs.FOLDER, folder = place.path, deviceName = "Desk", auto = false) } }
            test(h, Phone(), path)
        } finally {
            scope.cancel()
            place.deleteRecursively()
            sync.deleteRecursively()
            here(path).delete()
            here("world/$id").deleteRecursively()
        }
    }

    private suspend fun <T> onMain(body: suspend () -> T) = withContext(Dispatchers.Main) { body() }

    /** One sync to its end, and what went wrong with it. */
    private suspend fun NeueHolders.syncs(): String? {
        val before = sync.last
        onMain { sync.syncNow() }
        until { !sync.running && (sync.last !== before || sync.problem != null) }
        return sync.problem
    }

    private suspend fun until(done: () -> Boolean) = withTimeout(60_000) { while (!done()) delay(5) }
}
