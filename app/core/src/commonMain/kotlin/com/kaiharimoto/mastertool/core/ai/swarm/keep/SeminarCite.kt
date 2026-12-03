package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.seminar.Seminar
import com.kaiharimoto.mastertool.core.ai.seminar.SeminarTimeline
import kotlin.math.abs

/**
 * G11, Cited (Phase X, `X.md` §16): a draft that rests on the person's seminar cites it as `seminar:<id>@mm:ss` **with the
 * quoted words**, and code resolves each: a real segment or event at that moment, whose text holds the quote (case and spacing
 * aside). A pointer verified to exist, as `SHOWN` is. Ai's reading of the seminar is Ai's — its source is the seminar, never
 * "the person" — and the timeline itself is never written by a unit (G8: it is not a store a campaign writes).
 */
object SeminarCite {
    const val PREFIX = "seminar:"

    /** A citation read off a source: the seminar's id and the moment, in ms on its clock. */
    data class Cite(val seminar: String, val at: Long, val quote: String)

    /** [ref] and its [quote] as a citation, or null when [ref] is not a seminar's. */
    fun parse(ref: String, quote: String): Cite? {
        val r = ref.trim()
        if (!r.startsWith(PREFIX)) return null
        val id = r.removePrefix(PREFIX).substringBefore('@').trim()
        val moment = r.substringAfter('@', "").trim()
        val parts = moment.split(':').mapNotNull { it.toLongOrNull() }
        if (id.isEmpty() || parts.size !in 2..3 || parts.size != moment.split(':').size) return null
        val secs = parts.fold(0L) { acc, p -> acc * 60 + p }
        return Cite(id, secs * 1000, quote.trim())
    }

    private fun norm(s: String) = s.lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ").trim('"', '“', '”', '\'')

    /** Why [c] does not resolve against [s] (null when it does): no such moment, or the quote is not what was said there. */
    fun refusal(c: Cite, s: Seminar?): String? {
        if (s == null) return "no seminar ${c.seminar}"
        if (c.quote.isBlank()) return "it cites ${PREFIX}${c.seminar}@${SeminarTimeline.moment(c.at)} without the words it rests on"
        val q = norm(c.quote)
        // The moment is read to the second: a segment that spans it, or one that starts or an event that happens in it.
        val near = s.speech.filter { c.at in (it.from - SLACK)..(it.to + SLACK) }.map { it.text } +
            s.events.filter { abs(it.at - c.at) <= SLACK }.map { it.words }
        if (near.isEmpty()) return "nothing was said or done at ${SeminarTimeline.moment(c.at)} in ${c.seminar}"
        return if (near.any { q in norm(it) }) null else "“${c.quote.take(60)}” is not what was said at ${SeminarTimeline.moment(c.at)}"
    }

    /** G11 on [draft]: every seminar citation resolves; a seminar-read draft cites one at least, and is never the person's. */
    fun judge(draft: Draft, seminars: (String) -> Seminar?): List<KeepGates.Refusal> {
        val out = ArrayList<KeepGates.Refusal>()
        draft.ops.forEach { op ->
            val p = DraftCodec.play(op.after) ?: return@forEach
            val cites = p.sources.mapNotNull { parse(it.ref, it.note) }
            p.sources.filter { it.ref.trim().startsWith(PREFIX) && parse(it.ref, it.note) == null }.forEach {
                out += KeepGates.Refusal(KeepGates.G11, "${op.id}: “${it.ref.take(60)}” is not a seminar citation (${PREFIX}<id>@mm:ss)")
            }
            cites.forEach { c -> refusal(c, seminars(c.seminar))?.let { out += KeepGates.Refusal(KeepGates.G11, "${op.id}: $it") } }
            if (draft.unitKind == SEMINAR_READ) {
                if (cites.isEmpty()) out += KeepGates.Refusal(KeepGates.G11, "${op.id}: a reading of the seminar cites it, with the words it rests on")
                if (BrainItems.sourceOf(p) == BrainItems.PERSON) out += KeepGates.Refusal(KeepGates.G11, "${op.id}: Ai's reading of the seminar is Ai's, never the person's own words")
            }
        }
        return out
    }

    /**
     * After the seminar [s] is transcribed again: the kept entries of [book] whose seminar quotes no longer resolve — marked
     * for a re-read, **never rewritten** (`X.md` §16).
     */
    fun stale(book: List<Play>, s: Seminar): List<String> = book.filter { p ->
        p.sources.mapNotNull { parse(it.ref, it.note) }.any { it.seminar == s.id && refusal(it, s) != null }
    }.map { it.id }

    const val SEMINAR_READ = "seminar-read"
    private const val SLACK = 1_000L
}
