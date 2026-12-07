package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.AiModes
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.operator.OperatorLock
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import kotlinx.serialization.json.JsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The channel's laws (`docs/operator/REDTEAM.md` E6, S5), read off the sources as the operator's laws are: Ai's word to
 * Claude names no action; its envelope is the code's; the operator never speaks into Ai's conversation as the person; and
 * every operate tool has its place under the target lock.
 */
class OperatorChannelLawTest {
    private fun sources(root: String) = File(root).walkTopDown().filter { it.isFile && it.extension == "kt" }.toList()

    @Test
    fun aisWordNamesNoActionToolOrArgument() {
        val props = (ClaudeTools.tell.schema["properties"] as JsonObject).keys
        assertEquals(setOf("kind", "words"), props, "tell_claude takes a kind and words, nothing Claude could be told to run")
        assertEquals(ToolTier.READ, ToolTiers.of(ClaudeTools.tell), "a word is the conversation's tier: it changes nothing")
        assertTrue(ClaudeTools.names.none { it in AiTools.readOnly }, "no look-only helper messages Claude")
    }

    @Test
    fun theEnvelopeIsTheCodes() {
        // The handler reads two things of Ai's input, and stamps the rest from the app's own state.
        val handler = File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiClaudeTools.kt").readText()
        val read = Regex("""ToolArgs\.\w+\(\s*i\s*,\s*"(\w+)"""").findAll(handler).map { it.groupValues[1] }.toSet()
        assertEquals(setOf("kind", "words"), read, "the envelope takes from Ai's input only its kind and words")
        assertTrue("from = \"\${OperatorInbox.AI_FROM}" in handler, "who spoke is stamped by code")
    }

    @Test
    fun theOperatorNeverSpeaksIntoAisConversationAsThePerson() {
        // REDTEAM C2: a queued or sent message is the person's words; Claude's turns are written with `by`, never through these.
        val operator = listOf("src/sharedMain", "src/jvmMain", "src/androidMain").flatMap { sources("$it/kotlin/com/kaiharimoto/neue/operator") }
        assertTrue(operator.size > 10, "read ${operator.size} of the operator's files")
        val speaking = Regex("""\.(send|submit|sendDuel|sendTurn)\(""")
        val found = operator.filter { f -> f.readLines().any { speaking.containsMatchIn(it) } }
        assertTrue(found.isEmpty(), "the operator sends into Ai's conversation as the person: ${found.map { it.name }}")
        // Its one way in (S6) marks every word as Claude's.
        val turns = File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiClaudeTurns.kt").readText()
        assertTrue("sendTurn(words, OperatorWords.BY)" in turns, "Claude's turn is written as Claude's")
        assertTrue(Regex("""sendTurn\(""").findAll(turns).count() == 1, "and only so")
    }

    @Test
    fun everyOperateToolHasItsPlaceUnderTheLock() {
        val reach = OperatorTools.operate.associate { it.name to OperatorLock.reach(it.name) }
        assertEquals(OperatorLock.Reach.ALWAYS, reach[OperatorTools.RESTART])
        assertEquals(OperatorLock.Reach.NARROWING, reach[OperatorTools.NOTE])
        // The operate path asks the lock first, before any tool runs.
        val operate = File("src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorOperate.kt").readText()
        assertTrue(Regex("""fun once\([^)]*\): Operated = locked\(""").containsMatchIn(operate), "every operate call passes the lock first")
    }

    @Test
    fun onlyThePanelAndACrewsRootTellClaude() {
        listOf(AiSession.MODE_AGENT, AiSession.MODE_COURSE, AiSession.MODE_MATCH, AiSession.MODE_SHOOTOUT, AiSession.MODE_SLEEP, AiSession.MODE_SWARM)
            .forEach { assertTrue(ClaudeTools.TELL in AiTools.barredIn(it), it) }
        AiModes.ALL.filter { it.blind }.forEach { assertTrue(ClaudeTools.TELL in AiTools.barredIn(it.id), it.id) }
        listOf(AiSession.MODE_CHAT, AiSession.MODE_TUNE, AiSession.MODE_STUDY).forEach { assertTrue(ClaudeTools.TELL !in AiTools.barredIn(it), it) }
    }
}
