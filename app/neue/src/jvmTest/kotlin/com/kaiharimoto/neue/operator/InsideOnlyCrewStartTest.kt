package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.Taint
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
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
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import java.io.File
import java.util.Collections
import java.util.UUID
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * IMPROVEMENTS #74 (crew 1054d497, 2026-12-08): a worker told to use no web wrote kai's dictated notes, and the write waited
 * for kai's Keep as outside-sourced — the provider's own search had been offered on its connection, and the root looked
 * rulings up against the brief. Started with nothing from outside the app, neither the root nor an agent is offered an
 * outside tool or the provider's search, a call to one is refused, and nothing is tainted; the switch is held in code,
 * whatever the brief says.
 */
class InsideOnlyCrewStartTest {
    @BeforeTest
    fun clean() {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject
    private val conn = AiConnection("c-inside", "anthropic", model = "scripted")

    private fun call(id: String, name: String, vararg args: Pair<String, Any>) = BackendEvent.Finished(
        StopReason.TOOL_USE,
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse(id, name, JsonObject(args.associate { (k, v) -> k to if (v is Int) JsonPrimitive(v) else JsonPrimitive(v.toString()) })))),
        Usage(input = 10, output = 10),
    )

    /**
     * A root that asks a rulings site (with [reach]; else reads a card, so no test goes to the network), starts a scout and
     * waits for it, then answers: what it was offered and answered kept.
     */
    private class Root(private val outer: InsideOnlyCrewStartTest, val reach: Boolean, val seen: MutableList<TurnRequest>, val answers: MutableList<String>) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (request.system.startsWith("You check")) {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("{\"claims\": []}"), Usage(input = 10, output = 1)))
                return@flow
            }
            seen += request
            val got = request.history.flatMap { it.toolResults }
            when (got.size) {
                0 -> emit(if (reach) outer.call("r1", "rulings", "card" to "Ash Blossom & Joyous Spring") else outer.call("r1", "card_info", "cards" to "Ash Blossom & Joyous Spring"))
                1 -> emit(outer.call("r2", "agent_spawn", "role" to "scout", "brief" to "Read the deck's cards."))
                2 -> emit(outer.call("r3", "agent_wait", "seconds" to 30))
                else -> {
                    got.forEach { answers += it.content }
                    emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."), Usage(input = 10, output = 10)))
                }
            }
        }
    }

    /** A scout that tries the web (with [reach]), then reports. */
    private class Scout(private val outer: InsideOnlyCrewStartTest, val reach: Boolean, val seen: MutableList<TurnRequest>, val answers: MutableList<String>, val ran: String?) : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            seen += request
            ran?.let { emit(BackendEvent.ToolSeen(it, "a made-up query")) }
            val got = request.history.flatMap { it.toolResults }
            if (got.isEmpty() && reach) {
                emit(outer.call("s1", "web_search", "query" to "Labrynth tops"))
            } else {
                got.forEach { answers += it.content }
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Report: the deck reads as written."), Usage(input = 10, output = 10)))
            }
        }
    }

    private class Run(val h: NeueHolders, val id: String, val text: String, val root: List<TurnRequest>, val rootAnswers: List<String>, val scout: List<TurnRequest>, val scoutAnswers: List<String>)

    /** A crew started through desk_crew as Claude starts one, under a person who lets the outside in without asking. */
    private suspend fun started(start: String, reach: Boolean = true, conn: AiConnection = this.conn, ran: String? = null): Run {
        val h = TestHolders.make(scope)
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ALLOW, outward = TierPrefs.ALLOW))) }
        }
        val rootSeen = Collections.synchronizedList(mutableListOf<TurnRequest>())
        val rootAnswers = Collections.synchronizedList(mutableListOf<String>())
        val scoutSeen = Collections.synchronizedList(mutableListOf<TurnRequest>())
        val scoutAnswers = Collections.synchronizedList(mutableListOf<String>())
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Root(this, reach, rootSeen, rootAnswers)
        h.ai.agentBackends = { Scout(this, reach, scoutSeen, scoutAnswers, ran) }
        val deck = "deck-inside-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Inside deck", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        val r = OperatorOperate(h).run(OperatorTools.CREW, obj(start), "here 127.0.0.1")
        assertFalse(r.error, r.text)
        val id = Regex("""in conversation (\S+?);""").find(r.text)!!.groupValues[1]
        withTimeout(60_000) { while (rootAnswers.isEmpty() || h.ai.running) delay(50) }
        return Run(h, id, r.text, rootSeen.toList(), rootAnswers.toList(), scoutSeen.toList(), scoutAnswers.toList())
    }

    private val outside = listOf("web_search", "web_fetch", "rulings", "archetype_guide", "ygopro_tournament_decks", "course_open", "replay_library")
    private fun names(r: TurnRequest) = r.tools.map { it.name.removePrefix("mcp__neue__") }.toSet()

    @Test
    fun aCrewStartedInsideOnlyReachesNothingOutsideAndIsNeverTainted() = runBlocking {
        val run = started("""{"op":"start","brief":"Write my dictated notes into the playbook.","preset":"study","minutes":25,"inside_only":true}""")
        assertTrue("It reads nothing from outside the app." in run.text, run.text)
        val profile = assertNotNull(run.h.ai.crews.profileOf(run.id))
        assertTrue(profile.insideOnly)
        assertEquals(TierPrefs.OFF, profile.tiers.outward)
        val brief = withContext(Dispatchers.Main) { run.h.ai.session!!.turns.first().text }
        assertTrue("It reads nothing from outside the app" in brief, brief)
        // The root: no outside tool and no provider search offered; its rulings call refused by the host.
        val root = run.root.first()
        assertFalse(root.serverWeb)
        assertTrue(outside.none { it in names(root) }, names(root).toString())
        assertTrue("card_info" in names(root) && "agent_spawn" in names(root))
        assertEquals(RunProfile.INSIDE_ONLY_REFUSAL, run.rootAnswers.first())
        // The scout: the same, its web search not one of its tools here.
        val scout = run.scout.first()
        assertFalse(scout.serverWeb)
        assertTrue(outside.none { it in names(scout) }, names(scout).toString())
        assertTrue(run.scoutAnswers.single().startsWith("web_search is not one of"), run.scoutAnswers.toString())
        // Nothing from outside, so nothing tainted: what it writes is reviewed as an inside write.
        assertTrue(run.h.ai.crews.reviews.outsideOf(run.id, CrewEntry.ROOT).isEmpty())
        assertTrue(run.h.ai.crews.reviews.outsideOf(run.id, "t1").isEmpty(), run.h.ai.crews.reviews.outsideOf(run.id, "t1").toString())
    }

    @Test
    fun withoutItACrewReachesOutAsItsPresetAllowsAndIsTaintedForIt() = runBlocking {
        // Nothing is called outside here: what each was offered is the point, and the network is no test's.
        val run = started("""{"op":"start","brief":"Find what beats the deck.","preset":"free-hand","minutes":25}""", reach = false)
        assertFalse("It reads nothing from outside" in run.text, run.text)
        assertTrue(run.root.first().serverWeb)
        assertTrue("rulings" in names(run.root.first()))
        assertTrue(run.scout.first().serverWeb)
        assertTrue(run.h.ai.crews.reviews.outsideOf(run.id, "t1").any { Taint.PROVIDER_WEB in it }, run.h.ai.crews.reviews.outsideOf(run.id, "t1").toString())
    }

    /** Marked from its start only where the provider's own web is in its hands: a connection with none reads what it is given. */
    @Test
    fun anAgentWhoseProviderHasNoWebIsNotMarkedForOne() = runBlocking {
        val run = started("""{"op":"start","brief":"Find what beats the deck.","preset":"free-hand","minutes":25}""", reach = false, conn = AiConnection("c-inside", "custom", model = "scripted", baseUrl = "http://127.0.0.1:9/v1"))
        assertFalse(run.scout.first().serverWeb)
        assertTrue("web_search" in names(run.scout.first()), "the app's own web stays, and marks what it reads")
        assertTrue(run.h.ai.crews.reviews.outsideOf(run.id, "t1").isEmpty(), run.h.ai.crews.reviews.outsideOf(run.id, "t1").toString())
    }

    /** A model that searches by itself says nothing of it: the root on it and its agents are marked from their start. */
    @Test
    fun aModelThatSearchesByItselfMarksTheRootAndItsAgents() = runBlocking {
        val run = started("""{"op":"start","brief":"Find what beats the deck.","preset":"look-only","minutes":25}""", reach = false, conn = AiConnection("c-inside", "custom", model = "made-up/compound", baseUrl = "http://127.0.0.1:9/v1"))
        for (task in listOf(CrewEntry.ROOT, "t1")) assertTrue(Taint.PROVIDER_WEB in run.h.ai.crews.reviews.outsideOf(run.id, task), task)
    }

    /** A tool the provider ran on its own side marks the agent that ran it, whatever it was given. */
    @Test
    fun aToolTheProviderRanMarksTheAgentThatRanIt() = runBlocking {
        val run = started("""{"op":"start","brief":"Find what beats the deck.","preset":"look-only","minutes":25}""", reach = false, conn = AiConnection("c-inside", "custom", model = "scripted", baseUrl = "http://127.0.0.1:9/v1"), ran = "WebSearch")
        assertTrue(run.h.ai.crews.reviews.outsideOf(run.id, "t1").any { "WebSearch" in it }, run.h.ai.crews.reviews.outsideOf(run.id, "t1").toString())
    }

    @Test
    fun lookOnlyHasNoProviderSearchForItsOutwardTierIsOff() = runBlocking {
        // "Reads the app and nothing else": its agents were handed the provider's own search whenever the person allowed it.
        val run = started("""{"op":"start","brief":"Read the deck.","preset":"look-only","minutes":25}""")
        assertFalse(run.root.first().serverWeb)
        assertTrue("rulings" !in names(run.root.first()) && "web_search" !in names(run.root.first()))
        assertFalse(run.scout.first().serverWeb)
        assertTrue(run.h.ai.crews.reviews.outsideOf(run.id, "t1").isEmpty(), run.h.ai.crews.reviews.outsideOf(run.id, "t1").toString())
    }
}
