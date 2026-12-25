package com.kaiharimoto.neue.builder

import com.kaiharimoto.mastertool.core.hand.Ask
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.shell.deleteGroup
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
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
}
