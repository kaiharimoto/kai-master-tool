package com.kaiharimoto.neue

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonArray
import kotlinx.coroutines.withTimeout
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The review of 7e31419e (3): a worker claims deck A's guide; its write waits in the tray; the person opens deck B and says
 * yes — the write lands in A's guide, never B's, and the review keeps it on A.
 */
class WorkerPinnedTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private suspend fun NeueHolders.tool(name: String, vararg args: Pair<String, Any>): Part.ToolResult =
        ai.host.run(Part.ToolUse("t-" + name, name, JsonObject(args.associate { (k, v) -> k to json(v) })))

    private fun json(v: Any): JsonElement = when (v) {
        is String -> JsonPrimitive(v)
        is Number -> JsonPrimitive(v)
        is Boolean -> JsonPrimitive(v)
        is List<*> -> JsonArray(v.map { json(it!!) })
        else -> error("no JSON for $v")
    }

    private class Writer : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (request.history.none { t -> t.toolResults.isNotEmpty() }) {
                val call = Part.ToolUse("m1", "memory", JsonObject(mapOf(
                    "action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive("Game plan: lead with the engine."),
                )))
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), Usage(input = 10, output = 10)))
            } else {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("**Wrote** — the guide."), Usage(input = 10, output = 10)))
            }
        }
    }

    @Test
    fun aWriteWaitingInTheTrayLandsOnTheDeckItClaimed() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-pin", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ASK))) }
        h.ai.agentBackends = { Writer() }
        val run = UUID.randomUUID().toString().take(8)
        val deckA = "deck-a-$run"
        val deckB = "deck-b-$run"
        h.deps.deckRepository.save(deckA, "Deck A", Deck(emptyList(), emptyList(), emptyList()))
        h.deps.deckRepository.save(deckB, "Deck B", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deckA)
        withTimeout(5_000) { while (h.builder.deckId != deckA) delay(10) }
        h.ai.session = AiSession("s-pin-$run", turns = listOf(ChatTurn.user("Tidy the guide")))
        h.ai.crews.begin("s-pin-$run", RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), asks = RunProfile.WAIT))
        // The person: while the write waits, opens deck B, then says yes.
        var asked = 0
        val person = scope.launch {
            while (true) {
                h.ai.crews.tray.toList().forEach { r ->
                    asked++
                    h.builder.load(deckB)
                    withTimeout(5_000) { while (h.builder.deckId != deckB) delay(10) }
                    r.reply(true)
                }
                delay(20)
            }
        }
        val spawned = h.tool("agent_spawn", "role" to "worker", "brief" to "tidy", "claims" to listOf("write guide:$deckA"))
        assertTrue(!spawned.isError, spawned.content)
        val joined = h.tool("agent_wait", "seconds" to 60)
        person.cancel()
        assertTrue(!joined.isError, joined.content)
        assertEquals(1, asked, "the write waited in the tray, and the deck changed under it")
        assertEquals(deckB, h.builder.deckId)
        val a = h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckA)).orEmpty()
        val b = h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deckB)).orEmpty()
        assertTrue("lead with the engine" in a, "written to A: $a")
        assertTrue("lead with the engine" !in b, "never to B: $b")
        assertEquals(listOf("guide:$deckA"), h.ai.crews.reviews.of("s-pin-$run").map { it.resource })
    }
}
