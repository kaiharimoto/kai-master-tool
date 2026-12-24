package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.TestHolders
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** Notes written to one guide at the same moment are all kept (B429). */
class NotesAtOnceTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun notesWrittenAtOnceAllStay() = runBlocking {
        val h = TestHolders.make(scope)
        // A run about a deck that is not the one on the builder: its list is fetched as each note is judged.
        val deck = "deck-at-once"
        h.deps.deckRepository.save(deck, "At once", Deck(emptyList(), emptyList(), emptyList()))
        h.ai.session = AiSession("s-once", mode = AiSession.MODE_TUNE, deckId = deck, deckName = "At once")
        val path = AiMemory.path(MemoryKind.GUIDE, deck)
        h.ai.files.delete(path)
        val notes = List(24) { "Note number ${('a' + it)} of the ones written at once." }
        val said = notes.map { note ->
            async(Dispatchers.Default) {
                h.ai.host.run(Part.ToolUse(note, "memory", JsonObject(mapOf("action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive(note)))))
            }
        }.awaitAll()
        said.forEach { assertFalse(it.isError, it.content) }
        val kept = h.ai.files.read(path).orEmpty()
        assertEquals(emptyList(), notes.filter { it !in kept }, "said to be kept, and lost")
    }
}
