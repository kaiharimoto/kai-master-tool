package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.SeminarTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarSearch
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarSource
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarTimeline
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.seminar.Seminars
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject

/**
 * Seminars read by Ai (kai, 2026-12): `seminar_search` over every line of the seminars kept, `seminar_read` one a part at a
 * time ([SeminarTimeline.chunks]) or a stretch by its moments. Only reads; the files are the person's own on this device
 * (the text synced from the others), read off the frame thread. What the person said there is their own words in the
 * evidence ledger (`Evidence.sources`).
 */
internal class AiSeminarTools(private val h: NeueHolders) {
    /** [deck]: the deck in view, whose seminars a search reads unless another is named. */
    suspend fun run(name: String, i: JsonObject, deck: String?): MetaAnswer? {
        if (name !in SeminarTools.names) return null
        val all = withContext(Dispatchers.IO) { h.seminars.readAll().map { it.seminar } }
        return when (name) {
            "seminar_search" -> search(all, i, deck)
            "seminar_read" -> read(all, i)
            else -> null
        }
    }

    private fun search(all: List<Seminar>, i: JsonObject, deck: String?): MetaAnswer {
        val asked = ToolArgs.string(i, "deck_id")?.takeIf { it.isNotBlank() }
        val mine = when (asked) {
            "all" -> all
            null -> deck?.let { d -> all.filter { it.deck == d } } ?: all
            else -> all.filter { it.deck == asked }
        }
        val query = ToolArgs.string(i, "query").orEmpty()
        if (query.isBlank()) {
            if (mine.isEmpty()) return ok("No seminars are kept for this deck.", "No seminars")
            val list = mine.joinToString("\n") { s ->
                "- ${s.id} · ${s.deckName.ifBlank { s.deck }} · ${Seminars.day(s.startedAt)} · ${Seminars.clock(s.durationMs)} · ${Seminars.state(s, sound = false)}"
            }
            return ok("Seminars kept (newest first):\n$list", "${mine.size} seminars")
        }
        val limit = (ToolArgs.int(i, "limit") ?: 20).coerceIn(1, SeminarSearch.MOST)
        val hits = SeminarSearch.search(mine, query, limit)
        if (hits.isEmpty()) return ok("Nothing in the seminars matches “$query”.", "No hits")
        return ok(hits.joinToString("\n") { "${it.source} — ${it.text}" }, "${hits.size} hits")
    }

    private fun read(all: List<Seminar>, i: JsonObject): MetaAnswer {
        val id = ToolArgs.string(i, "id").orEmpty()
        val s = all.firstOrNull { it.id == id } ?: return fail("No seminar $id is kept here; seminar_search lists them.")
        val from = ToolArgs.string(i, "from")?.let { moment(it) ?: return fail("from is mm:ss or h:mm:ss") }
        val to = ToolArgs.string(i, "to")?.let { moment(it) ?: return fail("to is mm:ss or h:mm:ss") }
        val head = "Seminar ${s.id} · ${s.deckName.ifBlank { s.deck }} · ${Seminars.clock(s.durationMs)} · ${Seminars.state(s, sound = false)}"
        if (from != null || to != null) {
            val text = SeminarTimeline.render(s, from ?: 0L, to ?: Long.MAX_VALUE).let { if (it.length > SeminarTimeline.CHUNK) it.take(SeminarTimeline.CHUNK) + "\n… (cut: read on from a later moment)" else it }
            return ok("$head\n\n${text.ifBlank { "(nothing in that stretch)" }}", "Read ${s.id} from ${SeminarTimeline.moment(from ?: 0L)}")
        }
        val parts = SeminarTimeline.chunks(s)
        if (parts.isEmpty()) return ok("$head\n\n(nothing was said or done in it)", "Empty")
        val n = (ToolArgs.int(i, "part") ?: 1).coerceIn(1, parts.size)
        val p = parts[n - 1]
        val more = if (n < parts.size) "\n\n(part $n of ${parts.size}: write what this part taught, then read part ${n + 1})" else "\n\n(part $n of ${parts.size}: the end)"
        return ok(
            "$head\nPart $n of ${parts.size}, ${SeminarTimeline.moment(p.from)}–${SeminarTimeline.moment(p.to)}; cite as ${SeminarSource.of(s.id, p.from)} and so on.\n\n${p.text}$more",
            "Part $n of ${parts.size}",
        )
    }

    /** "mm:ss" or "h:mm:ss" as ms. */
    private fun moment(text: String): Long? = SeminarSource.parse("${SeminarSource.PREFIX}x@${text.trim()}")?.second

    private fun ok(content: String, summary: String) = MetaAnswer(content, summary)
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)
}
