package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The review of 46658159: `session_search` read every stored conversation, a seat's among them, where only `recall` was held
 * back. Every reader on Ai's behalf goes through one filter (`AiFiles.sessionsForAi`, `AiSession.readableByAi`).
 */
class SessionReadersLawTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aSeatsConversationIsNeverFoundBySearchOrRecall() = runBlocking {
        val h = TestHolders.make(scope)
        val word = "zq" + UUID.randomUUID().toString().take(8)
        val seat = AiSession(AiSession.SEAT_PREFIX + word, title = "Seat", mode = AiSession.MODE_MATCH, turns = listOf(ChatTurn.assistant("my hidden hand $word")))
        val oldSeat = AiSession("old-$word", title = "Old seat", mode = AiSession.MODE_MATCH, turns = listOf(ChatTurn.assistant("set two $word")))
        val mine = AiSession("chat-$word", title = "Mine", turns = listOf(ChatTurn.user("ask about $word")))
        listOf(seat, oldSeat, mine).forEach { h.ai.files.saveSession(it) }
        val found = h.ai.host.run(Part.ToolUse("s", "session_search", buildJsonObject { put("query", JsonPrimitive(word)) }))
        assertTrue("hidden hand" !in found.content && "set two" !in found.content, found.content)
        assertTrue("ask about" in found.content, "the person's own conversation is found: ${found.content}")
        val recalled = h.ai.host.run(Part.ToolUse("r", "recall", buildJsonObject { put("query", JsonPrimitive(word)); put("scope", JsonPrimitive("all")) }))
        assertTrue("hidden hand" !in recalled.content && "set two" !in recalled.content, recalled.content)
    }

    @Test
    fun noReaderOnAisBehalfListsStoredConversationsAroundTheFilter() {
        val readers = File("src").walkTopDown().filter { it.isFile && it.extension == "kt" && "Test" !in it.parent }
            .filter { f -> f.name != "AiFiles.kt" && Regex("""\bfiles\.sessions\(\)""").containsMatchIn(f.readText()) }.toList()
        assertTrue(readers.isEmpty(), "stored conversations read around sessionsForAi: ${readers.map { it.name }}")
    }

    /** The review of 1cab99a6: a seat's conversation open in the panel is not read back by `recall` either. */
    @Test
    fun aSeatsConversationOpenInThePanelIsNotRecalled() = runBlocking {
        val h = TestHolders.make(scope)
        val word = "zo" + UUID.randomUUID().toString().take(8)
        h.ai.session = AiSession(AiSession.SEAT_PREFIX + word, title = "Seat", mode = AiSession.MODE_MATCH, turns = listOf(ChatTurn.assistant("my hidden hand $word")))
        val recalled = h.ai.host.run(Part.ToolUse("r", "recall", buildJsonObject { put("query", JsonPrimitive(word)) }))
        assertTrue("hidden hand" !in recalled.content, recalled.content)
    }
}
