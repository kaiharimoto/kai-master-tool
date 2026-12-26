package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import com.kaiharimoto.mastertool.core.deck.DeckGroup
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.bench.Bench
import com.kaiharimoto.mastertool.core.shootout.bench.TrialDraws
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.shootout.AnswerScale
import com.kaiharimoto.neue.shootout.Hand
import com.kaiharimoto.neue.shootout.HandHead
import com.kaiharimoto.neue.shootout.headHeight
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/** What a Shootout's hands and answers are given room for, on the desk and under a finger. */
@OptIn(ExperimentalTestApi::class)
class ShootoutRoomTest {
    /** B131: a fifth of an upright phone holds "Plays through" on two lines, and both are drawn. */
    @Test
    fun anUprightPhonesAnswersAreSaidWhole() {
        // Sizes in whole pixels are a little more or less than they are asked to be, by the screen.
        for (density in listOf(1f, 2f, 2.625f, 3f, 3.5f)) saidWhole(density)
    }

    private fun saidWhole(dense: Float) = runComposeUiTest {
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true, LocalDensity provides Density(dense)) {
                    Box(Modifier.requiredWidth(336.dp)) { AnswerScale(false, {}, alone = true, phone = true) }
                }
            }
        }
        for (words in listOf("Plays through", "Likely does", "Coin flip", "Likely not", "Bricks")) {
            val laid = ArrayList<TextLayoutResult>()
            val node = onNodeWithText(words, useUnmergedTree = true).fetchSemanticsNode()
            node.config[SemanticsActions.GetTextLayoutResult].action!!.invoke(laid)
            // Its last letter is on its last line, and that line is in the box.
            val whole = laid.single().run { getLineEnd(lineCount - 1, visibleEnd = true) == words.length && multiParagraph.height <= size.height }
            assertTrue(whole, "$words is cut in ${laid.single().size} at $dense")
        }
    }

    /** B130: a hand's head is as high as the room it is given, so the cards under it are never squeezed. */
    @Test
    fun aHandsHeadStandsInTheRoomKeptForIt() {
        for (touch in listOf(false, true)) runComposeUiTest {
            var stands = 0.dp
            var kept: Dp = 0.dp
            setContent {
                NuTheme(NuLook.LIGHT) {
                    CompositionLocalProvider(LocalTouchFirst provides touch) {
                        kept = headHeight()
                        val density = LocalDensity.current
                        Box(Modifier.width(800.dp).onSizeChanged { stands = with(density) { it.height.toDp() } }) {
                            HandHead("Your hand · 5 cards", "Draw a card", "D", phone = false) {}
                        }
                    }
                }
            }
            waitForIdle()
            assertTrue(stands > 0.dp && stands <= kept, "$stands in $kept, touch: $touch")
            if (touch) assertEquals(48.dp, stands)
        }
    }

    /** B1151: a deck with no groups had "Cards" under every card, the name the bench gives its one role, and room kept for it. */
    @Test
    fun aDeckWithNoGroupsHasNoWordUnderItsCards() = runComposeUiTest {
        val pool = (1..14).map { Card(CardId(900_000_000 + it), "Made-up card $it", "Effect Monster", "effect") }
        val main = pool.take(13).flatMap { card -> List(3) { card.id } } + pool.last().id
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val h = TestHolders.make(scope, cards = pool, fill = { decks, _ -> decks.save("a", "Deck a", Deck(main)) })
        val hand = TrialDraws.Shown(pool.take(5).map { it.id.value }, emptyList(), null, shifted = false)
        fun read(groups: DeckGroups) {
            h.builder.updateGroups { groups }
            h.shootout.prepare(null, null)
            waitUntil(timeoutMillis = 30_000) { !h.shootout.loading && h.shootout.bench != null }
        }
        waitUntil(timeoutMillis = 30_000) { h.webs.loaded && h.builder.index.size > 0 }
        h.builder.load("a")
        waitUntil(timeoutMillis = 30_000) { h.builder.deckId == "a" }
        read(DeckGroups(emptyList(), emptyMap()))
        var roles by mutableStateOf(true)
        setContent {
            NuTheme(NuLook.LIGHT) { Box(Modifier.size(700.dp, 120.dp)) { Hand(h, hand, 700.dp, 120.dp, 8.dp, phone = false, roles = roles) } }
        }
        fun high() = onAllNodesWithContentDescription("Made-up card 1").onFirst().getUnclippedBoundsInRoot().height
        waitForIdle()
        onAllNodesWithText(Bench.ALL_CARDS).assertCountEquals(0)
        val with = high()
        roles = false
        waitForIdle()
        assertEquals(high(), with, "no room is kept for what is not drawn")
        roles = true
        read(DeckGroups(listOf(DeckGroup("g", "Starters", 0, 0)), mapOf(pool[0].id to "g")))
        waitForIdle()
        onAllNodesWithText("Starters").assertCountEquals(1)
        assertTrue(high() < with, "a group's name has its line")
        scope.cancel()
    }
}
