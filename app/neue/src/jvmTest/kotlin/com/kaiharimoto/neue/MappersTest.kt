package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import com.kaiharimoto.mastertool.core.duel.effects.Area
import com.kaiharimoto.mastertool.core.duel.effects.CardScript
import com.kaiharimoto.mastertool.core.duel.effects.CardType
import com.kaiharimoto.mastertool.core.duel.effects.Effect
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.FxEntry
import com.kaiharimoto.mastertool.core.duel.effects.FxRead
import com.kaiharimoto.mastertool.core.duel.effects.FxReport
import com.kaiharimoto.mastertool.core.duel.effects.FxTrust
import com.kaiharimoto.mastertool.core.duel.effects.Kind
import com.kaiharimoto.mastertool.core.duel.effects.Op
import com.kaiharimoto.mastertool.core.duel.effects.Pick
import com.kaiharimoto.mastertool.core.duel.effects.Rel
import com.kaiharimoto.mastertool.core.duel.effects.Spot
import com.kaiharimoto.mastertool.core.duel.effects.Step
import com.kaiharimoto.mastertool.core.duel.effects.Where
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.BoardLibrary
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.mapper.MapperPaths
import com.kaiharimoto.mastertool.core.duel.mapper.stress.StressSet
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.model.Attribute as CardAttribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.mapper.MapperPage
import com.kaiharimoto.neue.mapper.MapperTab
import com.kaiharimoto.neue.mapper.Mappers
import com.kaiharimoto.neue.shell.BarSlot
import com.kaiharimoto.neue.shell.LocalBarSlot
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/**
 * Gameplay Mapper's holder end to end (Phase M step M1): the starter table and dealt hands mapped off the frame thread and
 * written beside the deck, read back as they were; a share only beside the library it was counted on; a file this build
 * cannot read refuses every run and is never written over; another device's library put together with this one's when
 * the files are read again; presets kept, Ai's as Ai's; a line played again opens on the Duel page; a deleted deck's
 * folder goes with it. The cards are fictional, in the goldfish's reserved range, with our own script.
 */
class MappersTest {
    private fun monster(id: Int, name: String, frame: String, type: String) =
        Card(CardId(id), name, type, frame, race = "Aqua", attribute = CardAttribute.WATER, atk = 1000, def = 1000, level = 3)

    private val frog = monster(FROG, "Pond Frog", "normal", "Normal Monster")
    private val caller = Card(CardId(CALLER), "Pond Caller", "Spell Card", "spell", race = "Normal")
    private val stone = monster(STONE, "Dry Stone", "effect", "Effect Monster")
    private val index = CardIndex.build(listOf(frog, caller, stone))

    /** Pond Caller: Special Summon 1 "Pond" monster from your Deck. */
    private val callerScript = CardScript(
        CALLER, name = "Pond Caller",
        effects = listOf(
            Effect(
                "e1", "Call", Kind.ACTIVATION, from = setOf(Where.HAND, Where.SPELL_ZONE),
                does = listOf(Step(Op.SpecialSummon(Pick(from = listOf(Spot(Rel.YOU, Area.DECK)), where = Filter.All(listOf(Filter.NameHas("Pond"), Filter.Kind(CardType.MONSTER))))))),
            ),
        ),
    )

    private val trust = FxTrust(mapOf(CALLER to FxEntry(CALLER, compiled = FxRead.Script(callerScript), report = FxReport(CALLER, emptyList()))))
    private val kit = GoldfishKit(trust) { index.byId(CardId(it)) }
    private val main = List(3) { FROG } + List(3) { CALLER } + List(34) { STONE }
    private val deck = GoldfishDeck(main, id = "pond", fingerprint = "fp-pond", name = "Pond")

    private fun dir(): File = Files.createTempDirectory("mapper").toFile()

    /** A holder with [deck]'s files read. */
    private suspend fun opened(effects: File): Mappers {
        val m = Mappers(effects)
        withContext(Dispatchers.Main) { m.open(deck.id) }?.join()
        waitLoaded(m)
        return m
    }

    private suspend fun waitLoaded(m: Mappers) {
        var waited = 0
        while (!withContext(Dispatchers.Main) { m.loaded } && waited++ < 500) Thread.sleep(10)
        assertTrue(withContext(Dispatchers.Main) { m.loaded }, "the deck's files were read")
    }

