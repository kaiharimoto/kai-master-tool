package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.TestHolders
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking

/** What Ai changed is said by the deck's name: a guide just written was put under "Deleted deck" (B1030). */
class ReviewNamesTest {
    @Test
    fun aGuideIsCalledByItsDeck() = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        h.ai.deckNames = mapOf("d1" to "Lantern Works")
        assertEquals("Lantern Works · the player's guide", label(h.ai, GuideBook.path("d1")))
        assertEquals("Lantern Works", label(h.ai, AiMemory.path(MemoryKind.GUIDE, "d1")))
        assertEquals("Deleted deck · gone · the player's guide", label(h.ai, GuideBook.path("gone-deck")))
    }
}
