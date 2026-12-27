package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.neue.TestHolders
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject

/** B1097: a conversation that cannot be written stays on the disk as it was, and the person is told once, by its name. */
class UnkeptConversationTest {
    @Test
    fun aConversationThatCannotBeSavedIsSaidOnceAndAgainOnceOneWasKept() = runBlocking {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val id = "unkept-" + UUID.randomUUID().toString().take(8)
            suspend fun said(number: String, title: String = "Lamps"): String? {
                val input = Json.parseToJsonElement("""{"n":$number}""") as JsonObject
                val turn = ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c", "calculate", input)))
                h.neue.note = null
                h.ai.save(AiSession(id, title = title, turns = listOf(turn)))
                h.ai.saved()
                return h.neue.note?.message
            }
            fun kept() = h.ai.files.loadSession(id)?.turns?.single()?.toolUses?.single()?.input?.toString()
            assertNull(said("7"))
            val words = "could not be saved: it holds a number that no file can hold"
            assertEquals("The conversation “Lamps” $words", said("1e400"))
            assertEquals("""{"n":7}""", kept())
            assertNull(said("1e400"), "said once")
            assertNull(said("8"))
            assertEquals("""{"n":8}""", kept())
            assertEquals("A conversation $words", said("1e400", title = ""))
        } finally {
            scope.cancel()
        }
    }
}