    @Test
    fun theStarterTableAndDealtHandsAreWrittenAndReadBack() = runBlocking {
        val effects = dir()
        val m = opened(effects)
        assertNotNull(withContext(Dispatchers.Main) { m.startStarters(deck, kit) }).join()
        val lib = withContext(Dispatchers.Main) {
            assertFalse(m.busy)
            assertTrue(m.said.orEmpty().startsWith("Mapped"), m.said)
            m.side.library
        }
        assertTrue(lib.boards.isNotEmpty())
        assertTrue(File(effects, MapperPaths.library("pond", true)).isFile)
        assertTrue(File(effects, MapperPaths.starters("pond", true)).isFile)
        // A Caller alone reaches a Frog on the field: the table says so.
        val rows = withContext(Dispatchers.Main) { m.starterRows() }
        assertTrue(rows.any { it.cards == listOf(CALLER) && it.ends.isNotEmpty() })

        assertNotNull(withContext(Dispatchers.Main) { m.startHands(deck, kit, hands = 40, seed = 3) }).join()
        withContext(Dispatchers.Main) {
            val run = assertNotNull(m.counted, "the run was counted on this library")
            assertEquals(40, run.hands)
            // At least the empty board: every hand.
            assertEquals(40, run.atLeast(com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits()).hits)
            assertTrue(m.ranked().isNotEmpty())
        }
        // Read again by a new holder (the next launch): the same files.
        val again = opened(effects)
        withContext(Dispatchers.Main) {
            assertEquals(m.side.library, again.side.library)
            assertEquals(m.side.run, again.side.run)
            assertEquals(m.side.starters, again.side.starters)
        }
    }

    /** A deck deleted while its hands are mapped (B1352): the run was stopped, and wrote what it had into the folder that was gone. */
    @Test
    fun aRunOfADeckThatIsGoneWritesNothing() = runBlocking {
        for (shown in listOf(true, false)) {
            val effects = dir()
            val m = opened(effects)
            val run = assertNotNull(withContext(Dispatchers.Main) { m.startHands(deck, kit, hands = if (shown) 200_000 else 2_000, seed = 3) })
            if (!shown) withContext(Dispatchers.Main) { m.open("another") }?.join()
            withContext(Dispatchers.Main) { m.forgetDeck(deck.id!!) }
            run.join()
            Thread.sleep(300)
            assertFalse(File(effects, MapperPaths.deck(deck.id!!)).exists(), "on screen: $shown")
        }
    }

    @Test
    fun aFileThisBuildCannotReadRefusesEveryRunAndIsNeverWrittenOver() = runBlocking {
        val effects = dir()
        val f = File(effects, MapperPaths.library("pond", true)).apply { parentFile.mkdirs(); writeText("{\"boards\": 7") }
        val m = opened(effects)
        withContext(Dispatchers.Main) {
            assertEquals(listOf("library.json"), m.side.unreadable)
            assertNull(m.startHands(deck, kit, hands = 10))
            assertTrue(m.said.orEmpty().contains("could not be read"), m.said)
            assertNull(m.startStarters(deck, kit))
            // Going second is another file, and maps.
            m.first = false
        }
        assertNotNull(withContext(Dispatchers.Main) { m.startHands(deck, kit, hands = 10, first = false) }).join()
        assertEquals("{\"boards\": 7", f.readText())
        assertTrue(File(effects, MapperPaths.library("pond", false)).isFile)
    }

    @Test
    fun anotherDevicesLibraryIsPutTogetherWithThisOnesWhenReadAgain() = runBlocking {
        val effects = dir()
        val m = opened(effects)
        assertNotNull(withContext(Dispatchers.Main) { m.startStarters(deck, kit) }).join()
        val mine = withContext(Dispatchers.Main) { m.side.library }
        // The other device's file: one board of ours, and one of its own (another field), as a sync would leave it.
        val theirs = mine.copy(boards = listOf(mine.boards.first(), mine.boards.first().copy(key = "zz-their-board")))
        val file = File(effects, MapperPaths.library("pond", true))
        file.writeText(theirs.encode())
        withContext(Dispatchers.Main) { m.reload() }
        var waited = 0
        while (withContext(Dispatchers.Main) { m.side.library.byKey["zz-their-board"] == null } && waited++ < 500) Thread.sleep(10)
        withContext(Dispatchers.Main) {
            val merged = m.side.library
            assertTrue("zz-their-board" in merged.byKey, "theirs kept")
            assertTrue(mine.boards.all { it.key in merged.byKey }, "ours kept")
        }
        // And written back: the file holds both.
        val written = assertNotNull(BoardLibrary.decode(file.readText()))
        assertTrue("zz-their-board" in written.byKey && mine.boards.all { it.key in written.byKey })
    }

