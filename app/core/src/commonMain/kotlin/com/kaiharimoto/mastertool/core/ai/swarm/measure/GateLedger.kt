package com.kaiharimoto.mastertool.core.ai.swarm.measure

import com.kaiharimoto.mastertool.core.sync.Sha256
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * One line of a campaign's gate ledger (Phase X, `X.md` §14.1): `<data>/ai/swarm/<campaign>/gates.jsonl`, append-only. A
 * `declared` line is written **before** a series plays — the question, both arms, the deck's print, the seeds, the deals, the
 * stop rule and the week's family — and a `verdict` line after.
 */
@Serializable
data class GateEntry(
    val n: Int,
    val at: Long,
    val kind: String,
    val key: String,
    val question: String = "",
    val armA: String = "",
    val armB: String = "",
    val print: String = "",
    val seeds: List<Long> = emptyList(),
    val deals: Int = 0,
    val stop: String = "",
    /** The week's family (`yyyy-Www`): verdicts within it are called together by Holm. */
    val week: String = "",
    val pass: Boolean? = null,
    val p: Double? = null,
    val words: String = "",
    /** The playbook's print when declared (the X.5 review): the question is asked again only of a playbook that grew. */
    val book: String = "",
) {
    companion object {
        const val DECLARED = "declared"
        const val VERDICT = "verdict"
    }
}

/**
 * The gate ledger's rules (`X.md` §14.1, `W.md` §9): **a gate is declared before it runs and never re-run with more seeds**.
 * A question's key is a hash of its arms and print; a second declaration under a key with a verdict is refused; at most
 * [WEEKLY] a week; only code declares one — the planner cannot (`PlanAdmit.NEVER`). Verdicts within a week are called by
 * Holm at 95 %.
 */
object GateLedger {
    const val WEEKLY = 3
    const val ALPHA = 0.05

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }

    fun read(text: String?): List<GateEntry> = text.orEmpty().lineSequence().filter { it.isNotBlank() }
        .mapNotNull { runCatching { json.decodeFromString(GateEntry.serializer(), it) }.getOrNull() }.toList()

    fun line(e: GateEntry): String = json.encodeToString(GateEntry.serializer(), e) + "\n"

    fun key(armA: String, armB: String, print: String, book: String = ""): String =
        Sha256.hex((listOf(armA, armB, print) + if (book.isNotBlank()) listOf(book) else emptyList()).joinToString("\n")).take(24)

    /** Why a declaration of [key] in [week] is refused, or null. */
    fun refusal(all: List<GateEntry>, key: String, week: String): String? = when {
        all.any { it.kind == GateEntry.VERDICT && it.key == key } -> "this question has its verdict: a gate is never run again with more seeds"
        all.any { it.kind == GateEntry.DECLARED && it.key == key } -> "this question is declared and waiting for its verdict"
        all.count { it.kind == GateEntry.DECLARED && it.week == week } >= WEEKLY -> "three gates this week already"
        else -> null
    }

    /** The declaration, or why not. */
    fun declare(all: List<GateEntry>, at: Long, question: String, armA: String, armB: String, print: String, seeds: List<Long>, deals: Int, stop: String, week: String, book: String = ""): Result<GateEntry> {
        val k = key(armA, armB, print, book)
        refusal(all, k, week)?.let { return Result.failure(IllegalStateException(it)) }
        // The deals are fixed before they run (the X.5 review): a declaration with none fixes nothing.
        if (seeds.isEmpty() || deals != seeds.size) return Result.failure(IllegalStateException("a gate fixes its seeds and how many deals before it runs"))
        return Result.success(GateEntry(next(all), at, GateEntry.DECLARED, k, question, armA, armB, print, seeds, deals, stop, week, book = book))
    }

    /** Why a run of [seeds] may not answer [d] (the X.5 review): only the deals the declaration fixed, all of them. */
    fun runRefusal(d: GateEntry, seeds: List<Long>): String? =
        if (seeds != d.seeds || seeds.size != d.deals) "the run's deals are not the ones declared: it answers nothing" else null

    /**
     * The verdict of [key] from a run on the deck at [print] with its playbook at [book]: refused unless both are what the
     * declaration fixed (the X.5 review) — a run on a changed deck answers another question.
     */
    fun verdictOf(all: List<GateEntry>, key: String, at: Long, pass: Boolean, p: Double?, words: String, print: String, book: String): Result<GateEntry> {
        val d = all.firstOrNull { it.kind == GateEntry.DECLARED && it.key == key } ?: return Result.failure(IllegalStateException("not declared"))
        if (d.print != print || d.book != book) return Result.failure(IllegalStateException("the deck or its playbook changed since the question was declared"))
        return verdict(all, key, at, pass, p, words)
    }

    /** The verdict of [key], only after its declaration and only once. */
    fun verdict(all: List<GateEntry>, key: String, at: Long, pass: Boolean, p: Double?, words: String): Result<GateEntry> {
        val d = all.firstOrNull { it.kind == GateEntry.DECLARED && it.key == key } ?: return Result.failure(IllegalStateException("not declared"))
        if (all.any { it.kind == GateEntry.VERDICT && it.key == key }) return Result.failure(IllegalStateException("already decided"))
        if (at < d.at) return Result.failure(IllegalStateException("a verdict before its declaration"))
        return Result.success(d.copy(n = next(all), at = at, kind = GateEntry.VERDICT, pass = pass, p = p, words = words.take(600)))
    }

    fun next(all: List<GateEntry>) = (all.maxOfOrNull { it.n } ?: 0) + 1

    /**
     * **Not wired yet** (the X.5 review): nothing in the app calls [called] or [regressed]; the gate's one question is judged by
     * its series' own declared sign test. [week]'s verdicts called by Holm at 95 %: each key to whether it is called a pass. A verdict with no p-value is its own
     * pass (a series that decides by its own declared sign test); the rest are stepped down from the smallest p.
     */
    fun called(all: List<GateEntry>, week: String): Map<String, Boolean> {
        val vs = all.filter { it.kind == GateEntry.VERDICT && it.week == week }
        val withP = vs.filter { it.p != null }.sortedBy { it.p }
        val m = withP.size
        val out = HashMap<String, Boolean>()
        var stillRejecting = true
        withP.forEachIndexed { i, v ->
            stillRejecting = stillRejecting && v.p!! <= ALPHA / (m - i)
            out[v.key] = stillRejecting && v.pass == true
        }
        vs.filter { it.p == null }.forEach { out[it.key] = it.pass == true }
        return out
    }

    /** A gate that reads worse than the last of the same question's successor: said at the progress chapter's head. */
    fun regressed(all: List<GateEntry>): List<String> {
        val verdicts = all.filter { it.kind == GateEntry.VERDICT }.groupBy { it.question }
        return verdicts.filter { (_, vs) -> vs.size >= 2 && vs.sortedBy { it.at }.let { it[it.size - 2].pass == true && it.last().pass == false } }.keys.toList()
    }
}
