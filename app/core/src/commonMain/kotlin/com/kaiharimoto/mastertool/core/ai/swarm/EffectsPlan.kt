package com.kaiharimoto.mastertool.core.ai.swarm

/**
 * The field's effects (Phase X, `X.md` §13, P4): which field cards' effects a campaign may have written today, within its
 * [EffectsBudget] and only once the person asked (their start, recorded in `effects/asked.json`) and the profile's
 * `writeEffects` is Allow. Ordered by the checks each card unblocks.
 */
object EffectsPlan {
    /** One card with no written effect, and how many checks it blocks. */
    data class Card(val id: Int, val name: String, val unblocks: Int)

    /**
     * The cards to write now: none unless [asked] and [allowed]; else the most-unblocking first, at most the day's budget
     * left after [writtenToday], and the whole budget left after [writtenTotal] (0 total is "the whole field").
     */
    fun next(cards: List<Card>, budget: EffectsBudget, writtenToday: Int, writtenTotal: Int, asked: Set<Int>, allowed: Boolean): List<Card> {
        if (!allowed) return emptyList()
        val day = (budget.perDay - writtenToday).coerceAtLeast(0)
        val total = if (budget.total <= 0) Int.MAX_VALUE else (budget.total - writtenTotal).coerceAtLeast(0)
        return cards.filter { it.id in asked }.sortedWith(compareByDescending<Card> { it.unblocks }.thenBy { it.id }).take(minOf(day, total))
    }

    /** The start card's line (§13): what the person is asked to say yes to. */
    fun words(cards: Int, decks: Int, dollars: Double?): String =
        "Write the effects of $cards cards across $decks field decks" + (dollars?.let { ", about $" + ((it * 100).toLong() / 100.0) } ?: ", at a cost the app cannot price")
}
