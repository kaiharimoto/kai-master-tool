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
        val reviewed = reviews(all)
        return ALL.map { cls ->
            val since = resumed[cls.id] ?: 0
            val mine = reviewed.filter { (e, _) -> e.n > since && of(e) == cls }
            val sampled = mine.filter { (_, r) -> r.sampled }
            val agreed = sampled.count { (_, r) -> r.agreed }
            val (low, high) = if (sampled.isEmpty()) 0.0 to 1.0 else WorldStats.wilson(agreed, sampled.size, Z80)
            val lastTen = mine.sortedBy { (e, _) -> e.n }.takeLast(LAST)
            val reversed = lastTen.count { (_, r) -> !r.agreed }
            val heldRun = runOfAgreedHolds(mine.map { it.first }, mine.toMap())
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

    /** Each decision the person looked at, with what they did (the latest word on it). */
    fun reviews(all: List<JournalEntry>): List<Pair<JournalEntry, Review>> {
        val byN = all.associateBy { it.n }
        val out = LinkedHashMap<Int, Pair<JournalEntry, Review>>()
        all.sortedBy { it.n }.forEach { e ->
            val agreedWith = e.agrees?.let(byN::get)
            val reversed = e.reverses?.let(byN::get)
            when {
                agreedWith != null -> out[agreedWith.n] = agreedWith to Review(true, e.sampled)
                reversed != null -> out[reversed.n] = reversed to Review(false, out[reversed.n]?.second?.sampled == true || e.sampled)
            }
        }
        return out.values.toList()
    }

    /** How many held drafts in a row, newest last, the person agreed with. */
    private fun runOfAgreedHolds(entries: List<JournalEntry>, reviewed: Map<JournalEntry, Review>): Int {
        var run = 0
        entries.sortedBy { it.n }.forEach { e ->
            if (e.outcome != JournalOutcome.HELD) return@forEach
            run = if (reviewed[e]?.agreed == true) run + 1 else 0
        }
        return run
    }

    /**
     * The spot check (§5.8): [k] of the unreviewed decisions in [all], drawn by code from a seed of the campaign and the day —
     * the same-model decisions first (D7), then uniform over the rest, weighted to no class.
     */
    fun sample(all: List<JournalEntry>, campaign: String, day: String, k: Int): List<JournalEntry> {
        val looked = reviews(all).map { it.first.n }.toSet()
        val reversedOrAgreement = all.filter { it.reverses != null || it.agrees != null }.map { it.n }.toSet()
        val open = all.filter { it.n !in looked && it.n !in reversedOrAgreement && it.by.person.isBlank() && it.outcome != JournalOutcome.WAITING }
        var seed = seedOf("$campaign|$day")
        fun next(): Long {
            seed = seed xor (seed shl 13)
            seed = seed xor (seed ushr 7)
            seed = seed xor (seed shl 17)
            return seed
        }
        fun shuffled(list: List<JournalEntry>): List<JournalEntry> {
            val a = list.sortedBy { it.n }.toMutableList()
            for (i in a.indices.reversed()) {
                val j = ((next() ushr 1) % (i + 1)).toInt()
                val t = a[i]; a[i] = a[j]; a[j] = t
            }
            return a
        }
        val same = shuffled(open.filter { it.sameModel })
        val rest = shuffled(open.filter { !it.sameModel })
        return (same + rest).take(k)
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
        val kept = KeepJournal.standing(all).values.filter { it.outcome == JournalOutcome.KEPT && it.by.keepers.isNotEmpty() && of(it) == cls }
        return kept.count { e -> e.items.none { it in contradicted } } to kept.size
    }
}
