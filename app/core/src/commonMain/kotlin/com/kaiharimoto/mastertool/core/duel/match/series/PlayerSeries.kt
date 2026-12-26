package com.kaiharimoto.mastertool.core.duel.match.series

import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainGate
import com.kaiharimoto.mastertool.core.duel.match.DoorPlayer
import com.kaiharimoto.mastertool.core.duel.search.LineHint
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import kotlin.math.round

/**
 * W.5d's and W.4 `prior`'s gate (`W.md` §9: "the only gate"): the person's own deck played by two arms of its seat — [base],
 * the search in use, and a candidate (its playbook's checked lines as a move order, or an admitted prior) — against the web's
 * field on the same deals, each deal a best-of-three from both openers. The plan is said in full before the first deal
 * ([Plan.words]); the verdict is made once, only when every deal is played ([judge]) — a stopped run has none, and no deal
 * is ever added after one.
 */
object PlayerSeries {
    /** Seeds a run plays, each from both openers: the ladder's least ([com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGate.MIN_SEEDS]). */
    const val SEEDS = 24

    /** One of the field's decks and its share of the field. */
    data class Opponent(val deck: SeriesDeck, val share: Double)

    /** A deal: which of the field's decks, the match's seed, and the person's deck going first in game 1 ([opener] 0) or not. */
    data class Deal(val opponent: Int, val seed: Long, val opener: Int)

    /** What a run will play and how it is judged, fixed before it starts. */
    data class Plan(val deals: List<Deal>, val bar: Double, val words: String)

    /** One deal played by both arms: who won each match (0, the person's deck; 1, the field's; null, a draw). */
    data class Paired(val deal: Deal, val base: Int?, val candidate: Int?)

    data class Verdict(val ahead: Int, val behind: Int, val even: Int, val p: Double, val bar: Double, val pass: Boolean, val words: String)

    /**
     * The deals for [opponents] by their shares (each at least one seed, [seeds] in all), each from both openers, and the bar
     * a candidate must clear ([TrainGate.ALPHA] shared among [attempts] tried for this deck).
     */
    fun plan(opponents: List<Opponent>, seeds: Int = SEEDS, attempts: Int = 1, candidate: String = "the candidate"): Plan {
        require(opponents.isNotEmpty()) { "a series needs the field's decks" }
        // Seeds by share (equal when no share is known), each deck at least one.
        val total = opponents.sumOf { it.share.coerceAtLeast(0.0) }
        val weight = opponents.map { if (total > 0) it.share.coerceAtLeast(0.0) / total else 1.0 / opponents.size }
        val counts = weight.map { maxOf(1, round(seeds * it).toInt()) }
        val deals = ArrayList<Deal>()
        opponents.indices.forEach { i ->
            MatchSeries.seeds(counts[i], MatchSeries.SEED + 7_919L * (i + 1)).forEach { (seed, opener) -> deals += Deal(i, seed, opener) }
        }
        val bar = spend(attempts)
        val words = "${deals.size / 2} seeds from both openers (${deals.size} deals, each a best of three), against " +
            opponents.mapIndexed { i, o -> "${o.deck.name} ×${counts[i]}" }.joinToString(", ") +
            "; the search in use and $candidate each play your deck on every deal. Judged once, when every deal is played: " +
            "it passes only below p ${percent(bar)} — attempt $attempts on this version of the deck, its share of a 5 % spread over every attempt " +
            "there will ever be (½, ⅙, ¹⁄₁₂ … of it), so trying again never buys a pass."
        return Plan(deals, bar, words)
    }

    /** The bar of attempt [k] on one print: [TrainGate.spend], the one sequence both gates spend. */
    fun spend(k: Int): Double = TrainGate.spend(k)

    /** A bar in words: [TrainGate.percent]. */
    fun percent(p: Double): String = TrainGate.percent(p)

    /**
     * A sign test's chance in words: four decimals at most, "under 0.0001" below them. Its logarithms end in other digits on another
     * computer, so those are let go of first: one that stands half way between two is then said alike everywhere.
     */
    fun chance(p: Double): String {
        if (p < 0.0001) return "under 0.0001"
        val n = round(round(p * 1e10) / 1e6).toInt()
        return "${n / 10_000}.${(n % 10_000).toString().padStart(4, '0')}".trimEnd('0').trimEnd('.')
    }

    /** The verdict on [paired] — only when it is every deal of [plan]; else null (a stopped run is never judged). */
    fun judge(plan: Plan, paired: List<Paired>): Verdict? {
        if (paired.size != plan.deals.size || paired.map { it.deal }.toSet() != plan.deals.toSet()) return null
        var ahead = 0
        var behind = 0
        var even = 0
        for (p in paired) {
            fun pts(w: Int?) = when (w) { 0 -> 1.0; null -> 0.5; else -> 0.0 }
            val d = pts(p.candidate) - pts(p.base)
            when {
                d > 0 -> ahead++
                d < 0 -> behind++
                else -> even++
            }
        }
        val p = TrainGate.signTest(ahead, behind)
        val pass = p < plan.bar
        return Verdict(ahead, behind, even, p, plan.bar, pass, "ahead on $ahead deals, behind on $behind, even on $even (p ${chance(p)}; it needs below ${plan.bar})")
    }

    /**
     * The run: each deal played by [base] and then [candidate] in the person's seat (deck 0), the field's seat played by
     * [field]; [lines] the candidate's own lines (none for the base). [onDeal] hears each pair as it ends. Stopped
     * ([cancelled]), it returns what it played and no verdict.
     */
    suspend fun run(
        plan: Plan,
        mine: SeriesDeck,
        opponents: List<Opponent>,
        kit: GoldfishKit,
        base: (against: Deck) -> DoorPlayer,
        candidate: (against: Deck) -> DoorPlayer,
        field: (against: Deck) -> DoorPlayer,
        isExtra: (CardId) -> Boolean,
        lines: List<LineHint> = emptyList(),
        onDeal: (Paired) -> Unit = {},
        cancelled: () -> Boolean = { false },
    ): Pair<List<Paired>, Verdict?> {
        val out = ArrayList<Paired>()
        for (deal in plan.deals) {
            if (cancelled()) return out to null
            val them = opponents[deal.opponent].deck
            val a = MatchSeries.play(mine, them, deal.seed, deal.opener, kit, { seat, against -> if (seat == 0) base(against) else field(against) }, isExtra)
            val b = MatchSeries.play(
                mine, them, deal.seed, deal.opener, kit, { seat, against -> if (seat == 0) candidate(against) else field(against) }, isExtra,
                lines = { seat -> if (seat == 0) lines else emptyList() },
            )
            // Stopped while it played, its searches were cut short: that deal is no deal, the last one's least of all.
            if (cancelled()) return out to null
            val p = Paired(deal, a.winner, b.winner)
            out += p
            onDeal(p)
        }
        return out to judge(plan, out)
    }
}
