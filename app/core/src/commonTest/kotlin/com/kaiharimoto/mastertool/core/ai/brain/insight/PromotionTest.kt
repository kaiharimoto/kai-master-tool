package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Slice i (W.5a's promotion path): a supported hypothesis made an entry, measured by its own counts, once. */
class PromotionTest {
    private val supported = Hypothesis(
        id = "h1", candidate = "c1", statement = "Opening Raigeki loses more.", shows = "a higher loss rate with it", card = 12580477,
        registeredAt = 1_000, alpha = 0.025, status = Hypotheses.SUPPORTED,
        withLost = 14, withGames = 20, withoutLost = 6, withoutGames = 20, p = 0.004, decidedAt = 2_000,
    )

    @Test
    fun onlyASupportedHypothesisWithItsGamesNotYetMadeIsAnEntry() {
        assertNull(Promotion.refusal(supported))
        assertNotNull(Promotion.refusal(supported.copy(status = Hypotheses.REGISTERED)))
        assertNotNull(Promotion.refusal(supported.copy(status = Hypotheses.INCONCLUSIVE)))
        assertNotNull(Promotion.refusal(supported.copy(status = Hypotheses.REFUTED)))
        assertNotNull(Promotion.refusal(supported.copy(withoutGames = 19)))
        assertTrue("already" in Promotion.refusal(supported.copy(promoted = "principle-3")).orEmpty())
    }

    @Test
    fun theEntryIsKeptAndReadsMeasuredByItsOwnCounts() {
        val out = PlaybookEdits.add(Playbook("d1"), listOf(Promotion.draft(supported, "Raigeki")), 3_000)
        val play = assertNotNull(out.book.entries.singleOrNull(), out.message)
        assertTrue(play.sources.any { it.ref == Promotion.ref(supported) })
        assertTrue("lost 14 of 20" in play.body, play.body)
        val item = BrainItems.of(out.book, checks = listOf(Promotion.record(play, supported, 3_000))).single()
        assertEquals(BrainState.MEASURED, item.state)
        assertTrue("lost 14 of 20" in item.why, item.why)
        // Without its record it is only said: the state is the record's, never the words'.
        assertEquals(BrainState.SAID, BrainItems.of(out.book).single().state)
    }

    @Test
    fun anOlderHypothesisFileReadsWithNothingMade() {
        val old = """[{"id":"h1","candidate":"c1","statement":"s","shows":"x","card":1,"registeredAt":1,"alpha":0.025,"status":"supported"}]"""
        assertEquals("", Hypotheses.read(old).single().promoted)
    }
}
