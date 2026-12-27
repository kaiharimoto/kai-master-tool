package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Row
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.rightClick
import androidx.compose.ui.test.click
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.deck.DeckEdit
import com.kaiharimoto.mastertool.core.deck.DeckEditor
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.model.UnknownCard
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.run
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A number in the deck that the card list does not know heard no hand: it could not be read, moved or taken out (B923). */
@OptIn(ExperimentalTestApi::class)
class UnknownNumberTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    private val pool = List(3) { Card(CardId(900_000_001 + it), "Made-up $it", "Normal Monster", "normal") }
    private val stranger = CardId(900_000_099)
    private val deck = Deck(main = pool.map { it.id } + stranger)

    private fun builder(then: ComposeUiTest.(NeueHolders) -> Unit) = runComposeUiTest {
        val h = TestHolders.make(scope, cards = pool)
        waitUntil(timeoutMillis = 10_000) { h.builder.toast != null && !h.builder.isSyncing }
        h.builder.setCards(deck)
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.size(1400.dp, 800.dp)) {
                    Row {
                        DeckColumn(h.builder, h.neue, h.drag, Modifier.width(900.dp), groupsBeside = false)
                        CardPart(h.builder, h.neue, Modifier.width(400.dp))
                    }
                    CardViewer(h.builder, h.neue)
                }
            }
        }
        waitForIdle()
        then(h)
    }

    /** The number as it stands in the deck, which is laid out before what reads it. */
    private fun ComposeUiTest.number(): SemanticsNodeInteraction = onAllNodesWithText(stranger.value.toString()).onFirst()

    private fun ComposeUiTest.says(words: String) = onAllNodes(hasText(words, substring = true)).fetchSemanticsNodes().isNotEmpty()

    @Test
    fun aRightClickTakesItOutAndUndoPutsItBack() = builder { h ->
        number().performMouseInput { rightClick() }
        waitForIdle()
        assertEquals(deck.main - stranger, h.builder.deck.main)
        h.builder.undo()
        assertEquals(deck.main, h.builder.deck.main)
    }

    @Test
    fun aClickPicksItOutReadsItAndDeleteTakesItOut() = builder { h ->
        assertFalse(says(UnknownCard.WORDS))
        number().performMouseInput {
            // At the clock's zero a first press reads as a second one.
            advanceEventTime(1_000)
            click()
        }
        waitForIdle()
        assertEquals(stranger, assertIs<Selection.InDeck>(h.neue.selection).card.id)
        assertTrue(says(UnknownCard.WORDS) && says("Update cards"), "the side column says what it is")
        h.run(DeskAction.REMOVE_SELECTED)
        assertEquals(deck.main - stranger, h.builder.deck.main)
        assertEquals(pool.last().id, h.neue.selection?.card?.id, "the next card is picked out in its place")
    }

    @Test
    fun aHoldOpensItWithEverythingToDo() = builder { h ->
        number().performMouseInput {
            advanceEventTime(1_000)
            // A press alone lands where the pointer was, at the window's corner.
            moveTo(center)
            press()
        }
        // The hold is counted by the press's own clock, which goes on while the frames do.
        waitUntil("the hold opens it", timeoutMillis = 10_000) { h.neue.viewing != null }
        assertEquals(stranger, h.neue.viewing?.card?.id)
        assertTrue(says("Remove this copy") && says("Copy number") && says("New group from this card"))
        assertFalse(says("cover"), "a number has no picture for a cover")
    }

    /** Nobody can say where it belongs, so it may go anywhere; what is known keeps its rule. */
    @Test
    fun itMovesWhereverThePersonPutsItAndTakesAGroup() = builder { h ->
        val card = assertNotNull(h.builder.cardOf(stranger))
        assertTrue(DeckSection.entries.all { h.builder.canDrop(card, DeckSection.MAIN, it) })
        assertFalse(DeckEditor.sectionAccepts(pool.first(), DeckSection.EXTRA))
        assertTrue(h.builder.moveCardTo(card, DeckSection.MAIN, 3, DeckSection.EXTRA, 0))
        assertEquals(DeckSection.EXTRA, assertNotNull(h.builder.cardOf(stranger)).requiredSection())
        assertTrue(h.builder.moveCardTo(assertNotNull(h.builder.cardOf(stranger)), DeckSection.EXTRA, 0, DeckSection.SIDE, 0))
        assertIs<DeckEdit.Applied>(DeckEditor.moveAt(h.builder.deck, card, DeckSection.SIDE, 0, DeckSection.EXTRA, 0))
        h.builder.startGroupDraft(seed = stranger)
        h.builder.setDraftName("Strangers")
        h.builder.saveGroupDraft()
        assertNotNull(h.builder.groups.groupOf(stranger))
    }

    /** What stood for it is the card itself once a newer list has it, and nothing is made of a number the deck does not hold. */
    @Test
    fun itIsTheCardOnceTheListKnowsIt() = builder { h ->
        val stood = assertNotNull(h.builder.cardOf(stranger))
        assertNull(h.builder.cardOf(CardId(900_000_098)))
        val real = Card(stranger, "Made-up at last", "Normal Monster", "normal")
        h.builder.adoptIndex(CardIndex.build(pool + real))
        assertEquals(real, h.builder.known(stood))
        assertEquals(real, h.builder.cardOf(stranger))
    }
}