    @Test
    fun presetsAreKeptAndAisAreMarkedAsAis() = runBlocking {
        val effects = dir()
        val m = opened(effects)
        withContext(Dispatchers.Main) {
            m.weigh("negates", 2.0)
            m.bound("interruptions", 1)
            m.savePreset("Negates")?.join()
            m.putAiPreset(BoardPreset(name = "Ash-proof", weights = mapOf("handInterruptions" to 1.0), why = "Keeps a hand trap"))?.join()
        }
        val back = opened(effects)
        withContext(Dispatchers.Main) {
            val saved = back.presets.presets
            assertEquals(listOf("Negates", "Ash-proof"), saved.map { it.name })
            assertEquals(BoardPreset.PERSON, saved[0].by)
            assertEquals(mapOf("negates" to 2.0, "interruptions" to 1.0), saved[0].weights)
            assertEquals(1.0, saved[0].filters.single { it.head == "interruptions" }.min)
            assertEquals(BoardPreset.AI, saved[1].by)
            assertEquals("Keeps a hand trap", saved[1].why)
            // The last chosen is the one on screen when the deck is opened again.
            assertEquals("Ash-proof", back.query.name)
            back.deletePreset(saved[1].id)?.join()
            assertEquals(listOf("Negates"), back.presets.presets.map { it.name })
        }
    }

    /**
     * B430: presets and a suite that are there and cannot be read as the deck is opened show as none; a change made then is
     * refused and said while they cannot be read, and is made to what they hold once they can.
     */
    @Test
    fun aChangeIsNeverWrittenOverPresetsOrASuiteThatCouldNotBeRead() = runBlocking {
        val nobodys = File("/proc/self/mem")
        if (!nobodys.exists()) return@runBlocking
        val effects = dir()
        val m = opened(effects)
        withContext(Dispatchers.Main) {
            m.savePreset("Negates")?.join()
            m.putSet(StressSet(listOf(STONE)))?.join()
        }
        val files = listOf(MapperPaths.presets("pond"), MapperPaths.suite("pond")).map { File(effects, it) }
        val held = files.map { it.readText() }
        files.forEach { f ->
            f.renameTo(File(f.path + ".aside"))
            Files.createSymbolicLink(f.toPath(), nobodys.toPath())
        }
        val back = opened(effects)
        withContext(Dispatchers.Main) {
            assertEquals(emptyList(), back.presets.presets)
            back.savePreset("Bodies")?.join()
            assertTrue("nothing was written" in back.said.orEmpty(), back.said)
            assertEquals(emptyList(), back.presets.presets, "what was not kept is not shown as kept")
            back.said = null
            back.putSet(StressSet(listOf(FROG)))?.join()
            assertTrue("nothing was written" in back.said.orEmpty(), back.said)
            assertEquals(emptyList(), back.suite.sets)
        }
        files.forEach { f ->
            assertTrue(Files.isSymbolicLink(f.toPath()), "${f.name} is as it was")
            f.delete()
            File(f.path + ".aside").renameTo(f)
        }
        assertEquals(held, files.map { it.readText() })
        withContext(Dispatchers.Main) {
            back.savePreset("Bodies")?.join()
            back.putSet(StressSet(listOf(FROG)))?.join()
            assertEquals(listOf("Negates", "Bodies"), back.presets.presets.map { it.name })
            assertEquals(2, back.suite.sets.size)
        }
        assertEquals(listOf("Negates", "Bodies"), opened(effects).presets.presets.map { it.name })
        // One this version cannot read is left as it is too.
        files.forEach { it.writeText("{ not this version's") }
        val old = opened(effects)
        withContext(Dispatchers.Main) {
            old.savePreset("Mine")?.join()
            old.putSet(StressSet(listOf(FROG)))?.join()
            assertTrue("cannot read what it says" in old.said.orEmpty(), old.said)
        }
        assertEquals(listOf("{ not this version's", "{ not this version's"), files.map { it.readText() })
    }

