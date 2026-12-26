package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Which conversations are read back once they are over, and whose notes that writes in (`AiState.reflect`). */
class ReadBackTest {
    /** Calls each of [calls] in turn, then is done; [asked] is what each run was asked. */
    private class Remembers(private val calls: List<JsonObject>) : ModelBackend {
        val asked = CopyOnWriteArrayList<String>()
        val said = CopyOnWriteArrayList<Part.ToolResult>()
        /** Which of its notes were told that there is nothing here to write them to. */
        fun refused(): List<Boolean> = said.map { it.isError && it.content.startsWith("The deck or web that conversation was about") }
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (!request.history.first().text.startsWith("Our conversation just ended")) {
                return@flow emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Heard."), usage = Usage(input = 10, output = 1)))
            }
            val results = request.history.flatMap { it.parts }.filterIsInstance<Part.ToolResult>()
            if (results.isEmpty()) asked += request.history.first().text else said += results.last()
            val next = calls.getOrNull(results.size)
            val turn = if (next == null) ChatTurn.assistant("done") else ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c${results.size}", "memory", next)))
            emit(BackendEvent.Finished(if (next == null) StopReason.END else StopReason.TOOL_USE, turn, usage = Usage(input = 10, output = 1)))
        }
    }

    private fun app(calls: List<JsonObject> = emptyList(), test: suspend (NeueHolders, Remembers, AiConnection) -> Unit) = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val conn = AiConnection("c-back-" + UUID.randomUUID().toString().take(6), "anthropic", model = "scripted")
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, factCheck = false)) } }
            val model = Remembers(calls)
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            test(h, model, conn)
        } finally {
            scope.cancel()
        }
    }

    private fun note(scope: String, text: String) = buildJsonObject { put("action", "add"); put("scope", scope); put("text", text) }

    private suspend fun NeueHolders.opens(name: String): String {
        val made = ai.host.run(Part.ToolUse("d", "new_deck", buildJsonObject { put("name", name); putJsonArray("main") { add(JsonPrimitive("3 Lantern Keeper")) } }))
        assertFalse(made.isError, made.content)
        return builder.deckId!!
    }

    /** What is kept in a memory file of its [text], or whether it is there at all. */
    private fun NeueHolders.holds(kind: MemoryKind, id: String?, text: String): Boolean = text in ai.files.read(AiMemory.path(kind, id)).orEmpty()

    /** The person's last message sent with a deck open, and answered. */
    private suspend fun NeueHolders.says(on: AiConnection): AiSession {
        val s = talk(on).let { it.copy(turns = it.turns.dropLast(2)) }
        withContext(Dispatchers.Main) { ai.session = s; ai.send("How does it open?") }
        withTimeout(20_000) { while (ai.running || ai.session?.turns?.lastOrNull()?.role != Role.ASSISTANT) delay(10) }
        return ai.session!!
    }

    @Test
    fun whatAConversationTaughtIsKeptWithTheDeckItWasAbout() = app(listOf(note("deck", "Hang three first."), note("guide", "Lead with the lanterns."), note("web", "Tides are played here."), note("user", "Plays on Fridays."))) { h, model, on ->
        h.builder.adoptIndex(CardIndex.build(listOf(Card(CardId(900_000_001), "Lantern Keeper", "Effect Monster", "effect"))))
        val lamps = h.opens("Lamps")
        val talk = h.says(on)
        val ponds = h.opens("Ponds")
        h.leaves(talk)
        assertTrue(h.holds(MemoryKind.DECK, lamps, "Hang three first."), "its notes, in the deck's it was about")
        assertTrue(h.holds(MemoryKind.GUIDE, lamps, "Lead with the lanterns."), "and its guide")
        assertFalse(h.holds(MemoryKind.DECK, ponds, "Hang three") || h.holds(MemoryKind.GUIDE, ponds, "Lead with"), "never in the one open by then")
        assertEquals(listOf(false, false, true, false), model.refused(), "it was in no web: ${model.said}")
        // Put in a web since: its notes are kept there, under its own name.
        val again = withContext(Dispatchers.Main) { h.ai.host.run(Part.ToolUse("o", "open_deck", buildJsonObject { put("deck_id", lamps) })); h.says(on) }
        h.opens("Kites")
        withContext(Dispatchers.Main) { h.webs.restore(WebLibrary(listOf(DeckWeb("tides-${talk.id}", "Tides Open", entries = listOf(WebEntry(lamps)))))) }
        model.said.clear()
        h.leaves(again)
        assertTrue(h.holds(MemoryKind.WEB, "tides-${talk.id}", "[Lamps] Hang three first."), "the web's: ${model.said}")
        // The deck is gone since: the person's notes alone.
        withContext(Dispatchers.Main) { h.webs.restore(WebLibrary()) }
        val last = h.opens("Moths")
        val gone = h.says(on)
        val open = h.opens("Reeds")
        h.deps.deckRepository.delete(last)
        model.said.clear()
        h.leaves(gone)
        assertEquals(listOf(true, true, true, false), model.refused(), "${model.said}")
        assertFalse(h.holds(MemoryKind.DECK, open, "Hang three") || h.holds(MemoryKind.GUIDE, open, "Lead with"))
        // Not known what it was about: said in an earlier run of the app.
        model.said.clear()
        h.leaves(talk(on))
        assertEquals(listOf(true, true, true, false), model.refused(), "${model.said}")
    }

    private suspend fun NeueHolders.leaves(s: AiSession) {
        withContext(Dispatchers.Main) { ai.reflect(s) }
        withTimeout(20_000) { ai.backgroundJobs.toList().joinAll() }
    }

    private fun talk(on: AiConnection, vararg more: ChatTurn, name: String = "s"): AiSession = AiSession(
        "$name-${UUID.randomUUID()}", mode = AiSession.MODE_CHAT, connection = on.id,
        turns = (1..4).flatMap { listOf(ChatTurn.user("Message $it."), ChatTurn.assistant("Answer $it.")) } + more,
    )

    @Test
    fun aConversationThatReadFromOutsideTheAppIsNotReadBackByItself() = app { h, model, on ->
        suspend fun readBack(s: AiSession): Boolean {
            val before = model.asked.size
            h.leaves(s)
            return model.asked.size > before
        }
        val reviews = h.ai.crews.reviews
        assertEquals(true, readBack(talk(on)), "one that did not")
        // Its record says so.
        val marked = talk(on)
        reviews.taint(marked.id, CrewEntry.ROOT, listOf("web_fetch https://lantern.example/"))
        assertEquals(false, readBack(marked), "its record")
        // Its own turns do, where no record is kept: a tool of the app's, or the provider's own.
        val call = ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("w", "web_fetch", buildJsonObject { put("url", "https://lantern.example/") })))
        assertEquals(false, readBack(talk(on, call)), "a tool of the app's")
        assertEquals(false, readBack(talk(on, ChatTurn(Role.ASSISTANT, listOf(Part.Activity("web_search", "lanterns"))))), "the provider's own")
        assertEquals(true, readBack(talk(on, ChatTurn(Role.ASSISTANT, listOf(Part.Activity("todo_write", ""))))), "its own list")
        // A helper's report: its record says what that read, where this desk has watched it from its start.
        for (tool in listOf("delegate", "consult", "agent_wait", "agent_inbox")) {
            val helped = talk(on, ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("h", tool, buildJsonObject { }))))
            reviews.begunHere(helped.id)
            assertEquals(true, readBack(helped), "$tool, watched here")
            reviews.arrived(helped.id)
            assertEquals(false, readBack(helped), "$tool, arrived from another device")
            assertEquals(false, readBack(helped.copy(id = helped.id + "x")), "$tool, begun nobody knows where")
            h.ai.save(helped)
            assertEquals(false, readBack(talk(on).copy(carriedFrom = helped.id)), "$tool, carried on from")
        }
        // A check that found it wrong, which may have read rulings.
        val put = talk(on, ChatTurn(Role.USER, listOf(Part.Context(FactCheck.correction(FactCheck.Check(1, emptyList()))))))
        reviews.begunHere(put.id)
        assertEquals(true, readBack(put), "put right, watched here")
        assertEquals(false, readBack(put.copy(id = put.id + "x")), "put right, begun nobody knows where")
        // Its record cannot be read.
        val unread = talk(on)
        h.ai.files.write("${CrewLog.FOLDER}/${unread.id}/outside.json", "{ cut sh")
        assertEquals(false, readBack(unread), "a record that does not read")
        // A crew of it ran under a profile, in an earlier run of the app; the panel's own scouts are no such crew.
        fun ran(s: AiSession, first: String) = s.also {
            h.ai.files.write("${CrewLog.FOLDER}/${s.id}/${CrewLog.file(1)}", first + "\n")
            h.ai.files.write("${CrewLog.FOLDER}/${s.id}/${CrewLog.file(2)}", CrewLog.line(CrewEntry(1, 2, CrewEntry.ROOT, kind = CrewEntry.SPAWNED)) + "\n")
        }
        assertEquals(false, readBack(ran(talk(on), CrewLog.line(CrewEntry(1, 1, CrewEntry.SUPERVISOR, kind = CrewEntry.PROFILE)))), "a profile")
        assertEquals(false, readBack(ran(talk(on), "{ cut sh")), "a log that does not read")
        assertEquals(true, readBack(ran(talk(on), CrewLog.line(CrewEntry(1, 1, CrewEntry.ROOT, kind = CrewEntry.SPAWNED)))), "scouts")
        assertEquals(false, readBack(talk(on, name = "swarm-x")), "a swarm's")
        // It carries on from one that did, or that is not there to say.
        val first = talk(on, call)
        h.ai.save(first)
        assertEquals(false, readBack(talk(on).copy(carriedFrom = first.id)), "carried on from it")
        assertEquals(false, readBack(talk(on).copy(carriedFrom = "s-not-there")), "carried on from one that is gone")
        val plain = talk(on)
        h.ai.save(plain)
        assertEquals(true, readBack(talk(on).copy(carriedFrom = plain.id)), "carried on from one that did not")
    }
}
