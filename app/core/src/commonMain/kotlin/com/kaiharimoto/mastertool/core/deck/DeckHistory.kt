package com.kaiharimoto.mastertool.core.deck

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection

/**
 * One step of the undo history, in words (kai, 1.0.17: "a history button so the
 * user can see the list of changes they've made"). The undo stack keeps whole
 * decks, not edits, so what a step *was* is read back off the two decks either
 * side of it: cards in, cards out, a card moved between sections, a section
 * reordered — or, when the cards did not change, the groups or the deck itself.
 */
object DeckHistory {

    fun describe(
        before: Deck,
        after: Deck,
        groupsChanged: Boolean,
        deckChanged: Boolean,
        /** Only the hand goals moved (touch swarm, rec 22): they travel with the groups' snapshot. */
        goalsChanged: Boolean = false,
        name: (CardId) -> String?,
    ): String {
        fun n(id: CardId) = name(id) ?: id.value.toString()
        if (deckChanged) return if (after.totalCards == 0) "Started a new deck" else "Opened a deck of ${after.totalCards}"
        val gained = mutableListOf<Pair<CardId, DeckSection>>()
        val lost = mutableListOf<Pair<CardId, DeckSection>>()
        DeckSection.entries.forEach { s ->
            val b = before[s].groupingBy { it }.eachCount()
            val a = after[s].groupingBy { it }.eachCount()
            (b.keys + a.keys).forEach { id ->
                val d = (a[id] ?: 0) - (b[id] ?: 0)
                repeat(maxOf(d, 0)) { gained += id to s }
                repeat(maxOf(-d, 0)) { lost += id to s }
            }
        }
        // An alternate artwork has a passcode of its own and is the same card, by the one name of both (B21).
        fun same(a: CardId, b: CardId) = name(a).let { it != null && it == name(b) }
        // A card out of one section and into another is a move.
        val moves = mutableListOf<Triple<CardId, DeckSection, DeckSection>>()
        val artworks = mutableListOf<Pair<CardId, DeckSection>>()
        fun moved(alike: (CardId, CardId) -> Boolean) = lost.toList().forEach { out ->
            val into = gained.firstOrNull { alike(it.first, out.first) && it.second != out.second } ?: return@forEach
            moves += Triple(into.first, out.second, into.second)
            lost.remove(out)
            gained.remove(into)
        }
        moved { a, b -> a == b }
        lost.toList().forEach { out ->
            val into = gained.firstOrNull { it.second == out.second && same(it.first, out.first) } ?: return@forEach
            artworks += into
            lost.remove(out)
            gained.remove(into)
        }
        moved(::same)
        val parts = buildList {
            moves.groupBy { it }.forEach { (m, all) -> add("${count(all.size)}${n(m.first)} to ${m.third.displayName.lowercase()}") }
            gained.groupBy { it }.forEach { (g, all) -> add("+ ${count(all.size)}${n(g.first)}${where(g.second)}") }
            lost.groupBy { it }.forEach { (l, all) -> add("− ${count(all.size)}${n(l.first)}${where(l.second)}") }
            artworks.groupBy { it }.forEach { (a, all) -> add("Another artwork of ${count(all.size)}${n(a.first)}${where(a.second)}") }
        }
        return when {
            parts.isNotEmpty() && moves.isNotEmpty() && gained.isEmpty() && lost.isEmpty() && artworks.isEmpty() && parts.size == 1 -> "Moved ${parts[0]}"
            parts.size == 1 -> parts[0]
            parts.size > 1 -> "${parts[0]}, and ${parts.size - 1} more"
            DeckSection.entries.any { before[it] != after[it] } -> "Reordered the ${DeckSection.entries.first { before[it] != after[it] }.displayName.lowercase()} deck"
            goalsChanged -> "Changed the hand goals"
            groupsChanged -> "Changed the groups"
            else -> "No change"
        }
    }

    /**
     * Where the copy an add put into [section] landed (touch swarm, rec 15): the
     * first slot at which [before] and [after] disagree, or the end. Null when the
     * section did not grow, which is an add the deck refused.
     */
    fun addedAt(before: List<CardId>, after: List<CardId>): Int? {
        if (after.size != before.size + 1) return null
        val i = before.indices.firstOrNull { before[it] != after[it] }
        return i ?: before.size
    }

    private fun count(n: Int) = if (n > 1) "$n× " else ""

    private fun where(s: DeckSection) = if (s == DeckSection.MAIN) "" else " (${s.displayName.lowercase()})"
}
