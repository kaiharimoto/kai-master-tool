package com.kaiharimoto.mastertool.core.ai

import kotlinx.serialization.json.JsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ChatSentTest {

    private fun call(id: String) = Part.ToolUse(id, "made_up_tool", JsonObject(emptyMap()))
    private fun said(vararg parts: Part) = ChatTurn(Role.ASSISTANT, parts.toList())

    /** B456: a call the app closed under was never answered, and a provider refused every later message of its conversation. */
    @Test
    fun aCallTheAppClosedUnderIsAnsweredAsInterrupted() {
        val s = AiSession("s", turns = listOf(ChatTurn.user("Count."), said(call("a"), call("b")), ChatTurn.user("Go on."), said(Part.Text("Done."))))
        val sent = s.sent
        assertEquals(s.turns.size + 1, sent.size)
        assertTrue(sent[2].isToolResults && sent[2].toolResults.all { it.isError && "Interrupted" in it.content })
        assertEquals(listOf("a", "b"), sent[2].toolResults.map { it.id })
        assertEquals(s.turns, sent.filterIndexed { i, _ -> i != 2 }, "and nothing else is another")
    }

    @Test
    fun oneThatIsAnsweredStaysAsItIs() {
        val turns = listOf(ChatTurn.user("Count."), said(call("a")), ChatTurn(Role.USER, listOf(Part.ToolResult("a", "made_up_tool", "Three."))), said(Part.Text("Three.")))
        assertEquals(turns, AiSession("s", turns = turns).sent)
    }
}
