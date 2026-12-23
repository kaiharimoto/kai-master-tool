package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A deck's new name with nothing else changed is something to save (B157), and no step of the undo. */
class RenameAloneTest {
    /** The builder's one thread: the test is on it too, as the app's window is, so a load is seen before it begins or whole. */
    private val one = Dispatchers.Default.limitedParallelism(1)

    @Test
    fun aNewNameAloneIsSavedAndUndoLeavesItBe() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + one)
        try {
            val h = TestHolders.make(scope)
            withContext(one) { renamed(h) }
        } finally {
            scope.cancel()
        }
    }

    private suspend fun renamed(h: NeueHolders) {
        val state = h.builder
        h.deps.deckRepository.save("d1", "Lantern Parade", Deck(main = listOf(CardId(900000001), CardId(900000002)), extra = emptyList(), side = emptyList()))
        suspend fun until(what: () -> Boolean) = withTimeout(10_000) { while (!what()) delay(10) }
        state.load("d1")
        until { state.deckId == "d1" }
        assertFalse(state.dirty)
        state.rename("Lantern Parade")
        assertFalse(state.dirty, "the same name is no change")

        state.rename("Marsh Choir")
        assertTrue(state.dirty)
        state.save(quiet = true)
        until { !state.dirty }
        assertEquals("Marsh Choir", h.deps.deckRepository.byId("d1")?.entry?.name)

        // An undo takes back a card, never the name, and there is none for the name alone.
        assertFalse(state.canUndo)
        state.newDeck()
        state.undo()
        assertEquals("Marsh Choir", state.deckName)
    }
}
