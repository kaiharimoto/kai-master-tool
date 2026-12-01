package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookSearch
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import kotlinx.serialization.Serializable
import kotlin.math.sqrt

/**
 * Deep sleep's answer probes (W.3d; `W.md` §8.3): up to [MOST] questions with answers code can grade, drawn from the frozen
 * items before anything changes — a line's needs, a decision's card, a matchup's deck, a ruling's source — each asked
 * [ASKS] times on each side, the same model, effort, system words and tools on both: the "before" side reads the frozen
 * brain, the "after" side the changeset applied. The verdict is paired non-inferiority — the 90 % upper bound of the drop
 * under [MARGIN] points — and too few answered pairs is **underpowered**, never passed.
 */
object SleepAnswers {
    const val MOST = 40
    const val ASKS = 2
    const val MARGIN = 5.0

    /** Fewer answered pairs than this cannot say "no worse". */
    const val ENOUGH = 20

    /** One-sided 90 %: the normal's 1.2816. */
    private const val Z90 = 1.2816

    /** What one ask costs, roughly: the core block and a search or two in, a short answer out. */
    const val TOKENS_IN = 5_000L
    const val TOKENS_OUT = 300L

    @Serializable
    data class Question(val id: String, val item: String, val kind: String, val text: String, val answers: List<String>)

    /** One ask's answer, by side; [answered] false when the request errored or expired (never wrong, never right). */
    @Serializable
    data class Asked(val question: String, val side: String, val k: Int, val answered: Boolean, val pass: Boolean = false)

    enum class Verdict { PASSED, WORSE, UNDERPOWERED }

    @Serializable
    data class Reading(
        val pairs: Int,
        val notAnswered: Int,
        val before: Double,
        val after: Double,
        /** The drop's 90 % one-sided upper bound, in points; null when there are too few pairs. */
        val upper: Double?,
        val verdict: String,
    )

    const val BEFORE = "before"
    const val AFTER = "after"

    const val SYSTEM = "You answer one question about a deck from what its brain holds: the core block and what brain_search " +
        "returned for the question, both below. Answer from them alone; if they do not say, answer \"unknown\". End with one " +
        "line: ANSWER: <answer>."

    /**
     * One ask's message, the same on both sides and on every path (inline, a batch, a plan's app): the side's core block and
     * what `brain_search` returns on that side for the question, run by the app — one message, no tools, so a batch can
     * carry it and each side sees exactly its own brain.
     */
    fun message(view: BrainView, items: List<BrainItem>, q: Question): String =
        core(view) + "\n\nbrain_search for the question returned:\n" + search(view, items, q.text) + "\n\nThe question: " + q.text

    /** An ask's key, as a batch's `custom_id` takes it (letters, digits, - and _): the question's place, the side, the ask. */
    fun key(index: Int, side: String, k: Int): String = "q$index-${side.first()}-$k"

    /** The questions, drawn from the frozen [view]: at most [MOST], spread over the kinds, every one's answer code-checkable. */
    fun draw(view: BrainView): List<Question> {
        val out = ArrayList<Question>()
        for (p in view.book.entries) {
            val id = "p:${p.id}"
            when (p.kind) {
                Play.Kind.LINE -> if (p.needs.isNotEmpty()) out += Question("$id/needs", id, "needs", "Which cards must the hand hold to start the line “${p.title}”? Name them all, separated by “;”.", p.needs)
                Play.Kind.DECISION -> {
                    val card = p.allCards.firstOrNull { it.isNotBlank() && p.choice.contains(it, ignoreCase = true) }
                    if (card != null && p.situation.isNotBlank()) out += Question("$id/choice", id, "choice", "When “${p.situation}”, which card does the playbook choose?", listOf(card))
                }
                Play.Kind.MATCHUP -> if (p.against.isNotBlank()) out += Question("$id/against", id, "against", "Which deck is the matchup entry “${p.title}” about?", listOf(p.against))
                Play.Kind.RULING -> if (p.sources.isNotEmpty()) out += Question("$id/source", id, "source", "Where was the ruling “${p.title}” learned?", p.sources.map { it.ref })
                else -> Unit
            }
        }
        // Spread over the kinds, in the book's order within each.
        val byKind = out.groupBy { it.kind }.values.map { it.toMutableList() }
        val spread = ArrayList<Question>()
        while (spread.size < MOST && byKind.any { it.isNotEmpty() }) byKind.forEach { if (it.isNotEmpty() && spread.size < MOST) spread += it.removeAt(0) }
        return spread
    }

