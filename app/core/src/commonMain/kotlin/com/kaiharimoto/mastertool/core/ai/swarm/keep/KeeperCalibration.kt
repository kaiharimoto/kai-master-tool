package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.world.WorldStats
import kotlin.math.roundToInt

/**
 * How far the person agrees with the advisor (Phase X, `X.md` §5.8), read by code from the journal and nothing else:
 *  - **six classes**, coarse on purpose so they fill — own play, own words and field, each outside-sourced or not;
 *  - **only entries the person looked at count** — an Agree or a reversal; an unopened entry is not agreement;
 *  - **the rate is the spot check's alone**: a sample code drew, same-model decisions first, then uniform over the rest;
 *    entries the person chose to open stay out of the rate, since they open what looks wrong — their reversals still count
 *    toward a pause;
 *  - a class **pauses** when the sampled range's lower end is under the bar after ten sampled, or when two of its last ten
 *    reviewed decisions were reversed; its drafts are then held (H4). It reopens on the person's signed `Class(resume)`, or
 *    after ten held drafts of it in a row the person agreed with. **No threshold moves by itself.**
 */
object KeeperCalibration {
    /** A class of decisions. */
    data class Cls(val area: String, val outside: Boolean) {
        val id: String get() = area + if (outside) "+outside" else ""
        val words: String get() = when (area) {
            OWN_PLAY -> "the deck's own play"
            OWN_WORDS -> "the guide's words"
            else -> "the field"
        } + if (outside) ", read from outside" else ""
    }

    const val OWN_PLAY = "own-play"
    const val OWN_WORDS = "own-words"
    const val FIELD = "field"

    /** Every class, in the order the phone lists them. */
    val ALL: List<Cls> = listOf(OWN_PLAY, OWN_WORDS, FIELD).flatMap { listOf(Cls(it, false), Cls(it, true)) }

    fun of(e: JournalEntry): Cls {
        val area = when {
            e.against.isNotBlank() || DraftKind.of(e.kind) == DraftKind.MATCHUP -> FIELD
            DraftKind.of(e.kind) in setOf(DraftKind.LINE, DraftKind.DECISION, DraftKind.CARD, DraftKind.RULING) -> OWN_PLAY
            else -> OWN_WORDS
        }
        return Cls(area, e.outsideSourced)
    }

    fun of(id: String): Cls? = ALL.firstOrNull { it.id == id }

    /** How one class reads. */
    data class Reading(
        val cls: Cls,
        /** Agreed among the sampled, and how many were sampled. */
        val agreed: Int,
        val sampled: Int,
        val low: Double,
        val high: Double,
        /** Of its last ten reviewed decisions, how many the person reversed. */
        val reversedOfTen: Int,
        val paused: Boolean,
        val why: String,
    ) {
        val words: String get() = if (sampled == 0) "${cls.words}: none checked yet" + (if (paused) " — paused: $why" else "")
            else "${cls.words}: you agreed with $agreed of $sampled checked (${pct(low)}–${pct(high)})" + if (paused) " — paused: $why" else ""
    }

    private fun pct(x: Double) = "${(x * 100).roundToInt()} %"

    const val MIN_SAMPLED = 10
    const val LAST = 10
    const val REVERSALS = 2
    const val RESUME_RUN = 10
    private const val Z80 = 1.2816

    /**
     * Every class's reading from [all] (the journal, oldest first) against [bar] (P3). [resumed] are the class ids the person
     * resumed by a signed message, each with the journal number it was resumed at: a pause before that is lifted.
     */
    fun read(all: List<JournalEntry>, bar: Double, resumed: Map<String, Int> = emptyMap()): List<Reading> {
        val reviewed = advisorReviews(all)
        val holds = reviews(all).filter { (e, _) -> e.outcome == JournalOutcome.HELD }
        return ALL.map { cls ->
            val since = resumed[cls.id] ?: 0
            val mine = reviewed.filter { (e, _) -> e.n > since && of(e) == cls }
            val sampled = mine.filter { (_, r) -> r.sampled }
            val agreed = sampled.count { (_, r) -> r.agreed }
            val (low, high) = if (sampled.isEmpty()) 0.0 to 1.0 else WorldStats.wilson(agreed, sampled.size, Z80)
            val lastTen = mine.sortedBy { (e, _) -> e.n }.takeLast(LAST)
            val reversed = lastTen.count { (_, r) -> !r.agreed }
            val myHolds = holds.filter { (e, _) -> e.n > since && of(e) == cls }
            val both = (myHolds + mine).distinctBy { it.first.n }
            val heldRun = runOfAgreedHolds(both.map { it.first }, both.toMap())
            val byRate = sampled.size >= MIN_SAMPLED && low < bar
            val byReversals = reversed >= REVERSALS
            val paused = (byRate || byReversals) && heldRun < RESUME_RUN
            val why = when {
                !paused -> ""
                byRate -> "fewer than ${(bar * 100).roundToInt()} % of the checked ones agreed"
                else -> "you reversed $reversed of its last $LAST"
            }
            Reading(cls, agreed, sampled.size, low, high, reversed, paused, why)
        }
    }

    /** What the person did with a decision: agreed or reversed, and whether it was in a spot check. */
    data class Review(val agreed: Boolean, val sampled: Boolean)

    /**
     * The reviews that judge the advisor (the X.3 review): of what a keeper itself kept or undid. A hold is the advisor asking
     * the person, so keeping or undoing one disagrees with nothing; a gate's refusal and the person's own reversals are not
     * the advisor's either.
     */
    fun advisorReviews(all: List<JournalEntry>): List<Pair<JournalEntry, Review>> =
        reviews(all).filter { (e, _) -> byAdvisor(e) && e.outcome != JournalOutcome.HELD }

