package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextInputSelection
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextRange
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.chessy.Takeover
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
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
import com.kaiharimoto.neue.duel.DeckChoice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.LocalTextFocus
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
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
import kotlinx.coroutines.cancel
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
            // Nor does the phone's notification, which stands outside the app; in another conversation it is as it was written.
            val written = "Shall I keep [[${mine.name}]]?\nOr not."
            val line = h.ai.host.firstLineOf(written)
            assertTrue(line.startsWith("Shall I keep") && mine.name !in line, line)
            h.ai.session = AiSession("s-chat", mode = AiSession.MODE_CHAT)
            assertEquals("Shall I keep ${mine.name}?", h.ai.host.firstLineOf(written))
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

    /** B180: a duel is logged under the deck's own name, wherever the deck was chosen. */
    @Test
    fun aSeatHasItsDecksOwnName() {
        val deck = Deck(main = List(40) { CardId(900_000_001) })
        val seats = listOf("Paper Comet (the builder)", "Tin Harbour").map { DeckChoice("own", it, deck).seat("Sam") }
        assertEquals(listOf("Paper Comet", "Tin Harbour"), seats.map { it.deckName })
        assertEquals(SeatSetup("Sam", List(40) { 900_000_001 }, emptyList(), "own", "Paper Comet"), seats[0])
    }

    /** B164: what is being typed as Chessy breaks in is there after, with its caret, and no key of it is the page's. */
    @OptIn(ExperimentalTestApi::class, androidx.compose.ui.InternalComposeUiApi::class)
    @Test
    fun aTakeoverGivesTheKeyboardBack() {
        for (finger in listOf(false, true)) runComposeUiTest {
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val h = TestHolders.make(scope)
            var focus: FocusManager? = null
            var said by mutableStateOf("")
            setContent {
                NuTheme(NuLook.LIGHT) {
                    CompositionLocalProvider(LocalTextFocus provides h.textFocus) {
                        focus = LocalFocusManager.current
                        Box(Modifier.onPreviewKeyEvent(h::onKey)) { Field(said, { said = it }) }
                    }
                }
            }
            runOnIdle { h.neue.touchOverride = finger; h.neue.update { it.copy(ai = it.ai.copy(takeoverSound = false)) } }
            val field = onNode(hasSetTextAction())
            field.performClick()
            field.performTextInput("ab")
            field.performTextInputSelection(TextRange(1))
            runOnIdle {
                h.ai.takeovers.start()
                focus!!.clearFocus(force = true)
            }
            // The keys reach the window, whatever has them.
            for (key in listOf(Key.Z, Key.Backspace, Key.Enter)) runOnIdle {
                assertTrue(h.onKey(KeyEvent(key, KeyEventType.KeyDown)), "$key")
                h.onKey(KeyEvent(key, KeyEventType.KeyUp))
            }
            runOnIdle {
                assertTrue(h.ai.takeovers.now() < Takeover.AI_ON)
                h.onKey(KeyEvent(Key.Escape, KeyEventType.KeyDown))
                assertTrue(h.ai.takeovers.now() >= Takeover.AI_ON, "Esc skips")
                h.onKey(KeyEvent(Key.Escape, KeyEventType.KeyUp))
                assertFalse(h.textFocus.any)
                h.ai.takeovers.choose(keep = false)
            }
            runOnIdle { assertEquals(!finger, h.textFocus.any, "a finger's keyboard stays down") }
            if (!finger) field.performKeyInput { pressKey(Key.Backspace) }
            runOnIdle { assertEquals(if (finger) "ab" else "b", said) }
            scope.cancel()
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
