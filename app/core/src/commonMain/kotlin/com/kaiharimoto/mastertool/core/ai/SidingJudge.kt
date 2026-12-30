package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.CardIdentity
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.siding.SidingMath

/**
 * A siding plan Ai writes, judged whole before it is kept (B1391): every card out is in the Main or Extra Deck, every card in
 * is in the Side Deck, as many come in as go out, and what is left is legal ([SidingMath.legalAfter], the one rule there is).
 * One function for every door a plan comes in by: `set_siding_plan`, a guide's siding block, a playbook's matchup whoever writes
 * it, and Heavy Swarm's gates.
 * A plan that fails is refused with every reason and never kept in part.
 */
object SidingJudge {
    /** The plan as the deck's own copies, or null with what is wrong with it, each in words to act on. */
    data class Judged(val plan: SidePlan?, val problems: List<String>)

    /** What a plan hears while the app has not read its cards: it is not judged, and no card of it is called unknown. */
    const val UNREAD = "the app is still reading its cards, so no siding can be judged: try again in a moment"

    /** [out] and [into] as Ai writes them, a card an entry with or without its count, against [deck]. */
    fun judge(deck: Deck, out: List<String>, into: List<String>, index: CardIndex): Judged {
        if (index.size == 0 && (out + into).any { it.isNotBlank() }) return Judged(null, listOf(UNREAD))
        val problems = ArrayList<String>()
        val outs = copies(out, deck.main + deck.extra, "the Main or Extra Deck", "go out", index, problems)
        val ins = copies(into, deck.side, "the Side Deck", "come in", index, problems)
        if (problems.isEmpty() && outs.size != ins.size) {
            problems += "${outs.size} go out and ${ins.size} come in: as many come in as go out"
        }
        val plan = SidePlan(outs, ins)
        if (problems.isEmpty()) SidingMath.legalAfter(deck, plan) { index.byId(it)?.isExtraDeck }?.let(problems::add)
        return Judged(plan.takeIf { problems.isEmpty() }, problems)
    }

    /** The copies in [held] that [words] name, each card's by any of its printings; what is not there goes into [problems]. */
    private fun copies(words: List<String>, held: List<CardId>, where: String, verb: String, index: CardIndex, problems: MutableList<String>): List<CardId> {
        val asked = LinkedHashMap<CardId, Pair<String, Int>>()
        words.filter { it.isNotBlank() }.forEach { w ->
            when (val r = CardWords.resolve(w, index)) {
                is Resolved.Found -> asked[r.card.id] = r.card.name to (asked[r.card.id]?.second ?: 0) + r.count
                is Resolved.Unknown -> problems += "no card is called “${r.text}”" + if (r.suggestions.isEmpty()) "" else " (did you mean ${r.suggestions.take(3).joinToString(" / ")}?)"
            }
        }
        return asked.flatMap { (id, a) ->
            val (name, count) = a
            val there = held.filter { CardIdentity.same(it, id, index::byId) }
            when {
                there.isEmpty() -> problems += "$name is not in $where, so it cannot $verb"
                count > there.size -> problems += "$where holds ${there.size} $name: $count cannot $verb".replaceFirstChar(Char::titlecase)
            }
            there.take(count)
        }
    }

    /** [problems] as one refusal: nothing was kept, and what to do. */
    fun refusal(problems: List<String>): String =
        "Not saved, and the plan that was there stays: ${problems.joinToString("; ")}." + if (UNREAD in problems) "" else " Read the deck (get_deck), then send the whole plan again."
}
