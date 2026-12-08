package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * What the book knows of a card when it works something out from the deck (2026-12, TEXTBOOK.md §3.5): its frame
 * ("fusion", "xyz", "effect" …, YGOPRODeck's `frameType`), its Level — or its Rank, which the card data keeps in the same
 * field — its Type, Attribute, ATK and DEF. Handed in by the painter ([BookMarks.stats]), never stored in the book.
 */
data class CardStats(
    val frame: String,
    val level: Int? = null,
    val race: String? = null,
    val attribute: String? = null,
    val atk: Int? = null,
    val def: Int? = null,
) {
    val fusion: Boolean get() = frame.contains("fusion", ignoreCase = true)
    val xyz: Boolean get() = frame.contains("xyz", ignoreCase = true)
}

/**
 * Tables worked out from the deck (TEXTBOOK.md §3.5): a named computation turns the deck's cards and their [CardStats] into
 * a [Table] — rows, columns, short cells and the cards behind each head. One shape for every card whose use is arithmetic
 * on what you have; the first is Simultaneous Equation Cannons.
 */
object Lookups {
    /** One cell: its [main] words and, under them, a label's [under] ("clears 7"); blank where nothing fits. */
    data class Cell(val main: String = "", val under: String = "")

    /** A head's cards: what stands behind "Rank 4" — each card once, with its copies. */
    data class Key(val head: String, val cards: List<Pair<String, Int>>)

    /** A worked-out table: what its rows and columns are, their heads, a row of cells a row head, and its key. */
    data class Table(
        val rowsLabel: String,
        val colsLabel: String,
        val rowHeads: List<String>,
        val colHeads: List<String>,
        val cells: List<List<Cell>>,
        val key: List<Key>,
        val note: String = "",
    )

    val NAMES: Set<String> = setOf(CANNONS)

    const val CANNONS = "cannons"

    /** The table [name] makes of [extra] (the Extra Deck by name, every copy) with [stats]; null when it cannot make one. */
    fun of(name: String, extra: List<String>, stats: (String) -> CardStats?, from: Int? = null, to: Int? = null): Table? = when (name) {
        CANNONS -> cannons(Cannons.of(extra, stats), from, to)
        else -> null
    }

    /**
     * Simultaneous Equation Cannons' parts in an Extra Deck: each Rank with at least two Xyz Monsters (copies counted), each
     * Level with at least one Fusion Monster, and the cards behind each.
     */
    data class Cannons(val ranks: Map<Int, List<Pair<String, Int>>>, val levels: Map<Int, List<Pair<String, Int>>>) {
        /** The pairs whose banishing the total [n] pays for: a Rank R and a Level F with F + 2R = [n]. */
        fun pairs(n: Int): List<Pair<Int, Int>> = ranks.keys.sorted().mapNotNull { r -> (n - 2 * r).takeIf { it in levels }?.let { r to it } }

        /**
         * The one pair that both fires at total [n] and clears a monster of Level or Rank [t]: the two equations F + 2R = n and
         * F + R = t solved — R = n − t, F = 2t − n — when the Extra Deck has them.
         */
        fun solve(n: Int, t: Int): Pair<Int, Int>? {
            val r = n - t
            val f = 2 * t - n
            return if (r in ranks && f in levels) r to f else null
        }

        /** The smallest and largest totals the Extra Deck can answer. */
        val totals: IntRange?
            get() {
                if (ranks.isEmpty() || levels.isEmpty()) return null
                return (levels.keys.min() + 2 * ranks.keys.min())..(levels.keys.max() + 2 * ranks.keys.max())
            }

        companion object {
            fun of(extra: List<String>, stats: (String) -> CardStats?): Cannons {
                val counted = GuideFacts.counted(extra)
                val ranks = counted.mapNotNull { (n, k) -> stats(n)?.takeIf { it.xyz }?.level?.let { Triple(it, n, k) } }
                    .groupBy { it.first }.filterValues { v -> v.sumOf { it.third } >= 2 }.mapValues { (_, v) -> v.map { it.second to it.third } }
                val levels = counted.mapNotNull { (n, k) -> stats(n)?.takeIf { it.fusion }?.level?.let { Triple(it, n, k) } }
                    .groupBy { it.first }.mapValues { (_, v) -> v.map { it.second to it.third } }
                return Cannons(ranks, levels)
            }
        }
    }

    /**
     * The Cannons table: a row a total of cards in both hands and on the field, a column a Rank the Extra Deck holds two Xyz
     * of; a cell the Level of the Fusion that makes the total, and under it the Level or Rank the pair then clears (F + R).
     */
    fun cannons(c: Cannons, from: Int? = null, to: Int? = null): Table? {
        val range = c.totals ?: return null
        val lo = maxOf(range.first, from ?: range.first)
        val hi = minOf(range.last, to ?: range.last)
        if (lo > hi) return null
        val ranks = c.ranks.keys.sorted()
        val rows = (lo..hi).toList()
        return Table(
            rowsLabel = "Cards",
            colsLabel = "The Fusion's Level, by the Rank of the two Xyz",
            rowHeads = rows.map { it.toString() },
            colHeads = ranks.map { "Rank $it" },
            cells = rows.map { n -> ranks.map { r -> (n - 2 * r).takeIf { it in c.levels }?.let { f -> Cell("$f", "clears ${f + r}") } ?: Cell() } },
            key = ranks.map { r -> Key("Rank $r", c.ranks.getValue(r)) } + c.levels.keys.sorted().map { l -> Key("Level $l", c.levels.getValue(l)) },
            note = "Find the cards in both hands and on the field in the first column, then read across: each Level is a Fusion to banish " +
                "with the two Xyz of its column's Rank. Under it, the Level or Rank of a face-up monster of theirs the pair can then clear.",
        )
    }

    // ---- the method, a frame at a time (TEXTBOOK.md §3.6) ---------------------------------------------------------------

    /**
     * Simultaneous Equation Cannons walked through one board: the board; the count to N; row N of the table; the pair that
     * also clears [target] when one does (R = N − T, F = 2T − N); the three banished; the two returned and their field
     * cleared. Every number the app's. Null when the Extra Deck has no pair for the board's total — the writer is told why.
     */
    fun cannonsFrames(c: Cannons, pos: Block.Stepper.Position, target: String, stats: (String) -> CardStats?): List<Block.Stepper.Frame>? {
        val you = pos.you
        val them = pos.them
        val n = you.hand + you.field + them.hand + them.field
        val pairs = c.pairs(n)
        if (pairs.isEmpty()) return null
        val frames = mutableListOf<Block.Stepper.Frame>()
        frames += Block.Stepper.Frame(words = "The board as it stands, as [[$CARD_NAME]] resolves.", you = you, them = them)
        frames += Block.Stepper.Frame(
            words = "Count every card in both hands and on the field: their hand ${them.hand}, their field ${them.field}, your hand ${you.hand}, your field ${you.field}.",
            math = "N = ${them.hand} + ${them.field} + ${you.hand} + ${you.field} = $n",
        )
        frames += Block.Stepper.Frame(
            words = "Read row $n of the table: " + pairs.joinToString(", or ") { (r, f) -> "the two Rank $r Xyz with a Level $f Fusion" } + ".",
            math = pairs.joinToString("\n") { (r, f) -> "$f + 2 × $r = $n" },
        )
        val t = target.takeIf { it.isNotBlank() }?.let { stats(it) }
        val tLevel = t?.level
        val word = if (t?.xyz == true) "Rank" else "Level"
        val solved = tLevel?.let { c.solve(n, it) }
        if (tLevel != null) {
            frames += if (solved != null) Block.Stepper.Frame(
                words = "Their [[$target]] is $word $tLevel. To clear their field as well, the pair's Rank and Level must also add to $tLevel: " +
                    "two equations, so one answer.",
                math = "R = N - T = $n - $tLevel = ${solved.first}\nF = 2T - N = ${2 * tLevel} - $n = ${solved.second}",
            ) else Block.Stepper.Frame(
                words = "Their [[$target]] is $word $tLevel, and no pair in row $n adds to $tLevel: the Cannons resolves, but cannot clear their field this time.",
                math = "R = N - T = $n - $tLevel = ${n - tLevel},  F = 2T - N = ${2 * tLevel - n}",
            )
        }
        val (r, f) = solved ?: pairs.first()
        val xyz = c.ranks.getValue(r).flatMap { (name, k) -> List(k) { name } }.take(2)
        val fusion = c.levels.getValue(f).first().first
        frames += Block.Stepper.Frame(
            words = "Banish the two Rank $r Xyz and the Level $f Fusion from the Extra Deck.",
            math = "$f + $r + $r = $n",
            cards = xyz + fusion,
            lit = xyz + fusion,
        )
        if (solved != null && tLevel != null) {
            frames += Block.Stepper.Frame(
                words = "Return one Rank $r Xyz and the Level $f Fusion to the Extra Deck: their Rank and Level make $tLevel, the $word of [[$target]]. " +
                    "Every card they control is banished.",
                math = "$f + $r = $tLevel",
                you = you.copy(spells = you.spells - CARD_NAME),
                them = them.copy(monsters = emptyList(), spells = emptyList()),
            )
        }
        return frames
    }

    /** The card the Cannons lookup is about, as printed. */
    const val CARD_NAME = "Simultaneous Equation Cannons"
}
