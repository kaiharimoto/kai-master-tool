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
        val (known, follows) = follow(base, mine, theirs)
        var (b, m, t) = known
        for (id in m.entries.map { it.id }.filter(PlaybookIds::shared)) {
            val x = m.at(id) ?: continue
            val y = t.at(id) ?: continue
            if (PlaybookIds.same(x, y)) continue
            val was = b?.at(id)
            // Told apart by an earlier merge, on one side or on both: what still has the old id follows.
            val xNow = moved(x, t)
            val yNow = moved(y, m)
            if (xNow != null || yNow != null) {
                if (xNow != null) m = m.renamed(id, xNow)
                if (yNow != null) t = t.renamed(id, yNow)
                // Neither side took out what had the id: it is not to be read as gone.
                b = b?.let { if (xNow != null) it.renamed(id, xNow) else it.without(id) }
                continue
            }
            // One entry changed on either side is one both had: changed on both to two titles, it may be another's by now, and
            // both stay. With nothing known of before it reads as one by the same title, and a source in common, since an
            // entry's sources are only ever added to.
            if (if (was != null) !parted(x, y, was) else (b == null || id in follows) && one(x, y)) continue
            // The newer keeps the id, as builds before this one leave it there.
            val older = minOf(x, y, compareBy<Play> { it.updatedAt }.thenBy { SyncMerges.written(it) })
            if (older === x) m = m.renamed(id, PlaybookIds.apart(x)) else t = t.renamed(id, PlaybookIds.apart(y))
            b = b?.without(id)
        }
        return Sides(b, m, t)
    }

    /**
     * What both had, under the id a side has it by now: told apart there from another that took its old id. Where it was taken
     * out or merged away on one side meanwhile, that is said of it and never of the other. With the ids it no longer has.
     */
    private fun follow(base: Playbook?, mine: Playbook, theirs: Playbook): Pair<Sides, Set<String>> {
        var b = base ?: return Sides(null, mine, theirs) to emptySet()
        var m = base.strangers(theirs, mine)
        var t = base.strangers(mine, theirs)
        val follows = HashSet<String>()
        for (was in base.entries.filter { PlaybookIds.shared(it.id) }) {
            val id = was.id
            val x = m.at(id)
            val y = t.at(id)
            val now = listOfNotNull(newId(was, t, base), newId(was, m, base)).minOrNull()
            // No sign of it is left, and what has its id on the only side that has one is another's.
            val alone = now == null && (x == null) != (y == null) && !PlaybookEdits.same((x ?: y)!!.title, was.title)
            val to = now ?: if (alone) PlaybookIds.apart(was) else continue
            // It has the new id where it has the old one still, or was merged away; what took its id keeps it.
            if (if (alone) x == null else m.at(to) == null && its(was, x, y)) m = m.renamed(id, to)
            if (if (alone) y == null else t.at(to) == null && its(was, y, x)) t = t.renamed(id, to)
            b = b.renamed(id, to)
            follows += id
        }
        return Sides(b, m, t) to follows
    }

    /**
     * [other] with an id of its own for each entry [one] cannot mean by its forwards: Sleep merged away there what never left
     * that device, or into it, and what has its old id here is another's. Told of the base both started from.
     */
    private fun Playbook.strangers(one: Playbook, other: Playbook): Playbook =
        (one.forwards.keys + one.forwards.values).filter { PlaybookIds.shared(it) && at(it) == null && it !in forwards && one.at(it) == null && it !in other.forwards }
            .fold(other) { o, id -> o.at(id)?.let { o.renamed(id, PlaybookIds.apart(it)) } ?: o }

    /** Whether [own], what one side has under the id of [was], is that entry still and not the [other] side's; or is none at all. */
    private fun its(was: Play, own: Play?, other: Play?) =
        own == null || PlaybookEdits.same(own.title, was.title) || other == null || !PlaybookEdits.same(own.title, other.title)

    /**
     * The id [was] has in [other] since it was told apart there: known by its words, or, edited since, by its title and its
     * number. Null when it was not.
     */
    private fun newId(was: Play, other: Playbook, base: Playbook): String? {
        moved(was, other)?.let { if (base.at(it) == null) return it }
        if (other.at(was.id)?.let { PlaybookEdits.same(it.title, was.title) } == true) return null
        return other.entries.lastOrNull { "-x-" in it.id && PlaybookIds.plain(it.id) == was.id && PlaybookEdits.same(it.title, was.title) && base.at(it.id) == null }?.id
    }

    /**
     * The id [entry] has in [other], where a merge told it apart from the entry that kept its id; null when none did. It is
     * known by its words. One edited before it met the other again is not, and stays beside its older words: two versions, and
     * nothing lost.
     */
    private fun moved(entry: Play, other: Playbook): String? = PlaybookIds.apart(entry).takeIf { other.at(it) != null }

    private fun parted(a: Play, b: Play, was: Play) =
        !PlaybookIds.same(a, was) && !PlaybookIds.same(b, was) && !PlaybookEdits.same(a.title, b.title)

    private fun one(a: Play, b: Play): Boolean {
        fun refs(p: Play) = p.sources.map { it.ref.trim().lowercase() }.toSet()
        return a.kind == b.kind && PlaybookEdits.same(a.title, b.title) &&
            (a.sources.isEmpty() || b.sources.isEmpty() || (refs(a) intersect refs(b)).isNotEmpty())
    }

    private fun Playbook.at(id: String) = entries.lastOrNull { it.id == id }

    private fun Playbook.without(id: String) = copy(entries = entries.filter { it.id != id })

    /** The entry [id] called [to], and with it what Sleep merged into it, or it into; let go of where [to] is there already. */
    private fun Playbook.renamed(id: String, to: String): Playbook {
        val there = at(to) != null
        return copy(
            entries = entries.mapNotNull { if (it.id != id) it else if (there) null else it.copy(id = to) },
            forwards = forwards.entries.associate { (k, v) -> (if (k == id) to else k) to (if (v == id) to else v) },
        )
    }
}
