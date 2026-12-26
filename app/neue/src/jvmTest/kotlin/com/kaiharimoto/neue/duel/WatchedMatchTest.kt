package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.ContextPanel
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import com.kaiharimoto.neue.tools.DeckToolScenes
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** Watching Ai vs Ai: what a narrow bar and a phone keep in words, and the key that is a player's alone (B335, B336, B337). */
@OptIn(ExperimentalTestApi::class)
class WatchedMatchTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** The duel page a match was begun on. */
    private var watched: NeueHolders? = null

    /**
     * A match goes on by the duel's own scope, not by the test's: left alone, players that never answer forfeit after twelve minutes,
     * and that is a result, kept in the folder every test shares.
     */
    @AfterTest
    fun over() {
        watched?.duel?.matches?.let { matches ->
            runBlocking {
                withContext(Dispatchers.Main) { matches.stop() }
                withTimeout(10_000) { matches.join() }
            }
            assertEquals(false, matches.running)
        }
        scope.cancel()
    }

    /** A player that never answers, so the match stands until it is stopped. */
    private object Waits : MatchPlayer {
        override suspend fun cue(text: String, tools: ToolRunner): CueResult = awaitCancellation()
    }

    private val made = AiConnection("made", "openai-compatible", "A made-up server", "made-up-model")

    private fun watching(): NeueHolders = TestHolders.make(scope, cards = DeckToolScenes.cards).also { h ->
        watched = h
        val main = DeckToolScenes.cards.take(20).flatMap { c -> List(2) { c.id.value } }
        val seats = listOf("Made-up One", "Made-up Two").map { MatchSeat(it, null, "$it's deck", main, connection = "Made", model = "made") }
        h.duel.matches.start(
            MatchChoice(seats, listOf(made, made), 21, MatchRules(turnCap = 2, paceMs = 0)),
            listOf(Waits, Waits), h.duel.catalog, listOf("seat-one", "seat-two"),
        )
    }

    /** Every word drawn, and whether any of it is cut. */
    private fun words(wide: Int, high: Int, phone: Boolean, letters: Float = 1f, content: @Composable () -> Unit): Map<String, Boolean> {
        val out = mutableMapOf<String, Boolean>()
        runComposeUiTest {
            mainClock.autoAdvance = false
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalPhone provides phone) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.size(wide.dp, high.dp)) { content() } }
                }
            }
            mainClock.advanceTimeBy(500)
            for (node in onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult), useUnmergedTree = true).fetchSemanticsNodes()) {
                val laid = mutableListOf<TextLayoutResult>().also { node.config[SemanticsActions.GetTextLayoutResult].action!!(it) }.single()
                // The lines it has are too few for the width its words ask for: `isLineEllipsized` does not say so here.
                out[laid.layoutInput.text.text] = laid.multiParagraph.maxIntrinsicWidth > laid.size.width * laid.lineCount + 1
            }
        }
        return out
    }

    @Test
    fun theWayBackStaysInANarrowBar() {
        val h = watching()
        runBlocking {
            withContext(Dispatchers.Main) { h.duel.matches.stop() }
            withTimeout(10_000) { h.duel.matches.join() }
        }
        for (room in listOf(320, 420, 520, 900)) {
            val said = words(room, 48, phone = false) {
                Row(Modifier.width(room.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) { MatchStatus(h) }
            }
            assertEquals(false, said["Back to your duel"], "$room dp: $said")
        }
    }

    @Test
    fun aPhonesWordsOnWhatAPressDoesAreWhole() {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards)
        h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(made), active = made.id)) }
        h.ai.wizardOpen = false
        h.ai.session = AiSession("s", "Talk", 1, 1, made.id, turns = List(8) { ChatTurn.user("Word $it") })
        h.ai.contextOpen = true
        for (wide in listOf(360, 411)) {
            // With Android's largest letters what it may cost needs its second line.
            for (letters in listOf(1f, 2f)) {
                val asked = words(wide, 780, phone = true, letters) { AiVsAiDialog(h) }
                val cost = asked.keys.single { "stops at" in it }
                assertEquals(false, asked[cost], "$wide dp, letters $letters: $asked")
                assertTrue(asked.none { (said, cut) -> cut && ("price" in said || "Cost" in said || "≈" in said) }, "$wide dp, letters $letters: $asked")
            }
            val room = words(wide, 2000, phone = true) { ContextPanel(h.ai) }
            for (way in listOf("Compact now", "Clear old tool results", "Start fresh with a summary")) assertEquals(false, room[way], "$wide dp, $way: $room")
        }
    }

    @Test
    fun theLifePadStaysShutOverAMatch() {
        val h = TestHolders.make(scope, cards = DeckToolScenes.cards).also { watched = it }
        runBlocking {
            withContext(Dispatchers.Main) {
                h.duel.lpPad = 0
                val main = DeckToolScenes.cards.take(20).flatMap { c -> List(2) { c.id.value } }
                val seats = listOf("One", "Two").map { MatchSeat(it, null, "Made up", main) }
                h.duel.matches.start(MatchChoice(seats, listOf(made, made), 21, MatchRules(turnCap = 2, paceMs = 0)), listOf(Waits, Waits), h.duel.catalog, listOf("", ""))
                assertNull(h.duel.lpPad, "one that stood open is put away as the match begins")
                runDuel(NeueTableHost(h), DeskAction.DUEL_LP)
                assertNull(h.duel.lpPad)
                assertEquals(DuelMatches.ON_THE_TABLE, h.duel.problem)
            }
        }
    }
}
