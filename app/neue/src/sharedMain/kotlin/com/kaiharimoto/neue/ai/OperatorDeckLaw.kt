package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.CardWords
import com.kaiharimoto.mastertool.core.ai.Resolved
import com.kaiharimoto.mastertool.core.ai.operator.OperatorRun
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.operator.Decision
import com.kaiharimoto.mastertool.core.operator.DecisionLaw
import com.kaiharimoto.mastertool.core.operator.DecisionLog
import com.kaiharimoto.neue.NeueHolders
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext

/**
 * The 30-day law over a deck's cards (G2), in one place (the review of G2, A1): every change to the open deck that Claude's
 * hand makes — Ai's edit_deck, undo and run_action UNDO/REDO under [OperatorRun], desk_action UNDO/REDO, delete_deck — is read
 * as the deck before and after ([DecisionLaw.deckChange]) against kai's decided proposals, by card and never by spelling.
 * A new path that changes a deck's cards for the operator calls this. new_deck and import_deck make a new deck (the open one
 * is saved first and left as it was), so they reverse nothing. It lives beside Ai's tools, which ask it, and only ever
 * refuses: Ai's code names nothing of the operator's (`OperatorLawTest`), and the operator's own path reaches it from there.
 */
internal object OperatorDeckLaw {
    /** Whether this call is Claude's at the desk: an [OperatorRun] in its context, whatever call it is inside. */
    suspend fun operating(): Boolean = currentCoroutineContext()[OperatorRun] != null

    private suspend fun decisions(h: NeueHolders, deck: String): List<Decision> = withContext(Dispatchers.IO) {
        runCatching { DecisionLog.proposals(h.ai.proposalBook(deck).proposals, "ai/${ProposalPaths.of(deck)}") }.getOrDefault(emptyList())
    }

    /** Why [deck]'s cards going from [before] to [after] is kai's to do, or null. */
    suspend fun change(h: NeueHolders, deck: String?, before: Deck, after: Deck): String? {
        if (deck == null || before == after) return null
        val index = h.builder.index
        return DecisionLaw.deckChange(
            deck, before, after, decisions(h, deck), System.currentTimeMillis(),
            card = { (CardWords.resolve(it, index) as? Resolved.Found)?.card?.id },
            canonical = { CardIdentity.canonical(it, index::byId) },
        )?.said
    }

    /** Why [steps] undos (or redos) of the builder are kai's to do, step by step on the same deck, or null. */
    suspend fun steps(h: NeueHolders, redo: Boolean, steps: Int = 1): String? {
        var id = h.builder.deckId
        var deck = h.builder.deck
        for ((next, nextId) in h.builder.peekHistory(redo, steps)) {
            // A step onto another deck (an undo of an import) changes no deck's cards: the open deck is another.
            if (id != null && nextId == id) change(h, id, deck, next)?.let { return it }
            deck = next
            id = nextId
        }
        return null
    }

    /** Why deleting [deck] is kai's to do, or null. */
    suspend fun deleting(h: NeueHolders, deck: String): String? =
        DecisionLaw.deleting(deck, decisions(h, deck), System.currentTimeMillis())?.said
}
