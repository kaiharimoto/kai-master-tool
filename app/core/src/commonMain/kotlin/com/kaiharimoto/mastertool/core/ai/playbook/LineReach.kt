package com.kaiharimoto.mastertool.core.ai.playbook

import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.duel.DuelRandom
import com.kaiharimoto.mastertool.core.duel.effects.Filter
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.BoardCond
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.EndBoard
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishDeck
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishHands
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishKit
import com.kaiharimoto.mastertool.core.duel.mapper.LineFollow
import com.kaiharimoto.mastertool.core.duel.mapper.MapDeal
import com.kaiharimoto.mastertool.core.duel.mapper.MapPlan
import com.kaiharimoto.mastertool.core.duel.mapper.MapSearch
import kotlin.math.sqrt

/**
 * How often a playbook line follows on real hands (Phase W, W.2a; `docs/phases/W.md` §4.2): its needs in hand and the rest
 * of the hand dealt from the deck's own riffle — real cards, where wave 1's [LineCheck] deals blanks to prove the line can
 * be made at all. Every hand is run (the review of the W.2 plan: a rate needs them all), and the line is read as followed in
 * k of [HANDS], with its 95 % range.
 *
 * **What it never does**: count a missing effect against a line. A card no script the engine trusts plays, a script with a
 * warning the person has not accepted, or words it cannot read make the line [Reading.Uncheckable], naming them — kai's new
 * decks have few written effects, and a line is never wrong because the app cannot play its cards. Only a run that follows
 * every step's written effects and still does not reach the board counts against it.
 *
 * **Its seeds are the app's**: [seed] is the deck's print and the item's id, so the same item on the same deck replays the
 * same hands on purpose, and a new print deals new ones. Ai chooses none of it.
 */
object LineReach {
    const val HANDS = 40

    /** Hands for a line that claims a rate ("about 70 %"): enough for that number to be judged. */
    const val CLAIMED = 200

    sealed interface Reading {
        /** It cannot be run as written: [why] in words, naming the cards or words. */
        data class Uncheckable(val why: String, val cards: List<Int> = emptyList()) : Reading

        /**
         * Run on [hands] hands: [followed] reached its board, [failed] did not with every way searched, [undecided] were cut
         * short and count for neither. [failing] are the seeds of hands it did not follow on, kept for the why.
         */
        data class Ran(val hands: Int, val followed: Int, val failed: Int, val undecided: Int, val failing: List<Long>, val first: Boolean) : Reading {
            /** Hands that decided: followed or failed. */
            val decided: Int get() = followed + failed

            /** The 95 % Wilson range of the rate it follows at, over the hands that decided. */
            val range: Pair<Double, Double> get() = wilson(followed, decided)
        }
    }

    /** What a run says of the line, in the brain's words (§4.2). */
    enum class Verdict { ALL, MEASURED, CONTRADICTED, TOO_FEW }

    /**
     * [r] as a verdict: every hand followed → [Verdict.ALL]; at least half → [Verdict.MEASURED]; under half and the line
     * claims no condition → [Verdict.CONTRADICTED], a line with a condition ("if …") only [Verdict.MEASURED]; fewer than half
     * its hands decided → [Verdict.TOO_FEW].
     */
    fun verdict(r: Reading.Ran, conditional: Boolean): Verdict = when {
        r.decided * 2 < r.hands -> Verdict.TOO_FEW
        r.failed == 0 -> Verdict.ALL
        r.followed * 2 >= r.decided -> Verdict.MEASURED
        conditional -> Verdict.MEASURED
        else -> Verdict.CONTRADICTED
    }

    /**
     * The rate [p] claims it follows at ("it gets there about 70 % of the time"), as a share: read by `Numbers`, the first
     * a line's words claim; null when it claims none. A line that claims one is run on [CLAIMED] hands.
     */
    fun claim(p: Play): Double? = Numbers.claimed(p.title + " " + p.body).firstOrNull()?.value?.takeIf { it in 0.0..1.0 }

    /** The hands [p] is run on: [CLAIMED] when its words claim a rate, else [HANDS]. */
    fun handsFor(p: Play): Int = if (claim(p) != null) CLAIMED else HANDS

    /**
     * [r] against the rate [p] claims (W.2a): the claim inside the run's 95 % range is borne out, MEASURED; outside it,
     * CONTRADICTED — the app's own count, never the model's. Null when it claims none, or too few hands decided.
     */
    fun judgeClaim(r: Reading.Ran, claimed: Double): Verdict? = when {
        r.decided * 2 < r.hands -> null
        claimed in r.range.first..r.range.second -> Verdict.MEASURED
        else -> Verdict.CONTRADICTED
    }

    /** Whether [p] says it holds only sometimes: a condition in its words, so falling short is not a contradiction. */
    fun conditional(p: Play): Boolean {
        val words = (p.title + " " + p.body + " " + p.endBoard + " " + p.steps.joinToString(" ") { it.action + " " + it.result }).lowercase()
        return CONDITIONS.any { Regex("\\b$it\\b").containsMatchIn(words) }
    }

    private val CONDITIONS = listOf("if", "when", "unless", "only with", "needs", "provided", "assuming", "depending")

    /** The seed of [item]'s hands on the deck whose print is [deckPrint]: the app's, never Ai's. */
    fun seed(deckPrint: String, item: String): Long {
        var h = -0x340d631b7bdddcdbL
        for (c in "$deckPrint|$item") {
            h = h xor c.code.toLong()
            h *= 0x100000001b3L
        }
        return h
    }

