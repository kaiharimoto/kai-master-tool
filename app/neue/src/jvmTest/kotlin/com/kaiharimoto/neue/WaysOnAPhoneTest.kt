package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelBattle
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.FxRef
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.neue.builder.showInDeck
import com.kaiharimoto.neue.duel.DuelAiDialog
import com.kaiharimoto.neue.duel.DuelPage
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.pages.SidingPage
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What a half hour on a phone met: places that led nowhere, and an attack that went without a word (B1246 to B1250). */
@OptIn(ExperimentalTestApi::class)
class WaysOnAPhoneTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun NeueHolders.onAPhone(tall: Boolean = true) = apply {
        neue.formOverride = FormFactor.PHONE
        neue.form = FormFactor.PHONE
        neue.posture = if (tall) Posture.TALL else Posture.WIDE
        neue.touchOverride = true
    }

    private fun ComposeUiTest.screen(phone: Boolean, content: @Composable () -> Unit) = setContent {
        CompositionLocalProvider(LocalPhone provides phone, LocalTouchFirst provides phone) {
            NuTheme(NuLook.LIGHT) { Box(if (phone) Modifier.requiredSize(411.dp, 760.dp) else Modifier.requiredSize(1600.dp, 900.dp)) { content() } }
        }
    }

    private fun ComposeUiTest.says(words: String) = onAllNodes(
        SemanticsMatcher(words) { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { words in it.text } == true }, useUnmergedTree = true,
    ).fetchSemanticsNodes().isNotEmpty()

    /** B1246: with the dock at Pool the deck lies under it, so the card a Show picks was not seen: the dock goes to Split. */
    @Test
    fun aCardShownIsSeenWhereThePoolCoversTheDeck() {
        val h = TestHolders.make(scope)
        h.builder.setCards(Deck(main = List(3) { CardId(14558127) }))
        runBlocking { withTimeout(10_000) { while (h.builder.index.byId(CardId(14558127)) == null) delay(20) } }
        fun after(at: PoolStop): String {
            h.neue.update(persist = false) { it.copy(phoneDockStop = at.name) }
            h.neue.drawer = Drawer.ISSUES
            h.neue.selection = null
            showInDeck(h.builder, h.neue, CardId(14558127))
            assertEquals(null, h.neue.drawer)
            assertTrue(h.neue.selection != null, "$at")
            return h.neue.prefs.phoneDockStop
        }
        h.onAPhone()
        assertEquals(listOf("HALF", "HALF", "PEEK"), listOf(PoolStop.FULL, PoolStop.HALF, PoolStop.PEEK).map(::after))
        h.onAPhone(tall = false)
        assertEquals("FULL", after(PoolStop.FULL), "lying down there is no dock over the deck")
    }

    /** B1247: a phone has no Esc and no veil beside a dialog as wide as it, so its dialog says how it is left. */
    @Test
    fun aPhonesDialogHasAWayOutOfIt() {
        for (phone in listOf(true, false)) runComposeUiTest {
            val h = TestHolders.make(scope)
            if (phone) h.onAPhone()
            h.duel.combosOpen = true
            screen(phone) { DuelAiDialog(h) }
            waitForIdle()
            assertEquals(if (phone) 1 else 0, onAllNodesWithText("Done").fetchSemanticsNodes().size, "a phone's: $phone")
            if (!phone) return@runComposeUiTest
            onNodeWithText("Done").performClick()
            runOnIdle { assertEquals(false, h.duel.combosOpen) }
        }
    }

    /**
     * B1248: the phase moved on, or the turn ended, with an attack's battle not applied goes on, and the note says what was
     * left. One applied, or let go with its cross, is nothing to say.
     */
    @Test
    fun aBattleLeftUnappliedIsSaidAsItsPhaseEnds() = runBlocking {
        val left = "The last attack’s battle was not applied:"
        for ((way, says) in listOf("end" to true, "ep" to true, "End turn" to true, "apply" to false, "let go" to false)) {
            val h = TestHolders.make(scope, cards = FxRef.cards)
            withTimeout(20_000) { while (h.builder.index.size == 0) delay(20) }
            withContext(Dispatchers.Main) {
                h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = false), duel = it.duel.copy(openingRoll = false)) }
                val d = h.duel
                d.useIndex(h.builder.index)
                d.start(DuelHeader("left", 5, Bench.decks.take(2).mapIndexed { i, x -> SeatSetup("Seat ${i + 1}", x.main, x.extra) }))
                for (seat in listOf(0, 1)) assertTrue(d.act(listOf(DuelAction.EndTurn), seat), "${d.problem}")
                val atk = FxRef.cards.associate { it.id.value to (it.atk ?: 0) }
                val s = d.game!!.state
                val mine = s.cards.values.first { it.owner == 0 && it.uid !in s.seats[0].extra && (atk[it.code] ?: 0) > 0 }.uid
                assertTrue(d.act(listOf(DuelAction.Move(mine, Place.Zone(0, ZoneKind.MONSTER, 2), CardPosition.FACE_UP_ATK)), 0), "${d.problem}")
                assertTrue(d.act(listOf(DuelAction.Phase(DuelPhase.BATTLE)), 0), "${d.problem}")
                assertTrue(d.act(listOf(DuelAction.Attack(0, mine, null)), 0), "${d.problem}")
                val turn = d.game!!.state.turn
                when (way) {
                    "end", "ep" -> d.run(way)
                    "End turn" -> d.goPhase(null, end = true)
                    "apply" -> d.act(DuelBattle.actions(d.game!!.state, DuelBattle.pending(d.game!!, d.catalog)!!), 0)
                    else -> d.battleLetGo = d.game
                }
                if (!says) d.goPhase(null, end = true)
                assertTrue(d.game!!.state.let { it.turn > turn || it.phase == DuelPhase.END }, "$way: it goes on")
                assertEquals(says, d.problem.orEmpty().startsWith(left) && " damage to Seat 2. Undo goes back to it." in d.problem!!, "$way: ${d.problem}")
                if (!says) return@withContext
                repeat(3) { if (DuelBattle.pending(d.game!!, d.catalog) == null) d.undo() }
                assertTrue(DuelBattle.pending(d.game!!, d.catalog) != null, "$way: Undo goes back to it")
            }
        }
    }

    /** B1249: a board stacked for a phone that says the Side Deck is empty has the way to the deck, which is where one is put in. */
    @Test
    fun anEmptySideDeckHasTheWayToItsDeckOnTheBuilder() = runComposeUiTest {
        val h = TestHolders.make(scope).onAPhone()
        runBlocking {
            h.deps.deckRepository.save("fox", "Fox", Deck(main = List(40) { CardId(14558127) }), SidingCodec.write(null, DeckSiding(listOf(Matchup(id = "m", name = "Marsh")))))
        }
        waitUntil(timeoutMillis = 10_000) { h.webs.loaded }
        h.webs.side("fox")
        h.neue.go(Page.SIDING)
        screen(phone = true) { CompositionLocalProvider(LocalEffectsHolders provides h) { SidingPage(h.webs, h.builder, h.neue, 0, onSave = {}, holders = h) } }
        waitUntil(timeoutMillis = 10_000) { says("Marsh") }
        if (!says("The Side Deck is empty.")) onAllNodesWithText("Marsh")[0].performClick()
        waitUntil(timeoutMillis = 10_000) { says("The Side Deck is empty.") }
        onNodeWithText("Open in the builder").performScrollTo().performClick()
        waitUntil(timeoutMillis = 10_000) { h.neue.page == Page.BUILDER && h.builder.deckId == "fox" }
    }

    /** B1250: a phone has no right-click to be told of. */
    @Test
    fun aTableWithNoDuelSaysTheGesturesItsScreenHas() {
        // The folder is every test's: a duel one of them left in play would be opened here.
        File(Platform.dataDir, "duel/current.json").takeIf { "/build/test-home/" in it.invariantSeparatorsPath }?.delete()
        for (phone in listOf(true, false)) runComposeUiTest {
            val h = TestHolders.make(scope)
            if (phone) h.onAPhone()
            screen(phone) { DuelPage(h) }
            waitUntil(timeoutMillis = 10_000) { says("No duel yet.") }
            assertEquals(phone to !phone, says("tap it for what it can do") to says("right-click it"), "a phone's: $phone")
        }
    }
}
