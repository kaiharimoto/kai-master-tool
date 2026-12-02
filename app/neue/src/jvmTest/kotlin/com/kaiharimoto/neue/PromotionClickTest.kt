package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypotheses
import com.kaiharimoto.mastertool.core.ai.brain.insight.Hypothesis
import com.kaiharimoto.mastertool.core.ai.brain.insight.Promotion
import com.kaiharimoto.neue.ai.playbookStored
import com.kaiharimoto.neue.ai.promoteHypothesis
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Slice i: a supported hypothesis made a playbook entry by the person's click, behind the brain's insights, once. */
class PromotionClickTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun aSupportedHypothesisBecomesAMeasuredEntryByTheClickOnce() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "promo-" + UUID.randomUUID().toString().take(8)
        val hyp = Hypothesis(
            id = "h1", candidate = "c1", statement = "Opening Raigeki loses more.", shows = "a higher loss rate", card = 12580477,
            registeredAt = 1_000, alpha = 0.025, status = Hypotheses.SUPPORTED,
            withLost = 14, withGames = 20, withoutLost = 6, withoutGames = 20, p = 0.004, decidedAt = 2_000,
        )
        h.ai.files.write(Hypotheses.path(deck), Hypotheses.write(listOf(hyp)))
        // Off, nothing: the switch is the person's.
        assertTrue(h.ai.promoteHypothesis(deck, "h1").isFailure)
        h.neue.update { it.copy(ai = it.ai.copy(brainInsights = true)) }
        val said = h.ai.promoteHypothesis(deck, "h1").getOrThrow()
        val book = h.ai.playbookStored(deck)!!
        val play = book.entries.single { e -> e.sources.any { it.ref == Promotion.ref(hyp) } }
        assertTrue(play.id in said, said)
        val item = BrainItems.of(book, checks = BrainChecks.read(h.ai.files.read(BrainChecks.path(deck)))).single { it.id == "p:${play.id}" }
        assertEquals(BrainState.MEASURED, item.state, item.why)
        assertEquals(play.id, Hypotheses.read(h.ai.files.read(Hypotheses.path(deck))).single().promoted)
        val again = h.ai.promoteHypothesis(deck, "h1")
        assertTrue(again.isFailure && "already" in again.exceptionOrNull()?.message.orEmpty(), again.toString())
        assertEquals(1, h.ai.playbookStored(deck)!!.entries.size, "never twice")
    }
}
