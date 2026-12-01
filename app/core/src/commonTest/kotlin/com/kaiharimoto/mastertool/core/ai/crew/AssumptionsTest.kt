package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Overnight (kai, 2026-12-01): what a crew that assumes no went without is in its report, counted by the app. */
class AssumptionsTest {
    private fun result(content: String) = ChatTurn(Role.USER, listOf(Part.ToolResult("t", "x", content, isError = true)), 0)

    @Test
    fun theReportCarriesEveryAssumptionOnceAndNothingElse() {
        val turns = listOf(
            ChatTurn.assistant("Working."),
            result(Assumptions.assumedNo("memory", "Write to the guide")),
            result("Not done: memory needs the person's yes. Your question went to the agent that started you."),
            result(Assumptions.assumedNo("web_fetch", "Read a page")),
            result(Assumptions.assumedNo("memory", "Write to the guide")),
        )
        assertEquals(listOf("memory needs the person's yes (Write to the guide)", "web_fetch needs the person's yes (Read a page)"), Assumptions.of(turns))
        val report = Assumptions.appended("Done: the field read.", turns)
        assertTrue(report.startsWith("Done: the field read.") && Assumptions.HEADING in report, report)
        assertEquals(2, report.lines().count { it.startsWith("- Assumed no:") })
        // Nothing assumed: the report as written.
        assertEquals("Done.", Assumptions.appended("Done.", listOf(ChatTurn.assistant("Done."))))
    }

    /** A resumed Overnight crew's transcript carries its earlier assumptions: the report after the night still names them. */
    @Test
    fun aResumedRunsReportNamesWhatWasAssumedBeforeTheNight() {
        val before = listOf(result(Assumptions.assumedNo("playbook_write", "Add a line")))
        val after = before + ChatTurn.assistant("Picked up again.")
        assertTrue("playbook_write" in Assumptions.appended("Finished.", after))
    }
}
