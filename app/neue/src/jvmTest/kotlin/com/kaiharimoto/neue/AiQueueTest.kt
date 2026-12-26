package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Unsent
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.compactNow
import com.kaiharimoto.neue.ai.submit
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Messages queued while Ai works (kai, 2026-12: "queue messages while the ai works without interrupting like how claude
 * currently works"): the composer's send while a run is under way queues, the run reads the queue at its next step, what is
 * left when the answer lands goes as the next message, and Stop gives the queue back to the box.
 */
class AiQueueTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A model whose rounds are scripted: each may wait on a gate before it answers; it keeps what each request held. */
    private class Gated(val rounds: List<suspend (TurnRequest) -> BackendEvent>) : ModelBackend {
        override val runsOwnLoop = false
        val requests = mutableListOf<TurnRequest>()
        override fun turn(request: TurnRequest) = flow {
            requests += request
            emit(rounds[(requests.size - 1).coerceAtMost(rounds.size - 1)](request))
        }
    }

    private suspend fun NeueHolders.connect(model: ModelBackend) = withContext(Dispatchers.Main) {
        val conn = AiConnection("c-queue", "anthropic", model = "scripted")
        neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
    }

    private suspend fun until(what: String, check: () -> Boolean) = withTimeout(20_000) {
        while (!withContext(Dispatchers.Main) { check() }) delay(20)
    }

    private val calc = Part.ToolUse("c1", "calculate", buildJsonObject { put("expression", "1+1") })

    /**
     * The answer lands with a message waiting and another half typed, and the app is ended as Ai begins on the first (B1273, by
     * r78a): the half typed one is in the box again, and the one that went is told in its conversation and not given back.
     */
    @Test
    fun whatIsHalfTypedOutlivesTheQueuesOwnMessage() = runBlocking {
        val h = TestHolders.make(scope)
        val file = h.ai.files.file(Unsent.PATH)
        file.delete()
        val gate = CompletableDeferred<Unit>()
        val answer = { words: String -> BackendEvent.Finished(StopReason.END, ChatTurn.assistant(words), Usage(10, 2)) }
        val model = Gated(listOf({ gate.await(); answer("Three.") }, { awaitCancellation() }))
        h.connect(model)
        withContext(Dispatchers.Main) { h.ai.submit("How many lanterns?") }
        until("running") { h.ai.running }
        withContext(Dispatchers.Main) {
            h.ai.submit("And paper ones?")
            h.ai.draft = "Half"
            h.keepAll()
        }
        gate.complete(Unit)
        until("the queue's message went") { model.requests.size == 2 && h.ai.queued.isEmpty() }
        val id = withContext(Dispatchers.Main) {
            assertEquals("Half", h.ai.draft)
            h.ai.session!!.id
        }
        val kept = Unsent.read(file.readText()) { true }
        assertEquals("Half\n\nAnd paper ones?", kept.take(id), "the file says both until it is next written")
        until("its conversation kept") { h.ai.files.loadSession(id)?.turns?.any { "And paper ones?" in it.personWords } == true }
        // Ended there, and opened again.
        val again = TestHolders.make(scope)
        withContext(Dispatchers.Main) {
            again.ai.open(id)
            assertEquals("Half", again.ai.draft)
            h.ai.stop()
        }
        file.delete()
        Unit
    }

    @Test
    fun aMessageSentWhileItWorksIsQueuedAndReadWithTheNextResults() = runBlocking {
        val h = TestHolders.make(scope)
        val gate = CompletableDeferred<Unit>()
        val model = Gated(
            listOf(
                { gate.await(); BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(calc)), Usage(10, 2)) },
                { BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Two, and noted."), Usage(10, 2), served = "claude-fable-5-2") },
            ),
        )
        h.connect(model)
        withContext(Dispatchers.Main) { h.ai.submit("What is one and one?") }
        until("running") { h.ai.running }
        // Sent while it works: queued, never dropped and never an interruption.
        withContext(Dispatchers.Main) {
            h.ai.draft = "Also, keep it short"
            h.ai.submit(h.ai.draft)
            assertEquals(listOf("Also, keep it short"), h.ai.queued.map { it.text })
            assertEquals("", h.ai.draft, "the box is free again")
            assertTrue(h.ai.running, "the run goes on")
        }
        gate.complete(Unit)
        until("done") { !h.ai.running }
        val second = model.requests[1].history.last()
        assertTrue(second.isToolResults, "it rode with the tool results, which stay all results")
        assertEquals(listOf("Also, keep it short"), second.personWords)
        withContext(Dispatchers.Main) {
            assertTrue(h.ai.queued.isEmpty())
            // Where it was read, in the conversation, as the person's.
            val turns = h.ai.session!!.turns
            val at = turns.indexOfFirst { t -> t.hasQueued }
            assertTrue(at > 0 && turns[at - 1].toolUses.isNotEmpty() && turns[at + 1].role == Role.ASSISTANT, "between the call and the answer")
            assertTrue(h.ai.inFlight.isEmpty(), "shown, so no longer in flight")
            assertEquals(2, model.requests.size, "nothing left to send after")
            assertEquals("claude-fable-5-2", h.ai.served?.third, "the model the provider said answered")
        }
    }

    @Test
    fun aMessageQueuedDuringTheLastRoundIsTheNextMessage() = runBlocking {
        val h = TestHolders.make(scope)
        val gate = CompletableDeferred<Unit>()
        val model = Gated(
            listOf(
                { gate.await(); BackendEvent.Finished(StopReason.END, ChatTurn.assistant("The Main Deck is done."), Usage(10, 2)) },
                { BackendEvent.Finished(StopReason.END, ChatTurn.assistant("The Extra Deck next."), Usage(10, 2)) },
            ),
        )
        h.connect(model)
        withContext(Dispatchers.Main) { h.ai.submit("Build the Main Deck") }
        until("running") { h.ai.running }
        withContext(Dispatchers.Main) { h.ai.submit("And the Extra Deck?") }
        gate.complete(Unit)
        until("both answered") { model.requests.size == 2 && !h.ai.running }
        val next = model.requests[1].history.last { it.role == Role.USER }
        assertFalse(next.isToolResults)
        assertEquals("And the Extra Deck?", next.text, "a message of its own, once the answer landed")
        withContext(Dispatchers.Main) { assertTrue(h.ai.queued.isEmpty()) }
    }

    @Test
    fun stopGivesTheQueueBackToTheBox() = runBlocking {
        val h = TestHolders.make(scope)
        val model = Gated(listOf({ awaitCancellation() }))
        h.connect(model)
        withContext(Dispatchers.Main) { h.ai.submit("Study the whole format") }
        until("asked") { h.ai.running && model.requests.size == 1 }
        withContext(Dispatchers.Main) {
            h.ai.submit("first thought")
            h.ai.submit("second thought")
            h.ai.draft = "typing"
            assertEquals(2, h.ai.queued.size)
            h.ai.stop()
            assertFalse(h.ai.running)
            assertTrue(h.ai.queued.isEmpty(), "nothing left queued")
            assertEquals("typing\n\nfirst thought\n\nsecond thought", h.ai.draft, "back in the box, in order, never lost")
        }
        delay(300)
        assertEquals(1, model.requests.size, "nothing was sent after the Stop")
    }

    @Test
    fun stopDuringASummaryGivesTheQueueBackAndStartsNothing() = runBlocking {
        val h = TestHolders.make(scope)
        val summarising = CompletableDeferred<Unit>()
        val model = Gated(
            listOf(
                { BackendEvent.Finished(StopReason.END, ChatTurn.assistant("One."), Usage(10, 2)) },
                { BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Two."), Usage(10, 2)) },
                { BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Three."), Usage(10, 2)) },
                // The summary's own request: it waits until Stop.
                { summarising.complete(Unit); awaitCancellation() },
            ),
        )
        h.connect(model)
        for (m in listOf("First, the Main Deck", "Then the Extra Deck", "Then the Side Deck")) {
            withContext(Dispatchers.Main) { h.ai.submit(m) }
            until("answered") { !h.ai.running }
        }
        withContext(Dispatchers.Main) { h.ai.compactNow() }
        withTimeout(20_000) { summarising.await() }
        withContext(Dispatchers.Main) {
            assertTrue(h.ai.running, "summarising")
            h.ai.submit("Now the plan for going second")
            assertEquals(1, h.ai.queued.size)
            h.ai.stop()
            assertEquals("Now the plan for going second", h.ai.draft, "back in the box at once")
            assertTrue(h.ai.queued.isEmpty())
        }
        until("the summary ended") { !h.ai.running }
        delay(300)
        assertEquals(4, model.requests.size, "nothing started after the Stop")
        withContext(Dispatchers.Main) { assertFalse(h.ai.stopping, "Stop's mark cleared: the next answer is not taken for a stopped one") }
    }

    @Test
    fun aSlashCommandWhileItWorksRunsAtOnce() = runBlocking {
        val h = TestHolders.make(scope)
        h.connect(Gated(listOf({ awaitCancellation() })))
        withContext(Dispatchers.Main) { h.ai.submit("Study the whole format") }
        until("running") { h.ai.running }
        withContext(Dispatchers.Main) {
            h.ai.submit("/catmode")
            assertTrue(h.ai.prefs.catMode, "run at once")
            assertTrue(h.ai.queued.isEmpty(), "never queued as words")
            h.ai.stop()
        }
    }
}
