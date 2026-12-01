package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.crew.CrewHistory
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.duel.match.CueResult
import com.kaiharimoto.mastertool.core.duel.match.MatchPlayer
import com.kaiharimoto.mastertool.core.sync.InboundPath
import com.kaiharimoto.neue.ai.crew.CrewSeat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** O.5c: Ai vs Ai seats as `match-seat` tasks of their match's crew — the same isolation, nothing kept beyond the device. */
class CrewSeatTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** A seat that keeps every cue's words and the tools it was handed, and answers with its own seat's tool. */
    private class Heard(val name: String) : MatchPlayer {
        val words = mutableListOf<String>()
        val tools = mutableListOf<ToolRunner>()
        override suspend fun cue(text: String, tools: ToolRunner): CueResult {
            words += text
            this.tools += tools
            tools.run(Part.ToolUse("t", "duel_state", JsonObject(emptyMap())))
            return CueResult(tokens = 10)
        }
    }

    @Test
    fun eachSeatHearsOnlyItsOwnCueAndToolsAsATaskOfItsMatchsCrew() = runBlocking {
        val h = TestHolders.make(scope)
        val crew = CrewSeat.crewOf(UUID.randomUUID().toString())
        val a = Heard("a")
        val b = Heard("b")
        val calls = mutableListOf<Pair<Int, String>>()
        fun runner(seat: Int) = ToolRunner { c -> calls += seat to c.name; Part.ToolResult(c.id, c.name, "seat $seat's table") }
        val seats = listOf(CrewSeat(a, h.ai.crews, crew, 0), CrewSeat(b, h.ai.crews, crew, 1))
        seats[0].cue("Your move, seat 1 (its hand: Ash)", runner(0))
        seats[1].cue("Your move, seat 2 (its hand: Maxx)", runner(1))
        seats[0].cue("Again, seat 1", runner(0))
        // Each player heard its own words alone, and called only its own seat's tools.
        assertEquals(listOf("Your move, seat 1 (its hand: Ash)", "Again, seat 1"), a.words)
        assertEquals(listOf("Your move, seat 2 (its hand: Maxx)"), b.words)
        assertTrue(a.words.none { "Maxx" in it } && b.words.none { "Ash" in it })
        assertEquals(listOf(0 to "duel_state", 1 to "duel_state", 0 to "duel_state"), calls)
        // Run as the app's own tasks of the match's crew: the seat's role, no tools of the crew's, no profile's scope.
        val tasks = h.ai.crews.of(crew).snapshot().tasks
        assertEquals(3, tasks.size)
        assertTrue(tasks.all { it.role == Roles.SEAT.name && it.state == TaskState.DONE }, "$tasks")
        assertTrue(Roles.SEAT.tools.isEmpty())
        assertNull(h.ai.crews.profileOf(crew))
        // A match's crew is never history to sync.
        assertNull(CrewHistory.of(crew, "r1", h.ai.crews.of(crew).snapshot(), System.currentTimeMillis()))
    }

    /** A seat's conversation stays on the device and is never recalled: its reasoning about its hidden hand is its own. */
    @Test
    fun aSeatsConversationNeitherSyncsNorIsRecalled() = runBlocking {
        assertTrue(InboundPath.aiPrivate("sessions/${AiSession.SEAT_PREFIX}abc.json"))
        assertNull(InboundPath.safe("ai/sessions/${AiSession.SEAT_PREFIX}abc.json"))
        assertFalse(InboundPath.aiPrivate("sessions/abc.json"), "a person's conversation still syncs")
        val h = TestHolders.make(scope)
        val word = "zorblax" + UUID.randomUUID().toString().take(6)
        h.ai.files.saveSession(AiSession(AiSession.SEAT_PREFIX + UUID.randomUUID(), mode = AiSession.MODE_MATCH, turns = listOf(ChatTurn.assistant("I hold $word in my hand"))))
        h.ai.session = AiSession("s-" + UUID.randomUUID(), turns = listOf(ChatTurn.user("hi")))
        val r = h.ai.host.run(Part.ToolUse("r", "recall", kotlinx.serialization.json.buildJsonObject {
            put("query", kotlinx.serialization.json.JsonPrimitive(word))
            put("scope", kotlinx.serialization.json.JsonPrimitive("all"))
        }))
        assertFalse(word in r.content && "hand" in r.content, r.content)
    }

    /**
     * The review of slice d: a seat's conversation kept before `seat-` ids, under a plain id, is held back from sync by its
     * mode; a person's conversation still goes.
     */
    @Test
    fun anOldSeatsConversationIsNotInTheOutgoingSetAndAPersonsIs() = runBlocking {
        val h = TestHolders.make(scope)
        val seat = UUID.randomUUID().toString()
        val person = UUID.randomUUID().toString()
        h.ai.files.saveSession(AiSession(seat, mode = AiSession.MODE_MATCH, turns = listOf(ChatTurn.assistant("I hold Ash"))))
        h.ai.files.saveSession(AiSession(person, turns = listOf(ChatTurn.user("Build me Branded"))))
        val dir = java.nio.file.Files.createTempDirectory("seen").toFile()
        val out = com.kaiharimoto.neue.sync.NeueSyncLocal(h, com.kaiharimoto.neue.sync.SeenTimes(java.io.File(dir, "seen.json")) { 0L }).snapshot()
        assertFalse(out.keys.any { seat in it }, "the seat's conversation stays here: ${out.keys.filter { "sessions/" in it }}")
        assertTrue(out.keys.any { person in it }, "a person's conversation goes")
        assertTrue(AiSession.isSeatText("""{"id":"x","mode" : "ai-vs-ai"}"""))
        assertFalse(AiSession.isSeatText("""{"id":"x","mode":"chat","turns":[{"text":"ai-vs-ai"}]}"""))
    }
}
