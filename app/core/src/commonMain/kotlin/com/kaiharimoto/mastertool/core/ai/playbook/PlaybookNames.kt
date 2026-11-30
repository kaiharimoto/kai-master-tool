package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.vision.NameMatch

/**
 * The card names an entry is written with, read as the cards they mean (wave 1, 2026-11, the red team's finding 7). The
 * table finds a line by the names in its needs ([PlaybookSearch.relevant]), exactly, so a line written with "Ash" or
 * "Imperm" — as authors write them — never came up as one the hand could start. A name that is a card's stays; one that
 * means exactly one card of the cards near the entry (the deck in view, its matchup's deck, the playbook's own) is written
 * as that card's printed name; anything else is kept as written and said, never a reason to refuse the entry.
 */
object PlaybookNames {
    sealed interface Read {
        val written: String
    }

    /** A card's own name, as printed. */
    data class Exact(override val written: String, val name: String) : Read

    /** A short name, nickname or initials that mean one card of those near it. */
    data class Resolved(override val written: String, val name: String) : Read

    /** No card, or more than one: kept as written. [nearest] are the likeliest, for the answer. */
    data class Unknown(override val written: String, val nearest: List<String>) : Read

    /**
     * [written] read as a card. [exact] is the printed name of the card whose name it is, of every card there is; [near]
     * are the cards it most likely means; [all] every card's name, for the nearest guesses when nothing is sure.
     */
    fun read(written: String, exact: (String) -> String?, near: Collection<String>, all: () -> Sequence<String> = { emptySequence() }): Read {
        val w = written.trim()
        exact(w)?.let { return Exact(w, it) }
        val n = NameMatch.normal(w)
        if (n.length < 2) return Unknown(w, emptyList())
        val words = n.split(' ')
        val pool = near.filter { it.isNotBlank() }.distinctBy { NameMatch.normal(it) }
        // Initials: "cbtg" is Called by the Grave.
        if (words.size == 1 && n.length >= 3) {
            val byInitials = pool.filter { initials(it) == n }
            if (byInitials.size == 1) return Resolved(w, byInitials.single())
        }
        // Every word of it begins a word of the name, in order: "ash" in Ash Blossom, "imperm" in Infinite Impermanence.
        // A name it begins comes before one it only appears in ("Ash" is Ash Blossom before Snake-Eye Ash).
        if (n.replace(" ", "").length >= 3) {
            val byWords = pool.filter { startsWords(words, NameMatch.normal(it).split(' ')) }
            val leading = byWords.filter { NameMatch.normal(it).startsWith(words[0]) }
            if (leading.size == 1) return Resolved(w, leading.single())
            if (leading.isEmpty() && byWords.size == 1) return Resolved(w, byWords.single())
            if (byWords.size > 1) return Unknown(w, (leading + byWords).distinct().take(3))
        }
        // Misspelled: one card of those near it scores sure, clearly above the next.
        val scored = pool.map { it to NameMatch.score(w, it) }.filter { it.second >= NameMatch.SURE }.sortedByDescending { it.second }
        if (scored.size == 1 || (scored.size > 1 && scored[0].second - scored[1].second >= 0.08)) return Resolved(w, scored[0].first)
        val nearest = (pool.map { it to NameMatch.score(w, it) }.filter { it.second > 0.5 }.sortedByDescending { it.second }.map { it.first } +
            NameMatch.best(w, all()).map { it.name }).distinct().take(3)
        return Unknown(w, nearest)
    }

    /** Whether each of [words] begins a word of [name]'s, in order, each word of the name used once. */
    fun startsWords(words: List<String>, name: List<String>): Boolean {
        var j = 0
        for (w in words) {
            while (j < name.size && !name[j].startsWith(w)) j++
            if (j == name.size) return false
            j++
        }
        return true
    }

    private fun initials(name: String): String = NameMatch.normal(name).split(' ').filter { it.isNotEmpty() }.joinToString("") { it.take(1) }

    /** An entry's card names read: the [draft] with what resolved written as printed, and every name read (for the answer). */
    fun apply(draft: PlaybookEdits.Draft, read: (String) -> Read): Pair<PlaybookEdits.Draft, List<Read>> {
        val seen = LinkedHashMap<String, Read>()
        fun one(name: String): String {
            if (name.isBlank()) return name
            val r = seen.getOrPut(name.trim()) { read(name) }
            return when (r) {
                is Exact -> r.name
                is Resolved -> r.name
                is Unknown -> name.trim()
            }
        }
        val out = draft.copy(
            cards = draft.cards?.map(::one),
            needs = draft.needs?.map(::one),
            steps = draft.steps?.map { s -> if (s.card.isBlank()) s else s.copy(card = one(s.card)) },
        )
        return out to seen.values.toList()
    }

    /** What reading the names did, in words for the model: what was rewritten and what was not a card; "" when all were exact. */
    fun words(reads: List<Read>): String {
        val fixed = reads.filterIsInstance<Resolved>()
        val unknown = reads.filterIsInstance<Unknown>()
        if (fixed.isEmpty() && unknown.isEmpty()) return ""
        return buildString {
            if (fixed.isNotEmpty()) append(" Names written as printed: " + fixed.joinToString("; ") { "“${it.written}” → ${it.name}" } + ".")
            if (unknown.isNotEmpty()) {
                append(
                    " Not a card's name, kept as written — the table finds a line by its cards' exact names, so name the card: " +
                        unknown.joinToString("; ") { u -> "“${u.written}”" + if (u.nearest.isEmpty()) "" else " (did you mean ${u.nearest.joinToString(" / ")}?)" } + ".",
                )
            }
        }
    }

    /** The names an entry is written with that are no card's (for playbook_gaps): its cards, needs and steps. */
    fun unknown(play: Play, isCard: (String) -> Boolean): List<String> =
        (play.cards + play.needs + play.steps.map { it.card }).map { it.trim() }.filter { it.isNotBlank() && !isCard(it) }.distinct()
}
