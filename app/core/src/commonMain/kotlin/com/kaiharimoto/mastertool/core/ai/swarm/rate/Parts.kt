package com.kaiharimoto.mastertool.core.ai.swarm.rate

import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * The parts of a deck and its field the swarm rates and works on (Phase X, `X.md` §7.3): derived by code from the deck and
 * the web at each cycle, never a fixed list. Each part's [weight] is how much the event turns on it; a deck added to the web,
 * a share that moves or a new starter family changes the parts at the next cycle, and the log says so.
 */
data class Part(val id: String, val kind: String, val target: String, val weight: Double, val words: String)

object Parts {
    const val PLAN = "plan"
    const val LINES = "lines"
    const val DECISIONS = "decisions"
    const val FIELD = "field"
    const val MATCHUP = "matchup"
    const val SIDING = "siding"
    const val RULINGS = "rulings"
    const val GUIDE = "guide"

    val KINDS = listOf(PLAN, LINES, DECISIONS, FIELD, MATCHUP, SIDING, RULINGS, GUIDE)

    /** One deck of the web, with its share of the field (0–1) and whether it is the person's own. */
    data class WebDeck(val id: String, val name: String, val share: Double, val mine: Boolean = false)

    /** A starter family the Mapper finds, with the share of dealt hands that open it. */
    data class Starter(val id: String, val name: String, val share: Double)

    /** What a part is derived from. */
    data class Inputs(
        val deck: String,
        val web: List<WebDeck> = emptyList(),
        val starters: List<Starter> = emptyList(),
        /** Decision kinds seen in the deck's games and reviews, each with how often it comes up per game. */
        val decisions: Map<String, Double> = emptyMap(),
        /** The share of a match's games played after siding (games two and three). */
        val postSide: Double = 0.6,
        /** The share of matchups the deck's interactions with the field touch. */
        val rulingsShare: Double = 0.0,
        /** The book's chapters, each with the part it teaches (its id), or "" for none. */
        val chapters: List<Pair<String, String>> = emptyList(),
    )

    fun derive(i: Inputs): List<Part> = buildList {
        add(Part(PLAN, PLAN, i.deck, 1.0, "the game plan and its openers"))
        i.starters.filter { it.share > 0 }.forEach { add(Part("$LINES:${it.id}", LINES, it.id, it.share, "opening with ${it.name}")) }
        if (i.starters.isEmpty()) add(Part(LINES, LINES, i.deck, 1.0, "the deck's lines"))
        i.decisions.filter { it.value > 0 }.forEach { (k, per) -> add(Part("$DECISIONS:$k", DECISIONS, k, per.coerceAtMost(1.0), "deciding $k")) }
        if (i.decisions.isEmpty()) add(Part(DECISIONS, DECISIONS, i.deck, 0.5, "the deck's key decisions"))
        i.web.filter { !it.mine && it.share > 0 }.forEach { d ->
            add(Part("$FIELD:${d.id}", FIELD, d.id, d.share, "how ${d.name} plays"))
            add(Part("$MATCHUP:${d.id}", MATCHUP, d.id, d.share, "the matchup against ${d.name}"))
            add(Part("$SIDING:${d.id}", SIDING, d.id, d.share * i.postSide, "siding against ${d.name}"))
        }
        if (i.rulingsShare > 0) add(Part(RULINGS, RULINGS, i.deck, i.rulingsShare, "rulings against the field"))
        val byId = this.associateBy { it.id }
        i.chapters.forEach { (chapter, teaches) ->
            val w = byId[teaches]?.weight ?: 0.5
            add(Part("$GUIDE:$chapter", GUIDE, chapter, w, "the guide's chapter $chapter"))
        }
    }

    /** What changed between two derivations, in words for the log: parts added and gone, and weights that moved. */
    fun changes(before: List<Part>, after: List<Part>): List<String> {
        val b = before.associateBy { it.id }
        val a = after.associateBy { it.id }
        return (a.keys - b.keys).map { "new part: ${a.getValue(it).words}" } +
            (b.keys - a.keys).map { "gone: ${b.getValue(it).words}" } +
            a.keys.intersect(b.keys).filter { abs(a.getValue(it).weight - b.getValue(it).weight) >= 0.02 }
                .map { "${a.getValue(it).words}: weight ${pct(b.getValue(it).weight)} → ${pct(a.getValue(it).weight)}" }
    }

    private fun pct(x: Double) = "${(x * 100).roundToInt()} %"
}
