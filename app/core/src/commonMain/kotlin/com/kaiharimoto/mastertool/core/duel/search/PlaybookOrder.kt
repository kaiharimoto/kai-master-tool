package com.kaiharimoto.mastertool.core.duel.search

import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.mapper.MovePrior

/**
 * One line of a seat's own playbook as a search reads it (wave 1, 2026-11): the cards a hand must hold to start it ([needs])
 * and the cards its steps play, in order ([cards]), by canonical passcode; [sure] when a run proved it (`Play.checked`, read
 * as it stands) — never because a model said so. Made by `LineHints.of` from the deck's playbook.
 */
data class LineHint(val needs: List<Int>, val cards: List<Int>, val sure: Boolean = false)

/**
 * The search reads the playbook as a move order (wave 1, 2026-11; kai: what Ai learned of a deck should be what it plays):
 * when the seat's hand holds a line's [LineHint.needs], the moves of that line's step cards are tried first — a proven line's
 * before the others', then by the step the card plays in — and every other move after them in the order they came. A stable
 * order of the same moves, every one of them: **it only reorders** ([MovePrior]), so a search that runs to its end finds the
 * same values with it or without; under a budget, the line is what gets searched deepest.
 *
 * It orders only its own [seat]'s moves, at a search whose turn that seat plays. With nothing to order it hands the moves back
 * as they came (the same list), so a search with no live line pays nothing.
 */
class PlaybookOrder private constructor(
    private val seat: Int,
    private val hints: List<LineHint>,
    private val canonical: (Int) -> Int,
    /** Each step card's place, sure lines first then by step; null until read against a hand ([at]). */
    private val ranks: Map<Int, Int>?,
) : MovePrior {
    override fun order(t: FxTable, seat: Int, moves: List<FxMove>): List<FxMove> {
        val r = ranks ?: return moves
        if (seat != this.seat || moves.size < 2) return moves
        var any = false
        val keys = IntArray(moves.size) { i -> (cardOf(t, moves[i])?.let { r[canonical(it)] } ?: UNRANKED).also { if (it != UNRANKED) any = true } }
        if (!any) return moves
        // Stable: a tie keeps the order the moves came in.
        return moves.indices.sortedWith(compareBy({ keys[it] }, { it })).map { moves[it] }
    }

    /** Read against the hand [root]'s turn starts from (the Mapper's deals): the lines it can start, or nothing to order. */
    override fun at(root: FxTable, seat: Int): MovePrior = when {
        seat != this.seat -> MovePrior.NONE
        ranks != null -> this
        else -> of(live(hints, handOf(root, seat), canonical), seat, canonical)
    }

    companion object {
        private const val UNRANKED = Int.MAX_VALUE

        /** Steps a line is read to: past it, a card takes no place of its own. */
        private const val STEPS = 1_000

        /**
         * [hints] already read against the seat's hand (a seat's `Seen.lines`: those its turn's hand can start), for [seat]'s
         * searches; nothing to order when none is given.
         */
        fun of(hints: List<LineHint>, seat: Int, canonical: (Int) -> Int = { it }): MovePrior {
            if (hints.isEmpty()) return MovePrior.NONE
            val ranks = HashMap<Int, Int>()
            for (h in hints) {
                h.cards.forEachIndexed { i, c ->
                    val key = (if (h.sure) 0 else STEPS) + i.coerceAtMost(STEPS - 1)
                    val k = canonical(c)
                    if (key < (ranks[k] ?: UNRANKED)) ranks[k] = key
                }
            }
            return if (ranks.isEmpty()) MovePrior.NONE else PlaybookOrder(seat, hints, canonical, ranks)
        }

        /**
         * [hints] for [seat]'s searches from hands not known yet (the Mapper's run: one order for every deal, read again at each
         * map's root, [at]); nothing to order when there are none.
         */
        fun lines(hints: List<LineHint>, seat: Int, canonical: (Int) -> Int = { it }): MovePrior =
            if (hints.isEmpty()) MovePrior.NONE else PlaybookOrder(seat, hints, canonical, null)

        /** The [hints] [hand] can start: each need in it, as many times as the line needs it. */
        fun live(hints: List<LineHint>, hand: List<Int>, canonical: (Int) -> Int = { it }): List<LineHint> {
            if (hints.isEmpty() || hand.isEmpty()) return emptyList()
            val held = hand.groupingBy(canonical).eachCount()
            return hints.filter { h -> h.needs.isNotEmpty() && h.needs.groupingBy(canonical).eachCount().all { (c, n) -> (held[c] ?: 0) >= n } }
        }

        /** The codes in [seat]'s hand on [t]. */
        fun handOf(t: FxTable, seat: Int): List<Int> = t.state.seats[seat].hand.mapNotNull { t.code(it) }

        private fun cardOf(t: FxTable, m: FxMove): Int? = when (m) {
            is FxMove.Activate -> t.code(m.uid)
            is FxMove.NormalSummon -> t.code(m.uid)
            is FxMove.Procedure -> t.code(m.uid)
            else -> null
        }
    }
}
