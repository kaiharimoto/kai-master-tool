package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.duel.search.LineHint

/**
 * A playbook's lines as the search reads them (wave 1, 2026-11; `PlaybookOrder`): each line's needs and its steps' cards by
 * passcode, sure only when a run proved it as it stands ([Play.checked]): a checked line's cards are tried before an
 * unchecked one's, and with [of]'s `checkedOnly` the unchecked are left out (Phase W's W.5 reads checked lines). Named apart
 * from the search's `Prior`, which is a guess at the other seat's hidden cards; these are the seat's own notes on its deck.
 *
 * A line is left out when a card it needs is no card [byName] knows (a hand can never be seen to hold it) or none of its
 * steps' cards is; a step whose card is no card is skipped. Names are the printed names the playbook keeps (`PlaybookNames`).
 */
object LineHints {
    /**
     * [book]'s lines: [byName] a printed name's passcode (the card pool), [canonical] the one every printing of it shares;
     * [checkedOnly] keeps only the lines a run proved.
     */
    fun of(book: Playbook, byName: (String) -> Int?, canonical: (Int) -> Int = { it }, checkedOnly: Boolean = false): List<LineHint> =
        book.entries.filter { it.kind == Play.Kind.LINE && (!checkedOnly || it.checked) }.mapNotNull { p ->
            val needs = p.needs.map { it.trim() }.filter { it.isNotEmpty() }.map { n -> byName(n)?.let(canonical) ?: return@mapNotNull null }
            if (needs.isEmpty()) return@mapNotNull null
            val cards = p.steps.mapNotNull { s -> s.card.trim().takeIf { it.isNotEmpty() }?.let(byName)?.let(canonical) }
            if (cards.isEmpty()) return@mapNotNull null
            LineHint(needs, cards, sure = p.checked)
        }
}
