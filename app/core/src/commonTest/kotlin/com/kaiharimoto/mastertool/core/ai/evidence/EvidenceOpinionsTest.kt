package com.kaiharimoto.mastertool.core.ai.evidence

import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.CrewTools
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The review of 7e31419e: a scout's report, a note between agents, a helper's answer or an advisor's opinion is model words —
 * never the proof of a number. A scout says "Ash stops it 37%"; the root writes it to the guide; it is refused.
 */
class EvidenceOpinionsTest {
    private val entry = "Ash Blossom stops their opener 37% of the time."

    @Test
    fun agentsWordsNeverProveANumber() {
        listOf("agent_wait", "agent_inbox", "agent_send", "delegate", "consult").forEach { tool ->
            val v = Evidence.judge(entry, listOf(Evidence.Source(tool, "{}", "t1 (scout): done\\nFound — Ash stops it 37%")), "p", 0)
            assertTrue(v is Evidence.Verdict.Refused, "$tool vouched: $v")
        }
        // The same number from the app's own tool does.
        assertTrue(Evidence.judge(entry, listOf(Evidence.Source("hand_odds", "{}", "37%")), "p", 0) is Evidence.Verdict.Proved)
    }

    @Test
    fun everyCrewToolIsAnOpinion() {
        assertTrue(CrewTools.names.isNotEmpty() && CrewTools.names.all { it in Evidence.OPINIONS })
        assertTrue(AiTools.named("delegate") != null && "delegate" in Evidence.OPINIONS)
    }
}
