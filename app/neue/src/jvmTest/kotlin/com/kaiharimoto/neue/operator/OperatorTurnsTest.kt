package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` §5b, S6 on the app's real holders: Claude's turn is Claude's — marked, led, never the person's
 * draft or pictures — Ai's answer comes back to the inbox as a reply in its envelope, one speaker at a time, and the person
 * speaking closes Claude's thread.
 */
class OperatorTurnsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    /** A model that answers every turn the same, and finds nothing wrong when asked to check. */
    private class Answers(private val words: String) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val text = if (request.system.startsWith("You check")) "{\"claims\": []}" else words
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(text), usage = Usage(input = 100, output = 10)))
        }
    }

    private suspend fun ready(answer: String = "Ash stops the search at its first step."): NeueHolders {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-turns", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id), operator = it.operator.copy(on = true)) }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Answers(answer)
        return h
    }

    private suspend fun NeueHolders.idle() = withTimeout(20_000) { while (ai.running) delay(20) }

    private suspend fun NeueHolders.say(input: String) = OperatorOperate(this).run(OperatorTools.AI_SAY, obj(input), "here 127.0.0.1")

    @Test
    fun claudesTurnIsClaudesAndItsAnswerComesBack() = runBlocking {
        val h = ready()
        val conversation = "s-turn-" + System.nanoTime()
        withContext(Dispatchers.Main) {
            h.ai.session = AiSession(conversation, connection = "c-turns", turns = listOf(ChatTurn.user("Teach me Ash.")))
            // What the person is typing, and the picture they attached, are theirs.
            h.ai.draft = "half a thought"
        }
        val said = h.say("""{"words":"What does Ash stop first?","conversation":"$conversation"}""")
        assertFalse(said.error, said.text)
        h.idle()
        val turns = h.ai.session!!.turns
        val claude = turns.single { it.by == OperatorWords.BY }
        assertTrue(claude.text.startsWith(OperatorWords.LEAD), claude.text)
        assertTrue(claude.personWords.isEmpty(), "Claude's words are never the person's")
        assertEquals("half a thought", h.ai.draft, "the person's box is untouched")
        // The answer, back in the inbox: Ai's, in its envelope, naming the turn it answers.
        val reply = withTimeout(10_000) { var r = h.operator.inbox.after(0).firstOrNull { it.kind == OperatorInbox.AI_REPLY }; while (r == null) { delay(20); r = h.operator.inbox.after(0).firstOrNull { it.kind == OperatorInbox.AI_REPLY } }; r }
        assertEquals(claude.at, reply.replyTo)
        assertEquals("ai:$conversation/root", reply.from)
        assertTrue("Ash stops the search" in reply.words, reply.words)
        assertEquals(2, reply.hop, "the person's words began the thread; Claude's turn and Ai's answer are its hops")
        assertTrue(turns.any { it.role == Role.ASSISTANT && "Ash stops" in it.text })
    }

    @Test
    fun oneSpeakerAtATimeAndThePanelIsNeverSwitched() = runBlocking {
        val h = ready()
        val conversation = "s-busy-" + System.nanoTime()
        withContext(Dispatchers.Main) {
            h.ai.session = AiSession(conversation, connection = "c-turns", turns = listOf(ChatTurn.user("Go.")))
            h.ai.running = true
        }
        val busy = h.say("""{"words":"Are you done?"}""")
        assertTrue(busy.error && busy.text.startsWith("[${OperatorCodes.BUSY}]"), busy.text)
        withContext(Dispatchers.Main) { h.ai.running = false }
        val other = h.say("""{"words":"Hello","conversation":"not-open"}""")
        assertTrue(other.error && "never switched" in other.text, other.text)
        assertTrue(h.ai.session!!.turns.none { it.by == OperatorWords.BY })
    }

    @Test
    fun thePersonSpeakingClosesClaudesThread() = runBlocking {
        val h = ready()
        val conversation = "s-close-" + System.nanoTime()
        withContext(Dispatchers.Main) { h.ai.session = AiSession(conversation, connection = "c-turns", turns = listOf(ChatTurn.user("Teach me."))) }
        assertFalse(h.say("""{"words":"Start with the hand traps."}""").error)
        h.idle()
        withContext(Dispatchers.Main) { h.ai.send("Actually, look at Nibiru instead.") }
        val notice = withTimeout(10_000) {
            var n = h.operator.inbox.after(0).firstOrNull { it.kind == OperatorInbox.NOTICE && "thread there is closed" in it.words }
            while (n == null) { delay(20); n = h.operator.inbox.after(0).firstOrNull { it.kind == OperatorInbox.NOTICE && "thread there is closed" in it.words } }
            n
        }
        assertEquals(listOf("crew:$conversation"), notice.about)
        h.idle()
    }

    @Test
    fun aThreadClosesAtItsHops() = runBlocking {
        val h = ready()
        val conversation = "s-hops-" + System.nanoTime()
        withContext(Dispatchers.Main) { h.ai.session = AiSession(conversation, connection = "c-turns", turns = listOf(ChatTurn.user("Teach me."))) }
        // Three exchanges: six hops, Claude's three turns and Ai's three answers (nothing written meanwhile, so the no-change
        // stop would close it here too: the hops are judged first).
        repeat(3) { i ->
            val r = h.say("""{"words":"Turn $i"}""")
            assertFalse(r.error, r.text)
            h.idle()
            withTimeout(10_000) { while (h.operator.inbox.after(0).count { it.kind == OperatorInbox.AI_REPLY } < i + 1) delay(20) }
        }
        val fourth = h.say("""{"words":"One more"}""")
        assertTrue(fourth.error && fourth.text.startsWith("[${OperatorCodes.GOVERNOR}]"), fourth.text)
    }
}
