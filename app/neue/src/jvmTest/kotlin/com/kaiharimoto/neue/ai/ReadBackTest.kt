package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.Test
import kotlin.test.assertEquals

/** Which conversations are read back once they are over, and whose notes that writes in (`AiState.reflect`). */
class ReadBackTest {
    /** Calls each of [calls] in turn, then is done; [asked] is what each run was asked. */
    private class Remembers(private val calls: List<JsonObject>) : ModelBackend {
        val asked = CopyOnWriteArrayList<String>()
        val said = CopyOnWriteArrayList<Part.ToolResult>()
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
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
            withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) } }
            val model = Remembers(calls)
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            test(h, model, conn)
        } finally {
            scope.cancel()
        }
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
