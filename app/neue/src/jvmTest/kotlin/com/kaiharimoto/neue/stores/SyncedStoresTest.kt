package com.kaiharimoto.neue.stores

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.sync.SyncReport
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
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * One of this app's devices handed over to the Rust app in the middle of its syncing (`docs/release/DATA.md`): a desk with one
 * of every store and a tablet beside it sync in a folder; the Rust app opens the desk's folder and syncs there, twice
 * (`rust/crates/neue-pages/src/sync/tests/over_the_switch.rs`); then the tablet syncs again, and so does the desk with this app put back.
 *
 * `NEUE_STORES_SYNC` names the folder all of it is in; without it there is nothing to do. `tools/rewrite/stores.sh --sync`
 * runs the three. Everything in it is made up.
 */
class SyncedStoresTest {
    private val at = System.getenv("NEUE_STORES_SYNC")?.takeIf { it.isNotBlank() }?.let(::File)
    private val place get() = File(at, "place")

    /** A device while it is the one that is open: its files are the app's data folder, its database a copy of its file. */
    private inner class Device(val name: String, from: File) {
        private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        private lateinit var driver: JdbcSqliteDriver
        val h: NeueHolders

        init {
            check("/build/test-home/" in Platform.dataDir.invariantSeparatorsPath) { "${Platform.dataDir} is not the tests' own" }
            Platform.dataDir.deleteRecursively()
            from.copyRecursively(Platform.dataDir)
            val library = File(from, DATABASE)
            h = TestHolders.make(scope, cards = emptyList(), opened = { d ->
                driver = d
                if (library.isFile) {
                    d.execute(null, "ATTACH DATABASE '${library.path}' AS kept", 0)
                    listOf("deckEntity", "preferenceEntity").forEach { d.execute(null, "INSERT INTO $it SELECT * FROM kept.$it", 0) }
                    d.execute(null, "DETACH DATABASE kept", 0)
                }
            })
            runBlocking {
                withContext(Dispatchers.Main) { h.prep.load(); h.neue.start() }
                settle("the app read") { h.neue.ready && h.webs.loaded && h.prep.loaded }
                withContext(Dispatchers.Main) {
                    h.sync.update { SyncPrefs(service = SyncPrefs.FOLDER, folder = place.path, deviceName = name, auto = false) }
                }
            }
        }

        fun sync(): SyncReport = runBlocking {
            val before = h.sync.last
            withContext(Dispatchers.Main) { h.sync.syncNow() }
            settle("$name synced") { !h.sync.running && (h.sync.last !== before || h.sync.problem != null) }
            assertNull(h.sync.problem, "$name's sync")
            h.sync.last!!
        }

        fun decks(): Map<String, Deck> = runBlocking { h.deps.deckRepository.all() }.associate { it.entry.id to it.entry.deck }

        fun save(id: String, name: String, deck: Deck) = runBlocking { h.deps.deckRepository.save(id, name, deck) }

        fun file(path: String) = File(Platform.dataDir, path)

        /** Closed, its folder left at [to]. */
        fun close(to: File) {
            // The settings are written a moment after they change.
            runBlocking { delay(2_000) }
            scope.cancel()
            Platform.dataDir.copyRecursively(to)
            File(to, DATABASE).delete()
            driver.execute(null, "VACUUM INTO '${File(to, DATABASE).path}'", 0)
        }
    }

    private suspend fun settle(what: String, done: () -> Boolean) =
        runCatching { withTimeout(60_000) { while (!done()) delay(10) } }.getOrElse { error("$what never came") }

    /**
     * What every device that synced in [place] says it holds: the things there are, by path, and their hashes; but for the
     * desk's letters to its paired phone, which it writes after a sync.
     */
    private fun held(place: File): Map<String, Map<String, String>> =
        File(place, "NeueMasterTool/devices").listFiles().orEmpty().filter { it.name.endsWith(".json") }.associate { f ->
            val said = Json.parseToJsonElement(f.readText()).jsonObject
            said.getValue("name").jsonPrimitive.content to said.getValue("items").jsonObject
                .filterKeys { !it.startsWith("ai/mail/") }.filterValues { it.jsonObject["deleted"]?.jsonPrimitive?.content != "true" }
                .mapValues { (_, v): Map.Entry<String, JsonElement> -> (v.jsonObject["hash"] ?: JsonNull).jsonPrimitive.content }
        }

    @Test
    fun aDeskAndATabletSyncBeforeTheSwitch() {
        val at = at ?: return
        assertTrue(at.listFiles().isNullOrEmpty(), "$at holds something already: this writes only into an empty folder")
        place.mkdirs()
        val made = File(at, "made").also { EveryStore.write(it, later = false) }
        // Samples of what a device keeps of its own syncing: these two make theirs.
        File(made, "sync").deleteRecursively()
        val desk = Device("Desk", made)
        assertTrue(desk.sync().sent > 0)
        val kept = desk.decks()
        desk.close(File(at, "desk"))

        val tablet = Device("Tablet", File(at, "nothing").apply { mkdirs() })
        assertTrue(tablet.sync().received > 0)
        assertEquals(kept, tablet.decks())
        tablet.save("from-the-tablet", "Made on the tablet", Deck(main = List(3) { CardId(CARD) }))
        tablet.file("ai/decks/another.md").apply { parentFile.mkdirs() }.writeText("- [2026-12-01] Written on the tablet.\n")
        assertTrue(tablet.sync().sent > 0)
        tablet.close(File(at, "tablet"))
    }

    @Test
    fun theTabletAndTheDeskSyncAfterTheSwitch() {
        val at = at?.takeIf { File(it, "new").isDirectory } ?: return
        // The Rust app's first sync took what the tablet had sent, and sent and deleted nothing of its own.
        val first = held(File(at, "place-first"))
        assertEquals(setOf("Desk", "Tablet"), first.keys, "it is the same device it was")
        assertEquals(first["Tablet"], first["Desk"])

        val tablet = Device("Tablet", File(at, "tablet"))
        val was = tablet.decks()
        val report = tablet.sync()
        assertEquals(0 to 0, report.sent to report.copies, "nothing of the tablet's own was undone")
        val decks = tablet.decks()
        assertEquals(was.keys - "example-kites", decks.keys, "the deck deleted there is deleted here, and no other")
        assertEquals(was.getValue(DECK).side + CardId(CARD + 35), decks.getValue(DECK).side)
        assertTrue("Written by the Rust app." in tablet.file("ai/decks/another.md").readText())
        assertTrue("Written on the tablet." in tablet.file("ai/decks/another.md").readText())
        val now = held(place)
        assertEquals(now["Desk"], now["Tablet"])
        tablet.close(File(at, "tablet-after"))

        // The way back: this app on the folder the Rust app left takes nothing for another, and loses nothing.
        val desk = Device("Desk", File(at, "new"))
        val back = desk.sync()
        assertEquals(listOf(0, 0, 0), listOf(back.received, back.merged, back.conflicts))
        assertEquals(decks, desk.decks())
        assertEquals(now, held(place))
    }

    private companion object {
        const val DATABASE = "kai_master_tool.db"
        const val DECK = "example-lanterns"
        const val CARD = 900_000_001
    }
}