    /** Critic A's: two changes on their way when the file cannot be read: neither is shown as kept afterwards. */
    @Test
    fun twoChangesNeitherKeptAreNotShown() = runBlocking {
        val nobodys = File("/proc/self/mem")
        if (!nobodys.exists()) return@runBlocking
        val effects = dir()
        val m = opened(effects)
        withContext(Dispatchers.Main) { m.savePreset("Negates")?.join() }
        val f = File(effects, MapperPaths.presets("pond"))
        f.renameTo(File(f.path + ".aside"))
        Files.createSymbolicLink(f.toPath(), nobodys.toPath())
        withContext(Dispatchers.Main) {
            val a = m.savePreset("One")
            val b = m.savePreset("Two")
            a?.join()
            b?.join()
            assertEquals(listOf("Negates"), m.presets.presets.map { it.name })
        }
    }

    /** Critic A's: a change that cannot be written (a full disk) is not shown as kept, and is said. */
    @Test
    fun aPresetThatCannotBeWrittenIsNotShownAsKept() = runBlocking {
        val effects = dir()
        val m = opened(effects)
        withContext(Dispatchers.Main) { m.savePreset("Negates")?.join() }
        val f = File(effects, MapperPaths.presets("pond"))
        // What it is written through cannot be written: a folder stands in its place.
        val inTheWay = File(f.parentFile, ".${f.name}.tmp")
        assertTrue(inTheWay.mkdirs())
        withContext(Dispatchers.Main) {
            m.said = null
            m.savePreset("One")?.join()
            assertEquals(listOf("Negates"), m.presets.presets.map { it.name })
            assertTrue("could not be written" in m.said.orEmpty(), m.said)
            assertTrue(inTheWay.delete())
            m.savePreset("Two")?.join()
            assertEquals(listOf("Negates", "Two"), m.presets.presets.map { it.name })
        }
        assertEquals(listOf("Negates", "Two"), opened(effects).presets.presets.map { it.name })
    }

    /** B439: what a sync brings while a run goes on is put together with what the run made, never written over. */
    @Test
    fun whatASyncBringsDuringARunIsKeptWithWhatTheRunMade() = runBlocking {
        val effects = dir()
        val m = opened(effects)
        assertNotNull(withContext(Dispatchers.Main) { m.startStarters(deck, kit) }).join()
        val f = File(effects, MapperPaths.library("pond", true))
        val mine = assertNotNull(BoardLibrary.decode(f.readText()))
        assertEquals(mine, withContext(Dispatchers.Main) { m.sides.getValue(true).library }, "what is held is what the file says")
        val theirs = mine.copy(boards = mine.boards + mine.boards.first().copy(key = "zz-their-board"))
        val job = withContext(Dispatchers.Main) {
            val run = m.startHands(deck, kit, 40, 3L, true)
            f.writeText(theirs.encode())
            m.reload()
            run
        }
        assertNotNull(job).join()
        val kept = assertNotNull(BoardLibrary.decode(f.readText()))
        assertTrue("zz-their-board" in kept.byKey, "the other device's board")
        assertTrue(mine.boards.all { it.key in kept.byKey } && kept.boards.size > theirs.boards.size, "ours, and what the run found")
        withContext(Dispatchers.Main) { assertTrue("zz-their-board" in m.sides.getValue(true).library.byKey, "on the page too") }
    }

    /** B682: another deck was opened while a stress test ran, and has a set of the same cards: the report is not its own. */
    @Test
    fun aStressTestsReportIsNeverAnotherDecks() = runBlocking {
        val m = opened(dir())
        assertNotNull(withContext(Dispatchers.Main) { m.startStarters(deck, kit) }).join()
        val set = StressSet(listOf(CALLER))
        val boards = withContext(Dispatchers.Main) { m.side.library.boards.map { it.key } }
        assertNotNull(withContext(Dispatchers.Main) { m.startStress(deck, kit, set, boards) }).join()
        withContext(Dispatchers.Main) { assertNotNull(m.stressReport(set.key), "its own deck's is shown") }
        val job = withContext(Dispatchers.Main) {
            val run = m.startStress(deck, kit, set, boards)
            m.open("other")
            run
        }
        assertNotNull(job).join()
        withContext(Dispatchers.Main) {
            assertEquals("other", m.deckId)
            assertNull(m.stressReport(set.key))
            assertTrue(m.said.orEmpty().startsWith("Stress tested"), m.said)
        }
    }

