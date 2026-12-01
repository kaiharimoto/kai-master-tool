package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.duel.ai.DuelGuide

/**
 * "Compact but not degraded", the probes (W.3a; `W.md` §8.3): drawn and scored in part 0, before anything changes, and
 * frozen in the sleep's record. Nothing a sweep reads carries them, so a sweep cannot tidy towards its test.
 *
 * - **Recall at the table**: every checked, measured or shown entry that names a card, at a position whose hand holds its
 *   needs (else its cards), against its matchup and going its way — scored by the cue's own function,
 *   `DuelGuide.playbook` → `PlaybookSearch.relevant`, at the cue's budget, untouched: the entry (or the entry that holds it
 *   now) is in the block.
 * - **Recall in chat**: each item's kind and cards as a `brain_search` query; it (or its successor) in the top five.
 *
 * Only probes that pass before are kept: a probe measures what the brain could do, and a sleep may not lose it.
 */
object SleepProbes {
    const val TOP = 5
    private val SHOWN_AT_TABLE = setOf(BrainState.CHECKED, BrainState.MEASURED, BrainState.SHOWN)

    fun draw(view: BrainView, items: List<BrainItem>): Probes {
        val table = view.book.entries.filter { view.states["p:${it.id}"] in SHOWN_AT_TABLE && it.allCards.isNotEmpty() }
            .map(::position)
            .filter { table(view, it) }
        val chat = items.filter { it.cards.isNotEmpty() || it.title.isNotBlank() }
            .map { ChatProbe(it.id, query(it)) }
            .filter { chat(view, items, it) }
        return Probes(table, chat)
    }

    fun position(p: Play): TableProbe = TableProbe(
        "p:${p.id}",
        (if (p.kind == Play.Kind.LINE && p.needs.isNotEmpty()) p.needs else p.allCards.toList()).take(6),
        p.againstId.ifBlank { null },
        when (p.going) {
            Play.Going.FIRST -> true
            Play.Going.SECOND -> false
            Play.Going.EITHER -> null
        },
    )

    private fun query(it: BrainItem): String = (listOf(it.kind) + it.cards.take(4)).joinToString(" ").ifBlank { it.title }

    /** Whether [probe]'s entry, or the one holding it now, is in the cue's playbook block at the position. */
    fun table(view: BrainView, probe: TableProbe): Boolean {
        val id = view.book.forward(SleepOps.raw(probe.id))
        val p = view.book.entry(id) ?: return false
        val block = DuelGuide.playbook(view.book, PlaybookSearch.Position(hand = probe.hand, against = probe.against, first = probe.first))
        return PlaybookSearch.render(p, compact = true) in block
    }

    fun chat(view: BrainView, items: List<BrainItem>, probe: ChatProbe): Boolean {
        val want = forwardItem(view, probe.id)
        return BrainItems.search(items, probe.query).take(TOP).any { it.id == want }
    }

    /** An item's id after forwards: a playbook entry's successor, or a guide entry's. */
    fun forwardItem(view: BrainView, id: String): String = when {
        id.startsWith("p:") -> "p:" + view.book.forward(SleepOps.raw(id))
        else -> {
            var at = id
            val seen = HashSet<String>()
            while (true) {
                val next = view.marks.guideForwards[at] ?: break
                if (!seen.add(at)) break
                at = next
            }
            at
        }
    }

    /** What a view scores: the frozen probes that pass, and its size. */
    fun score(view: BrainView, items: List<BrainItem>, probes: Probes): SleepScores = SleepScores(
        table = probes.table.count { table(view, it) },
        chat = probes.chat.count { chat(view, items, it) },
        entries = view.book.entries.size,
        warm = view.book.entries.count { "p:${it.id}" !in view.marks.cold },
        playbookChars = view.book.entries.sumOf { it.title.length + it.body.length },
        guideChars = view.guide.sumOf { it.length },
    )
}
