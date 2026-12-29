package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection

/**
 * What a draft is, as its advisor is told (B1392): the job its unit was given, by the unit's kind and the deck it was about, and
 * what the draft holds. Every draft was said to be a study of the deck's lines, whatever it was, so a matchup was weighed as a
 * line the engine had run.
 */
object UnitJob {
    /** The job of a unit of [kind] (a campaign's word for it, "" for one begun by hand), about the deck called [against]. */
    fun words(kind: String, against: String = ""): String {
        val them = against.ifBlank { "a deck of the field" }
        return when (kind) {
            "", "study-line" -> "Study the deck's lines for its playbook (a study-line unit)."
            "opponent-read" -> "Read how $them plays, for this deck's playbook (an opponent-read unit)."
            "matchup-study" -> "Study the matchup against $them: how to win it going first and second, and what to side (a matchup-study unit)."
            SeminarCite.SEMINAR_READ -> "Read a part of the owner's seminar and write down what it teaches, each entry quoting it (a seminar-read unit)."
            else -> "Study the deck for its playbook (a $kind unit)."
        }
    }

    /** "2 matchups, 1 line": the entries of [draft] by kind, in the kinds' own order. */
    fun holds(draft: Draft): String =
        draft.after.groupingBy { it.kind }.eachCount().toList().sortedBy { it.first.ordinal }
            .joinToString { (kind, n) -> "$n ${kind.word}${if (n == 1) "" else "s"}" }.ifEmpty { "nothing that can be read" }

    /** [deck] for the brief, a line a section, each card once with its copies; a card [name] does not know stands by its number. */
    fun list(deck: Deck, name: (CardId) -> String?): List<String> = DeckSection.entries.map { section ->
        val ids = deck[section]
        "- ${section.displayName} (${ids.size}): " +
            ids.groupingBy { name(it) ?: "#${it.value}" }.eachCount().entries.joinToString { (card, n) -> "$n $card" }.ifEmpty { "none" }
    }
}
