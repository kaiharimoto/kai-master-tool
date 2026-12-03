package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook

/**
 * Contradicting the person (Phase X, `X.md` §5.3): code cannot read meaning, so this is half a gate. Code offers the
 * person-sourced items that share a draft's kind and cards; the keeper must answer `contradicts` for each, and a `yes` with
 * no passing run of the draft is a Hold (H1) — never a Keep.
 */
object Conflicts {
    /** How alike two entries' cards must be to be offered: the share of their cards in common (Jaccard). */
    const val ALIKE = 0.5

    /** The kept items [draft] might contradict: the person's own, of its kinds, sharing its cards. At most [MOST]. */
    fun candidates(draft: Draft, stored: Playbook): List<Play> = all(draft, stored).take(MOST)

    /** How many of the person's alike items [candidates] leaves out past [MOST]: the brief says so, so the keeper can hold. */
    fun omitted(draft: Draft, stored: Playbook): Int = (all(draft, stored).size - MOST).coerceAtLeast(0)

    private fun all(draft: Draft, stored: Playbook): List<Play> {
        val after = draft.after
        val own = stored.entries.filter { BrainItems.sourceOf(it) == BrainItems.PERSON }
        // The person's own corrections (a WRONG's words) always, newest first (the independent review): a principle with no
        // cards shares neither kind nor cards with a line, and H1 must still guard their words from a draft that says otherwise.
        val corrections = own.filter(::isCorrection).filter { p -> after.none { it.id == p.id } }.sortedByDescending { it.updatedAt }
        val alike = own.filter { p ->
            !isCorrection(p) && after.any { d -> d.kind == p.kind && (d.id != p.id) && jaccard(cards(d), cards(p)) >= ALIKE }
        }
        return corrections + alike
    }

    /** A WRONG mark's words kept as the person's own entry (`Steer.correction`). */
    fun isCorrection(p: Play): Boolean = p.sources.any { it.note.startsWith(CORRECTION) }

    const val CORRECTION = "steer:"

    const val MOST = 8

    private fun cards(p: Play): Set<String> = p.allCards.map { it.lowercase() }.toSet()

    fun jaccard(a: Set<String>, b: Set<String>): Double {
        if (a.isEmpty() && b.isEmpty()) return 0.0
        return (a intersect b).size.toDouble() / (a union b).size
    }
}
