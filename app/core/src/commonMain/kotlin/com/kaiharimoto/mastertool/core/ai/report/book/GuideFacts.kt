package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.hand.HandOdds
import kotlin.random.Random

val Block.Cells.hasGuideLayout: Boolean get() = overview || captions.isNotEmpty()

fun Block.Cells.caption(name: String) = captions[name].orEmpty().trim()

fun Block.Cells.deckRows(
    book: GuideBook, copies: (String) -> Int, extra: List<String>?, side: List<String>?, main: List<String>?,
) = guideDeckRows(book, copies, extra, side, main.takeIf { layout == "fitted" || hasGuideLayout })

fun guideOverviewColumns(mainSize: Int): Int = if (mainSize <= 40) 10 else 12

/** Keep the printed row order. Zone boundaries come from the deck, never from an author's role names. */
fun guideOverviewBands(
    rows: List<Pair<String, List<String>>>, extra: List<String>?, side: List<String>?,
): List<Pair<String, List<String>>> = buildList {
    val mainRows = rows.size - listOf(extra, side).count { !it.isNullOrEmpty() }
    val main = rows.take(mainRows).flatMap { it.second }
    if (main.isNotEmpty()) add("Main Deck" to main)
    addAll(rows.drop(mainRows))
}

/** Prefer a filled rectangle. Very short groups keep the scale of a row of cards. */
fun guideGroupColumns(count: Int, compact: Boolean): Int {
    val range = if (compact) 6 downTo 4 else 15 downTo 8
    return range.firstOrNull { count % it == 0 } ?: count.coerceIn(range.last, range.first)
}

/** The same printed rows for every reader. Preserve role order and group duplicates beside the first copy. */
internal fun guideDeckRows(
    book: GuideBook, copies: (String) -> Int, extra: List<String>?, side: List<String>?,
    fittedMain: List<String>? = null,
): List<Pair<String, List<String>>> {
    fun together(cards: List<String>) = cards.groupBy { it }.values.flatten()
    val roles = book.roles.map { role ->
        role.name to role.cards.flatMap { rc -> List(copies(rc.card).takeIf { it > 0 } ?: maxOf(1, rc.copies)) { rc.card } }
    }
    // A fitted list follows the live deck. Keep the printable role rows when they cover it exactly,
    // otherwise print the actual list, including unassigned cards and excluding retired ones.
    val main = if (fittedMain != null && roles.flatMap { it.second }.groupingBy { it }.eachCount() != fittedMain.groupingBy { it }.eachCount()) {
        listOf("Main Deck" to fittedMain)
    } else roles
    return (main + listOfNotNull(
        extra?.let { "Extra Deck" to together(it) },
        side?.let { "Side Deck" to together(it) },
    )).filter { it.second.isNotEmpty() }
}

/**
 * The numbers a reader's guide draws, worked out rather than written (1.0.67): Ai writes the words,
 * the arithmetic is the app's. The deck is the guide's own roles — every card with its copies — so a
 * guide carries what it needs; the first role is the starters, and a role named "going second" is
 * the cards for that turn.
 */
