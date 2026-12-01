package com.kaiharimoto.mastertool.core.ai.brain

import com.kaiharimoto.mastertool.core.ai.playbook.Play

/**
 * A card entry checked against the card itself (Phase W, W.2a; `W.md` §4.2): every card it names is one the pool knows by
 * that name and one the deck holds — main, extra or side, by card, never by artwork, through [holds]. A card this
 * version of the deck does not hold makes it STALE (cut since, never refuted); one the pool does not know, a name to fix. Otherwise it is SHOWN by the card's own
 * data — its words beyond the names stay said until a run measures them (a role, by the Mapper's starter table).
 */
object CardCheck {
    data class Reading(val state: BrainState, val why: String)

    /**
     * [p]'s cards read by [known] (the pool knows the name) and [holds] (the deck holds that card, any artwork); null when
     * [p] is not a card entry.
     */
    fun read(p: Play, known: (String) -> Boolean, holds: (String) -> Boolean): Reading? {
        if (p.kind != Play.Kind.CARD) return null
        val named = p.allCards.distinct()
        if (named.isEmpty()) return Reading(BrainState.SAID, "it names no card")
        val unknown = named.filterNot(known)
        if (unknown.isNotEmpty()) return Reading(BrainState.UNCHECKABLE, "no card is called " + unknown.joinToString(", "))
        // A card this version of the deck does not hold (main, extra or side) is out of date, not refuted: cut since, or
        // written of another version (the review of 2aeebc15).
        val absent = named.filterNot(holds)
        if (absent.isNotEmpty()) return Reading(BrainState.STALE, absent.joinToString(", ") + " not in this version of the deck")
        return Reading(BrainState.SHOWN, "the deck holds " + named.joinToString(", ") + "; the rest of what it says is not measured yet")
    }
}
