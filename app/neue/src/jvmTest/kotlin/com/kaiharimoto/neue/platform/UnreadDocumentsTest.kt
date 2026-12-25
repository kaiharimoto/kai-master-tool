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
import com.kaiharimoto.mastertool.core.sync.SyncException
import com.kaiharimoto.mastertool.core.sync.SyncLocal
import com.kaiharimoto.mastertool.core.sync.SyncState
import com.kaiharimoto.mastertool.core.sync.SyncStore
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import com.kaiharimoto.neue.sync.SyncMark
import com.kaiharimoto.neue.sync.SyncMemory
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.File
import java.nio.file.Files
import java.util.Properties
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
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
        val untold = UnreadDocuments.untold()
        val said = UnreadDocuments.words(untold)
        for (what in listOf("your webs", "your tournament prep", "your settings", "set it up again in Settings › Sync")) assertTrue(what in said, said)
        // Of two found at once, one said is not the other said.
        UnreadDocuments.told(untold.take(1))
        assertEquals(untold.drop(1), UnreadDocuments.untold())
        UnreadDocuments.told(untold.drop(1))
        assertEquals(emptyList(), UnreadDocuments.untold(), "said once")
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
        assertTrue("a deck's groups and siding" in UnreadDocuments.words(UnreadDocuments.untold()))
    }

    @Test
    fun aDeckSavedBeforeItWasEverReadKeepsWhatItCarried() = runBlocking {
        val db = database()
        db.deckQueries.upsert("fox", "Fox", "1", "", "", "", BROKEN, 1, 1)
        DeckRepository(db, { 2L }, Dispatchers.IO, UnreadDocuments).save("fox", "Fox", Deck(main = listOf(CardId(2))))
        assertEquals(setOf(BROKEN), kept())
        assertNull(db.deckQueries.selectById("fox").executeAsOne().extendedJson)
    }

    @Test
    fun aDeckWhoseGroupsCannotBeKeptIsSavedAroundThem() = runBlocking {
        File(root, "backups").writeText("in the way")
        val db = database()
        db.deckQueries.upsert("fox", "Fox", "1", "", "", "", BROKEN, 1, 1)
        val saved = DeckRepository(db, { 2L }, Dispatchers.IO, UnreadDocuments).save("fox", "Fox", Deck(main = listOf(CardId(2))))
        assertEquals(1, saved.entry.createdAtEpochMs)
        val row = db.deckQueries.selectById("fox").executeAsOne()
        assertEquals("2" to BROKEN, row.main to row.extendedJson)
        assertTrue(UnreadDocuments.lost)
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
        val memory = SyncMemory(File(root, "sync").also { it.mkdirs() }, SyncMark(h.deps.preferencesRepository)) { UnreadDocuments.names() }
        val files = NeueSyncLocal(h, seen)
        files.ready()
        val state = memory.read("folder:made-up") { "here" }
        memory.write(SyncEngine(store, files, state.device, "here", { now++ }).run(state).first, "folder:made-up")
    }

    private suspend fun opened(stored: Map<String, String>, under: (MasterToolDatabase) -> Unit = {}): NeueHolders {
        val h = TestHolders.make(scope, stored = stored, unread = UnreadDocuments, under = under)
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

    /** The sync is what reads the deck first, as it is on opening: its groups neither go out stripped nor are lost there. */
    @Test
    fun aDecksGroupsThatDoNotReadHereAreBroughtBackFromTheOtherDevice() = runBlocking {
        val store = Store()
        val other = Other(store)
        val path = "decks/fox.json"
        val whole = SyncedDeck("Fox", listOf(1), emptyList(), emptyList(), extended = buildJsonObject { put("groups", "made up") }).bytes().decodeToString()
        other.items[path] = whole.encodeToByteArray() to 5L
        other.sync()
        val first = opened(emptyMap())
        sync(first, store)
        other.sync()
        val again = opened(emptyMap(), under = { it.deckQueries.upsert("fox", "Fox", "1", "", "", "", BROKEN, 1, 1) })
        repeat(3) {
            sync(again, store)
            other.sync()
            assertEquals(whole, other.text(path))
        }
        assertEquals("made up", again.deps.deckRepository.byId("fox")!!.extended?.get("groups")?.jsonPrimitive?.content)
        assertEquals(setOf(BROKEN), kept())
    }

    @Test
    fun oneFoundWhileASyncIsUnderWayStopsIt() = runBlocking {
        val h = opened(emptyMap())
        val files = NeueSyncLocal(h, seen)
        files.ready()
        files.snapshot()
        UnreadDocuments.keep("deck-fox", BROKEN)
        assertFailsWith<SyncException> { files.snapshot() }
        NeueSyncLocal(h, seen).apply { ready(); snapshot() }
        File(root, "backups").deleteRecursively()
        File(root, "backups").writeText("in the way")
        UnreadDocuments.keep("deck-fox", BROKEN)
        assertFailsWith<SyncException> { NeueSyncLocal(h, seen).ready() }
        Unit
    }

    private companion object {
        const val BROKEN = "{\"groups\":"
    }
}
