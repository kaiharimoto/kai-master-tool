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
    /** How many copies the list in force lets a deck run: 3, or 2, 1 or 0 for a card it limits (BanStatus.maxCopies). */
    val limit: Int = 3,
) {
    val fusion: Boolean get() = frame.contains("fusion", ignoreCase = true)
    val xyz: Boolean get() = frame.contains("xyz", ignoreCase = true)

    /** A monster, by its frame: not a Spell, a Trap, a token or a skill. */
    val isMonster: Boolean get() = listOf("spell", "trap", "token", "skill").none { frame.contains(it, ignoreCase = true) }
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
        /** What a row with nothing in it says, in words: a total nothing makes. */
        val none: String = "",
        /** What the small figure under a cell is, said once above the table. */
        val under: String = "",
    )

    val NAMES: Set<String> = setOf(CANNONS, SMALL_WORLD)

    const val CANNONS = "cannons"
    const val SMALL_WORLD = "small-world"

    /** The table [name] makes of [extra] (the Extra Deck by name, every copy) with [stats]; null when it cannot make one. */
    fun of(name: String, extra: List<String>, stats: (String) -> CardStats?, from: Int? = null, to: Int? = null): Table? = when (name) {
        CANNONS -> cannons(Cannons.of(extra, stats), from, to)
        else -> null
    }

    /**
     * Simultaneous Equation Cannons' parts in an Extra Deck: each Rank with at least two Xyz Monsters (copies counted), each
     * Level with at least one Fusion Monster, and the cards behind each; [lone], the Ranks it holds a single Xyz of.
     */
    data class Cannons(
        val ranks: Map<Int, List<Pair<String, Int>>>,
        val levels: Map<Int, List<Pair<String, Int>>>,
        val lone: Set<Int> = emptySet(),
    ) {
        /**
         * One way a total pays a target (kai's method, 2026-12-08): two Xyz of [rank] and a Fusion of [level], together [n];
         * one Xyz and the Fusion, the target's Level or Rank. [paid] when this Extra Deck holds them; else [needs] says
         * what it lacks, in words.
         */
        data class Split(val n: Int, val rank: Int, val level: Int, val paid: Boolean, val needs: String?)

        /**
         * Every total that can pay a target of Level or Rank [t] by the card's arithmetic alone, smallest first, each with
         * its one split — R = n − t, F = 2t − n — and whether this Extra Deck pays it. The range is the card's and the
         * game's, never the deck's: Ranks [XYZ_RANKS] and Levels [FUSION_LEVELS], so from t (two Rank 0 Xyz) to 2t − 1
         * (a Level 1 Fusion). A target no split can reach gives an empty list.
         */
        fun splits(t: Int): List<Split> = XYZ_RANKS.mapNotNull { r ->
            val f = t - r
            if (f !in FUSION_LEVELS) return@mapNotNull null
            val n = t + r
            val rank = r in ranks
            val level = f in levels
            val needs = listOfNotNull(
                when {
                    rank -> null
                    r in lone -> "a second Rank $r Xyz"
                    else -> "two Rank $r Xyz"
                },
                if (level) null else "a Level $f Fusion",
            )
            Split(n, r, f, needs.isEmpty(), needs.takeIf { it.isNotEmpty() }?.joinToString(" and ", prefix = "needs "))
        }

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
                val xyz = counted.mapNotNull { (n, k) -> stats(n)?.takeIf { it.xyz }?.level?.let { Triple(it, n, k) } }.groupBy { it.first }
                val ranks = xyz.filterValues { v -> v.sumOf { it.third } >= 2 }.mapValues { (_, v) -> v.map { it.second to it.third } }
                val levels = counted.mapNotNull { (n, k) -> stats(n)?.takeIf { it.fusion }?.level?.let { Triple(it, n, k) } }
                    .groupBy { it.first }.mapValues { (_, v) -> v.map { it.second to it.third } }
                return Cannons(ranks, levels, lone = xyz.filterValues { v -> v.sumOf { it.third } == 1 }.keys)
            }

            /**
             * The Ranks an Xyz Monster has, and the Levels a Fusion Monster has, in the card pool (YGOPRODeck, read
             * 2026-12-08: Rank 0 is real — five cards, Number F0: Utopic Future among them — and Rank 13; Fusion Levels run
             * 1 to 12, the pool's one Level 0 "Fusion" being its placeholder for an unrevealed card).
             */
            val XYZ_RANKS = 0..13
            val FUSION_LEVELS = 1..12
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
                "with the two Xyz of its column's Rank. Under it, the Level or Rank of a face-up monster of theirs the pair can then clear. " +
                "A row that says no pair is a total this Extra Deck cannot make: the Cannons cannot resolve at it. A blank under a Rank in a " +
                "row with pairs means this Extra Deck has no Fusion of the Level that Rank would need there.",
            none = "No pair makes it.",
            under = "Under each Level, \u201cclears\u201d gives the Level or Rank a face-up monster of theirs must have for that pair to " +
                "banish their whole field as well.",
        )
    }

    // ---- the method, a frame at a time (TEXTBOOK.md §3.6) ---------------------------------------------------------------

    /**
     * Simultaneous Equation Cannons walked through one board: the board; the count to N; row N of the table; the pair that
     * also clears [target] when one does (R = N − T, F = 2T − N); the three banished; the two returned and their field
     * cleared. Every number the app's. Null when the Extra Deck has no pair for the board's total — the writer is told why.
     */
    fun cannonsFrames(c: Cannons, pos: Block.Stepper.Position, target: String, stats: (String) -> CardStats?, equation: String = ""): List<Block.Stepper.Frame>? {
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
        // The form first, so the step stands on its own: the Fusion's Level and twice the Rank make the total; and the equation
        // it rests on by its number when the book names it (the orchestrator, 2026-12-08).
        val by = if (equation.isNotBlank()) "By [[#$equation]], each" else "Each"
        frames += Block.Stepper.Frame(
            words = "$by pair's Fusion Level and twice its Rank make the total. Read row $n of the table: " +
                pairs.joinToString(", or ") { (r, f) -> "the two Rank $r Xyz with a Level $f Fusion" } + ".",
            math = "F + 2R = N\n" + pairs.joinToString("\n") { (r, f) -> "$f + 2 × $r = $n" },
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

    // ---- Small World (its text read from the app's card data, YGOPRODeck, 2026-12-08) -----------------------------------
    // "Reveal 1 monster in your hand, choose 1 monster from your Deck that has exactly 1 of the same Type, Attribute, Level,
    // ATK or DEF … Then add, from the Deck to your hand, 1 monster that has exactly 1 of the same Type, Attribute, Level, ATK
    // or DEF as the monster chosen from your Deck."

    /** A way to a card: reveal [reveal], choose [bridge] from the Deck, add the target. */
    data class Route(val reveal: String, val bridge: String)

    /** Every way to each of [targets] (main-deck monsters) from a monster in the hand, through one in the Deck. */
    data class Paths(val targets: List<Pair<String, List<Route>>>)

    /** How many of Type, Attribute, Level, ATK and DEF [a] and [b] share: Small World asks for exactly one. */
    fun shared(a: CardStats, b: CardStats): Int = listOf(
        a.race != null && a.race == b.race,
        a.attribute != null && a.attribute == b.attribute && a.attribute != "UNKNOWN",
        a.level != null && a.level == b.level,
        a.atk != null && a.atk == b.atk,
        a.def != null && a.def == b.def,
    ).count { it }

    /**
     * Small World's routes in [main] (the main deck by name, every copy) to each of [targets]: a monster that can be in the
     * hand, a different card in the Deck sharing exactly one property with it and exactly one with the target. A route needs
     * the bridge to be in the Deck while the revealed card is in the hand, and the target in the Deck after the bridge is
     * chosen: copies are counted.
     */
    fun smallWorld(main: List<String>, stats: (String) -> CardStats?, targets: List<String>): Paths {
        val copies = main.groupingBy { it }.eachCount()
        val monsters = copies.keys.mapNotNull { n -> stats(n)?.takeIf { it.isMonster }?.let { n to it } }.toMap()
        fun left(name: String, used: List<String>) = (copies[name] ?: 0) - used.count { it == name }
        return Paths(targets.map { target ->
            val t = monsters[target] ?: return@map target to emptyList()
            target to monsters.flatMap { (reveal, r) ->
                monsters.filter { (bridge, b) -> bridge != reveal && shared(r, b) == 1 && shared(b, t) == 1 && left(bridge, listOf(reveal)) > 0 && left(target, listOf(reveal, bridge)) > 0 }
                    .map { (bridge, _) -> Route(reveal, bridge) }
            }
        })
    }
}