    /** Whether [e] is a keeper's own decision: decided by keepers, not a reversal, not a wait. */
    fun byAdvisor(e: JournalEntry): Boolean =
        e.by.keepers.isNotEmpty() && e.by.person.isBlank() && e.reverses == null && e.agrees == null && e.outcome != JournalOutcome.WAITING

    /**
     * Each decision the person looked at, with what they did: their **final** word on it, read down its chain of reversals
     * (the X.4 review). Undone then kept again, the person ends where the advisor did, so it agrees; an Agree that a later
     * reversal overturns does not. Sampled when any of their words on it was a spot check.
     */
    fun reviews(all: List<JournalEntry>): List<Pair<JournalEntry, Review>> {
        val next = all.filter { it.reverses != null }.groupBy { it.reverses!! }
        val agreements = all.filter { it.agrees != null }.groupBy { it.agrees!! }
        val out = ArrayList<Pair<JournalEntry, Review>>()
        all.sortedBy { it.n }.forEach { e ->
            if (e.reverses != null || e.agrees != null || e.outcome == JournalOutcome.WAITING) return@forEach
            var cur = e
            var touched = false
            var sampled = false
            val seen = HashSet<Int>()
            while (seen.add(cur.n)) {
                val r = next[cur.n]?.maxByOrNull { it.n } ?: break
                touched = true
                sampled = sampled || r.sampled
                cur = r
            }
            agreements[e.n]?.let { a ->
                touched = true
                sampled = sampled || a.any { it.sampled }
            }
            if (touched) out += e to Review(agreed = cur.outcome == e.outcome, sampled = sampled)
        }
        return out
    }

    /**
     * How many held drafts in a row, newest last, the person agreed should be held — what lifts a pause (§5.8). Counted in
     * the order of the decisions: a hold the person then kept or undid breaks the run, and so does a decision of the advisor
     * the person reversed, so a run never outlives a fall (the X.4 review).
     */
    private fun runOfAgreedHolds(entries: List<JournalEntry>, reviewed: Map<JournalEntry, Review>): Int {
        var run = 0
        entries.sortedBy { it.n }.forEach { e ->
            val r = reviewed[e] ?: return@forEach
            run = if (e.outcome == JournalOutcome.HELD && r.agreed) run + 1 else 0
        }
        return run
    }

    /**
     * The spot check (§5.8): [k] of the unreviewed decisions in [all], drawn by code from a seed of the campaign and the day —
     * the same-model decisions first (D7), then uniform over the rest, weighted to no class.
     */
    fun sample(all: List<JournalEntry>, campaign: String, day: String, k: Int, looked: Set<Int> = emptySet()): List<JournalEntry> {
        // Only a keeper's own Keeps and Undos are the advisor's to check — never a Hold, which asks the person — ranked by a hash
        // of the day's seed and the entry's number, same-model decisions first (D7). Nothing the person does to a drawn entry
        // moves the draw (the X.4 review): [looked] is fixed by the desk when it first draws the day's sample, and kept.
        val open = all.filter { it.n !in looked && byAdvisor(it) && (it.outcome == JournalOutcome.KEPT || it.outcome == JournalOutcome.UNDONE) }
        val seed = seedOf("$campaign|$day")
        fun rank(e: JournalEntry): Long = mix(seed xor (e.n.toLong() * -0x61c8864680b583ebL))
        val same = open.filter { it.sameModel }.sortedBy(::rank)
        val rest = open.filter { !it.sameModel }.sortedBy(::rank)
        return (same + rest).take(k)
    }

    /** A 64-bit mix (splitmix's finaliser): the same number for the same input on every device. */
    private fun mix(x0: Long): Long {
        var x = x0
        x = (x xor (x ushr 30)) * -0x40a7b892e31b1a47L
        x = (x xor (x ushr 27)) * -0x6b2fb644ecceee15L
        return x xor (x ushr 31)
    }

    private fun seedOf(s: String): Long {
        var h = -0x340d631b7bdddcdbL
        s.forEach { c -> h = (h xor c.code.toLong()) * 0x100000001b3L }
        return if (h == 0L) 1L else h
    }

    /** The person's reasons when they reversed decisions of [cls]: precedents for the advisor's brief, their words. */
    fun precedents(all: List<JournalEntry>, cls: Cls): List<String> {
        val byN = all.associateBy { it.n }
        return all.filter { it.reverses != null && it.why.isNotBlank() && byN[it.reverses]?.let { r -> of(r) } == cls }.map { it.why }
    }

    /**
     * Without the person (§5.8): how often a draft the advisor kept in [cls] was later contradicted by a check — kept items
     * [contradicted] names. The share, and how many kept.
     */
    fun heldUp(all: List<JournalEntry>, cls: Cls, contradicted: Set<String>): Pair<Int, Int> {
        val kept = keptBy(all, cls)
        return kept.count { e -> e.items.none { it in contradicted } } to kept.size
    }

    /** When [heldUp] for [cls] last changed: its newest decision (the X.3 review), never the journal's newest line. */
    fun heldUpAt(all: List<JournalEntry>, cls: Cls): Long {
        // Every change that moves it: the advisor's keeps of the class, and the person's reversals and agreements of them.
        val mine = KeepJournal.decisions(all).filter { it.by.keepers.isNotEmpty() && of(it) == cls }.map { it.n }.toSet()
        return all.filter { it.n in mine || it.reverses in mine || it.agrees in mine }.maxOfOrNull { it.at } ?: 0L
    }

    private fun keptBy(all: List<JournalEntry>, cls: Cls): List<JournalEntry> =
        KeepJournal.standing(all).values.filter { it.outcome == JournalOutcome.KEPT && it.by.keepers.isNotEmpty() && of(it) == cls }
}
