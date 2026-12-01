package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Phase W, W.1b on the real app: the brain read through Ai's tools, its states the stores', never the model's word. */
class BrainToolsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private suspend fun NeueHolders.tool(name: String, input: Map<String, Any>): Part.ToolResult =
        ai.host.run(
            Part.ToolUse(
                "t-" + UUID.randomUUID(), name,
                JsonObject(input.mapValues { (_, v) -> if (v is List<*>) JsonArray(v.map { JsonPrimitive(it.toString()) }) else JsonPrimitive(v.toString()) }),
            ),
        )

    @Test
    fun theBrainSaysWhatIsCheckedAndWhatIsOnlySaid() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "brain-deck"
        val line = Play(
            "line-1", Play.Kind.LINE, "Opener into the boss",
            needs = listOf("Opener"), steps = listOf(Step("Opener", "Normal Summon"), Step("Extender", "Special Summon")), endBoard = "Boss",
        )
        val proven = line.copy(check = Check(Check.ENGINE, at = 1, entry = LinePrint.of(line)))
        val typed = line.copy(id = "line-2", title = "A line it called verified", confidence = Play.Confidence.VERIFIED)
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(proven, typed), 3)))
        h.ai.files.write(AiMemory.path(MemoryKind.GUIDE, deck), "# How it plays\n\n- Game plan: grind with [[Boss]]\n")

        val state = h.tool("brain_state", mapOf("deck_id" to deck))
        assertTrue(!state.isError && "playbook: 1 said, 1 checked" in state.content && "guide: 1 said" in state.content, state.content)

        val said = h.tool("brain_search", mapOf("deck_id" to deck, "state" to "said"))
        assertTrue("p:line-2" in said.content && "no run behind it" in said.content, said.content)
        assertTrue("p:line-1" !in said.content, "the checked line is not said")

        val read = h.tool("brain_read", mapOf("deck_id" to deck, "ids" to listOf("p:line-1", "nope")))
        assertTrue("p:line-1 · playbook line · checked" in read.content && "nope: no such entry" in read.content, read.content)
        assertEquals(false, read.isError)
    }
}
