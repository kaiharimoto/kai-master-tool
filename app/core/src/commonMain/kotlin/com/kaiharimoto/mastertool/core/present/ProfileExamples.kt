package com.kaiharimoto.mastertool.core.present

import com.kaiharimoto.mastertool.core.hand.HandConstraint
import com.kaiharimoto.mastertool.core.hand.HandOdds
import com.kaiharimoto.mastertool.core.hand.HandQuery
import kotlinx.serialization.Serializable
import kotlin.math.roundToInt

/** A successful first resolution, leaving one Xyz banished. No other Extra Deck movements assumed. */
@Serializable
data class PriorCannons(val total: Int, val target: Int)

/** Every displayed print has a job. A spare rank is a return candidate, never a fresh payment. */
data class CannonsExample(
    val pair: List<Int>, val rank: Int, val fusion: Int, val level: Int,
    val spare: Int? = null, val returnRank: Int = rank,
)

fun ProfileInputs.example(
    total: Int, target: Int, prior: PriorCannons? = null, focus: Int? = null,
): CannonsExample? {
    if (total !in 1..100 || target !in 1..13) return null
    val earlier = prior?.let { example(it.total, it.target) ?: return null }
    val alreadyOut = earlier?.pair?.last()
    val returnRank = earlier?.rank ?: (total - target)
    val level = target - returnRank
    val fusions = cannons.levels[level]?.mapNotNull { it.first.toIntOrNull() } ?: return null
    val fusion = focus?.takeIf { it in fusions } ?: fusions.firstOrNull() ?: return null
    if ((total - level) % 2 != 0) return null
    val rank = (total - level) / 2
    val pool = cannons.ranks[rank]?.flatMap { (id, n) -> List(n) { id.toInt() } }?.toMutableList() ?: return null
    if (alreadyOut != null) pool.remove(alreadyOut)
    if (pool.size < 2) return null
    if (focus != null && focus != fusion) {
        if (!pool.remove(focus)) return null
        pool.add(0, focus)
    }
    return CannonsExample(pool.take(2), rank, fusion, level, alreadyOut, returnRank)
}

/**
 * One copy of the first named card alongside any of the remaining distinct prints.
 * The number only describes co-occurrence. There is no simulated combo or assumed effect.
 */
data class OpeningPair(val first: Int, val second: Int, val hand: Int, val deckSize: Int, val percent: String)

fun ProfileInputs.openingPair(ids: List<Int>, hand: Int): OpeningPair {
    require(hand in 5..6 && deck.main.size >= hand) { "Count the first five or six cards of a complete hand." }
    require(ids.size in 2..5 && ids.distinct().size == ids.size && ids.all { it in deck.main }) {
        "Choose a Main Deck card and 1 to 4 different Main Deck partners."
    }
    val a = deck.main.count { it == ids.first() }
    val b = deck.main.count { it in ids.drop(1) }
    val probability = HandOdds.probability(mapOf("A" to a, "B" to b), deck.main.size, hand,
        HandQuery(listOf(HandConstraint("A", 1, hand), HandConstraint("B", 1, hand))))
    val tenths = (probability * 1000).roundToInt()
    val percent = when {
        tenths == 0 && probability > 0 -> "<0.1%"
        tenths == 1000 && probability < 0.999999999999 -> ">99.9%"
        else -> "${tenths / 10}.${tenths % 10}%"
    }
    return OpeningPair(a, b, hand, deck.main.size, percent)
}

/** All achievable totals for this monster with an untouched Extra Deck, including internal gaps. */
fun ProfileInputs.countsAgainst(target: Int): List<Pair<Int, CannonsExample?>> {
    if (target !in 1..13) return emptyList()
    val totals = cannons.splits(target).filter { it.paid }.map { it.n }
    if (totals.isEmpty()) return emptyList()
    return (totals.first()..totals.last()).map { it to example(it, target) }
}
