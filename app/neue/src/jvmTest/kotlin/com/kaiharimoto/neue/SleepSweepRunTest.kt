package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepBrief
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepWords
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.sleepWithAi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.util.Collections
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * W.3c through the app, on a scripted model: Sleep's Ai part is offered `sleep_propose` alone — nothing that writes, no
 * check, no advisor — its merge lands in the record as an op held by the gate, nothing is written until the person keeps
 * it, and what it cost is in the record.
 */
class SleepSweepRunTest {
    @Test
    fun aiProposesWithOneToolAndWritesNothing(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val conn = AiConnection("c-sleep", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val deck = "sleep-ai"
        val a = Play("principle-1", Play.Kind.PRINCIPLE, "Save Branded Fusion for going second", cards = listOf("Branded Fusion"), sources = listOf(Source("chapter 3")), updatedAt = 1)
        val b = Play("principle-2", Play.Kind.PRINCIPLE, "Save Branded Fusion going second", body = "Best answer to a board.", cards = listOf("Branded Fusion"), confidence = Play.Confidence.INFERRED, updatedAt = 2)
        val stored = PlaybookCodec.write(Playbook(deck, listOf(a, b), 3))
        h.ai.files.write(PlaybookPaths.of(deck), stored)
        val offered = Collections.synchronizedSet(mutableSetOf<String>())
        val scripted = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                offered += request.tools.map { it.name }
                val answered = request.history.any { t -> t.parts.any { it is Part.ToolResult } }
                emit(
                    if (answered) BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Proposed."), usage = Usage(input = 1_000, output = 50))
                    else BackendEvent.Finished(
                        StopReason.TOOL_USE,
                        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("s1", SleepBrief.TOOL, buildJsonObject {
                            put("action", JsonPrimitive("merge")); put("why", JsonPrimitive("they say the same"))
                            put("title", JsonPrimitive("Save Branded Fusion for going second")); put("body", JsonPrimitive("Best answer to a board."))
                        }))),
                        usage = Usage(input = 2_000, output = 100),
                    ),
                )
            }
        }
        val r = h.ai.sleepWithAi(deck, 5) { scripted }.getOrThrow()
        assertEquals(setOf(SleepBrief.TOOL), offered.toSet(), "one tool, which proposes")
        assertEquals(SleepRecord.STANDARD, r.level)
        val merge = r.ops.single { it.by == SleepOp.AI }
        assertEquals(SleepOp.PROPOSED, merge.status, merge.refused)
        assertEquals(1, r.aiShown)
        assertEquals(0, r.notReached)
        // A model the price list does not know is said as unknown, never as free.
        assertTrue(r.costUnknown && r.spent == 0.0)
        assertTrue("not known" in SleepWords.summary(r), SleepWords.summary(r))
        // The code's cool of principle-1 clashed with Ai's merge (it would leave Branded Fusion with no warm entry): the cool gave way.
        r.ops.filter { it.kind == SleepOp.COOL }.forEach { assertEquals(SleepOp.REFUSED, it.status) }
        assertEquals(stored, h.ai.files.read(PlaybookPaths.of(deck)), "nothing written until the person keeps it")
        // O.5a: on the desk it ran as a sleeper's task of its own crew, in the sleeps' lane, and ended.
        val task = h.ai.crews.of("sleep-$deck-${r.n}").snapshot().tasks.single()
        assertEquals("sleeper", task.role)
        assertEquals(TaskState.DONE, task.state)
    }

    /** Sleep's own profile (2026-12): a part it leaves out is never shown, and a cap on a model with no price refuses. */
    @Test
    fun theProfileChoosesTheSleepsPartsAndACapNeedsAPrice(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val conn = AiConnection("c-sleep", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val deck = "sleep-profile"
        val a = Play("principle-1", Play.Kind.PRINCIPLE, "Save Branded Fusion for going second", cards = listOf("Branded Fusion"), sources = listOf(Source("chapter 3")), updatedAt = 1)
        val b = Play("principle-2", Play.Kind.PRINCIPLE, "Save Branded Fusion going second", body = "Best answer to a board.", cards = listOf("Branded Fusion"), confidence = Play.Confidence.INFERRED, updatedAt = 2)
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(a, b), 3)))
        val asked = Collections.synchronizedList(mutableListOf<String>())
        val scripted = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                asked += request.effort
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Nothing to propose."), usage = Usage(input = 10, output = 5)))
            }
        }
        val capped = h.ai.sleepWithAi(deck, 5, SleepProfile(dollars = 1.0)) { scripted }.exceptionOrNull()?.message.orEmpty()
        assertTrue("price list" in capped, capped)
        val noMerges = h.ai.sleepWithAi(deck, 5, SleepProfile(merges = false, effort = "high")) { scripted }.getOrThrow()
        assertTrue(noMerges.ops.none { it.by == SleepOp.AI })
        assertTrue(asked.all { it == "high" }, "the profile's thinking: $asked")
        val withMerges = h.ai.sleepWithAi(deck, 5, SleepProfile()) { scripted }.getOrThrow()
        assertEquals(noMerges.aiShown + 1, withMerges.aiShown, "the merges' cluster shown only when the profile runs merges")
        // A connection another device chose, not set up here, is the panel's (the review of the brain's finish): never a refusal.
        assertTrue(h.ai.sleepWithAi(deck, 5, SleepProfile(connection = "another device's")) { scripted }.isSuccess)
    }
}
