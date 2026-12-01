package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import kotlinx.serialization.json.Json

/**
 * Sleep's part 2, Find (W.3a; `W.md` §8.1–8.2), by code alone: entries that say the same thing word for word (their
 * sources, dates, confidence and check aside) proposed as one, and items that matter least proposed cold. Every proposal
 * still goes through [SleepGate] before the person sees it.
 *
 * What Find never proposes (the review of the W.3 plan): a pinned item; a CONTRADICTED one, merged away or cooled — a
 * refutation is what stops Ai learning a wrong line again; a CHECKED or MEASURED one cooled; the last warm item covering a
 * card, a matchup or a kind cooled.
 */
object SleepFind {
    /** Untouched this long, an item of little weight may cool. */
    const val COLD_AFTER_DAYS = 60L

    private val json = Json { encodeDefaults = true }

    fun propose(view: BrainView, now: Long, from: Int = 1): List<SleepOp> {
        val merges = merges(view, from)
        val mergedAway = merges.flatMap { m -> m.ids.filter { it != m.into } }.toSet()
        return merges + cools(view, now, from + merges.size, mergedAway)
    }

    /** What an entry says, with what Sleep may combine taken off: its id, sources, date, confidence and check. */
    fun content(p: Play): String = json.encodeToString(Play.serializer(), p.copy(id = "", sources = emptyList(), updatedAt = 0, confidence = Play.Confidence.STATED, check = null))

    private fun merges(view: BrainView, from: Int): List<SleepOp> {
        val book = view.book
        val order = book.entries.withIndex().associate { it.value.id to it.index }
        return book.entries
            .filter { p -> "p:${p.id}" !in view.marks.pinned && view.states["p:${p.id}"] != BrainState.CONTRADICTED }
            .groupBy(::content)
            .values.filter { it.size > 1 }
            .mapIndexed { i, group ->
                // The successor: the best-known of them (a run proves it), then the oldest, so links to it are the likeliest.
                val into = group.maxWith(compareBy<Play>({ weight(view.states["p:${it.id}"]) }, { if (it.checked) 1 else 0 }, { -(order[it.id] ?: 0) }))
                SleepOp(
                    from + i, SleepOp.MERGE, group.map { "p:${it.id}" }, "p:${into.id}",
                    "${group.size} entries say the same, word for word: kept as ${into.id}, every source carried",
                    group.associate { "p:${it.id}" to SleepRev.of(it) }, group,
                )
            }
    }

    private fun cools(view: BrainView, now: Long, from: Int, mergedAway: Set<String>): List<SleepOp> {
        val book = view.book
        val warm = book.entries.filter { "p:${it.id}" !in view.marks.cold && "p:${it.id}" !in mergedAway }.toMutableList()
        val out = ArrayList<SleepOp>()
        val candidates = warm.filter { p ->
            val id = "p:${p.id}"
            val state = view.states[id]
            id !in view.marks.pinned && state in COOLABLE && p.updatedAt > 0 && now - p.updatedAt >= COLD_AFTER_DAYS * DAY &&
                importance(p, state, view.sources[id], now) < COOL_BELOW
        }.sortedBy { it.updatedAt }
        for (p in candidates) {
            val rest = warm.filter { it.id != p.id }
            if (lastCovering(p, rest) != null) continue
            warm.removeAll { it.id == p.id }
            out += SleepOp(from + out.size, SleepOp.COOL, listOf("p:${p.id}"), why = "said, untouched since ${days(now - p.updatedAt)} days, and others cover its cards", revs = mapOf("p:${p.id}" to SleepRev.of(p)), before = listOf(p))
        }
        return out
    }

    /**
     * What [p] alone covers among [warm]: a card no other warm entry names, its matchup, or its kind; null when others cover
     * all of it. The floor that keeps a rare opponent's only note through the months it is never shown.
     */
    fun lastCovering(p: Play, warm: List<Play>): String? {
        val card = p.allCards.firstOrNull { c -> warm.none { o -> o.allCards.any { it.equals(c, ignoreCase = true) } } }
        if (card != null) return "the only entry about $card"
        val against = p.againstId.ifBlank { p.against }.trim()
        if (against.isNotEmpty() && warm.none { o -> o.againstId.ifBlank { o.against }.trim().equals(against, ignoreCase = true) }) return "the only entry against $against"
        if (warm.none { it.kind == p.kind }) return "the only ${p.kind.word}"
        return null
    }

    /** `state + whose word + recency` (W.md §8.2; use counts join when they exist): low is cool. */
    fun importance(p: Play, state: BrainState?, source: String?, now: Long): Int =
        weight(state) + (if (source == BrainItems.PERSON) 2 else 0) + (if (p.updatedAt > 0 && now - p.updatedAt < COLD_AFTER_DAYS * DAY) 3 else 0)

    fun weight(s: BrainState?): Int = when (s) {
        BrainState.CHECKED -> 5
        BrainState.MEASURED -> 4
        BrainState.SHOWN -> 3
        BrainState.STALE, BrainState.UNCHECKABLE -> 2
        BrainState.SAID, null -> 1
        BrainState.CONTRADICTED -> 0
    }

    private val COOLABLE = setOf(BrainState.SAID, BrainState.STALE, BrainState.UNCHECKABLE)
    private const val COOL_BELOW = 3
    const val DAY = 86_400_000L

    private fun days(ms: Long) = ms / DAY
}