    /**
     * [play] run on [hands] hands of [deck], each its needs and the rest dealt from the deck by the riffle of
     * `seed + n`. [cancelled] is asked between engine moves: a hand it cuts short is undecided.
     */
    fun run(
        play: Play,
        deck: GoldfishDeck,
        kit: GoldfishKit,
        byName: (String) -> Int?,
        seed: Long,
        hands: Int = HANDS,
        budget: Int = LineCheck.BUDGET,
        cancelled: () -> Boolean = { false },
    ): Reading {
        // A ruling's position is played as a line is (`RulingCheck`).
        if (play.kind != Play.Kind.LINE && play.kind != Play.Kind.RULING) return Reading.Uncheckable("${play.id} is a ${play.kind.word}: only a line, or a ruling's position, is run on the engine")
        val main = deck.main.map(kit::canonical)
        val extra = deck.extra.map(kit::canonical)
        val names = (main + extra).distinct().associateWith { kit.name(it) }
        val read = LineRead.read(play, names, { n -> byName(n)?.let(kit::canonical) }, { kit.facts[it]?.monster == true })
        if (read.outside.isNotEmpty()) return Reading.Uncheckable("this deck holds no " + read.outside.joinToString("; ") { (n, at) -> "$n ($at)" })
        val unread = read.unread + listOfNotNull("no steps".takeIf { play.steps.isEmpty() }, "no end board to reach".takeIf { read.board.isEmpty() && read.unread.isEmpty() })
        if (unread.isNotEmpty()) return Reading.Uncheckable("its words could not be read: " + unread.joinToString("; "))
        // A card no trusted script plays: never counted against the line — it waits for the card's effect to be written.
        val inert = (read.needs + read.steps.map { it.card } + read.board.map { it.card }).distinct().filter(kit::inert)
        if (inert.isNotEmpty()) return Reading.Uncheckable(inert.joinToString { kit.name(it) } + (if (inert.size == 1) "'s effect isn't" else "' effects aren't") + " written", inert)
        val first = play.going != Play.Going.SECOND
        val held = main.groupingBy { it }.eachCount()
        read.needs.groupingBy { it }.eachCount().forEach { (c, n) ->
            if ((held[c] ?: 0) < n) return Reading.Uncheckable("the hand cannot be dealt: it needs $n ${kit.name(c)}, and the Main Deck holds ${held[c] ?: 0}")
        }
        val room = GoldfishHands.size(first)
        if (read.needs.size > room) return Reading.Uncheckable("the hand cannot be dealt: it needs ${read.needs.size} cards, and a hand holds $room")
        val target = EndBoard(
            "line-reach", play.title, deck.id.orEmpty(),
            read.board.mapNotNull { b ->
                val f = Filter.Name(b.card)
                when (b.where) {
                    LineRead.Where.FIELD -> BoardCond.Controls(f, b.n)
                    LineRead.Where.GY -> BoardCond.InGy(f, b.n)
                    LineRead.Where.HAND -> BoardCond.Holds(f, b.n)
                    LineRead.Where.BANISHED -> BoardCond.Banished(f, b.n)
                    LineRead.Where.SET -> null
                }
            },
        )
        val sets = read.board.filter { it.where == LineRead.Where.SET }
        val plan = MapPlan(main, extra, kit)
        // The rest of the deck once the needs are out: each hand's other cards are drawn from it, riffled by its own seed.
        val rest = main.toMutableList().also { r -> read.needs.forEach { r.remove(it) } }
        var followed = 0
        var failed = 0
        var undecided = 0
        val failing = ArrayList<Long>()
        val warned = LinkedHashSet<Int>()
        for (n in 0 until hands) {
            if (cancelled()) {
                undecided += hands - n
                break
            }
            val s = seed + n
            val others = DuelRandom.riffle(rest.sorted(), s xor OTHERS).take(room - read.needs.size)
            val deal = MapDeal(read.needs + others, first, s)
            val out = LineFollow(kit, read.steps, target, sets, budget, MapSearch.DEFAULT_DEPTH, plan.ordered, plan.zones, cancelled).follow(deal.table(main, extra, kit))
            when {
                out.reached -> followed++
                out.warned.isNotEmpty() -> warned += out.warned
                !out.complete -> undecided++
                else -> {
                    failed++
                    failing += s
                }
            }
        }
        // Only through a script the person has not accepted: nothing about the line is proven either way.
        if (warned.isNotEmpty() && followed + failed == 0) {
            return Reading.Uncheckable("it goes only through effects with open warnings: " + warned.joinToString { kit.name(it) }, warned.toList())
        }
        return Reading.Ran(hands, followed, failed, undecided, failing.take(8), first)
    }

    /** The run in words, for the item's why and the tool's answer. */
    fun words(r: Reading.Ran, conditional: Boolean): String {
        val (lo, hi) = r.range
        val pct = { x: Double -> "${(x * 100).toInt()} %" }
        return buildString {
            append("followed in ${r.followed} of ${r.decided} hands holding its needs")
            if (r.decided > 0) append(" (${pct(lo)}–${pct(hi)})")
            if (r.undecided > 0) append(", ${r.undecided} cut short")
            when (verdict(r, conditional)) {
                Verdict.CONTRADICTED -> append(": under half, and it names no condition")
                Verdict.TOO_FEW -> append(": too few hands decided to say")
                else -> Unit
            }
        }
    }

    /** The 95 % Wilson range of [k] in [n]. */
    fun wilson(k: Int, n: Int): Pair<Double, Double> {
        if (n == 0) return 0.0 to 1.0
        val z = 1.96
        val p = k.toDouble() / n
        val d = 1 + z * z / n
        val c = (p + z * z / (2 * n)) / d
        val m = z * sqrt(p * (1 - p) / n + z * z / (4.0 * n * n)) / d
        return (c - m).coerceAtLeast(0.0) to (c + m).coerceAtMost(1.0)
    }

    private const val OTHERS = 0x5eed_0f_0711L
}
