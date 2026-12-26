package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.sync.SyncedDeck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.deckGone
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import java.io.File
import java.nio.file.Files
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * A lesson whose deck is deleted while it goes on (B1303): it was answered to its end, a round paid for after another, and what it
 * learned was written for a deck that nobody can open.
 */
class LessonLosesItsDeckTest {
    /** One that thinks until it is stopped. */
    private class Thinks : ModelBackend {
        val asked = AtomicInteger()
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow<com.kaiharimoto.mastertool.core.ai.BackendEvent> {
            asked.incrementAndGet()
            awaitCancellation()
        }
    }

    private fun app(test: suspend (NeueHolders, Thinks) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val conn = AiConnection("c-lesson-" + UUID.randomUUID().toString().take(6), "anthropic", model = "scripted")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, factCheck = false)) } }
            val model = Thinks()
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            test(h, model)
        } finally {
            scope.cancel()
        }
    }

    private suspend fun NeueHolders.kept(name: String): String {
        val id = "$name-" + UUID.randomUUID().toString().take(6)
        deps.deckRepository.save(id, name, Deck(List(40) { CardId(12580477) }, emptyList(), emptyList()))
        return id
    }

    /** A lesson on [deck] under way: its model thinks. */
    private suspend fun NeueHolders.learns(deck: String, model: Thinks, mode: String = AiSession.MODE_STUDY) {
        val before = model.asked.get()
        withContext(Dispatchers.Main) {
            ai.session = AiSession("l-" + UUID.randomUUID().toString().take(6), mode = mode, connection = ai.prefs.connection!!.id, deckId = deck, deckName = "Lamps", createdAt = 1, updatedAt = 1)
            ai.send("Go on.")
        }
        withTimeout(20_000) { while (model.asked.get() == before) delay(10) }
        assertTrue(ai.running)
    }

    @Test
    fun itsAnswerEndsWithTheDeck() = app { h, model ->
        val sync = NeueSyncLocal(h, SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L })
        val ways = listOf<suspend (String) -> Unit>({ h.deps.deckRepository.delete(it); h.deckGone(it) }, { assertTrue(sync.apply(SyncedDeck.path(it), null)) })
        for (gone in ways) for (mode in listOf(AiSession.MODE_STUDY, AiSession.MODE_WRITE)) {
            val (lamps, ponds) = h.kept("Lamps") to h.kept("Ponds")
            h.learns(lamps, model, mode)
            withContext(Dispatchers.Main) { gone(ponds) }
            assertTrue(h.ai.running, "another deck's deletion is nothing to it")
            withContext(Dispatchers.Main) { gone(lamps) }
            assertFalse(h.ai.running, mode)
            assertEquals("Ai stopped: “Lamps” was deleted.", h.neue.note?.message)
        }
    }

    /** What its conversation goes on to write is refused in words, and no file of the deck begins again. */
    @Test
    fun nothingIsWrittenForADeckThatIsGone() = app { h, _ ->
        val lamps = h.kept("Lamps")
        h.ai.session = AiSession("l1", mode = AiSession.MODE_STUDY, deckId = lamps, deckName = "Lamps", createdAt = 1, updatedAt = 1)
        suspend fun call(name: String, input: JsonObject) = h.ai.host.run(Part.ToolUse("t1", name, input))
        val note = buildJsonObject { put("action", "add"); put("scope", "guide"); put("text", "Lead with the lanterns.") }
        val entry = buildJsonObject {
            put("op", "add"); put("deck_id", lamps)
            putJsonArray("entries") {
                add(buildJsonObject { put("kind", "principle"); put("title", "Hold the lantern"); put("body", "Keep the lantern for their starter, which is the card that wins them the turn."); putJsonArray("sources") { add(JsonPrimitive("person")) } })
            }
        }
        assertFalse(call("memory", note).isError)
        h.deps.deckRepository.delete(lamps)
        h.deckGone(lamps)
        for ((name, input) in listOf("memory" to note, "playbook_write" to entry, "session_report" to buildJsonObject { put("summary", "It opens well."); listOf("understanding", "playing", "mirror").forEach { put(it, 5) }; put("why", "Little is known yet.") })) {
            val said = call(name, input)
            assertTrue(said.isError && "not in the library any more" in said.content, "$name: ${said.content}")
        }
        assertNull(h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, lamps)))
        assertNull(h.ai.files.read(PlaybookPaths.of(lamps)))
    }
}
