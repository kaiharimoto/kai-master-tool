package com.kaiharimoto.mastertool.core.duel.search

import com.kaiharimoto.mastertool.core.duel.effects.FxMove
import com.kaiharimoto.mastertool.core.duel.effects.FxTable
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.MovePrior

/**
 * A decision by search across worlds (Phase E, E.3; `docs/phases/E.md` §4.4): every way on the deciding seat has, valued in
 * each world by the turn's search with the other seat answering from what that world dealt it ([TurnSearch], answers on),
 * and the way with the **least expected regret** — in each world, the best way's value less this one's (for the turn player;
 * the other way round for the seat answering it), averaged over the worlds' weights.
 *
 * - The budget is shared across the worlds, and a world the budget did not reach counts as unknown, never as zero: a way is
 *   weighed over the worlds it was valued in, and one valued in fewer than half of them is not chosen.
 * - Ties go to the first way in the fixed order the engine lists them ([MapMoves]), so the same table, worlds and budget
 *   give the same choice on any device — whatever order the ways were tried in ([TurnSearch.options] gives them back in it).
 */
object Regret {
    /**
     * A way on, weighed: its expected [regret], its mean value for the turn player, and how many worlds valued it; [values] are
     * its value in each world that valued it, with the world's weight.
     */
    class Weighed(val root: Root, val regret: Double, val mean: Double, val worlds: Int, val values: List<Pair<Double, Double>> = emptyList()) {
        /**
         * [f] of the value, averaged over the worlds by their weights — what a won world and a middling one come to together
         * (F.1's win chance), where [f] of the [mean] would let one won world carry them all.
         */
        fun expected(f: (Double) -> Double): Double {
            val w = values.sumOf { it.first }
            return if (values.isEmpty() || w <= 0) f(mean) else values.sumOf { (wt, v) -> wt * f(v) } / w
        }
    }

    /**
     * What a decision came to: the [choice] (null when nothing could be valued), every way weighed, the worlds it was made in,
     * the line the choice was valued by in each world that valued it ([lines], by world), whether every world was searched
     * whole, and the engine moves spent.
     */
    class Decision(
        val choice: Weighed?,
        val all: List<Weighed>,
        val worlds: List<World>,
        val lines: Map<Int, TurnOption>,
        val complete: Boolean,
        val moves: Int,
    )

