package com.kaiharimoto.neue

import app.cash.sqldelight.driver.jdbc.sqlite.JdbcSqliteDriver
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.mastertool.core.duel.DuelCodec
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.present.DeckSnapshot
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.present.ModuleData
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.io.File
import java.util.zip.ZipFile
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** B1244's kin: whoever reads the store or the disk while the window has it newer, and what is lost by it. */
class AsItStandsTest {
    // As the app's own scope: a write the disk refuses is no throw of the thread's, which another test would be told of.
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default + CoroutineExceptionHandler { _, _ -> })

    @AfterTest
    fun ends() = scope.cancel()

    private fun wait(what: String, done: () -> Boolean) = runBlocking {
        withTimeout(30_000) { while (!done()) delay(20) }
        assertTrue(done(), what)
    }

    /** Whether the data folder is the tests' own: a backup lets the oldest go. */
    private fun ours() = Platform.dataDir.invariantSeparatorsPath.contains("/build/test-home/")

    /** What a backup made now holds, by name. */
    private fun backedUp(h: NeueHolders): Map<String, String> {
        val before = h.backups.list().map { it.file }.toSet()
        h.backups.backUpNow()
        wait("a backup was made") { h.backups.working == null && h.backups.list().any { it.file !in before } }
        val made = h.backups.list().single { it.file !in before }.file
        return ZipFile(made).use { zip -> zip.entries().toList().associate { it.name to zip.getInputStream(it).readBytes().decodeToString() } }
            .also { made.delete() }
    }

    /** B1252: a plan saved in the moment the builder's save lands put the deck's cards back as they were before it. */
    @Test
    fun aPlanSavedBesideTheBuildersSaveLeavesTheCardsBe() {
        lateinit var under: MasterToolDatabase
        var meanwhile: (() -> Unit)? = null
        // Asked for the time, a save has read what there was and not written yet: the other lands here.
        val h = TestHolders.make(scope, under = { under = it }, clock = { meanwhile?.also { meanwhile = null }?.invoke(); 1L })
        runBlocking { h.deps.deckRepository.save("fox", "Fox", Deck(main = List(3) { CardId(900000001) }), notes = "Kept") }
        meanwhile = { under.deckQueries.upsert("fox", "Red fox", "900000001,900000002", "", "", "Kept", """{"mine":1}""", 1L, 2L) }
        h.webs.saveSiding("fox", DeckSiding(listOf(Matchup(id = "m", name = "Lantern"))), h.builder)
        fun kept() = runBlocking { h.deps.deckRepository.byId("fox")!! }
        wait("the plan is kept") { SidingCodec.read(kept().extended).matchups.isNotEmpty() }
        val now = kept()
        assertEquals(listOf("Red fox", "900000001,900000002", "Kept"), listOf(now.entry.name, now.entry.deck.main.joinToString(",") { it.value.toString() }, now.entry.notes))
        assertTrue("mine" in now.extended!!, "${now.extended}")
    }

    /** B1253: the builder's save wrote the deck with no notes, whatever it had. */
    @Test
    fun theBuildersSaveKeepsTheDecksNotes() {
        val h = TestHolders.make(scope)
        runBlocking {
            h.deps.deckRepository.save("fox", "Fox", Deck(main = List(3) { CardId(900000001) }), notes = "From a made-up event")
            h.builder.opened("fox")
            h.builder.rename("Red fox")
            h.builder.save()
            withTimeout(20_000) { while (h.deps.deckRepository.byId("fox")?.entry?.name != "Red fox") delay(20) }
            assertEquals("From a made-up event", h.deps.deckRepository.byId("fox")?.entry?.notes)
        }
    }

    /** B1254: Prep, the duel, the World's text and the slides were backed up as the disk had them, or not at all. */
    @Test
    fun aBackupHasPrepThoughTheDiskRefusesIt() {
        if (!ours()) return
        lateinit var disk: JdbcSqliteDriver
        val h = TestHolders.make(scope, opened = { disk = it })
        runBlocking { h.prep.read() }
        disk.execute(null, "PRAGMA query_only = ON", 0)
        try {
            h.prep.putEvent(PrepEvent(id = "e", name = "Lantern cup", date = "2026-12-26"))
            assertTrue("Lantern cup" in backedUp(h).getValue("prefs/neue.prep.json"))
        } finally {
            disk.execute(null, "PRAGMA query_only = OFF", 0)
        }
    }

    @Test
    fun aBackupHasTheDuelAndTheWorldsTextAsTheyStand() {
        if (!ours()) return
        val h = TestHolders.make(scope)
        runBlocking {
            val world = h.world.create("Lamps", null)
            h.world.write("lamps.js", "print(1);", "user").getOrThrow()
            h.world.showFile("lamps.js")
            wait("it is open") { h.world.editorText == "print(1);" }
            h.world.personEdited("print(2);")
            h.duel.start(DuelHeader("as-it-stands", 3, List(2) { SeatSetup("Seat $it", List(40) { 900_000_001 }) }))
            val made = backedUp(h)
            assertEquals("print(2);", made["world/${world.id}/files/lamps.js"], "${made.keys.filter { "world" in it }}")
            assertEquals("as-it-stands", DuelCodec.decode(made["duel/current.json"].orEmpty())?.header?.id, "${h.duel.problem}; ${made.keys.filter { "duel" in it }}")
            File(Platform.dataDir, "world/${world.id}").deleteRecursively()
        }
    }

    /** B1255: a slide made of Prep or of a deck's plans had them as the disk did. */
    @Test
    fun aSlideIsMadeOfPrepAndThePlansAsTheyStand() {
        lateinit var disk: JdbcSqliteDriver
        val h = TestHolders.make(scope, opened = { disk = it })
        runBlocking {
            h.deps.deckRepository.save("fox", "Fox", Deck(main = List(3) { CardId(900000001) }))
            h.prep.read()
            disk.execute(null, "PRAGMA query_only = ON", 0)
            try {
                h.prep.putEvent(PrepEvent(id = "e", name = "Lantern cup", date = "2026-12-26"))
                h.webs.saveSiding("fox", DeckSiding(listOf(Matchup(id = "m", name = "Marsh"))), h.builder)
                val p = Presentation("p", "Fox", deck = DeckSnapshot(deckId = "fox"))
                assertEquals(listOf("Lantern cup"), ModuleData.events(h).map { it.name })
                assertEquals("Lantern cup", ModuleData.tournament(h, "e").title)
                assertEquals(listOf("Marsh"), ModuleData.matchups(h, p).map { it.name })
            } finally {
                disk.execute(null, "PRAGMA query_only = OFF", 0)
            }
        }
    }
}
