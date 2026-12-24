package com.kaiharimoto.neue.platform

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prep.PrepCodec
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.sync.LocalItem
import com.kaiharimoto.mastertool.core.sync.SyncEngine
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import com.kaiharimoto.neue.sync.SyncMemory
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import java.nio.file.Files
import java.util.Properties
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A stored document of the person's that does not read is kept, never written over first, and never sent as empty (B643). */
class UnreadDocumentsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val root = Files.createTempDirectory("unread").toFile()
    private val was = UnreadDocuments.folder

    @BeforeTest fun here() {
        UnreadDocuments.folder = { File(root, "backups/unread") }
        UnreadDocuments.reset()
    }

    @AfterTest fun back() {
        UnreadDocuments.folder = was
        UnreadDocuments.reset()
        root.deleteRecursively()
    }

    private fun database(): MasterToolDatabase {
        val driver = JdbcSqliteDriver(JdbcSqliteDriver.IN_MEMORY, Properties(), MasterToolDatabase.Schema)
        return DatabaseFactory.create { driver }
    }

    private fun MasterToolDatabase.row(key: String) = preferenceQueries.selectByKey(key).executeAsOneOrNull()
    private fun kept() = UnreadDocuments.names().map { File(UnreadDocuments.folder(), it).readText() }.toSet()

    @Test
    fun eachIsKeptWholeOnceAndTheAppGoesOn() = runBlocking {
        val db = database()
        val broken = mapOf(
            NeuePreferences.KEY to """{"theme":{"new":1}}""", WebLibrary.KEY to """{"webs":"new é"}""",
            PrepDoc.KEY to """{"active":{"new":1}}""", PreferencesRepository.KEY to "{",
        )
        broken.forEach { (k, v) -> db.preferenceQueries.upsert(k, v) }
        repeat(2) {
            val repository = PreferencesRepository(db, Dispatchers.IO, UnreadDocuments)
            assertEquals(NeuePreferences.DEFAULT, repository.loadNeue())
            assertEquals(WebLibrary.EMPTY, repository.loadWebs())
            assertEquals(PrepDoc.EMPTY, repository.loadPrep())
            repository.load()
            broken.forEach { (k, v) -> assertEquals(v, db.row(k), "reading writes nothing over it") }
        }
        assertEquals(broken.values.toSet(), kept())
        assertEquals(4, UnreadDocuments.names().size)
        assertNotNull(UnreadDocuments.untold())
        UnreadDocuments.told()
        assertNull(UnreadDocuments.untold(), "said once")
        val repository = PreferencesRepository(db, Dispatchers.IO, UnreadDocuments)
        repository.loadPrep()
        repository.savePrep(PrepDoc(active = "e"))
        assertEquals("e", repository.loadPrep().active)
        assertTrue(broken.getValue(PrepDoc.KEY) in kept())
    }

    @Test
    fun oneWrittenBeforeItWasEverReadIsKeptFirst() = runBlocking {
        val db = database()
        db.preferenceQueries.upsert(NeuePreferences.KEY, "{\"theme\":[]}")
        PreferencesRepository(db, Dispatchers.IO, UnreadDocuments).saveNeue(NeuePreferences.DEFAULT)
        assertEquals(setOf("{\"theme\":[]}"), kept())
    }

    @Test
    fun oneThatCannotBeKeptIsNotWrittenOver() = runBlocking {
        File(root, "backups").writeText("in the way")
        val db = database()
        db.preferenceQueries.upsert(WebLibrary.KEY, "[]")
        val repository = PreferencesRepository(db, Dispatchers.IO, UnreadDocuments)
        assertFalse(UnreadDocuments.lost)
        repository.loadWebs()
        repository.saveWebs(WebLibrary(listOf(DeckWeb("w", "New"))))
        assertEquals("[]", db.row(WebLibrary.KEY))
        assertTrue(UnreadDocuments.lost, "and sync waits")
        repository.savePrep(PrepDoc(active = "e"))
        assertEquals("e", repository.loadPrep().active, "the others go on")
    }

    @Test
    fun whatADeckCarriesIsKept() = runBlocking {
        val db = database()
        val decks = DeckRepository(db, { 1L }, Dispatchers.IO, UnreadDocuments)
        decks.save("fox", "Fox", Deck(main = listOf(CardId(1))))
        db.deckQueries.upsert("fox", "Fox", "1", "", "", "", "{\"groups\":", 1, 1)
        assertNull(decks.byId("fox")!!.extended)
        assertEquals(setOf("{\"groups\":"), kept())
        assertTrue(UnreadDocuments.names().single().startsWith("deck-fox-"))
    }

    // ---- with another device ----------------------------------------------------------------------------------------------

    private class Store : SyncStore {
        override val label = "Test"
        val data = mutableMapOf<String, ByteArray>()
        override suspend fun list(folder: String) = data.keys.filter { it.startsWith("$folder/") }.map { it.substringAfter('/') }
        override suspend fun read(name: String) = data[name]?.copyOf()
        override suspend fun write(name: String, bytes: ByteArray) { data[name] = bytes.copyOf() }
        override suspend fun delete(name: String) { data -= name }
    }

    private var now = 10_000_000_000_000L

    private inner class Other(val store: Store) : SyncLocal {
        val items = mutableMapOf<String, Pair<ByteArray, Long>>()
        var state = SyncState("other")
        fun text(path: String) = items[path]?.first?.decodeToString()
        override suspend fun snapshot() = items.mapValues { LocalItem.of(it.value.first, it.value.second) }
        override suspend fun apply(path: String, bytes: ByteArray?): Boolean {
            if (bytes == null) items -= path else items[path] = bytes to now++
            return true
        }
        suspend fun sync() { state = SyncEngine(store, this, "other", "other", { now++ }).run(state).first }
    }

    private val seen = SeenTimes(File(root, "sync/seen.json")) { now++ }

    private suspend fun sync(h: NeueHolders, store: Store) {
        val memory = SyncMemory(File(root, "sync").also { it.mkdirs() }) { UnreadDocuments.names() }
        val state = memory.read("folder:made-up") { "here" }
        memory.write(SyncEngine(store, NeueSyncLocal(h, seen), state.device, "here", { now++ }).run(state).first, "folder:made-up")
    }

    private suspend fun opened(stored: Map<String, String>): NeueHolders {
        val h = TestHolders.make(scope, stored = stored, unread = UnreadDocuments)
        h.prep.load()
        withTimeout(10_000) { while (!h.webs.loaded || !h.prep.loaded) delay(10) }
        return h
    }

    @Test
    fun websAndPrepThatDoNotReadHereAreBroughtBackFromTheOtherDevice() = runBlocking {
        val store = Store()
        val other = Other(store)
        val first = opened(emptyMap())
        first.webs.adopt(DeckWeb("w", "A field", updatedAtEpochMs = 5))
        first.prep.commit(PrepDoc(active = "e", sources = listOf("AI")))
        sync(first, store)
        other.sync()
        sync(first, store)
        val web = assertNotNull(other.text("webs/w.json"))
        // Opened again, and neither reads.
        val again = opened(mapOf(WebLibrary.KEY to "{\"webs\":\"new\"}", PrepDoc.KEY to "{\"active\":[]}"))
        assertEquals(0, again.webs.library.webs.size)
        repeat(3) {
            sync(again, store)
            other.sync()
            assertEquals(web, other.text("webs/w.json"), "never deleted there")
            assertEquals("e", PrepCodec.decode(other.text(NeueSyncLocal.PREP)).active)
        }
        assertEquals("A field", again.webs.library.byId("w")?.name)
        assertEquals("e", again.prep.doc.active)
        // It is a device like any other again.
        again.webs.forget("w")
        sync(again, store)
        other.sync()
        assertNull(other.text("webs/w.json"))
    }
}
