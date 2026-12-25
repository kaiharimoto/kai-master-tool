package com.kaiharimoto.neue.builder

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.hand.GoalCount
import com.kaiharimoto.mastertool.core.hand.HandGoal
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.followed
import com.kaiharimoto.neue.run
import com.kaiharimoto.neue.shell.deleteGroup
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/** What a question asks of a group, a deleted group's Undo, and Remove all copies (B760, B761, B762). */
class GroupsAndCopiesTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun finish() = scope.cancel()

    private val lamp = Card(CardId(900_000_001), "Lamp", "Effect Monster", "effect", alternateIds = listOf(CardId(900_000_001), CardId(900_000_101)))
    private val reed = Card(CardId(900_000_002), "Reed", "Effect Monster", "effect", alternateIds = listOf(CardId(900_000_002)))

    /** A deck of both cards, the lamp also in its other picture, with one group and a question that asks for it. */
    private fun builder(): DeckBuilderState {
        val s = TestHolders.make(scope, cards = listOf(lamp, reed)).builder
        s.setCards(Deck(main = listOf(lamp.id, CardId(900_000_101), reed.id, reed.id)))
        s.startGroupDraft(seed = lamp.id)
        s.setDraftName("Starters")
        s.saveGroupDraft()
        s.newGoal()
        s.setGoalAsk(starters(s), Ask.AT_LEAST_1)
        s.saveGoal()
        return s
    }

    private fun starters(s: DeckBuilderState) = s.groups.groups.single { it.name == "Starters" }.id

    private fun asks(s: DeckBuilderState) = s.goals.goals.single().asks

    @Test
    fun aQuestionKeepsWhatItAsksOfAnotherSetsGroup() {
        val s = builder()
        val asked = asks(s)
        val first = s.groupSets.current.id
        s.addGroupSet(copy = false)
        s.startGroupDraft(seed = reed.id)
        s.setDraftName("Bricks")
        s.saveGroupDraft()
        assertEquals(asked, asks(s), "a group made in the new set")
        s.undo()
        assertEquals(asked, asks(s), "and taken back")
        s.useGroupSet(first)
        deleteGroup(s, starters(s))
        assertEquals(emptyMap(), asks(s), "its group in no set, nothing is asked of it")
    }

    @Test
    fun aDeletedGroupsUndoTakesBackThatAndNothingLater() {
        val s = builder()
        deleteGroup(s, starters(s))
        val undo = assertNotNull(s.toast?.undo)
        s.addCard(reed)
        undo()
        assertEquals(5, s.deck.main.size, "the card added since stays")
        s.undo()
        undo()
        assertEquals(0, s.groups.groups.size, "nor once that is taken back by hand")
    }

    @Test
    fun aDeletedGroupComesBackByItsOwnUndo() {
        val s = builder()
        deleteGroup(s, starters(s))
        s.toast!!.undo!!()
        assertEquals("Starters", s.groups.groups.single().name)
    }

    @Test
    fun everyCopyOfACardGoesWhateverItsPicture() {
        val s = builder()
        s.removeAllCopies(lamp, DeckSection.MAIN)
        assertEquals(listOf(reed.id, reed.id), s.deck.main)
        s.setCards(Deck(main = listOf(CardId(900_000_101), CardId(900_000_101), reed.id)))
        s.removeAllCopies(lamp, DeckSection.MAIN)
        assertEquals(listOf(reed.id), s.deck.main)
    }

    /** A question is not lost with the last copy of a card it names (B601): counted as nought, and said on its row. */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun aQuestionAboutACardTheDeckLostStaysAndSaysSo() = runComposeUiTest {
        val h = TestHolders.make(scope, cards = listOf(lamp, reed))
        val s = h.builder
        s.setCards(Deck(main = List(20) { lamp.id } + reed.id))
        s.newGoal()
        s.setGoalName("Opens")
        s.setGoalCondition("reed>=1 | Lamp>=1")
        s.saveGoal()
        assertEquals("", gone(s.goals.goals.single(), s))
        setContent { NuTheme(NuLook.LIGHT) { QuestionsStrip(s, h.neue) } }
        onNodeWithText("Opens").assertExists()
        runOnIdle { s.removeAllCopies(reed, DeckSection.MAIN) }
        onNodeWithText("Opens · reed: no copy in this deck").assertExists()
        assertEquals(1.0, goalOdds(s).single().second!!.first)
        runOnIdle { s.addCard(reed) }
        onNodeWithText("Opens").assertExists()
    }

    /** The first edit after a question is asked says what it did, as every later one does (B602). */
    @Test
    fun whatAQuestionWasBeforeAnEditIsItsOwn() {
        fun odds(p: Double) = GoalCount.Odds(p, p)
        val since = Since()
        val one = HandGoal("a", "One")
        val (first, second, third) = List(3) { Any() }
        since.follow(first, emptyList())
        assertNull(since.before(one))
        since.follow(first, listOf(one to odds(0.5)))
        assertNull(since.before(one), "asked, and the deck as it was")
        since.follow(second, listOf(one to odds(0.6)))
        assertEquals(0.5, since.before(one)!!.first, "the first edit after it")
        val other = one.copy(condition = "Lamp>=1")
        since.follow(second, listOf(other to odds(0.2)))
        assertNull(since.before(other), "asked otherwise, it has nothing before it that is its own")
        since.follow(third, listOf(other to odds(0.3)))
        assertEquals(0.2, since.before(other)!!.first)
    }

    /** What is picked out stays the card it was when the deck moves under it: Delete took out whatever stood there then (B15). */
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun deleteAfterTheDeckMovedTakesOutTheCardPickedOut() = runComposeUiTest {
        val h = TestHolders.make(scope, cards = listOf(lamp, reed))
        val s = h.builder
        s.setCards(Deck(main = listOf(lamp.id, reed.id, lamp.id)))
        setContent { FollowTheDeck(s, h.neue) }
        runOnIdle { h.neue.selection = Selection.InDeck(reed, DeckSection.MAIN, 1) }
        runOnIdle { s.reorderSection(DeckSection.MAIN, listOf(lamp.id, lamp.id, reed.id)) }
        runOnIdle {
            assertEquals(Selection.InDeck(reed, DeckSection.MAIN, 2), h.neue.selection)
            h.run(DeskAction.REMOVE_SELECTED)
            assertEquals(listOf(lamp.id, lamp.id), s.deck.main)
        }
        val there = Selection.InDeck(lamp, DeckSection.MAIN, 3)
        val other = CardId(900_000_101)
        assertEquals(there.copy(index = 4), there.followed(Deck(main = listOf(other, reed.id, reed.id, reed.id, other))), "the nearest, in either picture")
        assertEquals(Selection.InDeck(lamp, DeckSection.SIDE, 1), there.followed(Deck(main = listOf(reed.id), side = listOf(reed.id, lamp.id))))
        assertNull(there.followed(Deck(main = listOf(reed.id))))
    }
}
