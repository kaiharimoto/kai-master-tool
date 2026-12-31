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

    /** [s] as words: lowercased, every run of what is not a letter or digit one break (the X.4 review: matched by words). */
    private fun words(s: String): List<String> = s.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }

    /** Whether [quote]'s words stand together, whole, in [said]: never part of a word. */
    fun saidIn(quote: List<String>, said: String): Boolean {
        val w = words(said)
        if (quote.isEmpty() || quote.size > w.size) return false
        return (0..w.size - quote.size).any { i -> quote.indices.all { k -> w[i + k] == quote[k] } }
    }

    /** The fewest words a quote must hold: shorter, it could be found anywhere (the X.4 review). */
    const val MIN_WORDS = 4

    /** Why [c] does not resolve against [s] (null when it does): no such moment, or the quote is not what was said there. */
    fun refusal(c: Cite, s: Seminar?, minWords: Int = MIN_WORDS): String? {
        if (s == null) return "no seminar ${c.seminar}"
        if (c.quote.isBlank()) return "it cites ${PREFIX}${c.seminar}@${SeminarTimeline.moment(c.at)} without the words it rests on"
        val q = words(c.quote)
        // The moment is read to the second: a segment that spans it, or one that starts or an event that happens in it.
        val said = s.speech.filter { c.at in (it.from - SLACK)..(it.to + SLACK) }.map { it.text }
        val done = s.events.filter { abs(it.at - c.at) <= SLACK }.map { it.words }
        if (said.isEmpty() && done.isEmpty()) return "nothing was said or done at ${SeminarTimeline.moment(c.at)} in ${c.seminar}"
        // An event's words are the app's own, short and whole: quoted whole. Speech is quoted in [MIN_WORDS] words or more.
        if (done.any { words(it) == q }) return null
        if (q.size < minWords) return "“${c.quote.take(60)}” is too short to show what was said: quote $MIN_WORDS words or more"
        return if (said.any { saidIn(q, it) }) null else "“${c.quote.take(60)}” is not what was said at ${SeminarTimeline.moment(c.at)}"
    }

    /** G11 on [draft]: every seminar citation resolves; a seminar-read draft cites one at least, and is never the person's. */
    fun judge(draft: Draft, seminars: (String) -> Seminar?): List<KeepGates.Refusal> {
        val out = ArrayList<KeepGates.Refusal>()
        draft.ops.forEach { op ->
            val p = DraftCodec.play(op.after) ?: return@forEach
            val cites = p.sources.mapNotNull { parse(it.ref, it.note) }
            p.sources.filter { it.ref.trim().startsWith(PREFIX) && parse(it.ref, it.note) == null }.forEach {
                out += KeepGates.Refusal(KeepGates.G11, "${op.id}: “${it.ref.take(60)}” is not a seminar citation (${PREFIX}<id>@mm:ss)", op.id)
            }
            cites.forEach { c -> refusal(c, seminars(c.seminar))?.let { out += KeepGates.Refusal(KeepGates.G11, "${op.id}: $it", op.id) } }
            if (draft.unitKind == SEMINAR_READ) {
                if (cites.isEmpty()) out += KeepGates.Refusal(KeepGates.G11, "${op.id}: a reading of the seminar cites it, with the words it rests on", op.id)
                if (BrainItems.sourceOf(p) == BrainItems.PERSON) out += KeepGates.Refusal(KeepGates.G11, "${op.id}: Ai's reading of the seminar is Ai's, never the person's own words", op.id)
            }
        }
        return out
    }

    /**
     * After the seminar [s] is transcribed again: the kept entries of [book] whose seminar quotes no longer resolve — marked
     * for a re-read, **never rewritten** (`X.md` §16). A quote kept before quotes needed four words is still read by its words.
     */
    fun stale(book: List<Play>, s: Seminar): List<String> = book.filter { p ->
        p.sources.mapNotNull { parse(it.ref, it.note) }.any { it.seminar == s.id && refusal(it, s, minWords = 1) != null }
    }.map { it.id }

    const val SEMINAR_READ = "seminar-read"
    private const val SLACK = 1_000L
}
