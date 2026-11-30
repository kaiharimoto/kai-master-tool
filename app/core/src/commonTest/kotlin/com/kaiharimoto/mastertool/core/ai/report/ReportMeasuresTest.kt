package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.exam.ExamAnswer
import com.kaiharimoto.mastertool.core.ai.exam.ExamRun
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.record.AiPlay
import com.kaiharimoto.mastertool.core.duel.record.DuelResult
import com.kaiharimoto.mastertool.core.duel.record.ResultSeat
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Wave 1 (2026-11): what measured Ai on a deck, beside the scores it gives itself — counted by the app, never Ai's words. */
class ReportMeasuresTest {
    private fun duel(id: String, aiDeck: String, theirDeck: String, aiWon: Boolean?, kind: String? = null, helped: Int = 0) = DuelResult(
        id = id,
        seats = listOf(
            ResultSeat(name = "kai", deckId = theirDeck, player = Provenance.PERSON),
            ResultSeat(name = "Ai", deckId = aiDeck, player = Provenance.AI),
        ),
        winner = when (aiWon) {
            true -> 1
            false -> 0
            null -> null
        },
        ai = AiPlay(seat = 1, helped = helped),
        kind = kind,
    )

    @Test
    fun theExamAndTheDuelsAreCountedAndTheMatchupApart() {
        val exams = listOf(
            ExamRun(at = 1, deckId = "d1", answers = listOf(ExamAnswer("a", 1, 1, 1, listOf("A"), first = false))),
            ExamRun(at = 2, deckId = "d1", model = "m", answers = listOf(
                ExamAnswer("a", 1, 1, 1, listOf("A"), first = true),
                ExamAnswer("b", 1, 1, 3, listOf("B"), first = false),
            )),
            ExamRun(at = 3, deckId = "other", answers = listOf(ExamAnswer("a", 1, 1, 1, listOf("A"), first = true))),
        )
        val results = listOf(
            duel("1", "d1", "se", aiWon = true),
            duel("2", "d1", "se", aiWon = false),
            duel("3", "d1", "tp", aiWon = true),
            duel("4", "d1", "se", aiWon = null),
            // Not Ai's skill alone: the person moved for it; an Ai vs Ai match; another deck's.
            duel("5", "d1", "se", aiWon = true, helped = 2),
            duel("6", "d1", "se", aiWon = true, kind = "ai-vs-ai"),
            duel("7", "d2", "se", aiWon = true),
        )
        val m = ReportMeasures.of("d1", exams, results, againstId = "se", againstName = "Snake-Eye")
        assertEquals(listOf("The exam", "Its duels against you", "Against Snake-Eye"), m.map { it.what })
        assertEquals("1 of 2 first plays as the author's", m[0].value)
        assertEquals("won 2 of 4", m[1].value)
        assertEquals("won 1 of 3", m[2].value)
        assertTrue(m[2].detail.startsWith("50 % of those decided"), m[2].detail)
        // Nothing measured: nothing listed, and the report says so in its own words.
        assertEquals(emptyList(), ReportMeasures.of("d3", exams, results))
    }
}
