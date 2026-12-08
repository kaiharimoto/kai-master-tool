package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiClaudeTools
import com.kaiharimoto.neue.ai.ClaudeLine
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.sync.NeueSyncLocal
import com.kaiharimoto.neue.sync.SeenTimes
import kotlinx.coroutines.CompletableDeferred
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
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The review of G2 on the app's real holders. D: Claude's turn holds from the moment it is accepted until its answer — or the
 * code's word that none came — is read, a refused answer included. C: what a conversation read from outside is unknown, and
 * so tainted, when it was not begun on this desk, arrived from another device, or carried on from one that read outside
 * (Start fresh). H: Ai's word to Claude is answered only inside the run [ClaudeLine] marks, by behaviour as well as by source.
 */
class OperatorTurnHoldTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    /** A model that answers once [gate] opens, and finds nothing wrong when asked to check. */
    private class Gated(private val gate: CompletableDeferred<Unit>, private val words: String) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val check = request.system.startsWith("You check")
            if (!check) gate.await()
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(if (check) "{\"claims\": []}" else words), usage = Usage(input = 100, output = 10)))
        }
    }

    private suspend fun ready(gate: CompletableDeferred<Unit>, answer: String = "Ash stops the search at its first step."): NeueHolders {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-hold", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id), operator = it.operator.copy(on = true)) }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Gated(gate, answer)
        return h
    }

    private suspend fun NeueHolders.idle() = withTimeout(20_000) { while (ai.running) delay(20) }
    private suspend fun NeueHolders.say(input: String) = OperatorOperate(this).run(OperatorTools.AI_SAY, obj(input), "here 127.0.0.1")
    private suspend fun NeueHolders.turnHeld() = operator.lockRefusal(OperatorLock.Reach.CHANGING)?.words?.contains("is with Ai") == true

    private suspend fun NeueHolders.waitFor(what: (InboxMessage) -> Boolean): InboxMessage = withTimeout(10_000) {
        var m = operator.inbox.everything().firstOrNull(what)
        while (m == null) { delay(20); m = operator.inbox.everything().firstOrNull(what) }
        m
    }

    @Test
    fun aTurnHoldsFromItsAcceptanceUntilItsAnswerIsRead() = runBlocking {
        val gate = CompletableDeferred<Unit>()
        val h = ready(gate)
        val conversation = "s-hold-" + System.nanoTime()
        withContext(Dispatchers.Main) { h.ai.session = AiSession(conversation, connection = "c-hold", turns = listOf(ChatTurn.user("Teach me Ash."))) }
        val said = h.say("""{"words":"What does Ash stop first?"}""")
        assertFalse(said.error, said.text)
        // Accepted, and Ai has not answered: the hold stands already, with no message of Ai's for it to be judged on.
        assertTrue(h.turnHeld(), "held from the moment the turn is accepted")
        assertTrue(h.operator.inbox.everything().none { it.kind == OperatorInbox.AI_REPLY })
        gate.complete(Unit)
        h.idle()
        val reply = h.waitFor { it.kind == OperatorInbox.AI_REPLY }
        assertTrue(h.turnHeld(), "the answer unread: held")
        h.operator.delivered(h.operator.inbox.everything())
        assertFalse(h.turnHeld(), "the answer read: the turn's hold is let go (${reply.id})")
    }

    @Test
    fun aRefusedAnswerStillHoldsUntilTheCodesEndIsRead() = runBlocking {
        val gate = CompletableDeferred<Unit>()
        val h = ready(gate)
        val conversation = "s-refused-" + System.nanoTime()
        withContext(Dispatchers.Main) { h.ai.session = AiSession(conversation, connection = "c-hold", turns = listOf(ChatTurn.user("Teach me."))) }
        assertFalse(h.say("""{"words":"Start with the hand traps."}""").error)
        // Claude at your desk is turned off while Ai answers: its answer is refused ("nobody would read it").
        withContext(Dispatchers.Main) { h.neue.update { it.copy(operator = it.operator.copy(on = false)) } }
        gate.complete(Unit)
        h.idle()
        val end = h.waitFor { it.kind == OperatorInbox.AI_TURN_END && OperatorInbox.turnKey(conversation, it.replyTo) in it.about }
        assertTrue(h.operator.inbox.everything().none { it.kind == OperatorInbox.AI_REPLY }, "no answer was kept")
        assertTrue("brought no answer" in end.words && '\n' !in end.words, end.words)
        assertTrue(h.turnHeld(), "refused, its end unread: held")
        h.operator.delivered(h.operator.inbox.everything())
        assertFalse(h.turnHeld(), "its end read: let go")
    }

    @Test
    fun tellClaudeIsAnsweredOnlyInsideItsOwnLine() = runBlocking {
        val gate = CompletableDeferred<Unit>().also { it.complete(Unit) }
        val h = ready(gate)
        // A conversation Claude opened.
        assertFalse(h.say("""{"words":"Read the deck and tell me what you find.","new":true}""").error)
        h.idle()
        h.waitFor { it.kind == OperatorInbox.AI_REPLY }
        val open = h.ai.session!!.id
        val tools = AiClaudeTools(h.ai)
        val input = obj("""{"kind":"finding","words":"Three Ash is one too many here."}""")
        fun findings() = runBlocking { h.operator.inbox.everything().count { it.kind == OperatorInbox.AI_FINDING } }
        // Outside any line — a tool call from anywhere else, whatever the screen shows: refused, nothing sent.
        val none = tools.run(ClaudeToolsName, input)!!
        assertTrue(none.isError && "Only a conversation Claude opened" in none.content, none.content)
        // A line for another conversation: refused.
        val other = withContext(ClaudeLine("s-elsewhere")) { tools.run(ClaudeToolsName, input)!! }
        assertTrue(other.isError, other.content)
        assertEquals(0, findings())
        // Its own line: said.
        val own = withContext(ClaudeLine(open)) { tools.run(ClaudeToolsName, input)!! }
        assertFalse(own.isError, own.content)
        assertEquals(1, findings())
    }

    @Test
    fun realReadsAndWhatIsNotKnownAreTwoValues() = runBlocking {
        val h = TestHolders.make(scope)
        val reviews = h.ai.crews.reviews
        val tag = System.nanoTime()
        // Begun on this desk, nothing read outside: nothing for anyone.
        val here = "s-here-$tag"
        reviews.begunHere(here)
        assertEquals(emptyList(), reviews.outsideOf(here, CrewEntry.ROOT))
        assertEquals(emptySet(), reviews.unknownOf(here))
        assertEquals(emptyList(), reviews.forClaude(here))
        // No record (an older conversation): crew review reads nothing, as on 1.2.20; Claude reads it as not begun here.
        val old = "s-old-$tag"
        assertEquals(emptyList(), reviews.outsideOf(old, CrewEntry.ROOT))
        assertEquals(setOf(Unwatched.NOT_BEGUN_HERE), reviews.unknownOf(old))
        assertEquals(listOf(Unwatched.NOT_BEGUN_HERE.words), reviews.forClaude(old))
        // A record an older build wrote: its reads for every reader, the unknown for Claude beside them.
        val older = "s-older-$tag"
        File(h.ai.files.root, "crews/$older/outside.json").also { it.parentFile.mkdirs(); it.writeText("""{"root":["web: example.org"]}""") }
        assertEquals(listOf("web: example.org"), reviews.outsideOf(older, CrewEntry.ROOT))
        assertEquals(listOf("web: example.org", Unwatched.NOT_BEGUN_HERE.words), reviews.forClaude(older))
        // A record that cannot be read: tainted for every reader, and left as it is.
        val broken = "s-broken-$tag"
        val brokenFile = File(h.ai.files.root, "crews/$broken/outside.json").also { it.parentFile.mkdirs(); it.writeText("{not json") }
        assertEquals(listOf(Taint.UNREADABLE), reviews.outsideOf(broken, CrewEntry.ROOT))
        reviews.taint(broken, CrewEntry.ROOT, listOf("web: example.com"))
        reviews.arrived(broken)
        assertEquals("{not json", brokenFile.readText(), "never written over: a fresh map would forget what it held")
        // Start fresh carries each, as its own value.
        reviews.taint(here, CrewEntry.ROOT, listOf("web: example.com"))
        val next = "s-next-$tag"
        reviews.begunHere(next)
        reviews.carry(here, next)
        assertEquals(listOf("web: example.com"), reviews.outsideOf(next, CrewEntry.ROOT))
        assertEquals(emptySet(), reviews.unknownOf(next))
        val after = "s-after-$tag"
        reviews.begunHere(after)
        reviews.carry(old, after)
        assertEquals(emptyList(), reviews.outsideOf(after, CrewEntry.ROOT), "crew review: nothing was read")
        assertEquals(setOf(Unwatched.NOT_BEGUN_HERE), reviews.unknownOf(after), "Claude: the summary came from a conversation not begun here")
        // A conversation that arrives through sync, though begun here once: unknown to Claude, nothing to crew review.
        val synced = "s-synced-$tag"
        reviews.begunHere(synced)
        val seen = SeenTimes(File(Files.createTempDirectory("seen").toFile(), "seen.json")) { 0L }
        NeueSyncLocal(h, seen).apply("ai/sessions/$synced.json", """{"id":"$synced","turns":[]}""".encodeToByteArray())
        assertEquals(setOf(Unwatched.ARRIVED), reviews.unknownOf(synced))
        assertEquals(emptyList(), reviews.outsideOf(synced, CrewEntry.ROOT))
    }

    private companion object {
        const val ClaudeToolsName = "tell_claude"
    }
}
