package com.kaiharimoto.neue.builder

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntSize
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.KeepFirst
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

/** A card carried while something else happens to the deck. */
class CardInTheAirTest {
    /** B580: Auto save gave a new deck its place in the library while a card was in the air, and the card was dropped on nothing. */
    @Test
    fun oneInTheAirAsANewDeckIsFirstSavedLands() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val ids = listOf(14558127, 27204311, 12580477).map(::CardId)
            h.builder.setCards(Deck(main = ids, extra = emptyList(), side = emptyList()))
            withTimeout(10_000) { while (h.builder.index.byId(ids[0]) == null) delay(10) }
            assertNull(h.builder.deckId)
            h.drag.register(DeckSection.MAIN, GridGeometry(Rect(0f, 0f, 400f, 150f), Offset.Zero, 10, 100f, 150f, 0f, 3, ids = ids.map { it.value }))
            h.drag.start(Held(assertNotNull(h.builder.index.byId(ids[0])), DeckSection.MAIN, 0, IntSize(100, 150)), Offset(50f, 75f))
            h.drag.moveTo(Offset(250f, 75f))
            h.builder.save(quiet = true)
            withTimeout(10_000) { while (h.builder.deckId == null) delay(10) }
            h.drag.drop()
            assertEquals(listOf(ids[1], ids[2], ids[0]), h.builder.deck.main)
            // Another deck in its place is no such thing.
            h.drag.start(Held(assertNotNull(h.builder.index.byId(ids[1])), DeckSection.MAIN, 0, IntSize(100, 150)), Offset(50f, 75f))
            h.drag.moveTo(Offset(250f, 75f))
            h.builder.newDeck(KeepFirst.NEVER)
            h.drag.drop()
            assertEquals(emptyList(), h.builder.deck.main)
        } finally {
            scope.cancel()
        }
    }
}
