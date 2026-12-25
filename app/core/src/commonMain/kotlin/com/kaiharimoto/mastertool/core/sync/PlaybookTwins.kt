package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds

/**
 * Two different entries of a playbook under one id, told apart before the two sides are merged (B400): builds before
 * [PlaybookIds] numbered new entries on each device alone, so two that learned at once both have a `line-7`. The newer keeps the id,
 * the other gets one of its own, both the same whichever device merges, and every later merge knows the moved one again.
 */
internal object PlaybookTwins {
    data class Sides(val base: Playbook?, val mine: Playbook, val theirs: Playbook)

    fun apart(base: Playbook?, mine: Playbook, theirs: Playbook): Sides {
        var b = base
        var m = mine
        var t = theirs
        for (id in mine.entries.map { it.id }.filter(PlaybookIds::shared)) {
            val x = m.at(id) ?: continue
            val y = t.at(id) ?: continue
            if (PlaybookIds.same(x, y)) continue
            val was = b?.at(id)
            // Told apart by an earlier merge, on one side or on both: what still has the old id follows.
            val xNow = moved(x, was, t)
            val yNow = moved(y, was, m)
            if (xNow != null || yNow != null) {
                if (xNow != null) m = m.renamed(id, xNow)
                if (yNow != null) t = t.renamed(id, yNow)
                // Neither side took out what had the id: it is not to be read as gone.
                b = b?.let { if (xNow != null) it.renamed(id, xNow) else it.without(id) }
                continue
            }
            // One entry changed on either side is one both had, or, with nothing known of before, reads as one: the same
            // title, and a source in common, since an entry's sources are only ever added to.
            if (was != null || (b == null && one(x, y))) continue
            // The newer keeps the id, as builds before this one leave it there.
            val older = minOf(x, y, compareBy<Play> { it.updatedAt }.thenBy { SyncMerges.written(it) })
            if (older === x) m = m.renamed(id, PlaybookIds.apart(x)) else t = t.renamed(id, PlaybookIds.apart(y))
        }
        return Sides(b, m, t)
    }

    /**
     * The id [entry] has in [other], where a merge told it apart from the entry that kept its id; null when none did. It is
     * known by its words, now or as both had it. One edited before it met the other again is known by neither and stays
     * beside its older words: two versions, and nothing lost.
     */
    private fun moved(entry: Play, was: Play?, other: Playbook): String? =
        listOfNotNull(entry, was).map(PlaybookIds::apart).firstOrNull { other.at(it) != null }

    private fun one(a: Play, b: Play): Boolean {
        fun refs(p: Play) = p.sources.map { it.ref.trim().lowercase() }.toSet()
        return a.kind == b.kind && PlaybookEdits.same(a.title, b.title) &&
            (a.sources.isEmpty() || b.sources.isEmpty() || (refs(a) intersect refs(b)).isNotEmpty())
    }

    private fun Playbook.at(id: String) = entries.lastOrNull { it.id == id }

    private fun Playbook.without(id: String) = copy(entries = entries.filter { it.id != id })

    /** The entry [id] called [to], and what Sleep merged into it with it; let go of where [to] is there already. */
    private fun Playbook.renamed(id: String, to: String): Playbook {
        val there = at(to) != null
        return copy(
            entries = entries.mapNotNull { if (it.id != id) it else if (there) null else it.copy(id = to) },
            forwards = forwards.mapValues { (_, v) -> if (v == id) to else v },
        )
    }
}
