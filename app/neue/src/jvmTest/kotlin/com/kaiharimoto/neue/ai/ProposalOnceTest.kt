package com.kaiharimoto.neue.ai

import com.kaiharimoto.neue.opened
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import java.io.File
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout

/** A change Ai proposed is made once, whether or not the deck's book of proposals could be written after it (B715). */
class ProposalOnceTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val lantern = CardId(301)

    private suspend fun open(): Pair<NeueHolders, Proposal> {
        val h = TestHolders.make(scope, cards = listOf(Card(lantern, "Paper Lantern", "Normal Monster", "normal")))
        val deck = "deck-p-" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Lamps", Deck(listOf(lantern), emptyList(), emptyList()))
        h.builder.opened(deck)
        withTimeout(5_000) { while (h.builder.index.byId(lantern) == null) delay(10) }
        return h to Proposal("p-$deck", deck, "One more lamp", ops = listOf(ProposalOp("add", "Paper Lantern", count = 1)))
    }

    private fun lamps(h: NeueHolders) = h.builder.deck.main.count { it == lantern }

    @Test
    fun oneWhoseBookCannotBeWrittenIsNotOfferedAgain() = runBlocking {
        val (h, p) = open()
        val folder = h.ai.files.file(ProposalPaths.of(p.deckId)).parentFile
        val aside = File(folder.parentFile, folder.name + "-aside")
        val moved = folder.exists() && folder.renameTo(aside)
        // A file where the proposals' folder should be: nothing is there to read, and nothing can be written.
        folder.parentFile.mkdirs()
        folder.writeText("")
        try {
            val seen = h.ai.proposalsRevision
            val said = h.ai.host.applyProposal(p)
            assertTrue(said.startsWith("Applied, but the proposal could not be kept: "), said)
            assertEquals(2, lamps(h))
            // The card is told, and offers nothing more.
            assertTrue(h.ai.proposalsRevision > seen)
            val now = h.ai.proposalNow(p)
            assertEquals(Proposal.APPLIED, now.state)
            assertTrue(now.fromPrint != null && now.toPrint != null && now.fromPrint != now.toPrint)
            assertEquals("Applied already: nothing more was changed.", h.ai.host.applyProposal(p))
            assertEquals(2, lamps(h))
        } finally {
            folder.delete()
            if (moved) aside.renameTo(folder)
        }
    }

    @Test
    fun aSecondPressBeforeTheCardHasReadTheFirstMakesNothing() = runBlocking {
        val (h, p) = open()
        h.ai.keepProposal(p)
        assertEquals(Proposal.OPEN, h.ai.proposalNow(p).state)
        assertTrue(h.ai.host.applyProposal(p).startsWith("Applied: "))
        assertEquals("Applied already: nothing more was changed.", h.ai.host.applyProposal(p))
        assertEquals(2, lamps(h))
        assertEquals(Proposal.APPLIED, h.ai.proposalBook(p.deckId).byId(p.id)?.state)
        h.ai.files.delete(ProposalPaths.of(p.deckId))
    }
}
