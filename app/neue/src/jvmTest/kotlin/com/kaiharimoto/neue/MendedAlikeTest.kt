package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import com.kaiharimoto.mastertool.core.world.WorldEvent
import com.kaiharimoto.mastertool.core.world.WorldHost
import com.kaiharimoto.mastertool.core.world.desk.BuiltInApp
import com.kaiharimoto.mastertool.core.world.desk.Desk
import com.kaiharimoto.mastertool.core.world.desk.DeskCodec
import com.kaiharimoto.mastertool.core.world.desk.DeskOp
import com.kaiharimoto.mastertool.core.world.desk.DeskWindow
import com.kaiharimoto.mastertool.core.world.desk.Frame
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.AiHost
import com.kaiharimoto.neue.world.Worlds
import com.kaiharimoto.neue.world.library.WorldLibrary
import java.io.File
import java.lang.reflect.Proxy
import java.nio.file.Files
import java.util.concurrent.CountDownLatch
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject

/** What the Rust app had right and this one had not (`docs/rust/BUGS.md`), each held as it is told there. */
class MendedAlikeTest {
    private fun <T> main(block: suspend () -> T): T = runBlocking { withContext(Dispatchers.Main) { block() } }

    private fun until(what: () -> Boolean) = runBlocking { withTimeout(10_000) { while (!main { what() }) delay(10) } }

    /** B688: a rubric's path goes through Ai's folder, which is not there before Ai has kept anything. */
    @Test
    fun whatLiesBesideAisFolderIsKeptBeforeThereIsOne() {
        val data = Files.createTempDirectory("beside").toFile()
        val files = AiFiles(File(data, "ai"))
        files.write("../shootout/d1/alone.rubric.md", "- Five cards")
        assertEquals("- Five cards", files.read("../shootout/d1/alone.rubric.md"))
        assertEquals("- Five cards", File(data, "shootout/d1/alone.rubric.md").readText())
        assertFalse(File(data, "ai").exists())
    }