    /** An answer graded by code: the needs as a set, else any accepted answer named in the ANSWER line. */
    fun grade(q: Question, said: String): Boolean {
        val line = said.lines().lastOrNull { it.trim().startsWith("ANSWER:", ignoreCase = true) }?.substringAfter(':')?.trim().orEmpty()
        if (line.isEmpty()) return false
        fun n(s: String) = PlaybookSearch.norm(s)
        return when (q.kind) {
            "needs" -> line.split(';', ',').map(::n).filter { it.isNotEmpty() }.toSet() == q.answers.map(::n).toSet()
            else -> q.answers.any { a -> n(line).contains(n(a)) && n(a).isNotEmpty() }
        }
    }

    /**
     * What one side's model is shown besides `brain_search`: the guide and the warm entries' titles, within a budget — the
     * same shape on both sides, each from its own view.
     */
    fun core(view: BrainView, budget: Int = 6_000): String = buildString {
        append("The guide:\n")
        view.guide.forEach { if (length < budget / 2) append("- ").append(it).append('\n') }
        append("\nThe playbook's entries in view:\n")
        view.book.entries.filter { "p:${it.id}" !in view.marks.cold }.forEach { if (length < budget) append("- ").append(it.title).append('\n') }
    }

    /** `brain_search` on one side: that side's items, best first, each with its words. */
    fun search(view: BrainView, items: List<BrainItem>, query: String, limit: Int = 5): String =
        BrainItems.search(items, query).take(limit).joinToString("\n\n") { item ->
            view.book.entry(SleepOps.raw(item.id))?.let { PlaybookSearch.render(it) } ?: item.title
        }.ifBlank { "Nothing found." }

    /** The two sides read as pairs: each question's share passed before and after, the drop's bound, and the verdict. */
    fun read(asked: List<Asked>): Reading {
        val byQ = asked.groupBy { it.question }
        val drops = ArrayList<Double>()
        var before = 0.0
        var after = 0.0
        var notAnswered = 0
        for ((_, xs) in byQ) {
            val b = xs.filter { it.side == BEFORE && it.answered }
            val a = xs.filter { it.side == AFTER && it.answered }
            notAnswered += xs.count { !it.answered }
            if (b.isEmpty() || a.isEmpty()) continue
            val pb = b.count { it.pass }.toDouble() / b.size
            val pa = a.count { it.pass }.toDouble() / a.size
            before += pb
            after += pa
            drops += (pb - pa) * 100
        }
        val n = drops.size
        if (n < ENOUGH) return Reading(n, notAnswered, before, after, null, Verdict.UNDERPOWERED.name)
        val mean = drops.average()
        val sd = sqrt(drops.sumOf { (it - mean) * (it - mean) } / (n - 1))
        val se = sd / sqrt(n.toDouble())
        val upper = mean + Z90 * se
        val lower = mean - Z90 * se
        val verdict = when {
            upper < MARGIN -> Verdict.PASSED
            lower > 0 -> Verdict.WORSE
            else -> Verdict.UNDERPOWERED
        }
        return Reading(n, notAnswered, before, after, upper, verdict.name)
    }

    /**
     * What a Deep sleep's answers will cost before it starts: questions × asks × two sides, at [price] per ask, halved when
     * [batched]. Null when the model has no price (a plan's: said as calls instead).
     */
    fun estimate(questions: Int, price: Prices.Price?, batched: Boolean): Double? {
        price ?: return null
        val asks = questions.toLong() * ASKS * 2
        val each = Prices.cost(price, Usage(input = TOKENS_IN, output = TOKENS_OUT))
        return asks * each * (if (batched) 0.5 else 1.0)
    }

    fun calls(questions: Int): Int = questions * ASKS * 2

    fun words(r: Reading): String = when (Verdict.valueOf(r.verdict)) {
        Verdict.PASSED -> "Answers no worse: ${one(r.after)} of ${r.pairs} after against ${one(r.before)} before; the drop's 90 % bound ${one(r.upper ?: 0.0)} points, under ${MARGIN.toInt()}."
        Verdict.WORSE -> "Answers worse after: ${one(r.after)} of ${r.pairs} against ${one(r.before)} before. The merges and distils are offered as Undo."
        Verdict.UNDERPOWERED -> "Underpowered: ${r.pairs} questions answered on both sides" + (if (r.notAnswered > 0) ", ${r.notAnswered} asks not answered" else "") +
            " — too few to say \"no worse\". Ai's merges and distils wait for your review."
    } + if (r.notAnswered > 0 && r.verdict != Verdict.UNDERPOWERED.name) " ${r.notAnswered} asks were not answered and count neither way." else ""

    private fun one(x: Double): String = (kotlin.math.round(x * 10) / 10.0).toString()
}
