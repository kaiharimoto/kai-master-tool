package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.ai.crew.CrewRun
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The review of 7e31419e (4): an agent's numbers are judged on its own transcript. Its own `hand_odds` answer proves its
 * guide number; a number only in the panel's conversation proves nothing for it.
 */
class AgentEvidenceTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val entry = "Odds: Ash Blossom is in the opening hand 33.76% of the time."

    private fun odds(id: String) = listOf(
        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse(id, "hand_odds", JsonObject(mapOf("copies" to JsonPrimitive(3)))))),
        ChatTurn(Role.USER, listOf(Part.ToolResult(id, "hand_odds", "At least one in five cards: 33.76%"))),
    )

    private suspend fun write(h: NeueHolders, run: CrewRun) = withContext(run) {
        h.ai.host.run(Part.ToolUse("w", "memory", JsonObject(mapOf(
            "action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive(entry),
        ))))
    }

    @Test
    fun anAgentsOwnComputationProvesItsNumberAndThePanelsNever() = runBlocking {
        val h = TestHolders.make(scope)
        // The data folder outlives a run: a deck of this run's own.
        val deck = "deck-e-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Deck E", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        // The panel computed it; the agent did not.
        h.ai.session = AiSession("s-ev", turns = listOf(ChatTurn.user("go")) + odds("p1"))
        val blind = CrewRun("s-ev", "t1", Roles.SCOUT.copy(tools = Roles.SCOUT.tools + "memory", looksOnly = true), AiSession.MODE_CHAT, evidence = { listOf(ChatTurn.user("brief")) })
        val refused = write(h, blind)
        assertTrue(refused.isError, refused.content)
        assertFalse("33.76" in h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deck)).orEmpty())
        // The agent computed it itself.
        h.ai.session = AiSession("s-ev", turns = listOf(ChatTurn.user("go")))
        val own = CrewRun("s-ev", "t1", Roles.SCOUT.copy(tools = Roles.SCOUT.tools + "memory", looksOnly = true), AiSession.MODE_CHAT, evidence = { listOf(ChatTurn.user("brief")) + odds("a1") })
        val proved = write(h, own)
        assertFalse(proved.isError, proved.content)
        assertTrue("33.76" in h.ai.files.read(AiMemory.path(MemoryKind.GUIDE, deck)).orEmpty())
    }
}
