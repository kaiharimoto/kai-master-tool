package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Slide
import com.kaiharimoto.mastertool.ui.ImportedFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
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

    /** Nor does anything else that has the whole window: a show, the guide, a card shown alone, a phone's Ai. */
    @Test
    fun nothingCoversADeckOpenedFromAnotherApp() = runBlocking {
        val window = Dispatchers.Default.limitedParallelism(1)
        val scope = CoroutineScope(SupervisorJob() + window)
        try {
            val h = TestHolders.make(scope, picked = ImportedFile("Marsh.ydk", "#main\n27204311\n"))
            withContext(window) {
                val conn = AiConnection("c-marsh", "anthropic", model = "scripted")
                h.neue.form = FormFactor.PHONE
                h.present.create(Presentation(id = "p-marsh", name = "Marsh", slides = listOf(Slide(id = "s-one"))))
                h.present.present(0)
                assertNotNull(h.present.playing)
                h.neue.reading = "deck-a"
                h.neue.studio = Studio(focus = false)
                h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = true, panelOpen = true, connections = listOf(conn), active = conn.id)) }
                assertTrue(h.neue.aiSheet)
                h.takeOpenedDeck()
                assertNull(h.present.playing, "the show stops")
                assertNull(h.neue.reading)
                assertFalse(h.neue.hasTop, "nothing covers it")
            }
            withTimeout(20_000) { while (h.builder.deck.isEmpty) delay(5) }
            assertEquals(Page.BUILDER, h.neue.page)
        } finally {
            scope.cancel()
        }
    }
}