data class GuideFacts(
    val deckSize: Int,
    val roles: List<Role>,
    /** The deck as role indexes, one a copy, in role order: the unit chart's cells. */
    val cells: List<Int>,
    /** The chance to open at least one starter: five cards going first, six going second. */
    val startFirst: Double,
    val startSecond: Double,
    /** The chance of a five-card hand with no starter at all. */
    val brick: Double,
    /** Sample opening hands, one of each kind there is, dealt from a fixed seed. */
    val hands: List<Hand>,
    val sides: List<Side>,
) {
    /** A role's count and how its cells are drawn. */
    data class Role(val name: String, val count: Int, val fill: Fill)

    enum class Fill { SOLID, HATCH, OUTLINE, CROSS, DOT }

    enum class Verdict(val label: String) { STARTS("Starts"), SECOND("Going second only"), BRICK("Brick") }

    data class Hand(val cards: List<String>, val verdict: Verdict, val starter: String?)

    /** A side plan as signed counts: each card once, with how many. */
    data class Side(val matchup: String, val ins: List<Pair<String, Int>>, val outs: List<Pair<String, Int>>) {
        val moved: Int get() = ins.sumOf { it.second }
    }

    companion object {
        fun of(guide: ReaderGuide, seed: Long = 711878): GuideFacts = of(guide.roles, null, guide.siding, seed)

        /**
         * The facts of a deck known by its [roles] — every card with its copies — or, when [deck] is
         * given (the main deck as it is, a name a copy), of that deck read through the roles: a card
         * in no role is counted under "Other", so the cells always add up to the deck.
         */
        fun of(roles: List<ReaderGuide.Role>, deck: List<String>?, sides: List<ReaderGuide.Side> = emptyList(), seed: Long = 711878): GuideFacts {
            val roleOf = HashMap<String, Int>()
            roles.forEachIndexed { i, r -> r.cards.forEach { c -> c.card.lowercase().let { k -> if (k !in roleOf) roleOf[k] = i } } }
            val cards: List<Pair<Int, String>> = if (deck != null) {
                deck.map { (roleOf[it.lowercase()] ?: roles.size) to it }.sortedBy { it.first }
            } else {
                roles.flatMapIndexed { i, r -> r.cards.flatMap { c -> List(c.copies.coerceAtLeast(1)) { i to c.card } } }
            }
            val other = cards.count { it.first == roles.size }
            val roleFacts = roles.mapIndexed { i, r -> Role(r.name, cards.count { it.first == i }, Fill.entries[minOf(i, Fill.entries.lastIndex)]) } +
                if (other > 0) listOf(Role("Other", other, Fill.DOT)) else emptyList()
            val size = cards.size
            val starters = roleFacts.firstOrNull()?.count ?: 0
            val second = roles.indexOfFirst { it.name.contains("second", ignoreCase = true) }
            fun hands(): List<Hand> {
                val random = Random(seed)
                val found = LinkedHashMap<Verdict, Hand>()
                repeat(400) {
                    if (found.size == Verdict.entries.size || size < 5) return@repeat
                    val hand = cards.shuffled(random).take(5)
                    val starter = hand.firstOrNull { it.first == 0 }?.second
                    val verdict = when {
                        starter != null -> Verdict.STARTS
                        second >= 0 && hand.any { it.first == second } -> Verdict.SECOND
                        else -> Verdict.BRICK
                    }
                    found.getOrPut(verdict) { Hand(hand.sortedBy { it.first }.map { it.second }, verdict, starter) }
                }
                return Verdict.entries.mapNotNull { found[it] }
            }
            return GuideFacts(
                deckSize = size,
                roles = roleFacts,
                cells = cards.map { it.first },
                startFirst = atLeastOne(starters, size, 5),
                startSecond = atLeastOne(starters, size, 6),
                brick = 1 - atLeastOne(starters, size, 5),
                hands = hands(),
                sides = sides.map { s -> Side(s.matchup, counted(s.sideIn), counted(s.sideOut)) },
            )
        }

        /** The chance to open at least one of [cards] (each named as often as it is run) in [hand] cards of [deck]. */
        fun odds(cards: Int, deck: Int, hand: Int): Double = atLeastOne(cards, deck, hand)

        /** The chance that [hand] cards from [deck] hold at least one of [copies]. */
        fun atLeastOne(copies: Int, deck: Int, hand: Int): Double {
            if (deck <= 0 || copies <= 0) return 0.0
            if (hand >= deck) return 1.0
            return 1 - HandOdds.binomial(deck - copies, hand) / HandOdds.binomial(deck, hand)
        }

        /** "74%": a share as a whole percentage. */
        fun percent(p: Double): String = "${kotlin.math.round(p * 100).toInt()}%"

        /** Each name once, with how many times it was listed, first appearance first. */
        fun counted(names: List<String>): List<Pair<String, Int>> = names.groupingBy { it }.eachCount().toList()

        /** How many of a line's steps happen on the opponent's turn, by its phases. */
        fun theirTurn(line: ReaderGuide.Line): Int = line.steps.count { it.phase.startsWith("Their", ignoreCase = true) }

        // ---- the textbook's numbers (2026-12, docs/guide/TEXTBOOK.md §5) ---------------------------------------------
        // Drawing without replacement, exact: every count a whole number of hands, so a worked example can show
        // "98,280 of 658,008" and not only the share. A deck is at most sixty cards and a hand at most ten, so C(60, 10)
        // (7.5 × 10¹⁰) is the largest count, well inside a Long.

        /** C([n], [k]) exactly: the number of ways to choose [k] cards of [n]. */
        fun choose(n: Int, k: Int): Long {
            if (k < 0 || n < 0 || k > n) return 0L
            val kk = minOf(k, n - k)
            var r = 1L
            for (i in 1..kk) r = r * (n - kk + i) / i
            return r
        }

        /** The chance to open exactly [k] of [copies] in [hand] cards of [deck], as whole hands. */
        fun exactly(k: Int, copies: Int, deck: Int, hand: Int): Counted =
            Counted(choose(copies, k) * choose(deck - copies, hand - k), choose(deck, hand))

        /** The chance to open at least [k] of [copies]. */
        fun atLeast(k: Int, copies: Int, deck: Int, hand: Int): Counted =
            Counted((maxOf(0, k)..minOf(copies, hand)).sumOf { j -> choose(copies, j) * choose(deck - copies, hand - j) }, choose(deck, hand))

        /** The chance to open none of [copies]: the hands drawn only from the rest. */
        fun none(copies: Int, deck: Int, hand: Int): Counted = Counted(choose(deck - copies, hand), choose(deck, hand))

        /** The chance to open exactly 0, 1, 2 … of [copies]: the distribution of a hand's count, every share of one whole. */
        fun distribution(copies: Int, deck: Int, hand: Int): List<Counted> = (0..minOf(copies, hand)).map { exactly(it, copies, deck, hand) }

        /**
         * At least one of [a] and at least one of [b], two groups with no card in common: every hand, less those with none of
         * [a], less those with none of [b], plus those with neither (counted twice in the two before) — inclusion and exclusion.
         */
        fun both(a: Int, b: Int, deck: Int, hand: Int): Counted =
            Counted(choose(deck, hand) - choose(deck - a, hand) - choose(deck - b, hand) + choose(deck - a - b, hand), choose(deck, hand))

        /**
         * Every one of [needs] at once — each a group's size and the least it must show — for groups with no card in common:
         * the hands counted group by group, the rest of the hand from the cards in no group.
         */
        fun all(needs: List<Need>, deck: Int, hand: Int): Counted {
            val rest = deck - needs.sumOf { it.size }
            if (rest < 0) return Counted(0, choose(deck, hand))
            var favourable = 0L
            fun visit(i: Int, drawn: Int, ways: Long) {
                if (i == needs.size) {
                    favourable += ways * choose(rest, hand - drawn)
                    return
                }
                val n = needs[i]
                for (k in maxOf(0, n.atLeast)..minOf(n.size, hand - drawn)) visit(i + 1, drawn + k, ways * choose(n.size, k))
            }
            visit(0, 0, 1L)
            return Counted(favourable, choose(deck, hand))
        }

        /** What one copy more or fewer changes: at least one at [copies] − 1, [copies] and [copies] + 1, the deck's size held. */
        fun sensitivity(copies: Int, deck: Int, hand: Int): List<Pair<Int, Counted>> =
            listOf(copies - 1, copies, copies + 1).filter { it in 0..deck }.map { it to atLeast(1, it, deck, hand) }

        /** At least one of [copies] by cards seen, [from] to [to]: going first, going second, then each draw. */
        fun byHand(copies: Int, deck: Int, from: Int = 5, to: Int = 10): List<Pair<Int, Counted>> =
            (from..minOf(to, deck)).map { it to atLeast(1, copies, deck, it) }

        /** "98,280": a count with its thousands marked. */
        fun count(n: Long): String {
            val s = kotlin.math.abs(n).toString()
            val grouped = s.reversed().chunked(3).joinToString(",").reversed()
            return if (n < 0) "-$grouped" else grouped
        }

        /** A share to [places] decimals, "0.1494": what a worked step writes before its percentage. */
        fun decimal(p: Double, places: Int = 4): String {
            var scale = 1L
            repeat(places) { scale *= 10 }
            val v = kotlin.math.round(p * scale).toLong()
            val whole = v / scale
            val frac = (v % scale).toString().padStart(places, '0')
            return "$whole.$frac"
        }

        /**
         * A derivation the app writes whole (TEXTBOOK.md §3.3): the deck and the count, the hands, the share, the answer.
         * [kind] is "at-least-one", "none", "exactly" or "at-least" (with [k]), or "both" (with [other] and its name).
         */
        fun worked(kind: String, name: String, copies: Int, deck: Int, hand: Int, k: Int = 1, other: Int = 0, otherName: String = "", one: String = singular(name)): Worked? {
            if (deck <= 0 || copies < 0 || hand !in 1..deck || copies > deck) return null
            val lower = name
            val handWords = cardsWords(hand)
            val all = choose(deck, hand)
            val rest = deck - copies
            val steps = mutableListOf<WorkStep>()
            steps += WorkStep("D = $deck,  c = $copies", "The deck has $deck cards, $copies of them $lower; the other $rest are the rest.")
            steps += WorkStep("binom($deck, $hand) = ${count(all)}", "Every $handWords hand there is: the ways to choose $hand of $deck cards.")
            return when (kind) {
                "at-least-one", "none" -> {
                    val no = none(copies, deck, hand)
                    steps += WorkStep("binom($rest, $hand) = ${count(no.favourable)}", "The hands made only of the $rest other cards: no $lower at all.")
                    steps += WorkStep("frac(${count(no.favourable)}, ${count(all)}) = ${decimal(no.p)}", "The share of hands with none.")
                    if (kind == "none") Worked(steps, percent(no.p), "of $handWords hands hold no $lower.")
                    else {
                        val yes = 1 - no.p
                        steps += WorkStep("1 - ${decimal(no.p)} = ${decimal(yes)}", "Every other hand holds at least one.")
                        Worked(steps, percent(yes), "of $handWords hands hold at least one $one.")
                    }
                }
                "exactly", "at-least" -> {
                    val top = minOf(copies, hand)
                    if (k !in 0..top) return null
                    val js = if (kind == "exactly") listOf(k) else (k..top).toList()
                    val terms = js.map { j -> j to choose(copies, j) * choose(rest, hand - j) }
                    js.forEach { j ->
                        val w = choose(copies, j) * choose(rest, hand - j)
                        steps += WorkStep(
                            "binom($copies, $j) × binom($rest, ${hand - j}) = ${count(choose(copies, j))} × ${count(choose(rest, hand - j))} = ${count(w)}",
                            "Hands with exactly $j of the $copies and ${hand - j} of the rest.",
                        )
                    }
                    val fav = terms.sumOf { it.second }
                    if (terms.size > 1) steps += WorkStep(terms.joinToString(" + ") { count(it.second) } + " = ${count(fav)}", "Added together: every hand with at least $k.")
                    val p = fav.toDouble() / all
                    steps += WorkStep("frac(${count(fav)}, ${count(all)}) = ${decimal(p)}", "Their share of every hand.")
                    Worked(steps, percent(p), if (kind == "exactly") "of $handWords hands hold exactly $k." else "of $handWords hands hold at least $k.")
                }
                "both" -> {
                    if (other <= 0 || copies + other > deck) return null
                    val o = otherName
                    val noA = choose(deck - copies, hand)
                    val noB = choose(deck - other, hand)
                    val neither = choose(deck - copies - other, hand)
                    steps[0] = WorkStep("D = $deck,  a = $copies,  b = $other", "The deck has $deck cards: $copies $lower and $other $o, none of them both.")
                    steps += WorkStep("binom(${deck - copies}, $hand) = ${count(noA)}", "Hands with no $lower.")
                    steps += WorkStep("binom(${deck - other}, $hand) = ${count(noB)}", "Hands with no $o.")
                    steps += WorkStep("binom(${deck - copies - other}, $hand) = ${count(neither)}", "Hands with neither: counted in both of the last two, so added back once.")
                    val fav = all - noA - noB + neither
                    steps += WorkStep("${count(all)} - ${count(noA)} - ${count(noB)} + ${count(neither)} = ${count(fav)}", "Every hand, less those missing either, is the hands with both.")
                    val p = fav.toDouble() / all
                    steps += WorkStep("frac(${count(fav)}, ${count(all)}) = ${decimal(p)}", "Their share of every hand.")
                    Worked(steps, percent(p), "of $handWords hands hold at least one of each.")
                }
                else -> null
            }
        }

        private fun cardsWords(hand: Int): String = when (hand) {
            5 -> "five-card"; 6 -> "six-card"; 7 -> "seven-card"; 8 -> "eight-card"; else -> "$hand-card"
        }

        /** "starters" as "starter", a role's name for one of its cards; a name already singular stays. */
        fun singular(name: String): String = when {
            name.endsWith("ies") -> name.dropLast(3) + "y"
            name.endsWith("ss") -> name
            name.endsWith("s") -> name.dropLast(1)
            else -> name
        }
    }

    /** A chance as whole hands: [favourable] of [total]. */
    data class Counted(val favourable: Long, val total: Long) {
        val p: Double get() = if (total <= 0) 0.0 else favourable.toDouble() / total
    }

    /** A group of [size] cards a hand must show at least [atLeast] of. */
    data class Need(val size: Int, val atLeast: Int = 1)

    /** One step of a derivation: a line of working in the formula language ([BookMath]) and a line of words. */
    data class WorkStep(val math: String, val words: String)

    /** A derivation: its [steps] and its result, a [value] and the [words] it stands for. */
    data class Worked(val steps: List<WorkStep>, val value: String, val words: String)
}
