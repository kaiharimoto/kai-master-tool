package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.effects.DeclareKind
import com.kaiharimoto.mastertool.core.duel.effects.Decision
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples
import com.kaiharimoto.mastertool.core.duel.effects.FxSamples.U
import com.kaiharimoto.mastertool.core.duel.effects.FxSource
import com.kaiharimoto.mastertool.core.duel.effects.Purpose
import com.kaiharimoto.mastertool.core.duel.text.ShortcutWindow
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

/**
 * At a table two people share, each seen through their own seat's eyes, the Shortcut window names no card this screen has not
 * been shown (B154). Rust's is `duel_eyes.rs`.
 */
@OptIn(ExperimentalTestApi::class)
class ShortcutEyesTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private val theirs = Place.Zone(1, ZoneKind.MONSTER, 3)

    /** The sample table on show to seat 0 alone: a card of the other seat's, unseen, is set in their M4. */
    private fun ComposeUiTest.table(knows: String = DuelPrefs.KNOW_SEAT): NeueHolders {
        val h = TestHolders.make(scope)
        h.neue.update { it.copy(duel = it.duel.copy(knowledge = knows)) }
        val d = h.duel
        d.catalog = FxSamples.catalog
        d.writtenEffects = { FxSamples.written() }
        d.game = FxSamples.game(solo = false)
        d.bottom = 0
        check(d.act(listOf(DuelAction.Move(U.SENTRY_GY, Place.Pile(1, PileKind.HAND)), DuelAction.Move(U.SENTRY_GY, theirs, CardPosition.FACE_DOWN_DEF)), 1)) { d.problem.orEmpty() }
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.requiredSize(1600.dp, 900.dp)) {
                        d.game?.let { DuelPlayArea(NeueTableHost(h), d, it, FormFactor.DESK, phone = false) }
                    }
                }
            }
        }
        waitForIdle()
        return h
    }

    private fun ComposeUiTest.count(words: String) = onAllNodesWithText(words, substring = true, useUnmergedTree = true).fetchSemanticsNodes().size

    private fun ComposeUiTest.asks(h: NeueHolders, q: Decision, seat: Int) {
        runOnIdle { scope.launch(Dispatchers.Main) { h.duel.shortcutPart.askFor(q, seat) } }
        waitUntil(timeoutMillis = 5_000) { h.duel.shortcutPart.question?.decision == q }
        waitForIdle()
    }

    private val NeueHolders.name get() = duel.catalog.nameOf(duel.game!!.state.cards.getValue(U.SENTRY_GY))

    @Test
    fun aNameTypedTellsNothingOfAFaceDownCard() = runDesktopComposeUiTest(1600, 900) {
        val h = table()
        val part = h.duel.shortcutPart
        asks(h, Decision.Cards("Target", listOf(U.SENTRY_GY), 1, 2, Purpose.TARGET, from = listOf(theirs)), 0)
        runOnIdle {
            assertFalse(part.typedAnswer(h.name), "its name")
            assertEquals("“${h.name}” is not one of these", part.hint)
            assertTrue(part.picks.isEmpty())
            assertTrue(part.typedAnswer("om4"), "its place")
            assertEquals(listOf(0), part.picks)
        }
    }

    @Test
    fun aCardTheScreenHasSeenIsStillTypedByName() = runDesktopComposeUiTest(1600, 900) {
        val h = table(DuelPrefs.KNOW_ALL)
        asks(h, Decision.Cards("Target", listOf(U.SENTRY_GY), 1, 2, Purpose.TARGET, from = listOf(theirs)), 0)
        runOnIdle { assertTrue(h.duel.shortcutPart.typedAnswer(h.name)) }
    }

    /** The other seat's own choices, its card's effect asking: the head, the sentence, the candidates, the order. */
    @Test
    fun nothingTheWindowSaysNamesACardOnlyTheOtherSeatHasSeen() = runDesktopComposeUiTest(1600, 900) {
        val h = table()
        val was = count(h.name)
        val of = FxSource(U.SENTRY_GY, "call", "Call")
        val free = Place.Zone(1, ZoneKind.MONSTER, 4)
        for (q in listOf(
            Decision.Cards("Send to the GY", listOf(U.SENTRY_GY, U.WARDEN), 1, 1, Purpose.COST, from = listOf(theirs, Place.Zone(1, ZoneKind.MONSTER, 1)), effect = of),
            Decision.Zone(listOf(free), U.SENTRY_GY, listOf(CardPosition.FACE_UP_ATK, CardPosition.FACE_DOWN_DEF), of),
            Decision.Position(U.SENTRY_GY, listOf(CardPosition.FACE_UP_ATK, CardPosition.FACE_DOWN_DEF), of),
            Decision.YesNo("Use ${h.name}'s Call?", of, by = 1),
        )) {
            asks(h, q, 1)
            assertEquals(was, count(h.name), "$q")
            runOnIdle { assertFalse(h.duel.shortcutPart.typedAnswer(h.name), "$q") }
            // Let go of, as Esc does, before the next is asked.
            runOnIdle { h.duel.shortcutPart.typed = null; h.duel.shortcutPart.back() }
            waitUntil(timeoutMillis = 5_000) { !h.duel.shortcutPart.askingForAnother && !h.duel.shortcutPart.open }
        }
    }

    /** A pick is said to be where its cell says it is: a hidden hand is shown in one order, in the picks as in the cells. */
    @Test
    fun aPickIsWhereItsCellSaysItIs() = runDesktopComposeUiTest(1600, 900) {
        val h = table()
        val part = h.duel.shortcutPart
        val deck = h.duel.game!!.state.seat(1).pile(PileKind.DECK).take(4)
        runOnIdle { check(h.duel.act(deck.map { DuelAction.Move(it, Place.Pile(1, PileKind.HAND)) }, 1)) { h.duel.problem.orEmpty() } }
        val game = h.duel.game!!
        val hand = game.state.seat(1).pile(PileKind.HAND)
        val places = hand.map { ShortcutWindow.coord(game.state, it, 0, game.header.seed)!! }
        check(places != hand.map { ShortcutWindow.coord(game.state, it, 0) }) { "an order of its own: $places" }
        asks(h, Decision.Cards("Target", hand, 1, hand.size, Purpose.TARGET), 0)
        fun said(place: String) = onAllNodesWithText(place, useUnmergedTree = true).fetchSemanticsNodes().size
        for ((i, place) in places.withIndex()) {
            val was = said(place)
            runOnIdle { part.togglePick(i) }
            waitForIdle()
            assertEquals(was + 1, said(place), place)
            runOnIdle { part.togglePick(i) }
            waitForIdle()
        }
    }

    /** A name to declare is offered where this screen has seen the card, and one that only the seat declaring knows is not. */
    @Test
    fun aNameToDeclareIsOneTheScreenHasSeen() = runDesktopComposeUiTest(1600, 900) {
        val h = table()
        val (seen, was) = h.name to count(h.name)
        asks(h, Decision.Declare(DeclareKind.NAME, listOf("Example Secret", seen)), 1)
        assertEquals(0, count("Example Secret"))
        assertTrue(count(seen) > was, "the same card stands face-up beside it")
        runOnIdle {
            assertFalse(h.duel.shortcutPart.typedAnswer("Example Secret"))
            assertTrue(h.duel.shortcutPart.typedAnswer(seen))
        }
    }

    /** Asked for by hand, a card not seen is refused in the same words whatever is written for it. */
    @Test
    fun aShortcutOfACardNotSeenIsRefusedWithoutAWordOnIt() = runDesktopComposeUiTest(1600, 900) {
        val h = table()
        runOnIdle {
            assertFalse(h.duel.useShortcut(U.SENTRY_GY))
            assertEquals("Shortcut is for a card you can see", h.duel.problem)
        }
    }
}
