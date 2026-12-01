package com.kaiharimoto.mastertool.core.ai.brain

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * W.2b (the review of c1): a decision entry is never judged by a search the playbook steers — that would let the entry bias
 * its own verdict. The judge is `Review.judge`, whose move order is none and whose prior is the field's guess at the
 * other seat's hidden cards; neither it nor the check reads the playbook as a move order.
 */
class DecisionJudgeLawTest {
    @Test
    fun theJudgesPriorHoldsNoPlaybookLines() {
        val check = File("src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/brain/DecisionCheck.kt").readText()
        val review = File("src/commonMain/kotlin/com/kaiharimoto/mastertool/core/duel/coach/Review.kt").readText()
        val wiring = File("../neue/src/sharedMain/kotlin/com/kaiharimoto/neue/ai/AiBrainTools.kt").readText()
            .substringAfter("private suspend fun decisionRecords").substringBefore("private fun line(")
        listOf("PlaybookOrder", "LineHints", "SearchPlayer.lines", "prior = PlaybookOrder").forEach { word ->
            listOf("DecisionCheck" to check, "Review" to review, "decisionRecords" to wiring).forEach { (name, text) ->
                assertTrue(word !in text, "$name reads $word")
            }
        }
        assertTrue("order = MovePrior.NONE" in review, "the misplay finder's search takes no move order")
        assertTrue("searchPrior(h)" in wiring, "the prior is the field's guess at their hand")
    }
}