    /** B687: a table nobody has looked at since the app opened hides Ai's hand all the same. */
    @Test
    fun aHiddenCardIsHiddenBeforeTheDuelPageWasOpened() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val (theirs, mine) = h.builder.index.cards.filter { !it.isExtraDeck }.take(2)
        main {
            h.duel.start(DuelHeader("now", 3, listOf(SeatSetup("Sam", List(40) { theirs.id.value }), SeatSetup("Ai", List(40) { mine.id.value }))))
            h.ai.session = AiSession("s-mended", mode = AiSession.MODE_DUEL)
            val said = AiHost(h, h.ai).asTheLogSays("Shall I keep ${mine.name}?")
            assertFalse(mine.name in said, said)
        }
    }

    /** B221: Enter in the empty field takes nothing away. */
    @Test
    fun anEmptyTunnelTokenChangesNothing() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        main {
            h.lounge.setTunnelToken("made-up-token")
            assertTrue(h.lounge.hasTunnelToken)
            for (nothing in listOf("", "  ")) h.lounge.setTunnelToken(nothing)
            assertTrue(h.lounge.hasTunnelToken)
        }
    }

    /** B213: the person whose computer it is sees the decks they brought the last time. */
    @Test
    fun theLoungesOwnWindowAsksForItsDecks() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        main { h.lounge.setPasscode("made-up-words") }
        until { h.lounge.hasPasscode }
        val port = java.net.ServerSocket(0).use { it.localPort }
        main { h.lounge.update { it.copy(port = port, tunnel = false) }; h.lounge.openLounge() }
        assertEquals(null, h.lounge.problem)
        main { h.lounge.client!!.ask(LoungeWire.DeckSave(null, "Lanterns", "#main\n" + List(40) { 900_000_001 }.joinToString("\n"))) }
        until { h.lounge.client!!.decks.size == 1 }
        main { h.lounge.closeLounge() }
        until { !h.lounge.open }
        main { h.lounge.openLounge() }
        until { h.lounge.client!!.decks.map { it.name } == listOf("Lanterns") }
        main { h.lounge.closeLounge() }
        until { !h.lounge.open }
    }

    /** B141: no key of Shootout's page is heard under the dialog that writes into the guide. */
    @Test
    fun aPagesKeysAreNotHeardUnderItsDialog() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        main {
            h.shootout
            assertFalse(h.deskContext().overlayOpen)
            h.shootout.deckReading.writeUp = emptyList()
            assertTrue(h.deskContext().overlayOpen)
        }
    }

    /** B125: a line at the table names a card only to eyes that see it. */
    @Test
    fun aLineAtTheTableNamesNoCardItsEyesDoNotSee() {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val card = h.builder.index.cards.first { !it.isExtraDeck }
        main {
            h.duel.useIndex(h.builder.index)
            h.duel.start(DuelHeader("eyes", 3, List(2) { SeatSetup("Seat $it", List(40) { card.id.value }) }))
            val s = h.duel.game!!.state
            h.duel.eyes = DuelFocus.Eyes(setOf(0), 0L, 0)
            assertEquals(card.name, h.duel.nameShown(s, s.seats[0].hand.first()))
            assertEquals("a face-down card", h.duel.nameShown(s, s.seats[1].hand.first()))
        }
    }

    /** B138: a window kept with a size no window has stays where it is, and the page goes on. */
    @Test
    fun aWindowOfNoSizeIsNotDragged() {
        val dir = Files.createTempDirectory("window").toFile()
        val app = BuiltInApp.TERMINAL.id
        File(dir, DeskCodec.FILE).writeText(DeskCodec.encode(Desk(windows = listOf(DeskWindow(app, frame = Frame(0.1, 0.1, -3.0, 0.5))))))
        val worlds = Worlds(Files.createTempDirectory("window-worlds").toFile())
        main {
            worlds.desk.load(dir)
            val kept = worlds.desk.desk
            assertEquals(app, kept.windows.single().app)
            worlds.desk.apply(DeskOp.Drag(app, 5.0, 5.0))
            assertEquals(kept, worlds.desk.desk)
        }
    }

    /** B656: Stop lets go of a study at once, and another can run. */
    @Test
    fun stopLetsGoOfAStudy() {
        val worlds = Worlds(Files.createTempDirectory("study").toFile())
        val (begun, over) = CountDownLatch(1) to CountDownLatch(1)
        // Whatever it is asked, it does not answer until the test is over.
        worlds.host = {
            Proxy.newProxyInstance(WorldHost::class.java.classLoader, arrayOf(WorldHost::class.java)) { _, _, _ -> begun.countDown(); over.await(); null } as WorldHost
        }
        try {
            main { worlds.create("One", null, WorldEvent.YOU) }
            runBlocking {
                val ran = async(Dispatchers.Main) { worlds.tool("openings", JsonObject(emptyMap()), WorldEvent.YOU) }
                withContext(Dispatchers.IO) { begun.await() }
                withContext(Dispatchers.Main) { worlds.stop() }
                val said = withTimeout(5_000) { ran.await() }
                assertEquals("Stopped.", said.exceptionOrNull()?.message)
                assertEquals(null, worlds.running)
            }
        } finally {
            over.countDown()
        }
    }

    /** B657: a file or a document written anew while it is shown is shown as it is now. */
    @Test
    fun whatIsShownFollowsItsFile() {
        val worlds = Worlds(Files.createTempDirectory("shown").toFile())
        main { worlds.create("One", null, WorldEvent.YOU); worlds.write("a.md", "First", WorldEvent.YOU).getOrThrow() }
        val before = worlds.wrote
        main { worlds.write("a.md", "Second", WorldEvent.YOU).getOrThrow() }
        assertTrue(worlds.wrote > before, "its page reads it again")

        val data = Files.createTempDirectory("library").toFile()
        val memory = File(data, "ai/MEMORY.md").apply { parentFile.mkdirs(); writeText("- First") }
        val library = WorldLibrary(data)
        main { library.refresh(emptyMap(), emptyMap()) }
        val doc = library.catalog.docs.single { it.path.endsWith("MEMORY.md") }
        main { library.open(doc) }
        until { library.opened?.text == "- First" }
        memory.writeText("- Second, and longer")
        main { library.refresh(emptyMap(), emptyMap()) }
        until { library.opened?.text == "- Second, and longer" }
    }
}
