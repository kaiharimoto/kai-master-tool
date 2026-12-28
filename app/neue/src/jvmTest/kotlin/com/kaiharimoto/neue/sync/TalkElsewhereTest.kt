package com.kaiharimoto.neue.sync

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelRecord
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.ChangedMeanwhile
import com.kaiharimoto.neue.ai.saveByHand
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A conversation open in Ai's panel here, gone on with on another device: what was said there is on screen here before the next
 * message, and one Ai works in is not written over. Nothing either device said is lost.
 */
class TalkElsewhereTest {
    private val place = Files.createTempDirectory("place").toFile()
    private val path = "ai/sessions/s1.json"
    private val file = File(Platform.dataDir, path)
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    private inner class Phone : SyncLocal {
        val items = LinkedHashMap<String, ByteArray>()
        private var state = SyncState("d-phone")
        private var at = 0L

        fun says(session: AiSession) {
            items[path] = json.encodeToString(AiSession.serializer(), session).encodeToByteArray()
            at = System.currentTimeMillis()
        }

        override suspend fun snapshot() = items.mapValues { (_, bytes) -> LocalItem.of(bytes, at) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean { if (bytes == null) items.remove(path) else items[path] = bytes; return true }
        suspend fun sync() { state = SyncEngine(FileFolderStore(place), this, "d-phone", "Phone", System::currentTimeMillis).run(state).first }
        fun holds() = items[path]?.decodeToString().orEmpty()
    }

    private fun said(vararg words: String) = AiSession("s1", turns = words.map { ChatTurn.user(it, at = 1) }, updatedAt = words.size.toLong())

    @Test
    fun whatWasSaidElsewhereIsInTheConversationTheNextMessageGoesInto() = held { h, phone ->
        phone.says(said("One", "Two, on the phone"))
        phone.sync()
        assertNull(h.syncs())
        val on = onMain { h.ai.session!! }
        assertEquals(2, on.turns.size, "it is on screen")
        onMain { h.ai.commit(on.copy(turns = on.turns + ChatTurn.user("Three, at the desk", at = 3))) }
        h.ai.saved()
        assertNull(h.syncs())
        phone.sync()
        assertTrue("on the phone" in phone.holds() && "at the desk" in phone.holds(), phone.holds())
    }

    @Test
    fun oneAiWorksInIsNotWrittenOverAndNothingIsLost() = held { h, phone ->
        phone.says(said("One", "Two, on the phone"))
        phone.sync()
        onMain { h.ai.running = true }
        assertNull(h.syncs())
        assertEquals(1, onMain { h.ai.session!!.turns.size })
        assertTrue("on the phone" !in file.readText(), "written over while Ai works in it")
        onMain { h.ai.commit(said("One", "Two, at the desk")); h.ai.running = false }
        h.ai.saved()
        assertNull(h.syncs())
        assertTrue("at the desk" in file.readText())
        val kept = File(Platform.dataDir, "sync/kept").walk().filter { it.isFile }.map { it.readText() }.toList()
        assertTrue(kept.any { "on the phone" in it }, "$kept")
    }

    @Test
    fun oneAiWorkedInWithoutAWordMoreIsTakenByTheNextSync() = held { h, phone ->
        phone.says(said("One", "Two, on the phone"))
        phone.sync()
        onMain { h.ai.running = true }
        assertNull(h.syncs())
        onMain { h.ai.running = false }
        assertNull(h.syncs())
        assertEquals(2, onMain { h.ai.session!!.turns.size })
        assertTrue("on the phone" in file.readText())
    }

    /**
     * What a sync puts in place while it goes on, before the pages are told: a presentation in the editor, a replay on the table and a
     * file in the World's editor are on screen as they came, and the next change is made to that.
     */
    @Test
    fun whatStandsOpenIsWhatCame() = held { h, _ ->
        val seen = SeenTimes(File(Platform.dataDir, "sync/seen-open.json")) { 0L }
        /** [at] as another device has it, [from] made [to], put in its place by a sync that is not over. */
        suspend fun comes(at: String, from: String, to: String): Boolean {
            val was = File(Platform.dataDir, at).readText()
            check(from in was) { was }
            val local = NeueSyncLocal(h, seen)
            local.snapshot()
            return local.apply(at, was.replace(from, to).encodeToByteArray())
        }
        fun now(at: String) = File(Platform.dataDir, at).readText()

        val talk = "present/open-elsewhere.json"
        onMain {
            h.present.ensureLoaded()
            h.present.create(Presentation(id = "open-elsewhere", name = "As it was", slides = listOf(Slide(id = "s-one"))))
            assertTrue(h.present.flushNow())
        }
        assertTrue(comes(talk, "s-one", "s-phone"))
        onMain { h.present.rename("Renamed at the desk"); assertTrue(h.present.flushNow()) }
        assertTrue("s-phone" in now(talk) && "Renamed at the desk" in now(talk), now(talk))
        onMain { h.present.rename("Not written yet") }
        assertFalse(comes(talk, "s-phone", "s-again"), "an edit made here waits to be written")
        onMain { assertTrue(h.present.flushNow()) }
        assertTrue("Not written yet" in now(talk))

        val replay = "duel/replays/open-elsewhere.json"
        File(Platform.dataDir, replay).apply { parentFile.mkdirs() }.writeText(DuelCodec.encode(DuelRecord(DuelHeader(), name = "Long game", saved = 5)))
        onMain { h.duel.openReplay("open-elsewhere") }
        until { h.duel.replay != null }
        assertTrue(comes(replay, "Long game", "Named on the phone"))
        onMain { h.duel.note("Noted at the desk") }
        until { "Noted at the desk" in now(replay) }
        assertTrue("Named on the phone" in now(replay), now(replay))

        val world = onMain { h.world.create("Lamps", null) }
        onMain { h.world.showFile("README.md") }
        val file = "world/${world.id}/files/README.md"
        assertTrue(comes(file, "# Lamps", "# Lamps, by the phone"))
        assertTrue(comes("world/${world.id}/world.json", "Lamps", "Lanterns"))
        onMain {
            assertTrue("by the phone" in h.world.editorText, h.world.editorText)
            h.world.personEdited(h.world.editorText + "More at the desk")
            assertFalse(comes(file, "by the phone", "by the phone again"), "what is typed is not saved yet")
            assertTrue(h.world.keepEditor())
        }
        assertTrue("by the phone" in now(file) && "More at the desk" in now(file), now(file))
        assertTrue("Lanterns" in now("world/${world.id}/world.json"), "its record is written on from what came")
        listOf(talk, replay, "world/${world.id}").forEach { File(Platform.dataDir, it).deleteRecursively() }
    }

    /** The voice open in its editor while a sync brings another device's: what each changed stays, and two that cannot be laid together are not. */
    @Test
    fun aVoiceChangedOnBothLosesNeither() = held { h, _ ->
        val voice = File(Platform.dataDir, "ai/SOUL.md")
        val opened = "Be calm.\n\n- Short\n"
        val came = "Be calm, by the phone.\n\n- Short\n"
        voice.writeText(came)
        h.ai.saveByHand("SOUL.md", opened, "Be calm.\n\n- Short\n- Kind\n")
        assertEquals("Be calm, by the phone.\n\n- Short\n- Kind\n", voice.readText())
        voice.writeText("Be calm.\n\n- Long\n")
        h.ai.saveByHand("SOUL.md", opened, "Be quick.\n\n- Short\n")
        assertEquals("Be quick.\n\n- Long\n", voice.readText())
        voice.writeText(came)
        assertFailsWith<ChangedMeanwhile> { h.ai.saveByHand("SOUL.md", opened, "Be quick.\n\n- Short\n") }
        assertEquals(came, voice.readText())
        voice.delete()
    }

    /** The conversation of one message on both devices, and open here. */
    private fun held(test: suspend (NeueHolders, Phone) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val sync = File(Platform.dataDir, "sync").apply { deleteRecursively() }
        file.delete()
        val h = TestHolders.make(scope, cards = emptyList())
        try {
            onMain { h.prep.load(); h.neue.start() }
            until { h.neue.ready && h.webs.loaded && h.prep.loaded }
            onMain { h.sync.update { SyncPrefs(service = SyncPrefs.FOLDER, folder = place.path, deviceName = "Desk", auto = false) } }
            onMain { h.ai.commit(said("One")) }
            h.ai.saved()
            assertNull(h.syncs())
            val phone = Phone()
            phone.sync()
            assertTrue("One" in phone.holds())
            test(h, phone)
        } finally {
            scope.cancel()
            place.deleteRecursively()
            sync.deleteRecursively()
            file.delete()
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
