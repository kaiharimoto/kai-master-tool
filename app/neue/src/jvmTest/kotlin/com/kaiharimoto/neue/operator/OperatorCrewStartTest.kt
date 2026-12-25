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
import com.kaiharimoto.mastertool.core.ai.crew.CrewLog
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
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
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import java.io.File
import java.util.UUID
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * desk_crew start reads its profile as kai's own Start reads the dialog (`CrewForm.read`): the study crew on kai's PC
 * (2026-12-08) was given Study with no deck, so its scope named nothing and every write — and reader_guide's outline — was
 * refused. Study is now the deck open in the builder, or refused in the dialog's words; and the root is told what it may change.
 */
class OperatorCrewStartTest {
    @BeforeTest
    fun clean() {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject
    private val conn = AiConnection("c-study", "anthropic", model = "scripted")

    /** A root that adds a line to the open deck's guide itself, then answers. */
    private class GuideWriter : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (request.system.startsWith("You check")) {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("{\"claims\": []}"), Usage(input = 10, output = 1)))
                return@flow
            }
            if (request.history.none { it.toolResults.isNotEmpty() }) {
                val call = Part.ToolUse("g1", "memory", JsonObject(mapOf(
                    "action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive("Game plan: lead with the engine."),
                )))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), Usage(input = 10, output = 10)))
            } else {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Wrote the guide."), Usage(input = 10, output = 10)))
            }
        }
    }

    private suspend fun ready(): NeueHolders {
        val h = TestHolders.make(scope)
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ALLOW, outward = TierPrefs.OFF))) }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to GuideWriter()
        return h
    }

    @Test
    fun aStudyCrewIsTheOpenDecksOrRefusedAndItsRootWritesThere() = runBlocking {
        val h = ready()
        val op = OperatorOperate(h)
        val start = """{"op":"start","brief":"Write a section of the guide.","preset":"study","minutes":25}"""
        // Nothing open in the builder: refused in the dialog's own words, nothing started.
        val none = op.run(OperatorTools.CREW, obj(start), "here 127.0.0.1")
        assertTrue(none.error && "Study this deck needs a saved deck open in the builder" in none.text, none.text)
        assertTrue(withContext(Dispatchers.Main) { h.ai.crews.working.isEmpty() })
        // A saved deck open: the crew may change it alone, said in the answer and in the root's brief.
        val deck = "deck-study-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Study deck", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        val started = op.run(OperatorTools.CREW, obj(start), "here 127.0.0.1")
        assertFalse(started.error, started.text)
        assertTrue("it may change the deck Study deck" in started.text, started.text)
        val id = Regex("""in conversation (\S+?);""").find(started.text)!!.groupValues[1]
        val profile = assertNotNull(h.ai.crews.profileOf(id))
        assertEquals(RunProfile.STUDY, profile.name)
        assertEquals(listOf("deck:$deck"), profile.scope)
        assertEquals(25, profile.budget.minutes)
        val brief = withContext(Dispatchers.Main) { h.ai.session!!.turns.first().text }
        assertTrue("It may change the deck Study deck" in brief && "your writes and your agents' are kept for the person's review" in brief, brief)
        // Its root writes the guide itself: inside its scope, no worker needed.
        withTimeout(30_000) { while (h.ai.crews.budgeted(id) != null || h.ai.running) delay(50) }
        val guide = h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deck)).orEmpty()
        assertTrue("lead with the engine" in guide, guide)
    }

    /** A campaign has a unit at work nearly always, in no view: a crew starts beside it, and Claude speaks. Another crew is waited for (B812). */
    @Test
    fun aCrewStartsBesideACampaign() = runBlocking {
        val h = ready()
        val op = OperatorOperate(h)
        suspend fun works(id: String) = h.ai.crews.begin(id, RunProfile.preset(RunProfile.FREE_HAND)).also { crew ->
            val begun = CompletableDeferred<Unit>()
            crew.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "Look", null, "api:x") { begun.complete(Unit); awaitCancellation() }
            withTimeout(5_000) { begun.await() }
        }
        val unit = "swarm-c1-u1-" + UUID.randomUUID()
        works(unit)
        val start = """{"op":"start","brief":"Look at the deck.","preset":"look-only","minutes":25}"""
        val beside = op.run(OperatorTools.CREW, obj(start), "here 127.0.0.1")
        assertFalse(beside.error, beside.text)
        withTimeout(30_000) { while (h.ai.running) delay(50) }
        val other = "s-" + UUID.randomUUID()
        works(other)
        val refused = op.run(OperatorTools.CREW, obj(start), "here 127.0.0.1")
        assertTrue(refused.error && "a crew is working (s-" in refused.text, refused.text)
        h.ai.crews.stop(other)
        withTimeout(5_000) { while (other in h.ai.crews.working) delay(20) }
        val said = op.run(OperatorTools.AI_SAY, obj("""{"words":"What is the deck?","new":true}"""), "here 127.0.0.1")
        assertFalse("a crew is working" in said.text, said.text)
        // Left at work, it wrote once a minute into the tests' folder, and what another test saw change was not its own.
        h.ai.crews.stop(unit)
        withTimeout(5_000) { while (unit in h.ai.crews.working) delay(20) }
    }

    @Test
    fun aCrewIsTakenUpAgainByWhereItsTasksBeganAndOnlyWhileAiIsOn() = runBlocking {
        val h = ready()
        val op = OperatorOperate(h)
        val shell = AiConnection("c-shell", "codex", model = "scripted")
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn, shell))) } }
        // Neither the panel nor a route uses the one with a shell now; a task of one crew began on it.
        fun crew(lane: String): String {
            val id = "crew-" + UUID.randomUUID().toString().take(8)
            val folder = File(h.ai.files.root, "${CrewLog.FOLDER}/$id").apply { mkdirs() }
            val spawned = CrewEntry(1, 1L, "t1", CrewEntry.ROOT, CrewEntry.SPAWNED, "Look", role = "scout", lane = lane)
            File(folder, CrewLog.file(1L)).writeText(CrewLog.line(spawned) + "\n")
            return id
        }
        val (its, plain) = crew("scout:${shell.id}") to crew("scout:${conn.id}")
        assertEquals(listOf("codex"), h.ai.crews.providersBegunOn(its))
        suspend fun asked(what: String, id: String) = op.run(OperatorTools.CREW, obj("""{"op":"$what","conversation":"$id","task":"t1"}"""), "here 127.0.0.1")
        val opened = asked("open", its)
        assertTrue(opened.error && "Codex" in opened.text, opened.text)
        assertFalse(h.ai.crews.has(its))
        // Open in the app already, by the person's own hand: its task is refused all the same.
        h.ai.crews.of(its)
        val resumed = asked("resume", its)
        assertTrue(resumed.error && "Codex" in resumed.text, resumed.text)
        val other = asked("open", plain)
        assertFalse(other.error, other.text)
        assertFalse("Codex" in asked("resume", plain).text)
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) } }
        listOf("open", "resume").forEach { assertEquals("Ai is off in this app.", asked(it, plain).text) }
        assertEquals("Ai is off in this app.", op.run(OperatorTools.CREW, obj("""{"op":"start","brief":"Look"}"""), "here 127.0.0.1").text)
        assertFalse(asked("stop", plain).error)
    }

    @Test
    fun whatAProfileMayChangeIsSaidInWords() {
        assertEquals("nothing: it reads only", RunProfile.preset(RunProfile.STUDY).mayChange())
        assertEquals("nothing: it reads only", RunProfile.preset(RunProfile.LOOK_ONLY).mayChange())
        assertEquals("anything its tiers allow", RunProfile.preset(RunProfile.FREE_HAND).mayChange())
        assertEquals("the deck Ash", RunProfile.preset(RunProfile.STUDY, deck = "d1").mayChange { if (it == "d1") "Ash" else null })
        assertEquals("deck:d2", RunProfile.preset(RunProfile.STUDY, deck = "d2").mayChange())
    }
}
