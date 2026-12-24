package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.shootout.teach.HandKind
import com.kaiharimoto.mastertool.core.shootout.teach.JudgeBrief
import com.kaiharimoto.neue.ai.Judged
import com.kaiharimoto.neue.ai.judgeHand
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.io.File
import java.util.Collections
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** O.5b: a Shootout hand judged on the desk is a judge's task of Shootout's crew, holding only its one tool, and ends. */
class ShootoutJudgeTaskTest {
    @Test
    fun aHandIsJudgedAsAJudgesTaskWithItsOneTool(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val conn = AiConnection("c-judge", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val offered = Collections.synchronizedSet(mutableSetOf<String>())
        val scripted = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                offered += request.tools.map { it.name }
                emit(
                    BackendEvent.Finished(
                        StopReason.TOOL_USE,
                        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("j1", "shootout_judge", buildJsonObject {
                            put("answer", JsonPrimitive("2")); put("sure", JsonPrimitive(0.8)); put("why", JsonPrimitive("a starter and a hand trap"))
                        }))),
                        usage = Usage(input = 500, output = 40),
                    ),
                )
            }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to scripted
        val brief = JudgeBrief("Your hand: …", emptyList(), null, null, HandKind(first = true, starter = true, interaction = null), "print", 0, alone = true, compare = false)
        val got = h.ai.judgeHand(brief)
        assertTrue(got is Judged.Verdict, (got as? Judged.Failed)?.why.orEmpty())
        assertEquals(setOf("shootout_judge"), offered.toSet())
        // Its crew is Shootout's own, kept beside the others' logs.
        val crew = File(h.ai.files.root, "crews").listFiles().orEmpty().map { it.name }.single { it.startsWith("shootout-") }
        val tasks = h.ai.crews.of(crew).snapshot().tasks
        assertEquals("judge", tasks.last().role)
        assertEquals(TaskState.DONE, tasks.last().state)
    }

    /** B720: of two hands only the side counts, whatever else the model says; and a rated hand takes no side. */
    @Test
    fun aRatingGivenBesideASideIsNoAnswer(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val conn = AiConnection("c-both", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val both = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                emit(
                    BackendEvent.Finished(
                        StopReason.TOOL_USE,
                        ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("j1", "shootout_judge", buildJsonObject {
                            put("answer", JsonPrimitive("3")); put("prefer", JsonPrimitive("left")); put("sure", JsonPrimitive(0.7))
                        }))),
                        usage = Usage(input = 500, output = 40),
                    ),
                )
            }
        }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to both
        suspend fun asked(compare: Boolean) =
            h.ai.judgeHand(JudgeBrief("…", emptyList(), null, null, HandKind(first = true, starter = true, interaction = null), "print", 0, alone = true, compare = compare)) as Judged.Verdict
        val side = asked(compare = true)
        assertEquals(listOf(null, true, null, "left"), listOf(side.answer, side.prefersLeft, side.verdict.answer, side.verdict.prefer))
        val rated = asked(compare = false)
        assertEquals(listOf(null, null), listOf(rated.prefersLeft, rated.verdict.prefer))
        assertEquals(rated.verdict.answer, rated.answer?.name)
        assertTrue(rated.answer != null)
    }
}
