package com.kaiharimoto.mastertool.core.ai.brain

/**
 * W.6b's automatic series (`W.md` §12.21, 2026-12): the pairs [BrainSeries] reads — the deck's seat with its brain and without,
 * on the same deal — planned before the first is played, so the person's one Start plays them all. Each pair a seed of its
 * own from the base, its two games in an order that alternates pair by pair (so what a match leaves behind never favours one
 * arm), nothing added after a verdict. A match the person stops ends the series; what was played is read as it stands.
 */
object BrainPairs {
    /** The counts offered in the Ai vs Ai dialog; 0 is off, one match as before. */
    val COUNTS = listOf(0, 5, 10, 20)

    const val MOST = 50

    /** One game of the series: its seed and whether the seat plays without its brain. */
    data class Game(val pair: Int, val seed: Long, val noBrain: Boolean)

    /** [pairs] pairs from [base]: pair k on seed base + k, with the brain first on an even pair and without first on an odd. */
    fun plan(base: Long, pairs: Int): List<Game> = (0 until pairs.coerceIn(0, MOST)).flatMap { k ->
        val seed = base + k
        val withFirst = k % 2 == 0
        listOf(Game(k, seed, noBrain = !withFirst), Game(k, seed, noBrain = withFirst))
    }

    /** The tag each game's record carries ([com.kaiharimoto.mastertool.core.duel.record.DuelResult.series]). */
    fun tag(base: Long, pairs: Int): String = "$base/${pairs.coerceIn(0, MOST)}"

    /** The pairs a [tag] planned; null for no tag or one not of this shape. */
    fun planned(tag: String?): Int? = tag?.substringAfter('/', "")?.toIntOrNull()

    /** In words, before it starts: "10 pairs (20 matches) on seeds 4100–4109, each deal played with the brain and without". */
    fun words(base: Long, pairs: Int): String =
        "$pairs pairs (${2 * pairs} matches) on seeds $base–${base + pairs - 1}, each deal played with the brain and without"
}