    /** The decision for the seat that [seen] its view, over [k] worlds from [prior], within [budget] engine moves. */
    fun decide(
        seen: Seen,
        prior: Prior,
        kit: GoldfishKit,
        k: Int,
        budget: Int,
        value: TurnValue = TurnValue.V0,
        cancelled: () -> Boolean = { false },
        /** E.5a (search v1): when the deciding seat is the turn player, the other seat's answers are chance ([TurnSearch.hold]). */
        chance: Boolean = false,
        /** The chance a player keeps a live answer: the worlds' weights by their passes, and the chance model's ([SearchVersion.hold]). */
        hold: Double = Worlds.HOLD_BACK,
        /**
         * The order the deciding seat's own moves are tried in when its turn is being decided (wave 1, 2026-11: its playbook's
         * lines, [PlaybookOrder], for a player that reads them, [SearchPlayer.lines]); none by default. Only ever a reordering,
         * never handed to the other seat's turn. Named apart from [prior], the guess at the other seat's hidden cards.
         */
        order: MovePrior = MovePrior.NONE,
        /** W.5c ([SearchVersion.ties]): ties between ways of equal regret broken by [key], not by the order they were met. */
        canonical: Boolean = false,
        /** B174: ending the turn with nothing Set is weighed too, for a review of somebody who did ([TurnSearch.bare]). */
        bare: Boolean = false,
    ): Decision {
        val worlds = Worlds.deal(seen, prior, k, kit, hold)
        val turn = seen.view.active
        val decider = seen.seat
        val tried = if (decider == turn) order else MovePrior.NONE
        val share = (budget / k.coerceAtLeast(1)).coerceAtLeast(1)
        var moves = 0
        var complete = true
        val per = ArrayList<Pair<World, List<TurnOption>>>()
        for (w in worlds) {
            if (cancelled()) {
                complete = false
                break
            }
            val t = FxTable(w.game.state, seen.fx, kit.book, kit.facts, seen.seed).current()
            val answering = if (chance && decider == turn) hold else null
            val search = TurnSearch(kit, value, budget = share, cancelled = cancelled, answers = true, soft = true, hold = answering, prior = tried, bare = bare)
            per += w to search.options(t, turn, decider)
            moves += search.spentMoves
            if (!search.complete) complete = false
        }
        val mine = decider == turn
        // Sums by way, in the order the ways are first met.
        val regret = LinkedHashMap<Root, Double>()
        val weight = HashMap<Root, Double>()
        val mean = HashMap<Root, Double>()
        val count = HashMap<Root, Int>()
        val values = HashMap<Root, MutableList<Pair<Double, Double>>>()
        for ((w, opts) in per) {
            if (opts.isEmpty()) continue
            val best = if (mine) opts.maxOf { it.value } else opts.minOf { it.value }
            for (o in opts) {
                val r = if (mine) best - o.value else o.value - best
                regret[o.root] = (regret[o.root] ?: 0.0) + w.weight * r
                weight[o.root] = (weight[o.root] ?: 0.0) + w.weight
                mean[o.root] = (mean[o.root] ?: 0.0) + w.weight * o.value
                count[o.root] = (count[o.root] ?: 0) + 1
                values.getOrPut(o.root) { ArrayList() } += w.weight to o.value
            }
        }
        val searched = per.count { it.second.isNotEmpty() }
        val all = regret.keys.map { root ->
            val wsum = weight.getValue(root).takeIf { it > 0 } ?: 1.0
            Weighed(root, regret.getValue(root) / wsum, mean.getValue(root) / wsum, count.getValue(root), values.getValue(root))
        }
        val choice = choose(all, searched, canonical)
        val lines = choice?.let { c -> per.mapNotNull { (w, opts) -> opts.firstOrNull { it.root == c.root }?.let { w.k to it } }.toMap() }.orEmpty()
        return Decision(choice, all, worlds, lines, complete, moves)
    }

    /**
     * The way chosen among [all]: the least regret of those valued in at least half the [searched] worlds. Ties go to the
     * first met, as every version before W.5c chose; with [canonical], to the least [key], whatever the order.
     */
    fun choose(all: List<Weighed>, searched: Int, canonical: Boolean = false): Weighed? {
        val valued = all.filter { it.worlds * 2 >= searched }
        if (!canonical) return valued.minByOrNull { it.regret }
        return valued.minWithOrNull(compareBy<Weighed> { it.regret }.thenBy { key(it.root) })
    }

    /** A way as a key that is the same whatever order it was met in: its kind, then its cards and choices. */
    fun key(r: Root): String = when (r) {
        is Root.Move -> when (val m = r.move) {
            is FxMove.Activate -> "1a:" + pad(m.uid) + ":" + m.effect
            is FxMove.NormalSummon -> "1n:" + pad(m.uid) + ":" + m.set
            is FxMove.Procedure -> "1p:" + pad(m.uid) + ":" + m.proc
            is FxMove.Phase -> "1f:" + m.to.name
            FxMove.Pass -> "1x"
            FxMove.Resolve -> "1r"
        }
        is Root.Attack -> "2:" + pad(r.attacker) + ":" + (r.target?.let(::pad) ?: "direct")
        Root.Battle -> "3"
        is Root.End -> "4:" + r.sets.sorted().joinToString(",", transform = ::pad)
        Root.LetGo -> "5"
    }

    private fun pad(n: Int): String = n.toString().padStart(6, '0')
}
