package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.shell.TitleBar
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.tools.DeckToolScenes
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/**
 * The table's own bar has a place for each of its words in every window, on a desk and on a tablet, the letters their own size
 * and a third larger; what is typed or watched is under it where one row does not hold it (B238).
 */
@OptIn(ExperimentalTestApi::class)
class DuelBarRoomTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private object Waits : MatchPlayer {
        override suspend fun cue(text: String, tools: ToolRunner): CueResult = awaitCancellation()
    }

    private fun table() = TestHolders.make(scope).also { h ->
        val seats = listOf("One", "Two").map { SeatSetup(it, List(40) { 900000001 }) }
        h.duel.start(DuelHeader("bar", 3, seats))
    }

    private fun watched() = TestHolders.make(scope, cards = DeckToolScenes.cards).also { h ->
        val made = AiConnection("made", "openai-compatible", "A made-up server", "made-up-model")
        val main = DeckToolScenes.cards.take(20).flatMap { c -> List(2) { c.id.value } }
        val seats = listOf("Made-up One", "Made-up Two").map { MatchSeat(it, null, "$it's deck", main, connection = "Made", model = "made") }
        h.duel.matches.start(MatchChoice(seats, listOf(made, made), 21, MatchRules(turnCap = 2, paceMs = 0)), listOf(Waits, Waits), h.duel.catalog, listOf("one", "two"))
    }

    /** Every word drawn in a window [wide] dp across, and whether it is whole and inside it. */
    private fun drawn(wide: Int, high: Int, letters: Float, phone: Boolean = false, content: @Composable () -> Unit): Map<String, Boolean> {
        val room = mutableMapOf<String, Boolean>()
        runDesktopComposeUiTest(wide, high) {
            mainClock.autoAdvance = false
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalPhone provides phone) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.fillMaxSize()) { content() } }
                }
            }
            mainClock.advanceTimeBy(500)
            for (node in onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult), useUnmergedTree = true).fetchSemanticsNodes()) {
                val laid = mutableListOf<TextLayoutResult>().also { node.config[SemanticsActions.GetTextLayoutResult].action!!(it) }.single()
                val whole = laid.multiParagraph.maxIntrinsicWidth <= laid.size.width * laid.lineCount + 1
                // A large window's command line says some moves too, and they give way.
                val said = laid.layoutInput.text.text.substringBefore(" · s h2")
                room[said] = (whole || said == "Type a command" && laid.size.width >= 120) && node.positionInRoot.x + laid.size.width <= wide
            }
        }
        return room
    }

    /** Which of [words] are missing, cut or past the window's edge, over every window and size of letters. */
    private fun cut(h: NeueHolders, vararg words: String): List<String> = listOf(800, 1_000, 1_100, 1_280, 1_500, 1_700, 1_920).flatMap { wide ->
        listOf(1f, 1.3f).flatMap { letters ->
            val room = drawn(wide, 700, letters) {
                Column(Modifier.fillMaxSize()) {
                    TitleBar(h.neue, null, {}, switches = false) { narrow -> DuelBarItems(h, narrow) }
                    if (barCrowded(h.duel)) OwnDuelRows(h, h.duel, phone = false)
                }
            }
            words.filter { room[it] != true }.map { "$wide dp, letters $letters: $it" }
        }
    }

    private fun held(h: NeueHolders, vararg words: String) = cut(h, *words).let { assertTrue(it.isEmpty(), it.joinToString("\n")) }

    @Test
    fun everyWordOfTheTablesBarHasItsRoom() = held(table(), "Table", "Undo", "Redo", "Type a command", "Log", "Full screen")

    @Test
    fun soItHasAtAnothersTable() = held(table().also { it.duel.role = Duels.NetRole.HOST; it.duel.peer = "Robin" }, "Table", "Ask to take back", "Type a command", "Log", "Full screen")

    @Test
    fun soItHasBesideAMatchWatchedAndOver() {
        val h = watched()
        held(h, "Table", "Stop", "Log", "Full screen")
        runBlocking {
            withContext(Dispatchers.Main) { h.duel.matches.stop() }
            withTimeout(10_000) { h.duel.matches.join() }
        }
        held(h, "Back to your duel", "Read Made-up One's game", "Read Made-up Two's game", "Log", "Full screen")
    }

    @Test
    fun aPhonesLogHasItsRoom() {
        val h = table()
        h.duel.logPlace = DuelLayout.LogPlace.TAB
        for (wide in listOf(360, 411)) for (letters in listOf(1f, 1.3f)) {
            val said = drawn(wide, 780, letters, phone = true) { OwnDuelRows(h, h.duel, phone = true) }
            for (word in listOf("Table", "Undo", "Redo", "Log", "Type a command")) assertEquals(true, said[word], "$wide dp, letters $letters, $word: $said")
        }
    }

    private val windows = listOf(Triple(1_000, 720, false), Triple(800, 1_280, false), Triple(360, 780, true))

    private fun played(d: Duels, h: TableHost, phone: Boolean): @Composable () -> Unit =
        { DuelPlayArea(h, d, d.shown!!, if (phone) FormFactor.PHONE else FormFactor.DESK, phone) }

    @Test
    fun theLifePointsChangesAreWhole() {
        val h = BareTable()
        h.duel.start(DuelHeader("life", 3, listOf("One", "Two").map { SeatSetup(it, List(40) { 900000001 }) }))
        for ((wide, high, phone) in windows) for (letters in listOf(1f, 1.3f)) for (seat in 0..1) {
            h.duel.lpPad = seat
            val said = drawn(wide, high, letters, phone, played(h.duel, h, phone))
            for (word in listOf("-1000", "-500", "-100", "+500", "+1000", "Half")) assertEquals(true, said[word], "$wide dp, letters $letters, seat $seat, $word: $said")
        }
    }

    @Test
    fun whatEnterDoesIsSaidWhole() {
        val h = BareTable()
        val d = h.duel
        d.catalog = FxSamples.catalog
        d.writtenEffects = { FxSamples.written() }
        d.game = FxSamples.game(solo = true)
        d.useShortcut(FxSamples.U.HERALD, "call")
        d.shortcutPart.togglePick((d.shortcutPart.question!!.decision as Decision.Cards).among.indexOf(FxSamples.U.VELL_GY))
        d.shortcutPart.confirm()
        for ((wide, high, phone) in windows) for (letters in listOf(1f, 1.3f)) {
            val said = drawn(wide, high, letters, phone, played(d, h, phone))
            val enter = said.keys.filter { it.startsWith("Place ") }
            assertTrue(enter.isNotEmpty() && enter.all { said[it] == true }, "$wide dp, letters $letters: $said")
        }
    }
}
