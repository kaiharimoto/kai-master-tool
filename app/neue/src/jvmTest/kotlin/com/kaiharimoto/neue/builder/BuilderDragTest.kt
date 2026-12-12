package com.kaiharimoto.neue.builder

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntSize
import com.kaiharimoto.mastertool.core.haptics.DeskEvent
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull

class BuilderDragTest {
    private val main = DeckSection.MAIN
    private val ids = listOf(14558127, 27204311, 27204311, 12580477)
    private val deck = Deck(main = ids.map { CardId(it) })
    private val card = Card(deck.main.first(), "Ash Blossom & Joyous Spring", "Effect Monster", "effect")
    private val original = GridGeometry(
        Rect(0f, 0f, 400f, 140f), Offset.Zero, 4, 100f, 140f, 0f, 4,
        ids = ids, bandKeys = listOf("a", "a", "a", "b"), bandSets = ids.distinct(),
    )

    @Test
    fun sameTargetStaysStillThroughRelayoutAndScrollThenCommitsOnce() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            h.builder.setCards(deck)
            val drag = h.drag
            drag.register(main, original)
            drag.start(Held(card, main, 0, IntSize(100, 140)), Offset(50f, 70f))
            drag.moveTo(Offset(150f, 70f))
            assertEquals(2 to true, drag.mark)
            val preview = drag.preview
            // A layout callback may move the pane during autoscroll. Ignore replacement slot positions.
            drag.register(main, original.copy(origin = Offset(0f, -35f), placed = List(4) { Offset((3 - it) * 100f, 0f) }))
            assertFalse(drag.moveTo(Offset(150f, 35f)))
            assertEquals(preview, drag.preview)
            assertEquals(2 to true, drag.mark)
            assertEquals(DeskEvent.DROPPED, drag.drop())
            assertEquals(listOf(deck.main[1], deck.main[0], deck.main.last()), h.builder.groups.fitted)
            assertEquals(deck, h.builder.deck)
            assertNull(drag.drop())
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun touchRefusalAndAnInterveningEditNeverChangeTheDeck() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            h.builder.setCards(deck)
            val drag = h.drag
            val hold = Held(card, main, 0, IntSize(100, 140), finger = true)
            drag.register(main, original)
            drag.start(hold, Offset(50f, 152f))
            drag.moveTo(Offset(350f, 152f))
            drag.moveTo(Offset(299f, 152f))
            assertEquals(DeskEvent.DROP_REFUSED, drag.drop())
            assertEquals(deck, h.builder.deck)
            drag.register(main, original.copy(bandKeys = null, bandSets = null))
            drag.start(hold, Offset(50f, 152f))
            drag.moveTo(Offset(350f, 152f))
            val updated = Deck(main = deck.main.dropLast(1))
            h.builder.setCards(updated)
            assertEquals(DeskEvent.DROP_REFUSED, drag.drop())
            assertEquals(updated, h.builder.deck)
        } finally {
            scope.cancel()
        }
    }
}
