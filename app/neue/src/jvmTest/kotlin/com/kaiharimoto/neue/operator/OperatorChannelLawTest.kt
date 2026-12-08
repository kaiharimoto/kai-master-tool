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
        assertTrue(Regex("""sendTurn\(words, OperatorWords\.BY[,)]""").containsMatchIn(turns), "Claude's turn is written as Claude's")
        assertTrue(Regex("""sendTurn\(""").findAll(turns).count() == 1, "and only so")
    }

    @Test
    fun everyOperateToolHasItsPlaceUnderTheLock() {
        val reach = OperatorTools.operate.associate { it.name to OperatorLock.reach(it.name) }
        assertEquals(OperatorLock.Reach.UNATTENDED, reach[OperatorTools.RESTART])
        assertEquals(OperatorLock.Reach.NARROWING, reach[OperatorTools.NOTE])
        // The operate path asks the lock first, before any tool runs.
        val operate = File("src/sharedMain/kotlin/com/kaiharimoto/neue/operator/OperatorOperate.kt").readText()
        assertTrue(Regex("""fun once\([^)]*\): Operated = locked\(""").containsMatchIn(operate), "every operate call passes the lock first")
    }

    @Test
    fun onlyAChatTellsClaudeAndOnlyTheRunsStarterSaysSo() {
        // Opted into (the review of S5, finding 4): a chat alone — what a conversation Claude opens is — and no mode added later.
        AiModes.ALL.filter { it.id != AiSession.MODE_CHAT }.forEach { assertTrue(ClaudeTools.TELL in AiTools.barredIn(it.id), it.id) }
        assertTrue(ClaudeTools.TELL !in AiTools.barredIn(AiSession.MODE_CHAT))
        assertTrue(ClaudeTools.TELL in AiTools.barredIn("a mode of a newer build"))
        // The line is put in a run's context only where the panel's run starts: its own launch, and the MCP server of its own
        // that a command-line app's run is given (the second review, L6) — never the panel's shared server.
        val ai = sources("src/sharedMain/kotlin/com/kaiharimoto/neue")
        val makers = ai.filter { f -> Regex("""\bClaudeLine\(""").containsMatchIn(f.readText().replace(Regex("""class ClaudeLine\("""), "")) }
        assertEquals(setOf("AiRun.kt"), makers.map { it.name }.toSet(), "who makes a ClaudeLine")
        assertTrue("lineRun" !in File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiConnections.kt").readText(), "no global line")
        // And the handler refuses without it.
        val handler = File("src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiClaudeTools.kt").readText()
        assertTrue("ctx[ClaudeLine] ?: return fail(" in handler, "no line, no word")
    }
}
