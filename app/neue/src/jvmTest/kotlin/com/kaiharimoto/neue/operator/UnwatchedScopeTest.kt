package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Schedule
import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.ai.swarm.Campaign
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignEntry
import com.kaiharimoto.mastertool.core.ai.swarm.CampaignKinds
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.ClaudeLine
import com.kaiharimoto.neue.ai.crew.CrewRun
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.util.UUID
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The review of G2, C, as decided ((b), 2026-12-08): what this desk does not know of a conversation's start ([Unwatched]) is
 * Claude's alone to weigh — the envelope of Ai's messages, a turn's hold, the operator's Keep — while crew review and Heavy
 * Swarm read real outside reads only, as on 1.2.20. Every conversation the app makes here is marked so before anything in it
 * can spawn.
 */
class UnwatchedScopeTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject

    @BeforeTest
    fun clean() {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
    }

    /** A model that answers at once; as an agent, it notes what the desk knows of its crew's conversation at its first turn. */
    private class Answers(private val words: String, private val seen: MutableList<Set<Unwatched>>? = null, private val h: NeueHolders? = null) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            val crew = currentCoroutineContext()[CrewRun]?.crew
            if (crew != null && seen != null && h != null) seen += h.ai.crews.reviews.unknownOf(crew)
            val text = if (request.system.startsWith("You check")) "{\"claims\": []}" else words
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(text), usage = Usage(input = 100, output = 10)))
        }
    }

    /** An agent that adds a line of prose to the open deck's guide, then says so. */
    private class Writer : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (request.history.none { t -> t.toolResults.isNotEmpty() }) {
                val call = Part.ToolUse("m1", "memory", JsonObject(mapOf(
                    "action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive("Game plan: lead with the engine."),
                )))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), Usage(input = 10, output = 10)))
            } else {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Wrote the guide."), Usage(input = 10, output = 10)))
            }
        }
    }

    private val conn = AiConnection("c-unw", "anthropic", model = "scripted")

    /**
     * Writes allowed; reaching outside off, so no agent is offered the provider's own web search (which taints it from its
     * start, a real read): every taint seen here is what the test made.
     */
    private suspend fun ready(answer: String = "Ash stops the search at its first step."): NeueHolders {
        val h = TestHolders.make(scope)
        withContext(Dispatchers.Main) {
            h.neue.update {
                it.copy(
                    ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id, heavySwarm = true, tiers = it.ai.tiers.copy(write = TierPrefs.ALLOW, outward = TierPrefs.OFF)),
                    operator = it.operator.copy(on = true),
                )
            }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Answers(answer)
        return h
    }

    private suspend fun NeueHolders.idle() = withTimeout(20_000) { while (ai.running) delay(20) }
    private suspend fun NeueHolders.say(input: String) = OperatorOperate(this).run(OperatorTools.AI_SAY, obj(input), "here 127.0.0.1")
    private suspend fun NeueHolders.tool(name: String, input: JsonObject): Part.ToolResult = ai.host.run(Part.ToolUse("t-$name-" + System.nanoTime(), name, input))

    @Test
    fun everyConversationMadeHereIsMarkedBeforeAnythingInItCanSpawn() = runBlocking {
        val h = ready()
        val reviews = h.ai.crews.reviews
        // The panel's New (AiState.begin, under every new conversation): marked in the same moment it is made.
        withContext(Dispatchers.Main) {
            h.ai.newChat()
            assertEquals(emptySet(), reviews.unknownOf(h.ai.session!!.id), "a new conversation, before anything is written off the frame thread")
        }
        // startCrew (the Start dialog, the phone, desk_crew): its new conversation, marked before the root says a word.
        val started = withContext(Dispatchers.Main) {
            val id = h.ai.startCrew("Look at the deck.", RunProfile.preset(RunProfile.FREE_HAND))
            assertNotNull(id)
            assertEquals(emptySet(), reviews.unknownOf(id), "before its root can spawn")
            id
        }
        h.idle()
        assertEquals(emptySet(), reviews.unknownOf(started))
        // A schedule: its agent, at its first turn, already sees the mark.
        val seen = CopyOnWriteArrayList<Set<Unwatched>>()
        h.ai.agentBackends = { Answers("Checked.", seen, h) }
        val tag = UUID.randomUUID().toString().take(8)
        val schedules = h.ai.crews.schedules
        schedules.add(Schedule(id = "sch-$tag", brief = "Check the guide.", profile = RunProfile.preset(RunProfile.FREE_HAND), everyMinutes = 60, desk = schedules.desk))
        schedules.tick(System.currentTimeMillis() + 1_000)
        withTimeout(20_000) { while (seen.isEmpty()) delay(20) }
        assertEquals(emptySet(), seen.first(), "a scheduled crew's first agent")
        // A Heavy Swarm unit: made by code here, marked before its spawn; its draft carries real reads only (decision (b), 3).
        seen.clear()
        val deck = "deck-unw-$tag"
        val c = Campaign(id = "c-$tag", name = "Test", deck = deck, made = 1, desk = h.swarm.campaigns.deskId).sanitised()
        h.swarm.campaigns.save(c)
        h.swarm.campaigns.append(c.id) { n -> CampaignEntry(n, 1, CampaignKinds.MADE) }
        var atSpawn: Set<Unwatched>? = null
        var unitCrew = ""
        h.swarm.runUnit(c.id, deck, "u-$tag", "Study a line.", conn, null, began = { crew, _ -> unitCrew = crew; atSpawn = reviews.unknownOf(crew) })
        assertTrue(unitCrew.isNotEmpty(), "the unit spawned")
        assertEquals(emptySet(), atSpawn, "the unit's conversation, the moment its agent was spawned")
        assertEquals(emptySet(), seen.firstOrNull() ?: emptySet<Unwatched>(), "and at its agent's first turn")
        val draft = h.swarm.draft(c.id, "u-$tag")
        assertNotNull(draft)
        assertFalse(draft.outsideSourced, "no read from outside: never outside-sourced (${draft.outside})")
        assertEquals(emptyList(), reviews.outsideOf(unitCrew, CrewEntry.ROOT))
    }

    @Test
    fun aCrewInAConversationFromBeforeThisBuildSettlesAsOn1220ButClaudeKeepsNothingUnverified() = runBlocking {
        val h = ready()
        h.ai.agentBackends = { Writer() }
        val run = UUID.randomUUID().toString().take(8)
        val deck = "deck-old-$run"
        h.deps.deckRepository.save(deck, "Old deck", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        // A conversation begun before this build: no mark in its record, none in memory.
        val old = "s-old-$run"
        h.ai.session = AiSession(old, connection = conn.id, turns = listOf(ChatTurn.user("Tidy the guide")))
        h.ai.crews.begin(old, RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30)))
        val spawned = h.tool("agent_spawn", JsonObject(mapOf("role" to JsonPrimitive("worker"), "brief" to JsonPrimitive("tidy"), "claims" to JsonArray(listOf(JsonPrimitive("write guide:$deck"))))))
        assertFalse(spawned.isError, spawned.content)
        val joined = h.tool("agent_wait", JsonObject(mapOf("seconds" to JsonPrimitive(60))))
        assertFalse(joined.isError, joined.content)
        val reviews = h.ai.crews.reviews
        val w = reviews.of(old).single()
        // Crew review reads real reads alone: nothing was read outside, so nothing is tainted — as on 1.2.20.
        assertEquals(emptyList(), w.outside)
        assertFalse(w.tainted)
        assertTrue(w.pending)
        // Claude at the desk weighs what this desk does not know: an unverified write there is kai's own Keep.
        assertEquals(setOf(Unwatched.NOT_BEGUN_HERE), reviews.unknownOf(old))
        val keep = OperatorOperate(h).run(OperatorTools.CREW, obj("""{"op":"keep","conversation":"$old","n":${w.n}}"""), "here 127.0.0.1")
        assertTrue(keep.error && Unwatched.NOT_BEGUN_HERE.words in keep.text, keep.text)
        assertTrue(reviews.of(old).single().pending, "Claude kept nothing")
        // The conversation's next run settles it as kept, as 1.2.20 did.
        reviews.settle(old)
        assertEquals(CrewWrite.KEPT, reviews.of(old).single().state)
    }

    @Test
    fun claudesHoldWeighsAnOldOrSyncedConversation() = runBlocking {
        val h = ready()
        val reviews = h.ai.crews.reviews
        // A thread Claude opened in a conversation begun here: its answer, read, holds the lighter way — changes open.
        assertFalse(h.say("""{"words":"What does Ash stop first?","new":true}""").error)
        h.idle()
        val fresh = withTimeout(10_000) { var r = h.operator.inbox.everything().firstOrNull { it.kind == OperatorInbox.AI_REPLY }; while (r == null) { delay(20); r = h.operator.inbox.everything().firstOrNull { it.kind == OperatorInbox.AI_REPLY } }; r }
        assertEquals(emptyList(), fresh.taint)
        h.operator.delivered(h.operator.inbox.everything())
        assertNull(h.operator.lockRefusal(OperatorLock.Reach.CHANGING), "begun here, read: changes open")
        // The same thread in a conversation begun before this build: its answer carries the unknown, and holds in full.
        val old = "s-old-hold-" + System.nanoTime()
        withContext(Dispatchers.Main) {
            h.ai.session = AiSession(old, connection = conn.id, turns = listOf(ChatTurn.user(OperatorWords.led("Teach me Ash.")).copy(by = OperatorWords.BY)))
        }
        assertFalse(h.say("""{"words":"And the second step?"}""").error)
        h.idle()
        val reply = withTimeout(10_000) {
            var r = h.operator.inbox.everything().firstOrNull { it.kind == OperatorInbox.AI_REPLY && it.source == old }
            while (r == null) { delay(20); r = h.operator.inbox.everything().firstOrNull { it.kind == OperatorInbox.AI_REPLY && it.source == old } }
            r
        }
        assertEquals(listOf(Unwatched.NOT_BEGUN_HERE.words), reply.taint)
        assertFalse(OperatorLock.light(reply))
        h.operator.delivered(h.operator.inbox.everything())
        // Read, it opens as every message does (kai, 2026-12-08); the unknown still weighs on Claude's Keep (OperatorKeep).
        assertNull(h.operator.lockRefusal(OperatorLock.Reach.CHANGING), "read: the hold ends at the read")
        // A conversation that arrived from another device: Ai's word from it carries that, for Claude.
        val synced = "s-synced-hold-" + System.nanoTime()
        reviews.begunHere(synced)
        reviews.arrived(synced)
        withContext(Dispatchers.Main) {
            h.ai.session = AiSession(synced, connection = conn.id, turns = listOf(ChatTurn.user(OperatorWords.led("Study Ash.")).copy(by = OperatorWords.BY)))
        }
        val told = withContext(ClaudeLine(synced)) {
            h.ai.host.run(Part.ToolUse("tell-" + System.nanoTime(), "tell_claude", JsonObject(mapOf("kind" to JsonPrimitive("finding"), "words" to JsonPrimitive("Ash is the key.")))))
        }
        assertFalse(told.isError, told.content)
        val m = h.operator.inbox.everything().last { it.kind == OperatorInbox.AI_FINDING && it.source == synced }
        assertEquals(listOf(Unwatched.ARRIVED.words), m.taint)
        // And crew review never sees either: real reads only.
        assertEquals(emptyList(), reviews.outsideOf(old, CrewEntry.ROOT))
        assertEquals(emptyList(), reviews.outsideOf(synced, CrewEntry.ROOT))
    }
}
