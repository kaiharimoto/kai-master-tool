package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.ui.ImportedFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout

/** A deck opened from another app while the companion covers the window (B1318): it was put on the builder under it, and nobody saw. */
class OpenedDeckTest {
    @Test
    fun aDeckOpenedFromAnotherAppIsSeen() = runBlocking {
        val window = Dispatchers.Default.limitedParallelism(1)
        val scope = CoroutineScope(SupervisorJob() + window)
        try {
            val h = TestHolders.make(scope, picked = ImportedFile("Marsh.ydk", "#main\n27204311\n"))
            withContext(window) {
                h.neue.page = Page.PREP
                h.neue.openCompanion()
                h.takeOpenedDeck()
            }
            withTimeout(20_000) { while (h.builder.deck.isEmpty) delay(5) }
            assertEquals(listOf(CardId(27204311)), h.builder.deck.main)
            assertEquals(Page.BUILDER, h.neue.page)
            assertFalse(h.neue.companionOpen, "nothing covers it")
            // Nor its question, where the one it replaces was never saved.
            withContext(window) {
                h.neue.update(persist = false) { it.copy(autoSave = false) }
                h.neue.openCompanion()
                h.takeOpenedDeck()
            }
            withTimeout(20_000) { while (h.builder.asking == null) delay(5) }
            assertNotNull(h.builder.asking)
            assertFalse(h.neue.companionOpen)
        } finally {
            scope.cancel()
        }
    }
}
