package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.TestHolders
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * H14 (`docs/harness/AI-HARNESS.md`): a fact-check pass that runs out of steps says so. Every traced pass on kai's chapters ended
 * out of steps and was drawn as if it had finished, or not at all. Its line says it ran out, the check is kept as partial, and
 * what it never reached is listed as unchecked — never as ok.
 */
class FactCheckOutOfStepsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aCheckThatRunsOutOfStepsSaysSoAndOksNothingItDidNotReach() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-check-" + UUID.randomUUID().toString().take(6), "anthropic", model = "scripted")
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id, factCheck = true)) }
        }
        val checkerRounds = AtomicInteger()
        // A checker that only ever looks something up, and never answers: it runs out of its steps.
        val scripted = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                val n = checkerRounds.incrementAndGet()
                val call = Part.ToolUse("k$n", "calculate", buildJsonObject { put("expression", JsonPrimitive("$n + 1")) })
                emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(call)), usage = Usage(input = 100, output = 10)))
            }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to scripted
        val answer = "Open [[Pot of Greed]] first: it draws you 2 cards. With 3 copies in 40 cards you see one in your opening five " +
            "about 34% of the time. [[Raigeki]] clears their board when you go second."
        h.ai.session = AiSession(
            "s-check-${UUID.randomUUID()}", mode = AiSession.MODE_CHAT, connection = conn.id,
            turns = listOf(ChatTurn.user("How do I open?"), ChatTurn.assistant(answer)),
        )
        h.ai.checkLastAnswer()
        withTimeout(20_000) { while (h.ai.session?.checks.isNullOrEmpty() || h.ai.checking) delay(20) }

        // It ran out within the cap it always had: no more rounds than before H14.
        assertEquals(CHECKER_STEPS, checkerRounds.get())
        val check = h.ai.session!!.checks.single()
        assertFalse(check.complete, "kept as partial")
        // Nothing it never reached is ok: each claim of the answer is listed, unchecked.
        assertTrue(check.claims.isNotEmpty())
        assertTrue(check.claims.none { it.verdict == FactCheck.Verdict.OK }, check.claims.toString())
        assertTrue(check.unchecked.isNotEmpty() && check.unchecked.all { it.source == FactCheck.UNCHECKED })
        assertTrue(check.unchecked.any { "34%" in it.claim }, check.claims.toString())
        assertTrue(check.unchecked.any { "[[Raigeki]]" in it.claim }, check.claims.toString())
        // The line under the answer says it ran out.
        val line = FactCheck.summary(check)
        assertTrue("ran out of steps" in line, line)
        // No correction is asked for: nothing was found wrong.
        assertTrue(h.ai.session!!.turns.none { t -> t.parts.any { it is Part.Context } })
    }
}
