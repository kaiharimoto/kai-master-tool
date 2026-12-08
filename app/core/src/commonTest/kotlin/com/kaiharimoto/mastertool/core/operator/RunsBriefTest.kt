package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** `docs/operator/REDTEAM.md` S2 (IMPROVEMENTS #9): a crew's state in a line a task, never its briefs or reports. */
class RunsBriefTest {
    private val long = "x".repeat(5_000)

    private fun task(id: String, state: TaskState, why: String = "", progress: String = "") = TaskView(
        id = id, parent = "root", role = "worker", brief = long, steps = 40, state = state, progress = progress,
        spent = Usage(input = 12_000, output = 3_000, costUsd = 0.4), report = long, why = why,
        spawnedAt = 1, endedAt = if (state.ended) 600_000 else null, model = "m1", served = "m1-served", part = "Part 2",
    )

    @Test
    fun oneLineATaskWithNoBriefOrReport() {
        val s = CrewSnapshot(
            tasks = listOf(
                task("t1", TaskState.DONE),
                task("t2", TaskState.FAILED, why = "Stalled: nothing for 10 minutes."),
                task("t3", TaskState.RUNNING, progress = "Hand odds"),
            ),
            spent = Usage(input = 36_000, output = 9_000, costUsd = 1.2),
        )
        val text = RunsBrief.crew("c1", s, now = 1_200_000)
        val lines = text.lines()
        assertEquals(4, lines.size, text)
        assertFalse("xxxxx" in text, "never a brief or a report")
        assertTrue(text.length < 800, "compact: ${text.length}")
        assertTrue("working" in lines[0] && "last error: t2: “Stalled" in lines[0], lines[0])
        assertTrue("m1-served" in lines[1], "the served model, not the asked one")
        assertTrue("20 min" in lines[3] && "Hand odds" in lines[3], lines[3])
        assertTrue("Stalled: nothing" in lines[2])
    }
}
