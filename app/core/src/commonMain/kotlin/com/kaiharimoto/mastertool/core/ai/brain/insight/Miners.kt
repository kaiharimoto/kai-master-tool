package com.kaiharimoto.mastertool.core.ai.brain.insight

import com.kaiharimoto.mastertool.core.ai.brain.BrainItem
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.prep.MatchupLedger
import com.kaiharimoto.mastertool.core.prep.TestGame
import kotlinx.serialization.Serializable

/**
 * A pattern the app found by counting (Phase W, W.5a; `W.md` §6.1): its words, its counts and what it was read from. A
 * candidate is **the app's finding, not a check of any entry**: it never makes an entry checked, never stands behind a
 * number in the guide (that is `Evidence.judge`'s alone), and becomes knowledge only through a hypothesis tested after it
 * is registered.
 */
@Serializable
data class Candidate(
    /** Stable for the same pattern on the same data: "loss:<card>", "contradicted:<item>". */
    val id: String,
    val miner: String,
    val words: String,
    /** The pattern's count and its base: k of n. */
    val k: Int = 0,
    val n: Int = 0,
    /** The card it is about, by passcode; 0 for none. */
    val card: Int = 0,
    /** What it was read from, for the person: game ids, brain items. */
    val refs: List<String> = emptyList(),
)

/**
 * The miners (W.5a): pure counting over what the person logged and what the brain holds. **No miner reads an exam sitting,
 * a held-out replay or the Mapper's gate set** (`InsightLawTest`), and Ai's own logged games are never counted (L8: Ai's
 * play would teach Ai). Each yields candidates; none decides anything.
 */
object Miners {
    const val LOSSES = "losses by card"
    const val CONTRADICTED = "disagreements"

    /** At least this many games with a card before its loss rate is a pattern. */
    const val MIN_GAMES = 5

    /** A card's loss rate must exceed the deck's by at least this much to be a pattern. */
    const val MARGIN = 0.15

    /** The person's games of [deck] that count: against people, never one Ai logged, never a draw. */
    fun counted(games: List<TestGame>, deck: String): List<TestGame> =
        games.filter { it.deckId == deck && MatchupLedger.people(it) && it.by != TestGame.BY_AI && (it.result == TestGame.WIN || it.result == TestGame.LOSS) }

    /** The cards of a game, as it was opened or decided: the opening hand where the Duel page kept one, else its key cards. */
    fun cardsOf(g: TestGame): Set<Int> = (g.opening ?: g.keyCards).toSet()

    /**
     * Cards whose games were lost more often than the deck's: "Games where Fallen of Albaz was in hand were lost 7 of 9
     * (the deck: 40 %)". The person's games only.
     */
    fun lossesByCard(games: List<TestGame>, deck: String, name: (Int) -> String): List<Candidate> {
        val mine = counted(games, deck)
        if (mine.isEmpty()) return emptyList()
        val base = mine.count { it.result == TestGame.LOSS }.toDouble() / mine.size
        val cards = mine.flatMap { cardsOf(it) }.toSet()
        return cards.mapNotNull { c ->
            val with = mine.filter { c in cardsOf(it) }
            if (with.size < MIN_GAMES) return@mapNotNull null
            val lost = with.count { it.result == TestGame.LOSS }
            if (lost.toDouble() / with.size < base + MARGIN) return@mapNotNull null
            Candidate(
                "loss:$c", LOSSES,
                "Games with ${name(c)} were lost $lost of ${with.size} (the deck: ${pct(base)} of ${mine.size}), in your games.",
                lost, with.size, c, with.map { it.id },
            )
        }.sortedByDescending { it.k.toDouble() / it.n }
    }

    /** Entries a run contradicts, said as disagreements to look into: "Line 4 is contradicted by a run". */
    fun disagreements(items: List<BrainItem>): List<Candidate> =
        items.filter { it.state == BrainState.CONTRADICTED }.map { i ->
            Candidate("contradicted:${i.id}", CONTRADICTED, "“${i.title}” (${i.id}) is contradicted: ${i.why}.", refs = listOf(i.id))
        }

    private fun pct(x: Double) = "${(x * 100).toInt()} %"
}