    @Test
    fun aLinePlayedAgainOpensOnTheDuelPageAndADeletedDecksFolderGoes() = runBlocking {
        val effects = dir()
        val m = opened(effects)
        assertNotNull(withContext(Dispatchers.Main) { m.startStarters(deck, kit) }).join()
        val line = withContext(Dispatchers.Main) { m.side.library.boards.first { it.lines.isNotEmpty() && it.cards.monsters.isNotEmpty() }.lines.first() }
        var played: com.kaiharimoto.mastertool.core.duel.mapper.MapReplay.Replay? = null
        assertNotNull(withContext(Dispatchers.Main) { m.replay(line, deck.main, deck.extra, kit) { played = it } }).join()
        val r = assertNotNull(played)
        assertNull(r.problem)
        withContext(Dispatchers.Main) {
            val duels = Duels(Files.createTempDirectory("duel").toFile())
            duels.openGame("Gameplay Mapper", assertNotNull(r.game))
            assertFalse(assertNotNull(duels.replay).kept, "opened to watch, not kept")
        }
        withContext(Dispatchers.Main) { m.forgetDeck("pond") }
        // The folder goes first and the page lets go of the deck after it, on the main thread: wait for both.
        var waited = 0
        while ((File(effects, MapperPaths.deck("pond")).exists() || withContext(Dispatchers.Main) { m.deckId } != null) && waited++ < 500) Thread.sleep(10)
        assertFalse(File(effects, MapperPaths.deck("pond")).exists())
        withContext(Dispatchers.Main) { assertNull(m.deckId) }
    }

    /** An upright tablet has no room for a pane beside another: what a set leaves a board was written a letter to a line. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun whatASetLeavesIsReadOnATabletHeldUpright() = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val h = TestHolders.make(scope)
        val saved = CompletableDeferred<Any>()
        runOnIdle { h.builder.save(quiet = true) { saved.complete(it) } }
        waitUntil(timeoutMillis = 5_000) { saved.isCompleted }
        val here = deck.copy(id = h.builder.deckId)
        h.mapper.demo(here, kit, 6, 2_000)
        h.mapper.demoStress(here, kit, listOf(StressSet(listOf(CALLER))), 2_000)
        h.mapper.tab = MapperTab.STRESS
        val wide = mutableStateOf(1_232.dp)
        val letters = mutableFloatStateOf(1f)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(0.5f, letters.floatValue), LocalBarSlot provides remember { BarSlot() }) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.width(wide.value).height(1_200.dp)) { MapperPage(h) } }
            }
        }
        for (size in listOf(1f, 1.3f)) for (dp in listOf(552, 752, 900, 1_000, 1_232)) {
            runOnIdle { letters.floatValue = size; wide.value = dp.dp }
            waitForIdle()
            val said = onNode(hasText("The other seat holds", substring = true)).getUnclippedBoundsInRoot()
            assertTrue(said.width > 240.dp, "$dp dp, letters $size: ${said.width}")
        }
        scope.cancel()
    }

    /** B1261: on a phone lying down the page's lines and the tab's took all of its height, and no board or starter had a row. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun theBoardsAndTheStartersAreReachedOnAPhoneLyingDown() {
        for (tab in listOf(MapperTab.LIBRARY, MapperTab.STARTERS)) runSkikoComposeUiTest(Size(640f, 304f), Density(1f)) {
            mainClock.autoAdvance = false
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            val h = TestHolders.make(scope)
            h.neue.form = FormFactor.PHONE
            h.neue.posture = Posture.WIDE
            h.neue.touchOverride = true
            val saved = CompletableDeferred<Any>()
            runOnUiThread { h.builder.save(quiet = true) { saved.complete(it) } }
            runBlocking { withTimeout(5_000) { saved.await() } }
            h.mapper.demo(deck.copy(id = h.builder.deckId), kit, 6, 2_000)
            h.mapper.tab = tab
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f), LocalPhone provides true, LocalTouchFirst provides true) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.width(640.dp).height(304.dp)) { MapperPage(h) } }
                }
            }
            fun rest() {
                mainClock.advanceTimeBy(700)
                waitForIdle()
            }
            rest()
            fun row() = onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollToIndex)).fetchSemanticsNodes().maxOfOrNull { it.boundsInRoot.height } ?: 0f
            repeat(20) {
                if (row() >= 200f) return@repeat
                onAllNodes(isRoot()).onFirst().performTouchInput { swipe(Offset(630f, 290f), Offset(630f, 200f), 200) }
                rest()
            }
            assertTrue(row() >= 200f, "$tab: ${row()} dp of what it lists")
            scope.cancel()
        }
    }

    private companion object {
        const val FROG = 900_000_650
        const val CALLER = 900_000_651
        const val STONE = 900_000_652
    }
}
